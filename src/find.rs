//! Busca apps y archivos en un hilo aparte: escribir nunca espera por el disco.

use crate::{draw::Img, query::{calc, encode, score}, shell};
use std::{collections::HashMap, fs, path::{Path, PathBuf}, sync::{Arc, Mutex, mpsc::{Receiver, RecvTimeoutError, Sender, channel}}, thread, time::{Duration, Instant}};
use windows::{
    Win32::{
        Foundation::*,
        System::{Com::*, Variant::VARIANT},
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
    /// Ya no van a llegar más.
    pub done: bool,
}

pub struct Finder {
    tx: Sender<String>,
    found: Arc<Mutex<Found>>,
}

/// Resultados que caben, contando el de la web.
pub const MAX: usize = 8;

impl Finder {
    /// `n`: tamaño de los iconos. Con cada resultado envía `msg` a `hwnd`.
    pub fn new(hwnd: HWND, msg: u32, n: i32) -> Self {
        let (tx, rx) = channel();
        let found = Arc::new(Mutex::new(Found::default()));
        let (out, hwnd) = (found.clone(), hwnd.0 as isize);
        thread::spawn(move || {
            let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) };
            work(&rx, n, |f| {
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

fn work(rx: &Receiver<String>, n: i32, publish: impl Fn(Found)) {
    let mut apps: Vec<(String, String)> = vec![];
    let mut icons: HashMap<String, Option<Arc<Img>>> = HashMap::new();
    let mut listed: Option<Instant> = None;
    let mut next = None;
    loop {
        let Some(mut query) = next.take().or_else(|| rx.recv().ok()) else { return };
        // Solo importa lo último que se escribió.
        while let Ok(q) = rx.try_recv() {
            query = q;
        }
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
        if let Some(v) = calc(&query) {
            hits.push(Hit { kind: Kind::Sum, name: format!("= {v}"), detail: "Enter para copiar".into(), path: v, icon: None });
        }
        let mut found: Vec<_> = apps.iter().filter_map(|a| Some((score(&a.0, &query)?, a))).collect();
        found.sort();
        hits.extend(found.into_iter().take(4).map(|(_, (name, path))| {
            let icon = icons.get(path).cloned().flatten();
            Hit { kind: Kind::App, name: name.clone(), detail: "Aplicación".into(), path: path.clone(), icon }
        }));
        // Primero los nombres: sacar un icono por primera vez toma su tiempo.
        publish(Found { query: query.clone(), hits: hits.clone(), done: false });
        let mut with_icon = |mut h: Hit| {
            h.icon = icons.entry(h.path.clone()).or_insert_with(|| shell::icon(&h.path, n, false).map(Arc::new)).clone();
            h
        };
        hits = hits.into_iter().map(|h| if h.kind == Kind::App { with_icon(h) } else { h }).collect();
        publish(Found { query: query.clone(), hits: hits.clone(), done: false });

        // Los archivos esperan a una pausa al escribir.
        match rx.recv_timeout(Duration::from_millis(80)) {
            Ok(q) => {
                next = Some(q);
                continue;
            }
            Err(RecvTimeoutError::Disconnected) => return,
            Err(RecvTimeoutError::Timeout) => {}
        }
        let mut files: Vec<_> = indexed(&query).unwrap_or_else(|_| walk(&query)).into_iter().filter_map(|p| {
            let name = Path::new(&p).file_name()?.to_string_lossy().into_owned();
            // Los accesos directos ya están entre las apps.
            let noise = name.ends_with(".lnk") || p.contains(r"\AppData\") || p.contains(r"\$Recycle.Bin\");
            (!noise).then_some((score(&name, &query)? / 1000, name, p))
        }).collect();
        files.sort_by_key(|f| f.0); // Estable: a igual parecido, el más reciente.
        for (_, name, path) in files.into_iter().take(MAX - 1 - hits.len()) {
            let detail = Path::new(&path).parent().unwrap_or(Path::new("")).to_string_lossy().into_owned();
            hits.push(with_icon(Hit { kind: Kind::File, name, detail, path, icon: None }));
        }
        let path = format!("https://www.google.com/search?q={}", encode(&query));
        hits.push(Hit { kind: Kind::Web, name: format!("Buscar “{query}” en la web"), detail: "Se abre en tu navegador".into(), path, icon: None });
        publish(Found { query, hits, done: true });
    }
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
fn installed() -> Vec<(String, String)> {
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

/// Archivos según el índice de búsqueda de Windows, del más reciente al más viejo.
fn indexed(query: &str) -> Result<Vec<String>> {
    // Solo letras y números: nada de lo escrito puede salirse de la consulta.
    let words: Vec<String> = query.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(|w| format!("\"{w}*\"")).collect();
    if words.is_empty() {
        return Ok(vec![]);
    }
    let sql = format!(
        "SELECT TOP 100 System.ItemUrl FROM SYSTEMINDEX WHERE SCOPE='file:' AND CONTAINS(System.FileName, '{}') ORDER BY System.DateModified DESC",
        words.join(" AND "),
    );
    unsafe {
        let db: IDispatch = CoCreateInstance(&CLSIDFromProgID(w!("ADODB.Connection"))?, None, CLSCTX_INPROC_SERVER)?;
        call(&db, w!("Open"), vec!["Provider=Search.CollatorDSO;Extended Properties='Application=Windows';".into()])?;
        let rows = IDispatch::try_from(&call(&db, w!("Execute"), vec![sql.as_str().into()])?)?;
        // Sin filas, GetString falla: no hay resultados, pero el índice responde.
        let text = call(&rows, w!("GetString"), vec![2i32.into(), (-1i32).into(), "".into(), "\n".into(), "".into()]);
        let text = text.and_then(|t| BSTR::try_from(&t)).map(|t| t.to_string()).unwrap_or_default();
        // `file:C:/Users/…`: la ruta "bonita" viene traducida y no se puede abrir.
        Ok(text.lines().filter_map(|l| l.strip_prefix("file:")).map(|l| l.trim_start_matches("///").replace('/', "\\")).collect())
    }
}

/// Llama a un método de un objeto de automatización.
unsafe fn call(object: &IDispatch, method: PCWSTR, mut args: Vec<VARIANT>) -> Result<VARIANT> {
    let (mut id, mut out) = (0, VARIANT::default());
    args.reverse();
    let p = DISPPARAMS { rgvarg: args.as_mut_ptr(), cArgs: args.len() as u32, ..Default::default() };
    unsafe {
        object.GetIDsOfNames(&GUID::zeroed(), &method, 1, 0x400, &mut id)?;
        object.Invoke(id, &GUID::zeroed(), 0x400, DISPATCH_METHOD, &p, Some(&mut out), None, None)?;
    }
    Ok(out)
}

/// Sin el índice de Windows (hay quien lo apaga), se recorren las carpetas del usuario.
/// ponytail: tope de un segundo por búsqueda; con muchísimos archivos no llega a todos.
fn walk(query: &str) -> Vec<String> {
    let end = Instant::now() + Duration::from_secs(1);
    let mut dirs: Vec<PathBuf> = [FOLDERID_Desktop, FOLDERID_Documents, FOLDERID_Downloads, FOLDERID_Pictures, FOLDERID_Music, FOLDERID_Videos]
        .iter()
        .filter_map(|id| owned(unsafe { SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None) }).map(PathBuf::from))
        .collect();
    let mut out = vec![];
    // Por niveles: lo que está más a mano sale primero.
    while !dirs.is_empty() {
        for d in std::mem::take(&mut dirs) {
            for f in fs::read_dir(d).into_iter().flatten().flatten() {
                let name = f.file_name().to_string_lossy().into_owned();
                if name.starts_with('.') || name == "node_modules" {
                    continue;
                }
                if score(&name, query).is_some() {
                    out.push(f.path().to_string_lossy().into_owned());
                }
                if f.file_type().is_ok_and(|t| t.is_dir()) {
                    dirs.push(f.path());
                }
            }
            if Instant::now() > end || out.len() > 200 {
                return out;
            }
        }
    }
    out
}
