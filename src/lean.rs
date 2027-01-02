//! "Windows ligero": lo que Windows deja encendido y casi nadie usa, con lo que gasta de verdad.
//! Se apaga con un solo permiso y se anota cómo estaba, para volver. Lo que cuida el PC (antivirus,
//! actualizaciones, firewall, aislamiento del núcleo) no está aquí, y la búsqueda tampoco: la lupa la usa.

use crate::{lang::tr, shell::{self, wide}};
use std::{collections::BTreeMap, fs, os::windows::process::CommandExt, path::PathBuf, sync::{Arc, Mutex}};
use windows::{
    Wdk::System::SystemInformation::{NtQuerySystemInformation, SystemProcessInformation},
    Win32::{Foundation::*, System::{Registry::*, Services::*, WindowsProgramming::SYSTEM_PROCESS_INFORMATION}, UI::WindowsAndMessaging::{GetWindowThreadProcessId, PostMessageW}},
    core::*,
};

/// Desde cuánta memoria, en KB, Windows le da a cada servicio su propio proceso.
const CONTROL: &str = r"SYSTEM\CurrentControlSet\Control";
const SPLIT: &str = "SvcHostSplitThresholdInKB";

/// Algo que se puede apagar.
pub struct Thing {
    name: [&'static str; 2],
    hint: [&'static str; 2],
    /// Servicios, y cómo arrancan de fábrica: 2 solos, 3 si alguien los pide, 5 solos pero después.
    services: &'static [(&'static str, u32)],
    /// Claves de todo el PC: dónde, nombre y valor que lo apaga. De fábrica no existen.
    values: &'static [(&'static str, &'static str, u32)],
    tasks: &'static [&'static str],
    /// Sus programas, para medirlos. Los que tienen `true` se cierran al apagarlo.
    exes: &'static [(&'static str, bool)],
    /// Si va en "Aligerar Windows".
    pub usual: bool,
}

/// Las nuevas van al final: lo anotado en cada PC las cuenta por su lugar. Los servicios salen de la guía de
/// Microsoft para Windows IoT Enterprise, que dice cuáles se pueden apagar; SysMain dice que no.
pub const THINGS: [Thing; 12] = [
    Thing {
        name: ["Telemetría", "Telemetry"], hint: ["Los datos de uso que Windows le envía a Microsoft.", "The usage data Windows sends to Microsoft."],
        services: &[("DiagTrack", 2)], values: &[], exes: &[("compattelrunner.exe", false)], usual: true,
        tasks: &[
            r"\Microsoft\Windows\Application Experience\Microsoft Compatibility Appraiser",
            r"\Microsoft\Windows\Application Experience\Microsoft Compatibility Appraiser Exp",
            r"\Microsoft\Windows\Customer Experience Improvement Program\Consolidator",
            r"\Microsoft\Windows\Customer Experience Improvement Program\UsbCeip",
        ],
    },
    Thing {
        name: ["Widgets y noticias de Windows", "Windows widgets and news"], hint: ["Los de Dockito siguen igual.", "The Dockito ones stay the same."],
        services: &[], tasks: &[], exes: &[("widgets.exe", true), ("widgetservice.exe", true)], usual: true,
        values: &[(r"SOFTWARE\Policies\Microsoft\Dsh", "AllowNewsAndInterests", 0), (r"SOFTWARE\Policies\Microsoft\Windows\Windows Feeds", "EnableFeeds", 0)],
    },
    Thing {
        name: ["Edge de fondo", "Edge in the background"], hint: ["Abierto sin que lo uses. Edge dirá que lo administra tu organización.", "Open without you using it. Edge will say it is managed by your organization."],
        services: &[], tasks: &[], exes: &[("msedge.exe", false)], usual: true,
        values: &[(r"SOFTWARE\Policies\Microsoft\Edge", "StartupBoostEnabled", 0), (r"SOFTWARE\Policies\Microsoft\Edge", "BackgroundModeEnabled", 0)],
    },
    Thing {
        name: ["Repartir actualizaciones", "Sharing updates"], hint: ["Tu PC les pasa trozos a otros equipos. Las tuyas llegan igual.", "Your PC sends pieces to other computers. Yours still arrive."],
        services: &[], tasks: &[], exes: &[], usual: true,
        values: &[(r"SOFTWARE\Policies\Microsoft\Windows\DeliveryOptimization", "DODownloadMode", 0)],
    },
    Thing {
        name: ["Mapas y multimedia en red", "Maps and network media"], hint: ["Mapas sin conexión, y pasar tu música a otros aparatos.", "Offline maps, and playing your music on other devices."],
        services: &[("MapsBroker", 5), ("WMPNetworkSvc", 3)], values: &[], tasks: &[], exes: &[], usual: true,
    },
    Thing {
        name: ["Impresión", "Printing"], hint: ["Apágala solo si nunca imprimes ni guardas como PDF.", "Turn it off only if you never print or save as PDF."],
        services: &[("Spooler", 2)], values: &[], tasks: &[], exes: &[("spoolsv.exe", false)], usual: false,
    },
    Thing {
        name: ["Copilot y Recall", "Copilot and Recall"], hint: ["La IA de Windows y sus capturas de lo que haces.", "The Windows AI and its snapshots of what you do."],
        services: &[], tasks: &[], exes: &[("copilot.exe", true)], usual: true,
        values: &[(r"SOFTWARE\Policies\Microsoft\Windows\WindowsCopilot", "TurnOffWindowsCopilot", 1), (r"SOFTWARE\Policies\Microsoft\Windows\WindowsAI", "DisableAIDataAnalysis", 1)],
    },
    Thing {
        name: ["Dibujos y noticias en la búsqueda", "Pictures and news in search"], hint: ["La búsqueda de Windows sigue igual, sin lo que baja de internet.", "Windows search stays the same, without what it downloads."],
        services: &[], tasks: &[], exes: &[], usual: true,
        values: &[(r"SOFTWARE\Policies\Microsoft\Windows\Windows Search", "EnableDynamicContentInWSB", 0)],
    },
    Thing {
        name: ["Servicios que casi nadie usa", "Services hardly anyone uses"], hint: ["Modo tienda, pagos por NFC, billetera y avisos de programas viejos.", "Store demo, NFC payments, wallet and old program notices."],
        services: &[("RetailDemo", 3), ("SEMgrSvc", 3), ("WalletService", 3), ("PcaSvc", 2), ("TrkWks", 2)], values: &[], tasks: &[], exes: &[], usual: true,
    },
    Thing {
        name: ["Enlace Móvil", "Phone Link"], hint: ["Apágalo si no usas la app de Microsoft. Dockito Drop sigue igual.", "Turn it off if you do not use the Microsoft app. Dockito Drop stays the same."],
        services: &[], tasks: &[], exes: &[("phoneexperiencehost.exe", true)], usual: false,
        values: &[(r"SOFTWARE\Policies\Microsoft\Windows\System", "EnableMmx", 0)],
    },
    Thing {
        name: ["Servicios de Xbox", "Xbox services"], hint: ["Apágalos solo si no juegas nada de Xbox ni de Game Pass.", "Turn them off only if you play nothing from Xbox or Game Pass."],
        services: &[("XblAuthManager", 3), ("XblGameSave", 3), ("XboxNetApiSvc", 3)], values: &[], tasks: &[], exes: &[], usual: false,
    },
    Thing {
        name: ["Un proceso por cada servicio", "One process per service"], hint: ["Apagado, van juntos y gastan menos. Se nota al reiniciar el PC.", "When off, they share and use less. Shows after you restart."],
        services: &[], tasks: &[], exes: &[], usual: false,
        values: &[(CONTROL, SPLIT, u32::MAX)],
    },
];

impl Thing {
    pub fn name(&self) -> &'static str {
        tr(self.name[0], self.name[1])
    }

    pub fn hint(&self) -> &'static str {
        tr(self.hint[0], self.hint[1])
    }
}

/// Lo anotado antes de cambiar algo. Este archivo lo puede escribir cualquier programa y lo que sale de
/// aquí corre con permiso de administrador: solo cuentan números, y solo para lo que está en `THINGS`.
type Before = BTreeMap<String, u32>;

fn file() -> PathBuf {
    shell::dir().join("ligero.txt")
}

fn read(text: &str) -> Before {
    text.lines().filter_map(|l| l.split_once('=').and_then(|(k, v)| Some((k.to_string(), v.parse().ok()?)))).collect()
}

fn write(b: &Before) {
    if b.is_empty() {
        let _ = fs::remove_file(file());
    } else {
        let _ = fs::write(file(), b.iter().map(|(k, v)| format!("{k}={v}\n")).collect::<String>());
    }
}

/// Un número de todo el PC.
fn number(key: &str, name: &str) -> Option<u32> {
    let (key, name, mut v, mut n) = (wide(key), wide(name), 0u32, 4u32);
    let r = unsafe { RegGetValueW(HKEY_LOCAL_MACHINE, PCWSTR(key.as_ptr()), PCWSTR(name.as_ptr()), RRF_RT_REG_DWORD, None, Some((&raw mut v).cast()), Some(&mut n)) };
    (r == ERROR_SUCCESS).then_some(v)
}

/// Cómo arranca un servicio, como en `Thing::services`; 4 es apagado. Sin dato, este Windows no lo trae.
fn start(service: &str) -> Option<u32> {
    let key = format!(r"SYSTEM\CurrentControlSet\Services\{service}");
    let n = number(&key, "Start")?;
    Some(if n == 2 && number(&key, "DelayedAutostart") == Some(1) { 5 } else { n })
}

/// El proceso de un servicio en marcha.
fn pid(service: &str) -> Option<u32> {
    unsafe {
        let all = OpenSCManagerW(None, None, SC_MANAGER_CONNECT).ok()?;
        let name = wide(service);
        let s = OpenServiceW(all, PCWSTR(name.as_ptr()), SERVICE_QUERY_STATUS);
        let (mut p, mut n) = (SERVICE_STATUS_PROCESS::default(), 0);
        let room = std::slice::from_raw_parts_mut((&raw mut p).cast::<u8>(), size_of::<SERVICE_STATUS_PROCESS>());
        let ok = s.as_ref().is_ok_and(|s| QueryServiceStatusEx(*s, SC_STATUS_PROCESS_INFO, Some(room), &mut n).is_ok());
        let _ = s.map(|s| CloseServiceHandle(s));
        let _ = CloseServiceHandle(all);
        (ok && p.dwProcessId != 0).then_some(p.dwProcessId)
    }
}

/// La memoria que solo usa cada proceso, por su número.
pub fn memory() -> std::collections::HashMap<u32, u64> {
    procs().into_iter().map(|p| (p.pid, p.mem)).collect()
}

/// Si ese programa está abierto, aunque sea de Windows.
pub fn running(exe: &str) -> bool {
    procs().iter().any(|p| p.exe == exe)
}

pub struct Proc {
    pub pid: u32,
    pub parent: u32,
    pub exe: String,
    pub mem: u64,
    /// Cuándo nació, y el tiempo de procesador que lleva, en unidades de 100 ns.
    pub born: u64,
    pub cpu: u64,
    /// Lo que ha leído y escrito, en bytes.
    pub disk: u64,
}

/// Todos los procesos, también los de Windows: abrirlos uno por uno pediría ser administrador.
pub fn procs() -> Vec<Proc> {
    let (mut b, mut n) = (vec![0u64; 1 << 16], 0u32);
    loop {
        let r = unsafe { NtQuerySystemInformation(SystemProcessInformation, b.as_mut_ptr().cast(), b.len() as u32 * 8, &mut n) };
        if r == STATUS_INFO_LENGTH_MISMATCH && b.len() < 1 << 23 {
            b = vec![0; b.len() * 2];
            continue;
        }
        if r.is_err() {
            return vec![];
        }
        break;
    }
    let (mut all, mut at) = (vec![], 0usize);
    loop {
        let p = unsafe { b.as_ptr().cast::<u8>().add(at).cast::<SYSTEM_PROCESS_INFORMATION>().read_unaligned() };
        let exe = if p.ImageName.Buffer.is_null() { String::new() } else { String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(p.ImageName.Buffer.0, p.ImageName.Length as usize / 2) }) };
        // De lo reservado: la memoria que solo usa él, cuándo nació, y su tiempo en lo suyo y dentro de Windows.
        let at8 = |i: usize| u64::from_ne_bytes(p.Reserved1[i..i + 8].try_into().unwrap());
        all.push(Proc {
            born: at8(24), cpu: at8(32) + at8(40), disk: (p.Reserved7[3] + p.Reserved7[4]) as u64,
            pid: p.UniqueProcessId.0 as usize as u32, parent: p.Reserved2 as usize as u32, exe: exe.to_lowercase(),
            // La misma que enseña el Administrador de tareas.
            mem: at8(0),
        });
        if p.NextEntryOffset == 0 {
            return all;
        }
        at += p.NextEntryOffset as usize;
    }
}

/// Lo que usa una cosa ahora, con lo que abrieron sus programas.
fn weight(t: &Thing, all: &[Proc], own: bool) -> u64 {
    // Con Edge abierto, lo que usa es de sus pestañas.
    if t.exes.iter().any(|e| e.0 == "msedge.exe") && shell::all_windows().into_iter().any(|h| {
        let mut id = 0;
        unsafe { GetWindowThreadProcessId(h, Some(&mut id)) };
        all.iter().any(|p| p.pid == id && p.exe == "msedge.exe")
    }) {
        return 0;
    }
    let mut mine: Vec<u32> = all.iter().filter(|p| t.exes.iter().any(|e| e.0 == p.exe)).map(|p| p.pid).collect();
    // Con poca memoria, Windows junta varios servicios en un proceso: ahí no se sabe cuál gasta.
    if own {
        mine.extend(t.services.iter().filter_map(|s| pid(s.0)));
    }
    let mut at = 0;
    while at < mine.len() {
        let kids: Vec<u32> = all.iter().filter(|p| p.parent == mine[at] && p.pid != 0 && !mine.contains(&p.pid)).map(|p| p.pid).collect();
        mine.extend(kids);
        at += 1;
    }
    mine.sort();
    mine.dedup();
    all.iter().filter(|p| mine.contains(&p.pid)).map(|p| p.mem).sum()
}

/// Si está encendida; sin dato, este Windows no la trae.
fn lit(t: &Thing) -> Option<bool> {
    let services: Vec<u32> = t.services.iter().filter_map(|s| start(s.0)).collect();
    if services.is_empty() && t.values.is_empty() {
        return None;
    }
    Some(services.len() + t.values.len() > off(t))
}

/// Cuántas de sus piezas están apagadas.
fn off(t: &Thing) -> usize {
    t.services.iter().filter(|s| start(s.0) == Some(4)).count() + t.values.iter().filter(|v| number(v.0, v.1) == Some(v.2)).count()
}

#[derive(Default, Clone)]
pub struct Seen {
    /// Por cada cosa: si está encendida y cuánta memoria usa.
    pub things: Vec<Option<(bool, u64)>>,
    /// Memoria en uso y total, y cuántos procesos hay.
    pub ram: (u64, u64),
    pub procs: usize,
    /// Lo que usaba lo que se apagó, en bytes; sin dato si Dockito no ha apagado nada.
    pub saved: Option<u64>,
    pub busy: bool,
}

fn see() -> Seen {
    let ram = crate::ram::used();
    let all = procs();
    let own = ram.1 / 1024 > number(CONTROL, SPLIT).unwrap_or(3_670_016) as u64;
    let before = read(&fs::read_to_string(file()).unwrap_or_default());
    Seen {
        things: THINGS.iter().map(|t| lit(t).map(|on| (on, weight(t, &all, own)))).collect(),
        ram, procs: all.len(),
        saved: (!before.is_empty()).then(|| before.get("kb").copied().unwrap_or(0) as u64 * 1024), busy: false,
    }
}

/// Si el XML de una tarea dice que está apagada. Sus desencadenadores también lo dicen, antes o después de los ajustes.
fn asleep(xml: &str) -> bool {
    xml.split_once("<Settings>").and_then(|x| x.1.split_once("</Settings>")).is_some_and(|x| x.0.contains("<Enabled>false</Enabled>"))
}

fn sleeps(task: &str) -> bool {
    // El estado viene traducido; en el XML no.
    let out = std::process::Command::new("schtasks.exe").args(["/query", "/xml", "/tn", task]).creation_flags(0x08000000).output();
    out.is_ok_and(|o| asleep(&String::from_utf8_lossy(&o.stdout)))
}

/// Las órdenes para apagar una cosa, anotando antes cómo estaba. Lo que ya estaba apagado también se anota,
/// para no encenderlo al volver; salvo que Dockito ya la hubiera apagado (`again`): entonces fue él.
fn turn_off(t: &Thing, b: &mut Before, again: bool) -> Vec<String> {
    let (mut out, dir) = (vec![], shell::system32());
    for (s, _) in t.services {
        let now = start(s);
        if now == Some(4) && !again {
            b.insert(s.to_string(), 4);
        }
        if let Some(n) = now.filter(|n| *n != 4) {
            b.insert(s.to_string(), n + if pid(s).is_some() { 8 } else { 0 });
            out.push(format!(r"{dir}\sc.exe config {s} start= disabled"));
            out.push(format!(r"{dir}\sc.exe stop {s}"));
        }
    }
    for (key, name, off) in t.values {
        let now = number(key, name);
        if now == Some(*off) {
            if !again {
                b.insert(name.to_string(), *off);
            }
        } else {
            match now {
                Some(v) => _ = b.insert(name.to_string(), v),
                None => _ = b.remove(*name),
            }
            out.push(format!(r#"{dir}\reg.exe add "HKLM\{key}" /v {name} /t REG_DWORD /d {off} /f"#));
        }
    }
    for (i, task) in t.tasks.iter().enumerate() {
        if !again && sleeps(task) {
            b.insert(format!("tarea{i}"), 0);
        }
        out.push(format!(r#"{dir}\schtasks.exe /change /tn "{task}" /disable"#));
    }
    out.extend(t.exes.iter().filter(|e| e.1).map(|e| format!(r"{dir}\taskkill.exe /f /t /im {}", e.0)));
    out
}

/// Y las que la dejan como estaba; lo que no se anotó, como viene de fábrica.
fn turn_on(t: &Thing, b: &Before) -> Vec<String> {
    let (mut out, dir) = (vec![], shell::system32());
    for (s, usual) in t.services {
        if start(s) != Some(4) {
            continue;
        }
        let was = b.get(*s).copied().unwrap_or(usual + if *usual == 2 { 8 } else { 0 });
        let how = match was & 7 { 2 => "auto", 3 => "demand", 5 => "delayed-auto", _ => continue };
        out.push(format!(r"{dir}\sc.exe config {s} start= {how}"));
        if was & 8 != 0 {
            out.push(format!(r"{dir}\sc.exe start {s}"));
        }
    }
    for (key, name, off) in t.values.iter().filter(|v| number(v.0, v.1) == Some(v.2)) {
        out.push(match b.get(*name) {
            Some(v) if v == off => continue,
            Some(v) => format!(r#"{dir}\reg.exe add "HKLM\{key}" /v {name} /t REG_DWORD /d {v} /f"#),
            None => format!(r#"{dir}\reg.exe delete "HKLM\{key}" /v {name} /f"#),
        });
    }
    out.extend(t.tasks.iter().enumerate().filter(|(i, _)| !b.contains_key(&format!("tarea{i}"))).map(|(_, t)| format!(r#"{dir}\schtasks.exe /change /tn "{t}" /enable"#)));
    out
}

/// Deja cada cosa como dice `want`, con un solo permiso. Lo que no cambie, no se toca.
/// `also` va en el mismo permiso.
fn apply(want: &[Option<bool>], also: Vec<String>) {
    let was = see();
    let mut b = read(&fs::read_to_string(file()).unwrap_or_default());
    let mut all = vec![];
    let changes: Vec<(usize, bool, u64, usize)> = want.iter().enumerate().filter_map(|(i, w)| {
        let (on, mem) = (*was.things.get(i)?)?;
        w.filter(|w| *w != on).map(|w| (i, w, mem, off(&THINGS[i])))
    }).collect();
    for (i, on, ..) in &changes {
        all.extend(if *on { turn_on(&THINGS[*i], &b) } else { { let again = b.contains_key(&format!("cosa{i}")); turn_off(&THINGS[*i], &mut b, again) } });
    }
    all.extend(also);
    if all.is_empty() {
        return;
    }
    // Se anota antes de cambiar nada: si algo se corta a la mitad, se puede volver.
    write(&b);
    shell::elevated(&all);
    // Con lo que quedó de verdad: a un permiso se le puede decir que no.
    let mut kb = b.get("kb").copied().unwrap_or(0);
    for (i, on, mem, was) in changes {
        let t = &THINGS[i];
        let done = lit(t) == Some(on);
        // También si solo se pudo una parte: esa también hay que devolverla.
        if !on && (done || off(t) > was) {
            kb += (mem / 1024) as u32;
            // Aunque todo estuviera como de fábrica, queda constancia de que lo apagó Dockito.
            b.insert(format!("cosa{i}"), (mem / 1024) as u32);
        } else if on == done {
            kb = kb.saturating_sub(b.remove(&format!("cosa{i}")).unwrap_or(0));
            t.services.iter().for_each(|s| _ = b.remove(s.0));
            t.values.iter().for_each(|v| _ = b.remove(v.1));
            (0..t.tasks.len()).for_each(|n| _ = b.remove(&format!("tarea{n}")));
        }
    }
    b.insert("kb".into(), kb);
    if !b.keys().any(|k| k.starts_with("cosa")) {
        b.clear();
    }
    write(&b);
}

/// Lo que apagó Dockito vuelve a estar encendido.
pub fn back(also: Vec<String>) {
    let b = read(&fs::read_to_string(file()).unwrap_or_default());
    if !b.is_empty() || !also.is_empty() {
        apply(&(0..THINGS.len()).map(|i| b.contains_key(&format!("cosa{i}")).then_some(true)).collect::<Vec<_>>(), also);
    }
}

pub struct Lean {
    pub seen: Arc<Mutex<Seen>>,
    /// Lo que se movió y falta aplicar.
    pub want: Vec<Option<bool>>,
}

/// Un botón de la página.
#[derive(Clone, Copy, PartialEq)]
pub enum Go {
    Flip(usize),
    /// Lo que se movió; si no se movió nada, lo de siempre.
    Apply,
    Back,
}

impl Lean {
    pub fn new(hwnd: HWND, msg: u32) -> Self {
        let l = Self { seen: Default::default(), want: vec![None; THINGS.len()] };
        l.work(hwnd, msg, || {});
        l
    }

    fn work(&self, hwnd: HWND, msg: u32, job: impl FnOnce() + Send + 'static) {
        let (seen, hwnd) = (self.seen.clone(), hwnd.0 as isize);
        if std::mem::replace(&mut seen.lock().unwrap().busy, true) {
            return;
        }
        std::thread::spawn(move || {
            job();
            let now = see();
            *seen.lock().unwrap() = now;
            let _ = unsafe { PostMessageW(Some(HWND(hwnd as *mut _)), msg, WPARAM(0), LPARAM(0)) };
        });
    }

    /// Cómo se ve el interruptor.
    pub fn shown(&self, i: usize, on: bool) -> bool {
        self.want[i].unwrap_or(on)
    }

    pub fn run(&mut self, go: Go, hwnd: HWND, msg: u32) {
        let s = self.seen.lock().unwrap().clone();
        if s.busy {
            return;
        }
        match go {
            Go::Flip(i) => {
                if let Some(Some((on, _))) = s.things.get(i) {
                    self.want[i] = if self.want[i].is_some() { None } else { Some(!on) };
                }
            }
            Go::Apply => {
                let mut want = std::mem::replace(&mut self.want, vec![None; THINGS.len()]);
                if want.iter().all(Option::is_none) {
                    want = THINGS.iter().map(|t| t.usual.then_some(false)).collect();
                }
                self.work(hwnd, msg, move || apply(&want, vec![]));
            }
            Go::Back => {
                self.want.fill(None);
                self.work(hwnd, msg, || back(vec![]));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_numbers_come_back_as_admin() {
        let b = read("DiagTrack=13\nSpooler=2 & calc.exe\nDODownloadMode=\" & calc\nEnableFeeds=2\nbasura\n");
        assert_eq!(b, Before::from([("DiagTrack".into(), 13), ("EnableFeeds".into(), 2)]));
        for t in &THINGS {
            for line in turn_on(t, &b).iter().chain(&turn_off(t, &mut Before::new(), false)) {
                assert!(line.starts_with(&shell::system32()) && !line.contains('&') && !line.contains('|'), "{line}");
            }
        }
    }

    #[test]
    fn a_trigger_that_is_off_is_not_the_task() {
        assert!(!asleep("<Settings><Hidden>true</Hidden></Settings><Triggers><Enabled>false</Enabled></Triggers>"));
        assert!(asleep("<Triggers><Enabled>true</Enabled></Triggers><Settings><Enabled>false</Enabled></Settings>"));
    }

    #[test]
    fn processes_are_seen_with_their_memory() {
        let all = procs();
        let me = all.iter().find(|p| p.pid == std::process::id()).expect("este proceso");
        assert!(me.mem > 500_000 && all.len() > 20, "{} {}", me.mem, all.len());
        // El de los servicios es de Windows y aun así se mide.
        assert!(all.iter().any(|p| p.exe == "services.exe" && p.mem > 0));
    }
}
