//! Widgets del dock: calendario, clima, sistema, tiempo en pantalla, música y
//! batería. Cada uno se dibuja junto a los iconos y al pulsarlo abre su tarjeta.

use super::{panel::Part, settings::*, *};
use crate::{agenda::DAY, config::WIDGETS, media::{Media, Song}, pc, query::date, widget::{self, Sky, Usage, Weather, span}};
use std::sync::{Arc, Mutex};
use windows::Win32::{System::{SystemInformation::GetTickCount, Threading::GetSystemTimes}, UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO}};

/// Medidas para un dock de 48 px; se escalan con sus iconos.
const TALL: f32 = 48.0;
const MOST: f32 = 128.0;

pub const INFO: [([&str; 2], &str, [&str; 2]); WIDGETS.len()] = [
    (["Calendario", "Calendar"], "\u{e787}", ["El día y tu próximo evento.", "The day and your next event."]),
    (["Clima", "Weather"], "\u{e706}", ["Cómo está y qué viene en tu ciudad.", "How it is and what is coming in your city."]),
    (["Sistema", "System"], "\u{e9d9}", ["Procesador y memoria en uso.", "Processor and memory in use."]),
    (["Tiempo en pantalla", "Screen time"], "\u{e823}", ["Cuánto llevas hoy y en qué apps.", "How long today and in which apps."]),
    (["Música", "Music"], "\u{e8d6}", ["Solo aparece cuando algo suena.", "Only shows up when something plays."]),
    (["Batería", "Battery"], "\u{e83f}", ["Solo en portátiles.", "Only on laptops."]),
];

/// Lo que traen los hilos que hablan con internet.
#[derive(Default)]
struct Net {
    weather: Option<Weather>,
    /// Respuesta a la búsqueda de una ciudad: cuál búsqueda, y nada si no hubo conexión.
    found: Option<(u32, Option<Option<String>>)>,
}

#[derive(Default)]
pub struct Gadgets {
    pub cpu: f32,
    pub ram: f32,
    /// Tiempo ocioso y total del procesador en la última medida.
    times: (u64, u64),
    pub ticks: u32,
    net: Arc<Mutex<Net>>,
    /// Para qué ciudad se pidió el clima, y cuándo.
    asked: Option<(String, Instant)>,
    /// Buscando una ciudad: `Some(false)` si no apareció.
    pub city: Option<bool>,
    /// No apareció porque el servicio no contestó.
    pub offline: bool,
    /// Cuántas se han buscado: solo cuenta la respuesta de la última.
    hunt: u32,
    pub usage: Option<Usage>,
    counted: Option<Instant>,
    saved: Option<Instant>,
    pub media: Option<Media>,
    pub texts: Texts,
    /// Lo que muestra cada uno: su nombre, dos líneas y el ancho.
    pub faces: Vec<Face>,
}

#[derive(Clone, PartialEq)]
pub struct Face {
    id: &'static str,
    big: String,
    small: String,
    wide: f32,
    /// Del próximo evento.
    rgb: u32,
}

fn uses() -> PathBuf {
    shell::dir().join("uso.txt")
}

fn index(id: &str) -> usize {
    WIDGETS.iter().position(|w| *w == id).unwrap_or(0)
}

pub fn name(id: &str) -> &'static str {
    INFO[index(id)].0[lang::en() as usize]
}

/// La tarjeta que abre.
pub fn part(id: &str) -> Option<Part> {
    Some(match id { "clima" => Part::Weather, "sistema" => Part::System, "tiempo" => Part::Usage, "musica" => Part::Song, _ => return None })
}

pub fn degrees(c: f32, unit: &str) -> String {
    // En entero: si no, saldría "0°".
    format!("{}°", if unit == "f" { c * 1.8 + 32.0 } else { c }.round() as i32)
}

/// Letras y símbolos que no pueden ir tal cual en una dirección.
pub fn encode(t: &str) -> String {
    t.bytes().map(|b| if b.is_ascii_alphanumeric() { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

/// Lo que responde esa dirección. Pasa por un archivo temporal, que se borra.
pub fn fetch(url: &str, name: &str) -> Option<String> {
    let _ = fs::create_dir_all(shell::dir());
    let to = shell::dir().join(name);
    // Son pocos kilobytes, y el servicio a veces deja una petición colgada: vale más
    // pedirlo otra vez que esperar.
    let text = [3, 4, 8].into_iter().find_map(|wait| update::download(url, &to, wait).ok()).and_then(|_| fs::read_to_string(&to).ok());
    let _ = fs::remove_file(to);
    text
}

/// `name`: el archivo temporal, distinto en cada proceso.
fn forecast(lat: f64, lon: f64, name: &str) -> Option<Weather> {
    let url = format!("https://api.open-meteo.com/v1/forecast?latitude={lat}&longitude={lon}&current=temperature_2m,weather_code,is_day&daily=weather_code,temperature_2m_max,temperature_2m_min&timezone=auto&forecast_days=5");
    fetch(&url, name).and_then(|t| Weather::parse(&t))
}

/// Lo que acompaña al reloj del salvapantallas, que es otro proceso: clima, próximo evento y batería.
pub struct Idle {
    cfg: Config,
    book: calendar::Book,
    weather: Arc<Mutex<Option<Weather>>>,
    looked: Option<Instant>,
    texts: Texts,
}

impl Idle {
    pub fn new(cfg: Config) -> Self {
        Self { cfg, book: Default::default(), weather: Default::default(), looked: None, texts: Default::default() }
    }

    /// Cada media hora relee los calendarios y pide el clima. Al llegar, `to` recibe `msg`.
    pub fn look(&mut self, to: HWND, msg: u32) {
        if !self.cfg.saver_cards || self.looked.is_some_and(|t| t.elapsed().as_secs() < 30 * 60) {
            return;
        }
        self.looked = Some(Instant::now());
        self.book = calendar::Book::stored(&self.cfg.feeds);
        let Some((lat, lon, _)) = widget::spot(&self.cfg.weather_place) else { return };
        let (out, to) = (self.weather.clone(), to.0 as isize);
        std::thread::spawn(move || {
            if let (Some(w), Ok(mut o)) = (forecast(lat, lon, "clima-salva.tmp"), out.lock()) {
                *o = Some(w);
            }
            let _ = unsafe { PostMessageW(Some(HWND(to as *mut _)), msg, WPARAM(0), LPARAM(0)) };
        });
    }

    /// Una fila de tarjetas centrada en `mid`; `s` es la escala.
    pub fn draw(&mut self, px: &mut [u32], (w, h): (i32, i32), s: f32, mid: f32, y: f32, photo: &Photo) {
        const TALL: f32 = 64.0;
        const GAP: f32 = 12.0;
        if !self.cfg.saver_cards {
            return;
        }
        let weather = self.weather.lock().ok().and_then(|w| w.clone());
        let mut all: Vec<(Option<(Sky, bool)>, &str, String, String)> = vec![];
        if let Some(w) = weather {
            let (sky, name) = widget::sky(w.code);
            all.push((Some((sky, w.day)), "", degrees(w.now, &self.cfg.weather_unit), name[lang::en() as usize].into()));
        }
        if let Some(e) = self.book.next() {
            let day = if e.at.start.div_euclid(DAY) > shell::minute().div_euclid(DAY) { tr("Mañana, ", "Tomorrow, ") } else { "" };
            all.push((None, "\u{e787}", e.title.clone(), format!("{day}{}", calendar::hour(e.at.start))));
        }
        if let Some((n, plugged)) = shell::battery() {
            all.push((None, "\u{e83f}", format!("{n} %"), if plugged { tr("Cargando", "Charging") } else { tr("Batería", "Battery") }.into()));
        }
        let lens = Lens { radius: 18.0 * s, ..liquid::crystal(&self.cfg, 0x1c1c1e, s) };
        let mut ui = Ui { c: Canvas { w, h, px }, s, texts: &mut self.texts, zones: vec![], mouse: (-1.0, -1.0), cfg: &self.cfg, fg: 0xffffff, card: 0, veil: 0.0, y: 0.0, a: 1.0, press: None, deep: None };
        let wide = |a: &str, b: &str| (62.0 + (a.chars().count() as f32 * 9.2).max(b.chars().count() as f32 * 7.0) + 20.0).clamp(128.0, 300.0);
        let sizes: Vec<f32> = all.iter().map(|c| wide(&c.2, &c.3)).collect();
        let mut x = mid / s - (sizes.iter().sum::<f32>() + GAP * all.len().saturating_sub(1) as f32) / 2.0;
        let y = y / s;
        for ((sky, glyph, title, sub), w) in all.into_iter().zip(sizes) {
            let r = ui.px(x, y, w, TALL);
            ui.c.glass(r, photo, (0.0, 0.0), &lens);
            match sky {
                Some((sky, day)) => ui.sky(sky, day, x + 34.0, y + TALL / 2.0, 40.0),
                None => ui.text(glyph, x + 33.0, y + TALL / 2.0, 0.5, 24.0, 400, 0xffffff),
            }
            ui.fit(&title, x + 60.0, y + 23.0, 0.0, 17.0, 600, 0xffffff, w - 76.0);
            ui.fit(&sub, x + 60.0, y + 43.0, 0.0, 13.0, 400, 0xe2e2e8, w - 76.0);
            x += w + GAP;
        }
    }
}

impl Face {
    pub fn id(&self) -> &str {
        self.id
    }
}

impl Gadgets {
    pub fn weather(&self) -> Option<Weather> {
        self.net.lock().ok()?.weather.clone()
    }

    fn sample(&mut self) {
        let mut t = [FILETIME::default(); 3];
        let [idle, kernel, user] = &mut t;
        if unsafe { GetSystemTimes(Some(idle), Some(kernel), Some(user)) }.is_ok() {
            // El del núcleo ya incluye el ocioso.
            let [idle, kernel, user] = t.map(|t| (t.dwHighDateTime as u64) << 32 | t.dwLowDateTime as u64);
            let (idle0, all0) = std::mem::replace(&mut self.times, (idle, kernel + user));
            let all = (kernel + user).saturating_sub(all0);
            if all0 > 0 && all > 0 {
                self.cpu = 1.0 - (idle.saturating_sub(idle0) as f32 / all as f32).clamp(0.0, 1.0);
            }
        }
        if let Some((free, all)) = pc::memory() {
            self.ram = 1.0 - free as f32 / all as f32;
        }
    }

    pub fn save(&mut self) {
        if let Some(u) = &self.usage {
            let _ = fs::create_dir_all(shell::dir());
            let _ = fs::write(uses(), u.dump());
            self.saved = Some(Instant::now());
        }
    }
}

impl App {
    /// El reproductor que se está escuchando: el de la barra superior o el del widget.
    pub fn song_now(&self) -> Option<Arc<Song>> {
        self.media()?.song()
    }

    /// Una vez por segundo.
    pub fn tick_gadgets(&mut self) {
        let has = |id: &str| self.cfg.widgets.iter().any(|w| w == id);
        let (weather, system, time, music) = (has("clima") || self.on_desktop("clima"), has("sistema"), has("tiempo"), has("musica") || self.on_desktop("musica") || self.on_desktop("disco") || self.phones.watched());
        let graph = self.on_desktop("sistema");
        // Solo si la barra superior no la está escuchando ya.
        if music && self.top.is_none() {
            if self.gadgets.media.is_none() {
                self.gadgets.media = Some(Media::new(self.hwnd, WM_NEWS, (24.0 * self.dpi).ceil() as u32 * 4));
            }
        } else {
            self.gadgets.media = None;
        }
        let card = self.panel.as_ref().is_some_and(|p| p.is(Part::System));
        let g = &mut self.gadgets;
        g.ticks = g.ticks.wrapping_add(1);
        // Nada de esto se mide si no se está viendo.
        if card || ((graph || system && self.hide < 1.0) && !self.fullscreen && g.ticks % 2 == 0) {
            g.sample();
        }
        // El resumen de la semana también cuenta, sin el widget a la vista.
        if time || self.cfg.weekly {
            self.count();
        } else if self.gadgets.usage.is_some() {
            self.gadgets.save();
            (self.gadgets.usage, self.gadgets.counted) = (None, None);
        }
        if weather && self.game.is_none() {
            self.ask_weather();
        }
    }

    /// Suma lo que lleva la app de delante, si hay alguien.
    fn count(&mut self) {
        let g = &mut self.gadgets;
        let usage = g.usage.get_or_insert_with(|| Usage::parse(&fs::read_to_string(uses()).unwrap_or_default()));
        let now = Instant::now();
        // Entre dos vistazos pasa un segundo; si pasó mucho más, el PC estaba suspendido.
        let secs = g.counted.map_or(0.0, |t| (now - t).as_secs_f32());
        if g.counted.is_some() && secs < 1.0 {
            return;
        }
        g.counted = Some(now);
        let mut last = LASTINPUTINFO { cbSize: size_of::<LASTINPUTINFO>() as u32, ..Default::default() };
        let idle = unsafe {
            let _ = GetLastInputInfo(&mut last);
            GetTickCount().wrapping_sub(last.dwTime)
        };
        // Un video a pantalla completa también es tiempo en pantalla.
        if (1.0..10.0).contains(&secs) && (idle < 120_000 || self.fullscreen) {
            let fg = unsafe { GetForegroundWindow() };
            if let Some(app) = Some(fg).filter(|h| !h.is_invalid()).and_then(shell::app_of).filter(|a| !a.to_lowercase().ends_with("lockapp.exe")) {
                usage.add(shell::minute().div_euclid(DAY), &app, secs.round() as u32);
            }
        }
        if g.saved.get_or_insert(now).elapsed() > Duration::from_secs(120) {
            g.save();
        }
    }

    /// Los domingos desde las seis de la tarde, una vez: la tarjeta de la semana, guardada en Capturas para compartirla.
    /// Nunca con un juego o algo a pantalla completa delante, ni con menos de una hora que contar.
    pub fn weekly(&mut self) {
        let now = shell::minute();
        let today = now.div_euclid(DAY);
        if !self.cfg.weekly || self.cfg.week_seen == today || !widget::sunday(today) || now.rem_euclid(DAY) < 18 * 60 || self.fullscreen || self.game.is_some() {
            return;
        }
        let Some(u) = &self.gadgets.usage else { return };
        let (total, top, days) = u.week(today, 5);
        if total < 3600 {
            return;
        }
        let top: Vec<(String, u32)> = top.into_iter().map(|(a, n)| (a.to_string(), n)).collect();
        let apps: Vec<(String, u32)> = top.into_iter().map(|(a, n)| (self.name_at(&a), n)).collect();
        self.cfg.week_seen = today;
        self.save_config();
        let (px, w, h) = week_card(&self.cfg, total, &days, &apps, today);
        let (y, m, d) = date(today);
        let to = crate::reel::place(crate::reel::Kind::Photo).with_file_name(say!("Mi semana en Dockito {y}-{m:02}-{d:02}.png", "My week in Dockito {y}-{m:02}-{d:02}.png"));
        if crate::reel::png(&to, &px, w, h).is_err() {
            return;
        }
        let said = say!("{} en pantalla. La tarjeta quedó en Capturas de pantalla.", "{} on screen. The card is in Screenshots.", span(total));
        let title = tr("Tu semana en Dockito", "Your week in Dockito");
        self.week_card = Some((to, Instant::now()));
        if !self.isle_says("\u{e9d2}", self.cfg.accent, title, &said, true) {
            shell::toast(self.hwnd, WM_NEWS, title, &say!("{said} Clic para verla.", "{said} Click to see it."));
        }
    }

    /// Se tocó el aviso de la semana: abre la tarjeta, si es reciente.
    pub fn open_week(&mut self) -> bool {
        let Some((path, _)) = self.week_card.take().filter(|w| w.1.elapsed() < Duration::from_secs(12 * 3600)) else { return false };
        shell::open(&path.to_string_lossy(), "");
        true
    }

    /// El clima viene de Open-Meteo: no pide cuenta y solo recibe unas coordenadas.
    fn ask_weather(&mut self) {
        let Some((lat, lon, _)) = widget::spot(&self.cfg.weather_place) else { return };
        let g = &mut self.gadgets;
        let every = if g.weather().is_some() { 30 * 60 } else { 5 * 60 };
        if g.asked.as_ref().is_some_and(|(p, t)| *p == self.cfg.weather_place && t.elapsed().as_secs() < every) {
            return;
        }
        if g.asked.as_ref().is_some_and(|a| a.0 != self.cfg.weather_place) && let Ok(mut n) = g.net.lock() {
            n.weather = None;
        }
        g.asked = Some((self.cfg.weather_place.clone(), Instant::now()));
        let (net, to) = (g.net.clone(), self.hwnd.0 as isize);
        std::thread::spawn(move || {
            if let (Some(w), Ok(mut n)) = (forecast(lat, lon, "clima.tmp"), net.lock()) {
                n.weather = Some(w);
            }
            let _ = unsafe { PostMessageW(Some(HWND(to as *mut _)), WM_NEWS, WPARAM(0), LPARAM(0)) };
        });
    }

    pub fn find_city(&mut self, text: &str) {
        if text.trim().chars().count() < 2 {
            return;
        }
        self.gadgets.city = Some(true);
        self.gadgets.hunt += 1;
        let hunt = self.gadgets.hunt;
        let url = format!("https://geocoding-api.open-meteo.com/v1/search?count=1&format=json&language={}&name={}", tr("es", "en"), encode(text.trim()));
        let (net, to) = (self.gadgets.net.clone(), self.hwnd.0 as isize);
        std::thread::spawn(move || {
            let place = fetch(&url, &format!("ciudad-{hunt}.tmp")).map(|t| widget::place(&t));
            if let Ok(mut n) = net.lock() && n.found.as_ref().is_none_or(|f| f.0 < hunt) {
                n.found = Some((hunt, place));
            }
            let _ = unsafe { PostMessageW(Some(HWND(to as *mut _)), WM_NEWS, WPARAM(0), LPARAM(0)) };
        });
    }

    /// Escribió otra cosa: la búsqueda en curso, o el aviso de que no apareció, ya no cuentan.
    pub fn retype(&mut self) {
        (self.gadgets.city, self.gadgets.hunt) = (None, self.gadgets.hunt + 1);
    }

    /// Llegó la respuesta de la búsqueda.
    pub fn city_found(&mut self) {
        // Si mientras llegaba se buscó otra, esa es la que vale.
        let Some(found) = self.gadgets.net.lock().ok().and_then(|mut n| n.found.take()).filter(|f| f.0 == self.gadgets.hunt) else { return };
        let found = found.1;
        self.gadgets.offline = found.is_none();
        let found = found.flatten();
        self.gadgets.city = found.is_none().then_some(false);
        if let Some(place) = found {
            self.settings.iter_mut().for_each(Settings::clear);
            // Quien busca su ciudad quiere ver el clima.
            if !self.cfg.widgets.iter().any(|w| w == "clima") {
                self.cfg.widgets.push("clima".into());
            }
            self.act(Act::Set("clima_lugar", place));
            self.ask_weather();
        }
        self.settings.iter_mut().for_each(|s| s.dirty = true);
    }

    /// Los que se ven ahora. La música y la batería, solo si las hay.
    pub fn stock_gadgets(&mut self) {
        let small = self.cfg.widgets_small || self.vertical();
        let ids: Vec<&'static str> = self.cfg.widgets.iter().map(|w| WIDGETS[index(w)]).collect();
        let faces = ids.into_iter().filter_map(|id| {
            let (big, line, rgb) = self.face(id)?;
            let g = &mut self.gadgets;
            let mut wide = |t: &str, size: f32, weight| {
                g.texts.entry((t.into(), size as u32, weight)).or_insert_with(|| Rc::new(shell::text(&[(t, size, weight)]))).w as f32
            };
            let wide = match id {
                _ if small => TALL,
                // Fijo: cambia a cada rato.
                "sistema" => 112.0,
                _ => 56.0 + wide(&big, 13.0, 600).max(wide(&line, 11.0, 400)).ceil().min(MOST),
            };
            Some(Face { id, big, small: line, wide, rgb })
        }).collect();
        if self.gadgets.faces != faces {
            self.gadgets.faces = faces;
            self.dirty = true;
        }
        if self.gadgets.texts.len() > 120 {
            self.gadgets.texts.clear();
        }
    }

    fn face(&mut self, id: &str) -> Option<(String, String, u32)> {
        let g = &self.gadgets;
        let plain = |a: String, b: String| Some((a, b, 0));
        match id {
            "calendario" => {
                let Some(e) = self.book.next() else { return plain(tr("Sin eventos", "No events").into(), tr("por ahora", "for now").into()) };
                let now = shell::minute();
                let left = e.at.start - now;
                let when = match left {
                    ..=0 => tr("Ahora", "Now").into(),
                    1..60 => say!("En {left} min", "In {left} min"),
                    _ if e.at.start.div_euclid(DAY) > now.div_euclid(DAY) => say!("Mañana, {}", "Tomorrow, {}", calendar::hour(e.at.start)),
                    _ => calendar::hour(e.at.start),
                };
                Some((e.title, when, e.rgb))
            }
            "clima" => match (g.weather(), widget::spot(&self.cfg.weather_place)) {
                (Some(w), _) => plain(degrees(w.now, &self.cfg.weather_unit), widget::sky(w.code).1[lang::en() as usize].into()),
                (_, Some((_, _, name))) => plain("–°".into(), name.into()),
                _ => plain(tr("Clima", "Weather").into(), tr("Elige tu ciudad", "Choose your city").into()),
            },
            "sistema" => plain(format!("{:.0}", g.cpu * 100.0), format!("{:.0}", g.ram * 100.0)),
            "tiempo" => plain(span(g.usage.as_ref().map_or(0, |u| u.total(shell::minute().div_euclid(DAY)))), tr("en pantalla", "on screen").into()),
            "musica" => {
                let s = self.song_now()?;
                Some((s.title.clone(), s.artist.clone(), s.playing as u32))
            }
            _ => {
                let (level, plugged) = shell::battery()?;
                Some((format!("{level} %"), if plugged { tr("Cargando", "Charging") } else { tr("Batería", "Battery") }.into(), plugged as u32))
            }
        }
    }

    /// El ancho de ese widget dentro del dock.
    pub fn gadget_len(&self, id: &str) -> f32 {
        self.gadgets.faces.iter().find(|f| f.id == id).map_or(TALL, |f| f.wide) * self.icon / TALL
    }

    pub fn gadget_name(&self, id: &str) -> String {
        match (id, widget::spot(&self.cfg.weather_place)) {
            ("clima", Some((_, _, city))) => city.into(),
            _ => name(id).into(),
        }
    }

    pub fn gadget_click(&mut self, id: &str) {
        match (id, part(id)) {
            ("calendario", _) => self.toggle_calendar(None),
            ("clima", _) if self.cfg.weather_place.is_empty() => self.open_settings(Some(GADGETS)),
            (_, Some(p)) => self.open_panel(Some(p)),
            _ => self.act(Act::Quick),
        }
    }

    /// Centro del widget de esa tarjeta a lo largo del dock, en píxeles de pantalla.
    pub fn gadget_at(&self, card: Part) -> Option<f32> {
        let i = self.items.iter().position(|i| i.kind == Kind::Widget && part(&i.path) == Some(card))?;
        let (p, l) = self.place().2[i];
        Some(p + l / 2.0 + if self.vertical() { self.pos.y } else { self.pos.x } as f32)
    }

    /// Dibuja uno en `r`, en píxeles.
    pub fn draw_gadget(&self, c: &mut Canvas, texts: &mut Texts, r: Rect, id: &str, fg: u32) {
        let Some(f) = self.gadgets.faces.iter().find(|f| f.id == id) else { return };
        let s = self.icon / TALL;
        let mut ui = Ui { c: Canvas { w: c.w, h: c.h, px: &mut *c.px }, s, texts, zones: vec![], mouse: (-1.0, -1.0), cfg: &self.cfg, fg, card: 0, veil: 1.0, y: 0.0, a: 1.0, press: None, deep: None };
        let (x, y, w) = (r.x / s, r.y / s, r.w / s);
        ui.fill(x, y + 1.0, w, TALL - 2.0, 12.0, fg, 0.1);
        ui.gadget(f, self, x, y, w > TALL + 1.0);
    }
}

/// La tarjeta de la semana, de 1080 × 1350 como una foto de Instagram: el total, cada día y las apps más usadas.
fn week_card(cfg: &Config, total: u32, days: &[u32], apps: &[(String, u32)], today: i64) -> (Vec<u32>, i32, i32) {
    let (w, h) = (1080, 1350);
    let mut px = vec![0u32; (w * h) as usize];
    let mut texts = Texts::new();
    let mut ui = Ui { c: Canvas { w, h, px: &mut px }, s: 1.0, texts: &mut texts, zones: vec![], mouse: (-1.0, -1.0), cfg, fg: 0xffffff, card: 0, veil: 0.0, y: 0.0, a: 1.0, press: None, deep: None };
    let (wf, hf, tint) = (w as f32, h as f32, cfg.accent);
    ui.c.rrect(Rect { x: 0.0, y: 0.0, w: wf, h: hf }, 0.0, 0x0b0b12, 1.0, 0.0);
    // Dos luces suaves: muchos círculos casi transparentes, uno dentro de otro.
    for (cx, cy, r, rgb) in [(900.0, 180.0, 520.0, tint), (120.0, 1250.0, 480.0, 0x5e5ce6)] {
        for i in 0..14 {
            let rr = r * (1.0 - i as f32 / 14.0);
            ui.c.rrect(Rect { x: cx - rr, y: cy - rr, w: 2.0 * rr, h: 2.0 * rr }, rr, rgb, 0.035, 0.0);
        }
    }
    let day = |d: i64, f| shell::day(date(d), f);
    ui.text(tr("Tu semana en Dockito", "Your week in Dockito"), 80.0, 120.0, 0.0, 44.0, 600, 0xffffff);
    ui.text(&format!("{} – {}", day(today - 6, w!("d MMM")), day(today, w!("d MMM"))), 80.0, 172.0, 0.0, 28.0, 400, 0xb8b8c2);
    ui.text(&span(total), 76.0, 300.0, 0.0, 118.0, 600, 0xffffff);
    ui.text(&say!("en pantalla · {} al día", "on screen · {} a day", span(total / 7)), 80.0, 392.0, 0.0, 30.0, 400, 0xb8b8c2);
    // Cada día, el más usado con el color de acento.
    let (most, step) = (days.iter().copied().max().unwrap_or(1).max(1) as f32, (wf - 160.0) / 7.0);
    for (i, n) in days.iter().enumerate() {
        let (x, bh, top) = (80.0 + (i as f32 + 0.5) * step, (*n as f32 / most * 220.0).max(8.0), *n as f32 == most);
        ui.c.rrect(Rect { x: x - 34.0, y: 700.0 - bh, w: 68.0, h: bh }, 14.0, if top { tint } else { 0xffffff }, if top { 1.0 } else { 0.22 }, 0.0);
        let name: String = day(today - 6 + i as i64, w!("ddd")).chars().take(2).collect();
        ui.text(&name, x, 736.0, 0.5, 24.0, if top { 600 } else { 400 }, 0xb8b8c2);
    }
    ui.text(tr("Lo que más usaste", "What you used most"), 80.0, 830.0, 0.0, 30.0, 600, 0xffffff);
    let first = apps.first().map_or(1, |a| a.1.max(1)) as f32;
    for (i, (name, n)) in apps.iter().enumerate() {
        let y = 900.0 + i as f32 * 74.0;
        ui.fit(name, 80.0, y, 0.0, 30.0, 400, 0xffffff, wf - 420.0);
        ui.text(&span(*n), wf - 80.0, y, 1.0, 28.0, 400, 0xb8b8c2);
        ui.c.rrect(Rect { x: 80.0, y: y + 24.0, w: ((wf - 160.0) * *n as f32 / first).max(8.0), h: 8.0 }, 4.0, tint, 0.85, 0.0);
    }
    ui.text("Dockito · github.com/jcv47/dockito", wf / 2.0, hf - 56.0, 0.5, 24.0, 400, 0x8e8e98);
    px.iter_mut().for_each(|p| *p |= 0xff00_0000);
    (px, w, h)
}

impl Ui<'_> {
    fn gadget(&mut self, f: &Face, app: &App, x: f32, y: f32, wide: bool) {
        let (g, mid) = (&app.gadgets, y + TALL / 2.0);
        match f.id {
            // La hoja de un calendario de mesa.
            "calendario" => {
                let today = shell::today();
                self.fill(x + 6.0, y + 6.0, 36.0, 36.0, 8.0, 0xffffff, 1.0);
                let day: String = shell::day(today, w!("ddd")).trim_end_matches('.').chars().take(3).collect();
                self.text(&day.to_uppercase(), x + 24.0, y + 14.0, 0.5, 9.0, 700, 0xe0352b);
                self.text(&today.2.to_string(), x + 24.0, y + 29.0, 0.5, 20.0, 400, 0x1c1c1e);
                if !wide && f.rgb != 0 {
                    self.fill(x + 35.0, y + 4.0, 9.0, 9.0, 4.5, f.rgb, 1.0);
                }
            }
            "clima" => {
                let sky = g.weather().map(|w| (widget::sky(w.code).0, w.day));
                let (size, cy) = if wide { (32.0, mid) } else { (24.0, y + 16.0) };
                match sky {
                    Some((sky, day)) => self.sky(sky, day, x + 24.0, cy, size),
                    None => self.text("\u{e706}", x + 24.0, cy, 0.5, size * 0.6, 400, self.fg),
                }
                if !wide {
                    self.text(if sky.is_some() { &f.big } else { "–" }, x + 25.0, y + 37.0, 0.5, 12.0, 600, self.fg);
                }
            }
            "sistema" => {
                for (i, (name, v)) in [("CPU", g.cpu), ("RAM", g.ram)].into_iter().enumerate() {
                    let rgb = if v > 0.85 { 0xff453a } else { [0x32ade6, 0x30b158][i] };
                    if wide {
                        let cy = y + 15.0 + i as f32 * 18.0;
                        self.text(name, x + 9.0, cy, 0.0, 10.0, 600, self.fg);
                        self.fill(x + 35.0, cy - 2.5, 36.0, 5.0, 2.5, self.fg, 0.2);
                        self.fill(x + 35.0, cy - 2.5, (36.0 * v).max(5.0), 5.0, 2.5, rgb, 1.0);
                        self.text(&format!("{} %", if i == 0 { &f.big } else { &f.small }), x + 105.0, cy, 1.0, 11.0, 600, self.fg);
                    } else {
                        let x = x + 12.0 + i as f32 * 15.0;
                        self.fill(x, y + 9.0, 9.0, 22.0, 3.0, self.fg, 0.2);
                        let h = (22.0 * v).max(3.0);
                        self.fill(x, y + 31.0 - h, 9.0, h, 3.0, rgb, 1.0);
                        self.text(if i == 0 { &f.big } else { &f.small }, x + 4.5, y + 38.0, 0.5, 9.0, 600, self.fg);
                    }
                }
                return;
            }
            "tiempo" => {
                self.text("\u{e823}", x + 24.0, if wide { mid } else { y + 17.0 }, 0.5, if wide { 21.0 } else { 17.0 }, 400, self.fg);
                if !wide {
                    let mins = g.usage.as_ref().map_or(0, |u| u.total(shell::minute().div_euclid(DAY))) / 60;
                    self.text(&format!("{}:{:02}", mins / 60, mins % 60), x + 24.0, y + 37.0, 0.5, 11.0, 600, self.fg);
                }
            }
            "musica" => {
                let r = self.px(x + 6.0, y + 6.0, 36.0, 36.0);
                match app.song_now().as_ref().and_then(|s| s.art.as_ref()) {
                    Some(a) => self.c.image(&a.big, r, 1.0),
                    None => {
                        self.fill(x + 6.0, y + 6.0, 36.0, 36.0, 8.0, 0xff375f, 1.0);
                        self.text("\u{e8d6}", x + 24.0, mid, 0.5, 18.0, 400, 0xffffff);
                    }
                }
                if f.rgb == 0 {
                    // En pausa.
                    self.fill(x + 6.0, y + 6.0, 36.0, 36.0, 8.0, 0, 0.45);
                    self.text("\u{e769}", x + 24.0, mid, 0.5, 14.0, 400, 0xffffff);
                }
            }
            _ => {
                let level = f.big.trim_end_matches(" %").parse::<f32>().unwrap_or(0.0) / 100.0;
                let cy = if wide { mid } else { y + 17.0 };
                let rgb = if f.rgb == 1 { 0x30b158 } else if level <= 0.2 { 0xff453a } else { self.fg };
                self.ring(x + 9.0, cy - 7.5, 27.0, 15.0, 4.5, self.fg, 0.6, 1.3);
                self.fill(x + 37.0, cy - 2.5, 2.0, 5.0, 1.0, self.fg, 0.6);
                self.fill(x + 11.5, cy - 5.0, (22.0 * level).max(2.0), 10.0, 2.5, rgb, 1.0);
                if !wide {
                    self.text(f.big.trim_end_matches(" %"), x + 24.0, y + 37.0, 0.5, 11.5, 600, self.fg);
                }
            }
        }
        if wide {
            self.fit(&f.big, x + 48.0, y + 16.0, 0.0, 13.0, 600, self.fg, MOST);
            self.fit(&f.small, x + 48.0, y + 33.0, 0.0, 11.0, 400, if f.id == "calendario" && f.rgb != 0 { self.fg } else { self.dim() }, MOST);
        }
    }

    /// Un dibujo del cielo, de `n` de lado y centrado en ese punto.
    pub fn sky(&mut self, sky: Sky, day: bool, cx: f32, cy: f32, n: f32) {
        let ball = |ui: &mut Self, x: f32, y: f32, r: f32, rgb| ui.fill(cx + (x - r) * n, cy + (y - r) * n, 2.0 * r * n, 2.0 * r * n, r * n, rgb, 1.0);
        let light = if day { 0xffc82e } else { 0xd6dcf5 };
        if sky == Sky::Clear {
            if day {
                for k in 0..8 {
                    let (s, c) = (k as f32 * std::f32::consts::FRAC_PI_4).sin_cos();
                    ball(self, c * 0.42, s * 0.42, 0.045, light);
                }
                return ball(self, 0.0, 0.0, 0.27, light);
            }
            return ball(self, 0.0, 0.0, 0.33, light);
        }
        if sky == Sky::Partly {
            ball(self, 0.16, -0.17, 0.22, light);
        }
        let drops = matches!(sky, Sky::Rain | Sky::Snow | Sky::Storm);
        let up = if drops { -0.13 } else { 0.04 };
        let rgb = match sky { Sky::Rain | Sky::Storm => 0xaab4c4, Sky::Fog => 0xc4c8d0, _ => 0xe9edf4 };
        for (x, y, r) in [(-0.2, 0.07, 0.17), (0.02, -0.03, 0.23), (0.24, 0.08, 0.16)] {
            ball(self, x, y + up, r, rgb);
        }
        self.fill(cx - 0.2 * n, cy + (0.04 + up) * n, 0.44 * n, 0.2 * n, 0.06 * n, rgb, 1.0);
        for k in 0..3 {
            let x = -0.2 + k as f32 * 0.2;
            match sky {
                Sky::Rain => self.fill(cx + (x - 0.025) * n, cy + 0.2 * n, 0.05 * n, 0.18 * n, 0.025 * n, 0x3d9bff, 1.0),
                Sky::Snow => ball(self, x, 0.27 + (k % 2) as f32 * 0.09, 0.045, 0xffffff),
                Sky::Fog => self.fill(cx - 0.32 * n, cy + (0.3 + k as f32 * 0.07) * n, 0.64 * n, 0.035 * n, 0.0, self.fg, 0.45),
                _ => {}
            }
        }
        if sky == Sky::Storm {
            self.text("\u{e945}", cx, cy + 0.27 * n, 0.5, 0.36 * n, 400, 0xffc82e);
        }
    }

    /// De qué widgets son los ajustes: los del dock o los del escritorio.
    pub fn places(&mut self, desk: bool) {
        self.halves([tr("En el dock", "On the dock"), tr("En el escritorio", "On the desktop")], desk);
    }

    /// Las dos mitades de una página, arriba a la derecha.
    pub fn halves(&mut self, names: [&str; 2], desk: bool) {
        self.parts(&names, desk as usize);
    }

    pub fn parts(&mut self, names: &[&str], at: usize) {
        self.pills(&names.iter().map(|n| (*n, 110.0)).collect::<Vec<_>>(), at);
    }

    /// Lo mismo, con el ancho de cada una. Devuelve dónde empiezan.
    pub fn pills(&mut self, names: &[(&str, f32)], at: usize) -> f32 {
        let all: f32 = names.iter().map(|n| n.1).sum();
        let start = W - 24.0 - all;
        self.fill(start, 24.0, all, 28.0, 14.0, self.fg, 0.1);
        let mut x = start;
        for (i, &(t, w)) in names.iter().enumerate() {
            self.zone(x, 24.0, w, 28.0, Do::Guide((i > 0).then_some(i)));
            if i == at {
                self.fill(x + 2.0, 26.0, w - 4.0, 24.0, 12.0, accent(), 1.0);
            }
            self.text(t, x + w / 2.0, 38.0, 0.5, 12.5, 400, if i == at { 0xffffff } else { self.fg });
            x += w;
        }
        start
    }

    /// La pestaña de ajustes.
    pub fn gadgets(&mut self, typed: &str, caret: bool, city: Option<bool>, offline: bool) {
        self.title("Widgets");
        self.places(false);
        // Más bajas que las demás: así cabe todo en la página.
        const ROW: f32 = 41.0;
        self.sheet(WIDGETS.len() as f32 * ROW);
        let on = &self.cfg.widgets;
        let list: Vec<&str> = on.iter().map(String::as_str).chain(WIDGETS.into_iter().filter(|w| !on.iter().any(|o| o == w))).collect();
        for (i, id) in list.iter().enumerate() {
            let (name, glyph, hint) = INFO[index(id)];
            let (cy, en, lit) = (self.y + ROW / 2.0, lang::en() as usize, i < on.len());
            self.fill(SIDE + 38.0, cy - 14.0, 28.0, 28.0, 8.0, if lit { accent() } else { self.fg }, if lit { 1.0 } else { 0.12 });
            self.text(glyph, SIDE + 52.0, cy, 0.5, 14.0, 400, if lit { 0xffffff } else { self.fg });
            self.text(name[en], SIDE + 78.0, cy - 8.0, 0.0, 14.0, 400, self.fg);
            self.text(hint[en], SIDE + 78.0, cy + 10.0, 0.0, 11.5, 400, self.dim());
            for (k, by) in [(0, -1), (1, 1)] {
                let to = i as i32 + by;
                if lit && to >= 0 && (to as usize) < on.len() {
                    let mut new = on.clone();
                    new.swap(i, to as usize);
                    self.button(["↑", "↓"][k], W - 158.0 + k as f32 * 34.0, cy, 30.0, self.fg, Do::Pick("widgets", new.join(",")));
                }
            }
            let mut new = on.clone();
            if lit { _ = new.remove(i) } else { new.push(id.to_string()) }
            self.zone(W - 86.0, self.y, 50.0, ROW, Do::Pick("widgets", new.join(",")));
            self.toggle(W - 82.0, cy, lit);
            self.y += ROW;
        }
        self.y += 16.0;
        self.card(4);
        self.flag(tr("Compactos", "Compact"), tr("Del tamaño de un icono. En un dock vertical siempre lo son.", "The size of an icon. On a vertical dock they always are."), "widgets_compactos");
        let cy = self.row(tr("Ciudad", "City"));
        let (x, w) = (SIDE + 110.0, W - SIDE - 110.0 - 128.0);
        let hot = self.zone(x, cy - 15.0, w, 30.0, Do::TypeCity);
        let writing = caret || !typed.is_empty();
        self.fill(x, cy - 15.0, w, 30.0, 9.0, self.fg, if hot || writing { 0.16 } else { 0.1 });
        if writing {
            self.ring(x, cy - 15.0, w, 30.0, 9.0, accent(), 1.0, 1.5);
        }
        let place = widget::spot(&self.cfg.weather_place).map(|p| p.2);
        let (t, rgb) = match (typed, city, place) {
            ("", Some(true) | None, _) if caret => ("|".to_string(), self.fg),
            ("", Some(false), _) => (if offline { tr("El servicio del clima no contesta", "The weather service is not answering") } else { tr("No la encontré: revisa cómo se escribe", "Not found: check the spelling") }.to_string(), 0xff6961),
            ("", _, Some(p)) => (p.into(), self.fg),
            ("", ..) => (tr("Escribe el nombre y pulsa Enter", "Type its name and press Enter").into(), self.dim()),
            (t, ..) => (format!("{t}|"), self.fg),
        };
        let lost = !typed.is_empty() && city == Some(false);
        self.fit(&t, x + 12.0, cy, 0.0, 13.0, 400, rgb, w - if lost { 120.0 } else { 20.0 });
        if lost {
            self.text(if offline { tr("Sin respuesta", "No answer") } else { tr("No la encontré", "Not found") }, x + w - 12.0, cy, 1.0, 12.0, 400, 0xff6961);
        }
        self.button(if city == Some(true) { tr("Buscando…", "Searching…") } else { tr("Buscar", "Search") }, W - 120.0, cy, 80.0, self.fg, Do::City);
        self.segments(tr("Temperatura", "Temperature"), "clima_unidad", &[("°C", "c"), ("°F", "f")]);
        self.slider(tr("Avisar antes de un evento", "Remind me before an event"), "aviso_eventos", (0.0, 60.0, 5.0), |v| if v == 0.0 { tr("No", "Off").into() } else { format!("{v:.0} min") });
        self.text(tr("El clima lo da Open-Meteo, que solo recibe la ciudad. El tiempo en pantalla se queda en este PC.", "Weather comes from Open-Meteo, which only gets the city. Screen time stays on this PC."), SIDE + 24.0, H - 26.0, 0.0, 11.0, 400, self.dim());
    }

    // -------------------------------------------------------- tarjetas

    pub fn weather_card(&mut self, r: Rect, w: Option<&Weather>) {
        let (en, unit) = (lang::en() as usize, self.cfg.weather_unit.clone());
        let place = widget::spot(&self.cfg.weather_place).map_or(String::new(), |p| p.2.to_string());
        self.fit(&place, r.x + 20.0, r.y + 27.0, 0.0, 15.0, 600, self.fg, r.w - 80.0);
        self.round("\u{e713}", r.x + r.w - 44.0, r.y + 27.0, Do::Tab(GADGETS));
        let Some(w) = w else {
            return self.text(tr("Sin conexión con el servicio del clima.", "The weather service can't be reached."), r.x + r.w / 2.0, r.y + 120.0, 0.5, 13.0, 400, self.dim());
        };
        let (sky, name) = widget::sky(w.code);
        self.sky(sky, w.day, r.x + 58.0, r.y + 88.0, 72.0);
        self.text(&degrees(w.now, &unit), r.x + 108.0, r.y + 80.0, 0.0, 38.0, 400, self.fg);
        self.fit(name[en], r.x + 110.0, r.y + 112.0, 0.0, 13.0, 400, self.dim(), r.w - 120.0);
        let step = (r.w - 24.0) / w.days.len().max(1) as f32;
        let today = shell::minute().div_euclid(DAY);
        for (i, (max, min, code)) in w.days.iter().enumerate() {
            let x = r.x + 12.0 + (i as f32 + 0.5) * step;
            let day = if i == 0 { tr("Hoy", "Today").into() } else { shell::day(date(today + i as i64), w!("ddd")) };
            self.text(day.trim_end_matches('.'), x, r.y + 148.0, 0.5, 12.0, 600, self.dim());
            self.sky(widget::sky(*code).0, true, x, r.y + 173.0, 30.0);
            self.text(&degrees(*max, &unit), x, r.y + 200.0, 0.5, 13.0, 600, self.fg);
            self.text(&degrees(*min, &unit), x, r.y + 217.0, 0.5, 12.0, 400, self.dim());
        }
        self.text("Open-Meteo.com", r.x + r.w - 16.0, r.y + r.h - 12.0, 1.0, 9.5, 400, self.dim());
    }

    pub fn system_card(&mut self, r: Rect, cpu: f32) {
        self.text(tr("Sistema", "System"), r.x + 20.0, r.y + 27.0, 0.0, 15.0, 600, self.fg);
        let gb = |v: u64| lang::decimals(format!("{:.1}", v as f64 / (1u64 << 30) as f64));
        let used = |v: Option<(u64, u64)>| v.map_or((0.0, String::new()), |(free, all)| (1.0 - free as f32 / all as f32, say!("{} de {} GB", "{} of {} GB", gb(all - free), gb(all))));
        let rows = [(tr("Procesador", "Processor"), 0x32ade6, (cpu, String::new())), (tr("Memoria", "Memory"), 0x30b158, used(pc::memory())), (tr("Disco", "Disk"), 0xff9f0a, used(pc::disk()))];
        for (i, (name, rgb, (v, what))) in rows.into_iter().enumerate() {
            let (x, y, w) = (r.x + 20.0, r.y + 62.0 + i as f32 * 46.0, r.w - 40.0);
            self.text(name, x, y, 0.0, 13.0, 600, self.fg);
            let t = if what.is_empty() { percent(v) } else { format!("{what} · {}", percent(v)) };
            self.text(&t, x + w, y, 1.0, 12.5, 400, self.dim());
            self.fill(x, y + 13.0, w, 8.0, 4.0, self.fg, 0.18);
            self.fill(x, y + 13.0, (w * v).max(8.0), 8.0, 4.0, if v > 0.9 { 0xff453a } else { rgb }, 1.0);
        }
        let half = (r.w - 40.0) / 2.0;
        for (i, (t, act)) in [(tr("Segundo plano", "Background apps"), Do::Tab(BACK)), (tr("Administrador", "Task Manager"), Do::Tasks)].into_iter().enumerate() {
            let x = r.x + 16.0 + i as f32 * (half + 8.0);
            self.pill(Rect { x, y: r.y + r.h - 46.0, w: half, h: 32.0 }, act);
            self.text(t, x + half / 2.0, r.y + r.h - 30.0, 0.5, 12.5, 400, self.fg);
        }
    }

    /// `days`: los segundos de los últimos siete, y las apps de hoy con su nombre.
    pub fn usage_card(&mut self, r: Rect, days: &[u32], apps: &[(String, u32)]) {
        self.text(tr("Tiempo en pantalla", "Screen Time"), r.x + 20.0, r.y + 27.0, 0.0, 15.0, 600, self.fg);
        self.round("\u{e74d}", r.x + r.w - 44.0, r.y + 27.0, Do::Forget);
        let now = days.last().copied().unwrap_or(0);
        self.text(&span(now), r.x + 20.0, r.y + 62.0, 0.0, 26.0, 600, self.fg);
        self.text(tr("hoy", "today"), r.x + r.w - 20.0, r.y + 64.0, 1.0, 13.0, 400, self.dim());
        let (top, step) = (days.iter().copied().max().unwrap_or(0).max(3600) as f32, (r.w - 32.0) / 7.0);
        let today = shell::minute().div_euclid(DAY);
        for (i, n) in days.iter().enumerate() {
            let (x, h, last) = (r.x + 16.0 + (i as f32 + 0.5) * step, (*n as f32 / top * 60.0).max(3.0), i + 1 == days.len());
            self.fill(x - 12.0, r.y + 152.0 - h, 24.0, h, 5.0, if last { accent() } else { self.fg }, if last { 1.0 } else { 0.28 });
            let name: String = shell::day(date(today + 1 + i as i64 - days.len() as i64), w!("ddd")).chars().take(2).collect();
            self.text(&name, x, r.y + 166.0, 0.5, 11.0, if last { 600 } else { 400 }, self.dim());
        }
        for (i, (name, n)) in apps.iter().enumerate() {
            let y = r.y + 196.0 + i as f32 * 30.0;
            self.fit(name, r.x + 20.0, y, 0.0, 13.0, 400, self.fg, r.w - 130.0);
            self.text(&span(*n), r.x + r.w - 20.0, y, 1.0, 12.5, 400, self.dim());
            let k = *n as f32 / apps[0].1.max(1) as f32;
            self.fill(r.x + 20.0, y + 11.0, ((r.w - 40.0) * k).max(3.0), 3.0, 1.5, accent(), 0.8);
        }
        if apps.is_empty() {
            self.text(tr("Aún no hay nada que contar.", "Nothing to count yet."), r.x + r.w / 2.0, r.y + 236.0, 0.5, 13.0, 400, self.dim());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words() {
        assert_eq!(encode("São Paulo&x=1"), "S%C3%A3o%20Paulo%26x%3D1");
        assert_eq!([degrees(14.4, "c"), degrees(-0.3, "c"), degrees(0.0, "f")], ["14°", "0°", "32°"].map(String::from));
    }
}
