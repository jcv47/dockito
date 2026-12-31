//! El enlace entre los dos PC del control universal: el mouse, el teclado, lo copiado y los archivos
//! viajan por la red de la casa, de un PC al otro, sin pasar por ningún servidor.
//!
//! Los dos se conocen con un código de 12 letras que se ve en uno y se escribe en el otro. Con él se
//! pasan una clave al azar, y desde entonces todo va cifrado y firmado con ella (XChaCha20-Poly1305):
//! quien no la tenga no puede mirar, mandar teclas ni repetir lo que ya pasó.
//!
//! Uno espera (quien mostró el código) y el otro llama. Son dos conexiones: una para las manos, que no
//! puede esperar a nadie, y otra para lo que pesa.

use crate::beam::{Move, clean, free};
use chacha20poly1305::{KeyInit, XChaCha20Poly1305, aead::Aead};
use std::{
    collections::HashMap,
    fs::{self, File},
    io::{self, Read, Write},
    net::{IpAddr, Ipv4Addr, SocketAddr, TcpListener, TcpStream, UdpSocket},
    path::{Path, PathBuf},
    sync::{Arc, Mutex, atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed}, mpsc::{self, RecvTimeoutError, SyncSender}},
    time::{Duration, Instant},
};

/// Fijo: el otro PC tiene que saber dónde llamar.
pub const PORT: u16 = 47820;
const VERSION: u8 = 1;
/// Las dos conexiones.
const HANDS: u8 = 0;
const GOODS: u8 = 1;
const PIECE: usize = 1 << 18;
/// Lo más que se acepta de una vez: una captura de pantalla 4K sin comprimir.
const LONGEST: usize = 64 << 20;
/// Mientras alguien maneja el otro PC, el silencio se nota enseguida; si no, basta con saber que sigue ahí.
const ALERT: Duration = Duration::from_secs(3);
const CALM: Duration = Duration::from_secs(30);

#[derive(Clone, PartialEq, Debug)]
pub enum Msg {
    /// Lo primero de cada conexión: versión, cuál de las dos es y cómo se llama este PC.
    Hello(u8, u8, String),
    /// El mouse pasa para allá, a esa altura del borde (de 0 a 1).
    Enter(f32),
    Move(i32, i32),
    /// Izquierdo, derecho, del medio y los dos de los lados.
    Button(u8, bool),
    /// Vertical u horizontal, en las medidas de Windows.
    Wheel(bool, i32),
    Key { vk: u16, scan: u16, more: bool, down: bool },
    /// Quien manejaba vuelve a lo suyo.
    Leave,
    /// El mouse cruzó de vuelta.
    Back(f32),
    /// A qué lado queda el otro PC, visto desde quien lo recibe.
    Side(bool),
    Ping,
    Pong,
    /// La clave para siempre, solo al conocerse, y su acuse.
    Gift(Vec<u8>),
    Thanks,
    /// Ya no quiere estar unido.
    Bye,
    /// Lo copiado: formato de Windows y contenido.
    Clip(u32, Vec<u8>),
    /// Empieza una tanda de archivos. `true`: es algo copiado, para pegar.
    Start(bool),
    /// Un archivo: dónde va, con `/`; cuánto pesa, y si venía de internet.
    File(String, u64, bool),
    Piece(Vec<u8>),
    /// Se acabó la tanda.
    End,
}

impl Msg {
    fn pack(&self) -> Vec<u8> {
        let with = |tag: u8, parts: &[&[u8]]| [&[tag][..], &parts.concat()].concat();
        match self {
            Msg::Hello(version, line, name) => with(0, &[&[*version, *line], name.as_bytes()]),
            Msg::Enter(at) => with(1, &[&at.to_le_bytes()]),
            Msg::Move(x, y) => with(2, &[&x.to_le_bytes(), &y.to_le_bytes()]),
            Msg::Button(b, down) => with(3, &[&[*b, *down as u8]]),
            Msg::Wheel(side, by) => with(4, &[&[*side as u8], &by.to_le_bytes()]),
            Msg::Key { vk, scan, more, down } => with(5, &[&vk.to_le_bytes(), &scan.to_le_bytes(), &[*more as u8, *down as u8]]),
            Msg::Leave => with(6, &[]),
            Msg::Back(at) => with(7, &[&at.to_le_bytes()]),
            Msg::Side(right) => with(8, &[&[*right as u8]]),
            Msg::Ping => with(9, &[]),
            Msg::Pong => with(10, &[]),
            Msg::Gift(key) => with(11, &[key]),
            Msg::Thanks => with(12, &[]),
            Msg::Bye => with(13, &[]),
            Msg::Clip(kind, b) => with(14, &[&kind.to_le_bytes(), b]),
            Msg::File(name, size, marked) => with(15, &[&size.to_le_bytes(), &[*marked as u8], name.as_bytes()]),
            Msg::Piece(b) => with(16, &[b]),
            Msg::End => with(17, &[]),
            Msg::Start(paste) => with(18, &[&[*paste as u8]]),
        }
    }

    fn unpack(b: &[u8]) -> Option<Msg> {
        let (tag, mut b) = b.split_first()?;
        fn take<const N: usize>(b: &mut &[u8]) -> Option<[u8; N]> {
            let (a, rest) = b.split_first_chunk::<N>()?;
            *b = rest;
            Some(*a)
        }
        let b = &mut b;
        let part = |b: &mut &[u8]| take(b).map(f32::from_le_bytes).filter(|v| (0.0..=1.0).contains(v));
        Some(match tag {
            0 => { let [version, line] = take(b)?; Msg::Hello(version, line, String::from_utf8_lossy(b).chars().filter(|c| !c.is_control()).take(40).collect()) }
            1 => Msg::Enter(part(b)?),
            2 => Msg::Move(i32::from_le_bytes(take(b)?), i32::from_le_bytes(take(b)?)),
            3 => { let [n, down] = take(b)?; Msg::Button(Some(n).filter(|n| *n < 5)?, down != 0) }
            4 => { let [side] = take(b)?; Msg::Wheel(side != 0, i32::from_le_bytes(take(b)?)) }
            5 => { let (vk, scan) = (u16::from_le_bytes(take(b)?), u16::from_le_bytes(take(b)?)); let [more, down] = take(b)?; Msg::Key { vk, scan, more: more != 0, down: down != 0 } }
            6 => Msg::Leave,
            7 => Msg::Back(part(b)?),
            8 => Msg::Side(take::<1>(b)?[0] != 0),
            9 => Msg::Ping,
            10 => Msg::Pong,
            11 => Msg::Gift(b.to_vec()),
            12 => Msg::Thanks,
            13 => Msg::Bye,
            14 => Msg::Clip(u32::from_le_bytes(take(b)?), b.to_vec()),
            15 => { let size = u64::from_le_bytes(take(b)?); let [marked] = take(b)?; Msg::File(String::from_utf8_lossy(b).into_owned(), size, marked != 0) }
            16 => Msg::Piece(b.to_vec()),
            17 => Msg::End,
            18 => Msg::Start(take::<1>(b)?[0] != 0),
            _ => return None,
        })
    }
}

/// Letras y números que no se confunden al leerlos.
const LETTERS: &[u8; 32] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";

/// `K7QF-M2XP-94TR`: 60 bits de azar.
pub fn code(chance: &[u8; 32]) -> String {
    let t: String = chance[..12].iter().map(|b| LETTERS[*b as usize % 32] as char).collect();
    format!("{}-{}-{}", &t[..4], &t[4..8], &t[8..])
}

/// Lo que se escribió, sin guiones ni espacios, si es un código.
pub fn typed(t: &str) -> Option<String> {
    let t: String = t.chars().filter(|c| c.is_alphanumeric()).collect::<String>().to_uppercase();
    (t.len() == 12 && t.bytes().all(|b| LETTERS.contains(&b))).then_some(t)
}

/// Un lado de la conversación: cifra con un número que nunca se repite.
struct Seal {
    cipher: XChaCha20Poly1305,
    nonce: [u8; 24],
    count: u64,
}

impl Seal {
    /// `salt`: el azar de quien llama y el de quien contesta; `back`: es lo que dice quien contesta.
    fn new(key: &[u8; 32], salt: [u8; 16], back: bool) -> Self {
        let mut nonce = [0; 24];
        nonce[..16].copy_from_slice(&salt);
        nonce[23] = back as u8;
        Self { cipher: XChaCha20Poly1305::new(key.into()), nonce, count: 0 }
    }

    fn next(&mut self) -> [u8; 24] {
        self.nonce[16..23].copy_from_slice(&self.count.to_le_bytes()[..7]);
        self.count += 1;
        self.nonce
    }
}

struct Mouth(TcpStream, Seal);
struct Ear(TcpStream, Seal);

impl Mouth {
    fn say(&mut self, m: &Msg) -> io::Result<()> {
        let nonce = self.1.next();
        let sealed = self.1.cipher.encrypt(&nonce.into(), &*m.pack()).map_err(|_| io::ErrorKind::InvalidData)?;
        // De una sola vez: así va en un solo paquete.
        self.0.write_all(&[&(sealed.len() as u32).to_le_bytes()[..], &sealed].concat())
    }
}

impl Ear {
    fn hear(&mut self, longest: usize) -> io::Result<Msg> {
        let mut size = [0; 4];
        self.0.read_exact(&mut size)?;
        let size = u32::from_le_bytes(size) as usize;
        if size > longest + 16 {
            return Err(io::ErrorKind::InvalidData.into());
        }
        let mut b = Vec::with_capacity(size.min(PIECE * 2));
        (&mut self.0).take(size as u64).read_to_end(&mut b)?;
        let nonce = self.1.next();
        let b = self.1.cipher.decrypt(&nonce.into(), &*b).map_err(|_| io::ErrorKind::PermissionDenied)?;
        Msg::unpack(&b).ok_or_else(|| io::ErrorKind::InvalidData.into())
    }
}

/// Con quien se habla se intercambia azar antes que nada: así cada conversación es otra.
fn meet(mut s: TcpStream, key: &[u8; 32], calling: bool, mine: [u8; 8]) -> io::Result<(Mouth, Ear)> {
    s.set_nonblocking(false)?;
    s.set_nodelay(true)?;
    s.set_read_timeout(Some(ALERT))?;
    s.set_write_timeout(Some(ALERT))?;
    s.write_all(&mine)?;
    let (mut theirs, mut salt) = ([0; 8], [0; 16]);
    s.read_exact(&mut theirs)?;
    let (a, b) = if calling { (mine, theirs) } else { (theirs, mine) };
    salt[..8].copy_from_slice(&a);
    salt[8..].copy_from_slice(&b);
    Ok((Mouth(s.try_clone()?, Seal::new(key, salt, !calling)), Ear(s, Seal::new(key, salt, calling))))
}

/// Lo que se cuenta a quien abrió el enlace, desde otro hilo.
pub enum News {
    /// Llegó algo por la conexión de las manos.
    Hands(Msg),
    /// Se unieron o se soltaron.
    State,
    /// Hay algo nuevo en `State::got`.
    Got,
}

pub enum Got {
    Clip(u32, Vec<u8>),
    /// `true`: para pegar.
    Files(Vec<PathBuf>, bool),
    /// Lo copiado aquí pesa demasiado para ir solo.
    Heavy,
}

#[derive(Default)]
pub struct State {
    /// Cómo se llama el otro PC, si está.
    pub peer: Option<String>,
    /// Dónde estaba la última vez.
    pub ip: Option<IpAddr>,
    /// Lo que se está pasando, y si va para allá.
    pub now: Option<(Move, bool)>,
    pub got: Vec<Got>,
    /// No se pudo abrir el puerto: lo tiene otro.
    pub taken: bool,
    /// El otro tiene otra versión de Dockito que no se entiende con esta.
    pub apart: bool,
    /// Cuándo se supo algo de él.
    pub heard: Option<Instant>,
}

struct Line {
    out: SyncSender<Msg>,
    sock: TcpStream,
    id: usize,
}

/// Todo lo que hace falta para abrir un enlace.
pub struct Plan {
    pub key: [u8; 32],
    /// Cómo se llama este PC.
    pub name: String,
    /// Espera a que lo llamen, en vez de llamar.
    pub host: bool,
    /// Dónde llamar primero, si se sabe.
    pub ip: Option<IpAddr>,
    pub port: u16,
    /// Lo que se suelta en el borde, y lo que era para pegar.
    pub to: PathBuf,
    pub paste: PathBuf,
    pub chance: fn() -> Option<[u8; 32]>,
    /// La dirección de este PC en la red de la casa.
    pub home: fn() -> Option<IpAddr>,
}

type Tell = Box<dyn Fn(News) -> bool + Send + Sync>;

struct Shared {
    plan: Plan,
    lines: Mutex<[Option<Line>; 2]>,
    state: Mutex<State>,
    count: AtomicUsize,
    turn: Mutex<()>,
    /// Conexiones que aún no han demostrado tener la clave.
    strangers: AtomicUsize,
    stop: AtomicBool,
    /// Contesta si el otro PC está manejando este.
    tell: Tell,
}

/// Al soltarlo se cierra todo.
pub struct Link {
    shared: Arc<Shared>,
    threads: Vec<std::thread::Thread>,
}

/// Para mandar desde cualquier hilo.
#[derive(Clone)]
pub struct Voice(Arc<Shared>);

impl Drop for Link {
    fn drop(&mut self) {
        let s = &self.shared;
        s.stop.store(true, Relaxed);
        for l in s.lines.lock().unwrap().iter_mut().filter_map(Option::take) {
            let _ = l.sock.shutdown(std::net::Shutdown::Both);
        }
        self.threads.iter().for_each(|t| t.unpark());
        if s.plan.host {
            // Quien espera una llamada solo despierta con una.
            let me = SocketAddr::from((Ipv4Addr::LOCALHOST, s.plan.port));
            let _ = TcpStream::connect_timeout(&me, Duration::from_millis(200));
            let _ = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).and_then(|u| u.send_to(&[], me));
        }
    }
}

impl Link {
    pub fn new(plan: Plan, tell: impl Fn(News) -> bool + Send + Sync + 'static) -> Self {
        let state = Mutex::new(State { ip: plan.ip, ..State::default() });
        let s = Arc::new(Shared { plan, lines: Mutex::default(), state, count: AtomicUsize::new(0), turn: Mutex::new(()), strangers: AtomicUsize::new(0), stop: AtomicBool::new(false), tell: Box::new(tell) });
        let jobs: &[fn(&Arc<Shared>)] = if s.plan.host { &[Shared::wait, Shared::answer] } else { &[|s| s.call(HANDS), |s| s.call(GOODS)] };
        let threads = jobs.iter().map(|job| { let (s, job) = (s.clone(), *job); std::thread::spawn(move || job(&s)).thread().clone() }).collect();
        Self { shared: s, threads }
    }

    pub fn state<T>(&self, f: impl FnOnce(&mut State) -> T) -> T {
        f(&mut self.shared.state.lock().unwrap())
    }

    pub fn voice(&self) -> Voice {
        Voice(self.shared.clone())
    }
}

impl Voice {
    /// Sin esperar nunca: lo llama quien atiende el teclado. Devuelve si había a quién.
    pub fn say(&self, m: Msg) -> bool {
        self.0.lines.lock().unwrap()[HANDS as usize].as_ref().is_some_and(|l| l.out.try_send(m).is_ok())
    }

    /// Si el otro está al otro lado.
    pub fn on(&self) -> bool {
        self.0.lines.lock().unwrap()[HANDS as usize].is_some()
    }

    /// Cuánto lleva callado el otro.
    pub fn silent(&self) -> Duration {
        self.0.state.lock().unwrap().heard.map_or(Duration::MAX, |h| h.elapsed())
    }

    fn goods(&self) -> Option<SyncSender<Msg>> {
        self.0.lines.lock().unwrap()[GOODS as usize].as_ref().map(|l| l.out.clone())
    }

    pub fn clip(&self, kind: u32, b: Vec<u8>) {
        if let Some(out) = self.goods().filter(|_| b.len() < LONGEST) {
            std::thread::spawn(move || out.send(Msg::Clip(kind, b)));
        }
    }

    /// Manda archivos y carpetas en otro hilo. `most`: si pesan más que eso, no van.
    pub fn files(&self, files: Vec<PathBuf>, paste: bool, most: u64) -> bool {
        let Some(out) = self.goods() else { return false };
        let s = self.0.clone();
        std::thread::spawn(move || {
            // De a una tanda: dos mezcladas no se entenderían al llegar.
            let turn = s.turn.lock().unwrap();
            let list = pack(&files);
            let total: u64 = list.iter().map(|f| f.2).sum();
            if total > most {
                s.state.lock().unwrap().got.push(Got::Heavy);
            } else if !list.is_empty() {
                let _ = s.ship(&out, list, total, paste);
                s.state.lock().unwrap().now = None;
            }
            drop(turn);
            (s.tell)(News::Got);
        });
        true
    }
}

/// Cada archivo con su sitio dentro de lo elegido y su tamaño. Una carpeta vacía es un nombre que acaba en `/`.
fn pack(files: &[PathBuf]) -> Vec<(PathBuf, String, u64)> {
    fn walk(p: &Path, at: String, out: &mut Vec<(PathBuf, String, u64)>) {
        // Sin seguir accesos: podrían dar vueltas o salirse de lo elegido.
        let Ok(m) = fs::symlink_metadata(p) else { return };
        if m.is_file() {
            out.push((p.into(), at, m.len()));
        } else if m.is_dir() {
            let before = out.len();
            for f in fs::read_dir(p).into_iter().flatten().flatten() {
                walk(&f.path(), format!("{at}/{}", f.file_name().to_string_lossy()), out);
            }
            if out.len() == before {
                out.push((p.into(), at + "/", 0));
            }
        }
    }
    let mut out = vec![];
    for f in files {
        if let Some(name) = f.file_name() {
            walk(f, name.to_string_lossy().into_owned(), &mut out);
        }
    }
    out
}

impl Shared {
    fn stopped(&self) -> bool {
        self.stop.load(Relaxed)
    }

    /// Espera al otro PC.
    fn wait(self: &Arc<Self>) {
        let mut tries = 0;
        while !self.stopped() {
            // En todas las redes, para que cambiar de Wi-Fi a cable no lo suelte.
            let Ok(door) = TcpListener::bind((Ipv4Addr::UNSPECIFIED, self.plan.port)) else {
                // El enlace anterior tarda un instante en soltar el puerto.
                tries += 1;
                if tries == 10 {
                    self.state.lock().unwrap().taken = true;
                    (self.tell)(News::State);
                }
                std::thread::park_timeout(Duration::from_millis(if tries < 10 { 200 } else { 10000 }));
                continue;
            };
            self.state.lock().unwrap().taken = false;
            for c in door.incoming() {
                if self.stopped() {
                    return;
                }
                let Ok(c) = c else { break };
                // Solo de la casa, y sin dejar que alguien llene esto de llamadas mudas.
                let near = c.peer_addr().is_ok_and(|a| matches!(a.ip(), IpAddr::V4(v) if v.is_private() || v.is_link_local() || v.is_loopback()));
                if !near || self.strangers.load(Relaxed) >= 6 {
                    continue;
                }
                let s = self.clone();
                s.strangers.fetch_add(1, Relaxed);
                std::thread::spawn(move || {
                    let met = s.greet(c, false, 0);
                    s.strangers.fetch_sub(1, Relaxed);
                    if let Ok((line, name, mouth, ear)) = met {
                        s.talk(line, name, mouth, ear);
                    }
                });
            }
        }
    }

    /// Contesta a quien pregunta por este PC, si sabe la clave.
    fn answer(self: &Arc<Self>) {
        let cipher = XChaCha20Poly1305::new(&self.plan.key.into());
        while !self.stopped() {
            let Ok(u) = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, self.plan.port)) else {
                std::thread::park_timeout(Duration::from_secs(1));
                continue;
            };
            let mut b = [0; 128];
            while !self.stopped() {
                // En Windows, que el otro cierre antes de oír la respuesta da error aquí: no pasa nada.
                let Ok((n, from)) = u.recv_from(&mut b) else { std::thread::sleep(Duration::from_millis(50)); continue };
                let asked = b[..n].split_first_chunk::<24>().and_then(|(nonce, m)| cipher.decrypt(nonce.into(), m).ok()).is_some_and(|m| m == b"dockito?");
                if asked && let Some(m) = whisper(&cipher, b"dockito!", self.plan.chance) {
                    let _ = u.send_to(&m, from);
                }
            }
        }
    }

    /// Llama al otro PC, y otra vez si se corta.
    fn call(self: &Arc<Self>, line: u8) {
        let mut pause = 1;
        while !self.stopped() {
            // La segunda va detrás de la primera, que es la que busca.
            let up = self.state.lock().unwrap().peer.is_some();
            if line == HANDS || up {
                let ip = self.state.lock().unwrap().ip;
                let dial = |ip| TcpStream::connect_timeout(&(ip, self.plan.port).into(), Duration::from_millis(1500));
                let c = ip.and_then(|ip| dial(ip).ok()).or_else(|| if line == HANDS { self.seek().and_then(|ip| { let c = dial(ip).ok(); if c.is_some() { self.state.lock().unwrap().ip = Some(ip); } c }) } else { None });
                if let Some((line, name, mouth, ear)) = c.and_then(|c| self.greet(c, true, line).ok()) {
                    pause = 1;
                    self.talk(line, name, mouth, ear);
                }
            }
            if self.stopped() {
                return;
            }
            std::thread::park_timeout(Duration::from_secs(pause));
            pause = if line == HANDS { (pause * 2).min(16) } else { 1 };
        }
    }

    /// Pregunta a toda la red quién tiene la misma clave.
    fn seek(&self) -> Option<IpAddr> {
        let cipher = XChaCha20Poly1305::new(&self.plan.key.into());
        let u = UdpSocket::bind(((self.plan.home)()?, 0)).ok()?;
        u.set_broadcast(true).ok()?;
        u.set_read_timeout(Some(Duration::from_millis(700))).ok()?;
        u.send_to(&whisper(&cipher, b"dockito?", self.plan.chance)?, (Ipv4Addr::BROADCAST, self.plan.port)).ok()?;
        let (mut b, until) = ([0; 128], Instant::now() + Duration::from_millis(900));
        while Instant::now() < until {
            let (n, from) = u.recv_from(&mut b).ok()?;
            if b[..n].split_first_chunk::<24>().and_then(|(nonce, m)| cipher.decrypt(nonce.into(), m).ok()).is_some_and(|m| m == b"dockito!") {
                return Some(from.ip());
            }
        }
        None
    }

    /// Las presentaciones. Quien no tiene la clave no pasa de aquí, ni se entera de con quién hablaba.
    fn greet(&self, c: TcpStream, calling: bool, line: u8) -> io::Result<(u8, String, Mouth, Ear)> {
        let from = c.peer_addr()?.ip();
        // Sin azar no hay secreto posible: mejor no hablar.
        let chance = (self.plan.chance)().and_then(|c| c.first_chunk().copied()).ok_or(io::ErrorKind::Other)?;
        let (mut mouth, mut ear) = meet(c, &self.plan.key, calling, chance)?;
        let hello = |line| Msg::Hello(VERSION, line, self.plan.name.clone());
        if calling {
            mouth.say(&hello(line))?;
        }
        let Msg::Hello(version, theirs, name) = ear.hear(1024)? else { return Err(io::ErrorKind::InvalidData.into()) };
        if !calling {
            mouth.say(&hello(theirs))?;
        }
        let fits = version == VERSION && theirs <= GOODS && (!calling || theirs == line);
        self.state.lock().unwrap().apart = version != VERSION;
        if !fits {
            (self.tell)(News::State);
            return Err(io::ErrorKind::Unsupported.into());
        }
        self.state.lock().unwrap().ip = Some(from);
        Ok((theirs, name, mouth, ear))
    }

    /// Una conexión abierta, hasta que se corte.
    fn talk(self: &Arc<Self>, line: u8, name: String, mut mouth: Mouth, mut ear: Ear) {
        let (out, inbox) = mpsc::sync_channel::<Msg>(if line == HANDS { 1024 } else { 4 });
        let id = self.count.fetch_add(1, Relaxed);
        let Ok(sock) = ear.0.try_clone() else { return };
        {
            let mut lines = self.lines.lock().unwrap();
            if self.stopped() {
                return;
            }
            // Si el otro volvió a llamar es que la anterior ya no servía.
            if let Some(old) = lines[line as usize].replace(Line { out: out.clone(), sock, id }) {
                let _ = old.sock.shutdown(std::net::Shutdown::Both);
            }
        }
        let _ = ear.0.set_read_timeout(Some(CALM));
        let _ = ear.0.set_write_timeout(Some(Duration::from_secs(15)));
        let writer = std::thread::spawn(move || {
            let mut next = None;
            loop {
                let m = match next.take() {
                    Some(m) => m,
                    None => match inbox.recv_timeout(CALM / 3) {
                        Ok(m) => m,
                        Err(RecvTimeoutError::Timeout) => Msg::Ping,
                        Err(RecvTimeoutError::Disconnected) => break,
                    },
                };
                // Si el mouse va más rápido que la red, se juntan los pasos: así nunca va atrasado.
                let m = if let Msg::Move(mut x, mut y) = m {
                    while let Ok(n) = inbox.try_recv() {
                        let Msg::Move(a, b) = n else { next = Some(n); break };
                        (x, y) = (x.saturating_add(a), y.saturating_add(b));
                    }
                    Msg::Move(x, y)
                } else { m };
                if mouth.say(&m).is_err() {
                    let _ = mouth.0.shutdown(std::net::Shutdown::Both);
                    break;
                }
            }
        });
        if line == HANDS {
            let mut s = self.state.lock().unwrap();
            (s.peer, s.heard) = (Some(name), Some(Instant::now()));
            drop(s);
            (self.tell)(News::State);
        }
        let (mut alert, mut inbound) = (false, Inbound::new(&self.plan.to, &self.plan.paste));
        while let Ok(m) = ear.hear(LONGEST) {
            self.state.lock().unwrap().heard = Some(Instant::now());
            match m {
                Msg::Ping => _ = out.try_send(Msg::Pong),
                Msg::Pong => {}
                m if line == HANDS => {
                    let guest = (self.tell)(News::Hands(m));
                    if std::mem::replace(&mut alert, guest) != guest {
                        let _ = ear.0.set_read_timeout(Some(if guest { ALERT } else { CALM }));
                    }
                }
                Msg::Clip(kind, b) => {
                    self.state.lock().unwrap().got.push(Got::Clip(kind, b));
                    (self.tell)(News::Got);
                }
                m => match inbound.take(m) {
                    Ok(done) => {
                        let mut s = self.state.lock().unwrap();
                        s.now = inbound.half.as_ref().map(|h| (Move { name: h.name.clone(), done: h.done, total: h.total }, false));
                        if let Some(got) = done {
                            s.got.push(got);
                            drop(s);
                            (self.tell)(News::Got);
                        }
                    }
                    Err(_) => break,
                },
            }
        }
        if line == GOODS {
            self.state.lock().unwrap().now = None;
        }
        let _ = ear.0.shutdown(std::net::Shutdown::Both);
        let mine = { let mut l = self.lines.lock().unwrap(); l[line as usize].take_if(|l| l.id == id).is_some() };
        drop(out);
        let _ = writer.join();
        if mine && line == HANDS {
            self.state.lock().unwrap().peer = None;
            (self.tell)(News::State);
        }
    }

    fn ship(&self, out: &SyncSender<Msg>, list: Vec<(PathBuf, String, u64)>, total: u64, paste: bool) -> Result<(), Box<dyn std::error::Error>> {
        let mut done = 0;
        out.send(Msg::Start(paste))?;
        for (path, name, size) in list {
            let marked = cfg!(windows) && fs::metadata(format!("{}:Zone.Identifier", path.display())).is_ok();
            // Uno que no se deja leer no detiene a los demás.
            let mut f = if name.ends_with('/') { None } else { match File::open(&path) { Ok(f) => Some(f), Err(_) => continue } };
            let last = name.trim_end_matches('/').rsplit('/').next().unwrap_or_default().to_string();
            out.send(Msg::File(name, size, marked))?;
            let mut left = size;
            while left > 0 && let Some(f) = &mut f {
                let mut b = vec![0; PIECE.min(left as usize)];
                f.read_exact(&mut b)?;
                left -= b.len() as u64;
                done += b.len() as u64;
                out.send(Msg::Piece(b))?;
                self.state.lock().unwrap().now = Some((Move { name: last.clone(), done, total }, true));
            }
        }
        out.send(Msg::End)?;
        Ok(())
    }
}

fn whisper(cipher: &XChaCha20Poly1305, m: &[u8], chance: fn() -> Option<[u8; 32]>) -> Option<Vec<u8>> {
    let nonce: [u8; 24] = *chance()?.first_chunk()?;
    Some([&nonce[..], &cipher.encrypt(&nonce.into(), m).ok()?].concat())
}

/// Un archivo que está llegando. Si se suelta antes de terminar, no queda nada.
struct Half {
    name: String,
    path: PathBuf,
    to: PathBuf,
    file: Option<File>,
    done: u64,
    total: u64,
    marked: bool,
}

impl Drop for Half {
    fn drop(&mut self) {
        // Windows no borra lo que sigue abierto.
        self.file = None;
        let _ = fs::remove_file(&self.path);
    }
}

/// Lo que llega en una tanda.
struct Inbound {
    dir: PathBuf,
    paste: PathBuf,
    pasting: bool,
    /// Lo elegido allá, con el nombre que quedó aquí.
    tops: HashMap<String, PathBuf>,
    got: Vec<PathBuf>,
    half: Option<Half>,
}

impl Inbound {
    fn new(dir: &Path, paste: &Path) -> Self {
        Self { dir: dir.into(), paste: paste.into(), pasting: false, tops: HashMap::new(), got: vec![], half: None }
    }

    fn take(&mut self, m: Msg) -> io::Result<Option<Got>> {
        let bad = || io::Error::from(io::ErrorKind::InvalidData);
        match m {
            Msg::File(name, total, marked) => {
                // Cada parte se limpia por separado: `..` o una ruta entera no salen de aquí.
                let (name, empty) = name.strip_suffix('/').map_or((&*name, false), |n| (n, true));
                let mut parts = name.split('/').map(clean);
                let top = parts.next().ok_or_else(bad)?;
                let rest: Vec<String> = parts.collect();
                if self.half.is_some() || rest.len() > 40 {
                    return Err(bad());
                }
                let to = match self.tops.get(&top) {
                    // Dos veces el mismo archivo suelto no puede ser.
                    Some(_) if rest.is_empty() => return Err(bad()),
                    Some(t) => t.clone(),
                    None => {
                        let t = free(if self.pasting { &self.paste } else { &self.dir }, &top);
                        self.tops.insert(top, t.clone());
                        self.got.push(t.clone());
                        t
                    }
                };
                let to = rest.iter().fold(to, |t, p| t.join(p));
                if empty {
                    fs::create_dir_all(&to)?;
                    return Ok(None);
                }
                fs::create_dir_all(to.parent().ok_or_else(bad)?)?;
                let name = to.file_name().unwrap_or_default().to_string_lossy().into_owned();
                let path = to.with_file_name(format!("{name}.parcial"));
                let file = File::create_new(&path)?;
                self.half = Some(Half { name, path, to, file: Some(file), done: 0, total, marked });
                self.close()
            }
            Msg::Piece(b) => {
                let h = self.half.as_mut().ok_or_else(bad)?;
                h.file.as_mut().ok_or_else(bad)?.write_all(&b)?;
                h.done += b.len() as u64;
                if h.done > h.total {
                    return Err(bad());
                }
                self.close()
            }
            Msg::Start(paste) if self.half.is_none() => {
                if paste {
                    // Lo copiado antes ya no se va a pegar.
                    let _ = fs::remove_dir_all(&self.paste);
                }
                (self.pasting, self.tops, self.got) = (paste, HashMap::new(), vec![]);
                Ok(None)
            }
            Msg::End if self.half.is_none() => {
                self.tops.clear();
                let got = std::mem::take(&mut self.got);
                Ok((!got.is_empty()).then_some(Got::Files(got, self.pasting)))
            }
            _ => Err(bad()),
        }
    }

    fn close(&mut self) -> io::Result<Option<Got>> {
        if let Some(mut h) = self.half.take_if(|h| h.done == h.total) {
            h.file = None;
            fs::rename(&h.path, &h.to)?;
            // Si allá Windows lo tenía por algo de internet, aquí también.
            if h.marked && cfg!(windows) {
                let _ = fs::write(format!("{}:Zone.Identifier", h.to.display()), "[ZoneTransfer]\r\nZoneId=3\r\n");
            }
        }
        Ok(None)
    }
}

/// Empujar contra el borde para pasar: llegar rápido a una barra de desplazamiento no cuenta, seguir
/// empujando sí.
#[derive(Default)]
pub struct Push(Option<(Instant, i32)>);

/// Cuánto hay que insistir, y cuánto hay que empujar en ese rato.
const HOLD: Duration = Duration::from_millis(140);
const FORCE: i32 = 24;

impl Push {
    /// `by`: lo que se empujó contra el borde, o `None` si el mouse no está en él.
    pub fn feel(&mut self, by: Option<i32>, now: Instant) -> bool {
        let Some(by) = by else {
            self.0 = None;
            return false;
        };
        let (from, force) = self.0.get_or_insert((now, 0));
        if by < 0 {
            self.0 = None;
            return false;
        }
        if now.duration_since(*from) >= HOLD {
            *force += by;
        }
        let through = *force >= FORCE;
        if through {
            self.0 = None;
        }
        through
    }
}

/// Izquierda, arriba, derecha y abajo de cada monitor.
pub type Screen = (i32, i32, i32, i32);

fn holds(s: &Screen, (x, y): (i32, i32)) -> bool {
    x >= s.0 && x < s.2 && y >= s.1 && y < s.3
}

/// Si `p` está pegado al borde de ese lado y no hay otro monitor detrás: a qué altura, de 0 a 1.
/// `corner`: lo que se deja libre en las esquinas, donde hay otras cosas.
pub fn edge(all: &[Screen], p: (i32, i32), right: bool, corner: i32) -> Option<f32> {
    let s = all.iter().find(|s| holds(s, p))?;
    let next = if right { (s.2, p.1) } else { (s.0 - 1, p.1) };
    let there = (if right { p.0 >= s.2 - 1 } else { p.0 <= s.0 }) && p.1 >= s.1 + corner && p.1 < s.3 - corner;
    (there && !all.iter().any(|s| holds(s, next))).then(|| ((p.1 - s.1) as f32 / (s.3 - s.1 - 1).max(1) as f32).clamp(0.0, 1.0))
}

/// Por dónde entra quien llega por ese lado a esa altura.
pub fn gate(all: &[Screen], at: f32, right: bool) -> (i32, i32) {
    let s = all.iter().max_by_key(|s| if right { s.2 } else { -s.0 }).copied().unwrap_or((0, 0, 1, 1));
    (if right { s.2 - 1 } else { s.0 }, s.1 + (at * (s.3 - s.1 - 1) as f32) as i32)
}

/// A dónde llega el mouse sin salirse de los monitores.
pub fn step(all: &[Screen], from: (i32, i32), by: (i32, i32)) -> (i32, i32) {
    let to = (from.0.saturating_add(by.0), from.1.saturating_add(by.1));
    if all.iter().any(|s| holds(s, to)) {
        return to;
    }
    let s = all.iter().find(|s| holds(s, from)).or(all.first()).copied().unwrap_or((0, 0, 1, 1));
    (to.0.clamp(s.0, s.2 - 1), to.1.clamp(s.1, s.3 - 1))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(windows)]
    use crate::shell::chance;

    #[cfg(not(windows))]
    fn chance() -> Option<[u8; 32]> {
        let mut b = [0; 32];
        File::open("/dev/urandom").ok()?.read_exact(&mut b).ok()?;
        Some(b)
    }

    fn home() -> Option<IpAddr> {
        None
    }

    fn port() -> u16 {
        TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port()
    }

    fn plan(host: bool, port: u16, key: u8, dir: &Path) -> Plan {
        let to = dir.join(if host { "a" } else { "b" });
        fs::create_dir_all(&to).unwrap();
        Plan { key: [key; 32], name: if host { "Sala" } else { "Cuarto" }.into(), host, ip: Some(IpAddr::V4(Ipv4Addr::LOCALHOST)), port, paste: to.join("pegar"), to, chance, home }
    }

    fn until(what: &str, f: impl Fn() -> bool) {
        let from = Instant::now();
        while !f() {
            assert!(from.elapsed() < Duration::from_secs(10), "no llegó: {what}");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    #[test]
    fn every_message_survives() {
        let all = [
            Msg::Hello(1, 1, "PC de la sala".into()), Msg::Enter(0.25), Msg::Move(-7, 900), Msg::Button(4, true), Msg::Wheel(true, -120), Msg::Key { vk: 0x41, scan: 0x1e, more: false, down: true },
            Msg::Leave, Msg::Back(1.0), Msg::Side(true), Msg::Ping, Msg::Pong, Msg::Gift(vec![1; 32]), Msg::Thanks, Msg::Bye, Msg::Clip(13, vec![1, 2, 3]), Msg::File("a/b.txt".into(), 1 << 40, true), Msg::Piece(vec![9; 5]), Msg::End, Msg::Start(true),
        ];
        for m in all {
            let b = m.pack();
            assert_eq!(Msg::unpack(&b).as_ref(), Some(&m));
            // Cortado a cualquier altura no revienta.
            (0..b.len()).for_each(|n| _ = Msg::unpack(&b[..n]));
        }
        assert_eq!((Msg::unpack(&[1, 0, 0, 0xc0, 0x7f]), Msg::unpack(&[3, 9, 1]), Msg::unpack(&[200])), (None, None, None));
    }

    #[test]
    fn codes() {
        let c = code(&[7; 32]);
        assert_eq!((c.len(), typed(&c.to_lowercase()).map(|t| t.len()), typed("K7QF"), typed("K7QF-M2XP-94T0")), (14, Some(12), None, None));
    }

    #[test]
    fn two_pcs() {
        let dir = std::env::temp_dir().join(format!("dockito-link-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let (port, said) = (port(), Arc::new(Mutex::new(vec![])));
        let a = Link::new(plan(true, port, 5, &dir), { let said = said.clone(); move |n| { if let News::Hands(m) = n { said.lock().unwrap().push(m); } false } });
        // Con otra clave no se entra, ni se sabe quién es.
        let spy = Link::new(plan(false, port, 6, &dir), |_| false);
        let b = Link::new(plan(false, port, 5, &dir), |_| false);
        until("unirse", || a.state(|s| s.peer.as_deref() == Some("Cuarto")) && b.state(|s| s.peer.as_deref() == Some("Sala")));
        assert!(spy.state(|s| s.peer.is_none()));
        drop(spy);
        // Muchos pasos seguidos suman lo mismo, y lo demás no cambia de orden.
        let v = b.voice();
        v.say(Msg::Enter(0.5));
        (0..500).for_each(|_| assert!(v.say(Msg::Move(1, -2))));
        v.say(Msg::Button(0, true));
        v.say(Msg::Move(3, 3));
        until("los pasos", || said.lock().unwrap().last() == Some(&Msg::Move(3, 3)));
        let all = said.lock().unwrap().clone();
        let sum = all[..all.len() - 1].iter().fold((0, 0), |s, m| if let Msg::Move(x, y) = m { (s.0 + x, s.1 + y) } else { s });
        assert_eq!((&all[0], sum, &all[all.len() - 2]), (&Msg::Enter(0.5), (500, -1000), &Msg::Button(0, true)));
        // Una carpeta con todo dentro, un archivo vacío y uno grande.
        let from = dir.join("origen");
        fs::create_dir_all(from.join("Viaje/fotos")).unwrap();
        fs::create_dir_all(from.join("Viaje/nada")).unwrap();
        let big: Vec<u8> = (0..PIECE * 3 + 17).map(|i| (i * 7 % 251) as u8).collect();
        fs::write(from.join("Viaje/fotos/mar.jpg"), &big).unwrap();
        fs::write(from.join("vacío.txt"), "").unwrap();
        fs::write(dir.join("a/Viaje"), "ya había algo con ese nombre").unwrap();
        until("la otra conexión", || v.files(vec![from.join("Viaje"), from.join("vacío.txt")], false, u64::MAX));
        until("los archivos", || a.state(|s| !s.got.is_empty()));
        let Got::Files(got, false) = a.state(|s| s.got.remove(0)) else { panic!() };
        assert_eq!(got, [dir.join("a/Viaje (2)"), dir.join("a/vacío.txt")]);
        assert!(fs::read(got[0].join("fotos/mar.jpg")).unwrap() == big && got[0].join("nada").is_dir() && fs::read(&got[1]).unwrap().is_empty());
        // Lo copiado: demasiado no va, y lo que va cae aparte.
        assert!(v.files(vec![from.join("Viaje")], true, 100));
        until("el aviso", || b.state(|s| matches!(s.got.pop(), Some(Got::Heavy))));
        assert!(v.files(vec![from.join("Viaje")], true, u64::MAX));
        until("lo copiado", || a.state(|s| !s.got.is_empty()));
        let Got::Files(got, true) = a.state(|s| s.got.remove(0)) else { panic!() };
        assert_eq!(got, [dir.join("a/pegar/Viaje")]);
        v.clip(13, vec![4; 3000]);
        until("el texto", || a.state(|s| matches!(&s.got[..], [Got::Clip(13, b)] if b.len() == 3000)));
        // Si uno se va, el otro lo sabe; y al volver se unen solos.
        drop(a);
        until("soltarse", || b.state(|s| s.peer.is_none()));
        let a = Link::new(plan(true, port, 5, &dir), |_| false);
        until("volver", || b.state(|s| s.peer.is_some()) && a.state(|s| s.peer.is_some()));
        drop((a, b));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn nothing_escapes_the_folder() {
        let dir = std::env::temp_dir().join(format!("dockito-inbound-{}", std::process::id()));
        fs::create_dir_all(dir.join("in")).unwrap();
        let mut i = Inbound::new(&dir.join("in"), &dir.join("pegar"));
        for name in ["../../fuera.txt", "/etc/x", "C:\\Windows\\x", "a/../../b"] {
            i.take(Msg::File(name.into(), 1, false)).unwrap();
            i.take(Msg::Piece(vec![1])).unwrap();
        }
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 1);
        // Más de lo anunciado, o a medias, no queda.
        i.take(Msg::File("z".into(), 2, false)).unwrap();
        assert!(i.take(Msg::End).is_err() && i.take(Msg::Piece(vec![1; 3])).is_err());
        drop(i);
        assert!(!dir.join("in/z").exists() && !dir.join("in/z.parcial").exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn edges_and_pushes() {
        // Dos monitores: el de la derecha es más bajo.
        let all = [(0, 0, 1920, 1080), (1920, 200, 3200, 920)];
        assert_eq!((edge(&all, (3199, 200), true, 0), edge(&all, (3199, 200), true, 40)), (Some(0.0), None));
        // Donde no hay monitor al lado, ese borde también es borde.
        assert!(edge(&all, (1919, 100), true, 40).is_some() && edge(&all, (1919, 500), true, 40).is_none() && edge(&all, (0, 540), false, 40).is_some());
        assert_eq!((gate(&all, 1.0, true), gate(&all, 0.0, false)), ((3199, 919), (0, 0)));
        assert_eq!((step(&all, (1919, 500), (10, 0)), step(&all, (1919, 100), (10, -200)), step(&all, (5, 5), (-90, 3))), ((1929, 500), (1919, 0), (0, 8)));
        let (mut p, t) = (Push::default(), Instant::now());
        let ms = |n| t + Duration::from_millis(n);
        // Un latigazo contra el borde no pasa; insistir, sí. Alejarse lo borra.
        assert!(!p.feel(Some(900), ms(0)) && !p.feel(Some(900), ms(60)));
        assert!(!p.feel(Some(10), ms(150)) && p.feel(Some(20), ms(170)));
        assert!(!p.feel(Some(5), ms(200)) && !p.feel(None, ms(210)) && !p.feel(Some(90), ms(400)));
    }
}
