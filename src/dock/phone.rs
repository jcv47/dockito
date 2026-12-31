//! El celular como control remoto, del lado del dock: hace lo que pide, le cuenta qué suena, y guarda
//! los celulares unidos. La conexión está en `crate::phone`.

use super::{hands::vault, settings::*, *};
use crate::{beam, jobs::{self, Job}, media::Cmd as Play, phone::{Host, News, PORT, Phone}, quick::{Cmd, Quick}};
use std::sync::{Mutex, atomic::Ordering::Relaxed};

/// Lo que llegó y el dock no ha atendido.
static MAIL: Mutex<Vec<News>> = Mutex::new(vec![]);
/// Lo que se deja ver un código.
const VALID: Duration = Duration::from_secs(300);
/// Lo que un enlace espera en el dock.
const WAIT: Duration = Duration::from_secs(1800);
/// Cómo empieza su sitio en el dock; sigue el navegador, que da el icono.
pub const LINK: &str = "enlace|";

#[derive(Default)]
pub struct Phones {
    host: Option<Host>,
    list: Vec<Phone>,
    read: bool,
    /// Solo mientras alguien tiene la página abierta.
    quick: Option<Quick>,
    code: Option<(Vec<Vec<bool>>, Instant)>,
    /// Un enlace que llegó, su navegador, de quién es y cuándo.
    pub link: Option<(String, String, String, Instant)>,
    /// Por qué no se pudo.
    why: Option<&'static str>,
}

/// Lo que muestra la página de ajustes.
pub struct Seen {
    names: Vec<String>,
    code: Option<Vec<Vec<bool>>>,
    why: Option<&'static str>,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Take {
    Open,
    Copy,
    Drop,
}

/// Solo páginas: nada que abra un programa o un archivo.
fn is_link(t: &str) -> bool {
    let low = t.get(..8).unwrap_or(t).to_lowercase();
    (low.starts_with("http://") || low.starts_with("https://")) && t.len() > 10 && t.len() < 2000 && !t.contains(|c: char| c.is_whitespace() || c.is_control() || c == '"')
}

/// El sitio de un enlace, para su etiqueta.
pub fn site(url: &str) -> &str {
    let host = url.split("//").nth(1).unwrap_or(url).split(['/', '?', '#']).next().unwrap_or_default();
    let host = host.rsplit('@').next().unwrap_or(host);
    host.strip_prefix("www.").unwrap_or(host)
}

fn file() -> PathBuf {
    shell::dir().join("celulares.bin")
}

/// Por celular: identificación (12), clave (32), largo del nombre y nombre.
fn pack(list: &[Phone]) -> Vec<u8> {
    list.iter().flat_map(|p| [p.id.as_bytes(), &p.key, &[p.name.len() as u8], p.name.as_bytes()].concat()).collect()
}

fn unpack(mut b: &[u8]) -> Vec<Phone> {
    std::iter::from_fn(|| {
        let (id, rest) = b.split_first_chunk::<12>()?;
        let (key, rest) = rest.split_first_chunk::<32>()?;
        let (n, rest) = rest.split_first()?;
        let (name, rest) = rest.split_at_checked(*n as usize)?;
        b = rest;
        Some(Phone { id: String::from_utf8_lossy(id).into_owned(), key: *key, name: String::from_utf8_lossy(name).into_owned() })
    }).collect()
}

impl Phones {
    pub fn seen(&self) -> Seen {
        Seen { names: self.list.iter().map(|p| p.name.clone()).collect(), code: self.code.as_ref().map(|c| c.0.clone()), why: self.why }
    }

    /// Si alguien tiene abierta la página.
    pub fn watched(&self) -> bool {
        self.host.as_ref().is_some_and(Host::watched)
    }

    fn save(&self) {
        // Solo este usuario, en este PC, puede leerlo.
        if let Some(b) = vault(&pack(&self.list), true) {
            let _ = fs::write(file(), b);
        }
    }
}

impl App {
    /// Al día con los ajustes. Sin celulares ni código a la vista no se escucha a nadie.
    pub fn keep_phones(&mut self) {
        let p = &mut self.phones;
        if !std::mem::replace(&mut p.read, true) {
            p.list = fs::read(file()).ok().and_then(|b| vault(&b, false)).map(|b| unpack(&b)).unwrap_or_default();
        }
        cast::ALLOWED.store(self.cfg.phone && self.cfg.phone_screen, Relaxed);
        let want = self.cfg.phone && (!p.list.is_empty() || p.code.is_some());
        if !want {
            (p.host, p.quick, p.code) = (None, None, None);
        } else if p.host.is_none() {
            let dock = self.hwnd.0 as isize;
            p.host = Host::new(PORT, p.list.clone(), shell::chance, cast::look, move |n| {
                // Los toques no esperan al dock.
                if matches!(&n, News::Do(_, order) if cast::touch(order)) {
                    return;
                }
                MAIL.lock().unwrap().push(n);
                let _ = unsafe { PostMessageW(Some(HWND(dock as *mut _)), WM_PHONE, WPARAM(0), LPARAM(0)) };
            }).ok();
        }
    }

    /// Algo de la página «Celular»: 0 muestra un código, 1 lo quita, y de 2 en adelante olvida un celular.
    pub fn run_phone(&mut self, what: usize) {
        self.phones.why = None;
        match what {
            0 => {
                let Some(ip) = shell::home_address() else {
                    self.phones.why = Some(tr("Conéctate primero a tu red.", "Connect to your network first."));
                    return;
                };
                self.phones.code = Some((vec![], Instant::now()));
                self.cfg.phone = true;
                self.keep_phones();
                self.save_config();
                match self.phones.host.as_ref().and_then(|h| h.invite(ip)) {
                    Some(url) => self.phones.code = Some((beam::code(&url), Instant::now())),
                    None => (self.phones.code, self.phones.why) = (None, Some(tr("Otro programa usa el puerto 47821 en este PC.", "Another program is using port 47821 on this PC."))),
                }
            }
            1 => self.hide_code(),
            n => {
                if n - 2 < self.phones.list.len() {
                    let gone = self.phones.list.remove(n - 2);
                    self.phones.host.iter().for_each(|h| h.forget(&gone.id));
                    self.phones.save();
                    self.keep_phones();
                }
            }
        }
        self.settings.iter_mut().for_each(|s| s.dirty = true);
    }

    fn hide_code(&mut self) {
        self.phones.code = None;
        self.phones.host.iter().for_each(Host::uninvite);
        self.keep_phones();
    }

    pub fn phone_news(&mut self) {
        for n in std::mem::take(&mut *MAIL.lock().unwrap()) {
            match n {
                News::Met(phone) => {
                    self.tray.news = Some((say!("{} unido", "{} linked", phone.name), Instant::now(), true));
                    self.touch_top();
                    self.phones.list.push(phone);
                    self.phones.save();
                    self.hide_code();
                    self.settings.iter_mut().for_each(|s| s.dirty = true);
                }
                News::Do(name, order) => match order.strip_prefix("manda ") {
                    Some(text) => self.phone_gave(text.trim(), name),
                    None => self.phone_do(&order),
                },
            }
        }
        self.phone_show();
    }

    fn phone_do(&mut self, order: &str) {
        let play = |cmd| self.media().iter().for_each(|m| m.send(cmd));
        let loud = |cmd| if let Some(q) = &self.phones.quick { q.send(cmd) };
        match order {
            "antes" => play(Play::Previous),
            "pausa" => play(Play::Toggle),
            "luego" => play(Play::Next),
            "callar" => {
                let quiet = self.phones.quick.as_ref().and_then(|q| q.state().volume).is_some_and(|v| v.1);
                loud(Cmd::Mute(!quiet));
            }
            // Solo estas cuatro teclas, a la ventana que esté al frente.
            "atras" => shell::keys(&[VK_LEFT]),
            "sigue" => shell::keys(&[VK_RIGHT]),
            "empieza" => shell::keys(&[VK_F5]),
            "termina" => shell::keys(&[VK_ESCAPE]),
            "trae" => {
                let text = tray::copied(self.hwnd).unwrap_or_default();
                self.phones.host.iter().for_each(|h| h.hand(text.clone()));
            }
            "bloquear" => shell::power(0),
            "suspender" => shell::power(1),
            "reiniciar" => shell::power(2),
            "apagar" => shell::power(3),
            _ => {
                if let Some(v) = order.strip_prefix("vol ").and_then(|v| v.parse::<u8>().ok()) {
                    loud(Cmd::Volume(v.min(100) as f32 / 100.0));
                }
            }
        }
    }

    /// Un enlace espera en el dock, sin abrirse solo; un texto queda listo para pegar.
    fn phone_gave(&mut self, text: &str, from: String) {
        if text.is_empty() {
            return;
        }
        let news = if is_link(text) {
            let browser = shell::browser().unwrap_or_default();
            self.bounce.push((format!("{LINK}{browser}"), Instant::now()));
            let news = say!("Enlace de {from}", "Link from {from}");
            self.phones.link = Some((text.into(), browser, from, Instant::now()));
            self.refresh();
            (news, true)
        } else {
            // Los programas viejos solo entienden el salto de línea de Windows.
            let text = text.replace("\r\n", "\n").replace('\n', "\r\n");
            let wide: Vec<u8> = text.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect();
            match tray::put(self.hwnd, tray::TEXT, &wide) {
                true => (say!("Copiado de {from}", "Copied from {from}"), true),
                false => (tr("Otro programa ocupa el portapapeles", "Another program is using the clipboard").into(), false),
            }
        };
        self.tray.news = Some((news.0, Instant::now(), news.1));
        self.touch_top();
    }

    /// Lo que se elige con el enlace: abrirlo, copiarlo o quitarlo.
    pub fn use_link(&mut self, how: Take) {
        let Some((url, ..)) = &self.phones.link else { return };
        match how {
            Take::Open => shell::open(url, ""),
            Take::Copy => _ = tray::put(self.hwnd, tray::TEXT, &url.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect::<Vec<_>>()),
            Take::Drop => {}
        }
        if how != Take::Copy {
            self.phones.link = None;
            self.refresh();
        }
    }

    /// Lo que se ve en el celular.
    fn phone_show(&mut self) {
        let Some(h) = &self.phones.host else { return };
        if !h.watched() {
            self.phones.quick = None;
            return;
        }
        let quick = self.phones.quick.get_or_insert_with(|| Quick::new(self.hwnd, WM_PHONE, None, false));
        let volume = quick.state().volume;
        let song = self.song_now();
        let (title, artist, playing) = song.as_ref().map_or(("", "", false), |s| (&*s.title, &*s.artist, s.playing));
        let much = volume.map_or(String::new(), |v| format!("{:.0}", v.0 * 100.0));
        let on = |b| if b { "1" } else { "" };
        let name = std::env::var("COMPUTERNAME").unwrap_or_default();
        if let Some(h) = &self.phones.host {
            h.show(&[&name, title, artist, on(playing), &much, on(volume.is_some_and(|v| v.1)), on(self.cfg.phone_screen)]);
        }
    }

    /// Que nadie mire la pantalla sin que se note.
    pub fn phone_job(&self) -> Option<Job> {
        cast::live().then(|| Job { kind: jobs::Kind::Seen, name: tr("Tu pantalla se ve en el celular", "Your screen is on the phone").into(), note: tr("Se apaga en Ajustes > Otros aparatos", "Turn it off in Settings > Devices").into(), part: None, done: false, window: 0, path: String::new() })
    }

    /// Una vez por segundo.
    pub fn phone_tick(&mut self) {
        // El código no se queda sirviendo si ya nadie lo está mirando.
        let open = self.settings.as_ref().is_some_and(|s| s.tab == DEVICES && s.page == Some(1));
        if self.phones.code.as_ref().is_some_and(|c| !open || c.1.elapsed() > VALID) {
            self.hide_code();
            self.settings.iter_mut().for_each(|s| s.dirty = true);
        }
        if self.phones.link.as_ref().is_some_and(|l| l.3.elapsed() > WAIT) {
            self.use_link(Take::Drop);
        }
        self.phone_show();
    }
}

impl Ui<'_> {
    pub fn phones(&mut self, v: &Seen) {
        self.title(tr("Otros aparatos", "Devices"));
        self.halves(devices(), true);
        let (left, right, dim) = (SIDE + 40.0, W - 40.0, self.dim());
        self.text(tr("Tu celular como control remoto", "Your phone as a remote control"), SIDE + 24.0, self.y + 10.0, 0.0, 16.0, 600, self.fg);
        self.text(tr("Música, volumen, diapositivas, y bloquear o apagar el PC. Sin instalar nada en el celular.", "Music, volume, slides, and locking or shutting down the PC. Nothing to install on the phone."), SIDE + 24.0, self.y + 34.0, 0.0, 12.0, 400, dim);
        self.text(tr("Funciona en tu misma red y va cifrado. Un celular unido puede apagar este PC: une solo los tuyos.", "It works on your own network, encrypted. A linked phone can turn this PC off: link only yours."), SIDE + 24.0, self.y + 52.0, 0.0, 12.0, 400, dim);
        self.y += 74.0;
        if let Some(code) = v.code.as_ref().filter(|c| !c.is_empty()) {
            const BOX: f32 = 200.0;
            self.sheet(BOX + 32.0);
            self.qr(code, left - 8.0, self.y + 16.0, BOX);
            let x = left + BOX + 14.0;
            for (i, t) in [
                tr("Escanéalo con la cámara del celular.", "Scan it with your phone's camera."),
                tr("Sirve una sola vez.", "It works only once."),
                tr("Luego, en el navegador, elige", "Then, in the browser, choose"),
                tr("«Agregar a pantalla de inicio».", "“Add to Home Screen”."),
            ].into_iter().enumerate() {
                self.fit(t, x, self.y + 48.0 + i as f32 * 22.0, 0.0, 13.0, 400, self.fg, right - x);
            }
            self.button(tr("Cancelar", "Cancel"), x, self.y + 170.0, 92.0, self.fg, Do::Phone(1));
            self.y += BOX + 46.0;
        } else {
            self.sheet(64.0);
            let cy = self.y + 32.0;
            self.text(tr("Unir un celular", "Link a phone"), left, cy - 8.0, 0.0, 14.0, 400, self.fg);
            self.text(v.why.unwrap_or(tr("Muestra un código QR para la cámara.", "Shows a QR code for the camera.")), left, cy + 10.0, 0.0, 11.5, 400, dim);
            // Un botón más de los que caben no serviría de nada.
            if v.names.len() < 5 {
                self.button(tr("Mostrar código", "Show code"), right - 124.0, cy, 124.0, accent(), Do::Phone(0));
            }
            self.y += 78.0;
        }
        if v.names.is_empty() {
            return;
        }
        let few = if v.code.is_some() { 2 } else { 5 };
        self.card(2 + v.names.len().min(few));
        self.flag(tr("Control desde el celular", "Remote control from the phone"), tr("Apagado, el PC no escucha a ningún celular.", "When off, the PC listens to no phone."), "celular");
        self.flag(tr("Ver y tocar la pantalla", "See and touch the screen"), tr("El celular o la tablet muestra tu pantalla o una ventana, y tocarla es hacer clic.", "The phone or tablet shows your screen or a window, and a tap is a click."), "celular_pantalla");
        for (i, name) in v.names.iter().enumerate().take(few) {
            let cy = self.y + ROW / 2.0;
            self.text("\u{e8ea}", left + 8.0, cy, 0.5, 16.0, 400, self.fg);
            self.fit(name, left + 28.0, cy, 0.0, 14.0, 400, self.fg, 300.0);
            self.button(tr("Quitar", "Remove"), right - 92.0, cy, 92.0, 0xff453a, Do::Phone(2 + i));
            self.y += ROW;
        }
    }
}

/// Las partes de «Otros aparatos».
pub fn devices() -> [&'static str; 2] {
    [tr("Otro PC", "Other PC"), tr("Celular", "Phone")]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links() {
        assert!(is_link("https://www.ejemplo.com/a?b=1") && is_link("HTTP://ejemplo.com"));
        assert!(!is_link("file:///C:/x.exe") && !is_link("https://") && !is_link("mira https://ejemplo.com") && !is_link("https://a.com/\" /x") && !is_link("ñandú y más"));
        // El sitio de verdad, no el que se finge antes de la arroba.
        assert_eq!((site("https://www.ejemplo.com/a"), site("http://banco.com@malo.com/x"), site("https://a.com?x=//b")), ("ejemplo.com", "malo.com", "a.com"));
    }

    #[test]
    fn phones_survive() {
        let list = vec![Phone { id: "abcdefghijkl".into(), key: [3; 32], name: "iPhone de Señor".into() }, Phone { id: "123456789012".into(), key: [4; 32], name: String::new() }];
        assert_eq!(unpack(&pack(&list)), list);
        assert_eq!(unpack(&pack(&list)[..60]).len(), 0);
        assert_eq!(unpack(&[]), vec![]);
    }
}
