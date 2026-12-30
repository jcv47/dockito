//! Las otras pestañas del notch: el historial del portapapeles, una bandeja para dejar archivos un
//! rato, notas, temporizador y recordatorios.
//!
//! Lo copiado vive solo en memoria, y lo que un gestor de contraseñas marca como privado no entra.

use super::{settings::*, spot::{ends, field, read, Typed}, *};
use crate::{agenda, beam::{self, Beam}};
use std::{path::Path, sync::Mutex};
use windows::ApplicationModel::DataTransfer::{Clipboard, ClipboardHistoryItemsResultStatus};
use windows::Win32::{
    Foundation::{GlobalFree, HANDLE},
    System::{DataExchange::*, Memory::*, Com::{CoInitializeEx, COINIT_APARTMENTTHREADED}, Ole::{OleInitialize, DROPEFFECT_COPY, DROPEFFECT_LINK}},
};

pub const MUSIC: usize = 0;
pub const CLIPS: usize = 1;
pub const SHELF: usize = 2;
pub const NOTES: usize = 3;
pub const TIMER: usize = 4;
pub const TODO: usize = 5;
/// Alto del notch en estas pestañas, y el de la fila de pestañas que llevan todas.
pub const TALL: f32 = 282.0;
pub const TABS: f32 = 40.0;
const ROWS: usize = 5;
const LINE: f32 = 34.0;
const TOP: f32 = 58.0;
/// Lo que se guarda de cada cosa.
const MOST: usize = 30;
const LONGEST: usize = 100_000;
const WHITE: u32 = 0xf5f5f7;
const GRAY: u32 = 0x98989f;

pub struct Clock {
    total: Duration,
    left: Duration,
    /// Cuándo acaba; `None` en pausa.
    end: Option<Instant>,
}

impl Clock {
    fn left(&self) -> Duration {
        self.end.map_or(self.left, |e| e.saturating_duration_since(Instant::now()))
    }

    fn text(&self) -> String {
        let s = self.left().as_secs_f32().ceil() as u32;
        if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) } else { format!("{}:{:02}", s / 60, s % 60) }
    }
}

#[derive(Default)]
pub struct Tray {
    pub page: usize,
    clips: Vec<String>,
    /// Si Windows guarda su historial (Windows + V); entonces la lista es la suya.
    windows: Option<bool>,
    files: Vec<(String, Option<Rc<Img>>)>,
    notes: Vec<String>,
    /// Minuto en que toca, y qué.
    todo: Vec<(i64, String)>,
    pub clock: Option<Clock>,
    pub edit: Option<HWND>,
    pub caret: bool,
    first: usize,
    /// Lo que se responde al último clic.
    said: Option<(String, Instant)>,
    /// Dónde se apretó un archivo, por si lo que sigue es arrastrarlo.
    pub press: Option<(f32, f32)>,
    /// Dockito Drop, mientras se ve el código.
    drop: Option<Drop>,
}

struct Drop {
    beam: Beam,
    code: Vec<Vec<bool>>,
    /// Cuántos han llegado del celular.
    got: usize,
    born: Instant,
}

fn file(name: &str) -> PathBuf {
    shell::dir().join(name)
}

fn lines(name: &str) -> Vec<String> {
    fs::read_to_string(file(name)).unwrap_or_default().lines().filter(|l| !l.trim().is_empty()).map(String::from).collect()
}

/// En una sola línea, para la lista y para el archivo.
fn flat(t: &str, most: usize) -> String {
    t.chars().take(most * 2).collect::<String>().split_whitespace().collect::<Vec<_>>().join(" ").chars().take(most).collect()
}

/// Lo recién copiado, si es texto y no viene marcado como privado.
fn copied(owner: HWND) -> Option<String> {
    unsafe {
        let secret = RegisterClipboardFormatW(w!("ExcludeClipboardContentFromMonitorProcessing"));
        if IsClipboardFormatAvailable(secret).is_ok() || IsClipboardFormatAvailable(13).is_err() {
            return None;
        }
        // Quien copió a veces aún lo tiene abierto.
        if !(0..5).any(|i| { if i > 0 { std::thread::sleep(Duration::from_millis(10)); } OpenClipboard(Some(owner)).is_ok() }) {
            return None;
        }
        let bytes = |f: u32| -> Option<Vec<u8>> {
            let g = HGLOBAL(GetClipboardData(f).ok()?.0);
            let n = GlobalSize(g);
            let p = GlobalLock(g).cast::<u8>();
            let b = (!p.is_null() && n <= LONGEST * 2).then(|| std::slice::from_raw_parts(p, n).to_vec());
            let _ = GlobalUnlock(g);
            b
        };
        let keep = bytes(RegisterClipboardFormatW(w!("CanIncludeInClipboardHistory"))).is_none_or(|b| b.first() != Some(&0));
        let text = if keep { bytes(13) } else { None };
        let _ = CloseClipboard();
        let text: Vec<u16> = text?.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).take_while(|c| *c != 0).collect();
        Some(String::from_utf16_lossy(&text)).filter(|t| !t.trim().is_empty())
    }
}

enum Ask {
    /// Con `true`, justo después de copiar.
    Read(bool),
    Drop(String),
    Clear,
    /// Encenderlo, si el usuario lo pide.
    Join,
}

/// Lo último que dijo Windows: si guarda historial, sus textos, y si se preguntó tras copiar.
static HISTORY: Mutex<Option<(bool, Vec<String>, bool)>> = Mutex::new(None);

/// El historial de Windows + V. Responde con `WM_CLIPS`; si Windows no lo deja leer, no responde.
fn history(hwnd: HWND, ask: Ask) {
    let hwnd = hwnd.0 as isize;
    std::thread::spawn(move || {
        if let Ask::Join = ask {
            shell::set_dword(w!(r"Software\Microsoft\Clipboard"), w!("EnableClipboardHistory"), 1);
        }
        let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        if !matches!(ask, Ask::Read(false)) {
            // Windows lo anota un momento después.
            std::thread::sleep(Duration::from_millis(300));
        }
        let read = || -> Result<(bool, Vec<String>)> {
            if !Clipboard::IsHistoryEnabled()? {
                return Ok((false, vec![]));
            }
            if let Ask::Clear = ask {
                Clipboard::ClearHistory()?;
            }
            let all = Clipboard::GetHistoryItemsAsync()?.join()?;
            if all.Status()? != ClipboardHistoryItemsResultStatus::Success {
                return Err(E_ACCESSDENIED.into());
            }
            let mut out = vec![];
            for i in all.Items()? {
                // Las imágenes siguen en Windows + V: aquí solo caben textos.
                let Ok(t) = i.Content().and_then(|c| c.GetTextAsync()).and_then(|t| t.join()) else { continue };
                let t = t.to_string();
                if matches!(&ask, Ask::Drop(d) if *d == t) {
                    Clipboard::DeleteItemFromHistory(&i)?;
                } else if !t.trim().is_empty() && t.len() <= LONGEST {
                    out.push(t);
                }
            }
            Ok((true, out))
        };
        let said = read();
        if matches!((&ask, &said), (Ask::Join, Ok((false, _)))) {
            // Aquí Windows no se dio por enterado: que lo encienda el usuario.
            shell::open("ms-settings:clipboard", "");
        }
        let other = std::thread::spawn(|| { let _ = unsafe { CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED) }; format!("{:?} {:?}", Clipboard::IsHistoryEnabled(), Clipboard::GetHistoryItemsAsync().and_then(|a| a.join()).and_then(|r| r.Status())) }).join();
        { use std::io::Write; if let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).open(shell::dir().join("depura.txt")) { let _ = writeln!(f, "clips STA {said:?} | MTA {other:?} | STA {:?}", Clipboard::GetHistoryItemsAsync().and_then(|a| a.join()).and_then(|r| r.Status())); } }
        if let Ok((on, all)) = said {
            *HISTORY.lock().unwrap() = Some((on, all, matches!(ask, Ask::Read(true))));
            let _ = unsafe { PostMessageW(Some(HWND(hwnd as *mut _)), WM_CLIPS, WPARAM(0), LPARAM(0)) };
        }
    });
}

fn copy(owner: HWND, text: &str) -> bool {
    let w = wide(text);
    unsafe {
        let Ok(g) = GlobalAlloc(GMEM_MOVEABLE, w.len() * 2) else { return false };
        let p = GlobalLock(g).cast::<u16>();
        if !p.is_null() {
            std::ptr::copy_nonoverlapping(w.as_ptr(), p, w.len());
        }
        let _ = GlobalUnlock(g);
        let mut done = false;
        if !p.is_null() && OpenClipboard(Some(owner)).is_ok() {
            // Desde aquí la memoria es de Windows.
            done = EmptyClipboard().is_ok() && SetClipboardData(13, Some(HANDLE(g.0))).is_ok();
            let _ = CloseClipboard();
        }
        if !done {
            let _ = GlobalFree(Some(g));
        }
        done
    }
}

/// Arrastra esos archivos hacia donde se suelten; vuelve al soltarlos.
/// ponytail: mientras tanto las animaciones del dock esperan; un hilo aparte si llega a molestar.
fn drag(hwnd: HWND, files: &[String]) -> Result<()> {
    unsafe {
        let _ = OleInitialize(None);
        let ids: Vec<_> = files.iter().map(|f| ILCreateFromPathW(PCWSTR(wide(f).as_ptr()))).filter(|p| !p.is_null()).collect();
        let list: Vec<_> = ids.iter().map(|p| p.cast_const()).collect();
        let done = SHCreateShellItemArrayFromIDLists(&list).and_then(|a| {
            let data: windows::Win32::System::Com::IDataObject = a.BindToHandler(None, &BHID_DataObject)?;
            // Solo copia: el original se queda donde está.
            SHDoDragDrop(Some(hwnd), &data, None, DROPEFFECT_COPY | DROPEFFECT_LINK)
        });
        ids.iter().for_each(|p| ILFree(Some(*p)));
        done.map(|_| ())
    }
}

impl Tray {
    pub fn load() -> Self {
        let todo = lines("recordatorios.txt").iter().filter_map(|l| { let (at, what) = l.split_once('|')?; Some((at.parse().ok()?, what.to_string())) }).collect();
        Self { notes: lines("notas.txt"), files: lines("bandeja.txt").into_iter().map(|f| (f, None)).collect(), todo, ..Default::default() }
    }

    fn save(&self) {
        let put = |name: &str, list: Vec<String>| _ = fs::write(file(name), list.join("\n"));
        match self.page {
            SHELF => put("bandeja.txt", self.files.iter().map(|f| f.0.clone()).collect()),
            NOTES => put("notas.txt", self.notes.clone()),
            TODO => put("recordatorios.txt", self.todo.iter().map(|t| format!("{}|{}", t.0, t.1)).collect()),
            _ => {}
        }
    }

    fn len(&self) -> usize {
        match self.page { CLIPS => self.clips.len(), SHELF => self.files.len(), NOTES => self.notes.len(), TODO => self.todo.len(), _ => 0 }
    }

    pub fn scroll(&mut self, up: bool) {
        let (step, seen) = if self.page == SHELF { (5, 10) } else { (1, ROWS) };
        self.first = if up { self.first.saturating_sub(step) } else if self.first + seen < self.len() { self.first + step } else { self.first };
    }

    fn say(&mut self, t: &str) {
        self.said = Some((t.into(), Instant::now()));
    }

    /// Hay algo que se perdería al reiniciar Dockito.
    pub fn busy(&self) -> bool {
        self.pinned() || self.clock.is_some()
    }

    /// Abierto aunque el mouse se vaya.
    pub fn pinned(&self) -> bool {
        self.edit.is_some() || self.drop.is_some()
    }
}

impl App {
    /// Deja de escribir en el notch.
    pub fn tray_quiet(&mut self) {
        if let Some(e) = self.tray.edit.take() {
            let _ = unsafe { DestroyWindow(e) };
        }
        self.touch_top();
    }

    fn tray_write(&mut self, h: HWND) {
        if self.tray.edit.is_none() {
            self.tray.edit = field(h, 250);
            unsafe { SetTimer(Some(h), 1, 530, None) };
        }
        self.tray.caret = true;
        shell::focus(h);
        let _ = unsafe { SetFocus(self.tray.edit) };
    }

    /// Alguien copió algo.
    pub fn tray_copied(&mut self) {
        if !self.cfg.clips {
            return self.tray.clips.clear();
        }
        let Some(t) = copied(self.hwnd) else { return };
        let list = &mut self.tray.clips;
        list.retain(|c| *c != t);
        list.insert(0, t);
        list.truncate(MOST);
        history(self.hwnd, Ask::Read(true));
        self.touch_top();
    }

    /// Contestó Windows: su historial manda, también en lo que se borró allá.
    pub fn tray_history(&mut self) {
        let Some((on, mut all, fresh)) = HISTORY.lock().unwrap().take() else { return };
        let t = &mut self.tray;
        t.windows = Some(on);
        if on && self.cfg.clips {
            // Lo recién copiado puede no haber llegado todavía a su lista.
            if let Some(new) = t.clips.first().filter(|c| fresh && !all.contains(c)) {
                all.insert(0, new.clone());
            }
            t.clips = all;
            t.first = t.first.min(t.clips.len().saturating_sub(1));
        }
        self.touch_top();
    }

    /// Soltaron archivos encima del notch.
    pub fn tray_drop(&mut self, files: Vec<String>) {
        self.tray_quiet();
        (self.tray.page, self.tray.first, self.tray.drop) = (SHELF, 0, None);
        for f in files {
            self.tray.files.retain(|x| x.0 != f);
            self.tray.files.insert(0, (f, None));
        }
        self.tray.files.truncate(MOST);
        self.tray_files();
        self.tray.save();
        self.touch_top();
    }

    /// Abre Dockito Drop con ese archivo de la bandeja, o con todos.
    fn drop_open(&mut self, i: Option<usize>) {
        self.tray_quiet();
        let t = &mut self.tray;
        let some: Vec<PathBuf> = t.files.iter().enumerate().filter(|(k, _)| i.is_none_or(|i| i == *k)).map(|(_, f)| f.0.clone().into()).collect();
        let files: Vec<PathBuf> = some.iter().filter(|f| f.is_file()).cloned().collect();
        let folders = files.len() < some.len();
        if folders && files.is_empty() {
            return t.say(tr("Las carpetas no pasan: comprímelas primero", "Folders cannot be sent: zip them first"));
        }
        let Some(ip) = shell::home_address() else { return t.say(tr("Conéctate primero a tu Wi-Fi", "Connect to your Wi-Fi first")) };
        let to = crate::find::known_folder(&windows::Win32::UI::Shell::FOLDERID_Downloads);
        let beam = google::random().ok().zip(to).and_then(|(key, to)| Beam::new(ip, key[..22].into(), files, to).ok());
        let Some(beam) = beam else { return t.say(tr("No se pudo abrir la conexión", "The connection could not be opened")) };
        t.drop = Some(Drop { code: beam::code(&beam.url), beam, got: 0, born: Instant::now() });
        if folders {
            t.say(tr("Las carpetas no van: comprímelas primero", "Folders are left out: zip them first"));
        }
    }

    /// Lo que llegó pasa a la bandeja. Se cierra solo tras cinco minutos quieto, o si el código ya no se ve.
    fn drop_tick(&mut self) {
        let hidden = self.fullscreen || self.top.is_none();
        let Some(d) = &mut self.tray.drop else { return };
        let got = d.beam.state(|s| std::mem::take(&mut s.got));
        let idle = d.beam.idle();
        d.got += got.len();
        if idle > Duration::from_secs(300) || hidden && !idle.is_zero() {
            self.tray.drop = None;
        }
        if !got.is_empty() {
            self.tray.files.splice(0..0, got.into_iter().map(|p| (p.to_string_lossy().into_owned(), None)));
            self.tray.files.truncate(MOST);
            self.tray_files();
            self.tray.save();
        }
        self.touch_top();
    }

    /// Los que ya no existen se van solos, y los demás quedan con su icono.
    fn tray_files(&mut self) {
        let n = (48.0 * self.dpi) as i32;
        self.tray.files.retain(|f| Path::new(&f.0).exists());
        self.tray.files.iter_mut().filter(|f| f.1.is_none()).for_each(|f| f.1 = shell::icon(&f.0, n, true).map(Rc::new));
    }

    /// Una vez por segundo: lo que ya toca.
    pub fn tray_tick(&mut self) {
        self.drop_tick();
        let now = shell::minute();
        if self.tray.todo.iter().any(|t| t.0 <= now) {
            let (due, rest): (Vec<_>, Vec<_>) = std::mem::take(&mut self.tray.todo).into_iter().partition(|t| t.0 <= now);
            let page = std::mem::replace(&mut self.tray.page, TODO);
            self.tray.todo = rest;
            self.tray.save();
            self.tray.page = page;
            let what = due.iter().map(|t| &*t.1).collect::<Vec<_>>().join("\n");
            shell::toast(self.hwnd, WM_NEWS, &what, tr("Recordatorio", "Reminder"));
            self.touch_top();
        }
        let Some(c) = &self.tray.clock else { return };
        if c.end.is_some() {
            if c.left().is_zero() {
                let text = say!("Pasaron {} min", "{} min have passed", c.total.as_secs() / 60);
                self.tray.clock = None;
                shell::toast(self.hwnd, WM_NEWS, tr("Se acabó el tiempo", "Time is up"), &text);
            }
            self.touch_top();
        }
    }

    /// Un clic en estas pestañas.
    pub fn tray_click(&mut self, h: HWND, act: Do) {
        let t = &mut self.tray;
        match act {
            Do::Page(p) => {
                (t.page, t.first, t.said, t.drop) = (p, 0, None, None);
                self.tray_quiet();
                if p == CLIPS && self.cfg.clips {
                    history(self.hwnd, Ask::Read(false));
                }
                if p == SHELF {
                    self.tray_files();
                }
            }
            Do::Write => self.tray_write(h),
            Do::Beam(i) => self.drop_open(i),
            Do::BeamOff => t.drop = None,
            Do::Firewall => shell::open("control.exe", "/name Microsoft.WindowsFirewall /page pageConfigureApps"),
            Do::Sync => history(self.hwnd, Ask::Join),
            Do::Hit(i) => match t.page {
                SHELF => t.files.get(i).into_iter().for_each(|f| shell::open(&f.0, "")),
                NOTES | CLIPS => {
                    let list = if t.page == NOTES { &t.notes } else { &t.clips };
                    if let Some(text) = list.get(i).cloned() && copy(self.hwnd, &text) {
                        t.say(tr("Copiado", "Copied"));
                    }
                }
                _ => {}
            },
            Do::Erase(i) => {
                if i < t.len() {
                    match t.page { CLIPS => history(self.hwnd, Ask::Drop(t.clips.remove(i))), SHELF => _ = t.files.remove(i), NOTES => _ = t.notes.remove(i), _ => _ = t.todo.remove(i) }
                }
                t.first = t.first.min(t.len().saturating_sub(1));
                t.save();
            }
            Do::Clear => {
                match t.page { CLIPS => { t.clips.clear(); history(self.hwnd, Ask::Clear) } SHELF => t.files.clear(), _ => {} }
                t.first = 0;
                t.save();
            }
            Do::Enter => {
                let Some(e) = t.edit else { return };
                let text = flat(&read(e), 250);
                if text.is_empty() {
                    return;
                }
                if t.page == NOTES {
                    t.notes.insert(0, text);
                } else {
                    let Some(new) = agenda::when(&text, shell::minute()) else {
                        t.say(tr("Falta cuándo: “mañana a las 9”, “en 20 minutos”", "Say when: “tomorrow at 9”, “in 20 minutes”"));
                        return self.touch_top();
                    };
                    t.todo.push(new);
                    t.todo.sort();
                }
                (t.first, t.said) = (0, None);
                t.save();
                let _ = unsafe { SetWindowTextW(e, w!("")) };
            }
            Do::Minutes(m) => {
                let all = Duration::from_secs(m as u64 * 60);
                t.clock = Some(Clock { total: all, left: all, end: Some(Instant::now() + all) });
            }
            Do::Go => {
                if let Some(c) = &mut t.clock {
                    c.left = c.left();
                    c.end = if c.end.is_some() { None } else { Some(Instant::now() + c.left) };
                }
            }
            Do::Quiet => t.clock = None,
            // Guardar o no lo que se copia.
            Do::Flip(key) => {
                t.clips.clear();
                let on = !self.cfg.clips;
                self.act(Act::Set(key, if on { "si" } else { "no" }.into()));
            }
            _ => {}
        }
        self.touch_top();
    }

    /// Desde ese archivo de la bandeja, o todos con `None`.
    pub fn tray_drag(&mut self, h: HWND, i: Option<usize>) {
        self.tray.press = None;
        let files: Vec<String> = self.tray.files.iter().enumerate().filter(|(k, f)| i.is_none_or(|i| i == *k) && Path::new(&f.0).exists()).map(|(_, f)| f.0.clone()).collect();
        if !files.is_empty() {
            let _ = unsafe { ReleaseCapture() };
            let _ = drag(h, &files);
        }
    }

    pub fn tray_key(&mut self, h: HWND, key: VIRTUAL_KEY) {
        self.tray.caret = true;
        match key {
            VK_ESCAPE => self.tray_quiet(),
            VK_RETURN => self.tray_click(h, Do::Enter),
            _ => self.touch_top(),
        }
    }
}

impl Ui<'_> {
    /// La fila de pestañas.
    pub fn tray_tabs(&mut self, mid: f32, cy: f32, page: usize, ready: bool) {
        for (i, glyph) in ["\u{e8d6}", "\u{e77f}", "\u{e7b8}", "\u{e70b}", "\u{e916}", "\u{ea8f}"].into_iter().enumerate() {
            let x = mid + (i as f32 - 2.5) * 46.0;
            let hot = ready && self.zone(x - 23.0, cy - 15.0, 46.0, 30.0, Do::Page(i));
            if hot || i == page {
                self.fill(x - 18.0, cy - 13.0, 36.0, 26.0, 13.0, 0xffffff, if i == page { 0.2 } else { 0.1 });
            }
            self.text(glyph, x, cy, 0.5, 14.0, 400, if i == page { WHITE } else { GRAY });
        }
    }

    fn cross(&mut self, x: f32, cy: f32, act: Do) {
        let hot = self.zone(x - 12.0, cy - 12.0, 24.0, 24.0, act);
        self.text("\u{e711}", x, cy, 0.5, 9.0, 400, if hot { WHITE } else { GRAY });
    }

    pub fn tray_page(&mut self, left: f32, right: f32, t: &Tray, ready: bool) {
        let mid = (left + right) / 2.0;
        let said = t.said.as_ref().filter(|s| s.1.elapsed() < Duration::from_secs(4)).map(|s| &*s.0);
        if t.page == TIMER {
            return self.tray_clock(left, right, t, ready);
        }
        if let (SHELF, Some(d)) = (t.page, &t.drop) {
            return self.drop_card(left, right, d, said, ready);
        }
        let writes = matches!(t.page, NOTES | TODO);
        let (title, empty) = match t.page {
            CLIPS => (tr("Portapapeles", "Clipboard"), tr("Lo que copies aparece aquí", "What you copy shows up here")),
            SHELF => (tr("Bandeja", "Shelf"), tr("Suelta archivos sobre el notch y arrástralos a otra app", "Drop files on the notch and drag them into another app")),
            NOTES => ("", tr("Escribe una nota y pulsa Enter", "Write a note and press Enter")),
            _ => ("", tr("“Llamar a mamá mañana a las 9”", "“Call mom tomorrow at 9”")),
        };
        if writes {
            if ready {
                self.zone(left, 16.0, right - left, 30.0, Do::Write);
            }
            self.fill(left, 16.0, right - left, 30.0, 15.0, 0xffffff, 0.12);
            let text = t.edit.map(read).unwrap_or_default();
            let (from, to) = t.edit.map(|e| ends(e, &text)).unwrap_or_default();
            let typed = Typed { text: &text, from: &from, to: &to, caret: t.caret && t.edit.is_some(), note: "" };
            self.typed(left + 14.0, 31.0, right - left - 28.0, 13.5, &typed, if t.page == NOTES { tr("Nueva nota", "New note") } else { tr("Recuérdame…", "Remind me…") });
        } else {
            self.text(title, left, 31.0, 0.0, 15.0, 600, WHITE);
            if t.page == CLIPS && (t.len() == 0 || !self.cfg.clips) {
                let hot = ready && self.zone(right - 100.0, 18.0, 104.0, 26.0, Do::Flip("portapapeles"));
                self.text(if self.cfg.clips { tr("Apagar", "Turn off") } else { tr("Encender", "Turn on") }, right, 31.0, 1.0, 12.5, 400, if hot { WHITE } else { GRAY });
            }
            if t.page == CLIPS && self.cfg.clips && t.windows == Some(false) {
                let hot = ready && self.zone(right - 214.0, 18.0, 146.0, 26.0, Do::Sync);
                self.text(tr("Unir con Windows + V", "Join Windows + V"), right - 64.0, 31.0, 1.0, 12.5, 400, if hot { WHITE } else { GRAY });
            }
            if t.page == SHELF {
                // A la izquierda de los otros dos, si están.
                let x = right - match t.len() { 0 => 0.0, 1 => 64.0, _ => 166.0 };
                let text = if t.len() == 0 { tr("Recibir del celular", "Get from phone") } else { tr("Al celular", "To phone") };
                let w = self.mask(text, 12.5, 400).w as f32 / self.s;
                let hot = ready && self.zone(x - w - 6.0, 18.0, w + 12.0, 26.0, Do::Beam(None));
                self.text(text, x, 31.0, 1.0, 12.5, 400, if hot { WHITE } else { GRAY });
            }
            if t.len() > 0 {
                let hot = ready && self.zone(right - 60.0, 18.0, 64.0, 26.0, Do::Clear);
                self.text(tr("Vaciar", "Clear"), right, 31.0, 1.0, 12.5, 400, if hot { WHITE } else { GRAY });
                if t.page == SHELF && t.len() > 1 {
                    let hot = ready && self.zone(right - 160.0, 18.0, 96.0, 26.0, Do::All(true));
                    self.text(tr("Arrastrar todo", "Drag all"), right - 64.0, 31.0, 1.0, 12.5, 400, if hot { WHITE } else { GRAY });
                }
            }
        }
        if let Some(s) = said {
            self.fit(s, mid, TALL - TABS - 6.0, 0.5, 12.0, 600, 0x30d158, right - left);
        }
        if t.len() == 0 {
            let empty = if t.page == CLIPS && !self.cfg.clips { tr("Apagado: no se guarda lo que copias", "Off: what you copy is not kept") } else { empty };
            return self.fit(empty, mid, 130.0, 0.5, 13.0, 400, GRAY, right - left);
        }
        if t.page == SHELF {
            let w = (right - left) / 5.0;
            for (k, (path, icon)) in t.files.iter().enumerate().skip(t.first).take(10) {
                let n = k - t.first;
                let (x, y) = (left + (n % 5) as f32 * w, TOP - 6.0 + (n / 5) as f32 * 88.0);
                let hot = ready && self.zone(x, y, w, 84.0, Do::Hit(k));
                if hot {
                    self.fill(x + 2.0, y, w - 4.0, 84.0, 10.0, 0xffffff, 0.12);
                }
                if let Some(img) = icon {
                    let r = self.px(x + (w - 48.0) / 2.0, y + 8.0, 48.0, 48.0);
                    self.c.image(img, r, self.a);
                }
                let name = Path::new(path).file_name().map_or(path.clone(), |n| n.to_string_lossy().into_owned());
                self.fit(&name, x + w / 2.0, y + 69.0, 0.5, 11.0, 400, WHITE, w - 8.0);
                if hot {
                    self.cross(x + w - 12.0, y + 11.0, Do::Erase(k));
                    let hot = self.zone(x, y - 1.0, 24.0, 24.0, Do::Beam(Some(k)));
                    self.text("\u{e8ea}", x + 12.0, y + 11.0, 0.5, 11.0, 400, if hot { WHITE } else { GRAY });
                }
            }
            return;
        }
        let now = shell::minute();
        for k in t.first..t.len().min(t.first + ROWS) {
            let y = TOP + (k - t.first) as f32 * LINE;
            let cy = y + LINE / 2.0;
            let hot = ready && self.zone(left - 8.0, y, right - left + 16.0, LINE, if t.page == TODO { Do::Nothing } else { Do::Hit(k) });
            if hot {
                self.fill(left - 8.0, y + 1.0, right - left + 16.0, LINE - 2.0, 9.0, 0xffffff, 0.12);
            }
            let (text, when) = match t.page {
                CLIPS => (flat(&t.clips[k], 90), String::new()),
                NOTES => (t.notes[k].clone(), String::new()),
                _ => {
                    let (at, what) = &t.todo[k];
                    let day = match at.div_euclid(agenda::DAY) - now.div_euclid(agenda::DAY) {
                        0 => String::new(),
                        1 => tr("mañana ", "tomorrow ").into(),
                        n => say!("en {n} días, ", "in {n} days, "),
                    };
                    (what.clone(), format!("{day}{}", calendar::hour(*at)))
                }
            };
            let space = if when.is_empty() { 0.0 } else { self.mask(&when, 12.0, 400).w as f32 / self.s + 12.0 };
            self.fit(&text, left, cy, 0.0, 13.0, 400, WHITE, right - left - 26.0 - space);
            self.text(&when, right - 24.0, cy, 1.0, 12.0, 400, GRAY);
            if hot {
                self.cross(right - 4.0, cy, Do::Erase(k));
            }
        }
    }

    /// El código QR y cómo va.
    fn drop_card(&mut self, left: f32, right: f32, d: &Drop, said: Option<&str>, ready: bool) {
        const BOX: f32 = 184.0;
        self.fill(left, 22.0, BOX, BOX, 16.0, 0xffffff, 1.0);
        // Cuadritos de píxeles enteros: con bordes borrosos a la cámara le cuesta más.
        let n = d.code.len() as f32;
        let each = (BOX * self.s / (n + 8.0)).floor().max(1.0);
        let (x0, y0) = (((left + BOX / 2.0) * self.s - each * n / 2.0).round(), ((22.0 + BOX / 2.0) * self.s - each * n / 2.0).round());
        for (y, row) in d.code.iter().enumerate() {
            for (x, _) in row.iter().enumerate().filter(|b| *b.1) {
                self.c.rrect(Rect { x: x0 + x as f32 * each, y: y0 + y as f32 * each, w: each, h: each }, 0.0, 0x000000, self.a, 0.0);
            }
        }
        let (x, w) = (left + BOX + 18.0, right - left - BOX - 18.0);
        self.text("Dockito Drop", x, 34.0, 0.0, 15.0, 600, WHITE);
        let (now, sent) = d.beam.state(|s| (s.now.clone(), s.sent));
        let met = d.beam.met();
        let text = if met { tr("Celular conectado. Sigue en su pantalla.", "Phone connected. Carry on there.") } else { tr("Escanéalo con la cámara del celular, en el mismo Wi-Fi.", "Scan it with your phone's camera, on the same Wi-Fi.") };
        let size = |ui: &mut Self, t: &str| ui.mask(t, 12.5, 400).w as f32 / ui.s;
        let ui = std::cell::RefCell::new(&mut *self);
        let rows = toast::wrap(text, w, 4, |t| size(&mut ui.borrow_mut(), t));
        for (i, row) in rows.iter().enumerate() {
            self.text(row, x, 58.0 + i as f32 * 17.0, 0.0, 12.5, 400, 0xc8c8ce);
        }
        if let Some(m) = now {
            self.fit(&m.name, x, 132.0, 0.0, 12.0, 600, WHITE, w);
            self.fill(x, 144.0, w, 5.0, 2.5, 0xffffff, 0.22);
            self.fill(x, 144.0, (w * m.done as f32 / m.total.max(1) as f32).max(5.0), 5.0, 2.5, 0x30d158, 1.0);
        } else if met {
            self.fit(&say!("Enviados: {}   Recibidos: {}", "Sent: {}   Received: {}", sent, d.got), x, 138.0, 0.0, 12.0, 400, GRAY, w);
        } else if let Some(s) = said {
            self.fit(s, x, 138.0, 0.0, 12.0, 400, 0xff9f0a, w);
        } else if d.born.elapsed() > Duration::from_secs(20) {
            let hot = ready && self.zone(x - 4.0, 122.0, w + 8.0, 32.0, Do::Firewall);
            self.fit(tr("¿No abre? Permite Dockito", "Not opening? Allow Dockito"), x, 130.0, 0.0, 12.0, 400, if hot { WHITE } else { 0xff9f0a }, w);
            self.fit(tr("en el firewall de Windows", "in Windows Firewall"), x, 146.0, 0.0, 12.0, 400, if hot { WHITE } else { 0xff9f0a }, w);
        } else {
            self.fit(&match d.beam.files() { 0 => tr("Listo para recibir", "Ready to receive").into(), 1 => tr("1 archivo para llevar", "1 file to take").to_string(), n => say!("{n} archivos para llevar", "{n} files to take") }, x, 138.0, 0.0, 12.0, 400, GRAY, w);
        }
        let hot = ready && self.zone(x, 172.0, w, 32.0, Do::BeamOff);
        self.fill(x, 172.0, w, 32.0, 16.0, 0xffffff, if hot { 0.26 } else { 0.14 });
        self.text(tr("Listo", "Done"), x + w / 2.0, 188.0, 0.5, 13.0, 600, WHITE);
    }

    fn tray_clock(&mut self, left: f32, right: f32, t: &Tray, ready: bool) {
        let (cx, cy) = (left + 88.0, 126.0);
        let part = t.clock.as_ref().map_or(1.0, |c| c.left().as_secs_f32() / c.total.as_secs_f32().max(1.0));
        for i in 0..60 {
            let (sin, cos) = (i as f32 * std::f32::consts::TAU / 60.0).sin_cos();
            let lit = t.clock.is_some() && (i as f32) < part * 60.0;
            self.fill(cx + sin * 78.0 - 2.0, cy - cos * 78.0 - 2.0, 4.0, 4.0, 2.0, if lit { 0xff9f0a } else { 0xffffff }, if lit { 1.0 } else { 0.18 });
        }
        let text = t.clock.as_ref().map_or("0:00".into(), Clock::text);
        self.text(&text, cx, cy, 0.5, 34.0, 300, if t.clock.is_some() { WHITE } else { GRAY });
        let (x, w) = (left + 196.0, right - left - 196.0);
        self.text(tr("Temporizador", "Timer"), x, 44.0, 0.0, 15.0, 600, WHITE);
        let chip = |ui: &mut Self, x: f32, cy: f32, w: f32, text: &str, act: Do, rgb: u32| {
            let hot = ready && ui.zone(x, cy - 15.0, w, 30.0, act);
            ui.fill(x, cy - 15.0, w, 30.0, 15.0, rgb, if rgb != 0xffffff { 1.0 } else if hot { 0.26 } else { 0.14 });
            ui.text(text, x + w / 2.0, cy, 0.5, 13.0, 400, WHITE);
        };
        let each = (w - 16.0) / 3.0;
        for (i, m) in [1, 5, 10, 15, 25, 45].into_iter().enumerate() {
            chip(self, x + (i % 3) as f32 * (each + 8.0), 84.0 + (i / 3) as f32 * 38.0, each, &format!("{m} min"), Do::Minutes(m), 0xffffff);
        }
        if let Some(c) = &t.clock {
            let half = (w - 8.0) / 2.0;
            chip(self, x, 176.0, half, if c.end.is_some() { tr("Pausa", "Pause") } else { tr("Seguir", "Resume") }, Do::Go, 0xc77700);
            chip(self, x + half + 8.0, 176.0, half, tr("Quitar", "Cancel"), Do::Quiet, 0xffffff);
        }
    }
}

/// Lo que se ve recogido mientras corre el temporizador.
pub fn running(t: &Tray) -> Option<String> {
    t.clock.as_ref().map(Clock::text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clock_and_lists() {
        let c = Clock { total: Duration::from_secs(300), left: Duration::from_millis(299_200), end: None };
        assert_eq!(c.text(), "5:00");
        assert_eq!(Clock { total: c.total, left: Duration::from_secs(3725), end: None }.text(), "1:02:05");
        assert_eq!(flat("  uno\n dos\t\ttres ", 8), "uno dos ");
        let mut t = Tray { page: CLIPS, clips: vec!["x".into(); 7], ..Default::default() };
        (0..9).for_each(|_| t.scroll(false));
        assert_eq!(t.first, 2);
        (0..9).for_each(|_| t.scroll(true));
        assert_eq!(t.first, 0);
    }
}
