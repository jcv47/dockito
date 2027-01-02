//! Bajar un archivo en varias partes a la vez, con pausa y sin perder lo que iba. Las conexiones las hace el `curl.exe`
//! que trae Windows, como en `update`: aquí no hay HTTP ni TLS. El enlace y el nombre los pone otro, así que no se cree
//! en ellos: solo http y https, el nombre se limpia, nunca se pisa un archivo ni se abre lo bajado, y queda con la marca
//! de «bajado de internet» para que Windows avise antes de abrir un programa.

use crate::unpack::{fresh, long, safe};
use std::{fs, io::{BufRead, BufReader, ErrorKind, Read}, path::{Path, PathBuf}, process::{Child, ChildStdout, Command, Stdio}, sync::{Mutex, atomic::{AtomicBool, Ordering::Relaxed}}, time::Duration};

/// La primera parte. Con su respuesta se sabe cuánto pesa todo y si se puede partir.
const FIRST: u64 = 8 << 20;
/// Conexiones a la vez por archivo: más que eso muchos sitios lo toman a mal.
const HANDS: usize = 4;

#[derive(Debug, Clone, PartialEq)]
pub enum Why {
    /// No es un enlace http o https.
    Link,
    /// Es una página, no un archivo.
    Page,
    Gone,
    /// Pide entrar con una cuenta, o no deja.
    Denied,
    /// El sitio falló, con su código.
    Server(u32),
    /// No hay conexión, o se cortó.
    Net,
    /// El certificado del sitio no es válido.
    Cert,
    /// El archivo cambió a medio bajar.
    Changed,
    Disk(String),
    Stopped,
}

#[derive(Debug, Clone, PartialEq)]
pub enum State {
    Waiting,
    Going,
    Paused,
    Done,
    Failed(Why),
}

#[derive(Debug, Clone)]
pub struct Facts {
    pub state: State,
    pub name: String,
    /// Dónde va quedando, o donde quedó.
    pub path: PathBuf,
    pub size: Option<u64>,
    /// Si el sitio deja seguir desde donde iba.
    pub ranged: bool,
    tag: String,
    /// Lo que ya hay de cada parte.
    done: Vec<u64>,
    busy: Vec<bool>,
}

pub struct Job {
    pub url: String,
    dir: PathBuf,
    facts: Mutex<Facts>,
    stop: AtomicBool,
}

/// Dónde empieza y termina cada parte.
fn part(i: usize, size: u64) -> (u64, u64) {
    let step = FIRST.max(size.saturating_sub(FIRST).div_ceil(64));
    let at = |i: usize| if i == 0 { 0 } else { (FIRST + (i as u64 - 1) * step).min(size) };
    (at(i), at(i + 1))
}

fn parts(size: u64) -> usize {
    (1..).find(|i| part(*i, size).0 >= size).unwrap_or(1)
}

/// El enlace, si sirve: http o https, con un sitio, y sin nada que no sea de un enlace.
pub fn link(text: &str) -> Option<String> {
    let t = text.trim();
    let low = t.get(..8)?.to_ascii_lowercase();
    let rest = low.starts_with("https://").then(|| &t[8..]).or_else(|| low.starts_with("http://").then(|| &t[7..]))?;
    let host = rest.split(['/', '?', '#']).next()?;
    let fine = !host.is_empty() && !host.starts_with(['.', ':']) && t.len() < 8000 && !t.contains(|c: char| c.is_whitespace() || c.is_control() || "<>\"\\^`{|}".contains(c));
    fine.then(|| t.split('#').next().unwrap_or(t).to_string())
}

/// El sitio de un enlace, para mostrarlo. Sin usuario ni puerto.
pub fn host(url: &str) -> &str {
    let rest = url.split_once("://").map_or(url, |r| r.1);
    let all = rest.split(['/', '?', '#']).next().unwrap_or(rest);
    let all = all.rsplit('@').next().unwrap_or(all);
    all.split(':').next().unwrap_or(all).trim_start_matches("www.")
}

fn unescape(t: &str) -> String {
    let (b, mut out, mut i) = (t.as_bytes(), vec![], 0);
    while i < b.len() {
        let hex = (b[i] == b'%').then(|| t.get(i + 1..i + 3).filter(|h| h.bytes().all(|c| c.is_ascii_hexdigit())).and_then(|h| u8::from_str_radix(h, 16).ok())).flatten();
        out.push(hex.unwrap_or(b[i]));
        i += if hex.is_some() { 3 } else { 1 };
    }
    String::from_utf8(out).unwrap_or_else(|e| e.into_bytes().iter().map(|b| *b as char).collect())
}

/// El nombre que dice la cabecera Content-Disposition.
fn called(head: &str) -> Option<String> {
    let low = head.to_ascii_lowercase();
    // La forma nueva manda: trae las tildes.
    if let Some(i) = low.find("filename*=") {
        let v = head[i + 10..].split(';').next()?.trim().trim_matches('"');
        let name = v.splitn(3, '\'').last()?;
        if !name.is_empty() {
            return Some(unescape(name));
        }
    }
    let v = head[low.find("filename=")? + 9..].trim_start();
    let v = match v.strip_prefix('"') {
        Some(q) => q.split('"').next()?,
        None => v.split(';').next()?.trim(),
    };
    (!v.is_empty()).then(|| unescape(v))
}

/// El nombre con que queda: nunca trae carpetas ni nada raro.
fn name(said: Option<&str>, url: &str) -> String {
    let rest = url.split_once("://").map_or(url, |r| r.1);
    let last = rest.split(['?', '#']).next().and_then(|p| p.split_once('/')).and_then(|p| p.1.rsplit('/').find(|s| !s.is_empty())).map(unescape);
    let clean = |t: &str| {
        let t = safe(t.rsplit(['/', '\\']).next()?)?.to_string_lossy().into_owned();
        // Con el «.part» y un « (2)» tiene que caber en lo que acepta Windows.
        let (stem, ext) = t.rsplit_once('.').filter(|e| !e.0.is_empty() && e.1.len() <= 12).unwrap_or((&t, ""));
        let stem: String = stem.chars().take(120).collect();
        Some(if ext.is_empty() { stem } else { format!("{stem}.{ext}") })
    };
    said.and_then(clean).or_else(|| last.as_deref().and_then(clean)).unwrap_or_else(|| "descarga".into())
}

#[derive(Debug, Default, PartialEq)]
struct Head {
    code: u32,
    /// Lo que pesa todo el archivo.
    size: Option<u64>,
    tag: String,
    kind: String,
    said: Option<String>,
    /// A dónde mandó el sitio, si mandó a otra parte: ahí suele estar el nombre bueno.
    went: Option<String>,
}

/// Lee las cabeceras; las de las redirecciones se saltan.
fn head(r: &mut impl BufRead) -> Option<Head> {
    let mut went = None;
    loop {
        let (mut h, mut total) = (Head { went: went.take(), ..Default::default() }, 0);
        let (mut length, mut range, mut when) = (None, None, String::new());
        loop {
            let mut line = vec![];
            total += r.by_ref().take(16 << 10).read_until(b'\n', &mut line).ok()?;
            if line.is_empty() || total > 128 << 10 {
                return None;
            }
            let line = String::from_utf8_lossy(&line);
            let line = line.trim_end();
            if line.is_empty() {
                break;
            }
            if h.code == 0 {
                h.code = line.strip_prefix("HTTP/")?.split(' ').nth(1)?.parse().ok()?;
                continue;
            }
            let Some((k, v)) = line.split_once(':') else { continue };
            let v = v.trim();
            match &*k.to_ascii_lowercase() {
                "content-length" => length = v.parse().ok(),
                "content-range" => range = v.rsplit('/').next().and_then(|t| t.parse().ok()),
                // Una etiqueta débil no sirve para seguir a medias.
                "etag" if !v.starts_with("W/") => h.tag = v.into(),
                "last-modified" => when = v.into(),
                "location" => h.went = Some(if v.contains("://") { v.into() } else { format!("://sitio/{v}") }),
                "content-type" => h.kind = v.to_ascii_lowercase(),
                "content-disposition" => h.said = called(v),
                _ => {}
            }
        }
        if h.code >= 400 || (200..300).contains(&h.code) {
            h.size = if h.code == 206 { range } else { length };
            if h.tag.is_empty() {
                h.tag = when;
            }
            return Some(h);
        }
        went = h.went;
    }
}

/// Una conexión. Al soltarla, se corta.
struct Pipe(Child, BufReader<ChildStdout>);

impl Drop for Pipe {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

impl Pipe {
    fn open(url: &str, range: Option<(u64, Option<u64>)>, tag: &str) -> Result<(Self, Head), Why> {
        let root = std::env::var_os("WINDIR").map(PathBuf::from);
        let mut c = Command::new(root.map_or("curl".into(), |w| w.join(r"System32\curl.exe")));
        // Un enlace seguro no puede terminar en uno que no lo es.
        let next = if url.get(..6).is_some_and(|u| u.eq_ignore_ascii_case("https:")) { "=https" } else { "=http,https" };
        // -q: sin los ajustes de curl que haya en el PC. Treinta segundos sin que llegue nada es que se cortó.
        c.args(["-q", "-gsLiN", "--proto", "=http,https", "--proto-redir", next, "--max-redirs", "10", "--connect-timeout", "20", "--speed-limit", "1", "--speed-time", "30", "--suppress-connect-headers", "-A", concat!("Dockito/", env!("CARGO_PKG_VERSION"))]);
        if let Some((a, b)) = range {
            c.arg("-r").arg(format!("{a}-{}", b.map_or(String::new(), |b| b.to_string())));
            if !tag.is_empty() {
                c.arg("-H").arg(format!("If-Range: {tag}"));
            }
        }
        #[cfg(windows)]
        std::os::windows::process::CommandExt::creation_flags(&mut c, 0x0800_0000);
        let mut child = c.arg("--url").arg(url).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().map_err(|_| Why::Net)?;
        let out = child.stdout.take().ok_or(Why::Net)?;
        let mut p = Pipe(child, BufReader::with_capacity(128 << 10, out));
        match head(&mut p.1) {
            Some(h) => Ok((p, h)),
            None => Err(match p.0.wait().ok().and_then(|s| s.code()) { Some(51 | 58 | 60 | 77 | 91) => Why::Cert, Some(1 | 3) => Why::Link, _ => Why::Net }),
        }
    }
}

fn refused(code: u32) -> Why {
    match code { 404 | 410 => Why::Gone, 401 | 403 | 407 => Why::Denied, c => Why::Server(c) }
}

fn disk(e: std::io::Error) -> Why {
    Why::Disk(e.to_string())
}

fn write_at(f: &fs::File, b: &[u8], at: u64) -> std::io::Result<()> {
    #[cfg(unix)]
    return std::os::unix::fs::FileExt::write_all_at(f, b, at);
    #[cfg(windows)]
    {
        let (mut b, mut at) = (b, at);
        while !b.is_empty() {
            let n = std::os::windows::fs::FileExt::seek_write(f, b, at)?;
            if n == 0 {
                return Err(ErrorKind::WriteZero.into());
            }
            (b, at) = (&b[n..], at + n as u64);
        }
        Ok(())
    }
}

impl Job {
    pub fn new(url: String, dir: PathBuf) -> Self {
        let facts = Facts { state: State::Waiting, name: name(None, &url), path: PathBuf::new(), size: None, ranged: false, tag: String::new(), done: vec![], busy: vec![] };
        Self { url, dir, facts: Mutex::new(facts), stop: AtomicBool::new(false) }
    }

    pub fn facts(&self) -> Facts {
        self.facts.lock().unwrap().clone()
    }

    pub fn set(&self, s: State) {
        self.facts.lock().unwrap().state = s;
    }

    pub fn pause(&self) {
        self.stop.store(true, Relaxed);
        let mut f = self.facts.lock().unwrap();
        if f.state == State::Waiting {
            f.state = State::Paused;
        }
    }

    /// Lo deja en la fila otra vez, si ya paró.
    pub fn again(&self) {
        let mut f = self.facts.lock().unwrap();
        if matches!(f.state, State::Paused | State::Failed(_)) {
            self.stop.store(false, Relaxed);
            f.state = State::Waiting;
        }
    }

    /// Borra lo que iba a medias. Lo terminado no se toca.
    pub fn forget(&self) {
        let f = self.facts.lock().unwrap();
        if f.state != State::Done && !f.path.as_os_str().is_empty() {
            let _ = fs::remove_file(long(&f.path));
        }
    }

    /// Lo baja, y no vuelve hasta que termina, falla o se pausa. El estado queda en `facts`.
    pub fn run(&self) {
        self.set(State::Going);
        let mut end = self.once();
        // Cambió en el sitio desde que empezó: lo que había no sirve. Una vez más, desde cero.
        if end == Err(Why::Changed) {
            self.forget();
            self.clear();
            end = self.once();
        }
        self.set(match end { Ok(()) => State::Done, Err(Why::Stopped) => State::Paused, Err(w) => State::Failed(w) });
    }

    fn clear(&self) {
        let mut f = self.facts.lock().unwrap();
        (f.path, f.size, f.ranged, f.done, f.busy) = (PathBuf::new(), None, false, vec![], vec![]);
        f.tag.clear();
    }

    fn stopped(&self) -> Result<(), Why> {
        if self.stop.load(Relaxed) { Err(Why::Stopped) } else { Ok(()) }
    }

    /// Espera antes de otro intento, cada vez más.
    fn rest(&self, tries: u32) -> Result<(), Why> {
        for _ in 0..(5 << tries.min(6)) {
            self.stopped()?;
            std::thread::sleep(Duration::from_millis(100));
        }
        Ok(())
    }

    fn once(&self) -> Result<(), Why> {
        let (started, path) = { let f = self.facts.lock().unwrap(); (f.ranged && !f.done.is_empty(), f.path.clone()) };
        let old = started.then(|| fs::OpenOptions::new().write(true).open(long(&path)).ok()).flatten();
        let (file, first) = match old {
            Some(f) => (f, None),
            None => {
                self.forget();
                self.clear();
                let (file, pipe) = self.start()?;
                (file, Some(pipe))
            }
        };
        if !self.facts.lock().unwrap().ranged {
            return self.whole(file, first);
        }
        let first = Mutex::new(first);
        let ends: Vec<_> = std::thread::scope(|s| {
            let all: Vec<_> = (0..HANDS).map(|i| {
                let (file, first) = (&file, &first);
                // La que ya está abierta es la de la primera parte.
                let mine = if i == 0 { first.lock().unwrap().take() } else { None };
                let claimed = if mine.is_some() { Some(0) } else { None };
                if claimed.is_some() {
                    self.facts.lock().unwrap().busy[0] = true;
                }
                s.spawn(move || self.work(file, mine, claimed))
            }).collect();
            all.into_iter().map(|h| h.join().unwrap_or(Err(Why::Net))).collect()
        });
        self.stopped()?;
        if self.left() == Some(0) {
            return self.finish(file);
        }
        let bad = ends.into_iter().filter_map(Result::err);
        // Lo que no se arregla volviendo a intentar, primero.
        Err(bad.max_by_key(|w| match w { Why::Changed => 3, Why::Disk(_) => 2, Why::Net => 0, _ => 1 }).unwrap_or(Why::Net))
    }

    fn left(&self) -> Option<u64> {
        let f = self.facts.lock().unwrap();
        f.size.map(|s| s.saturating_sub(f.done.iter().sum()))
    }

    /// La primera conexión: qué es, cómo se llama, y el archivo donde va a ir quedando.
    fn start(&self) -> Result<(fs::File, Pipe), Why> {
        let url = link(&self.url).ok_or(Why::Link)?;
        let mut tries = 0;
        let (pipe, h) = loop {
            self.stopped()?;
            let got = Pipe::open(&url, Some((0, Some(FIRST - 1))), "").and_then(|g| match g.1.code {
                // Vacío, o no entiende de partes.
                416 => Pipe::open(&url, None, ""),
                _ => Ok(g),
            });
            let w = match got {
                Ok((p, h)) if h.code < 400 => break (p, h),
                Ok((_, h)) => refused(h.code),
                Err(w) => w,
            };
            // Solo se insiste en lo que puede ser de un momento.
            if tries == 2 || !matches!(w, Why::Net | Why::Server(429 | 500..)) {
                return Err(w);
            }
            tries += 1;
            self.rest(tries)?;
        };
        // De los dos enlaces, el que termina en algo con extensión.
        let last = h.went.as_deref().filter(|w| name(None, w).contains('.')).unwrap_or(&url);
        let name = name(h.said.as_deref(), last);
        if h.said.is_none() && h.kind.starts_with("text/html") && !name.to_lowercase().ends_with(".html") && !name.to_lowercase().ends_with(".htm") {
            return Err(Why::Page);
        }
        fs::create_dir_all(long(&self.dir)).map_err(disk)?;
        #[cfg(windows)]
        room(&self.dir, h.size.unwrap_or(0))?;
        let (path, file) = fresh(&self.dir.join(format!("{name}.part"))).map_err(disk)?;
        mark(&path, &url);
        let mut f = self.facts.lock().unwrap();
        f.ranged = h.code == 206 && h.size.is_some();
        let n = if f.ranged { parts(h.size.unwrap_or(0)) } else { 1 };
        (f.name, f.path, f.size, f.tag, f.done, f.busy) = (name, path, h.size, h.tag, vec![0; n], vec![false; n]);
        Ok((file, pipe))
    }

    /// Cuando el sitio no deja partirlo: de corrido, y si se corta hay que empezar otra vez.
    fn whole(&self, file: fs::File, pipe: Option<Pipe>) -> Result<(), Why> {
        let mut pipe = pipe.ok_or(Why::Net)?;
        self.pour(&file, &mut pipe, 0, 0, u64::MAX)?;
        // Con curl en cero, lo que llegó es todo.
        let fine = pipe.0.wait().is_ok_and(|s| s.success()) && self.left().is_none_or(|l| l == 0);
        if fine { self.finish(file) } else { Err(Why::Net) }
    }

    /// Una de las manos: toma partes hasta que no quedan.
    fn work(&self, file: &fs::File, mut pipe: Option<Pipe>, mut claimed: Option<usize>) -> Result<(), Why> {
        let mut tries = 0;
        loop {
            self.stopped()?;
            let Some((i, from, to, done)) = self.claim(claimed.take()) else { return Ok(()) };
            let end = self.piece(file, pipe.take(), i, from + done, to);
            let now = {
                let mut f = self.facts.lock().unwrap();
                f.busy[i] = false;
                f.done[i]
            };
            match end {
                Ok(()) => tries = 0,
                Err(w @ (Why::Stopped | Why::Changed | Why::Disk(_) | Why::Gone | Why::Cert | Why::Link)) => return Err(w),
                Err(w) => {
                    tries = if now > done { 1 } else { tries + 1 };
                    if tries > 5 {
                        return Err(w);
                    }
                    self.rest(tries)?;
                }
            }
        }
    }

    /// Una parte que nadie esté bajando: cuál, de dónde a dónde, y cuánto tiene ya.
    fn claim(&self, mine: Option<usize>) -> Option<(usize, u64, u64, u64)> {
        let mut f = self.facts.lock().unwrap();
        let size = f.size?;
        let open = |i: &usize| { let (a, b) = part(*i, size); !f.busy[*i] && f.done[*i] < b - a };
        let i = mine.or_else(|| (0..f.done.len()).find(open))?;
        f.busy[i] = true;
        let (a, b) = part(i, size);
        Some((i, a, b, f.done[i]))
    }

    fn piece(&self, file: &fs::File, pipe: Option<Pipe>, i: usize, at: u64, to: u64) -> Result<(), Why> {
        let mut pipe = match pipe {
            Some(p) => p,
            None => {
                let (tag, size) = { let f = self.facts.lock().unwrap(); (f.tag.clone(), f.size) };
                let (p, h) = Pipe::open(&self.url, Some((at, Some(to - 1))), &tag)?;
                match h.code {
                    206 if h.size == size => p,
                    // El archivo entero, u otro tamaño: ya no es el mismo.
                    200..300 | 416 => return Err(Why::Changed),
                    c => return Err(refused(c)),
                }
            }
        };
        self.pour(file, &mut pipe, i, at, to)?;
        let whole = { let f = self.facts.lock().unwrap(); let (a, b) = part(i, f.size.unwrap_or(0)); f.done[i] >= b - a };
        if whole { Ok(()) } else { Err(Why::Net) }
    }

    /// Pasa lo que llega al disco, sin pasarse de `to`.
    fn pour(&self, file: &fs::File, pipe: &mut Pipe, i: usize, mut at: u64, to: u64) -> Result<(), Why> {
        let mut b = vec![0u8; 128 << 10];
        while at < to {
            self.stopped()?;
            let most = b.len().min((to - at).min(1 << 30) as usize);
            let n = match pipe.1.read(&mut b[..most]) {
                Ok(0) => break,
                Ok(n) => n,
                Err(e) if e.kind() == ErrorKind::Interrupted => continue,
                Err(_) => break,
            };
            write_at(file, &b[..n], at).map_err(disk)?;
            at += n as u64;
            self.facts.lock().unwrap().done[i] += n as u64;
        }
        Ok(())
    }

    /// Le pone su nombre. Si ya hay uno igual, queda con un número.
    fn finish(&self, file: fs::File) -> Result<(), Why> {
        file.sync_all().map_err(disk)?;
        drop(file);
        let mut f = self.facts.lock().unwrap();
        // El nombre se aparta con un archivo vacío, y el bueno toma su lugar.
        let (at, empty) = fresh(&self.dir.join(&f.name)).map_err(disk)?;
        drop(empty);
        if let Err(e) = fs::rename(long(&f.path), long(&at)) {
            let _ = fs::remove_file(long(&at));
            return Err(disk(e));
        }
        f.name = at.file_name().unwrap_or_default().to_string_lossy().into_owned();
        f.size = Some(f.done.iter().sum());
        f.path = at;
        Ok(())
    }

    /// Un renglón del archivo donde se guarda la lista.
    pub fn line(&self) -> String {
        let f = self.facts();
        let state = match f.state { State::Done => "listo", State::Paused | State::Failed(_) => "pausa", _ => "fila" };
        let done: Vec<String> = f.done.iter().map(u64::to_string).collect();
        let size = f.size.map_or(String::new(), |s| s.to_string());
        [state, &self.url, &self.dir.to_string_lossy(), &f.name, &f.path.to_string_lossy(), &size, if f.ranged { "si" } else { "no" }, &f.tag, &done.join(",")].map(|t| t.replace(['\t', '\n', '\r'], " ")).join("\t")
    }

    pub fn read(line: &str) -> Option<Self> {
        let [state, url, dir, name, path, size, ranged, tag, done] = line.split('\t').collect::<Vec<_>>().try_into().ok()?;
        let url = link(url)?;
        let size = size.parse().ok();
        let done: Vec<u64> = done.split(',').filter_map(|d| d.parse().ok()).collect();
        let ranged = ranged == "si";
        // Si los números no cuadran, se empieza otra vez.
        let sound = !ranged || size.is_some_and(|s| done.len() == parts(s) && done.iter().enumerate().all(|(i, d)| { let (a, b) = part(i, s); *d <= b - a }));
        let j = Self::new(url, dir.into());
        let mut f = j.facts.lock().unwrap();
        f.state = match state { "listo" => State::Done, "pausa" => State::Paused, _ => State::Waiting };
        (f.name, f.path, f.size, f.tag) = (name.into(), path.into(), size, tag.into());
        if sound {
            (f.ranged, f.busy, f.done) = (ranged, vec![false; done.len()], done);
        }
        drop(f);
        Some(j)
    }

    /// Lo que ya llegó.
    pub fn got(&self) -> u64 {
        self.facts.lock().unwrap().done.iter().sum()
    }

    /// Que lo que se anota como bajado esté de verdad en el disco, por si se va la luz.
    pub fn flush(&self) {
        let p = self.facts().path;
        if let Ok(f) = fs::OpenOptions::new().write(true).open(long(&p)) {
            let _ = f.sync_data();
        }
    }
}

/// «Esto vino de internet»: con ella Windows avisa antes de abrir un programa. Del enlace solo queda el sitio.
fn mark(path: &Path, url: &str) {
    if cfg!(windows) {
        let mut s = long(path).into_os_string();
        s.push(":Zone.Identifier");
        let _ = fs::write(s, format!("[ZoneTransfer]\r\nZoneId=3\r\nHostUrl=https://{}/\r\n", host(url)));
    }
}

/// Que quepa, y que a Windows le quede aire.
#[cfg(windows)]
fn room(dir: &Path, size: u64) -> Result<(), Why> {
    use windows::{Win32::Storage::FileSystem::GetDiskFreeSpaceExW, core::HSTRING};
    let mut free = u64::MAX;
    let _ = unsafe { GetDiskFreeSpaceExW(&HSTRING::from(dir), Some(&mut free), None, None) };
    if size.saturating_add(500 << 20) > free {
        return Err(Why::Disk(say!("Pesa {} y quedan {}.", "It is {} and {} are left.", crate::query::bytes(size), crate::query::bytes(free))));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{io::Write, net::TcpListener, sync::{Arc, atomic::AtomicUsize}};

    #[test]
    fn links_and_names() {
        assert_eq!(link(" https://a.co/x.zip#parte ").as_deref(), Some("https://a.co/x.zip"));
        for bad in ["file:///c:/x", "javascript:alert(1)", "ftp://a/b", "https://", "http://a b", "https:///x", "-o x", "", "http://a/\"x", "ñññññññ"] {
            assert_eq!(link(bad), None, "{bad}");
        }
        assert_eq!(host("https://yo:clave@www.a.co:80/x"), "a.co");
        assert_eq!(called("attachment; filename=\"a.zip\"; filename*=UTF-8''a%C3%B1o.zip").as_deref(), Some("año.zip"));
        assert_eq!(called("attachment; filename=b.zip; size=3").as_deref(), Some("b.zip"));
        assert_eq!(called("inline"), None);
        // Lo que diga el sitio nunca sale de la carpeta.
        for (said, want) in [(r"..\..\Startup\x.exe", "x.exe"), ("../x.exe", "x.exe"), ("a/b/c.txt", "c.txt"), ("foto\u{202e}gpj.exe", "fotogpj.exe"), ("x.exe:otro", "x.exe_otro"), ("nul.txt", "_nul.txt"), ("..", "final.bin"), ("x.exe. ", "x.exe")] {
            assert_eq!(name(Some(said), "https://a.co/d/final.bin?x=1"), want);
        }
        assert_eq!(name(None, "https://a.co/a%20b%2F..%2Fc.zip"), "c.zip");
        assert_eq!(name(None, "https://a.co"), "descarga");
        assert!(name(Some(&"a".repeat(900)), "https://a.co").len() <= 120);
    }

    #[test]
    fn the_parts_cover_everything_once() {
        for size in [1, FIRST - 1, FIRST, FIRST + 1, 3 * FIRST, 5_000_000_000, 90_000_000_000] {
            let n = parts(size);
            assert!(n <= 65, "{size}: {n}");
            let mut at = 0;
            for i in 0..n {
                let (a, b) = part(i, size);
                assert!(a == at && b > a);
                at = b;
            }
            assert_eq!(at, size);
        }
    }

    #[test]
    fn the_last_answer_counts() {
        let t = "HTTP/1.1 302 Found\r\nLocation: /d/a%20b.zip?x=1\r\n\r\nHTTP/2 206 \r\ncontent-range: bytes 0-9/50\r\ncontent-length: 10\r\netag: W/\"z\"\r\nlast-modified: ayer\r\n\r\ndatos";
        let h = head(&mut t.as_bytes()).unwrap();
        assert_eq!((h.code, h.size, &*h.tag), (206, Some(50), "ayer"));
        assert_eq!(name(None, &h.went.unwrap()), "a b.zip");
        assert_eq!(head(&mut &b"no es http\r\n\r\n"[..]), None);
    }

    /// Un sitio de mentira. `cut`: corta cada conexión tras esos bytes. `ranged`: si entiende de partes.
    fn site(body: Arc<Vec<u8>>, ranged: bool, cut: Option<usize>, extra: &'static str) -> (String, Arc<AtomicUsize>) {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let at = format!("http://{}/carpeta/cosa.bin", l.local_addr().unwrap());
        let hits = Arc::new(AtomicUsize::new(0));
        let n = hits.clone();
        std::thread::spawn(move || for c in l.incoming().flatten() {
            let (body, n) = (body.clone(), n.clone());
            std::thread::spawn(move || {
                let (mut c, mut want) = (c, None);
                let mut r = BufReader::new(c.try_clone().unwrap());
                let mut line = String::new();
                while r.read_line(&mut line).unwrap_or(0) > 2 {
                    if let Some(v) = line.to_lowercase().strip_prefix("range: bytes=") {
                        let (a, b) = v.trim().split_once('-').unwrap();
                        want = Some((a.parse::<usize>().unwrap(), b.parse::<usize>().unwrap_or(usize::MAX)));
                    }
                    line.clear();
                }
                n.fetch_add(1, Relaxed);
                let (a, b) = want.filter(|_| ranged).map_or((0, body.len()), |(a, b)| (a, body.len().min(b.saturating_add(1))));
                let first = if want.is_some() && ranged { format!("HTTP/1.1 206 x\r\nContent-Range: bytes {a}-{}/{}", b - 1, body.len()) } else { "HTTP/1.1 200 x".into() };
                let _ = c.write_all(format!("{first}\r\nContent-Length: {}\r\n{extra}Connection: close\r\n\r\n", b - a).as_bytes());
                let _ = c.write_all(&body[a..b.min(a + cut.unwrap_or(usize::MAX - a))]);
            });
        });
        (at, hits)
    }

    fn folder(t: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("dockito-baja-{t}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    fn body(n: usize) -> Arc<Vec<u8>> {
        Arc::new((0..n).map(|i| (i.wrapping_mul(2_654_435_761) >> 13) as u8).collect())
    }

    #[test]
    fn it_comes_in_parts_even_when_cut() {
        let (dir, all) = (folder("partes"), body(30 << 20));
        fs::write(dir.join("cosa.bin"), "otro").unwrap();
        // Cada conexión se corta a los 3 MB: hay que seguir muchas veces.
        let (url, hits) = site(all.clone(), true, Some(3 << 20), "ETag: \"a\"\r\n");
        let j = Job::new(url, dir.clone());
        j.run();
        let f = j.facts();
        assert_eq!(f.state, State::Done);
        assert_eq!(f.name, "cosa (2).bin", "no pisa el que había");
        assert!(fs::read(&f.path).unwrap() == *all);
        assert_eq!(fs::read(dir.join("cosa.bin")).unwrap(), b"otro");
        assert!(hits.load(Relaxed) >= 10);
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 2, "no quedan sobras");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_pause_keeps_what_it_had() {
        let (dir, all) = (folder("pausa"), body(20 << 20));
        let (url, _) = site(all.clone(), true, None, "ETag: \"a\"\r\n");
        let j = Arc::new(Job::new(url, dir.clone()));
        let k = j.clone();
        let t = std::thread::spawn(move || k.run());
        while j.got() == 0 {
            std::thread::yield_now();
        }
        j.pause();
        t.join().unwrap();
        // Si fue tan rápido que terminó, no hay nada que seguir.
        if j.facts().state != State::Done {
            assert_eq!(j.facts().state, State::Paused);
            let had = j.got();
            let j = Job::read(&j.line()).unwrap();
            assert_eq!((j.got(), j.facts().state), (had, State::Paused));
            j.again();
            j.run();
            assert_eq!(j.facts().state, State::Done);
            assert!(fs::read(&j.facts().path).unwrap() == *all);
        }
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn plain_sites_pages_and_errors() {
        let dir = folder("otros");
        let all = body(9 << 20);
        let j = Job::new(site(all.clone(), false, None, "Content-Disposition: attachment; filename=\"..\\..\\mío.exe\"\r\n").0, dir.clone());
        j.run();
        assert_eq!(j.facts().state, State::Done);
        assert!(j.facts().path.parent() == Some(&dir) && fs::read(&j.facts().path).unwrap() == *all);
        // Cortado y sin partes: no se da por bueno.
        let j = Job::new(site(all, false, Some(1000), "").0, dir.clone());
        j.run();
        assert_eq!(j.facts().state, State::Failed(Why::Net));
        let j = Job::new(site(body(50), true, None, "Content-Type: text/html; charset=utf-8\r\n").0, dir.clone());
        j.run();
        assert_eq!(j.facts().state, State::Failed(Why::Page));
        let _ = fs::remove_dir_all(&dir);
    }
}
