//! El celular como control remoto: una página que se abre con un código QR y se puede dejar en su
//! pantalla de inicio. Sin Win32: aquí solo se atiende al celular; lo que pide lo hace el dock.
//!
//! El QR sirve una vez: el primer celular que lo abre recibe otra clave, al azar, que es suya hasta que se
//! le quite. Todo va cifrado como en `beam`. Cada orden lleva el número de esta sesión y uno que solo
//! crece: una orden grabada en la red no se puede repetir.

use crate::{beam::{MORE, NONCE, answer, asked, base64, field, heading}, lang::tr};
use chacha20poly1305::{KeyInit, XChaCha20Poly1305, aead::{Aead, Payload}};
use std::{
    io::{self, BufReader, Read},
    net::{IpAddr, Ipv4Addr, SocketAddr, TcpListener, TcpStream},
    sync::{Arc, Mutex, atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed}},
    time::{Duration, Instant},
};

/// Siempre el mismo, para que el acceso que guardó el celular siga sirviendo.
// ponytail: la dirección lleva el número del PC en la red; si el router se lo cambia, hay que escanear otra vez.
pub const PORT: u16 = 47821;
const MOST: usize = 12;
/// Lo más largo que se manda: un texto.
const LONGEST: u64 = 128 << 10;

#[derive(Clone, PartialEq, Debug)]
pub struct Phone {
    pub id: String,
    pub key: [u8; 32],
    pub name: String,
}

pub enum News {
    /// Se unió uno: hay que guardarlo.
    Met(Phone),
    /// Una orden, ya comprobada, y de qué celular.
    Do(String, String),
}

struct Known {
    phone: Phone,
    /// El número de su última orden.
    last: u64,
}

struct Shared {
    phones: Mutex<Vec<Known>>,
    /// El código que se ve en pantalla.
    code: Mutex<Option<(String, [u8; 32])>>,
    session: String,
    /// Lo que muestra la página.
    now: Mutex<String>,
    /// De dónde salen las imágenes de la pantalla.
    eye: fn(&str) -> Option<Vec<u8>>,
    /// Lo copiado en el PC, para el celular que lo pidió.
    copied: Mutex<Option<String>>,
    /// La última vez que un celular miró.
    seen: Mutex<Option<Instant>>,
    chance: fn() -> Option<[u8; 32]>,
    tell: Box<dyn Fn(News) + Send + Sync>,
    stop: AtomicBool,
    open: AtomicUsize,
}

/// Al soltarlo ya no escucha.
pub struct Host {
    shared: Arc<Shared>,
    port: u16,
}

impl Drop for Host {
    fn drop(&mut self) {
        self.shared.stop.store(true, Relaxed);
        // Para que el que escucha, que duerme, se entere.
        let _ = TcpStream::connect_timeout(&(Ipv4Addr::LOCALHOST, self.port).into(), Duration::from_millis(300));
    }
}

impl Host {
    pub fn new(port: u16, phones: Vec<Phone>, chance: fn() -> Option<[u8; 32]>, eye: fn(&str) -> Option<Vec<u8>>, tell: impl Fn(News) + Send + Sync + 'static) -> io::Result<Self> {
        let listener = TcpListener::bind((Ipv4Addr::UNSPECIFIED, port))?;
        let port = listener.local_addr()?.port();
        let session = base64(&chance().ok_or(io::ErrorKind::Other)?[..12]);
        let phones = phones.into_iter().map(|phone| Known { phone, last: 0 }).collect();
        let shared = Arc::new(Shared { phones: Mutex::new(phones), code: Mutex::default(), session, now: Mutex::default(), copied: Mutex::default(), eye, seen: Mutex::default(), chance, tell: Box::new(tell), stop: AtomicBool::new(false), open: AtomicUsize::new(0) });
        let s = shared.clone();
        std::thread::spawn(move || {
            while let Ok((c, from)) = listener.accept().or_else(|_| { std::thread::sleep(Duration::from_millis(200)); listener.accept() }) {
                if s.stop.load(Relaxed) {
                    return;
                }
                // Solo de la casa.
                let near = matches!(from.ip(), IpAddr::V4(ip) if ip.is_private() || ip.is_loopback() || ip.is_link_local());
                if !near || s.open.load(Relaxed) >= MOST {
                    continue;
                }
                s.open.fetch_add(1, Relaxed);
                let s = s.clone();
                std::thread::spawn(move || {
                    let _ = s.serve(c, from);
                    s.open.fetch_sub(1, Relaxed);
                });
            }
        });
        Ok(Self { shared, port })
    }

    /// Un código nuevo, para un celular más. Es la dirección que va en el QR.
    pub fn invite(&self, ip: IpAddr) -> Option<String> {
        let (id, key) = ((self.shared.chance)()?, (self.shared.chance)()?);
        let id = base64(&id)[..12].to_string();
        let url = format!("http://{ip}:{}/{id}/#{}", self.port, base64(&key));
        *self.shared.code.lock().unwrap() = Some((id, key));
        Some(url)
    }

    pub fn uninvite(&self) {
        *self.shared.code.lock().unwrap() = None;
    }

    pub fn forget(&self, id: &str) {
        self.shared.phones.lock().unwrap().retain(|k| k.phone.id != id);
    }

    /// Si alguien tiene la página abierta.
    pub fn watched(&self) -> bool {
        self.shared.seen.lock().unwrap().is_some_and(|s| s.elapsed() < Duration::from_secs(5))
    }

    /// Lo que pidió con `trae`. Se entrega una vez.
    pub fn hand(&self, text: String) {
        *self.shared.copied.lock().unwrap() = Some(text);
    }

    /// Lo que se ve en la página, un dato por línea.
    pub fn show(&self, parts: &[&str]) {
        *self.shared.now.lock().unwrap() = parts.iter().map(|p| p.replace(['\n', '\r'], " ")).collect::<Vec<_>>().join("\n");
    }
}

impl Shared {
    fn serve(&self, c: TcpStream, _from: SocketAddr) -> io::Result<()> {
        c.set_read_timeout(Some(Duration::from_secs(5)))?;
        c.set_write_timeout(Some(Duration::from_secs(10)))?;
        let _ = c.set_nodelay(true);
        let mut out = c.try_clone()?;
        let mut all = BufReader::new(c);
        let Some(head) = heading(&mut all)? else { return Ok(()) };
        let (verb, path) = asked(&head);
        let none = |out: &mut TcpStream| answer(out, "404 Not Found", "text/plain", b"");
        let Some((id, what)) = path.strip_prefix('/').and_then(|p| p.split_once('/')) else { return none(&mut out) };
        let code = self.code.lock().unwrap().clone().filter(|c| c.0 == id);
        let phone = self.phones.lock().unwrap().iter().find(|k| k.phone.id == id).map(|k| k.phone.key);
        let Some(key) = phone.or(code.as_ref().map(|c| c.1)) else {
            // Al que se quitó se le dice algo que entienda, si es la página lo que abre.
            return if verb == "GET" && what.is_empty() { answer(&mut out, "404 Not Found", "text/plain; charset=utf-8", tr("Este acceso ya no sirve. Escanea otra vez el código del PC.", "This access no longer works. Scan the code on the PC again.").as_bytes()) } else { none(&mut out) };
        };
        let cipher = XChaCha20Poly1305::new(&key.into());
        // Cada mensaje con su número al azar: la clave dura, y no se puede repetir ninguno.
        let reply = |out: &mut TcpStream, b: &[u8]| {
            let nonce = &(self.chance)().ok_or(io::ErrorKind::Other)?[..NONCE];
            let sealed = cipher.encrypt(nonce.into(), Payload { msg: b, aad: what.as_bytes() }).map_err(|_| io::ErrorKind::InvalidData)?;
            answer(out, "200 OK", "application/octet-stream", &[nonce, &sealed].concat())
        };
        match (verb, what) {
            ("GET", "") => return answer(&mut out, "200 OK", "text/html; charset=utf-8", page().as_bytes()),
            ("GET", "estado") if phone.is_some() => {
                *self.seen.lock().unwrap() = Some(Instant::now());
                let now = format!("{}\n{}", self.session, self.now.lock().unwrap());
                return reply(&mut out, now.as_bytes());
            }
            // Vacío mientras el dock no conteste.
            ("GET", "copiado") if phone.is_some() => {
                let text = self.copied.lock().unwrap().take().map_or(String::new(), |t| format!("={t}"));
                return reply(&mut out, text.as_bytes());
            }
            ("POST", "unir" | "haz" | "mira") => {}
            _ => return none(&mut out),
        }
        let Some(size) = field(&head, "content-length").and_then(|v| v.parse::<u64>().ok()).filter(|n| (MORE..=LONGEST).contains(n)) else { return answer(&mut out, "413 Content Too Large", "text/plain", b"") };
        let mut b = vec![0; size as usize];
        all.read_exact(&mut b)?;
        let open = b.split_at_checked(NONCE).and_then(|(nonce, msg)| cipher.decrypt(nonce.into(), Payload { msg, aad: what.as_bytes() }).ok()).and_then(|b| String::from_utf8(b).ok());
        let no = |out: &mut TcpStream| answer(out, "403 Forbidden", "text/plain", b"");
        let Some(text) = open else { return no(&mut out) };
        if what == "unir" {
            // Sirve una vez: el que llega segundo ya no encuentra nada.
            if self.code.lock().unwrap().take_if(|c| c.0 == id).is_none() {
                return no(&mut out);
            }
            let (id, key) = ((self.chance)().ok_or(io::ErrorKind::Other)?, (self.chance)().ok_or(io::ErrorKind::Other)?);
            let name: String = text.chars().filter(|c| !c.is_control()).take(40).collect();
            let phone = Phone { id: base64(&id)[..12].into(), key, name };
            self.phones.lock().unwrap().push(Known { phone: phone.clone(), last: 0 });
            let both = format!("{}\n{}", phone.id, base64(&phone.key));
            (self.tell)(News::Met(phone));
            return reply(&mut out, both.as_bytes());
        }
        if what == "mira" {
            // Pedir una imagen no hace nada en el PC: basta con que sea de esta sesión.
            let Some(ask) = text.strip_prefix(&self.session).and_then(|t| t.strip_prefix('\n')).filter(|_| phone.is_some()) else { return no(&mut out) };
            return match (self.eye)(ask) {
                Some(b) => reply(&mut out, &b),
                None => none(&mut out),
            };
        }
        let mut parts = text.splitn(3, '\n');
        let (session, n, order) = (parts.next().unwrap_or_default(), parts.next().and_then(|n| n.parse::<u64>().ok()), parts.next());
        let fresh = session == self.session && self.phones.lock().unwrap().iter_mut().find(|k| k.phone.id == id).zip(n).is_some_and(|(k, n)| {
            let new = n > k.last;
            k.last = k.last.max(n);
            new
        });
        let Some(order) = order.filter(|_| fresh) else { return no(&mut out) };
        let name = self.phones.lock().unwrap().iter().find(|k| k.phone.id == id).map(|k| k.phone.name.clone()).unwrap_or_default();
        (self.tell)(News::Do(name, order.into()));
        reply(&mut out, b"ok")
    }
}

fn page() -> String {
    let words = [
        ("$LANG", "es", "en"), ("$NONE", "Nada sonando", "Nothing playing"), ("$VOL", "Volumen", "Volume"), ("$SLIDES", "Diapositivas", "Slides"),
        ("$START", "Empezar", "Start"), ("$END", "Terminar", "End"), ("$LOCK", "Bloquear", "Lock"), ("$SLEEP", "Suspender", "Sleep"), ("$AGAIN", "Reiniciar", "Restart"),
        ("$OFF", "Apagar", "Shut down"), ("$SURE", "¿Seguro?", "Sure?"), ("$LOST", "Sin conexión con el PC. ¿Está encendido y en el mismo Wi-Fi?", "No connection to the PC. Is it on and on the same Wi-Fi?"),
        ("$SCAN", "Este acceso ya no sirve. Escanea otra vez el código del PC.", "This access no longer works. Scan the code on the PC again."),
        ("$TIP", "Agrégala a tu pantalla de inicio para tenerla a mano.", "Add it to your home screen to keep it handy."), ("$PREV", "Anterior", "Previous"), ("$PLAY", "Reproducir o pausar", "Play or pause"), ("$NEXT", "Siguiente", "Next"), ("$MUTE", "Silenciar", "Mute"),
        ("$SEND", "Enviar al PC", "Send to the PC"), ("$PASTE", "Pega un enlace o un texto", "Paste a link or some text"), ("$BRING", "Traer lo copiado en el PC", "Get what the PC copied"), ("$COPY", "Copiar en el celular", "Copy on the phone"), ("$SENT", "Enviado", "Sent"), ("$COPIED", "Copiado", "Copied"), ("$VIEW", "Ver la pantalla del PC", "See the PC screen"), ("$KEYS", "Teclado", "Keyboard"), ("$BACK", "Volver", "Back"), ("$WHAT", "Qué ver", "What to see"), ("$HINT", "Toca para hacer clic. Mantén para clic derecho o arrastrar. Con dos dedos, acerca.", "Tap to click. Hold to right-click or drag. Zoom with two fingers."), ("$GONE", "Esa ventana ya no se ve", "That window is gone"),
        ("$EMPTY", "En el PC no hay texto copiado", "No text copied on the PC"),
    ];
    words.iter().fold(PAGE.to_string(), |p, (k, es, en)| p.replace(k, tr(es, en))).replace("$CODE", include_str!("beam.js"))
}

const PAGE: &str = include_str!("phone.html");

#[cfg(test)]
mod tests {
    use super::*;
    use std::{io::Write, sync::atomic::AtomicU8};

    fn chance() -> Option<[u8; 32]> {
        static N: AtomicU8 = AtomicU8::new(1);
        Some([N.fetch_add(1, Relaxed); 32])
    }

    fn ask(port: u16, verb: &str, path: &str, body: &[u8]) -> (String, Vec<u8>) {
        let mut c = TcpStream::connect(("127.0.0.1", port)).unwrap();
        write!(c, "{verb} {path} HTTP/1.1\r\nContent-Length: {}\r\n\r\n", body.len()).unwrap();
        c.write_all(body).unwrap();
        let mut all = vec![];
        let _ = c.read_to_end(&mut all);
        let at = all.windows(4).position(|w| w == b"\r\n\r\n").unwrap();
        (String::from_utf8_lossy(&all[9..12]).into_owned(), all[at + 4..].to_vec())
    }

    fn seal(key: [u8; 32], what: &str, t: &str) -> Vec<u8> {
        let nonce = [5; NONCE];
        [&nonce[..], &XChaCha20Poly1305::new(&key.into()).encrypt(&nonce.into(), Payload { msg: t.as_bytes(), aad: what.as_bytes() }).unwrap()].concat()
    }

    fn open(key: [u8; 32], what: &str, b: &[u8]) -> String {
        String::from_utf8(XChaCha20Poly1305::new(&key.into()).decrypt(b[..NONCE].into(), Payload { msg: &b[NONCE..], aad: what.as_bytes() }).unwrap()).unwrap()
    }

    #[test]
    fn a_phone_joins_once_and_commands() {
        let (tx, rx) = std::sync::mpsc::channel();
        let h = Host::new(0, vec![], chance, |ask| (ask == "m0").then(|| vec![7, 200]), move |n| _ = tx.send(n)).unwrap();
        let port = h.port;
        let url = h.invite([192, 168, 1, 5].into()).unwrap();
        let id = url.split('/').nth(3).unwrap().to_string();
        let key = h.shared.code.lock().unwrap().as_ref().unwrap().1;
        assert!(url.starts_with("http://192.168.1.5:") && url.ends_with(&base64(&key)));
        for (verb, path) in [("GET", "/"), ("GET", "/x/estado"), ("POST", "/x/haz"), ("GET", &*format!("/{id}/estado")), ("GET", &*format!("/{id}/nada"))] {
            assert_eq!(ask(port, verb, path, b"").0, "404", "{path}");
        }
        assert!(String::from_utf8(ask(port, "GET", &format!("/{id}/"), b"").1).unwrap().contains("Dockito"));
        // Sin la clave no se une nadie, y el código sigue en pie.
        assert_eq!(ask(port, "POST", &format!("/{id}/unir"), &seal([99; 32], "unir", "Ladrón")).0, "403");
        let (ok, b) = ask(port, "POST", &format!("/{id}/unir"), &seal(key, "unir", "iPhone\n"));
        assert_eq!(ok, "200");
        let News::Met(p) = rx.recv().unwrap() else { panic!() };
        assert_eq!((open(key, "unir", &b), &*p.name), (format!("{}\n{}", p.id, base64(&p.key)), "iPhone"));
        assert_ne!(p.key, key);
        // Una vez.
        assert_eq!(ask(port, "POST", &format!("/{id}/unir"), &seal(key, "unir", "Otro")).0, "404");

        assert!(!h.watched());
        h.show(&["Canción\ncon salto", "40"]);
        let state = open(p.key, "estado", &ask(port, "GET", &format!("/{}/estado", p.id), b"").1);
        let session = state.lines().next().unwrap().to_string();
        assert_eq!(state, format!("{session}\nCanción con salto\n40"));
        assert!(h.watched());

        let send = |key, n: u64, session: &str, t: &str| ask(port, "POST", &format!("/{}/haz", p.id), &seal(key, "haz", &format!("{session}\n{n}\n{t}"))).0;
        assert_eq!(send(p.key, 7, &session, "vol 40"), "200");
        assert!(matches!(rx.recv().unwrap(), News::Do(who, t) if (&*who, &*t) == ("iPhone", "vol 40")));
        // Repetida, vieja, de otra sesión, con otra clave: no.
        for (key, n, s) in [(p.key, 7, &*session), (p.key, 6, &session), (p.key, 9, "otra"), (key, 9, &session)] {
            assert_eq!(send(key, n, s, "apagar"), "403");
        }
        assert_eq!(ask(port, "POST", &format!("/{}/haz", p.id), &[0; 9]).0, "413");
        assert_eq!(send(p.key, 8, &session, "a\nb"), "200");
        assert!(matches!(rx.recv().unwrap(), News::Do(_, t) if t == "a\nb"));
        // Una imagen, solo con la sesión de ahora.
        let look = |t: String| ask(port, "POST", &format!("/{}/mira", p.id), &seal(p.key, "mira", &t)).0;
        assert_eq!((look(format!("{session}\nm0")), look(format!("{session}\nm1")), look("otra\nm0".into())), ("200".into(), "404".into(), "403".into()));
        // Lo copiado se entrega una vez, y solo si se pidió.
        let copied = || open(p.key, "copiado", &ask(port, "GET", &format!("/{}/copiado", p.id), b"").1);
        assert_eq!(copied(), "");
        h.hand("ñ\n2".into());
        assert_eq!((copied(), copied()), ("=ñ\n2".into(), "".into()));
        // Quitado, ya no entra.
        h.forget(&p.id);
        assert_eq!(send(p.key, 10, &session, "apagar"), "404");
        assert!(rx.try_recv().is_err());
        drop(h);
        std::thread::sleep(Duration::from_millis(50));
        assert!(TcpStream::connect(("127.0.0.1", port)).is_err());
    }
}
