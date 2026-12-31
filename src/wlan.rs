//! Solo rama prueba.
use crate::{wlan_real, wifi::*};
use std::{sync::Mutex, time::{Duration, Instant}};
static ON: Mutex<String> = Mutex::new(String::new());
pub struct Wlan { real: Option<wlan_real::Wlan>, trying: Option<(String, bool, Instant)>, failed: Option<(String, Fail)> }
fn mode() -> String { std::fs::read_to_string(std::path::PathBuf::from(std::env::var("APPDATA").unwrap()).join("Dockito/redes.txt")).unwrap_or_default().trim().into() }
fn note(t: String) { use std::io::Write; if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(std::path::PathBuf::from(std::env::var("APPDATA").unwrap()).join("Dockito/depura.txt")) { let _ = writeln!(f, "{t}"); } }
impl Wlan {
    pub fn open() -> Option<Self> {
        let real = wlan_real::Wlan::open();
        let m = mode();
        note(format!("wlan de verdad: {}, modo {m}", real.is_some()));
        if m.is_empty() { return real.map(|r| Self { real: Some(r), trying: None, failed: None }); }
        let mut on = ON.lock().unwrap(); if on.is_empty() { *on = crate::lang::tr("Casa", "Home").into(); }
        Some(Self { real: None, trying: None, failed: None })
    }
    pub fn busy(&self) -> bool { self.trying.is_some() || self.real.as_ref().is_some_and(|r| r.busy()) }
    pub fn look(&mut self) -> Wifi {
        if let Some(r) = &mut self.real { return r.look(); }
        if mode() == "bloqueado" { return Wifi { blocked: true, ready: true, ..Default::default() }; }
        if let Some((n, ok, at)) = self.trying.clone() && at.elapsed() > Duration::from_millis(1500) {
            note(format!("fin {n}: {ok}"));
            if ok { *ON.lock().unwrap() = n; } else { self.failed = Some((n, Fail::Key)); }
            self.trying = None;
        }
        let on = ON.lock().unwrap().clone();
        let all = [(crate::lang::tr("Casa", "Home"), "Casa", 4, 7), (crate::lang::tr("Vecinos", "Neighbors"), "", 4, 7), (crate::lang::tr("Oficina", "Office"), "Oficina", 2, 9), (crate::lang::tr("Café Central", "Corner Café"), "", 3, 1), (crate::lang::tr("Biblioteca", "Library"), "", 1, 7), ("Universidad", "", 2, 6), ("Piso 3", "", 3, 9), ("Piso 4", "", 1, 4), ("Impresora", "", 1, 7), ("Taller", "", 1, 7)];
        let nets = tidy(all.iter().map(|&(n, p, b, a)| Net { name: n.into(), ssid: n.into(), profile: p.into(), bars: b, on: on == n, lock: Lock::new(a != 1, a, 4) }).collect());
        Wifi { nets, trying: self.trying.as_ref().map(|t| t.0.clone()), failed: self.failed.clone(), blocked: false, ready: true }
    }
    pub fn join(&mut self, name: &str, key: Option<&str>) {
        if let Some(r) = &mut self.real { return r.join(name, key); }
        note(format!("entrar {name}: {key:?}")); self.failed = None;
        self.trying = Some((name.into(), key != Some("clave-mala"), Instant::now()));
    }
    pub fn leave(&mut self) { if let Some(r) = &mut self.real { return r.leave(); } note("salir".into()); *ON.lock().unwrap() = "-".into(); }
}
