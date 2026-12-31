//! Solo pruebas: el otro PC. Hace lo que diga %APPDATA%\Dockito\otro.txt y anota lo que oye en otro.log.
use crate::{dock::hands, link::{self, *}, shell};
use std::{fs, io::Write, net::IpAddr, path::PathBuf, sync::{Mutex, mpsc}, time::{Duration, Instant}};

static GUEST: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static LOG: Mutex<()> = Mutex::new(());
fn log(t: String) {
    let _g = LOG.lock().unwrap();
    let ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() % 10_000_000;
    if let Ok(mut f) = fs::OpenOptions::new().append(true).create(true).open(shell::dir().join("otro.log")) { let _ = writeln!(f, "{ms} {t}"); }
}

pub fn run(host: bool) {
    let to = std::env::temp_dir().join("otro"); let _ = fs::create_dir_all(&to);
    let (tx, rx) = mpsc::channel();
    let open = |key, ip: Option<IpAddr>, tx: mpsc::Sender<Msg>| Link::new(Plan { key, name: std::env::var("OTRO").unwrap_or("PC de la sala".into()), host, ip, port: PORT, paste: to.join("pegar"), to: to.clone(), chance: shell::chance, home: shell::home_address }, move |n| {
        use std::sync::atomic::Ordering::Relaxed;
        match n {
            News::Hands(m) => { log(format!("oye {m:?}")); if matches!(m, Msg::Enter(_)) { GUEST.store(true, Relaxed); } if matches!(m, Msg::Leave) { GUEST.store(false, Relaxed); } let _ = tx.send(m); }
            News::State => log("estado".into()),
            News::Got => {}
        }
        GUEST.load(Relaxed)
    });
    let t = Instant::now();
    let temp = hands::stretch(&link::typed(&link::code(&[7; 32])).unwrap()).unwrap();
    log(format!("clave en {} ms", t.elapsed().as_millis()));
    let l = open(temp, None, tx.clone());
    while !l.state(|s| s.peer.is_some()) { std::thread::sleep(Duration::from_millis(20)); }
    log(format!("conocidos en {} ms", t.elapsed().as_millis()));
    let key = if host {
        let k = shell::chance().unwrap(); l.voice().say(Msg::Gift(k.to_vec()));
        while rx.recv().unwrap() != Msg::Thanks {}
        k
    } else {
        loop { if let Msg::Gift(k) = rx.recv().unwrap() { l.voice().say(Msg::Thanks); while l.state(|s| s.peer.is_some()) { std::thread::sleep(Duration::from_millis(20)); } break k.try_into().unwrap(); } }
    };
    let ip = l.state(|s| s.ip); drop(l);
    let l = open(key, ip, tx.clone()); let v = l.voice();
    let orders = shell::dir().join("otro.txt");
    loop {
        for g in l.state(|s| std::mem::take(&mut s.got)) { match g { Got::Clip(k, b) => log(format!("copiado {k} {} {:?}", b.len(), String::from_utf16_lossy(&b.as_chunks::<2>().0.iter().take(40).map(|c| u16::from_le_bytes(*c)).collect::<Vec<_>>()))), Got::Files(f, p) => log(format!("archivos {p} {f:?} {}", f.iter().map(|f| fs::metadata(f).map_or(0, |m| m.len())).sum::<u64>())), Got::Heavy => log("pesado".into()) } }
        if let Ok(t) = fs::read_to_string(&orders) && !t.trim().is_empty() && t.ends_with(".\r\n") {
            let _ = fs::remove_file(&orders);
            for o in t.lines() {
                let p: Vec<&str> = o.split('|').collect(); let n = |i: usize| p.get(i).and_then(|v| v.trim().parse::<i32>().ok()).unwrap_or(0);
                let _ = match p[0] {
                    "entra" => v.say(Msg::Enter(n(1) as f32 / 100.0)), "sale" => v.say(Msg::Leave), "vuelve" => v.say(Msg::Back(n(1) as f32 / 100.0)),
                    "mueve" => v.say(Msg::Move(n(1), n(2))), "boton" => v.say(Msg::Button(n(1) as u8, n(2) == 1)), "rueda" => v.say(Msg::Wheel(false, n(1))),
                    "tecla" => v.say(Msg::Key { vk: n(1) as u16, scan: n(2) as u16, more: n(3) == 1, down: n(4) == 1 }),
                    "lado" => v.say(Msg::Side(n(1) == 1)), "ping" => v.say(Msg::Ping), "espera" => { std::thread::sleep(Duration::from_millis(n(1) as u64)); true }
                    "copia" => { v.clip(13, format!("{}\0", p[1]).encode_utf16().flat_map(u16::to_le_bytes).collect()); true }
                    "archivo" => v.files(vec![PathBuf::from(p[1])], false, u64::MAX), "pega" => v.files(vec![PathBuf::from(p[1])], true, u64::MAX),
                    "chao" => v.say(Msg::Bye), "fin" => { std::process::exit(0) } _ => true };
            }
            log("hecho".into());
        }
        std::thread::sleep(Duration::from_millis(30));
    }
}
