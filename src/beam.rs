//! Dockito Drop: archivos entre el PC y el celular por la red de la casa. Un servidor web mínimo
//! que solo existe mientras el código QR está a la vista.
//!
//! Todo va cifrado con XChaCha20-Poly1305: nombres, tamaños y contenido, por trozos. La clave va en el
//! QR detrás de un `#`, que el navegador nunca manda por la red. Se cifra en la página y no con https
//! porque sin un certificado de verdad el celular mostraría una advertencia que asusta. Eso protege de
//! quien escuche la red; quien pudiera cambiar la página al vuelo sí podría engañar al celular.
//!
//! Además, la dirección es al azar y se queda con el primer aparato que la abre.

use chacha20poly1305::{KeyInit, XChaCha20Poly1305, aead::{Aead, Payload}};
use std::{
    collections::HashMap,
    fs::{self, File},
    io::{self, BufRead, BufReader, Read, Seek, SeekFrom, Write},
    net::{IpAddr, SocketAddr, TcpListener, TcpStream},
    path::{Path, PathBuf},
    sync::{Arc, Mutex, atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering::Relaxed}},
    time::{Duration, Instant},
};

/// Conexiones a la vez; un navegador no abre más de seis.
const MOST: usize = 8;
/// Lo que va en cada petición, y lo que le suma el cifrado: el número único y la firma.
const PIECE: u64 = 1 << 20;
pub const NONCE: usize = 24;
pub const MORE: u64 = NONCE as u64 + 16;
/// Sin noticias en este tiempo, lo que iba a medias se perdió.
const LOST: Duration = Duration::from_secs(20);

#[derive(Clone)]
pub struct Move {
    pub name: String,
    pub done: u64,
    pub total: u64,
}

#[derive(Default)]
pub struct State {
    /// El celular que lo abrió.
    guest: Option<IpAddr>,
    /// Lo que se está pasando ahora.
    pub now: Option<Move>,
    /// Lo que ya llegó del celular y nadie ha recogido.
    pub got: Vec<PathBuf>,
    /// Lo que ya se llevó el celular.
    pub sent: usize,
    last: Option<Instant>,
}

/// Lo que está llegando del celular. Si se suelta antes de terminar, no queda nada.
struct Half {
    name: String,
    path: PathBuf,
    file: File,
    next: u64,
    done: u64,
    total: u64,
}

impl Drop for Half {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}

struct Shared {
    key: String,
    cipher: XChaCha20Poly1305,
    /// Cada mensaje del PC lleva un número distinto; los del celular son al azar.
    count: AtomicU64,
    /// Por el nombre que le puso el celular; vacío si ya terminó, para que no se pueda repetir.
    halves: Mutex<HashMap<String, Option<Half>>>,
    files: Vec<PathBuf>,
    to: PathBuf,
    stop: AtomicBool,
    open: AtomicUsize,
    state: Mutex<State>,
}

/// Al soltarlo se cierra todo, también lo que iba a medias.
pub struct Beam {
    shared: Arc<Shared>,
    pub url: String,
    born: Instant,
}

impl Drop for Beam {
    fn drop(&mut self) {
        self.shared.stop.store(true, Relaxed);
    }
}

impl Beam {
    /// `key` y `secret` son al azar, `files` lo que se ofrece y `to` donde cae lo que llegue.
    pub fn new(ip: IpAddr, key: String, secret: [u8; 32], files: Vec<PathBuf>, to: PathBuf) -> io::Result<Self> {
        let listener = TcpListener::bind((ip, 0))?;
        listener.set_nonblocking(true)?;
        let url = format!("http://{}/{key}/#{}", listener.local_addr()?, base64(&secret));
        let shared = Arc::new(Shared { key, cipher: XChaCha20Poly1305::new(&secret.into()), count: AtomicU64::new(0), halves: Mutex::default(), files, to, stop: AtomicBool::new(false), open: AtomicUsize::new(0), state: Mutex::default() });
        let s = shared.clone();
        std::thread::spawn(move || {
            while !s.stop.load(Relaxed) {
                match listener.accept() {
                    Ok((c, from)) if s.open.load(Relaxed) < MOST => {
                        s.open.fetch_add(1, Relaxed);
                        let s = s.clone();
                        std::thread::spawn(move || {
                            let _ = s.serve(c, from);
                            s.open.fetch_sub(1, Relaxed);
                        });
                    }
                    Ok(_) => {}
                    Err(_) => {
                        s.tidy();
                        // Mientras se pasa algo, cada trozo es una conexión: no puede esperar.
                        let busy = s.state.lock().unwrap().last.is_some_and(|l| l.elapsed() < Duration::from_secs(2));
                        std::thread::sleep(Duration::from_millis(if busy { 2 } else { 100 }));
                    }
                }
            }
        });
        Ok(Self { shared, url, born: Instant::now() })
    }

    pub fn state<T>(&self, f: impl FnOnce(&mut State) -> T) -> T {
        f(&mut self.shared.state.lock().unwrap())
    }

    /// Si ya lo abrió alguien.
    pub fn met(&self) -> bool {
        self.state(|s| s.guest.is_some())
    }

    pub fn files(&self) -> usize {
        self.shared.files.len()
    }

    /// Cuánto lleva sin que pase nada.
    pub fn idle(&self) -> Duration {
        self.state(|s| s.last.unwrap_or(self.born).elapsed())
    }
}

impl Shared {
    fn serve(&self, c: TcpStream, from: SocketAddr) -> io::Result<()> {
        // En Windows hereda del que escucha no esperar nunca.
        c.set_nonblocking(false)?;
        c.set_read_timeout(Some(Duration::from_secs(20)))?;
        c.set_write_timeout(Some(Duration::from_secs(20)))?;
        let mut out = c.try_clone()?;
        let mut all = BufReader::with_capacity(1 << 16, c);
        let Some(head) = heading(&mut all)? else { return Ok(()) };
        let (verb, path) = asked(&head);
        // Sin la clave no se dice ni que hay algo aquí.
        let Some(what) = path.strip_prefix('/').and_then(|p| p.strip_prefix(&*self.key)).and_then(|p| p.strip_prefix('/')) else {
            return answer(&mut out, "404 Not Found", "text/plain", b"");
        };
        {
            let mut s = self.state.lock().unwrap();
            if *s.guest.get_or_insert(from.ip()) != from.ip() {
                drop(s);
                return answer(&mut out, "403 Forbidden", "text/plain; charset=utf-8", tr("Este código ya lo usó otro aparato.", "Another device already used this code.").as_bytes());
            }
            s.last = Some(Instant::now());
        }
        let size = field(&head, "content-length").and_then(|v| v.parse::<u64>().ok());
        let mut parts = what.split('/');
        let (kind, id, n) = (parts.next().unwrap_or_default(), parts.next().unwrap_or_default(), parts.next().and_then(|n| n.parse::<u64>().ok()));
        match (verb, kind) {
            ("GET", "") => answer(&mut out, "200 OK", "text/html; charset=utf-8", self.page().as_bytes()),
            ("GET", "lista") => self.reply(&mut out, what, self.list().as_bytes()),
            ("GET", "pc") => {
                let Some(file) = id.parse::<usize>().ok().and_then(|i| self.files.get(i)) else { return answer(&mut out, "404 Not Found", "text/plain", b"") };
                let mut f = File::open(file)?;
                let total = f.metadata()?.len();
                let Some(at) = n.and_then(|n| n.checked_mul(PIECE)).filter(|at| *at < total.max(1)) else { return answer(&mut out, "404 Not Found", "text/plain", b"") };
                f.seek(SeekFrom::Start(at))?;
                let mut b = vec![];
                f.take(PIECE).read_to_end(&mut b)?;
                self.reply(&mut out, what, &b)?;
                let done = at + b.len() as u64;
                self.say(&name_of(file), done, total);
                if done >= total {
                    self.state.lock().unwrap().sent += 1;
                }
                Ok(())
            }
            ("POST", "cel") => {
                let Some(size) = size.filter(|n| (MORE..=PIECE + MORE).contains(n)) else { return answer(&mut out, "413 Content Too Large", "text/plain", b"") };
                let mut b = vec![0; size as usize];
                all.read_exact(&mut b)?;
                // Lo que no se cifró con la clave del QR no se toca.
                let Some(b) = self.open(what, &b) else { return answer(&mut out, "403 Forbidden", "text/plain", b"") };
                match self.piece(id, n, &b) {
                    Ok(()) => answer(&mut out, "200 OK", "text/plain", b""),
                    Err(_) => {
                        self.state.lock().unwrap().now = None;
                        answer(&mut out, "507 Insufficient Storage", "text/plain", b"")
                    }
                }
            }
            _ => answer(&mut out, "404 Not Found", "text/plain", b""),
        }
    }

    /// Un trozo de lo que manda el celular. El primero trae el tamaño y el nombre.
    fn piece(&self, id: &str, n: Option<u64>, b: &[u8]) -> io::Result<()> {
        let bad = || io::Error::from(io::ErrorKind::InvalidData);
        let mut half = if n == Some(0) {
            let (total, name) = std::str::from_utf8(b).ok().and_then(|t| t.split_once('\n')).ok_or_else(bad)?;
            let (total, name) = (total.parse().map_err(|_| bad())?, clean(name));
            let mut all = self.halves.lock().unwrap();
            if id.is_empty() || id.len() > 32 || !id.bytes().all(|b| b.is_ascii_alphanumeric()) || all.contains_key(id) {
                return Err(bad());
            }
            let path = self.to.join(format!("{name}.{id}.parcial"));
            let file = File::create_new(&path)?;
            all.insert(id.into(), None);
            Half { name, path, file, next: 0, done: 0, total }
        } else {
            // Se saca mientras se escribe: si algo falla, se suelta y se borra.
            self.halves.lock().unwrap().get_mut(id).and_then(Option::take).ok_or_else(bad)?
        };
        if n != Some(half.next) {
            return Err(bad());
        }
        if half.next > 0 {
            half.file.write_all(b)?;
            half.done += b.len() as u64;
        }
        half.next += 1;
        if half.done > half.total || self.stop.load(Relaxed) {
            return Err(bad());
        }
        self.say(&half.name, half.done, half.total);
        if half.done < half.total {
            self.halves.lock().unwrap().insert(id.into(), Some(half));
            return Ok(());
        }
        half.file.flush()?;
        let to = free(&self.to, &half.name);
        fs::rename(&half.path, &to)?;
        // Windows lo trata como algo bajado de internet, y avisa antes de ejecutarlo.
        #[cfg(windows)]
        let _ = fs::write(format!("{}:Zone.Identifier", to.display()), "[ZoneTransfer]\r\nZoneId=3\r\n");
        self.state.lock().unwrap().got.push(to);
        Ok(())
    }

    fn say(&self, name: &str, done: u64, total: u64) {
        let mut s = self.state.lock().unwrap();
        s.now = (done < total).then(|| Move { name: name.into(), done, total });
        s.last = Some(Instant::now());
    }

    /// Si el celular se fue a mitad de algo.
    fn tidy(&self) {
        let mut s = self.state.lock().unwrap();
        if s.now.is_some() && s.last.is_some_and(|l| l.elapsed() > LOST) {
            s.now = None;
            drop(s);
            self.halves.lock().unwrap().values_mut().for_each(|h| *h = None);
        }
    }

    /// Contesta cifrado. `what` es la dirección pedida, y va firmada: así nadie cambia una respuesta por otra.
    fn reply(&self, out: &mut TcpStream, what: &str, b: &[u8]) -> io::Result<()> {
        let mut nonce = [0; NONCE];
        nonce[..8].copy_from_slice(&self.count.fetch_add(1, Relaxed).to_le_bytes());
        let sealed = self.cipher.encrypt(&nonce.into(), Payload { msg: b, aad: what.as_bytes() }).map_err(|_| io::ErrorKind::InvalidData)?;
        answer(out, "200 OK", "application/octet-stream", &[&nonce[..], &sealed].concat())
    }

    fn open(&self, what: &str, b: &[u8]) -> Option<Vec<u8>> {
        let (nonce, msg) = b.split_at_checked(NONCE)?;
        self.cipher.decrypt(nonce.into(), Payload { msg, aad: what.as_bytes() }).ok()
    }

    /// Una fila por archivo: tamaño, tamaño para leer y nombre.
    fn list(&self) -> String {
        self.files.iter().map(|f| {
            let n = f.metadata().map_or(0, |m| m.len());
            format!("{n}\t{}\t{}", weight(n), name_of(f).replace(['\n', '\t'], " "))
        }).collect::<Vec<_>>().join("\n")
    }

    fn page(&self) -> String {
        PAGE.replace("$LANG", tr("es", "en")).replace("$CODE", include_str!("beam.js"))
            .replace("$FROM", tr("Del PC a tu celular", "From the PC to your phone"))
            .replace("$TITLE", tr("Del celular al PC", "From your phone to the PC"))
            .replace("$PICK", tr("Elegir fotos o archivos", "Choose photos or files"))
            .replace("$SAFE", tr("Todo va cifrado. La clave solo está en el código QR.", "Everything is encrypted. The key is only in the QR code."))
            .replace("$DONE", tr("Listo, ya está en Descargas del PC", "Done, it is in the PC's Downloads"))
            .replace("$KEPT", tr("Listo. Si no se guardó solo, toca el archivo otra vez.", "Done. If it was not saved by itself, tap the file again."))
            .replace("$FAIL", tr("No se pudo. ¿Sigue el código en la pantalla del PC?", "It failed. Is the code still on the PC screen?"))
            .replace("$SCAN", tr("Escanea otra vez el código del PC con la cámara.", "Scan the code on the PC again with your camera."))
    }
}

/// Lo que dice el navegador antes del contenido. Nada si colgó.
pub fn heading(all: &mut BufReader<TcpStream>) -> io::Result<Option<String>> {
    const MAX_HEAD: usize = 16 << 10;
    let (mut head, mut few) = (String::new(), all.take(MAX_HEAD as u64));
    loop {
        let from = head.len();
        let n = few.read_line(&mut head)?;
        if n == 0 {
            if head.is_empty() {
                return Ok(None);
            }
            if head.len() >= MAX_HEAD && !head.ends_with("\n\n") && !head.ends_with("\r\n\r\n") {
                return Err(io::Error::new(io::ErrorKind::InvalidData, "header too large"));
            }
            return Ok(None);
        }
        if head[from..].trim().is_empty() {
            return Ok(Some(head));
        }
    }
}

/// Qué pide: `GET` y la dirección.
pub fn asked(head: &str) -> (&str, &str) {
    let mut first = head.lines().next().unwrap_or_default().split(' ');
    (first.next().unwrap_or_default(), first.next().unwrap_or_default())
}

pub fn field<'a>(head: &'a str, name: &str) -> Option<&'a str> {
    head.lines().find_map(|l| { let (k, v) = l.split_once(':')?; k.eq_ignore_ascii_case(name).then(|| v.trim()) })
}

/// El de las direcciones: sin `+`, `/` ni relleno.
pub fn base64(b: &[u8]) -> String {
    let set = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    b.chunks(3).flat_map(|c| {
        let n = c.iter().fold(0u32, |n, b| n << 8 | *b as u32) << (8 * (3 - c.len()));
        (0..=c.len()).map(move |i| set[(n >> (18 - 6 * i) & 63) as usize] as char)
    }).collect()
}

const SAFE: &str = "Connection: close\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nReferrer-Policy: no-referrer\r\n";

/// Los archivos van de a uno, por trozos cifrados.
// ponytail: lo que baja se junta en el navegador antes de guardarse; un video de varios GB puede no caber en un celular modesto.
// Los textos van entre `: en inglés llevan apóstrofos.
const PAGE: &str = r##"<!doctype html><html lang="$LANG"><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Dockito Drop</title><link rel="icon" href="data:,">
<style>:root{color-scheme:dark}*{box-sizing:border-box}body{margin:0;min-height:100vh;padding:32px 20px;font:16px/1.4 system-ui,sans-serif;color:#f5f5f7;background:#101014 radial-gradient(120% 60% at 50% 0,#33406e,transparent)}main{max-width:480px;margin:auto}h1{font-size:28px;margin:0 0 24px}h2{font-size:14px;font-weight:600;color:#b9bac6;margin:28px 4px 10px}section{border-radius:20px;overflow:hidden;background:#ffffff1f}a,li{display:flex;justify-content:space-between;gap:16px;padding:16px;color:inherit;text-decoration:none;border-top:1px solid #ffffff1a}a:first-child,li:first-child{border:0}a:active{background:#ffffff26}b{font-weight:500;overflow-wrap:anywhere}span{color:#b9bac6;white-space:nowrap}label{display:block;text-align:center;padding:17px;border-radius:18px;background:#0a84ff;font-weight:600}input{position:absolute;opacity:0;width:1px;height:1px}input:focus-visible+label{outline:3px solid #fff}ul{list-style:none;margin:12px 0 0;padding:0;border-radius:20px;overflow:hidden;background:#ffffff1f}p{margin:14px 4px;color:#b9bac6}</style>
<main><h1>Dockito Drop</h1><div id="d" hidden><h2>$FROM</h2><section id="s"></section></div><h2>$TITLE</h2><input id="f" type="file" multiple><label for="f">$PICK</label><ul id="l"></ul><p id="p" role="status"></p><p>$SAFE</p></main>
<script>$CODE</script>
<script>const $=i=>document.getElementById(i),f=$('f'),l=$('l'),p=$('p'),P=1<<20,E=new TextEncoder,D=new TextDecoder;let K;
const seal=(b,w)=>{const n=crypto.getRandomValues(new Uint8Array(24)),c=N.X(K,n,E.encode(w)).encrypt(b),o=new Uint8Array(24+c.length);o.set(n);o.set(c,24);return o};
const get=async w=>{const r=await fetch(w,{cache:'no-store'});if(!r.ok)throw 0;const b=new Uint8Array(await r.arrayBuffer());return N.X(K,b.subarray(0,24),E.encode(w)).decrypt(b.subarray(24))};
const put=async(w,b)=>{if(!(await fetch(w,{method:'POST',body:seal(b,w)})).ok)throw 0};
const row=(to,tag,name,side)=>{const r=to.appendChild(document.createElement(tag)),b=r.appendChild(document.createElement('b')),s=r.appendChild(document.createElement('span'));b.textContent=name;s.textContent=side;return[r,s]};
const part=(n,all)=>Math.floor(n*100/(all||1))+' %';
const take=(i,size,name,a,s)=>{let busy=false;a.href='#';a.onclick=async e=>{if(a.download)return;e.preventDefault();if(busy)return;busy=true;p.textContent='';
try{const all=[];let n=0,got=0;do{const b=await get(`pc/${i}/${n++}`);if(!b.length&&got<size)throw 0;all.push(new Blob([b]));got+=b.length;s.textContent=part(got,size)}while(got<size);
if(got!=size)throw 0;a.href=URL.createObjectURL(new Blob(all,{type:'application/octet-stream'}));a.download=name;s.textContent='✓';p.textContent=`$KEPT`;a.click()}catch{s.textContent='✕';p.textContent=`$FAIL`}busy=false}};
f.onchange=async()=>{const all=[...f.files];f.value='';p.textContent='';let ok=all.length>0;
for(const x of all){const[,s]=row(l,'li',x.name,'0 %');
try{const id=[...crypto.getRandomValues(new Uint8Array(12))].map(b=>b.toString(16).padStart(2,'0')).join('');let n=0;await put(`cel/${id}/${n++}`,E.encode(x.size+'\n'+x.name));
for(let at=0;at<x.size;at+=P){await put(`cel/${id}/${n++}`,new Uint8Array(await x.slice(at,at+P).arrayBuffer()));s.textContent=part(Math.min(at+P,x.size),x.size)}s.textContent='✓'}catch{s.textContent='✕';ok=false}}
if(all.length)p.textContent=ok?`$DONE`:`$FAIL`};
(async()=>{try{K=Uint8Array.from(atob(location.hash.slice(1).replace(/-/g,'+').replace(/_/g,'/')),c=>c.charCodeAt(0));if(K.length!=32)throw 0;
const t=D.decode(await get('lista'));if(t){$('d').hidden=false;t.split('\n').forEach((r,i)=>{const[n,w,...x]=r.split('\t'),name=x.join(' '),[a,s]=row($('s'),'a',name,w);take(i,+n,name,a,s)})}}
catch{p.textContent=`$SCAN`;f.disabled=true}})()</script></html>"##;

pub fn answer(out: &mut TcpStream, code: &str, kind: &str, body: &[u8]) -> io::Result<()> {
    write!(out, "HTTP/1.1 {code}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\n{SAFE}\r\n", body.len())?;
    out.write_all(body)
}

fn tr(es: &'static str, en: &'static str) -> &'static str {
    crate::lang::tr(es, en)
}

fn name_of(f: &Path) -> String {
    f.file_name().unwrap_or_default().to_string_lossy().into_owned()
}

pub fn weight(n: u64) -> String {
    if n < 1000 {
        return format!("{n} B");
    }
    let (k, unit) = match n { 0..1_000_000 => (1e3, "KB"), 1_000_000..1_000_000_000 => (1e6, "MB"), _ => (1e9, "GB") };
    crate::lang::decimals(format!("{:.1} {unit}", n as f64 / k))
}

/// Un nombre que Windows acepta y que no se sale de la carpeta.
pub fn clean(t: &str) -> String {
    let t: String = t.chars().filter(|c| !c.is_control()).map(|c| if r#"\/:*?"<>|"#.contains(c) { '_' } else { c }).collect();
    let t = t.trim_matches([' ', '.']);
    let mut cut: String = t.chars().take(120).collect();
    if cut.len() < t.len() && let Some((_, end)) = t.rsplit_once('.').filter(|e| e.1.len() < 10) {
        cut = format!("{cut}.{end}");
    }
    let stem = cut.split('.').next().unwrap_or_default().trim().to_ascii_uppercase();
    let device = ["CON", "PRN", "AUX", "NUL", "CONIN$", "CONOUT$"].contains(&&*stem)
        || ["COM", "LPT"].iter().any(|d| stem.strip_prefix(d).is_some_and(|n| n.chars().count() == 1));
    if cut.is_empty() || device { format!("archivo {cut}").trim_end().into() } else { cut }
}

/// "foto (2).jpg" si ya hay una foto.jpg.
// ponytail: entre mirar y renombrar cabe otro igual; solo pasa con dos envíos en el mismo milisegundo.
pub fn free(dir: &Path, name: &str) -> PathBuf {
    let (stem, end) = name.rsplit_once('.').filter(|s| !s.0.is_empty()).map_or((name, String::new()), |(s, e)| (s, format!(".{e}")));
    (1..).map(|i| dir.join(if i == 1 { name.into() } else { format!("{stem} ({i}){end}") })).find(|p| !p.exists()).unwrap()
}

/// Filas de cuadritos negros del código QR.
pub fn code(t: &str) -> Vec<Vec<bool>> {
    let Ok(q) = qrcodegen::QrCode::encode_text(t, qrcodegen::QrCodeEcc::Medium) else { return vec![] };
    (0..q.size()).map(|y| (0..q.size()).map(|x| q.get_module(x, y)).collect()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ask(b: &Beam, head: &str, body: &[u8]) -> (String, Vec<u8>) {
        let mut c = TcpStream::connect(b.url[7..].split('/').next().unwrap()).unwrap();
        c.write_all(head.as_bytes()).unwrap();
        c.write_all(body).unwrap();
        let mut all = vec![];
        let _ = c.read_to_end(&mut all);
        let at = all.windows(4).position(|w| w == b"\r\n\r\n").unwrap();
        (String::from_utf8_lossy(&all[..at]).into_owned(), all[at + 4..].to_vec())
    }

    const SECRET: [u8; 32] = [7; 32];

    fn get(b: &Beam, what: &str) -> Vec<u8> {
        let (head, body) = ask(b, &format!("GET /clave/{what} HTTP/1.1\r\n\r\n"), b"");
        assert!(head.contains(" 200 "), "{what}: {head}");
        XChaCha20Poly1305::new(&SECRET.into()).decrypt(body[..NONCE].into(), Payload { msg: &body[NONCE..], aad: what.as_bytes() }).unwrap()
    }

    /// `signed` es la dirección con la que se firma.
    fn put(b: &Beam, secret: [u8; 32], what: &str, signed: &str, msg: &[u8]) -> bool {
        let body = [&[9; NONCE][..], &XChaCha20Poly1305::new(&secret.into()).encrypt(&[9; NONCE].into(), Payload { msg, aad: signed.as_bytes() }).unwrap()].concat();
        ask(b, &format!("POST /clave/{what} HTTP/1.1\r\ncontent-length: {}\r\n\r\n", body.len()), &body).0.contains(" 200 ")
    }

    #[test]
    fn both_ways() {
        let dir = std::env::temp_dir().join(format!("dockito-drop-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let big: Vec<u8> = (0..PIECE as u32 * 2 + 5).map(|i| (i * 7) as u8).collect();
        let file = dir.join("niño secreto.bin");
        fs::write(&file, &big).unwrap();
        let b = Beam::new([127, 0, 0, 1].into(), "clave".into(), SECRET, vec![file.clone()], dir.clone()).unwrap();
        assert!(b.url.ends_with("/clave/#BwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwc"));

        // Sin la dirección, nada; y eso no gasta el turno del celular.
        for path in ["/", "/clav/lista", "/clavex/lista", "/clave", "/../clave/lista"] {
            assert!(ask(&b, &format!("GET {path} HTTP/1.1\r\n\r\n"), b"").0.contains(" 404 "), "{path}");
        }
        assert!(!b.met());

        // La página no dice qué hay, y lo demás va cifrado y con un número distinto cada vez.
        let page = String::from_utf8(ask(&b, "GET /clave/ HTTP/1.1\r\nHost: x\r\n\r\n", b"").1).unwrap();
        assert!(page.contains("Dockito Drop") && !page.contains("secreto") && !page.contains("BwcH"));
        assert!(b.met());
        let raw = || ask(&b, "GET /clave/lista HTTP/1.1\r\n\r\n", b"").1;
        let (one, two) = (raw(), raw());
        assert!(one != two && !one.windows(7).any(|w| w == b"secreto"));
        assert_eq!(String::from_utf8(get(&b, "lista")).unwrap(), format!("{}\t{}\tniño secreto.bin", big.len(), weight(big.len() as u64)));
        assert_eq!([get(&b, "pc/0/0"), get(&b, "pc/0/1"), get(&b, "pc/0/2")].concat(), big);
        assert_eq!(b.state(|s| (s.sent, s.now.is_some())), (1, false));
        for path in ["pc/0/3", "pc/1/0", "pc/0/99999999999999999999", "pc", "pc/0/18446744073709551615"] {
            assert!(ask(&b, &format!("GET /clave/{path} HTTP/1.1\r\n\r\n"), b"").0.contains(" 404 "), "{path}");
        }

        // Del celular: con la misma foto dos veces, y un nombre que quiere salirse.
        for (id, name) in [("a1", "foto mía.jpg"), ("a2", "foto mía.jpg"), ("a3", "../..\\fuera.txt")] {
            let send = |n: usize, m: &[u8]| { let w = format!("cel/{id}/{n}"); put(&b, SECRET, &w, &w, m) };
            assert!(send(0, format!("{}\n{name}", big.len()).as_bytes()));
            assert!(big.chunks(PIECE as usize).enumerate().all(|(i, c)| send(i + 1, c)));
            assert!(!send(0, format!("1\n{name}").as_bytes()), "no se puede repetir");
        }
        let got = b.state(|s| std::mem::take(&mut s.got));
        assert_eq!(got.iter().map(|p| name_of(p)).collect::<Vec<_>>(), ["foto mía.jpg", "foto mía (2).jpg", "_.._fuera.txt"]);
        assert!(got.iter().all(|p| p.parent() == Some(&*dir) && fs::read(p).unwrap() == big));

        // Con otra clave, firmado para otra parte, sin cifrar, fuera de orden o de más: no entra ni queda nada.
        assert!(!put(&b, [8; 32], "cel/b1/0", "cel/b1/0", b"4\ncorto.txt"));
        assert!(!put(&b, SECRET, "cel/b1/0", "cel/b2/0", b"4\ncorto.txt"));
        assert!(!ask(&b, "POST /clave/cel/b1/0 HTTP/1.1\r\nContent-Length: 60\r\n\r\n", &[b'1'; 60]).0.contains(" 200 "));
        assert!(!ask(&b, "POST /clave/cel/b1/0 HTTP/1.1\r\nContent-Length: 99999999\r\n\r\n", b"").0.contains(" 200 "));
        for (id, n, m) in [("b3", 2, "hola"), ("b4", 1, "hola de más")] {
            assert!(put(&b, SECRET, &format!("cel/{id}/0"), &format!("cel/{id}/0"), b"4\ncorto.txt"));
            assert!(!put(&b, SECRET, &format!("cel/{id}/{n}"), &format!("cel/{id}/{n}"), m.as_bytes()));
        }
        let none = || fs::read_dir(&dir).unwrap().all(|f| !f.unwrap().file_name().to_string_lossy().contains("corto"));
        assert!(none());

        // Otro aparato no entra.
        b.state(|s| s.guest = Some([10, 0, 0, 9].into()));
        assert!(ask(&b, "GET /clave/ HTTP/1.1\r\n\r\n", b"").0.contains(" 403 "));
        b.state(|s| s.guest = None);

        // Al cerrarlo ya no hay nadie, ni lo que iba a medias.
        assert!(put(&b, SECRET, "cel/b5/0", "cel/b5/0", b"4\ncorto.txt") && !none());
        let at = b.url[7..].split('/').next().unwrap().to_string();
        drop(b);
        std::thread::sleep(Duration::from_millis(400));
        assert!(TcpStream::connect(at).is_err() && none());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn names() {
        assert_eq!((&*clean("CON.txt"), &*clean("..."), &*clean("a:b?.pdf"), &*clean(" x. ")), ("archivo CON.txt", "archivo", "a_b_.pdf", "x"));
        assert!(clean(&format!("{}.jpeg", "ñ".repeat(300))).ends_with("ñ.jpeg"));
        let q = code(&format!("http://192.168.100.100:65535/0123456789/#{}", base64(&[0; 32])));
        assert!(q.len() == 37 && q[0][..7].iter().all(|b| *b) && !q[1][1]);
    }

    #[test]
    fn heading_rejects_oversized_header_without_blank_line() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();

        let client = std::thread::spawn(move || {
            use std::io::Write;
            let mut stream = std::net::TcpStream::connect(addr).unwrap();
            let huge = vec![b'A'; (16 << 10) + 128];
            let _ = stream.write_all(&huge);
        });

        let (stream, _) = listener.accept().unwrap();
        let mut reader = std::io::BufReader::new(stream);
        let err = heading(&mut reader).unwrap_err();
        assert_eq!(err.kind(), std::io::ErrorKind::InvalidData);

        client.join().unwrap();
    }
}
