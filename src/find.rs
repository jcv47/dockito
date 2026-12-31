//! Busca apps y archivos en un hilo aparte: escribir nunca espera por el disco.

use crate::{dock::orders, units::{Asked, convert}, draw::Img, lang::{self, tr}, query::{self, Ask, Job, PLACES, TYPES, bytes, calc, encode, score}, shell, tidy};
use std::{collections::HashMap, fs, path::{Path, PathBuf}, sync::{Arc, Mutex, mpsc::{Receiver, RecvTimeoutError, Sender, channel}}, thread, time::{Duration, Instant, UNIX_EPOCH}};
use windows::{
    Win32::{
        Foundation::*,
        Storage::FileSystem::{GetDiskFreeSpaceExW, GetDriveTypeW, GetLogicalDrives},
        System::{Com::*, SystemInformation::GetLocalTime, Variant::VARIANT},
        UI::{Shell::*, WindowsAndMessaging::PostMessageW},
    },
    core::*,
};

#[derive(Clone, PartialEq)]
pub enum Kind {
    Sum,
    App,
    File,
    Web,
    /// Ordenar la carpeta `path`.
    Tidy,
    /// Volver atrás lo último que se ordenó.
    Undo,
    /// Una acción o un ajuste (ver `orders`): su dibujo y su color.
    Go(&'static str, u32),
}

#[derive(Clone)]
pub struct Hit {
    pub kind: Kind,
    pub name: String,
    pub detail: String,
    /// Lo que se abre (en una cuenta, lo que se copia).
    pub path: String,
    pub icon: Option<Arc<Img>>,
}

#[derive(Clone, Default)]
pub struct Found {
    pub query: String,
    pub hits: Vec<Hit>,
    /// Cuántos archivos cumplen lo pedido y cuánto ocupan.
    pub note: String,
    /// Ya no van a llegar más.
    pub done: bool,
}

pub struct Finder {
    tx: Sender<String>,
    found: Arc<Mutex<Found>>,
}

/// Resultados que se ven a la vez.
pub const MAX: usize = 8;
/// Resultados cuando se filtran archivos; se recorren con las flechas o la rueda.
const MANY: usize = 60;
/// Los que se cuentan.
const COUNTED: usize = 5000;

/// Dónde se anota lo que se ordena, para poder deshacerlo.
pub fn notes() -> PathBuf {
    shell::dir().join("ordenado.txt")
}

impl Finder {
    /// `n`: tamaño de los iconos. Con cada resultado envía `msg` a `hwnd`.
    pub fn new(hwnd: HWND, msg: u32, n: i32) -> Self {
        let (tx, rx) = channel();
        let found = Arc::new(Mutex::new(Found::default()));
        let (out, again, hwnd) = (found.clone(), tx.clone(), hwnd.0 as isize);
        thread::spawn(move || {
            let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) };
            work(&rx, &again, n, |f| {
                if let Ok(mut s) = out.lock() {
                    *s = f;
                }
                let _ = unsafe { PostMessageW(Some(HWND(hwnd as *mut _)), msg, WPARAM(0), LPARAM(0)) };
            });
        });
        Self { tx, found }
    }

    /// Con un texto vacío solo pone al día la lista de apps.
    pub fn ask(&self, query: &str) {
        let _ = self.tx.send(query.into());
    }

    pub fn found(&self) -> Found {
        self.found.lock().map(|f| f.clone()).unwrap_or_default()
    }
}

/// Llegó el cambio del día: se responde otra vez lo último que se preguntó.
const RATES: &str = "\0";

/// "100 usd a cop", con el cambio guardado; pide otro si ya está viejo.
fn money(v: f64, from: &str, to: &str, again: &Sender<String>, tried: &mut Option<Instant>) -> Option<Hit> {
    let (rates, old) = orders::rates();
    let waiting = old && tried.is_none_or(|t| t.elapsed() > Duration::from_secs(60));
    if waiting {
        *tried = Some(Instant::now());
        let tx = again.clone();
        thread::spawn(move || { orders::ask_rates(); tx.send(RATES.into()) });
    }
    let hit = |name: String, detail: String, path: String| Some(Hit { kind: Kind::Sum, name, detail, path, icon: None });
    match rates {
        Some(r) => {
            let t = r.change(v, from, to, lang::en())?;
            hit(format!("= {t}"), say!("Cambio del {}. Enter para copiar", "Rate from {}. Press Enter to copy", r.date), t)
        }
        None if waiting => hit(tr("Consultando el cambio de hoy…", "Getting today's rates…").into(), String::new(), String::new()),
        None => hit(tr("No se pudo leer el cambio de hoy", "Could not get today's rates").into(), tr("Hace falta internet", "It needs internet").into(), String::new()),
    }
}

fn work(rx: &Receiver<String>, again: &Sender<String>, n: i32, publish: impl Fn(Found)) {
    let mut apps: Vec<(String, String)> = vec![];
    let mut icons: HashMap<String, Option<Arc<Img>>> = HashMap::new();
    let mut listed: Option<Instant> = None;
    let (mut next, mut last, mut tried) = (None, String::new(), None);
    let home = shell::money();
    loop {
        let Some(mut query) = next.take().or_else(|| rx.recv().ok()) else { return };
        // Solo importa lo último que se escribió.
        while let Ok(q) = rx.try_recv() {
            if q != RATES {
                query = q;
            }
        }
        if query == RATES {
            query = last.clone();
        }
        last = query.clone();
        // Se pone al día de vez en cuando, y si lo que se busca no aparece: puede ser recién instalado.
        let missing = !query.is_empty() && !apps.iter().any(|a| score(&a.0, &query).is_some());
        let limit = Duration::from_secs(if missing { 20 } else { 600 });
        if listed.is_none_or(|t| (missing || query.is_empty()) && t.elapsed() > limit) {
            apps = installed();
            icons.clear();
            listed = Some(Instant::now());
        }
        if query.is_empty() {
            continue;
        }
        let mut hits = vec![];
        if let Some(v) = calc(&query, lang::en()) {
            hits.push(Hit { kind: Kind::Sum, name: format!("= {v}"), detail: tr("Enter para copiar", "Press Enter to copy").into(), path: v, icon: None });
        }
        match convert(&query, lang::en(), &home) {
            Some(Asked::Done(t)) => hits.push(Hit { kind: Kind::Sum, name: format!("= {t}"), detail: tr("Enter para copiar", "Press Enter to copy").into(), path: t, icon: None }),
            Some(Asked::Money(v, from, to)) => hits.extend(money(v, &from, &to, again, &mut tried)),
            None => {}
        }
        let now = Now::get();
        let ask = Ask::parse(&query, now.local);
        match ask.as_ref().and_then(|a| a.job) {
            Some(Job::Space) => hits.extend(disks()),
            Some(Job::Tidy(p)) => hits.extend(folder(p).map(|dir| tidy_hit(PLACES[p][lang::en() as usize], &dir))),
            Some(Job::Undo) => {
                let ready = notes().exists();
                let name = if ready { tr("Deshacer lo último que se ordenó", "Undo the last tidy-up") } else { tr("No hay nada que deshacer", "Nothing to undo") };
                let detail = if ready { tr("Cada archivo vuelve a donde estaba", "Every file goes back to where it was") } else { tr("Aquí se vuelve atrás después de ordenar una carpeta", "After tidying up a folder, this is where you undo it") };
                hits.push(Hit { kind: Kind::Undo, name: name.into(), detail: detail.into(), path: String::new(), icon: None });
            }
            None => {}
        }
        let plain = ask.is_none();
        let smart = ask.filter(|a| a.job.is_none());
        let mut found: Vec<_> = apps.iter().filter_map(|a| Some((score(&a.0, &query)?, a))).collect();
        found.sort();
        let apps_found = found.into_iter().take(4).map(|(rank, (name, path))| {
            let icon = icons.get(path).cloned().flatten();
            (rank, Hit { kind: Kind::App, name: name.clone(), detail: tr("Aplicación", "App").into(), path: path.clone(), icon })
        });
        // A igual parecido, primero la app.
        let mut found: Vec<_> = apps_found.chain(orders::find(&query)).collect();
        found.sort_by_key(|f| f.0 / 1000);
        hits.extend(found.into_iter().map(|f| f.1));
        // Primero los nombres: sacar un icono por primera vez toma su tiempo.
        publish(Found { query: query.clone(), hits: hits.clone(), ..Default::default() });
        let mut with_icon = |mut h: Hit| {
            h.icon = icons.entry(h.path.clone()).or_insert_with(|| shell::icon(&h.path, n, h.kind == Kind::File && picture(&h.path)).map(Arc::new)).clone();
            h
        };
        hits = hits.into_iter().map(|h| if h.kind == Kind::App { with_icon(h) } else { h }).collect();
        publish(Found { query: query.clone(), hits: hits.clone(), ..Default::default() });

        // Los archivos esperan a una pausa al escribir.
        match rx.recv_timeout(Duration::from_millis(80)) {
            Ok(q) => {
                next = Some(q);
                continue;
            }
            Err(RecvTimeoutError::Disconnected) => return,
            Err(RecvTimeoutError::Timeout) => {}
        }
        // Los accesos directos ya están entre las apps.
        let noise = |p: &str| p.ends_with(".lnk") || p.contains(r"\.") || p.contains(r"\node_modules\") || p.contains(r"\AppData\") || p.contains(r"\$Recycle.Bin\");
        let name_of = |p: &str| Path::new(p).file_name().map(|n| n.to_string_lossy().into_owned());
        let folder_of = |p: &str| Path::new(p).parent().unwrap_or(Path::new("")).to_string_lossy().into_owned();
        let mut files: Vec<_> = named(&query).into_iter().filter_map(|(p, _)| {
            let name = name_of(&p).filter(|_| !noise(&p))?;
            Some((score(&name, &query)? / 1000, name, p))
        }).collect();
        files.sort_by_key(|f| f.0); // Estable: a igual parecido, el más reciente.
        let room = if smart.is_some() { 3 } else { MAX - 1 - hits.len().min(MAX - 1) };
        for (_, name, path) in files.into_iter().take(room) {
            hits.push(Hit { kind: Kind::File, name, detail: folder_of(&path), path, icon: None });
        }
        let mut note = String::new();
        if let Some(a) = &smart {
            let mut files = asked(a, &now);
            files.retain(|f| !noise(&f.0));
            let size = bytes(files.iter().map(|f| f.1).sum());
            note = match files.len() {
                0 => tr("ningún archivo", "no files").into(),
                1 => say!("1 archivo · {size}", "1 file · {size}"),
                n if n >= COUNTED => say!("más de {n} archivos · {size}", "more than {n} files · {size}"),
                n => say!("{n} archivos · {size}", "{n} files · {size}"),
            };
            if a.count {
                hits.insert(0, Hit { kind: Kind::Sum, name: note.clone(), detail: tr("En total. Enter para copiar", "In total. Press Enter to copy").into(), path: note.clone(), icon: None });
            }
            files.retain(|f| !hits.iter().any(|h| h.path == f.0));
            for (path, size) in files.into_iter().take(MANY) {
                let Some(name) = name_of(&path) else { continue };
                hits.push(Hit { kind: Kind::File, name, detail: format!("{}  ·  {}", bytes(size), folder_of(&path)), path, icon: None });
            }
        }
        if hits.is_empty() || plain {
            let path = format!("https://www.google.com/search?q={}", encode(&query));
            hits.push(Hit { kind: Kind::Web, name: say!("Buscar “{query}” en la web", "Search the web for “{query}”"), detail: tr("Se abre en tu navegador", "Opens in your browser").into(), path, icon: None });
        }
        // Igual que con las apps: primero la lista y luego los iconos, por tandas.
        for i in 0..hits.len() {
            if i % MAX == 0 {
                publish(Found { query: query.clone(), hits: hits.clone(), note: note.clone(), done: true });
                next = rx.try_recv().ok();
                if next.is_some() {
                    break;
                }
            }
            if hits[i].kind == Kind::File && hits[i].icon.is_none() {
                hits[i] = with_icon(hits[i].clone());
            }
        }
        if next.is_none() {
            publish(Found { query, hits, note, done: true });
        }
    }
}

/// La hora local (segundos desde 1970) y cuánto le lleva a la universal.
struct Now {
    local: i64,
    ahead: i64,
}

impl Now {
    /// ponytail: la diferencia de hoy vale para todo el año; con horario de verano puede fallar en una hora.
    fn get() -> Self {
        let t = unsafe { GetLocalTime() };
        let local = query::days(t.wYear as i64, t.wMonth as i64, t.wDay as i64) * 86400 + t.wHour as i64 * 3600 + t.wMinute as i64 * 60;
        let utc = shell::now() / 10_000_000 - 11_644_473_600;
        Self { local, ahead: (local - utc + 450).div_euclid(900) * 900 }
    }
}

/// Carpeta número `i` de `PLACES`.
pub fn folder(i: usize) -> Option<PathBuf> {
    let id = [FOLDERID_Desktop, FOLDERID_Documents, FOLDERID_Downloads, FOLDERID_Pictures, FOLDERID_Music, FOLDERID_Videos][i];
    known_folder(&id)
}

pub fn known_folder(id: &windows::core::GUID) -> Option<PathBuf> {
    owned(unsafe { SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None) }).map(PathBuf::from)
}

fn disks() -> Vec<Hit> {
    let mask = unsafe { GetLogicalDrives() };
    let one = |i: u32| {
        let path = format!("{}:\\", (b'A' + i as u8) as char);
        let (root, mut free, mut total) = (shell::wide(&path), 0, 0);
        unsafe {
            if GetDriveTypeW(PCWSTR(root.as_ptr())) != 3 {
                return None; // Solo discos fijos: uno de red puede tardar en responder.
            }
            GetDiskFreeSpaceExW(PCWSTR(root.as_ptr()), Some(&mut free), Some(&mut total), None).ok()?;
        }
        let used = 100 - free * 100 / total.max(1);
        let name = say!("{} libres en el disco {}", "{} free on drive {}", bytes(free), &path[..2]);
        Some(Hit { kind: Kind::File, name, detail: say!("{used} % ocupado de {}", "{used}% used of {}", bytes(total)), path, icon: None })
    };
    (0..26).filter(|i| mask >> i & 1 == 1).filter_map(one).collect()
}

fn tidy_hit(place: &str, dir: &Path) -> Hit {
    let plan = tidy::plan(dir, lang::en());
    let mut counts: Vec<(&str, usize)> = vec![];
    for (_, kind) in &plan {
        match counts.iter_mut().find(|c| c.0 == *kind) {
            Some(c) => c.1 += 1,
            None => counts.push((kind, 1)),
        }
    }
    counts.sort_by_key(|c| std::cmp::Reverse(c.1));
    let counts: Vec<_> = counts.iter().map(|(k, n)| say!("{n} en {k}", "{n} in {k}")).collect();
    let (name, detail, path) = if plan.is_empty() {
        (say!("{place} ya está en orden", "{place} is already tidy"), tr("No hay archivos sueltos", "There are no loose files").into(), String::new())
    } else {
        (say!("Ordenar {place} en carpetas por tipo", "Sort {place} into folders by type"), counts.join(", "), dir.to_string_lossy().into_owned())
    };
    Hit { kind: Kind::Tidy, name, detail, path, icon: None }
}

/// De una foto se muestra la foto.
pub fn picture(path: &str) -> bool {
    let ext = path.rsplit('.').next().unwrap_or("").to_lowercase();
    TYPES[0].2.split(' ').any(|e| e == ext)
}

fn owned(p: Result<PWSTR>) -> Option<String> {
    unsafe {
        let p = p.ok()?;
        let s = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as *const _));
        s
    }
}

/// Todo lo que sale en el menú Inicio: nombre y cómo abrirlo.
pub fn installed() -> Vec<(String, String)> {
    let mut apps = vec![];
    let mut read = || unsafe {
        let folder: IShellItem = SHCreateItemFromParsingName(w!("shell:AppsFolder"), None)?;
        let list: IEnumShellItems = folder.BindToHandler(None, &BHID_EnumItems)?;
        let mut one = [None];
        while list.Next(&mut one, None).is_ok() {
            let Some(i) = one[0].take() else { break };
            if let (Some(name), Some(id)) = (owned(i.GetDisplayName(SIGDN_NORMALDISPLAY)), owned(i.GetDisplayName(SIGDN_PARENTRELATIVEPARSING))) {
                apps.push((name, format!(r"shell:AppsFolder\{id}")));
            }
        }
        Ok::<_, Error>(())
    };
    let _ = read();
    apps
}

fn quoted(words: &[String]) -> String {
    words.iter().map(|w| format!("\"{w}*\"")).collect::<Vec<_>>().join(" AND ")
}

/// Archivos y carpetas con ese nombre, del más reciente al más viejo.
fn named(query: &str) -> Vec<(String, u64)> {
    // Solo letras y números: nada de lo escrito puede salirse de la consulta.
    let words: Vec<String> = query.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(String::from).collect();
    if words.is_empty() {
        return vec![];
    }
    let sql = format!("SCOPE='file:' AND CONTAINS(System.FileName, '{}') ORDER BY System.DateModified DESC", quoted(&words));
    known(100, &sql).unwrap_or_else(|| walk((0..PLACES.len()).filter_map(folder).collect(), 200, |name, _| score(name, query).is_some()))
}

/// Archivos que cumplen lo pedido, en orden.
fn asked(a: &Ask, now: &Now) -> Vec<(String, u64)> {
    let place = a.place.and_then(folder);
    let scope = place.as_ref().map_or(String::new(), |p| p.to_string_lossy().replace('\\', "/").replace('\'', "''"));
    let mut sql = format!("SCOPE='file:{scope}' AND System.ItemType <> 'Directory'");
    if !a.exts.is_empty() {
        let any: Vec<_> = a.exts.iter().map(|e| format!("System.FileExtension = '.{e}'")).collect();
        sql += &format!(" AND ({})", any.join(" OR "));
    }
    for (op, t) in [(">=", a.since), ("<", a.until)] {
        if let Some(t) = t.map(|t| t - now.ahead) {
            let ((y, m, d), s) = (query::date(t.div_euclid(86400)), t.rem_euclid(86400));
            sql += &format!(" AND System.DateModified {op} '{y}-{m:02}-{d:02} {:02}:{:02}:00'", s / 3600, s / 60 % 60);
        }
    }
    if a.min > 0 {
        sql += &format!(" AND System.Size >= {}", a.min);
    }
    if a.max < u64::MAX {
        sql += &format!(" AND System.Size <= {}", a.max);
    }
    if !a.words.is_empty() {
        sql += &format!(" AND CONTAINS(System.FileName, '{}')", quoted(&a.words));
    }
    if !a.inside.is_empty() {
        sql += &format!(" AND CONTAINS(System.Search.Contents, '{}')", quoted(&a.inside));
    }
    sql += if a.largest { " ORDER BY System.Size DESC" } else { " ORDER BY System.DateModified DESC" };
    known(COUNTED, &sql).unwrap_or_else(|| {
        if !a.inside.is_empty() {
            return vec![]; // ponytail: el contenido solo se busca con el índice de Windows encendido.
        }
        let roots = place.map_or_else(|| (0..PLACES.len()).filter_map(folder).collect(), |p| vec![p]);
        let time = |m: &fs::Metadata| m.modified().ok().and_then(|t| Some(t.duration_since(UNIX_EPOCH).ok()?.as_secs() as i64)).unwrap_or(0);
        let mut found = vec![];
        walk(roots, COUNTED, |name, f| {
            // En Windows esto no toca el disco: viene con la lista de la carpeta.
            let Some(m) = f.metadata().ok().filter(|m| m.is_file() && a.matches(name, m.len(), time(m) + now.ahead)) else { return false };
            found.push((if a.largest { m.len() as i64 } else { time(&m) }, f.path().to_string_lossy().into_owned(), m.len()));
            true
        });
        found.sort_by_key(|f| -f.0);
        found.into_iter().map(|f| (f.1, f.2)).collect()
    })
}

/// Lo que sabe el índice. Si no sabe nada puede que esté apagado, a medio hacer
/// o que no cubra esa carpeta: toca mirar en el disco.
fn known(top: usize, filter: &str) -> Option<Vec<(String, u64)>> {
    indexed(top, filter).ok().filter(|v| !v.is_empty())
}

/// Rutas y tamaños según el índice de búsqueda de Windows.
fn indexed(top: usize, filter: &str) -> Result<Vec<(String, u64)>> {
    let sql = format!("SELECT TOP {top} System.ItemUrl, System.Size FROM SYSTEMINDEX WHERE {filter}");
    unsafe {
        let db: IDispatch = CoCreateInstance(&CLSIDFromProgID(w!("ADODB.Connection"))?, None, CLSCTX_INPROC_SERVER)?;
        call(&db, w!("Open"), vec!["Provider=Search.CollatorDSO;Extended Properties='Application=Windows';".into()])?;
        let rows = IDispatch::try_from(&call(&db, w!("Execute"), vec![sql.as_str().into()])?)?;
        // Sin filas, GetString falla: no hay resultados, pero el índice responde.
        let text = call(&rows, w!("GetString"), vec![2i32.into(), (-1i32).into(), "\t".into(), "\n".into(), "".into()]);
        let text = text.and_then(|t| BSTR::try_from(&t)).map(|t| t.to_string()).unwrap_or_default();
        // `file:C:/Users/…`: la ruta "bonita" viene traducida y no se puede abrir.
        Ok(text.lines().filter_map(|l| l.strip_prefix("file:")?.split_once('\t')).map(|(p, n)| (p.trim_start_matches("///").replace('/', "\\"), n.parse().unwrap_or(0))).collect())
    }
}

/// Llama a un método de un objeto de automatización, o lee una propiedad.
pub unsafe fn call(object: &IDispatch, method: PCWSTR, mut args: Vec<VARIANT>) -> Result<VARIANT> {
    let (mut id, mut out) = (0, VARIANT::default());
    args.reverse();
    let p = DISPPARAMS { rgvarg: args.as_mut_ptr(), cArgs: args.len() as u32, ..Default::default() };
    unsafe {
        object.GetIDsOfNames(&GUID::zeroed(), &method, 1, 0x400, &mut id)?;
        object.Invoke(id, &GUID::zeroed(), 0x400, DISPATCH_METHOD | DISPATCH_PROPERTYGET, &p, Some(&mut out), None, None)?;
    }
    Ok(out)
}

/// Sin el índice de Windows (hay quien lo apaga), se recorren las carpetas del usuario.
/// ponytail: tope de un segundo por búsqueda; con muchísimos archivos no llega a todos.
fn walk(mut dirs: Vec<PathBuf>, max: usize, mut wanted: impl FnMut(&str, &fs::DirEntry) -> bool) -> Vec<(String, u64)> {
    let end = Instant::now() + Duration::from_secs(1);
    let mut out = vec![];
    // Por niveles: lo que está más a mano sale primero.
    while !dirs.is_empty() {
        for d in std::mem::take(&mut dirs) {
            for f in fs::read_dir(d).into_iter().flatten().flatten() {
                let name = f.file_name().to_string_lossy().into_owned();
                if name.starts_with('.') || name == "node_modules" {
                    continue;
                }
                if wanted(&name, &f) {
                    out.push((f.path().to_string_lossy().into_owned(), 0));
                }
                if f.file_type().is_ok_and(|t| t.is_dir()) {
                    dirs.push(f.path());
                }
            }
            if Instant::now() > end || out.len() >= max {
                return out;
            }
        }
    }
    out
}
