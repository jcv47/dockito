//! Pilas: lo que hay en el escritorio, agrupado por tipo en una tarjeta. Ningún archivo se mueve ni
//! cambia de sitio: Windows solo deja de mostrar sus iconos, y al quitarla vuelven tal como estaban.

use super::{desktop::SIZES, liquid::{AIR, Liquid}, settings::*, top::Pane, *};
use crate::{config::BOARDS, find, space};
use std::{os::windows::fs::MetadataExt, path::Path, sync::{Arc, Mutex}};
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};

/// Nombre y dibujo de cada pila. Las que no tienen nada se ven apagadas.
const PILES: [([&str; 2], &str); 8] = [
    (["Carpetas", "Folders"], "\u{e8b7}"),
    (["Imágenes", "Pictures"], "\u{e91b}"),
    (["Documentos", "Documents"], "\u{e8a5}"),
    (["Videos", "Videos"], "\u{e714}"),
    (["Música", "Music"], "\u{e8d6}"),
    (["Apps", "Apps"], "\u{e71d}"),
    (["Comprimidos", "Archives"], "\u{e7b8}"),
    (["Otros", "Other"], "\u{e7c3}"),
];
const WIDE: usize = 4;
const CELL: (f32, f32) = (84.0, 100.0);

/// La ventana con todo lo de una pila.
const COLS: usize = 5;
const ROWS: usize = 4;
const BOX: (f32, f32) = (108.0, 104.0);
const HEAD: f32 = 52.0;
/// Más no se dibujan: para eso está la carpeta.
const MOST: usize = 400;

#[derive(Default)]
pub struct Pile {
    files: Vec<PathBuf>,
    /// Los iconos de los tres últimos.
    top: Vec<Img>,
}

#[derive(Default)]
pub struct Piles {
    pub all: Vec<Pile>,
    /// Lo que encontró el otro hilo.
    fresh: Arc<Mutex<Option<Vec<Pile>>>>,
    /// Cómo estaban las carpetas la última vez que se miraron.
    seen: String,
    /// Cuántas veces ha cambiado.
    pub turn: usize,
    /// Si ya se pidió esconder los iconos, o devolverlos.
    hiding: Option<bool>,
}

fn sort(name: &str, folder: bool) -> usize {
    let end = name.rsplit_once('.').map_or("", |n| n.1).to_ascii_lowercase();
    match &*end {
        _ if folder => 0,
        "lnk" | "url" | "exe" | "appref-ms" => 5,
        _ => match space::kind(name) { space::PICTURE => 1, space::DOCUMENT => 2, space::VIDEO => 3, space::MUSIC => 4, space::PACKED => 6, _ => 7 },
    }
}

/// El escritorio propio y el de todos los usuarios: Windows los muestra juntos.
fn places() -> Vec<PathBuf> {
    [find::folder(0), std::env::var("PUBLIC").ok().map(|p| Path::new(&p).join("Desktop"))].into_iter().flatten().collect()
}

fn scan(places: &[PathBuf], n: i32) -> Vec<Pile> {
    let mut all: Vec<Vec<(SystemTime, PathBuf)>> = PILES.iter().map(|_| vec![]).collect();
    for e in places.iter().filter_map(|p| fs::read_dir(p).ok()).flatten().flatten() {
        let Ok(m) = e.metadata() else { continue };
        // Ocultos o del sistema: Windows tampoco los muestra.
        if m.file_attributes() & 6 == 0 {
            all[sort(&e.file_name().to_string_lossy(), m.is_dir())].push((m.modified().unwrap_or(SystemTime::UNIX_EPOCH), e.path()));
        }
    }
    all.into_iter().map(|mut v| {
        v.sort_by(|a, b| b.0.cmp(&a.0));
        let files: Vec<PathBuf> = v.into_iter().map(|f| f.1).collect();
        let top = files.iter().take(3).filter_map(|f| face(f, n)).collect();
        Pile { files, top }
    }).collect()
}

/// Las fotos y los videos, por lo que tienen dentro.
fn face(path: &Path, n: i32) -> Option<Img> {
    let name = path.to_string_lossy();
    shell::icon(&name, n, matches!(sort(&name, path.is_dir()), 1 | 3))
}

pub struct Fan {
    pub pane: Pane,
    liquid: Liquid,
    texts: Texts,
    at: POINT,
    kind: usize,
    files: Vec<PathBuf>,
    faces: Arc<Mutex<Vec<Option<Img>>>>,
    /// La primera fila a la vista.
    first: usize,
    shown: f32,
    press: Option<(POINT, usize)>,
    /// Con un menú abierto o arrastrando algo, perder el foco no la cierra.
    held: bool,
}

impl Fan {
    fn rows(&self) -> usize {
        self.files.len().div_ceil(COLS)
    }

    fn place(&self, d: f32) -> POINT {
        POINT { y: self.at.y + ((1.0 - self.shown).powi(2) * 14.0 * d) as i32, ..self.at }
    }
}

impl App {
    /// Cada segundo. Con la tarjeta puesta, los iconos sueltos no se ven; mirar si algo cambió es
    /// leer la fecha de dos carpetas.
    pub fn tick_piles(&mut self) {
        let on = self.on_desktop("pilas");
        let p = &mut self.desktop_piles;
        // Al reiniciarse el Explorador, los iconos vuelven a salir.
        if on || p.hiding != Some(false) {
            shell::desktop_icons(!on);
            p.hiding = Some(on);
        }
        if !on {
            if !p.all.is_empty() {
                *p = Piles { hiding: Some(false), ..Default::default() };
                self.fan = None;
            }
            return;
        }
        if let Some(all) = p.fresh.lock().ok().and_then(|mut f| f.take()) {
            // La abierta ya no es la que hay: por ejemplo, se borró algo desde su menú.
            self.fan.take_if(|f| all[f.kind].files.iter().take(MOST).ne(&f.files));
            (p.all, p.turn) = (all, p.turn + 1);
        }
        let n = (40.0 * self.dpi * self.cfg.board_size) as i32;
        let places = places();
        let now = format!("{n}{:?}", places.iter().map(|p| fs::metadata(p).and_then(|m| m.modified()).ok()).collect::<Vec<_>>());
        if now != p.seen {
            p.seen = now;
            let (out, me) = (p.fresh.clone(), self.hwnd.0 as isize);
            std::thread::spawn(move || {
                let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
                let all = scan(&places, n);
                if let Ok(mut o) = out.lock() {
                    *o = Some(all);
                }
                // Que se vea ya, sin esperar al próximo segundo.
                let _ = unsafe { PostMessageW(Some(HWND(me as *mut _)), WM_TIMER, WPARAM(1), LPARAM(0)) };
            });
        }
    }

    /// Abre una pila junto a la tarjeta, o la cierra si ya estaba.
    pub fn open_pile(&mut self, kind: usize, card: Rect) {
        let same = self.fan.take().is_some_and(|f| f.kind == kind);
        let Some(files) = self.desktop_piles.all.get(kind).map(|p| p.files.iter().take(MOST).cloned().collect::<Vec<_>>()).filter(|f| !f.is_empty() && !same) else { return };
        self.close_panels();
        let (scr, d) = (Self::screen(), self.dpi);
        let (w, h) = ((COLS as f32 * BOX.0 + 32.0) * d, (HEAD + files.len().div_ceil(COLS).min(ROWS) as f32 * BOX.1 + 14.0) * d);
        let air = AIR * d;
        // Al lado de la tarjeta donde haya más sitio, sin salirse de la pantalla.
        let (left, right) = (card.x - scr.left as f32, scr.right as f32 - card.x - card.w);
        let x = if left > right { card.x - w - 12.0 * d } else { card.x + card.w + 12.0 * d };
        let x = x.min(scr.right as f32 - w - 8.0 * d).max(scr.left as f32 + 8.0 * d);
        let y = card.y.min(scr.bottom as f32 - h - 90.0 * d).max(scr.top as f32 + 40.0 * d);
        let (at, size) = (POINT { x: (x - air) as i32, y: (y - air) as i32 }, SIZE { cx: (w + 2.0 * air) as i32, cy: (h + 2.0 * air) as i32 });
        let liquid = self.behind(at, size);
        let Some(mut pane) = Pane::new(w!("DockitoPila"), size.cx as f32, size.cy as f32) else { return };
        (pane.fades, pane.lingers, pane.alpha) = (true, true, 0.0);
        let hwnd = pane.hwnd;
        unsafe { SetWindowLongPtrW(hwnd, GWL_EXSTYLE, GetWindowLongPtrW(hwnd, GWL_EXSTYLE) & !(WS_EX_NOACTIVATE.0 as isize)) };
        let faces = Arc::new(Mutex::new(vec![]));
        let (list, out, to, n) = (files.clone(), Arc::downgrade(&faces), hwnd.0 as isize, (52.0 * d) as i32);
        std::thread::spawn(move || {
            let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
            for (i, f) in list.iter().enumerate() {
                let img = face(f, n);
                // Al cerrarla no hace falta seguir.
                let Some(o) = out.upgrade() else { return };
                if let Ok(mut o) = o.lock() {
                    o.push(img);
                }
                if i % 5 == 4 || i + 1 == list.len() {
                    let _ = unsafe { PostMessageW(Some(HWND(to as *mut _)), WM_NEWS, WPARAM(0), LPARAM(0)) };
                }
            }
        });
        self.fan = Some(Fan { pane, liquid, texts: Texts::new(), at, kind, files, faces, first: 0, shown: 0.0, press: None, held: false });
        self.draw_pile();
        shell::focus(hwnd);
    }

    pub fn step_pile(&mut self, dt: f32) -> bool {
        let Some(f) = self.fan.as_mut().filter(|f| f.shown < 1.0) else { return false };
        f.shown = (f.shown + dt / 0.16).min(1.0);
        f.pane.alpha = f.shown;
        if !f.pane.dirty {
            f.pane.show(f.place(self.dpi), f.pane.size.cy);
        }
        true
    }

    pub fn draw_pile(&mut self) {
        let Some(mut f) = self.fan.take_if(|f| f.pane.dirty) else { return };
        if f.texts.len() > 400 {
            f.texts.clear();
        }
        let d = self.dpi;
        let (cx, cy) = (f.pane.size.cx as f32, f.pane.size.cy as f32);
        let air = (AIR * d).round();
        let card = Rect { x: air, y: air, w: cx - 2.0 * air, h: cy - 2.0 * air };
        let (blur, lens, home, at, rows) = (self.cfg.glass[0] * d, self.crystal(), f.at, f.place(d), f.rows());
        let (liquid, files, faces, first, kind) = (&mut f.liquid, &f.files, &f.faces, f.first, f.kind);
        f.pane.paint(&self.cfg, d, &mut f.texts, ink(self.background()), at, i32::MAX, |ui| {
            liquid.draw(&mut ui.c, home, vec![card], blur, lens);
            ui.pile(kind, files, &faces.lock().unwrap_or_else(|e| e.into_inner()), first, rows);
        });
        self.fan = Some(f);
    }

    pub fn pile_event(&mut self, msg: u32, wp: WPARAM, lp: LPARAM) {
        let Some(f) = &mut self.fan else { return };
        f.pane.dirty = true;
        let hwnd = f.pane.hwnd;
        let hit = |f: &Fan| match f.pane.hit() { Some((_, Do::Hit(i))) => Some(i), _ => None };
        let mut m = POINT::default();
        let _ = unsafe { GetCursorPos(&mut m) };
        match msg {
            WM_ACTIVATE if wp.0 as u32 & 0xffff == WA_INACTIVE && !f.held => self.fan = None,
            WM_KEYDOWN if VIRTUAL_KEY(wp.0 as u16) == VK_ESCAPE => self.fan = None,
            WM_MOUSELEAVE => f.pane.mouse = (-1.0, -1.0),
            WM_MOUSEWHEEL => {
                let most = f.rows().saturating_sub(ROWS);
                f.first = if (wp.0 >> 16) as i16 > 0 { f.first.saturating_sub(1) } else { (f.first + 1).min(most) };
            }
            WM_LBUTTONDOWN => f.press = hit(f).map(|i| (m, i)),
            WM_MOUSEMOVE => {
                f.pane.mouse = ((lp.0 as i16) as f32, ((lp.0 >> 16) as i16) as f32);
                // Apretar y mover es llevárselo a otra parte.
                if let Some((from, i)) = f.press && (m.x - from.x).abs() + (m.y - from.y).abs() > 8 {
                    let file = f.files[i].to_string_lossy().into_owned();
                    (f.press, f.held) = (None, true);
                    let _ = tray::drag(hwnd, &[file]);
                    self.fan.iter_mut().for_each(|f| f.held = false);
                }
            }
            WM_LBUTTONUP => {
                let (press, over, act) = (f.press.take(), hit(f), f.pane.hit().map(|z| z.1));
                match act {
                    Some(Do::Hit(i)) if press.is_some_and(|p| p.1 == i) && over == Some(i) => {
                        let path = f.files[i].to_string_lossy().into_owned();
                        self.fan = None;
                        self.act(Act::Launch(path));
                    }
                    Some(Do::Enter) => {
                        self.fan = None;
                        if let Some(p) = find::folder(0) {
                            self.open_place(&p.to_string_lossy());
                        }
                    }
                    Some(Do::Close) => self.fan = None,
                    _ => {}
                }
            }
            WM_RBUTTONUP => {
                if let Some(i) = hit(f) {
                    let path = f.files[i].to_string_lossy().into_owned();
                    f.held = true;
                    shell::file_menu(hwnd, hwnd, &path);
                    self.fan.iter_mut().for_each(|f| f.held = false);
                }
            }
            _ => {}
        }
    }
}

impl Ui<'_> {
    /// La tarjeta del escritorio.
    pub fn piles(&mut self, r: Rect, all: &[Pile]) {
        for (i, (name, glyph)) in PILES.iter().enumerate() {
            let x = r.x + 12.0 + (i % WIDE) as f32 * CELL.0;
            let (y, mid) = (r.y + 10.0 + (i / WIDE) as f32 * CELL.1, x + CELL.0 / 2.0);
            let (files, top) = all.get(i).map_or((0, &[][..]), |p| (p.files.len(), &p.top[..]));
            if files > 0 && self.zone(x, y, CELL.0, CELL.1 - 4.0, Do::Pile(i)) {
                self.fill(x + 2.0, y, CELL.0 - 4.0, CELL.1 - 4.0, 14.0, self.fg, 0.1);
            }
            // La última, encima; las otras asoman por detrás.
            for (k, img) in top.iter().enumerate().rev() {
                let (dx, dy) = ([0.0, 7.0, -7.0][k], [0.0, -5.0, -9.0][k]);
                let at = self.px(mid - 20.0 + dx, y + 16.0 + dy, 40.0, 40.0);
                self.c.image(img, at, [1.0, 0.75, 0.5][k]);
            }
            if top.is_empty() {
                self.a = if files > 0 { 0.9 } else { 0.3 };
                self.text(glyph, mid, y + 36.0, 0.5, 26.0, 400, self.fg);
            }
            self.a = if files > 0 { 1.0 } else { 0.4 };
            self.text(name[lang::en() as usize], mid, y + 68.0, 0.5, 12.0, 600, self.fg);
            self.text(&if files > 0 { files.to_string() } else { "–".into() }, mid, y + 84.0, 0.5, 11.0, 400, self.dim());
            self.a = 1.0;
        }
    }

    fn pile(&mut self, kind: usize, files: &[PathBuf], faces: &[Option<Img>], first: usize, rows: usize) {
        let w = COLS as f32 * BOX.0 + 32.0;
        self.text(PILES[kind].0[lang::en() as usize], AIR + 22.0, AIR + 27.0, 0.0, 16.0, 600, self.fg);
        self.button(tr("Abrir el Escritorio", "Open Desktop"), AIR + w - 16.0 - 150.0, AIR + 27.0, 150.0, self.fg, Do::Enter);
        for (n, f) in files.iter().enumerate().skip(first * COLS).take(ROWS * COLS) {
            let at = n - first * COLS;
            let (x, y) = (AIR + 16.0 + (at % COLS) as f32 * BOX.0, AIR + HEAD + (at / COLS) as f32 * BOX.1);
            if self.zone(x, y, BOX.0, BOX.1, Do::Hit(n)) {
                self.fill(x + 3.0, y + 1.0, BOX.0 - 6.0, BOX.1 - 2.0, 12.0, self.fg, 0.12);
            }
            if let Some(Some(img)) = faces.get(n) {
                let at = self.px(x + BOX.0 / 2.0 - 26.0, y + 10.0, 52.0, 52.0);
                self.c.image(img, at, 1.0);
            }
            // Como los muestra Windows: sin la terminación de los accesos directos.
            let link = kind == 5;
            let name = if link { f.file_stem() } else { f.file_name() }.unwrap_or_default().to_string_lossy().into_owned();
            self.fit(&name, x + BOX.0 / 2.0, y + 80.0, 0.5, 11.5, 400, self.fg, BOX.0 - 14.0);
        }
        if rows > ROWS {
            self.bar(Rect { x: AIR, y: AIR + HEAD, w, h: ROWS as f32 * BOX.1 }, first as f32, ROWS as f32, rows as f32);
        }
    }
}

/// Dónde está la tarjeta en la pantalla, sin su aire.
pub fn card(at: POINT, d: f32) -> Rect {
    let (w, h) = SIZES[BOARDS.iter().position(|b| *b == "pilas").unwrap_or(0)];
    Rect { x: at.x as f32 + AIR * d, y: at.y as f32 + AIR * d, w: w * d, h: h * d }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_to_its_pile() {
        for (name, folder, to) in [("Viaje.v2", true, 0), ("foto.JPG", false, 1), ("a.pdf", false, 2), ("clip.mp4", false, 3), ("tema.mp3", false, 4), ("Juego.lnk", false, 5), ("x.zip", false, 6), ("sin punto", false, 7)] {
            assert_eq!(sort(name, folder), to, "{name}");
        }
    }

    #[test]
    fn newest_first_and_nothing_moves() {
        let dir = std::env::temp_dir().join("dockito-pilas");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("Carpeta")).unwrap();
        for n in ["a.txt", "b.txt"] {
            fs::write(dir.join(n), n).unwrap();
            std::thread::sleep(Duration::from_millis(30));
        }
        let all = scan(&[dir.clone()], 16);
        assert_eq!((all[0].files.len(), all[1].files.len()), (1, 0));
        assert_eq!(all[2].files, [dir.join("b.txt"), dir.join("a.txt")]);
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 3);
        let _ = fs::remove_dir_all(dir);
    }
}
