//! Galería de estilos: poner uno, guardar el propio y pasarlo a otra persona como texto o archivo.

use super::{settings::*, *};
use crate::style::{self, READY, Style};

const COLS: usize = 4;
const CELL: (f32, f32) = (119.0, 74.0);
const STEP: (f32, f32) = (131.0, 104.0);
pub const SEEN: usize = 4;

#[derive(Clone)]
pub enum Wear {
    Put(usize),
    Forget(usize),
    Keep,
    Copy,
    Save,
    Paste,
    Open,
    Undo,
}

/// Lo de la página, mientras está abierta.
pub struct Shelf {
    all: Vec<(Style, Config, Option<Photo>)>,
    own: usize,
    undo: bool,
    /// Qué pasó con el último clic.
    said: String,
}

fn mine() -> std::path::PathBuf {
    shell::dir().join("estilos.txt")
}

fn last() -> std::path::PathBuf {
    shell::dir().join("estilo-anterior.txt")
}

/// Los guardados, uno por línea.
fn saved() -> Vec<Style> {
    fs::read_to_string(mine()).unwrap_or_default().lines().filter_map(Style::read).collect()
}

fn write(list: &[Style]) -> bool {
    let _ = fs::create_dir_all(shell::dir());
    fs::write(mine(), list.iter().map(|s| s.code() + "\n").collect::<String>()).is_ok()
}

impl Shelf {
    pub fn rows(&self) -> usize {
        self.all.len().div_ceil(COLS)
    }

    pub fn new(cfg: &Config, s: f32) -> Self {
        let (w, h) = ((CELL.0 * s) as i32, (CELL.1 * s) as i32);
        let list = saved();
        let own = list.len();
        let all = list.into_iter().chain((0..READY.len()).map(Style::ready)).map(|st| {
            let mut c = Config { color: None, ..cfg.clone() };
            st.wear(&mut c);
            let photo = crate::config::mesh(&c.wall).filter(|_| st.wall()).map(|m| Photo::mesh(&m, w, h));
            (st, c, photo)
        });
        Self { all: all.collect(), own, undo: last().exists(), said: String::new() }
    }
}

impl App {
    /// Cambia la apariencia y deja anotada la de antes.
    fn wear(&mut self, change: impl FnOnce(&mut Config)) {
        self.own_wall();
        let old = style::before(&self.cfg);
        let looks = |c: &Config| (c.wall.clone(), c.wall_fit.clone(), [c.wall_blur, c.wall_light, c.wall_color, c.wall_tint]);
        let was = looks(&self.cfg);
        change(&mut self.cfg);
        let _ = fs::write(last(), old);
        self.icons.clear();
        self.save_config();
        self.apply();
        if looks(&self.cfg) != was {
            self.put_wall();
        }
        self.keep_live();
    }

    /// Un código pegado o de un archivo: queda guardado y puesto.
    pub fn take_style(&mut self, text: &str) -> bool {
        let Some(mut st) = Style::read(text) else { return false };
        if st.name.is_empty() {
            st.name = tr("Sin nombre", "Untitled").into();
        }
        let mut list = saved();
        if !list.contains(&st) {
            list.insert(0, st.clone());
            write(&list);
        }
        self.wear(|c| st.wear(c));
        true
    }

    pub fn run_style(&mut self, act: Wear, owner: Option<HWND>) {
        let Some(s) = &mut self.settings else { return };
        let Some(shelf) = &s.shelf else { return };
        let typed = s.text.trim().to_string();
        // Sin escribir uno, el del estilo puesto.
        let worn = Style::of(&self.cfg, "");
        let worn = shelf.all.iter().find(|a| a.0.same(&worn)).map_or(tr("Mi estilo", "My style"), |a| &a.0.name);
        let name = if typed.is_empty() { worn.to_string() } else { typed };
        let now = Style::of(&self.cfg, &name);
        let bad = tr("Ahí no hay un estilo de Dockito.", "There is no Dockito style there.").to_string();
        let said = match act {
            Wear::Put(i) => {
                let Some(st) = shelf.all.get(i).map(|a| a.0.clone()) else { return };
                self.wear(|c| st.wear(c));
                String::new()
            }
            Wear::Forget(i) => {
                let mut list = saved();
                if i < list.len() {
                    list.remove(i);
                    write(&list);
                }
                String::new()
            }
            Wear::Keep => {
                let mut list = saved();
                // Con el mismo nombre se reemplaza.
                list.retain(|l| l.name != now.name);
                list.insert(0, now);
                let ok = write(&list);
                s.clear();
                s.scroll = 0;
                if ok { say!("Guardado como «{name}».", "Saved as “{name}”.") } else { tr("No se pudo guardar.", "Could not save it.").into() }
            }
            Wear::Copy => match super::tray::copy(self.hwnd, &now.code()) {
                true => tr("Copiado. Pégalo en un chat: quien lo reciba usa «Pegar código».", "Copied. Paste it in a chat: whoever gets it uses “Paste Code”.").into(),
                false => tr("Windows no dejó copiar. Prueba otra vez.", "Windows did not allow copying. Try again.").into(),
            },
            Wear::Save => match shell::save_file(owner, &format!("{name}.dockito")) {
                Some(p) if fs::write(&p, now.code()).is_ok() => tr("Archivo guardado.", "File saved.").into(),
                Some(_) => tr("No se pudo guardar.", "Could not save it.").into(),
                None => return,
            },
            Wear::Paste => {
                let text = shell::pasted(self.hwnd);
                if self.take_style(&text) { String::new() } else { bad }
            }
            Wear::Open => {
                let Some(p) = shell::pick_file(owner, shell::Pick::Style) else { return };
                // Un estilo cabe de sobra en 16 KB: otra cosa no se lee.
                let small = fs::metadata(&p).is_ok_and(|m| m.len() < 16384);
                let text = if small { fs::read_to_string(&p).unwrap_or_default() } else { String::new() };
                if self.take_style(&text) { String::new() } else { bad }
            }
            Wear::Undo => {
                // Deshacer dos veces vuelve a poner el estilo.
                let text = fs::read_to_string(last()).unwrap_or_default();
                self.wear(|c| style::undo(c, &text));
                String::new()
            }
        };
        let cfg = &self.cfg;
        if let Some(s) = &mut self.settings {
            (s.shelf, s.dirty) = (Some(Shelf { said, ..Shelf::new(cfg, s.s) }), true);
        }
    }
}

impl Ui<'_> {
    pub fn styles(&mut self, first: usize, shelf: &Shelf, typed: &str, raw: &Photo, lens: Lens, light: bool) {
        self.title(tr("Apariencia", "Appearance"));
        self.halves([tr("A tu gusto", "Customize"), tr("Estilos", "Styles")], true);
        let (top, now) = (self.y, Style::of(self.cfg, ""));
        for (i, (st, c, photo)) in shelf.all.iter().enumerate().skip(first * COLS).take(SEEN * COLS) {
            let at = i - first * COLS;
            let (x, y) = (SIDE + 24.0 + (at % COLS) as f32 * STEP.0, top + (at / COLS) as f32 * STEP.1);
            let on = st.same(&now) || !st.wall() && { let mut c = self.cfg.clone(); st.wear(&mut c); c == *self.cfg };
            let hot = self.zone(x, y, CELL.0, CELL.1 + 24.0, Do::Wear(Wear::Put(i)));
            self.view(photo.as_ref().unwrap_or(raw), lens, x, y, CELL.0, CELL.1);
            self.little(c, x, y, light);
            if on || hot {
                self.ring(x - 1.0, y - 1.0, CELL.0 + 2.0, CELL.1 + 2.0, 15.0, if on { accent() } else { self.fg }, if on { 1.0 } else { 0.5 }, if on { 2.5 } else { 1.5 });
            }
            self.fit(&st.name, x + CELL.0 / 2.0, y + CELL.1 + 13.0, 0.5, 12.5, if on { 600 } else { 400 }, self.fg, CELL.0);
            if i < shelf.own && hot {
                let over = self.zone(x + CELL.0 - 24.0, y + 5.0, 19.0, 19.0, Do::Wear(Wear::Forget(i)));
                self.fill(x + CELL.0 - 24.0, y + 5.0, 19.0, 19.0, 9.5, if over { 0xff453a } else { 0x000000 }, if over { 1.0 } else { 0.55 });
                self.text("\u{e8bb}", x + CELL.0 - 14.5, y + 14.5, 0.5, 8.0, 400, 0xffffff);
            }
        }
        let (rows, h) = (shelf.rows(), SEEN as f32 * STEP.1);
        if rows > SEEN {
            self.fill(W - 14.0, top + h * first as f32 / rows as f32, 4.0, h * SEEN as f32 / rows as f32, 2.0, self.fg, 0.35);
        }
        self.y = top + h + 2.0;
        let wide = |i: f32| W - 40.0 - 100.0 - i * 106.0;
        self.card(2);
        let cy = self.y + ROW / 2.0;
        self.fill(SIDE + 36.0, cy - 14.0, 130.0, 28.0, 9.0, self.fg, 0.08);
        let (t, rgb) = if typed.is_empty() { (tr("Escribe un nombre", "Type a name").to_string(), self.dim()) } else { (format!("{typed}|"), self.fg) };
        self.fit(&t, SIDE + 46.0, cy, 0.0, 12.5, 400, rgb, 112.0);
        self.button(tr("Guardar", "Save"), wide(2.0), cy, 100.0, self.fg, Do::Wear(Wear::Keep));
        self.button(tr("Copiar código", "Copy Code"), wide(1.0), cy, 100.0, self.fg, Do::Wear(Wear::Copy));
        self.button(tr("Archivo…", "File…"), wide(0.0), cy, 100.0, self.fg, Do::Wear(Wear::Save));
        self.y += ROW;
        let cy = self.row(tr("Traer uno", "Get one"));
        if shelf.undo {
            self.button(tr("Deshacer", "Undo"), wide(2.0), cy, 100.0, self.fg, Do::Wear(Wear::Undo));
        }
        self.button(tr("Pegar código", "Paste Code"), wide(1.0), cy, 100.0, self.fg, Do::Wear(Wear::Paste));
        self.button(tr("Abrir…", "Open…"), wide(0.0), cy, 100.0, self.fg, Do::Wear(Wear::Open));
        let hint = if shelf.said.is_empty() { tr("Solo lleva la apariencia: nada de tus apps, notas, calendarios ni fotos.", "It only carries the appearance: none of your apps, notes, calendars or photos.") } else { &shelf.said };
        self.fit(hint, SIDE + 24.0, H - 14.0, 0.0, 11.5, 400, self.dim(), W - SIDE - 48.0);
    }

    /// El dock y un panel, en pequeño, como quedarían.
    fn little(&mut self, c: &Config, x: f32, y: f32, light: bool) {
        let tint = c.color.unwrap_or(if c.theme == "claro" || c.theme == "auto" && light { 0xf4f4f6 } else { 0x26262a });
        let (k, fg) = (0.26, ink(tint));
        // Un panel.
        let (px, py, pw, ph) = (x + CELL.0 - 47.0, y + 7.0, 40.0, 38.0);
        let r = (c.glass_radius * k).min(12.0);
        self.fill(px, py, pw, ph, r, tint, c.glass[1].max(0.25));
        self.ring(px, py, pw, ph, r, 0xffffff, 0.25 + 0.4 * c.glass[3], 0.8);
        self.fill(px + 6.0, py + 7.0, 16.0, 7.0, 3.5, c.accent, 1.0);
        self.fill(px + 6.0, py + 19.0, 28.0, 2.5, 1.2, fg, 0.7);
        self.fill(px + 6.0, py + 26.0, 20.0, 2.5, 1.2, fg, 0.4);
        // El dock.
        let (n, gap) = (c.size * k * 0.8, 1.6 + c.spacing * k * 0.5);
        let colors = [0x0a84ff, 0x30b158, 0xffb340, 0xff453a, 0xbf5af2];
        let w = 5.0 * n + 4.0 * gap + 10.0;
        let (dx, dy) = (x + (CELL.0 - w) / 2.0, y + CELL.1 - n - 13.0 - c.margin * k * 0.4);
        let r = (c.radius * k).min(n / 2.0 + 4.0);
        self.fill(dx, dy, w, n + 8.0, r, tint, c.opacity);
        self.ring(dx, dy, w, n + 8.0, r, 0xffffff, 0.3, 0.8);
        let dye = crate::config::color(&c.skin_tint).unwrap_or(c.accent);
        for (i, rgb) in colors.into_iter().enumerate() {
            let (rgb, a) = match &*c.skin {
                "oscuro" => (0x2a2a30, 1.0),
                "transparente" => (0xffffff, 0.35),
                "tenido" => (dye, 0.9),
                _ => (rgb, 1.0),
            };
            let at = dx + 5.0 + i as f32 * (n + gap);
            self.fill(at, dy + 4.0, n, n, n * 0.26, rgb, a);
            if c.skin == "oscuro" {
                self.fill(at + n * 0.3, dy + 4.0 + n * 0.3, n * 0.4, n * 0.4, n * 0.2, colors[i], 1.0);
            }
        }
    }
}
