//! Dockito Drop: archivos entre el PC y el celular por la red de la casa. Un servidor web mínimo
//! que solo existe mientras el código QR está a la vista.
//!
//! La dirección lleva una clave al azar y se queda con el primer aparato que la abre: los demás no
//! pasan. Va sin cifrar, como cualquier página de la red local.

use std::{
    fs::{self, File},
    io::{self, BufRead, BufReader, Read, Write},
    net::{IpAddr, SocketAddr, TcpListener, TcpStream},
    path::{Path, PathBuf},
    sync::{Arc, Mutex, atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed}},
    time::{Duration, Instant},
};

/// Conexiones a la vez; un navegador no abre más de seis.
const MOST: usize = 8;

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

struct Shared {
    key: String,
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
    /// `key` es al azar, `files` lo que se ofrece y `to` donde cae lo que llegue.
    pub fn new(ip: IpAddr, key: String, files: Vec<PathBuf>, to: PathBuf) -> io::Result<Self> {
        let listener = TcpListener::bind((ip, 0))?;
        listener.set_nonblocking(true)?;
        let url = format!("http://{}/{key}/", listener.local_addr()?);
        let shared = Arc::new(Shared { key, files, to, stop: AtomicBool::new(false), open: AtomicUsize::new(0), state: Mutex::default() });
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
                    Err(_) => std::thread::sleep(Duration::from_millis(100)),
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
        self.state(|s| if s.now.is_some() { Duration::ZERO } else { s.last.unwrap_or(self.born).elapsed() })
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
        let mut head = String::new();
        {
            let mut few = (&mut all).take(16 << 10);
            loop {
                let from = head.len();
                if few.read_line(&mut head)? == 0 {
                    return Ok(());
                }
                if head[from..].trim().is_empty() {
                    break;
                }
            }
        }
        let mut first = head.lines().next().unwrap_or_default().split(' ');
        let (verb, path) = (first.next().unwrap_or_default(), first.next().unwrap_or_default());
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
        let size = || head.lines().find_map(|l| { let (k, v) = l.split_once(':')?; k.eq_ignore_ascii_case("content-length").then(|| v.trim().parse::<u64>().ok())? });
        match (verb, what.split_once('?').unwrap_or((what, ""))) {
            ("GET", ("", _)) => answer(&mut out, "200 OK", "text/html; charset=utf-8", self.page().as_bytes()),
            ("GET", (n, _)) => {
                let Some(file) = n.parse::<usize>().ok().and_then(|n| self.files.get(n)) else { return answer(&mut out, "404 Not Found", "text/plain", b"") };
                let Ok((mut f, n)) = File::open(file).and_then(|f| { let n = f.metadata()?.len(); Ok((f, n)) }) else { return answer(&mut out, "410 Gone", "text/plain", b"") };
                let name = name_of(file);
                write!(out, "HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nContent-Length: {n}\r\nContent-Disposition: attachment; filename*=UTF-8''{}\r\n{SAFE}\r\n", encode(&name))?;
                self.copy(&name, &mut f, &mut out, n)?;
                self.state.lock().unwrap().sent += 1;
                Ok(())
            }
            ("POST", ("subir", name)) => {
                let Some(n) = size() else { return answer(&mut out, "411 Length Required", "text/plain", b"") };
                let name = clean(&decode(name));
                let half = self.to.join(format!("{name}.{:x}.parcial", from.port()));
                let done = File::create_new(&half).and_then(|mut f| self.copy(&name, &mut all, &mut f, n)).and_then(|_| {
                    let to = free(&self.to, &name);
                    fs::rename(&half, &to)?;
                    // Windows lo trata como algo bajado de internet, y avisa antes de ejecutarlo.
                    #[cfg(windows)]
                    let _ = fs::write(format!("{}:Zone.Identifier", to.display()), "[ZoneTransfer]\r\nZoneId=3\r\n");
                    Ok(to)
                });
                match done {
                    Ok(to) => {
                        self.state.lock().unwrap().got.push(to);
                        answer(&mut out, "200 OK", "text/plain", b"")
                    }
                    Err(e) => {
                        let _ = fs::remove_file(&half);
                        answer(&mut out, "507 Insufficient Storage", "text/plain", e.to_string().as_bytes())
                    }
                }
            }
            _ => answer(&mut out, "404 Not Found", "text/plain", b""),
        }
    }

    /// Pasa justo `n` bytes, contando cómo va.
    fn copy(&self, name: &str, from: &mut impl Read, to: &mut impl Write, n: u64) -> io::Result<()> {
        let say = |now| {
            let mut s = self.state.lock().unwrap();
            (s.now, s.last) = (now, Some(Instant::now()));
        };
        let go = || {
            let (mut b, mut done) = (vec![0; 1 << 16], 0);
            while done < n {
                if self.stop.load(Relaxed) {
                    return Err(io::ErrorKind::Interrupted.into());
                }
                let k = from.read(&mut b[..(n - done).min(1 << 16) as usize])?;
                if k == 0 {
                    return Err(io::ErrorKind::UnexpectedEof.into());
                }
                to.write_all(&b[..k])?;
                done += k as u64;
                say(Some(Move { name: name.into(), done, total: n }));
            }
            to.flush()
        };
        let end = { go }();
        say(None);
        end
    }

    fn page(&self) -> String {
        let rows: String = self.files.iter().enumerate().map(|(i, f)| {
            let n = f.metadata().map_or(0, |m| m.len());
            format!("<a href=\"{i}\" download><b>{}</b><span>{}</span></a>", escape(&name_of(f)), weight(n))
        }).collect();
        let list = if rows.is_empty() { String::new() } else { format!("<h2>{}</h2><section>{rows}</section>", tr("Del PC a tu celular", "From the PC to your phone")) };
        PAGE.replace("$LANG", tr("es", "en")).replace("$LIST", &list)
            .replace("$TITLE", tr("Del celular al PC", "From your phone to the PC"))
            .replace("$PICK", tr("Elegir fotos o archivos", "Choose photos or files"))
            .replace("$DONE", tr("Listo, ya está en Descargas del PC", "Done, it is in the PC's Downloads"))
            .replace("$FAIL", tr("No se pudo. ¿Sigue el código en la pantalla del PC?", "It failed. Is the code still on the PC screen?"))
    }
}

const SAFE: &str = "Connection: close\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nReferrer-Policy: no-referrer\r\n";

/// Las fotos van de a una: el cuerpo del envío es el archivo tal cual.
const PAGE: &str = r##"<!doctype html><html lang="$LANG"><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Dockito Drop</title><link rel="icon" href="data:,">
<style>:root{color-scheme:dark}*{box-sizing:border-box}body{margin:0;min-height:100vh;padding:32px 20px;font:16px/1.4 system-ui,sans-serif;color:#f5f5f7;background:#101014 radial-gradient(120% 60% at 50% 0,#33406e,transparent)}main{max-width:480px;margin:auto}h1{font-size:28px;margin:0 0 24px}h2{font-size:14px;font-weight:600;color:#b9bac6;margin:28px 4px 10px}section{border-radius:20px;overflow:hidden;background:#ffffff1f}a,li{display:flex;justify-content:space-between;gap:16px;padding:16px;color:inherit;text-decoration:none;border-top:1px solid #ffffff1a}a:first-child,li:first-child{border:0}a:active{background:#ffffff26}b{font-weight:500;overflow-wrap:anywhere}span{color:#b9bac6;white-space:nowrap}label{display:block;text-align:center;padding:17px;border-radius:18px;background:#0a84ff;font-weight:600}input{position:absolute;opacity:0;width:1px;height:1px}input:focus-visible+label{outline:3px solid #fff}ul{list-style:none;margin:12px 0 0;padding:0;border-radius:20px;overflow:hidden;background:#ffffff1f}p{margin:14px 4px;color:#b9bac6}</style>
<main><h1>Dockito Drop</h1>$LIST<h2>$TITLE</h2><input id="f" type="file" multiple><label for="f">$PICK</label><ul id="l"></ul><p id="p" role="status"></p></main>
<script>const f=document.getElementById('f'),l=document.getElementById('l'),p=document.getElementById('p');
f.onchange=async()=>{const all=[...f.files];f.value='';p.textContent='';let ok=all.length>0;
for(const x of all){const r=l.appendChild(document.createElement('li')),b=r.appendChild(document.createElement('b')),s=r.appendChild(document.createElement('span'));b.textContent=x.name;s.textContent='0 %';
const good=await new Promise(d=>{const q=new XMLHttpRequest;q.open('POST','subir?'+encodeURIComponent(x.name));q.upload.onprogress=e=>s.textContent=Math.floor(e.loaded*100/(e.total||1))+' %';q.onload=()=>d(q.status==200);q.onerror=()=>d(false);q.send(x)});
s.textContent=good?'✓':'✕';ok=ok&&good}
if(all.length)p.textContent=ok?'$DONE':'$FAIL'}</script></html>"##;

fn answer(out: &mut TcpStream, code: &str, kind: &str, body: &[u8]) -> io::Result<()> {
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

fn escape(t: &str) -> String {
    t.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

fn encode(t: &str) -> String {
    t.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-._".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

fn decode(t: &str) -> String {
    let (b, mut out, mut i) = (t.as_bytes(), vec![], 0);
    while i < b.len() {
        let hex = (b[i] == b'%').then(|| b.get(i + 1..i + 3)).flatten().and_then(|h| u8::from_str_radix(std::str::from_utf8(h).ok()?, 16).ok());
        out.push(hex.unwrap_or(b[i]));
        i += if hex.is_some() { 3 } else { 1 };
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Un nombre que Windows acepta y que no se sale de la carpeta.
fn clean(t: &str) -> String {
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
fn free(dir: &Path, name: &str) -> PathBuf {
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

    #[test]
    fn both_ways() {
        let dir = std::env::temp_dir().join(format!("dockito-drop-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let big: Vec<u8> = (0..300_000u32).map(|i| (i * 7) as u8).collect();
        let file = dir.join("niño & <b>.bin");
        // Linux deja nombres que Windows no.
        let file = if cfg!(windows) { dir.join("niño.bin") } else { file };
        fs::write(&file, &big).unwrap();
        let beam = || Beam::new([127, 0, 0, 1].into(), "clave".into(), vec![file.clone()], dir.clone()).unwrap();
        let b = beam();

        // Sin la clave, nada; y eso no gasta el turno del celular.
        for path in ["/", "/clav/0", "/clavex/0", "/clave", "/../clave/0"] {
            assert!(ask(&b, &format!("GET {path} HTTP/1.1\r\n\r\n"), b"").0.contains(" 404 "), "{path}");
        }
        assert!(!b.met());

        let (head, body) = ask(&b, "GET /clave/ HTTP/1.1\r\nHost: x\r\n\r\n", b"");
        assert!(head.contains(" 200 ") && String::from_utf8(body).unwrap().contains("niño"));
        assert!(b.met());
        let (head, body) = ask(&b, "GET /clave/0 HTTP/1.1\r\n\r\n", b"");
        assert!(head.contains("filename*=UTF-8''ni%C3%B1o") && body == big);
        assert!(ask(&b, "GET /clave/1 HTTP/1.1\r\n\r\n", b"").0.contains(" 404 "));

        // Del celular: con la misma foto dos veces, y un nombre que quiere salirse.
        for name in ["foto%20m%C3%ADa.jpg", "foto%20m%C3%ADa.jpg", "..%2F..%5Cfuera.txt"] {
            assert!(ask(&b, &format!("POST /clave/subir?{name} HTTP/1.1\r\ncontent-length: {}\r\n\r\n", big.len()), &big).0.contains(" 200 "));
        }
        let got = b.state(|s| std::mem::take(&mut s.got));
        assert_eq!(got.iter().map(|p| name_of(p)).collect::<Vec<_>>(), ["foto mía.jpg", "foto mía (2).jpg", "_.._fuera.txt"]);
        assert!(got.iter().all(|p| p.parent() == Some(&*dir) && fs::read(p).unwrap() == big));

        // Otro aparato no entra, y a medias no queda nada.
        b.state(|s| s.guest = Some([10, 0, 0, 9].into()));
        assert!(ask(&b, "GET /clave/ HTTP/1.1\r\n\r\n", b"").0.contains(" 403 "));
        b.state(|s| s.guest = None);
        let mut c = TcpStream::connect(b.url[7..].split('/').next().unwrap()).unwrap();
        c.write_all(b"POST /clave/subir?corto.txt HTTP/1.1\r\nContent-Length: 50\r\n\r\nhola").unwrap();
        drop(c);
        std::thread::sleep(Duration::from_millis(300));
        assert!(fs::read_dir(&dir).unwrap().all(|f| !f.unwrap().file_name().to_string_lossy().contains("corto")));

        // Al cerrarlo ya no hay nadie.
        let at = b.url[7..].split('/').next().unwrap().to_string();
        drop(b);
        std::thread::sleep(Duration::from_millis(400));
        assert!(TcpStream::connect(at).is_err());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn names() {
        assert_eq!((&*clean("CON.txt"), &*clean("..."), &*clean("a:b?.pdf"), &*clean(" x. ")), ("archivo CON.txt", "archivo", "a_b_.pdf", "x"));
        assert!(clean(&format!("{}.jpeg", "ñ".repeat(300))).ends_with("ñ.jpeg"));
        assert_eq!(decode("50%25%zz%e2%82%ac%"), "50%%zz€%");
        let q = code("http://192.168.100.100:65535/0123456789abcdef0123456789abcdef/");
        assert!(q.len() == 33 && q[0][..7].iter().all(|b| *b) && !q[1][1]);
    }
}
