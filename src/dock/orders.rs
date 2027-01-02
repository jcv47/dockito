//! Lo que la lupa puede hacer además de encontrar: acciones, ajustes de Windows y el cambio del día.

use super::{control, settings::Do, shot::Key, *};
use crate::{agenda, fetch, find::{self, Hit, Kind as What}, query::{self, score}, units::Rates, reel::Kind as Reel};
use std::time::SystemTime;

/// Nombre, otras formas de pedirlo, dibujo, color y clave.
const ALL: [([&str; 2], &[&str], &str, u32, &str); 20] = [
    (["Bloquear el PC", "Lock the PC"], &["bloquear", "lock"], "\u{e72e}", 0x5e5ce6, "bloquear"),
    (["Suspender", "Sleep"], &["dormir", "suspend"], "\u{e708}", 0x5e5ce6, "suspender"),
    (["Apagar el PC", "Shut Down"], &["apagar", "shutdown", "power off"], "\u{e7e8}", 0xff453a, "apagar"),
    (["Reiniciar el PC", "Restart"], &["reiniciar", "reboot"], "\u{e777}", 0xff9f0a, "reiniciar"),
    (["Cerrar sesión", "Sign Out"], &["log out", "logout"], "\u{f3b1}", 0xff9f0a, "sesion"),
    (["Vaciar la papelera", "Empty the Recycle Bin"], &["vaciar papelera", "empty trash"], "\u{e74d}", 0x8e8e93, "papelera"),
    (["Cambiar entre claro y oscuro", "Switch between light and dark"], &["modo oscuro", "modo claro", "dark mode", "light mode"], "\u{e793}", 0x3a3a3c, "oscuro"),
    (["Capturar la pantalla", "Take a Screenshot"], &["captura", "pantallazo", "screenshot", "capture"], "\u{e7a8}", 0x0a84ff, "captura"),
    (["Grabar la pantalla", "Record the Screen"], &["grabar", "screen recording"], "\u{e714}", 0xff375f, "grabar"),
    (["Mostrar el escritorio", "Show the Desktop"], &["minimizar todo", "minimize all"], "\u{e7f4}", 0x32ade6, "escritorio"),
    (["Silenciar o activar el sonido", "Mute or unmute"], &["mute", "silencio", "quitar silencio"], "\u{e74f}", 0xff375f, "silencio"),
    (["Pausar o seguir la música", "Play or pause music"], &["pausa", "reproducir", "play", "pause"], "\u{e768}", 0xff2d92, "pausa"),
    (["Siguiente canción", "Next Song"], &["next track"], "\u{e893}", 0xff2d92, "siguiente"),
    (["Canción anterior", "Previous Song"], &["previous track"], "\u{e892}", 0xff2d92, "anterior"),
    (["Emojis", "Emoji"], &["emoticones", "caritas"], "\u{e76e}", 0xffb340, "emojis"),
    (["Notificaciones", "Notifications"], &["avisos"], "\u{e7ed}", 0xff453a, "avisos"),
    (["Calendario", "Calendar"], &["agenda"], "\u{e787}", 0xff453a, "calendario"),
    (["Administrador de tareas", "Task Manager"], &["tareas", "procesos", "salud del pc", "processes", "pc health"], "\u{e9d9}", 0x30b158, "tareas"),
    (["Descargas", "Downloads"], &["descargar", "bajar", "download", "gestor de descargas"], "\u{e896}", 0x0a84ff, "descargas"),
    (["Manual de Dockito", "Dockito User Guide"], &["ayuda", "help", "guia"], "\u{e897}", 0x0a84ff, "manual"),
];

/// Con qué empieza lo que se abre cuando es una acción.
const HEAD: &str = "orden:";

fn hit(name: String, detail: &str, glyph: &'static str, rgb: u32, key: &str) -> Hit {
    Hit { kind: What::Go(glyph, rgb), name, detail: detail.into(), path: format!("{HEAD}{key}"), icon: None }
}

/// Lo que lleva algo detrás: "volumen 40", "temporizador 10", "nota comprar pan".
fn with_text(text: &str) -> Option<Hit> {
    if let Some(u) = fetch::link(text) {
        return shell::config().downloads.then(|| hit(tr("Descargar con Dockito", "Download with Dockito").into(), fetch::host(&u), "\u{e896}", 0x0a84ff, &format!("bajar:{u}")));
    }
    let (verb, rest) = text.split_once(' ')?;
    let (verb, rest) = (query::fold(verb), rest.trim());
    let act = tr("Acción", "Action");
    match &*verb {
        "volumen" | "volume" | "vol" => {
            let n = rest.trim_end_matches('%').trim().parse::<u32>().ok().filter(|n| *n <= 100)?;
            Some(hit(say!("Volumen al {n} %", "Set volume to {n}%"), act, "\u{e767}", 0xff375f, &format!("volumen:{n}")))
        }
        "temporizador" | "timer" | "cronometro" => {
            let digits = rest.find(|c: char| !c.is_ascii_digit()).unwrap_or(rest.len());
            let n: u32 = rest[..digits].parse().ok()?;
            let n = match rest[digits..].trim() {
                "" | "m" | "min" | "minuto" | "minutos" | "minute" | "minutes" => n,
                "h" | "hora" | "horas" | "hour" | "hours" => n.checked_mul(60)?,
                _ => return None,
            };
            (1..=1440).contains(&n).then(|| hit(say!("Temporizador de {n} min", "{n} min timer"), tr("Se ve en el notch mientras corre", "Shows on the notch while it runs"), "\u{e916}", 0xff9f0a, &format!("temporizador:{n}")))
        }
        "nota" | "note" => (!rest.is_empty()).then(|| hit(say!("Anotar “{rest}”", "Note “{rest}”"), tr("Queda en las notas del notch", "Goes to the notes on the notch"), "\u{e70b}", 0xffd60a, &format!("nota:{rest}"))),
        "recuerdame" | "recordar" | "recordatorio" | "remind" => {
            let rest = rest.strip_prefix("me to ").or(rest.strip_prefix("me ")).unwrap_or(rest);
            let (_, what) = agenda::when(rest, shell::minute())?;
            Some(hit(say!("Recordarme “{what}”", "Remind me “{what}”"), rest, "\u{ea8f}", 0xff453a, &format!("recordar:{rest}")))
        }
        _ => None,
    }
}

/// Lo que coincide, con su parecido. Menos de tres letras es cualquier cosa.
pub fn find(text: &str) -> Vec<(usize, Hit)> {
    if text.trim().chars().count() < 3 {
        return vec![];
    }
    let l = lang::en() as usize;
    let mut out: Vec<(usize, Hit)> = with_text(text.trim()).into_iter().map(|h| (0, h)).collect();
    out.extend(ALL.iter().filter_map(|(names, more, glyph, rgb, key)| {
        let best = names.iter().chain(more.iter()).filter_map(|n| score(n, text)).min()?;
        Some((best, hit(names[l].into(), tr("Acción", "Action"), glyph, *rgb, key)))
    }));
    out.extend((0..5).filter_map(|i| {
        let [es, en] = modes::names(i);
        let best = [format!("Modo {es}"), format!("{en} Mode"), format!("modo {en}")].iter().filter_map(|n| score(n, text)).min()?;
        Some((best, hit(say!("Modo {}", "{} Mode", modes::name(i)), tr("Acción", "Action"), "\u{e708}", 0x5e5ce6, &format!("modo:{i}"))))
    }));
    out.extend(control::scored(text).into_iter().filter_map(|(rank, (name, place, glyph, rgb, act))| {
        let path = match act { Do::Open(p) => p.to_string(), Do::Tab(t) => format!("{HEAD}ajuste:{t}"), _ => return None };
        Some((rank, Hit { kind: What::Go(glyph, rgb), name: name.into(), detail: say!("Ajustes  ·  {place}", "Settings  ·  {place}"), path, icon: None }))
    }));
    // Que las letras salgan en medio de una palabra no basta: taparía los archivos.
    out.retain(|o| o.0 < 4000);
    out.sort_by_key(|o| o.0);
    out.truncate(3);
    out
}

/// Lo que no tiene vuelta atrás se confirma en la misma lista, con "Cancelar" elegido.
pub fn sure(h: &Hit) -> Option<Vec<Hit>> {
    let key = h.path.strip_prefix(HEAD)?;
    let yes = match key {
        "apagar" => tr("Sí, apagar ahora", "Yes, shut down now"),
        "reiniciar" => tr("Sí, reiniciar ahora", "Yes, restart now"),
        "sesion" => tr("Sí, cerrar sesión ahora", "Yes, sign out now"),
        _ => return None,
    };
    let What::Go(glyph, rgb) = h.kind else { return None };
    Some(vec![
        hit(tr("Cancelar", "Cancel").into(), tr("No pasa nada", "Nothing happens"), "\u{e711}", 0x8e8e93, "nada"),
        hit(yes.into(), tr("Guarda antes lo que tengas abierto", "Save your open work first"), glyph, rgb, &format!("{key}!")),
    ])
}

impl App {
    pub fn run_order(&mut self, path: &str) {
        let Some(key) = path.strip_prefix(HEAD) else { return self.open_place(path) };
        let (key, rest) = key.split_once(':').unwrap_or((key, ""));
        let n: usize = rest.parse().unwrap_or(0);
        match key {
            "ajuste" => self.open_settings(Some(n)),
            "modo" => self.act(Act::Mode(n.min(4))),
            "volumen" => self.volume_key(100 + n.min(100) as i32),
            "silencio" => self.volume_key(0),
            "temporizador" => self.tray_click(self.hwnd, Do::Minutes(n as _)),
            "nota" => self.tray_jot(rest, false),
            "recordar" => self.tray_jot(rest, true),
            "bloquear" => shell::power(0),
            "suspender" => shell::power(1),
            "reiniciar!" => shell::power(2),
            "apagar!" => shell::power(3),
            "sesion!" => shell::power(4),
            "papelera" => self.act(Act::EmptyTrash),
            "oscuro" => shell::set_dark(!shell::dark()),
            "captura" => self.shot_click(Key::Take(Reel::Photo, false)),
            "grabar" => self.shot_click(Key::Take(Reel::Film, false)),
            "escritorio" => shell::keys(&[VK_LWIN, VK_D]),
            "emojis" if self.cfg.emojis => self.toggle_emojis(),
            "emojis" => shell::keys(&[VK_LWIN, VK_OEM_PERIOD]),
            "pausa" => shell::keys(&[VK_MEDIA_PLAY_PAUSE]),
            "siguiente" => shell::keys(&[VK_MEDIA_NEXT_TRACK]),
            "anterior" => shell::keys(&[VK_MEDIA_PREV_TRACK]),
            "avisos" => self.act(Act::Notices),
            "calendario" => self.act(Act::Calendar),
            "tareas" => tasks::open(&self.cfg),
            "descargas" if self.cfg.downloads => downloads::show(None),
            "descargas" => _ = find::known_folder(&windows::Win32::UI::Shell::FOLDERID_Downloads).map(|d| finder::spawn(&[&d.to_string_lossy()])),
            "bajar" => downloads::show(Some(rest)),
            "manual" => self.open_guide(None),
            _ => {}
        }
    }
}

/// El cambio guardado, y si ya toca pedir otro: sale uno nuevo cada día.
pub fn rates() -> (Option<Rates>, bool) {
    let file = shell::dir().join("monedas.json");
    let old = fs::metadata(&file).and_then(|m| m.modified()).ok().and_then(|t| SystemTime::now().duration_since(t).ok()).is_none_or(|d| d.as_secs() > 12 * 3600);
    let rates = fs::read_to_string(file).ok().and_then(|t| Rates::parse(&t));
    (rates, old)
}

/// Pide la lista entera, siempre la misma dirección: qué se convierte no sale del PC.
pub fn ask_rates() -> bool {
    let text = ["https://cdn.jsdelivr.net/npm/@fawazahmed0/currency-api@latest/v1/currencies/usd.min.json", "https://latest.currency-api.pages.dev/v1/currencies/usd.min.json"]
        .into_iter().find_map(|url| gadget::fetch(url, "monedas.tmp").filter(|t| Rates::parse(t).is_some()));
    text.is_some_and(|t| fs::write(shell::dir().join("monedas.json"), t).is_ok())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_link_offers_to_download() {
        assert_eq!(find("https://www.a.co/x.zip?y=1:2")[0].1.path, "orden:bajar:https://www.a.co/x.zip?y=1:2");
        assert!(find("www.a.co/x.zip").iter().all(|h| !h.1.path.contains("bajar")));
    }
}
