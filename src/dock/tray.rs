//! Las otras pestañas del notch: el historial del portapapeles, una bandeja para dejar archivos un
//! rato, notas, temporizador y recordatorios.
//!
//! Lo copiado vive solo en memoria, y lo que un gestor de contraseñas marca como privado no entra.

use super::{settings::*, spot::{ends, field, read, Typed}, *};
use crate::{agenda, beam::{self, Beam}, boost::Voice, jobs::{Job, Kind, Watch}};
use std::{path::Path, sync::{Arc, Mutex}};
use windows::ApplicationModel::DataTransfer::{Clipboard, ClipboardHistoryItemsResultStatus, StandardDataFormats};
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
pub const SHOT: usize = 6;
/// El volumen de cada app.
pub const MIX: usize = 8;
/// Solo está mientras haya algo en curso.
pub const LIVE: usize = 7;
/// Alto de cada actividad, y cuántas caben.
const DEED: f32 = 54.0;
const DEEDS: usize = 4;
/// Alto del notch en estas pestañas, y el de la fila de pestañas que llevan todas.
pub const TALL: f32 = 282.0;
pub const TABS: f32 = 40.0;
const ROWS: usize = 5;
const LINE: f32 = 34.0;
const TOP: f32 = 58.0;
/// Lo que se guarda de cada cosa.
const MOST: usize = 30;
const LONGEST: usize = 100_000;
/// La foto más pesada que se guarda, y cuánto pueden sumar todas: sin comprimir, una captura 4K son 33 MB.
const HEAVY: usize = 64 << 20;
const PHOTOS: usize = 96 << 20;
/// Lo que mide una foto en la lista.
const THUMB: (f32, f32) = (52.0, 28.0);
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
        minutes(Duration::from_secs(self.left().as_secs_f32().ceil() as u64))
    }
}

pub fn minutes(t: Duration) -> String {
    let s = t.as_secs();
    if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) } else { format!("{}:{:02}", s / 60, s % 60) }
}

/// Algo copiado: un texto, o una foto.
#[derive(Clone, Default)]
pub struct Clip {
    text: String,
    photo: Option<Arc<Photo>>,
}

pub struct Photo {
    /// Cómo la llama el historial de Windows, que entonces la guarda él; si no, va en `dib`.
    id: String,
    dib: Vec<u8>,
    size: (i32, i32),
    /// En el centro de un cuadro, con el resto transparente.
    thumb: Img,
}

impl From<&str> for Clip {
    fn from(t: &str) -> Self {
        Self { text: t.into(), photo: None }
    }
}

impl PartialEq for Clip {
    fn eq(&self, o: &Self) -> bool {
        match (&self.photo, &o.photo) {
            (None, None) => self.text == o.text,
            (Some(a), Some(b)) => a.id == b.id && a.dib == b.dib,
            _ => false,
        }
    }
}

/// Que las fotos guardadas aquí no llenen la memoria: las más viejas se van.
fn slim(list: &mut Vec<Clip>, most: usize) {
    let mut sum = 0;
    list.retain(|c| {
        sum += c.photo.as_ref().map_or(0, |p| p.dib.len());
        c.photo.is_none() || sum <= most
    });
}

#[derive(Default)]
pub struct Tray {
    pub page: usize,
    clips: Vec<Clip>,
    /// Abierto con Windows + V: en qué ventana se pega lo que se elija, y cuál está marcado.
    pub from: Option<HWND>,
    sel: usize,
    /// Si Windows guarda su historial (Windows + V); entonces la lista es la suya.
    windows: Option<bool>,
    files: Vec<(String, Option<Rc<Img>>)>,
    notes: Vec<String>,
    /// Minuto en que toca, y qué.
    todo: Vec<(i64, String)>,
    pub clock: Option<Clock>,
    pub edit: Option<HWND>,
    pub caret: bool,
    /// Las apps que suenan, y el volumen general, mientras se ve su pestaña.
    pub voices: Option<Vec<Voice>>,
    pub volume: Option<(f32, bool)>,
    first: usize,
    /// Lo que se responde al último clic.
    said: Option<(String, Instant)>,
    /// Dónde se apretó un archivo, por si lo que sigue es arrastrarlo.
    pub press: Option<(f32, f32)>,
    /// Dockito Drop, mientras se ve el código.
    drop: Option<Drop>,
    watch: Option<Watch>,
    pub jobs: Vec<Job>,
    /// Desde cuándo se graba la pantalla, y lo que se cuenta un momento al terminar una captura
    /// (con si salió bien).
    pub rec: Option<Instant>,
    pub news: Option<(String, Instant, bool)>,
    /// Desde cuándo hay algo en curso: los turnos empiezan por eso.
    pub since: Option<Instant>,
    /// Una llamada de Discord, Teams o WhatsApp en curso.
    pub call: Option<super::top::Call>,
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
pub fn copied(owner: HWND) -> Option<String> {
    let (_, text) = clip(owner, &[TEXT], LONGEST * 2)?;
    let text: Vec<u16> = text.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).take_while(|c| *c != 0).collect();
    Some(String::from_utf16_lossy(&text)).filter(|t| !t.trim().is_empty())
}

/// Formatos del portapapeles.
pub const TEXT: u32 = 13;
pub const IMAGE: u32 = 8;
pub const FILES: u32 = 15;

/// Lo copiado, en el primero de esos formatos que tenga. Nada si quien copió pidió que nadie lo mirara.
pub fn clip(owner: HWND, kinds: &[u32], most: usize) -> Option<(u32, Vec<u8>)> {
    unsafe {
        let secret = RegisterClipboardFormatW(w!("ExcludeClipboardContentFromMonitorProcessing"));
        if IsClipboardFormatAvailable(secret).is_ok() {
            return None;
        }
        let kind = *kinds.iter().find(|k| IsClipboardFormatAvailable(**k).is_ok())?;
        // Quien copió a veces aún lo tiene abierto.
        if !(0..5).any(|i| { if i > 0 { std::thread::sleep(Duration::from_millis(10)); } OpenClipboard(Some(owner)).is_ok() }) {
            return None;
        }
        let bytes = |f: u32| -> Option<Vec<u8>> {
            let g = HGLOBAL(GetClipboardData(f).ok()?.0);
            let n = GlobalSize(g);
            let p = GlobalLock(g).cast::<u8>();
            let b = (!p.is_null() && n <= most).then(|| std::slice::from_raw_parts(p, n).to_vec());
            let _ = GlobalUnlock(g);
            b
        };
        let keep = bytes(RegisterClipboardFormatW(w!("CanIncludeInClipboardHistory"))).is_none_or(|b| b.first() != Some(&0));
        let b = if keep { bytes(kind) } else { None };
        let _ = CloseClipboard();
        Some((kind, b?))
    }
}

enum Ask {
    /// Con `true`, justo después de copiar.
    Read(bool),
    Drop(Clip),
    Clear,
    /// Encenderlo, si el usuario lo pide.
    Join,
    /// Lo recién copiado es una foto.
    Photo,
    /// Volver a copiar esa foto del historial, y pegarla ahí si se dice dónde.
    Take(String, Option<isize>),
}

/// Lo último que dijo Windows: si guarda historial, lo que hay en él, y si se preguntó tras copiar. Si no lo guarda, la
/// foto recién copiada, si era una.
static HISTORY: Mutex<Option<(bool, Vec<Clip>, bool)>> = Mutex::new(None);

/// Esa foto, chica y en el centro de un cuadro.
fn thumb(s: &crate::draw::Shot, n: i32) -> Img {
    let mut px = vec![0; (n * n) as usize];
    let (x, y) = ((n - s.w) / 2, (n - s.h) / 2);
    for row in 0..s.h.min(n) {
        let (a, b) = ((row * s.w) as usize, ((y.max(0) + row) * n + x.max(0)) as usize);
        let w = s.w.min(n) as usize;
        px[b..b + w].copy_from_slice(&s.px[a..a + w]);
    }
    Img { n, px }
}

/// Espera, en un hilo, a que esa ventana esté delante y a que se suelte la tecla Windows: entonces lo que se
/// teclee es para ella. Falso si no llegó a estarlo.
pub fn settled(to: isize) -> bool {
    let held = |k: VIRTUAL_KEY| unsafe { GetAsyncKeyState(k.0 as i32) } < 0;
    (0..40).any(|_| {
        std::thread::sleep(Duration::from_millis(25));
        unsafe { GetForegroundWindow() }.0 as isize == to && ![VK_LWIN, VK_RWIN, VK_SHIFT, VK_MENU].into_iter().any(held)
    })
}

/// Si la ventana no llegó a estar delante, queda copiado: se puede pegar a mano.
fn paste_into(to: isize) {
    if settled(to) {
        shell::keys(&[VK_CONTROL, VK_V]);
    }
}

/// El historial de Windows + V. Responde con `WM_CLIPS`; si Windows no lo deja leer, no responde.
/// `known`: las fotos que ya se tienen, para no volver a abrirlas.
fn history(hwnd: HWND, ask: Ask, known: Vec<Clip>, dpi: f32) {
    let hwnd = hwnd.0 as isize;
    std::thread::spawn(move || {
        if let Ask::Join = ask {
            shell::set_dword(w!(r"Software\Microsoft\Clipboard"), w!("EnableClipboardHistory"), 1);
        }
        let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        if !matches!(ask, Ask::Read(false) | Ask::Take(..)) {
            // Windows lo anota un momento después.
            std::thread::sleep(Duration::from_millis(300));
        }
        let n = (THUMB.0 * dpi) as i32;
        let max = (n as u32, (THUMB.1 * dpi) as u32);
        let read = || -> Result<(bool, Vec<Clip>)> {
            if !Clipboard::IsHistoryEnabled()? {
                // Windows no guarda nada: la foto se guarda aquí.
                let new = matches!(ask, Ask::Photo).then(|| clip(HWND(hwnd as *mut _), &[IMAGE], HEAVY)).flatten();
                let new = new.and_then(|(_, dib)| {
                    let s = crate::media::dib(&dib, max).ok()?;
                    Some(Clip { text: String::new(), photo: Some(Arc::new(Photo { id: String::new(), thumb: thumb(&s.0, n), size: s.1, dib })) })
                });
                return Ok((false, new.into_iter().collect()));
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
                let what = i.Content()?;
                if let Ask::Take(id, to) = &ask {
                    if i.Id()? == *id {
                        Clipboard::SetHistoryItemAsContent(&i)?;
                        to.iter().for_each(|t| paste_into(*t));
                        break;
                    }
                    continue;
                }
                let c = match what.GetTextAsync().and_then(|t| t.join()) {
                    Ok(t) => Clip { text: t.to_string(), photo: None },
                    Err(_) if what.Contains(&StandardDataFormats::Bitmap()?)? => {
                        let id = i.Id()?.to_string();
                        let had = known.iter().filter_map(|c| c.photo.clone()).find(|p| p.id == id);
                        let new = || {
                            let s = crate::media::thumb(&what.GetBitmapAsync()?.join()?, max)?;
                            Ok::<_, Error>(Arc::new(Photo { id, dib: vec![], thumb: thumb(&s.0, n), size: s.1 }))
                        };
                        let Ok(p) = had.map_or_else(new, Ok) else { continue };
                        Clip { text: String::new(), photo: Some(p) }
                    }
                    _ => continue,
                };
                if matches!(&ask, Ask::Drop(d) if *d == c) {
                    Clipboard::DeleteItemFromHistory(&i)?;
                } else if c.photo.is_some() || !c.text.trim().is_empty() && c.text.len() <= LONGEST {
                    out.push(c);
                }
            }
            Ok((true, out))
        };
        let said = read();
        if let Ask::Take(..) = ask {
            return;
        }
        if matches!((&ask, &said), (Ask::Join, Ok((false, _)))) {
            // Aquí Windows no se dio por enterado: que lo encienda el usuario.
            shell::open("ms-settings:clipboard", "");
        }
        if let Ok((on, all)) = said {
            *HISTORY.lock().unwrap() = Some((on, all, matches!(ask, Ask::Read(true))));
            let _ = unsafe { PostMessageW(Some(HWND(hwnd as *mut _)), WM_CLIPS, WPARAM(0), LPARAM(0)) };
        }
    });
}

pub fn copy(owner: HWND, text: &str) -> bool {
    put(owner, TEXT, &wide(text).into_iter().flat_map(u16::to_le_bytes).collect::<Vec<_>>())
}

/// Pone algo en el portapapeles, en ese formato.
pub fn put(owner: HWND, kind: u32, b: &[u8]) -> bool {
    unsafe {
        let Ok(g) = GlobalAlloc(GMEM_MOVEABLE, b.len()) else { return false };
        let p = GlobalLock(g).cast::<u8>();
        if !p.is_null() {
            std::ptr::copy_nonoverlapping(b.as_ptr(), p, b.len());
        }
        let _ = GlobalUnlock(g);
        let mut done = false;
        if !p.is_null() && OpenClipboard(Some(owner)).is_ok() {
            // Desde aquí la memoria es de Windows.
            done = EmptyClipboard().is_ok() && SetClipboardData(kind, Some(HANDLE(g.0))).is_ok();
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
pub fn drag(hwnd: HWND, files: &[String]) -> Result<()> {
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
        match self.page { CLIPS => self.clips.len(), SHELF => self.files.len(), NOTES => self.notes.len(), TODO => self.todo.len(), LIVE => self.jobs.len(), MIX => self.voices.as_ref().map_or(0, Vec::len), _ => 0 }
    }

    pub fn scroll(&mut self, up: bool) {
        let (step, seen) = match self.page { SHELF => (5, 10), LIVE => (1, DEEDS), _ => (1, ROWS) };
        self.first = if up { self.first.saturating_sub(step) } else if self.first + seen < self.len() { self.first + step } else { self.first };
    }

    pub fn voice(&self, i: usize) -> Option<Voice> {
        self.voices.as_ref()?.get(i).cloned()
    }

    /// Si la lista se acortó sola, que no quede en blanco.
    pub fn fit(&mut self) {
        self.first = self.first.min(self.len().saturating_sub(ROWS));
    }

    fn say(&mut self, t: &str) {
        self.said = Some((t.into(), Instant::now()));
    }

    /// Hay algo que se perdería al reiniciar Dockito.
    pub fn busy(&self) -> bool {
        self.pinned() || self.clock.is_some() || self.rec.is_some()
    }

    /// Abierto aunque el mouse se vaya.
    pub fn pinned(&self) -> bool {
        self.edit.is_some() || self.drop.is_some() || self.from.is_some()
    }
}

impl App {
    /// Deja de escribir en el notch.
    pub fn tray_quiet(&mut self) {
        if let Some(e) = self.tray.edit.take() {
            let _ = unsafe { DestroyWindow(e) };
        }
        self.tray.from = None;
        self.touch_top();
    }

    fn history(&self, ask: Ask) {
        history(self.hwnd, ask, self.tray.clips.iter().filter(|c| c.photo.is_some()).cloned().collect(), self.dpi);
    }

    /// Windows + V: el notch se abre en lo copiado, y lo que se elija se pega donde se estaba. Otra vez lo cierra.
    pub fn toggle_clips(&mut self) {
        let before = unsafe { GetForegroundWindow() };
        if let Some(w) = self.tray.from {
            self.tray_quiet();
            let _ = unsafe { SetForegroundWindow(w) };
            return;
        }
        let Some(h) = self.raise_notch() else { return };
        self.tray_click(h, Do::Page(CLIPS));
        (self.tray.from, self.tray.sel) = (Some(before), 0);
        shell::focus(h);
        let _ = unsafe { SetFocus(Some(h)) };
    }

    /// Pega ese donde se estaba.
    fn tray_paste(&mut self, i: usize) {
        let (Some(c), Some(w)) = (self.tray.clips.get(i).cloned(), self.tray.from) else { return };
        self.tray_quiet();
        self.top.iter_mut().for_each(|t| t.hover = false);
        let to = w.0 as isize;
        let ready = match &c.photo {
            Some(p) if p.dib.is_empty() => {
                // Está en Windows: lo copia él, y pega el mismo hilo.
                let _ = unsafe { SetForegroundWindow(w) };
                return self.history(Ask::Take(p.id.clone(), Some(to)));
            }
            Some(p) => put(self.hwnd, IMAGE, &p.dib),
            None => copy(self.hwnd, &c.text),
        };
        let _ = unsafe { SetForegroundWindow(w) };
        // Si no se pudo copiar, pegar traería lo de antes.
        if ready {
            std::thread::spawn(move || paste_into(to));
        }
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
        let Some(t) = copied(self.hwnd) else {
            // Sin texto, puede ser una foto: esa se abre en otro hilo.
            if unsafe { IsClipboardFormatAvailable(TEXT).is_err() && IsClipboardFormatAvailable(IMAGE).is_ok() } {
                self.history(Ask::Photo);
            }
            return;
        };
        self.tray_keep(Clip { text: t, photo: None });
        self.history(Ask::Read(true));
        self.touch_top();
    }

    fn tray_keep(&mut self, c: Clip) {
        let list = &mut self.tray.clips;
        list.retain(|o| *o != c);
        list.insert(0, c);
        list.truncate(MOST);
        slim(list, PHOTOS);
    }

    /// Contestó Windows: su historial manda, también en lo que se borró allá.
    pub fn tray_history(&mut self) {
        let Some((on, mut all, fresh)) = HISTORY.lock().unwrap().take() else { return };
        self.tray.windows = Some(on);
        if !on && self.cfg.clips {
            all.drain(..).for_each(|c| self.tray_keep(c));
        }
        let t = &mut self.tray;
        if on && self.cfg.clips {
            // Lo recién copiado puede no haber llegado todavía a su lista.
            if let Some(new) = t.clips.first().filter(|c| fresh && !all.contains(c)) {
                all.insert(0, new.clone());
            }
            t.clips = all;
            t.first = t.first.min(t.clips.len().saturating_sub(1));
            t.sel = t.sel.min(t.clips.len().saturating_sub(1));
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
        let beam = shell::chance().zip(shell::chance()).zip(to).and_then(|((key, secret), to)| Beam::new(ip, beam::base64(&key)[..10].into(), secret, files, to).ok());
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
        self.shelve(got);
        self.touch_top();
    }

    /// Lo que llegó queda a mano en la bandeja.
    pub fn shelve(&mut self, got: Vec<PathBuf>) {
        if !got.is_empty() {
            self.tray.files.splice(0..0, got.into_iter().map(|p| (p.to_string_lossy().into_owned(), None)));
            self.tray.files.truncate(MOST);
            self.tray_files();
            // Se guarda la bandeja, se vea o no.
            let page = std::mem::replace(&mut self.tray.page, SHELF);
            self.tray.save();
            self.tray.page = page;
        }
    }

    /// Los que ya no existen se van solos, y los demás quedan con su icono.
    fn tray_files(&mut self) {
        let n = (48.0 * self.dpi) as i32;
        self.tray.files.retain(|f| Path::new(&f.0).exists());
        self.tray.files.iter_mut().filter(|f| f.1.is_none()).for_each(|f| f.1 = shell::icon(&f.0, n, true).map(Rc::new));
    }

    /// Lo que se está copiando, bajando o instalando. En los juegos y sin barra no se mira.
    fn jobs_tick(&mut self) {
        let want = self.cfg.jobs && self.top.is_some() && !self.fullscreen;
        if want != self.tray.watch.is_some() {
            self.tray.watch = want.then(Watch::new);
        }
        let mut now = self.tray.watch.as_ref().map(Watch::list).unwrap_or_default();
        now.extend(self.hands_job().filter(|_| want));
        now.extend(self.phone_job());
        now.extend(self.change_deed());
        // Con varias se turnan: hay que volver a dibujar aunque nada cambie.
        // Lo que acaba de terminar salta en la isla.
        let fresh = now.iter().find(|j| j.done && matches!(j.kind, Kind::Download | Kind::Copy | Kind::Install) && !self.tray.jobs.iter().any(|o| o.done && o.name == j.name));
        if let Some(j) = fresh {
            let (glyph, rgb) = face(j);
            let what = match j.kind { Kind::Download => tr("Descarga lista", "Download done"), Kind::Copy => tr("Copia lista", "Copy done"), _ => tr("Instalación lista", "Install done") };
            let name = j.name.clone();
            self.isle_says(glyph, rgb, what, &name, false);
        }
        if now != self.tray.jobs || !now.is_empty() {
            if now.len() > self.tray.jobs.len() {
                self.tray.since = Some(Instant::now());
            }
            self.tray.jobs = now;
            self.tray.first = if self.tray.page == LIVE { self.tray.first.min(self.tray.jobs.len().saturating_sub(DEEDS)) } else { self.tray.first };
            self.touch_top();
        }
    }

    /// Mientras dura la transformación, la barrita avanza en cada cuadro.
    pub fn tray_deed(&mut self) {
        let now = self.change_deed();
        self.tray.jobs.retain(|j| j.kind != Kind::Change);
        self.tray.jobs.splice(0..0, now);
        self.touch_top();
    }

    /// Una vez por segundo: lo que ya toca.
    pub fn tray_tick(&mut self) {
        self.drop_tick();
        self.jobs_tick();
        self.shot_tick();
        let now = shell::minute();
        if self.tray.todo.iter().any(|t| t.0 <= now) {
            let (due, rest): (Vec<_>, Vec<_>) = std::mem::take(&mut self.tray.todo).into_iter().partition(|t| t.0 <= now);
            let page = std::mem::replace(&mut self.tray.page, TODO);
            self.tray.todo = rest;
            self.tray.save();
            self.tray.page = page;
            let what = due.iter().map(|t| &*t.1).collect::<Vec<_>>().join("\n");
            if !self.isle_says("\u{e823}", 0xff9f0a, tr("Recordatorio", "Reminder"), &what.replace('\n', " · "), true) {
                shell::toast(self.hwnd, WM_NEWS, &what, tr("Recordatorio", "Reminder"));
            }
            self.touch_top();
        }
        let Some(c) = &self.tray.clock else { return };
        if c.end.is_some() {
            if c.left().is_zero() {
                let text = say!("Pasaron {} min", "{} min have passed", c.total.as_secs() / 60);
                self.tray.clock = None;
                if !self.isle_says("\u{e916}", 0xff9f0a, tr("Se acabó el tiempo", "Time is up"), &text, true) {
                    shell::toast(self.hwnd, WM_NEWS, tr("Se acabó el tiempo", "Time is up"), &text);
                }
            }
            self.touch_top();
        }
    }

    /// Anota algo desde la búsqueda.
    pub fn tray_jot(&mut self, text: &str, remind: bool) {
        let (t, text) = (&mut self.tray, flat(text, 250));
        if !remind {
            t.notes.insert(0, text);
        } else if let Some(new) = agenda::when(&text, shell::minute()) {
            t.todo.push(new);
            t.todo.sort();
        }
        // Se guarda la lista de la pestaña que se ve.
        let page = std::mem::replace(&mut t.page, if remind { TODO } else { NOTES });
        t.save();
        t.page = page;
        self.touch_top();
    }

    /// Un clic en estas pestañas.
    pub fn tray_click(&mut self, h: HWND, act: Do) {
        let t = &mut self.tray;
        match act {
            Do::Page(p) => {
                (t.page, t.first, t.said, t.drop) = (p, 0, None, None);
                self.tray_quiet();
                if p == CLIPS && self.cfg.clips {
                    self.history(Ask::Read(false));
                }
                if p == SHELF {
                    self.tray_files();
                }
            }
            Do::Write => self.tray_write(h),
            Do::Shot(k) => return self.shot_click(k),
            Do::Beam(i) => self.drop_open(i),
            Do::BeamOff => t.drop = None,
            Do::Firewall => shell::open("control.exe", "/name Microsoft.WindowsFirewall /page pageConfigureApps"),
            Do::Sync => self.history(Ask::Join),
            Do::Hit(i) if t.page == CLIPS && t.from.is_some() => return self.tray_paste(i),
            Do::Hit(i) if t.page == LIVE => {
                let Some(j) = t.jobs.get(i).cloned() else { return };
                if j.window != 0 && !j.done {
                    shell::focus(HWND(j.window as _));
                } else if !j.path.is_empty() {
                    self.reveal(&j.path);
                }
            }
            Do::Hit(i) => match t.page {
                SHELF => t.files.get(i).into_iter().for_each(|f| shell::open(&f.0, "")),
                NOTES => if let Some(text) = t.notes.get(i) && copy(self.hwnd, text) {
                    t.say(tr("Copiado", "Copied"));
                },
                CLIPS => if let Some(c) = t.clips.get(i).cloned() {
                    let done = match &c.photo {
                        Some(p) if p.dib.is_empty() => {
                            self.history(Ask::Take(p.id.clone(), None));
                            true
                        }
                        Some(p) => put(self.hwnd, IMAGE, &p.dib),
                        None => copy(self.hwnd, &c.text),
                    };
                    if done {
                        self.tray.say(tr("Copiado", "Copied"));
                    }
                },
                _ => {}
            },
            Do::Erase(i) => {
                if t.page == CLIPS && i < t.len() {
                    let c = t.clips.remove(i);
                    self.history(Ask::Drop(c));
                } else if i < t.len() {
                    match t.page { SHELF => _ = t.files.remove(i), NOTES => _ = t.notes.remove(i), _ => _ = t.todo.remove(i) }
                }
                let t = &mut self.tray;
                (t.first, t.sel) = (t.first.min(t.len().saturating_sub(1)), t.sel.min(t.len().saturating_sub(1)));
                t.save();
            }
            Do::Clear => {
                match t.page { CLIPS => t.clips.clear(), SHELF => t.files.clear(), _ => {} }
                if t.page == CLIPS {
                    self.history(Ask::Clear);
                }
                let t = &mut self.tray;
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
        let t = &mut self.tray;
        if let (Some(w), CLIPS) = (t.from, t.page) {
            match key {
                VK_ESCAPE => {
                    self.tray_quiet();
                    let _ = unsafe { SetForegroundWindow(w) };
                }
                VK_RETURN => {
                    let i = t.sel;
                    self.tray_paste(i);
                }
                VK_DELETE => {
                    let i = t.sel;
                    self.tray_click(h, Do::Erase(i));
                }
                VK_UP | VK_DOWN => {
                    t.sel = if key == VK_UP { t.sel.saturating_sub(1) } else { (t.sel + 1).min(t.len().saturating_sub(1)) };
                    t.first = t.first.clamp((t.sel + 1).saturating_sub(ROWS), t.sel);
                    self.touch_top();
                }
                _ => {}
            }
            return;
        }
        match key {
            VK_ESCAPE => self.tray_quiet(),
            VK_RETURN => self.tray_click(h, Do::Enter),
            _ => self.touch_top(),
        }
    }
}

impl Ui<'_> {
    /// La fila de pestañas.
    pub fn tray_tabs(&mut self, mid: f32, cy: f32, t: &Tray, ready: bool) {
        const ALL: [(usize, &str); 9] = [(MUSIC, "\u{e8d6}"), (MIX, "\u{e9e9}"), (CLIPS, "\u{e77f}"), (SHELF, "\u{e7b8}"), (NOTES, "\u{e70b}"), (TIMER, "\u{e916}"), (TODO, "\u{ea8f}"), (SHOT, "\u{e7a8}"), (LIVE, "\u{e895}")];
        let (page, n) = (t.page, if t.jobs.is_empty() && t.page != LIVE { 8 } else { 9 });
        for (at, (i, glyph)) in ALL.into_iter().enumerate().take(n) {
            let x = mid + (at as f32 - (n - 1) as f32 / 2.0) * 46.0;
            let hot = ready && self.zone(x - 23.0, cy - 15.0, 46.0, 30.0, Do::Page(i));
            if hot || i == page {
                self.fill(x - 18.0, cy - 13.0, 36.0, 26.0, 13.0, 0xffffff, if i == page { 0.2 } else { 0.1 });
            }
            self.text(glyph, x, cy, 0.5, 14.0, 400, if i == page { WHITE } else { 0xc8c8ce });
        }
    }

    /// El volumen general y, debajo, el de cada app.
    fn mixer(&mut self, left: f32, right: f32, t: &Tray, ready: bool) {
        self.loudness(left, right, 31.0, t.volume, ready);
        let Some(all) = &t.voices else { return };
        if all.is_empty() {
            return self.text(tr("Ninguna app está sonando", "No app is playing sound"), (left + right) / 2.0, 140.0, 0.5, 13.0, 400, GRAY);
        }
        for (row, (i, v)) in all.iter().enumerate().skip(t.first).take(ROWS).enumerate() {
            let cy = TOP + 14.0 + row as f32 * LINE;
            let level = if v.mute { 0.0 } else { v.level };
            if ready {
                self.zone(left - 4.0, cy - 15.0, 136.0, 30.0, Do::Hush(i));
            }
            let r = self.px(left, cy - 11.0, 22.0, 22.0);
            let a = self.a;
            match &v.icon {
                Some(img) => self.c.image(img, r, if v.mute { 0.35 * a } else { a }),
                None => self.text("\u{ecaa}", left + 11.0, cy, 0.5, 18.0, 400, WHITE),
            }
            self.fit(&v.name, left + 32.0, cy, 0.0, 13.0, 400, if v.mute { GRAY } else { WHITE }, 98.0);
            let (x, w) = (left + 140.0, right - left - 174.0);
            let hot = ready && self.zone(x, cy - 12.0, w, 24.0, Do::Voice(i));
            let h = if hot { 7.0 } else { 5.0 };
            let (whole, part) = (self.exact(x, cy - h / 2.0, w, h), self.exact(x, cy - h / 2.0, (w * level).max(h), h));
            self.c.rrect(whole, whole.h, 0xffffff, 0.22 * a, 0.0);
            if level > 0.0 {
                self.c.rrect(part, part.h, 0xffffff, 0.95 * a, 0.0);
            }
            if v.mute {
                self.text("\u{e74f}", right, cy, 1.0, 12.0, 400, GRAY);
            } else {
                self.text(&format!("{:.0}", level * 100.0), right, cy, 1.0, 11.0, 400, 0xc8c8ce);
            }
        }
        self.bar(Rect { x: right - 4.0, y: TOP, w: 18.0, h: ROWS as f32 * LINE }, t.first as f32, ROWS as f32, all.len() as f32);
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
        if t.page == MIX {
            return self.mixer(left, right, t, ready);
        }
        if t.page == LIVE {
            return self.deeds(left, right, t, ready);
        }
        if t.page == SHOT {
            return self.shot_page(left, right, t, said, ready);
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
            let marked = t.page == CLIPS && t.from.is_some() && t.sel == k;
            if hot || marked {
                self.fill(left - 8.0, y + 1.0, right - left + 16.0, LINE - 2.0, 9.0, 0xffffff, if marked { 0.2 } else { 0.12 });
            }
            if let Some(p) = t.clips.get(k).filter(|_| t.page == CLIPS).and_then(|c| c.photo.as_ref()) {
                let r = self.px(left, cy - THUMB.0 / 2.0, THUMB.0, THUMB.0);
                self.c.image(&p.thumb, r, self.a);
                self.text(&say!("Imagen, {} × {}", "Image, {} × {}", p.size.0, p.size.1), left + THUMB.0 + 12.0, cy, 0.0, 13.0, 400, WHITE);
                if hot {
                    self.cross(right - 4.0, cy, Do::Erase(k));
                }
                continue;
            }
            let (text, when) = match t.page {
                CLIPS => (flat(&t.clips[k].text, 90), String::new()),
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

    /// Lo que está en curso.
    fn deeds(&mut self, left: f32, right: f32, t: &Tray, ready: bool) {
        self.text(tr("En curso", "In progress"), left, 31.0, 0.0, 15.0, 600, WHITE);
        if t.jobs.is_empty() {
            return self.text(tr("Nada por ahora", "Nothing right now"), (left + right) / 2.0, 78.0, 0.5, 13.0, 400, GRAY);
        }
        for (k, j) in t.jobs.iter().enumerate().skip(t.first).take(DEEDS) {
            let y = 50.0 + (k - t.first) as f32 * DEED;
            let (glyph, rgb) = face(j);
            let goes = j.window != 0 && !j.done || !j.path.is_empty();
            if ready && self.zone(left - 8.0, y, right - left + 16.0, DEED - 2.0, if goes { Do::Hit(k) } else { Do::Nothing }) && goes {
                self.fill(left - 8.0, y, right - left + 16.0, DEED - 2.0, 12.0, 0xffffff, 0.12);
            }
            self.fill(left, y + 9.0, 34.0, 34.0, 17.0, rgb, 1.0);
            self.text(glyph, left + 17.0, y + 26.0, 0.5, 15.0, 400, WHITE);
            let (x, mut w) = (left + 46.0, right - left - 46.0);
            if let (Some(p), false) = (j.part, j.done) {
                self.text(&share(p), right, y + 17.0, 1.0, 13.0, 600, WHITE);
                w -= 48.0;
            }
            self.fit(&j.name, x, y + 17.0, 0.0, 13.5, 600, WHITE, w);
            match j.part.filter(|_| !j.done) {
                Some(p) => {
                    let w = right - x;
                    self.fill(x, y + 33.0, w, 5.0, 2.5, 0xffffff, 0.22);
                    self.fill(x, y + 33.0, (w * p).max(5.0), 5.0, 2.5, rgb, 1.0);
                }
                None => self.fit(if j.note.is_empty() { tr("Listo", "Done") } else { &j.note }, x, y + 35.0, 0.0, 12.0, 400, GRAY, w),
            }
        }
    }

    /// El código QR y cómo va.
    /// Un código QR en un cuadro blanco.
    pub fn qr(&mut self, code: &[Vec<bool>], left: f32, top: f32, size: f32) {
        self.fill(left, top, size, size, 16.0, 0xffffff, 1.0);
        // Cuadritos de píxeles enteros: con bordes borrosos a la cámara le cuesta más.
        let n = code.len() as f32;
        let each = (size * self.s / (n + 8.0)).floor().max(1.0);
        let (x0, y0) = (((left + size / 2.0) * self.s - each * n / 2.0).round(), ((top + size / 2.0) * self.s - each * n / 2.0).round());
        for (y, row) in code.iter().enumerate() {
            for (x, _) in row.iter().enumerate().filter(|b| *b.1) {
                self.c.rrect(Rect { x: x0 + x as f32 * each, y: y0 + y as f32 * each, w: each, h: each }, 0.0, 0x000000, self.a, 0.0);
            }
        }
    }

    fn drop_card(&mut self, left: f32, right: f32, d: &Drop, said: Option<&str>, ready: bool) {
        const BOX: f32 = 184.0;
        self.qr(&d.code, left, 22.0, BOX);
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

/// Dibujo y color de una actividad.
fn face(j: &Job) -> (&'static str, u32) {
    match j.kind {
        _ if j.done => ("\u{e73e}", 0x30d158),
        Kind::Copy => ("\u{e8c8}", 0x0a84ff),
        Kind::Download => ("\u{e896}", 0x0a84ff),
        Kind::Install => ("\u{e74c}", 0xbf5af2),
        Kind::Seen => ("\u{e7f4}", 0x30d158),
        Kind::Change => ("\u{e790}", 0xbf5af2),
    }
}

fn share(p: f32) -> String {
    say!("{:.0} %", "{:.0}%", p * 100.0)
}

/// Alto del notch en esa pestaña.
pub fn deep(t: &Tray) -> f32 {
    if t.page == LIVE { TABS + 58.0 + t.jobs.len().clamp(1, DEEDS) as f32 * DEED } else { TALL }
}

/// Lo que se ve recogido: el temporizador y lo que esté en curso, por turnos.
pub struct Peek {
    pub glyph: &'static str,
    pub rgb: u32,
    pub text: String,
    /// Lo corto que va a la derecha.
    pub side: String,
    pub part: Option<f32>,
    pub job: bool,
}

/// `song`: hay una canción, que también tiene su turno.
pub fn peek(t: &Tray, song: bool, secs: f64) -> Option<Peek> {
    // La llamada va primero, y en rojo si el micrófono está callado.
    if let Some(c) = &t.call {
        return Some(Peek { glyph: "\u{e717}", rgb: if c.quiet { 0xff453a } else { 0x30d158 }, text: minutes(c.since.elapsed()), side: String::new(), part: None, job: false });
    }
    if let Some(r) = t.rec {
        return Some(Peek { glyph: "\u{ea3b}", rgb: 0xff453a, text: minutes(r.elapsed()), side: "●".into(), part: None, job: false });
    }
    if let Some((text, _, ok)) = &t.news {
        let (glyph, rgb) = if *ok { ("\u{e73e}", 0x30d158) } else { ("\u{e7ba}", 0xff9f0a) };
        return Some(Peek { glyph, rgb, text: text.clone(), side: String::new(), part: None, job: true });
    }
    // Lo que acaba de terminar no espera turno.
    if t.jobs.iter().all(|j| !j.done) {
        let turns = t.jobs.len() + (t.clock.is_some() || song && !t.jobs.is_empty()) as usize;
        let i = (secs / 4.0) as usize % turns.max(1);
        if i == t.jobs.len() {
            return t.clock.as_ref().map(|c| Peek { glyph: "\u{e916}", rgb: 0xff9f0a, text: c.text(), side: String::new(), part: None, job: false });
        }
        return t.jobs.get(i).map(shown);
    }
    t.jobs.iter().find(|j| j.done).map(shown)
}

fn shown(j: &Job) -> Peek {
    let (glyph, rgb) = face(j);
    // De una descarga, cuánto lleva.
    let side = if j.done { String::new() } else { j.part.map_or(j.note.split(" · ").next().filter(|_| j.kind == Kind::Download).unwrap_or_default().into(), share) };
    Peek { glyph, rgb, text: j.name.clone(), side, part: j.part, job: true }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clock_and_lists() {
        let c = Clock { total: Duration::from_secs(300), left: Duration::from_millis(299_200), end: None };
        assert_eq!(c.text(), "5:00");
        assert_eq!(Clock { total: Duration::from_secs(300), left: Duration::from_secs(3725), end: None }.text(), "1:02:05");
        assert_eq!(flat("  uno\n dos\t\ttres ", 8), "uno dos ");
        let job = |name: &str, done| Job { kind: Kind::Copy, name: name.into(), note: String::new(), part: Some(0.4), done, window: 1, path: String::new() };
        let mut t = Tray { jobs: vec![job("a", false), job("b", false)], ..Default::default() };
        let turns = |t: &Tray, song| [0.0, 4.0, 8.0].map(|s| peek(t, song, s).map(|p| p.text).unwrap_or_default());
        assert_eq!(turns(&t, false), ["a", "b", "a"]);
        assert_eq!(turns(&t, true), ["a", "b", ""], "la canción también tiene turno");
        t.jobs.push(job("c", true));
        assert_eq!(turns(&t, true), ["c", "c", "c"]);
        t.jobs.clear();
        t.clock = Some(c);
        assert_eq!(turns(&t, true), ["5:00", "5:00", "5:00"]);
        let mut t = Tray { page: CLIPS, clips: vec!["x".into(); 7], ..Default::default() };
        (0..9).for_each(|_| t.scroll(false));
        assert_eq!(t.first, 2);
        (0..9).for_each(|_| t.scroll(true));
        assert_eq!(t.first, 0);
        // Las fotos se guardan hasta donde quepan; los textos siempre.
        let photo = |n| Clip { text: String::new(), photo: Some(Arc::new(Photo { id: String::new(), dib: vec![1; n], size: (1, 1), thumb: Img { n: 1, px: vec![0] } })) };
        let mut all = vec![photo(40), "a".into(), photo(50), photo(30), "b".into()];
        slim(&mut all, 100);
        assert_eq!(all.iter().map(|c| c.photo.as_ref().map_or(0, |p| p.dib.len())).collect::<Vec<_>>(), [40, 0, 50, 0]);
        assert!(photo(3) == photo(3) && photo(3) != photo(4) && photo(3) != "a".into());
        // Una foto apaisada queda en el centro del cuadro.
        let t = thumb(&crate::draw::Shot { w: 4, h: 2, px: vec![7; 8] }, 4);
        assert_eq!(t.px, [0, 0, 0, 0, 7, 7, 7, 7, 7, 7, 7, 7, 0, 0, 0, 0]);
    }
}
