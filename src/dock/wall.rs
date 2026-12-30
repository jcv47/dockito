//! El fondo de pantalla: galería, retoques y cambio automático. La imagen del
//! usuario nunca se toca; lo retocado se guarda aparte, en la carpeta de Dockito.

use super::{settings::*, *};
use crate::{config, find, media, pc::{current_wallpaper, set_wallpaper}};
use std::{os::windows::fs::MetadataExt, path::Path, sync::{Arc, Mutex, atomic::{AtomicBool, AtomicU32, Ordering::Relaxed}}};

/// Ancho y alto de una miniatura, y filas a la vista.
const CELL: (f32, f32) = (120.5, 66.0);
const STEP: f32 = 74.0;
const ROWS: usize = 4;
pub const COLS: usize = 4;
const PREVIEW: (f32, f32) = (272.0, 160.0);
/// Páginas de la pestaña.
const WINDOWS: usize = 1;
const MINE: usize = 2;
const EDIT: usize = 3;

type Thumbs = Arc<Mutex<Vec<(String, Option<Photo>)>>>;

/// Lo que hace falta mientras la pestaña está abierta.
pub struct Wall {
    /// La imagen sin retoques, en pequeño: cuál es y su tamaño real.
    of: String,
    small: Photo,
    size: (i32, i32),
    /// Recién leída, en otro hilo.
    fresh: Arc<Mutex<Option<(String, Photo, (i32, i32))>>>,
    /// Con qué se llenó la galería.
    listed: (usize, String),
    thumbs: Thumbs,
    stop: Arc<AtomicBool>,
}

impl Drop for Wall {
    fn drop(&mut self) {
        self.stop.store(true, Relaxed);
    }
}

fn file() -> String {
    shell::dir().join("fondo.bmp").to_string_lossy().into_owned()
}

/// Su fecha dice cuándo cambió el fondo por última vez.
fn mark() -> std::path::PathBuf {
    shell::dir().join("fondo.hora")
}

/// La imagen que Windows muestra ahora. Su copia interna se pisa con cada
/// cambio, así que de esa se guarda otra.
fn present() -> String {
    let now = current_wallpaper();
    if !now.to_lowercase().contains("transcodedwallpaper") {
        return now;
    }
    let copy = shell::dir().join("fondo-original");
    fs::copy(&now, &copy).map_or(now, |_| copy.to_string_lossy().into_owned())
}

/// Las imágenes de una carpeta y de las que tiene dentro.
fn images(dir: &Path, deep: usize, out: &mut Vec<(std::time::SystemTime, String)>) {
    for e in fs::read_dir(dir).into_iter().flatten().flatten() {
        let (Ok(m), path) = (e.metadata(), e.path()) else { continue };
        let name = path.to_string_lossy().into_owned();
        if m.is_dir() {
            if deep > 0 && out.len() < 2000 {
                images(&path, deep - 1, out);
            }
        // Las que solo están en la nube se descargarían al leerlas.
        } else if m.file_attributes() & 0x40_1000 == 0 && find::picture(&name) {
            out.push((m.modified().unwrap_or(std::time::UNIX_EPOCH), name));
        }
    }
}

/// ponytail: las 160 más recientes; paginar si alguien necesita más.
fn gallery(page: usize, dir: &str) -> Vec<String> {
    let mut all = vec![];
    if page == WINDOWS {
        let web = Path::new(&std::env::var("SystemRoot").unwrap_or(r"C:\Windows".into())).join("Web");
        images(&web.join("Wallpaper"), 2, &mut all);
        images(&web.join("Screen"), 1, &mut all);
        all.sort_by(|a, b| a.1.cmp(&b.1));
    } else {
        images(Path::new(dir), 2, &mut all);
        all.sort_by_key(|a| std::cmp::Reverse(a.0));
    }
    all.truncate(160);
    all.into_iter().map(|a| a.1).collect()
}

/// La siguiente, para el cambio automático: de los colores o de la misma carpeta.
fn next(now: &str) -> Option<String> {
    let list: Vec<String> = if config::mesh(now).is_some() {
        config::MESHES.iter().map(|m| m.to_string()).collect()
    } else {
        let mut all = vec![];
        images(Path::new(now).parent()?, 0, &mut all);
        all.sort_by(|a, b| a.1.cmp(&b.1));
        all.into_iter().map(|a| a.1).collect()
    };
    after(&list, now)
}

fn after(list: &[String], now: &str) -> Option<String> {
    let i = list.iter().position(|p| p.eq_ignore_ascii_case(now)).map_or(0, |i| i + 1);
    list.get(i % list.len().max(1)).filter(|p| *p != now).cloned()
}

fn read(path: &str, max: (u32, u32), cover: bool) -> Option<Photo> {
    let s = media::picture(path, max, cover).ok()?;
    Some(Photo::new(&s.px, s.w, s.h, (0.0, 0.0), 1))
}

/// Sin ningún retoque no hace falta otra imagen.
fn plain(c: &Config) -> bool {
    c.wall_blur < 1.0 && c.wall_light == 1.0 && c.wall_color == 1.0 && c.wall_tint < 0.01
}

fn retouch(p: Photo, c: &Config, wide: f32) -> Photo {
    // El desenfoque se elige para una pantalla de 1920 de ancho.
    let p = if c.wall_blur < 1.0 { p } else { p.blurred(c.wall_blur * wide / 1920.0) };
    if c.wall_light == 1.0 && c.wall_color == 1.0 && c.wall_tint < 0.01 { p } else { p.graded(c.wall_light, c.wall_color, c.wall_tint, c.accent) }
}

/// Prepara la imagen y se la da a Windows. ponytail: del tamaño del monitor
/// principal; en otro más grande Windows la estira.
fn put(c: &Config, (w, h): (i32, i32)) {
    let mesh = config::mesh(&c.wall);
    let path = if mesh.is_none() && plain(c) {
        c.wall.clone()
    } else {
        let photo = match mesh {
            Some(m) => Some(Photo::mesh(&m, w, h)),
            None => match &*c.wall_fit {
                "rellenar" => read(&c.wall, (w as u32, h as u32), true),
                "ajustar" => read(&c.wall, (w as u32, h as u32), false),
                _ => read(&c.wall, (4096, 4096), false),
            },
        };
        // La borraron o no se puede leer: queda el fondo que había.
        let Some(photo) = photo else { return };
        let _ = fs::create_dir_all(shell::dir());
        if fs::write(file(), retouch(photo, c, w as f32).bmp()).is_err() {
            return;
        }
        file()
    };
    let (style, tile) = match &*c.wall_fit {
        "ajustar" => ("6", "0"),
        "centrar" => ("0", "0"),
        "mosaico" => ("0", "1"),
        _ => ("10", "0"),
    };
    shell::set_text(w!("Control Panel\\Desktop"), w!("WallpaperStyle"), style);
    shell::set_text(w!("Control Panel\\Desktop"), w!("TileWallpaper"), tile);
    set_wallpaper(&path);
}

static TURN: AtomicU32 = AtomicU32::new(0);
static BUSY: Mutex<()> = Mutex::new(());

impl App {
    /// Pone el fondo elegido con sus retoques, en otro hilo.
    pub fn put_wall(&mut self) {
        if self.cfg.wall.is_empty() {
            self.cfg.wall = present();
            self.save_config();
        }
        let (c, s) = (self.cfg.clone(), Self::screen());
        let turn = TURN.fetch_add(1, Relaxed) + 1;
        std::thread::spawn(move || {
            let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
            let _one = BUSY.lock();
            // Si ya se pidió otro, este sobra.
            if TURN.load(Relaxed) == turn {
                let _ = fs::write(mark(), "");
                put(&c, (s.right - s.left, s.bottom - s.top));
            }
        });
    }

    /// Cambia solo cuando pasó el tiempo elegido. En un juego, espera.
    pub fn turn_wall(&mut self) {
        let every = self.cfg.wall_every as u64 * 60;
        if every == 0 || self.game.is_some() || fs::metadata(mark()).and_then(|m| m.modified()).is_ok_and(|t| t.elapsed().map_or(0, |e| e.as_secs()) < every) {
            return;
        }
        let _ = fs::write(mark(), "");
        let now = if self.cfg.wall.is_empty() { present() } else { self.cfg.wall.clone() };
        if let Some(n) = next(&now) {
            self.cfg.wall = n;
            self.save_config();
            self.put_wall();
        }
    }

    /// Deja lista la vista previa y la galería de esa página.
    pub fn stock_wall(&mut self, s: &mut Settings) {
        if s.wall.is_none() {
            // Si lo cambiaron desde Windows, se empieza desde ese y sin retoques.
            let now = current_wallpaper();
            let ours = now.eq_ignore_ascii_case(&file()) || now.eq_ignore_ascii_case(&self.cfg.wall);
            if !ours && !self.cfg.wall.is_empty() && BUSY.try_lock().is_ok() {
                let d = Config::default();
                self.cfg.wall = present();
                (self.cfg.wall_blur, self.cfg.wall_light, self.cfg.wall_color, self.cfg.wall_tint) = (d.wall_blur, d.wall_light, d.wall_color, d.wall_tint);
                self.save_config();
            }
            s.wall = Some(Wall { of: "?".into(), small: Photo::plain(self.background()), size: (1, 1), fresh: Default::default(), listed: (0, String::new()), thumbs: Default::default(), stop: Default::default() });
        }
        let Some(w) = &mut s.wall else { return };
        let of = if self.cfg.wall.is_empty() { current_wallpaper() } else { self.cfg.wall.clone() };
        if w.of != of {
            let scr = Self::screen();
            let (sw, sh) = (scr.right - scr.left, scr.bottom - scr.top);
            let n = (PREVIEW.0 * s.s) as i32;
            w.size = (sw, sh);
            match config::mesh(&of) {
                Some(m) => w.small = Photo::mesh(&m, n, n * sh / sw),
                None => {
                    // Mientras se lee, la que Windows ya tiene en pantalla.
                    w.small = shell::wallpaper(scr, 4).unwrap_or_else(|| Photo::plain(self.background()));
                    let (out, of, to) = (w.fresh.clone(), of.clone(), s.hwnd.0 as isize);
                    std::thread::spawn(move || {
                        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
                        if let (Some(p), Some(size), Ok(mut o)) = (read(&of, (n as u32, n as u32), false), media::size(&of), out.lock()) {
                            *o = Some((of, p, size));
                        }
                        let _ = unsafe { PostMessageW(Some(HWND(to as *mut _)), WM_QUICK, WPARAM(0), LPARAM(0)) };
                    });
                }
            }
            w.of = of;
        }
        let fresh = w.fresh.lock().ok().and_then(|mut f| f.take());
        if let Some((_, p, size)) = fresh.filter(|f| f.0 == w.of) {
            (w.small, w.size) = (p, size);
        }
        let page = s.page.unwrap_or(0);
        let dir = if self.cfg.wall_dir.is_empty() { find::folder(3).map_or(String::new(), |p| p.to_string_lossy().into_owned()) } else { self.cfg.wall_dir.clone() };
        if (page == WINDOWS || page == MINE) && w.listed != (page, dir.clone()) {
            w.stop.store(true, Relaxed);
            (w.listed, w.thumbs, w.stop) = ((page, dir.clone()), Default::default(), Default::default());
            let (out, stop, to, k) = (w.thumbs.clone(), w.stop.clone(), s.hwnd.0 as isize, s.s);
            std::thread::spawn(move || {
                let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
                let tell = || _ = unsafe { PostMessageW(Some(HWND(to as *mut _)), WM_QUICK, WPARAM(0), LPARAM(0)) };
                let list = gallery(page, &dir);
                if let Ok(mut o) = out.lock() {
                    *o = list.iter().map(|p| (p.clone(), None)).collect();
                }
                tell();
                let size = ((CELL.0 * k) as u32, (CELL.1 * k) as u32);
                let mut bad = vec![];
                for (i, p) in list.iter().enumerate() {
                    if stop.load(Relaxed) {
                        return;
                    }
                    let img = read(p, size, true);
                    if img.is_none() {
                        bad.push(p.clone());
                    } else if let Ok(mut o) = out.lock() {
                        o[i].1 = img;
                    }
                    if i % 4 == 3 {
                        tell();
                    }
                }
                // Las que no se pueden leer no se ofrecen.
                if let Ok(mut o) = out.lock() {
                    o.retain(|(p, _)| !bad.contains(p));
                }
                tell();
            });
        }
    }

    pub fn run_wall(&mut self, act: Do, owner: Option<HWND>) {
        let pick = match act {
            Do::Wallpaper => shell::pick_file(owner, shell::Pick::Photo),
            Do::Wall(v) => Some(v),
            Do::WallColor => shell::pick_color(owner, config::color(&self.cfg.wall).unwrap_or(self.cfg.accent)).map(|c| format!("#{c:06x}")),
            Do::WallDir => {
                if let Some(d) = shell::pick_file(owner, shell::Pick::Folder) {
                    self.act(Act::Set("fondo_carpeta", d));
                }
                None
            }
            _ => {
                let d = Config::default();
                (self.cfg.wall_blur, self.cfg.wall_light, self.cfg.wall_color, self.cfg.wall_tint) = (d.wall_blur, d.wall_light, d.wall_color, d.wall_tint);
                self.save_config();
                return self.put_wall();
            }
        };
        if let Some(v) = pick {
            self.act(Act::Set("fondo", v));
        }
    }
}

/// Filas que hay para desplazarse.
pub fn rows(s: &Settings) -> usize {
    let n = match (s.page.unwrap_or(0), &s.wall) {
        (WINDOWS | MINE, Some(w)) => w.thumbs.lock().map_or(0, |t| t.len()),
        (EDIT, _) => 0,
        _ => config::MESHES.len(),
    };
    n.div_ceil(COLS)
}

impl Ui<'_> {
    pub fn wallpapers(&mut self, page: usize, first: usize, w: &Wall, scr: (i32, i32)) {
        self.title(tr("Fondo de pantalla", "Wallpaper"));
        let edited = !plain(self.cfg);
        self.sheet(PREVIEW.1 + 16.0);
        let (x, y) = (SIDE + 32.0, self.y + 8.0);
        self.mockup(w, self.px(x, y, PREVIEW.0, PREVIEW.1), scr.0 as f32);
        let x = x + PREVIEW.0 + 20.0;
        let name = if config::mesh(&w.of).is_some() { tr("Colores de Dockito", "Dockito colors").into() } else { Path::new(&w.of).file_stem().map_or(String::new(), |n| n.to_string_lossy().into_owned()) };
        let name = if name.contains("fondo-original") { tr("Imagen actual", "Current picture").into() } else { name };
        self.fit(&name, x, y + 22.0, 0.0, 15.0, 600, self.fg, 180.0);
        let hint = if edited { tr("Con retoques", "Edited") } else { tr("Sin retoques", "Not edited") };
        self.text(hint, x, y + 42.0, 0.0, 12.0, 400, self.dim());
        self.button(tr("Elegir foto…", "Choose Photo…"), x, y + 84.0, 180.0, self.fg, Do::Wallpaper);
        if edited {
            self.button(tr("Quitar retoques", "Remove Edits"), x, y + 120.0, 180.0, self.fg, Do::WallPlain);
        }
        self.y += PREVIEW.1 + 16.0 + 26.0;

        let extra = match page {
            0 => Some((tr("Otro color…", "Other Color…"), Do::WallColor)),
            MINE => Some((tr("Carpeta…", "Folder…"), Do::WallDir)),
            _ => None,
        };
        let (cy, tw) = (self.y, 96.0);
        self.fill(SIDE + 24.0, cy - 14.0, 4.0 * tw, 28.0, 14.0, self.fg, 0.1);
        for (i, t) in [tr("Colores", "Colors"), "Windows", tr("Mis fotos", "My Photos"), tr("Retoques", "Edit")].into_iter().enumerate() {
            let x = SIDE + 24.0 + i as f32 * tw;
            self.zone(x, cy - 14.0, tw, 28.0, Do::Guide(Some(i)));
            if i == page {
                self.fill(x + 2.0, cy - 12.0, tw - 4.0, 24.0, 12.0, accent(), 1.0);
            }
            self.text(t, x + tw / 2.0, cy, 0.5, 12.5, 400, if i == page { 0xffffff } else { self.fg });
        }
        if let Some((t, act)) = extra {
            self.button(t, W - 24.0 - 112.0, cy, 112.0, self.fg, act);
        }
        self.y += 26.0;
        match page {
            EDIT => self.edits(),
            0 => {
                let (tw, th) = ((CELL.0 * self.s) as i32, (CELL.1 * self.s) as i32);
                for (i, m) in config::MESHES.iter().enumerate().skip(first * COLS).take(ROWS * COLS) {
                    // Un quinto del tamaño basta: son manchas suaves.
                    let p = config::mesh(m).map(|c| Photo::mesh(&c, tw / 3, th / 3));
                    self.thumb(i - first * COLS, m, p.as_ref());
                }
                self.gallery_bar(first, config::MESHES.len());
            }
            _ => {
                let Ok(list) = w.thumbs.lock() else { return };
                for (i, (p, img)) in list.iter().enumerate().skip(first * COLS).take(ROWS * COLS) {
                    self.thumb(i - first * COLS, p, img.as_ref());
                }
                if list.is_empty() {
                    let t = if page == MINE { tr("No hay imágenes en esa carpeta. Elige otra arriba.", "There are no pictures in that folder. Choose another above.") } else { tr("Buscando imágenes…", "Looking for pictures…") };
                    self.text(t, (SIDE + W) / 2.0, self.y + 120.0, 0.5, 13.0, 400, self.dim());
                }
                self.gallery_bar(first, list.len());
            }
        }
    }

    fn gallery_bar(&mut self, first: usize, n: usize) {
        let (all, h) = (n.div_ceil(COLS), ROWS as f32 * STEP - 8.0);
        if all > ROWS {
            self.fill(W - 16.0, self.y + h * first as f32 / all as f32, 4.0, h * ROWS as f32 / all as f32, 2.0, self.fg, 0.35);
        }
    }

    fn thumb(&mut self, i: usize, value: &str, img: Option<&Photo>) {
        let (x, y) = (SIDE + 24.0 + (i % COLS) as f32 * (CELL.0 + 10.0), self.y + (i / COLS) as f32 * STEP);
        let hot = self.zone(x, y, CELL.0, CELL.1, Do::Wall(value.into()));
        match img {
            Some(p) => self.c.photo(self.px(x, y, CELL.0, CELL.1), p, 10.0 * self.s),
            None => self.fill(x, y, CELL.0, CELL.1, 10.0, self.fg, 0.1),
        }
        if self.cfg.wall.eq_ignore_ascii_case(value) {
            self.ring(x - 3.0, y - 3.0, CELL.0 + 6.0, CELL.1 + 6.0, 13.0, accent(), 1.0, 2.5);
        } else if hot {
            self.ring(x, y, CELL.0, CELL.1, 10.0, 0xffffff, 0.8, 2.0);
        }
    }

    fn edits(&mut self) {
        self.card(6);
        self.segments(tr("Ajuste", "Fit"), "fondo_ajuste", &[(tr("Rellenar", "Fill"), "rellenar"), (tr("Ajustar", "Fit"), "ajustar"), (tr("Centrar", "Center"), "centrar"), (tr("Mosaico", "Tile"), "mosaico")]);
        self.slider(tr("Desenfoque", "Blur"), "fondo_desenfoque", (0.0, 60.0, 1.0), |v| if v < 1.0 { tr("No", "Off").into() } else { format!("{v:.0} px") });
        self.slider(tr("Brillo", "Brightness"), "fondo_luz", (0.2, 1.4, 0.05), percent);
        self.slider("Color", "fondo_color", (0.0, 2.0, 0.05), percent);
        self.slider(tr("Teñir con el acento", "Tint with accent"), "fondo_tinte", (0.0, 1.0, 0.05), percent);
        self.segments(tr("Cambiar solo cada", "Change every"), "fondo_cada", &[(tr("Nunca", "Never"), "0"), ("30 min", "30"), (tr("1 hora", "1 hour"), "60"), (tr("1 día", "1 day"), "1440")]);
    }

    /// Cómo va a quedar, con la barra y el dock en pequeño.
    fn mockup(&mut self, w: &Wall, r: Rect, wide: f32) {
        let p = retouch(w.small.fit(rect_of(&w.small)), self.cfg, w.small.wide());
        let k = r.w / wide;
        let (iw, ih) = (w.size.0 as f32 * k, w.size.1 as f32 * k);
        let round = 10.0 * self.s;
        let part = |x: f32, y: f32, w: f32, h: f32| {
            let (x1, y1) = ((x + w).min(r.x + r.w), (y + h).min(r.y + r.h));
            let (x0, y0) = (x.max(r.x), y.max(r.y));
            Rect { x: x0, y: y0, w: x1 - x0, h: y1 - y0 }
        };
        self.c.rrect(r, round, 0x000000, 1.0, 0.0);
        match &*self.cfg.wall_fit {
            "ajustar" if config::mesh(&w.of).is_none() => {
                let k = (r.w / iw).min(r.h / ih);
                let to = Rect { x: r.x + (r.w - iw * k) / 2.0, y: r.y + (r.h - ih * k) / 2.0, w: iw * k, h: ih * k };
                self.c.photo(to, &p, if to.w + 1.0 > r.w && to.h + 1.0 > r.h { round } else { 0.0 });
            }
            "centrar" => {
                let full = Rect { x: r.x + (r.w - iw) / 2.0, y: r.y + (r.h - ih) / 2.0, w: iw, h: ih };
                let to = part(full.x, full.y, iw, ih);
                self.c.placed(to, &p.fit(full), if to.w + 1.0 > r.w && to.h + 1.0 > r.h { round } else { 0.0 });
            }
            "mosaico" => {
                let (iw, ih) = (iw.max(12.0), ih.max(12.0));
                for (i, j) in (0..(r.h / ih).ceil() as i32).flat_map(|j| (0..(r.w / iw).ceil() as i32).map(move |i| (i, j))) {
                    let full = Rect { x: r.x + i as f32 * iw, y: r.y + j as f32 * ih, w: iw, h: ih };
                    self.c.placed(part(full.x, full.y, iw, ih), &p.fit(full), if iw + 1.0 > r.w && ih + 1.0 > r.h { round } else { 0.0 });
                }
            }
            _ => self.c.photo(r, &p, round),
        }
        let s = self.s;
        let at = |x: f32, y: f32, w: f32, h: f32| Rect { x: r.x + x * s, y: r.y + y * s, w: w * s, h: h * s };
        let tint = self.cfg.color.unwrap_or(if self.fg > 0x808080 { 0x26262a } else { 0xf4f4f6 });
        let (dw, dh) = (96.0, 16.0);
        self.c.rrect(at((PREVIEW.0 - dw) / 2.0, PREVIEW.1 - dh - 5.0, dw, dh), 5.0 * s, tint, 0.55, 0.0);
        for i in 0..6 {
            let c = [0x0a84ff, 0x30b158, 0xff9f0a, 0xff453a, 0xbf5af2, 0x8e8e93][i];
            self.c.rrect(at((PREVIEW.0 - dw) / 2.0 + 5.0 + i as f32 * 15.0, PREVIEW.1 - dh - 2.0, 10.0, 10.0), 3.0 * s, c, 1.0, 0.0);
        }
        self.c.rrect(r, round, 0xffffff, 0.25, s);
    }
}

fn rect_of(p: &Photo) -> Rect {
    Rect { x: 0.0, y: 0.0, w: p.wide(), h: p.tall() }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_next_one() {
        let l = ["a", "b", "c"].map(String::from);
        assert_eq!(super::after(&l, "B").as_deref(), Some("c"));
        assert_eq!(super::after(&l, "c").as_deref(), Some("a"));
        assert_eq!(super::after(&l, "borrada").as_deref(), Some("a"));
        assert_eq!(super::after(&l[..1], "a"), None);
        assert_eq!(super::after(&[], "a"), None);
    }
}
