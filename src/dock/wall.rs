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
const LIVE: usize = 1;
const WINDOWS: usize = 2;
const MINE: usize = 3;
const EDIT: usize = 4;
/// La letra de la canción como fondo.
const WORDS: usize = 5;
/// Retoques de una foto animada, y cuántos caben a la vez.
const EDITS: usize = 10;
const SHOWN: usize = 6;

type Thumbs = Arc<Mutex<Vec<(String, Option<Photo>)>>>;

type Scenes = Arc<Mutex<Vec<(Photo, Photo)>>>;

/// Pide cuadros de las escenas a otro proceso. ponytail: si la tarjeta no contesta en 20 s, se queda sin ellos.
fn shots(dir: &Path, (w, h): (i32, i32), which: Option<&str>) -> bool {
    let _ = fs::create_dir_all(dir);
    let Ok(exe) = std::env::current_exe() else { return false };
    let Ok(mut c) = std::process::Command::new(exe).arg("--escenas").arg(dir).args([w.to_string(), h.to_string()]).args(which).spawn() else { return false };
    for _ in 0..200 {
        if let Ok(Some(_)) = c.try_wait() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    let _ = c.kill().and_then(|_| c.wait());
    false
}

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
    /// Un cuadro de cada escena, grande y a la medida de la galería.
    scenes: Scenes,
    /// Uno de cada estilo de la letra, y para qué monitor se elige.
    looks: Thumbs,
    screen: usize,
    stop: Arc<AtomicBool>,
}

impl Drop for Wall {
    fn drop(&mut self) {
        self.stop.store(true, Relaxed);
    }
}

/// El proceso que mueve el fondo. Al soltarlo se cierra.
#[derive(Default)]
pub struct Live {
    child: Option<std::process::Child>,
    /// Con qué se abrió, cuándo, y cuántas veces seguidas se cayó.
    of: String,
    since: Option<Instant>,
    falls: u32,
    /// El video que Windows no supo leer.
    pub bad: String,
}

impl Live {
    /// Si se abrió para otra cosa, la cierra. Y mira si se cerró sola: con qué código.
    fn turn(&mut self, want: String) -> Option<i32> {
        if self.of != want {
            self.stop();
            (self.falls, self.since, self.of) = (0, None, want);
            self.bad.clear();
        }
        let end = self.child.as_mut()?.try_wait().ok()??;
        self.child = None;
        // Se va solo si cambia la pantalla; si no aguanta ni diez segundos, algo anda mal.
        self.falls = if self.since.is_some_and(|s| s.elapsed().as_secs() < 10) { self.falls + 1 } else { 0 };
        end.code()
    }

    /// Lo abre si hace falta, con ese papel.
    fn start(&mut self, role: &str, dock: HWND) {
        if self.child.is_some() || self.of.is_empty() || self.falls > 3 || !self.bad.is_empty() {
            return;
        }
        let Ok(exe) = std::env::current_exe() else { return };
        self.child = std::process::Command::new(exe).args([role, &(dock.0 as isize).to_string()]).spawn().ok();
        self.since = Some(Instant::now());
    }

    fn stop(&mut self) {
        if let Some(mut c) = self.child.take() {
            let _ = c.kill();
            let _ = c.wait();
        }
    }
}

impl Drop for Live {
    fn drop(&mut self) {
        self.stop();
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
pub fn present() -> String {
    let now = current_wallpaper();
    if !now.to_lowercase().contains("transcodedwallpaper") {
        return now;
    }
    let copy = shell::dir().join("fondo-original");
    fs::copy(&now, &copy).map_or(now, |_| copy.to_string_lossy().into_owned())
}

/// Las que Windows sabe reproducir sin instalar nada, y otras que a veces también.
fn film(path: &str) -> bool {
    path.rsplit('.').next().is_some_and(|e| ["mp4", "m4v", "mov", "wmv", "avi", "mkv", "webm"].contains(&&*e.to_lowercase()))
}

/// Las imágenes (o los videos) de una carpeta y de las que tiene dentro.
fn images(dir: &Path, deep: usize, kind: fn(&str) -> bool, out: &mut Vec<(std::time::SystemTime, String)>) {
    for e in fs::read_dir(dir).into_iter().flatten().flatten() {
        let (Ok(m), path) = (e.metadata(), e.path()) else { continue };
        let name = path.to_string_lossy().into_owned();
        if m.is_dir() {
            if deep > 0 && out.len() < 2000 {
                images(&path, deep - 1, kind, out);
            }
        // Las que solo están en la nube se descargarían al leerlas.
        } else if m.file_attributes() & 0x40_1000 == 0 && kind(&name) {
            out.push((m.modified().unwrap_or(std::time::UNIX_EPOCH), name));
        }
    }
}

/// ponytail: las 160 más recientes; paginar si alguien necesita más.
fn gallery(page: usize, dir: &str) -> Vec<String> {
    let mut all = vec![];
    if page == WINDOWS {
        let web = Path::new(&std::env::var("SystemRoot").unwrap_or(r"C:\Windows".into())).join("Web");
        images(&web.join("Wallpaper"), 2, find::picture, &mut all);
        images(&web.join("Screen"), 1, find::picture, &mut all);
        all.sort_by(|a, b| a.1.cmp(&b.1));
    } else {
        if page == LIVE && let Some(films) = find::folder(5) {
            images(&films, 1, film, &mut all);
        }
        images(Path::new(dir), 2, if page == LIVE { film } else { find::picture }, &mut all);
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
        images(Path::new(now).parent()?, 0, find::picture, &mut all);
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

/// La foto que se anima, ya con sus retoques. Con "ajustar" se ve entera, y lo que
/// sobra se llena con ella misma desenfocada: una vertical no queda recortada.
pub fn photo(c: &Config, w: i32, h: i32) -> Option<Photo> {
    let size = (w as u32, h as u32);
    let p = if c.wall_fit == "ajustar" {
        let back = read(&c.wall, (size.0 / 2, size.1 / 2), true)?.blurred(w as f32 / 40.0).graded(0.7, 1.0, 0.0, 0);
        read(&c.wall, size, false)?.framed(&back, w, h)
    } else {
        read(&c.wall, size, true)?
    };
    Some(retouch(p, c, w as f32))
}

/// El fondo en pequeño, sea foto o dibujado.
pub fn sample(c: &Config, w: i32, h: i32) -> Option<Photo> {
    config::mesh(&c.wall).map(|m| Photo::mesh(&m, w, h)).or_else(|| photo(c, w, h))
}

/// Si el fondo es una foto que se puede animar.
fn still_photo(c: &Config) -> bool {
    (c.live.is_empty() || config::motion(&c.live).is_some()) && config::mesh(&c.wall).is_none()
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
    // La quieta debe ser igual a la animada: es la que se ve en un juego y al arrancar.
    let moving = mesh.is_none() && config::motion(&c.live).is_some();
    let path = if mesh.is_none() && plain(c) && !(moving && c.wall_fit == "ajustar") {
        c.wall.clone()
    } else if moving {
        let Some(photo) = photo(c, w, h) else { return };
        let _ = fs::create_dir_all(shell::dir());
        if fs::write(file(), photo.bmp()).is_err() {
            return;
        }
        file()
    } else {
        let photo = match mesh {
            // La quieta de una escena es un cuadro suyo.
            Some(m) => {
                let dir = shell::dir().join("escena");
                let i = config::LIVE.iter().position(|l| l.2 == c.live);
                i.filter(|_| shots(&dir, (w, h), Some(&c.live))).and_then(|i| read(&dir.join(format!("{i}.bmp")).to_string_lossy(), (w as u32, h as u32), true)).or_else(|| Some(Photo::mesh(&m, w, h)))
            }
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
        _ if moving => ("10", "0"),
        "ajustar" => ("6", "0"),
        "centrar" => ("0", "0"),
        "mosaico" => ("0", "1"),
        _ => ("10", "0"),
    };
    shell::set_text(w!("Control Panel\\Desktop"), w!("WallpaperStyle"), style);
    shell::set_text(w!("Control Panel\\Desktop"), w!("TileWallpaper"), tile);
    set_wallpaper(&path);
}

/// El fondo que tenía Windows, también si iba pasando fotos o era otro en cada monitor.
/// ponytail: el de «Contenido destacado» vuelve como la foto de ese día; Windows no deja encenderlo desde fuera.
pub struct Old {
    path: String,
    how: [String; 2],
    each: Vec<(HSTRING, HSTRING)>,
    show: Option<IShellItemArray>,
}

const HOW: [PCWSTR; 2] = [w!("WallpaperStyle"), w!("TileWallpaper")];

fn desk() -> Option<IDesktopWallpaper> {
    unsafe { CoCreateInstance(&DesktopWallpaper, None, CLSCTX_ALL) }.ok()
}

pub fn old() -> Old {
    let (mut each, mut show) = (vec![], None);
    let path = present();
    if let Some(d) = desk().filter(|_| !path.eq_ignore_ascii_case(&file())) {
        unsafe {
            show = d.GetStatus().ok().filter(|s| s.contains(DSS_SLIDESHOW)).and_then(|_| d.GetSlideshow().ok());
            for i in 0..d.GetMonitorDevicePathCount().unwrap_or(0) {
                let Ok(id) = d.GetMonitorDevicePathAt(i) else { continue };
                if let Ok(p) = d.GetWallpaper(PCWSTR(id.0)) {
                    each.push((HSTRING::from_wide(id.as_wide()), HSTRING::from_wide(p.as_wide())));
                    CoTaskMemFree(Some(p.0 as *const _));
                }
                CoTaskMemFree(Some(id.0 as *const _));
            }
        }
        // El mismo en todos: basta con uno.
        if each.iter().all(|e| e.1 == each[0].1) {
            each.clear();
        }
    }
    Old { path, how: HOW.map(|n| crate::space::text(windows::Win32::System::Registry::HKEY_CURRENT_USER, w!("Control Panel\\Desktop"), n)), each, show }
}

impl Old {
    /// Lo devuelve. `false` si era el de Dockito: ese se vuelve a hacer con `put_wall`.
    pub fn back(&self) -> bool {
        TURN.fetch_add(1, Relaxed);
        let _one = BUSY.lock();
        if self.path.eq_ignore_ascii_case(&file()) {
            return false;
        }
        for (n, v) in HOW.into_iter().zip(&self.how).filter(|p| !p.1.is_empty()) {
            shell::set_text(w!("Control Panel\\Desktop"), n, v);
        }
        set_wallpaper(&self.path);
        if let Some(d) = desk() {
            for (id, p) in &self.each {
                let _ = unsafe { d.SetWallpaper(id, p) };
            }
            if let Some(s) = &self.show {
                let _ = unsafe { d.SetSlideshow(s) };
            }
        }
        true
    }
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

    /// Abre, cambia o cierra el fondo en movimiento. En un juego no hay: su memoria
    /// y la tarjeta gráfica son para él.
    pub fn keep_live(&mut self) {
        self.booster.keep(self.cfg.boost && self.game.is_none());
        let c = &self.cfg;
        let mut want = if c.live.is_empty() || self.game.is_some() { String::new() } else { format!("{}|{}|{}|{}", c.live, c.live_speed, c.live_fps, c.live_battery) };
        if !want.is_empty() && config::motion(&c.live).is_some() {
            want += &format!("|{}|{}|{}|{}|{}|{}|{}|{}", c.live_force, c.wall, c.wall_fit, c.wall_blur, c.wall_light, c.wall_color, c.wall_tint, c.accent);
        }
        // Mientras se mueve un control, se espera a que lo suelten.
        let wait = self.sliding.is_some();
        if self.live.turn(want) == Some(crate::live::UNREADABLE) {
            self.live.bad = self.cfg.live.clone();
        }
        if !wait {
            self.live.start("--fondo", self.hwnd);
        }
        self.keep_words(wait);
    }

    /// Lo mismo con la letra de la canción. Solo nace cuando suena una; quedarse quieta con la pausa e irse al rato es cosa suya.
    fn keep_words(&mut self, wait: bool) {
        let c = &self.cfg;
        let on = c.words_wall && self.game.is_none() && !(c.live_battery && crate::live::unplugged());
        let want = if on { [&c.words_looks, &c.words_back, &c.live, &c.wall, &c.wall_fit].map(String::as_str).join("|") + &format!("|{}|{}|{}|{}|{}|{}", c.live_speed, c.live_fps, c.wall_blur, c.wall_light, c.wall_color, c.wall_tint) } else { String::new() };
        if self.words.turn(want) == Some(crate::live::UNREADABLE) {
            self.words.bad = "letras".into();
        }
        // Sin duración (radios, directos) no hay con qué seguirla.
        let sings = || self.song_now().is_some_and(|s| s.playing && s.length > 0.0 && !s.artist.is_empty());
        if !wait && self.words.child.is_none() && !self.words.of.is_empty() && sings() {
            self.words.start("--letras", self.hwnd);
        }
    }

    /// El quieto combina con el que se mueve: es lo que se ve en el cristal de los
    /// paneles, en un juego y mientras arranca.
    fn put_live(&mut self, v: String) {
        let d = Config::default();
        self.cfg.wall = match config::live(&v) {
            Some(_) => v.split_once(' ').map_or(String::new(), |p| p.1.into()),
            None => {
                // Con el nombre del video: así se nota que es otra imagen.
                let to = shell::dir().join("fondo-video").join(Path::new(&v).file_stem().unwrap_or_default()).with_extension("bmp");
                let _ = fs::remove_dir_all(shell::dir().join("fondo-video"));
                let _ = fs::create_dir_all(shell::dir().join("fondo-video"));
                match shell::still(&v, 1920, 1080).map(|p| fs::write(&to, p.bmp())) {
                    Some(Ok(())) => to.to_string_lossy().into_owned(),
                    _ => "#101012".into(),
                }
            }
        };
        (self.cfg.wall_blur, self.cfg.wall_light, self.cfg.wall_color, self.cfg.wall_tint, self.cfg.wall_fit) = (d.wall_blur, d.wall_light, d.wall_color, d.wall_tint, d.wall_fit);
        self.live.bad.clear();
        self.live.falls = 0;
        self.act(Act::Set("vivo", v));
        self.put_wall();
    }

    /// Anima la foto del fondo. Si no hay una, la pide.
    fn animate(&mut self, v: String, owner: Option<HWND>) {
        if self.cfg.wall.is_empty() {
            self.cfg.wall = present();
        }
        let ready = still_photo(&self.cfg) && !self.cfg.wall.is_empty();
        if !ready {
            let Some(p) = shell::pick_file(owner, shell::Pick::Photo) else { return };
            self.cfg.wall = p;
        }
        self.live.bad.clear();
        self.live.falls = 0;
        self.act(Act::Set("vivo", v));
        if !ready || self.cfg.wall_fit != "rellenar" {
            self.put_wall();
        }
        self.settings.iter_mut().for_each(|s| s.page = Some(LIVE));
    }

    /// Cambia solo cuando pasó el tiempo elegido. En un juego, espera.
    pub fn turn_wall(&mut self) {
        let every = self.cfg.wall_every as u64 * 60;
        if every == 0 || !still_photo(&self.cfg) && !self.cfg.live.is_empty() || self.game.is_some() || fs::metadata(mark()).and_then(|m| m.modified()).is_ok_and(|t| t.elapsed().map_or(0, |e| e.as_secs()) < every) {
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

    /// Si lo cambiaron desde Windows, se empieza desde ese y sin retoques.
    /// ponytail: el que Windows no dice de dónde salió se copia siempre al mismo archivo; dos modos con
    /// uno así compartirían el último.
    pub fn own_wall(&mut self) {
        if self.cfg.wall.is_empty() {
            return;
        }
        let now = current_wallpaper();
        let ours = now.eq_ignore_ascii_case(&file()) || now.eq_ignore_ascii_case(&self.cfg.wall);
        if !ours && BUSY.try_lock().is_ok() {
            let d = Config::default();
            self.cfg.wall = present();
            self.cfg.live.clear();
            (self.cfg.wall_blur, self.cfg.wall_light, self.cfg.wall_color, self.cfg.wall_tint) = (d.wall_blur, d.wall_light, d.wall_color, d.wall_tint);
            self.save_config();
        }
    }

    /// Deja lista la vista previa y la galería de esa página.
    pub fn stock_wall(&mut self, s: &mut Settings) {
        if s.wall.is_none() {
            self.own_wall();
            s.wall = Some(Wall { of: "?".into(), small: Photo::plain(self.background()), size: (1, 1), fresh: Default::default(), listed: (0, String::new()), thumbs: Default::default(), scenes: Default::default(), looks: Default::default(), screen: 0, stop: Default::default() });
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
                // Un color liso de Windows: no hay foto que leer.
                None if of.is_empty() => {}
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
        if page == WORDS && w.listed.0 != WORDS {
            w.listed = (WORDS, String::new());
            let (out, to, k) = (w.looks.clone(), s.hwnd.0 as isize, s.s);
            std::thread::spawn(move || {
                let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
                let (w, h) = ((CELL.0 * k) as i32 * 2, (CELL.1 * k) as i32 * 2);
                // Con el idioma, que va escrito en ellas.
                let dir = shell::dir().join(format!("letras-1-{w}-{}", lang::en() as u8));
                if !dir.join("3.bmp").exists() {
                    shots(&dir, (w, h), Some("letras"));
                }
                if let Ok(mut o) = out.lock() {
                    *o = (0..4).map(|i| (String::new(), fs::read(dir.join(format!("{i}.bmp"))).ok().and_then(|b| Photo::from_bmp(&b)))).collect();
                }
                let _ = unsafe { PostMessageW(Some(HWND(to as *mut _)), WM_QUICK, WPARAM(0), LPARAM(0)) };
            });
        }
        if [LIVE, WINDOWS, MINE].contains(&page) && w.listed != (page, dir.clone()) {
            w.stop.store(true, Relaxed);
            (w.listed, w.thumbs, w.stop) = ((page, dir.clone()), Default::default(), Default::default());
            let (out, stop, to, k) = (w.thumbs.clone(), w.stop.clone(), s.hwnd.0 as isize, s.s);
            let scenes = w.scenes.clone();
            std::thread::spawn(move || {
                let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
                let tell = || _ = unsafe { PostMessageW(Some(HWND(to as *mut _)), WM_QUICK, WPARAM(0), LPARAM(0)) };
                let list = gallery(page, &dir);
                if let Ok(mut o) = out.lock() {
                    *o = list.iter().map(|p| (p.clone(), None)).collect();
                }
                tell();
                let size = ((CELL.0 * k) as u32, (CELL.1 * k) as u32);
                if page == LIVE && scenes.lock().is_ok_and(|s| s.is_empty()) {
                    let (w, h) = (size.0 as i32 * 2, size.1 as i32 * 2);
                    // El número cambia si cambian los dibujos.
                    let dir = shell::dir().join(format!("escenas-1-{w}"));
                    let last = dir.join(format!("{}.bmp", config::LIVE.len() - 1));
                    if last.exists() || shots(&dir, (w, h), None) {
                        let all: Vec<_> = (0..config::LIVE.len()).map_while(|i| read(&dir.join(format!("{i}.bmp")).to_string_lossy(), (w as u32, h as u32), true)).map(|p| { let small = Photo::new(p.pixels(), p.wide() as i32, p.tall() as i32, (0.0, 0.0), 2); (p, small) }).collect();
                        if let (Ok(mut s), true) = (scenes.lock(), all.len() == config::LIVE.len()) {
                            *s = all;
                        }
                        tell();
                    }
                }
                let mut bad = vec![];
                for (i, p) in list.iter().enumerate() {
                    if stop.load(Relaxed) {
                        return;
                    }
                    let img = if page == LIVE { shell::still(p, size.0 as i32, size.1 as i32) } else { read(p, size, true) };
                    // Un video sin miniatura todavía se puede poner.
                    if img.is_none() && page != LIVE {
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
            Do::Screen(i) => {
                if let Some(w) = self.settings.as_mut().and_then(|s| { s.dirty = true; s.wall.as_mut() }) {
                    w.screen = i;
                }
                return;
            }
            Do::Wallpaper => shell::pick_file(owner, shell::Pick::Photo),
            Do::Live(v) if config::motion(&v).is_some() => return self.animate(v, owner),
            Do::Live(v) if v.is_empty() => {
                self.act(Act::Set("vivo", v));
                if self.cfg.wall_fit != "rellenar" {
                    self.put_wall();
                }
                return;
            }
            Do::Live(v) => return self.put_live(v),
            Do::LiveVideo => {
                if let Some(v) = shell::pick_file(owner, shell::Pick::Video) {
                    self.put_live(v);
                }
                return;
            }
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
            // Quien animó su foto quiere que la siguiente también se mueva.
            if config::motion(&self.cfg.live).is_none() || config::mesh(&v).is_some() {
                self.cfg.live.clear();
            }
            self.live.bad.clear();
            self.live.falls = 0;
            self.act(Act::Set("fondo", v));
        }
    }
}

/// Filas que hay para desplazarse.
pub fn rows(s: &Settings, c: &Config) -> usize {
    let n = match (s.page.unwrap_or(0), &s.wall) {
        (WINDOWS | MINE, Some(w)) => w.thumbs.lock().map_or(0, |t| t.len()),
        (LIVE, Some(w)) => (if still_photo(c) { config::MOTIONS.len() } else { 0 }) + config::LIVE.len() + w.thumbs.lock().map_or(0, |t| t.len()),
        (EDIT, _) if config::motion(&c.live).is_some() => return EDITS - SHOWN + ROWS,
        (EDIT | WORDS, _) => 0,
        _ => config::MESHES.len(),
    };
    n.div_ceil(COLS)
}

impl Ui<'_> {
    pub fn wallpapers(&mut self, page: usize, first: usize, w: &Wall, scr: (i32, i32), bad: bool) {
        self.title(tr("Fondo de pantalla", "Wallpaper"));
        let edited = !plain(self.cfg);
        self.sheet(PREVIEW.1 + 16.0);
        let (x, y) = (SIDE + 32.0, self.y + 8.0);
        self.mockup(w, self.px(x, y, PREVIEW.0, PREVIEW.1), scr.0 as f32);
        let x = x + PREVIEW.0 + 20.0;
        let name = if config::mesh(&w.of).is_some() { tr("Colores de Dockito", "Dockito colors").into() } else { Path::new(&w.of).file_stem().map_or(String::new(), |n| n.to_string_lossy().into_owned()) };
        let name = if name.contains("fondo-original") { tr("Imagen actual", "Current picture").into() } else { name };
        let live = self.cfg.live.clone();
        let motion = config::MOTIONS.iter().find(|m| m.2 == live);
        let name = match config::LIVE.iter().find(|l| l.2 == live) {
            _ if motion.is_some() => name,
            Some(l) => tr(l.0, l.1).into(),
            None if !live.is_empty() => Path::new(&live).file_stem().map_or(String::new(), |n| n.to_string_lossy().into_owned()),
            None => name,
        };
        self.fit(&name, x, y + 22.0, 0.0, 15.0, 600, self.fg, 180.0);
        let hint = if edited { tr("Con retoques", "Edited") } else { tr("Sin retoques", "Not edited") };
        let (hint, color) = match () {
            _ if bad && motion.is_some() => (tr("No se puede leer esa foto", "That photo cannot be read"), self.fg),
            _ if bad => (tr("Windows no puede leer ese video", "Windows cannot play that video"), self.fg),
            _ if let Some(m) = motion => (&*format!("{}: {}", tr("Animada", "Animated"), tr(m.0, m.1)), self.dim()),
            _ if !live.is_empty() && self.cfg.live_battery && crate::live::unplugged() => (tr("Quieto: sin cargador", "Still: not plugged in"), self.dim()),
            _ if !live.is_empty() => (tr("En movimiento", "Live"), self.dim()),
            _ => (hint, self.dim()),
        };
        self.fit(hint, x, y + 42.0, 0.0, 12.0, 400, color, 180.0);
        self.button(tr("Elegir foto…", "Choose Photo…"), x, y + 74.0, 180.0, self.fg, Do::Wallpaper);
        let (t, to) = match () {
            _ if motion.is_some() => (tr("Dejarla quieta", "Stop Animating"), ""),
            _ if still_photo(self.cfg) => (tr("Animar esta foto", "Animate This Photo"), config::MOTIONS[0].2),
            _ => (tr("Animar una foto…", "Animate a Photo…"), config::MOTIONS[0].2),
        };
        self.button(t, x, y + 109.0, 180.0, self.fg, Do::Live(to.into()));
        if edited {
            self.button(tr("Quitar retoques", "Remove Edits"), x, y + 144.0, 180.0, self.fg, Do::WallPlain);
        }
        self.y += PREVIEW.1 + 16.0 + 26.0;

        let extra = match page {
            0 => Some((tr("Otro color…", "Other Color…"), Do::WallColor)),
            LIVE => Some((tr("Video…", "Video…"), Do::LiveVideo)),
            MINE => Some((tr("Carpeta…", "Folder…"), Do::WallDir)),
            _ => None,
        };
        let (cy, tw) = (self.y, 65.0);
        self.fill(SIDE + 24.0, cy - 14.0, 6.0 * tw, 28.0, 14.0, self.fg, 0.1);
        for (i, t) in [tr("Colores", "Colors"), tr("Animados", "Live"), "Windows", tr("Mías", "Mine"), tr("Retoques", "Edit"), tr("Letras", "Lyrics")].into_iter().enumerate() {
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
            EDIT if motion.is_some() => {
                let top = self.y;
                self.card(SHOWN);
                for i in (first..EDITS).take(SHOWN) {
                    match i {
                        0 => self.slider(tr("Cuánto se mueve", "Amount of motion"), "vivo_fuerza", (0.25, 2.0, 0.05), percent),
                        1 => self.slider(tr("Velocidad", "Speed"), "vivo_velocidad", (0.25, 2.0, 0.05), percent),
                        2 => self.segments(tr("La foto", "The photo"), "fondo_ajuste", &[(tr("Llena", "Fills"), "rellenar"), (tr("Entera", "Whole"), "ajustar")]),
                        3 => self.segments(tr("Fluidez", "Smoothness"), "vivo_cuadros", &[(tr("Ahorra", "Saver"), "15"), ("30 fps", "30"), ("60 fps", "60")]),
                        4 => self.flag(tr("Quieta con batería", "Still on battery"), tr("Vuelve a moverse al conectar el cargador.", "It moves again when you plug in the charger."), "vivo_bateria"),
                        _ => self.touch(i - 5),
                    }
                }
                self.fill(W - 16.0, top + SHOWN as f32 * ROW * first as f32 / EDITS as f32, 4.0, SHOWN as f32 * ROW * SHOWN as f32 / EDITS as f32, 2.0, self.fg, 0.35);
            }
            EDIT if !live.is_empty() => {
                self.card(3);
                self.slider(tr("Velocidad", "Speed"), "vivo_velocidad", (0.25, 2.0, 0.05), percent);
                self.segments(tr("Fluidez", "Smoothness"), "vivo_cuadros", &[(tr("Ahorra", "Saver"), "15"), ("30 fps", "30"), ("60 fps", "60")]);
                self.flag(tr("Quieto con batería", "Still on battery"), tr("Vuelve a moverse al conectar el cargador.", "It moves again when you plug in the charger."), "vivo_bateria");
                self.text(tr("También se detiene con una ventana maximizada, y en los juegos se cierra del todo.", "It also stops behind a maximized window, and closes completely during games."), SIDE + 24.0, self.y + 22.0, 0.0, 11.5, 400, self.dim());
            }
            EDIT => self.edits(),
            WORDS => self.songs(w),
            LIVE => {
                let (tw, th) = ((CELL.0 * self.s) as i32, (CELL.1 * self.s) as i32);
                let Ok(list) = w.thumbs.lock() else { return };
                // Primero lo que se le puede hacer a la foto que está puesta.
                let mine = if still_photo(self.cfg) { config::MOTIONS.len() } else { 0 };
                let n = mine + config::LIVE.len();
                for i in (0..n + list.len()).skip(first * COLS).take(ROWS * COLS) {
                    let at = i - first * COLS;
                    if i < mine {
                        let (es, en, spec) = config::MOTIONS[i];
                        self.square(at, Do::Live(spec.into()), Some(&w.small), live == spec, tr(es, en));
                        continue;
                    }
                    match config::LIVE.get(i - mine) {
                        Some((es, en, spec)) => {
                            let real = w.scenes.lock().unwrap();
                            let p = if real.is_empty() { config::live(spec).map(|l| Photo::mesh(&l.1, tw / 3, th / 3)) } else { None };
                            self.square(at, Do::Live((*spec).into()), real.get(i - mine).map(|r| &r.1).or(p.as_ref()), live == *spec, tr(es, en));
                        }
                        None => {
                            let (p, img) = &list[i - n];
                            let name = Path::new(p).file_stem().map_or(String::new(), |n| n.to_string_lossy().into_owned());
                            self.square(at, Do::Live(p.clone()), img.as_ref(), live == *p, &name);
                        }
                    }
                }
                self.gallery_bar(first, n + list.len());
            }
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
        let on = (self.cfg.live.is_empty() || config::motion(&self.cfg.live).is_some()) && self.cfg.wall.eq_ignore_ascii_case(value);
        self.square(i, Do::Wall(value.into()), img, on, "");
    }

    fn square(&mut self, i: usize, act: Do, img: Option<&Photo>, on: bool, name: &str) {
        let (x, y) = (SIDE + 24.0 + (i % COLS) as f32 * (CELL.0 + 10.0), self.y + (i / COLS) as f32 * STEP);
        let hot = self.zone(x, y, CELL.0, CELL.1, act);
        match img {
            Some(p) => self.c.photo(self.px(x, y, CELL.0, CELL.1), p, 10.0 * self.s),
            None => self.fill(x, y, CELL.0, CELL.1, 10.0, self.fg, 0.1),
        }
        if !name.is_empty() {
            // Una sombra detrás del nombre: se lee sobre cualquier color.
            self.fill(x + 4.0, y + CELL.1 - 20.0, CELL.0 - 8.0, 16.0, 7.0, 0x000000, 0.38);
            self.text("\u{e768}", x + 13.0, y + CELL.1 - 12.0, 0.5, 8.0, 400, 0xffffff);
            self.fit(name, x + 22.0, y + CELL.1 - 12.0, 0.0, 11.0, 600, 0xffffff, CELL.0 - 32.0);
        }
        if on {
            self.ring(x - 3.0, y - 3.0, CELL.0 + 6.0, CELL.1 + 6.0, 13.0, accent(), 1.0, 2.5);
        } else if hot {
            self.ring(x, y, CELL.0, CELL.1, 10.0, 0xffffff, 0.8, 2.0);
        }
    }

    /// La letra de la canción como fondo.
    fn songs(&mut self, w: &Wall) {
        let many = crate::live::monitors().len().min(3);
        self.card(2 + (many > 1) as usize);
        self.flag(tr("La letra de la canción, de fondo", "Song lyrics as the wallpaper"), tr("Animada mientras suena. Las da LRCLIB, que solo recibe título y artista.", "Animated while it plays. From LRCLIB, which only gets the title and artist."), "letra_fondo");
        self.segments(tr("Detrás", "Behind it"), "letra_detras", &[(tr("Colores", "Colors"), "colores"), (tr("Carátula", "Cover"), "caratula"), (tr("Mi fondo", "Wallpaper"), "mio")]);
        if many > 1 {
            let cy = self.row(tr("El estilo de la pantalla", "Style for screen"));
            let x0 = W - 40.0 - many as f32 * 60.0;
            self.fill(x0, cy - 14.0, many as f32 * 60.0, 28.0, 14.0, self.fg, 0.1);
            for i in 0..many {
                let x = x0 + i as f32 * 60.0;
                self.zone(x, cy - 14.0, 60.0, 28.0, Do::Screen(i));
                if i == w.screen {
                    self.fill(x + 2.0, cy - 12.0, 56.0, 24.0, 12.0, accent(), 1.0);
                }
                self.text(&(i + 1).to_string(), x + 30.0, cy, 0.5, 12.5, 400, if i == w.screen { 0xffffff } else { self.fg });
            }
        }
        self.y += 10.0;
        // Uno por monitor: los que no se han elegido siguen al último.
        let mut now: Vec<String> = self.cfg.words_looks.split(',').map(|l| l.trim().to_string()).collect();
        let last = now.last().cloned().unwrap_or_default();
        now.resize(now.len().max(w.screen + 1), last);
        let Ok(list) = w.looks.lock() else { return };
        let names = [tr("Cartel", "Poster"), tr("Túnel", "Tunnel"), tr("Palabra", "One Word"), tr("Renglón", "Line"), tr("Variado", "Mixed")];
        for (i, (name, key)) in names.into_iter().zip(crate::poster::LOOKS).enumerate() {
            let mut next = now.clone();
            next[w.screen] = key.into();
            let y = self.y;
            // El variado, en su propia fila: pasa por los cuatro.
            self.square(i, Do::Pick("letra_estilos", next.join(",")), list.get(i % 4).and_then(|l| l.1.as_ref()), now[w.screen] == key, name);
            self.y = y;
        }
        let (x, y) = (SIDE + 24.0 + CELL.0 + 22.0, self.y + STEP + CELL.1 / 2.0);
        self.text(tr("Variado pasa por los cuatro, y cada pantalla va en uno distinto.", "Mixed goes through all four, a different one on each screen."), x, y - 9.0, 0.0, 11.5, 400, self.dim());
        self.text(tr("Se detiene con la pausa. Sin letra, o en un juego, vuelve tu fondo.", "It stops when you pause. With no lyrics, or in a game, yours comes back."), x, y + 9.0, 0.0, 11.5, 400, self.dim());
    }

    fn edits(&mut self) {
        self.card(6);
        self.segments(tr("Ajuste", "Fit"), "fondo_ajuste", &[(tr("Rellenar", "Fill"), "rellenar"), (tr("Ajustar", "Fit"), "ajustar"), (tr("Centrar", "Center"), "centrar"), (tr("Mosaico", "Tile"), "mosaico")]);
        (0..5).for_each(|i| self.touch(i));
    }

    /// Los retoques que sirven igual para una foto quieta o animada.
    fn touch(&mut self, i: usize) {
        match i {
            0 => self.slider(tr("Desenfoque", "Blur"), "fondo_desenfoque", (0.0, 60.0, 1.0), |v| if v < 1.0 { tr("No", "Off").into() } else { format!("{v:.0} px") }),
            1 => self.slider(tr("Brillo", "Brightness"), "fondo_luz", (0.2, 1.4, 0.05), percent),
            2 => self.slider("Color", "fondo_color", (0.0, 2.0, 0.05), percent),
            3 => self.slider(tr("Teñir con el acento", "Tint with accent"), "fondo_tinte", (0.0, 1.0, 0.05), percent),
            _ => self.segments(tr("Cambiar sola cada", "Change every"), "fondo_cada", &[(tr("Nunca", "Never"), "0"), ("30 min", "30"), (tr("1 hora", "1 hour"), "60"), (tr("1 día", "1 day"), "1440")]),
        }
    }

    /// Cómo va a quedar, con la barra y el dock en pequeño.
    fn mockup(&mut self, w: &Wall, r: Rect, wide: f32) {
        let scenes = w.scenes.lock().unwrap();
        let small = config::LIVE.iter().position(|l| l.2 == self.cfg.live).and_then(|i| scenes.get(i)).map_or(&w.small, |s| &s.0);
        let p = retouch(small.fit(rect_of(small)), self.cfg, small.wide());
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
