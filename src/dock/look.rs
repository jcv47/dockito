//! Vista previa como la del Mac: Espacio muestra el archivo elegido sin
//! abrirlo, y otra vez Espacio la cierra. Imágenes, PDF, texto, video y música
//! los lee Dockito; Word, Excel y demás, la vista previa que su programa haya
//! instalado en Windows. Desde Finder vive en su mismo proceso; desde el
//! escritorio o el Explorador, en uno propio que termina al cerrarla.

use super::{finder::{self, Cmd}, settings::*, *};
use crate::{draw::Shot, media};
use std::{cell::Cell, path::Path, sync::{Arc, atomic::{AtomicU32, Ordering::Relaxed}, mpsc::{Receiver, Sender, channel}}};
use windows::Win32::{
    Globalization::*,
    Graphics::Dwm::DwmExtendFrameIntoClientArea,
    Media::MediaFoundation::*,
    Storage::EnhancedStorage::*,
    System::{Com::StructuredStorage::PROPVARIANT, Ole::OleInitialize},
    UI::{Controls::{MARGINS, SetWindowTheme}, Shell::{Common::*, PropertiesSystem::*}},
};

const TOP: f32 = 48.0;
/// La franja de abajo, con los controles de un video o las páginas de un PDF.
const BAR: f32 = 44.0;
const WM_READY: u32 = WM_APP + 1;
const T_PLAY: usize = 1;
/// Hasta dónde se lee un archivo de texto.
const TEXT: usize = 400_000;

enum Kind {
    Info,
    Picture(Shot),
    /// Página, su número y cuántas hay.
    Page(Shot, u32, u32),
    Text(String),
    /// Tamaño del video; cero si solo es sonido.
    Play(u32, u32),
    /// La vista previa de otro programa.
    App(GUID),
}

struct Found {
    turn: u32,
    path: String,
    kind: Kind,
    icon: Option<Img>,
    /// Tipo, tamaño, fecha y medidas.
    facts: [String; 4],
}

/// Lo que vive dentro de la ventana.
enum Guest {
    Text(HWND, HFONT),
    Play(IMFPMediaPlayer, HWND),
    App(IPreviewHandler),
}

impl Drop for Guest {
    fn drop(&mut self) {
        unsafe {
            match self {
                Guest::Text(h, font) => {
                    let _ = DestroyWindow(*h);
                    let _ = DeleteObject((*font).into());
                }
                Guest::Play(p, h) => {
                    let _ = p.Shutdown();
                    let _ = DestroyWindow(*h);
                }
                Guest::App(a) => _ = a.Unload(),
            }
        }
    }
}

struct Look {
    hwnd: HWND,
    /// En su propio proceso.
    alone: bool,
    /// Última vez que Espacio seguía pulsado desde que la abrió.
    held: Cell<u32>,
    view: Box<dyn Fn() -> Option<IFolderView2>>,
    cfg: Config,
    light: bool,
    s: Cell<f32>,
    turn: Arc<AtomicU32>,
    tx: Sender<Found>,
    rx: Receiver<Found>,
    // Llamar a Windows puede volver a entrar aquí: ninguno queda prestado
    // mientras se llama a algo que no sea dibujar.
    path: RefCell<String>,
    name: RefCell<String>,
    /// Programa con el que se abre.
    app: RefCell<String>,
    found: RefCell<Option<Found>>,
    guest: RefCell<Option<Guest>>,
    zones: RefCell<Vec<(Rect, Do)>>,
    mouse: Cell<(f32, f32)>,
}

thread_local!(static LOOK: RefCell<Option<Rc<Look>>> = const { RefCell::new(None) });

fn this() -> Option<Rc<Look>> {
    LOOK.with_borrow(Clone::clone)
}

// ---------------------------------------------------------------- lo que usa Finder

/// Muestra lo elegido, o cierra la vista previa si ya estaba.
pub fn toggle(owner: HWND, view: impl Fn() -> Option<IFolderView2> + 'static) {
    if !close() {
        let _ = open(Some(owner), Box::new(view));
    }
}

/// Devuelve si había una abierta.
pub fn close() -> bool {
    let Some(l) = LOOK.take() else { return false };
    l.turn.fetch_add(1, Relaxed);
    l.guest.take();
    unsafe {
        let _ = DestroyWindow(l.hwnd);
        if l.alone {
            PostQuitMessage(0);
        }
    }
    true
}

pub fn owns(h: HWND) -> bool {
    this().is_some_and(|l| l.hwnd == h || unsafe { IsChild(l.hwnd, h) }.as_bool())
}

/// Se eligió otro archivo en la lista.
pub fn follow() {
    if let Some(l) = this() {
        l.show();
    }
}

/// Devuelve si la tecla era para la vista previa.
pub fn key(msg: &MSG) -> bool {
    let Some(l) = this().filter(|_| msg.message == WM_KEYDOWN && owns(msg.hwnd)) else { return false };
    match VIRTUAL_KEY(msg.wParam.0 as u16) {
        // Al dejarla pulsada llegan más: ninguna es para cerrar.
        VK_SPACE if msg.lParam.0 & 1 << 30 != 0 || msg.time.wrapping_sub(l.held.get()) < 400 => l.held.set(msg.time),
        VK_SPACE | VK_ESCAPE => _ = close(),
        VK_RETURN => l.run(Cmd::Open),
        VK_LEFT | VK_UP if msg.hwnd == l.hwnd => l.step(-1),
        VK_RIGHT | VK_DOWN if msg.hwnd == l.hwnd => l.step(1),
        VK_PRIOR => l.turn_page(-1),
        VK_NEXT => l.turn_page(1),
        _ => return false,
    }
    true
}

/// `--finder --vista ventana`: el escritorio o una ventana del Explorador.
pub fn run(from: HWND) {
    // Si había otra, esta la reemplaza.
    if let Ok(old) = unsafe { FindWindowW(w!("DockitoVista"), None) }
        && unsafe { GetWindow(old, GW_OWNER) }.is_err()
    {
        let _ = unsafe { PostMessageW(Some(old), WM_CLOSE, WPARAM(0), LPARAM(0)) };
    }
    let Some(view) = (if shell::class_is(from, w!("CabinetWClass")) { finder::view_of(from) } else { finder::desktop() }) else { return };
    finder::dark_lists(finder::is_light(&shell::config()));
    if open(None, Box::new(move || Some(view.clone()))).is_none() {
        return;
    }
    let mut msg = MSG::default();
    while unsafe { GetMessageW(&mut msg, None, 0, 0) }.as_bool() {
        if key(&msg) {
            continue;
        }
        unsafe {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

fn open(owner: Option<HWND>, view: Box<dyn Fn() -> Option<IFolderView2>>) -> Option<()> {
    chosen(&view()?)?;
    unsafe {
        // Las vistas previas de otros programas lo necesitan.
        let _ = OleInitialize(None);
        let inst: HINSTANCE = GetModuleHandleW(None).ok()?.into();
        let class = w!("DockitoVista");
        let wc = WNDCLASSW { lpfnWndProc: Some(proc), hInstance: inst, lpszClassName: class, hCursor: LoadCursorW(None, IDC_ARROW).ok()?, ..Default::default() };
        RegisterClassW(&wc);
        let hwnd = CreateWindowExW(WS_EX_TOOLWINDOW, class, w!("Dockito"), WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN, 0, 0, 100, 100, owner, None, Some(inst), None).ok()?;
        let _ = DwmExtendFrameIntoClientArea(hwnd, &MARGINS { cyTopHeight: 1, ..Default::default() });
        let cfg = shell::config();
        let (tx, rx) = channel();
        let l = Rc::new(Look {
            hwnd, alone: owner.is_none(), held: Cell::new(0), view, light: finder::is_light(&cfg), cfg, s: Cell::new(GetDpiForSystem() as f32 / 96.0), turn: Arc::default(), tx, rx,
            path: Default::default(), name: Default::default(), app: Default::default(), found: Default::default(), guest: Default::default(), zones: Default::default(), mouse: Cell::new((-1.0, -1.0)),
        });
        LOOK.set(Some(l.clone()));
        l.show();
        // Casi siempre está listo enseguida: así nace ya con su tamaño.
        match l.rx.recv_timeout(Duration::from_millis(350)) {
            Ok(f) => l.ready(f),
            Err(_) => l.size(520.0, 240.0),
        }
        l.held.set(windows::Win32::System::SystemInformation::GetTickCount());
        // Desde Finder, el teclado sigue en la lista: las flechas pasan de archivo.
        let _ = ShowWindow(hwnd, if owner.is_some() { SW_SHOWNOACTIVATE } else { SW_SHOWNORMAL });
        if owner.is_none() {
            shell::focus(hwnd);
        }
    }
    Some(())
}

// ---------------------------------------------------------------- qué es el archivo

fn chosen(v: &IFolderView2) -> Option<IShellItem> {
    unsafe { v.GetSelection(false).ok()?.GetItemAt(0).ok() }
}

/// Un dato del archivo, escrito como lo escribe Windows.
pub fn fact(i: &IShellItem2, key: &PROPERTYKEY) -> String {
    unsafe {
        let Ok(v) = i.GetProperty(key) else { return String::new() };
        let Ok(p) = PSFormatForDisplayAlloc(key, &v, PDFF_DEFAULT) else { return String::new() };
        let s = p.to_string().unwrap_or_default();
        CoTaskMemFree(Some(p.0 as *const _));
        // Las medidas traen marcas invisibles de dirección de lectura.
        s.replace(['\u{200e}', '\u{200f}', '\u{202a}', '\u{202c}'], "")
    }
}

/// Lo que Windows tiene registrado para esa extensión.
fn registered(ext: &str, what: ASSOCSTR, extra: PCWSTR) -> Option<String> {
    let mut buf = [0u16; 260];
    let mut n = buf.len() as u32;
    let ext = wide(&format!(".{ext}"));
    unsafe { AssocQueryStringW(ASSOCF_NOTRUNCATE | ASSOCF_INIT_IGNOREUNKNOWN, what, PCWSTR(ext.as_ptr()), extra, Some(PWSTR(buf.as_mut_ptr())), &mut n) }.ok().ok()?;
    Some(String::from_utf16_lossy(&buf[..n.saturating_sub(1) as usize])).filter(|s| !s.is_empty())
}

/// El archivo como texto, si lo es.
fn read(path: &str) -> Option<String> {
    use std::io::Read;
    let mut b = vec![];
    fs::File::open(path).ok()?.take(TEXT as u64).read_to_end(&mut b).ok()?;
    let ansi = |b: &[u8]| unsafe {
        let n = MultiByteToWideChar(CP_ACP, Default::default(), b, None);
        let mut w = vec![0; n as usize];
        MultiByteToWideChar(CP_ACP, Default::default(), b, Some(&mut w));
        String::from_utf16_lossy(&w)
    };
    let wide = |f: fn([u8; 2]) -> u16| String::from_utf16_lossy(&b[2..].as_chunks::<2>().0.iter().map(|c| f(*c)).collect::<Vec<_>>());
    let mut t = match b[..] {
        [0xff, 0xfe, ..] => wide(u16::from_le_bytes),
        [0xfe, 0xff, ..] => wide(u16::from_be_bytes),
        _ if b.contains(&0) => return None,
        _ => match std::str::from_utf8(&b) {
            Ok(t) => t.trim_start_matches('\u{feff}').into(),
            // Cortado a mitad de una letra.
            Err(e) if e.error_len().is_none() => String::from_utf8_lossy(&b[..e.valid_up_to()]).into(),
            Err(_) => ansi(&b),
        },
    };
    if b.len() == TEXT {
        t.push_str("\n…");
    }
    Some(t.replace("\r\n", "\n").replace('\n', "\r\n"))
}

fn kind(path: &str, page: u32, (w, h): (u32, u32)) -> Kind {
    if !Path::new(path).is_file() {
        return Kind::Info;
    }
    let ext = Path::new(path).extension().unwrap_or_default().to_string_lossy().to_lowercase();
    if ext == "pdf" && let Ok((s, all)) = media::page(path, page, (w, h - (h as f32 * 0.06) as u32)) {
        return Kind::Page(s, page.min(all.saturating_sub(1)), all);
    }
    let (mut what, mut flag) = (PERCEIVED_TYPE_UNKNOWN, 0);
    let _ = unsafe { AssocGetPerceivedType(PCWSTR(wide(&format!(".{ext}")).as_ptr()), &mut what, &mut flag, None) };
    match what {
        PERCEIVED_TYPE_VIDEO | PERCEIVED_TYPE_AUDIO => {
            let item = item(path);
            let n = |k| item.as_ref().and_then(|i| unsafe { i.GetUInt32(k) }.ok()).unwrap_or(0);
            return if what == PERCEIVED_TYPE_AUDIO { Kind::Play(0, 0) } else { Kind::Play(n(&PKEY_Video_FrameWidth), n(&PKEY_Video_FrameHeight)) };
        }
        PERCEIVED_TYPE_TEXT => return read(path).map_or(Kind::Info, Kind::Text),
        _ => {}
    }
    if let Ok(s) = media::picture(path, (w, h), false) {
        return Kind::Picture(s);
    }
    let id = registered(&ext, ASSOCSTR_SHELLEXTENSION, w!("{8895b1c6-b41f-4c1c-a562-0d564250836f}"));
    if let Some(id) = id.and_then(|id| unsafe { CLSIDFromString(&HSTRING::from(id)) }.ok()) {
        return Kind::App(id);
    }
    read(path).map_or(Kind::Info, Kind::Text)
}

pub fn item(path: &str) -> Option<IShellItem2> {
    unsafe { SHCreateItemFromParsingName(PCWSTR(wide(path).as_ptr()), None) }.ok()
}

/// Crea el reproductor de Windows. `mfplay.dll` se busca aquí porque hay
/// ediciones de Windows que no la traen.
fn player(path: &str, on: HWND) -> Option<IMFPMediaPlayer> {
    type Make = unsafe extern "system" fn(PCWSTR, BOOL, i32, *mut core::ffi::c_void, HWND, *mut Option<IMFPMediaPlayer>) -> HRESULT;
    let f = shell::function(w!("mfplay.dll"), s!("MFPCreateMediaPlayer"))?;
    let mut p = None;
    unsafe { std::mem::transmute::<unsafe extern "system" fn() -> isize, Make>(f)(PCWSTR(wide(path).as_ptr()), true.into(), 0, std::ptr::null_mut(), on, &mut p) }.ok().ok()?;
    p
}

fn handler(id: &GUID, path: &str, on: HWND, r: &RECT) -> Result<IPreviewHandler> {
    unsafe {
        let h: IPreviewHandler = CoCreateInstance(id, None, CLSCTX_LOCAL_SERVER)?;
        let name = wide(path);
        if let Ok(i) = h.cast::<IInitializeWithStream>() {
            i.Initialize(&SHCreateStreamOnFileEx(PCWSTR(name.as_ptr()), (STGM_READ | STGM_SHARE_DENY_NONE).0, 0, false, None)?, STGM_READ.0)?;
        } else if let Ok(i) = h.cast::<IInitializeWithFile>() {
            i.Initialize(PCWSTR(name.as_ptr()), STGM_READ.0)?;
        } else {
            h.cast::<IInitializeWithItem>()?.Initialize(&item(path).ok_or(E_FAIL)?, STGM_READ.0)?;
        }
        h.SetWindow(on, r)?;
        h.SetRect(r)?;
        h.DoPreview()?;
        Ok(h)
    }
}

// ---------------------------------------------------------------- la ventana

impl Look {
    fn px(&self, v: f32) -> i32 {
        (v * self.s.get()).round() as i32
    }

    fn client(&self) -> (i32, i32) {
        let mut r = RECT::default();
        let _ = unsafe { GetClientRect(self.hwnd, &mut r) };
        (r.right, r.bottom)
    }

    /// La pantalla donde está lo que se mira, sin barras.
    fn area(&self) -> RECT {
        unsafe {
            let near = GetWindow(self.hwnd, GW_OWNER).unwrap_or(self.hwnd);
            let mut mi = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
            let _ = GetMonitorInfoW(MonitorFromWindow(near, MONITOR_DEFAULTTOPRIMARY), &mut mi);
            mi.rcWork
        }
    }

    /// Lo más grande que puede ser el contenido.
    fn room(&self) -> (u32, u32) {
        if unsafe { IsZoomed(self.hwnd) }.as_bool() {
            let (w, h) = self.client();
            return (w as u32, (h - self.px(TOP)).max(1) as u32);
        }
        let a = self.area();
        (((a.right - a.left) as f32 * 0.8) as u32, ((a.bottom - a.top) as f32 * 0.86) as u32 - self.px(TOP) as u32)
    }

    fn redraw(&self) {
        let _ = unsafe { InvalidateRect(Some(self.hwnd), None, false) };
    }

    /// Muestra lo que esté elegido, si no es lo que ya se ve.
    fn show(&self) {
        let Some(i) = (self.view)().and_then(|v| chosen(&v)) else { return };
        let path = finder::called(&i, SIGDN_DESKTOPABSOLUTEPARSING);
        if path == *self.path.borrow() {
            return;
        }
        self.name.replace(finder::called(&i, SIGDN_NORMALDISPLAY));
        let ext = Path::new(&path).extension().unwrap_or_default().to_string_lossy().into_owned();
        let app = if Path::new(&path).is_file() { registered(&ext, ASSOCSTR_FRIENDLYAPPNAME, PCWSTR::null()) } else { None };
        self.app.replace(app.unwrap_or_default());
        self.path.replace(path);
        self.load(0);
    }

    fn load(&self, page: u32) {
        let turn = self.turn.fetch_add(1, Relaxed) + 1;
        let (path, room, now, tx, hwnd) = (self.path.borrow().clone(), self.room(), self.turn.clone(), self.tx.clone(), self.hwnd.0 as isize);
        let n = self.px(128.0);
        std::thread::spawn(move || {
            let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
            // De un acceso directo interesa el archivo al que lleva.
            let real = shell::points_to(&path).map(|l| l.0).filter(|p| Path::new(p).is_file() && !p.to_lowercase().ends_with(".exe")).unwrap_or(path);
            let kind = kind(&real, page, room);
            // Mientras se leía pudo elegirse otro.
            if now.load(Relaxed) != turn {
                return;
            }
            let facts = item(&real).map_or(Default::default(), |i| [&PKEY_ItemTypeText, &PKEY_Size, &PKEY_DateModified, &PKEY_Image_Dimensions].map(|k| fact(&i, k)));
            let icon = shell::icon(&real, n, matches!(kind, Kind::Play(0, _))).or_else(|| shell::icon(&real, n, false));
            let _ = tx.send(Found { turn, path: real, kind, icon, facts });
            let _ = unsafe { PostMessageW(Some(HWND(hwnd as *mut _)), WM_READY, WPARAM(0), LPARAM(0)) };
        });
    }

    fn ready(&self, f: Found) {
        if f.turn != self.turn.load(Relaxed) {
            return;
        }
        self.guest.take();
        let _ = unsafe { KillTimer(Some(self.hwnd), T_PLAY) };
        let s = self.s.get();
        let (rw, rh) = self.room();
        let (rw, rh) = (rw as f32 / s, rh as f32 / s);
        let (w, h) = match &f.kind {
            Kind::Info => (520.0, 190.0),
            Kind::Picture(p) => (p.w as f32 / s, p.h as f32 / s),
            Kind::Page(p, ..) => (p.w as f32 / s, p.h as f32 / s + BAR),
            Kind::Text(_) => (760.0, rh.min(720.0)),
            Kind::Play(0, _) | Kind::Play(_, 0) => (440.0, 210.0 + BAR),
            Kind::Play(w, h) => {
                let (w, h) = (*w as f32 / s, *h as f32 / s);
                let k = (rw / w).min((rh - BAR) / h).min(1.0);
                (w * k, h * k + BAR)
            }
            Kind::App(_) => (rw.min(960.0), rh),
        };
        let (path, kind) = (f.path.clone(), match &f.kind {
            Kind::Text(t) => Some((t.clone(), None)),
            Kind::App(id) => Some((String::new(), Some(*id))),
            _ => None,
        });
        let turn = f.turn;
        let video = if let Kind::Play(w, _) = f.kind { Some(w > 0) } else { None };
        self.found.replace(Some(f));
        self.size(w, h);
        let r = self.body();
        let guest = unsafe {
            let child = |class, style| CreateWindowExW(WINDOW_EX_STYLE(0), class, None, WS_CHILD | WS_VISIBLE | style, r.left, r.top, r.right - r.left, r.bottom - r.top, Some(self.hwnd), None, None, None);
            match (kind, video) {
                (Some((_, Some(id))), _) => handler(&id, &path, self.hwnd, &r).ok().map(Guest::App),
                (Some((text, None)), _) => child(w!("EDIT"), WS_VSCROLL | WINDOW_STYLE((ES_MULTILINE | ES_READONLY | ES_NOHIDESEL) as u32)).ok().map(|e| {
                    let _ = SetWindowTheme(e, if self.light { w!("Explorer") } else { w!("DarkMode_Explorer") }, None);
                    let font = CreateFontW(-self.px(13.0), 0, 0, 0, 400, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, CLEARTYPE_QUALITY, 0, w!("Consolas"));
                    SendMessageW(e, WM_SETFONT, Some(WPARAM(font.0 as usize)), Some(LPARAM(1)));
                    let _ = SetWindowTextW(e, PCWSTR(wide(&text).as_ptr()));
                    Guest::Text(e, font)
                }),
                (_, Some(_)) => child(w!("STATIC"), WINDOW_STYLE(0)).ok().and_then(|h| match player(&path, h) {
                    Some(p) => {
                        if video == Some(false) {
                            let _ = ShowWindow(h, SW_HIDE);
                        }
                        SetTimer(Some(self.hwnd), T_PLAY, 200, None);
                        Some(Guest::Play(p, h))
                    }
                    None => {
                        let _ = DestroyWindow(h);
                        None
                    }
                }),
                _ => None,
            }
        };
        // Mientras se abría la de otro programa pudo elegirse otro archivo.
        if turn != self.turn.load(Relaxed) {
            return;
        }
        // Si al final no se pudo, quedan sus datos.
        if guest.is_none() && let Some(f) = self.found.borrow_mut().as_mut() && matches!(f.kind, Kind::Text(_) | Kind::Play(..) | Kind::App(_)) {
            f.kind = Kind::Info;
        }
        self.guest.replace(guest);
        self.redraw();
    }

    /// Dónde va el contenido.
    fn body(&self) -> RECT {
        let (w, h) = self.client();
        let bar = matches!(self.found.borrow().as_ref().map(|f| &f.kind), Some(Kind::Play(..) | Kind::Page(..)));
        let text = matches!(self.found.borrow().as_ref().map(|f| &f.kind), Some(Kind::Text(_)));
        RECT { left: if text { self.px(14.0) } else { 0 }, top: self.px(TOP) + if text { self.px(8.0) } else { 1 }, right: w, bottom: h - if bar { self.px(BAR) } else { 0 } }
    }

    /// Ajusta la ventana a un contenido de ese tamaño, en el centro.
    fn size(&self, w: f32, h: f32) {
        unsafe {
            if IsZoomed(self.hwnd).as_bool() {
                return;
            }
            let a = self.area();
            let (mut out, mut inner) = (RECT::default(), RECT::default());
            let _ = GetWindowRect(self.hwnd, &mut out);
            let _ = GetClientRect(self.hwnd, &mut inner);
            let edge = (out.right - out.left - inner.right, out.bottom - out.top - inner.bottom);
            let (w, h) = (self.px(w.max(440.0)) + edge.0, self.px(h.max(170.0) + TOP) + edge.1);
            let (x, y) = ((a.left + a.right - w) / 2, ((a.top + a.bottom - h) / 2).max(a.top));
            let _ = SetWindowPos(self.hwnd, None, x, y, w, h, SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED);
        }
    }

    fn arrange(&self) {
        let r = self.body();
        let (w, h) = (r.right - r.left, r.bottom - r.top);
        // Hablar con otro programa deja entrar mensajes: sin nada prestado.
        let other = if let Some(Guest::App(a)) = &*self.guest.borrow() { Some(a.clone()) } else { None };
        unsafe {
            if let Some(a) = other {
                let _ = a.SetRect(&r);
            }
            match &*self.guest.borrow() {
                Some(Guest::Text(e, _)) => _ = MoveWindow(*e, r.left, r.top, w, h, true),
                Some(Guest::Play(p, c)) => {
                    let _ = MoveWindow(*c, r.left, r.top, w, h, true);
                    let _ = p.UpdateVideo();
                }
                _ => {}
            }
        }
        self.redraw();
    }

    /// El archivo de al lado, en el orden en que se ven.
    fn step(&self, by: i32) {
        let Some(v) = (self.view)() else { return };
        unsafe {
            let n = v.ItemCount(SVGIO_ALLVIEW).unwrap_or(0);
            let Ok(i) = v.GetFocusedItem() else { return };
            if (0..n).contains(&(i + by)) {
                let how = SVSI_SELECT.0 | SVSI_DESELECTOTHERS.0 | SVSI_ENSUREVISIBLE.0 | SVSI_FOCUSED.0;
                let _ = v.SelectItem(i + by, how as u32);
            }
        }
        self.show();
    }

    fn turn_page(&self, by: i32) {
        if let Some(Guest::Text(e, _)) = &*self.guest.borrow() {
            unsafe { SendMessageW(*e, WM_VSCROLL, Some(WPARAM(if by < 0 { SB_PAGEUP.0 } else { SB_PAGEDOWN.0 } as usize)), None) };
        }
        let to = match self.found.borrow().as_ref().map(|f| &f.kind) {
            Some(&Kind::Page(_, i, all)) => i.checked_add_signed(by).filter(|&i| i < all),
            _ => None,
        };
        if let Some(i) = to {
            self.load(i);
        }
    }

    /// Por dónde va, cuánto dura y si está sonando.
    fn playing(&self) -> Option<(f32, f32, bool)> {
        let g = self.guest.borrow();
        let Some(Guest::Play(p, _)) = &*g else { return None };
        unsafe {
            let secs = |v: Result<PROPVARIANT>| v.ok().and_then(|v| i64::try_from(&v).ok()).map_or(0.0, |t| t as f32 / 1e7);
            Some((secs(p.GetPosition(&GUID::zeroed())), secs(p.GetDuration(&GUID::zeroed())), p.GetState().is_ok_and(|s| s == MFP_MEDIAPLAYER_STATE_PLAYING)))
        }
    }

    fn pause(&self) {
        let playing = self.playing();
        if let (Some(Guest::Play(p, _)), Some((at, all, on))) = (&*self.guest.borrow(), playing) {
            unsafe {
                if !on && all > 0.0 && at >= all - 0.05 {
                    let _ = p.SetPosition(&GUID::zeroed(), &PROPVARIANT::from(0i64));
                }
                let _ = if on { p.Pause() } else { p.Play() };
            }
        }
        self.redraw();
    }

    fn seek(&self, k: f32) {
        let all = self.playing().map_or(0.0, |p| p.1);
        if let Some(Guest::Play(p, _)) = &*self.guest.borrow() {
            let _ = unsafe { p.SetPosition(&GUID::zeroed(), &PROPVARIANT::from((k.clamp(0.0, 1.0) * all * 1e7) as i64)) };
        }
        self.redraw();
    }

    fn run(&self, c: Cmd) {
        match c {
            Cmd::Close => _ = close(),
            Cmd::Zoom => _ = unsafe { ShowWindow(self.hwnd, if IsZoomed(self.hwnd).as_bool() { SW_RESTORE } else { SW_MAXIMIZE }) },
            Cmd::Go(by) => self.turn_page(by as i32),
            Cmd::Open => {
                let path = self.path.borrow().clone();
                close();
                shell::open(&path, "");
            }
            _ => {}
        }
    }

    fn hit(&self, p: (f32, f32)) -> Option<(Rect, Do)> {
        self.zones.borrow().iter().rfind(|z| inside(&z.0, p)).cloned()
    }

    fn paper(&self) -> u32 {
        if self.light { 0xf6f6f8 } else { 0x222225 }
    }

    fn paint(&self) {
        let playing = self.playing();
        unsafe {
            let mut ps = PAINTSTRUCT::default();
            let dc = BeginPaint(self.hwnd, &mut ps);
            let ((w, h), s) = (self.client(), self.s.get());
            if let Some((from, bmp, px)) = shell::dib(w, h) {
                let px = std::slice::from_raw_parts_mut(px, (w * h) as usize);
                px.fill(0xff000000 | self.paper());
                let mut texts = Texts::new();
                let mut ui = Ui { c: Canvas { w, h, px }, s, texts: &mut texts, zones: vec![], mouse: self.mouse.get(), cfg: &self.cfg, fg: ink(self.paper()), card: 0, veil: 1.0, y: 0.0, a: 1.0, press: None, deep: None };
                let found = self.found.borrow();
                ui.preview(w as f32 / s, h as f32 / s, &self.name.borrow(), &self.app.borrow(), found.as_ref(), playing);
                self.zones.replace(ui.zones);
                if let Some(Kind::Picture(p) | Kind::Page(p, ..)) = found.as_ref().map(|f| &f.kind) {
                    self.picture(from, p);
                }
                let _ = BitBlt(dc, 0, 0, w, h, Some(from), 0, 0, SRCCOPY);
                let _ = DeleteDC(from);
                let _ = DeleteObject(bmp.into());
            }
            let _ = EndPaint(self.hwnd, &ps);
        }
        if let Some(Guest::Play(p, _)) = &*self.guest.borrow() {
            let _ = unsafe { p.UpdateVideo() };
        }
    }

    /// La imagen centrada; si la ventana se achicó, se encoge.
    fn picture(&self, dc: HDC, p: &Shot) {
        let r = self.body();
        let (bw, bh) = (r.right - r.left, r.bottom - r.top);
        let k = (bw as f32 / p.w as f32).min(bh as f32 / p.h as f32).min(1.0);
        let (w, h) = ((p.w as f32 * k).round() as i32, (p.h as f32 * k).round() as i32);
        let (x, y) = (r.left + (bw - w) / 2, r.top + (bh - h) / 2);
        unsafe {
            let Some((from, bmp, px)) = shell::dib(p.w, p.h) else { return };
            std::slice::from_raw_parts_mut(px, p.px.len()).copy_from_slice(&p.px);
            let mix = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8, ..Default::default() };
            let _ = AlphaBlend(dc, x, y, w, h, from, 0, 0, p.w, p.h, mix);
            let _ = DeleteDC(from);
            let _ = DeleteObject(bmp.into());
        }
    }

    fn event(&self, msg: u32, wp: WPARAM, lp: LPARAM) -> Option<LRESULT> {
        let point = || ((lp.0 as i16) as f32, ((lp.0 >> 16) as i16) as f32);
        unsafe {
            match msg {
                WM_PAINT => self.paint(),
                WM_ERASEBKGND => return Some(LRESULT(1)),
                WM_NCCALCSIZE if wp.0 != 0 => return Some(finder::frame(self.hwnd, wp, lp)),
                // Una ventana sin botón en la barra se maximiza tapándolo todo.
                WM_GETMINMAXINFO => {
                    let mut mi = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
                    let _ = GetMonitorInfoW(MonitorFromWindow(self.hwnd, MONITOR_DEFAULTTOPRIMARY), &mut mi);
                    let (w, all, edge) = (mi.rcWork, mi.rcMonitor, GetSystemMetrics(SM_CXSIZEFRAME) + GetSystemMetrics(SM_CXPADDEDBORDER));
                    let i = &mut *(lp.0 as *mut MINMAXINFO);
                    i.ptMaxPosition = POINT { x: w.left - all.left - edge, y: w.top - all.top - edge };
                    i.ptMaxSize = POINT { x: w.right - w.left + 2 * edge, y: w.bottom - w.top + 2 * edge };
                }
                WM_NCHITTEST => return Some(finder::grip(self.hwnd, wp, lp, self.px(TOP), |p| self.hit(p).is_some())),
                WM_SIZE => {
                    self.arrange();
                    // Más grande: se vuelve a leer, para que no pierda nitidez.
                    let again = match self.found.borrow().as_ref().map(|f| &f.kind) {
                        Some(Kind::Picture(_)) => Some(0),
                        Some(&Kind::Page(_, i, _)) => Some(i),
                        _ => None,
                    };
                    if let Some(i) = again.filter(|_| wp.0 as u32 == SIZE_MAXIMIZED) {
                        self.load(i);
                    }
                }
                WM_READY => {
                    while let Ok(f) = self.rx.try_recv() {
                        self.ready(f);
                    }
                }
                WM_TIMER => {
                    let (w, h) = self.client();
                    let _ = InvalidateRect(Some(self.hwnd), Some(&RECT { left: 0, top: h - self.px(BAR), right: w, bottom: h }), false);
                }
                WM_MOUSEMOVE => {
                    track_leave(self.hwnd);
                    self.mouse.set(point());
                    self.redraw();
                }
                WM_MOUSELEAVE => {
                    self.mouse.set((-1.0, -1.0));
                    self.redraw();
                }
                WM_LBUTTONUP => match self.hit(point()) {
                    Some((_, Do::Finder(c))) => self.run(c),
                    Some((r, Do::Seek)) => self.seek((point().0 - r.x) / r.w),
                    // El botón de pausa, o un clic en el video.
                    _ => self.pause(),
                },
                WM_MOUSEWHEEL => self.turn_page(if (wp.0 >> 16) as i16 > 0 { -1 } else { 1 }),
                WM_CTLCOLORSTATIC => {
                    let dc = HDC(wp.0 as *mut _);
                    let swap = |c: u32| COLORREF((c & 255) << 16 | c & 0xff00 | c >> 16 & 255);
                    SetTextColor(dc, swap(ink(self.paper())));
                    SetBkColor(dc, swap(self.paper()));
                    SetDCBrushColor(dc, swap(self.paper()));
                    return Some(LRESULT(GetStockObject(DC_BRUSH).0 as isize));
                }
                WM_DPICHANGED => {
                    self.s.set((wp.0 & 0xffff) as f32 / 96.0);
                    let r = &*(lp.0 as *const RECT);
                    let _ = SetWindowPos(self.hwnd, None, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE);
                }
                WM_CLOSE => _ = close(),
                _ => return None,
            }
        }
        Some(LRESULT(0))
    }
}

extern "system" fn proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let done = this().filter(|l| l.hwnd == h).and_then(|l| l.event(msg, wp, lp));
    done.unwrap_or_else(|| unsafe { DefWindowProcW(h, msg, wp, lp) })
}

fn clock(s: f32) -> String {
    format!("{}:{:02}", s as i32 / 60, s as i32 % 60)
}

impl Ui<'_> {
    fn preview(&mut self, w: f32, h: f32, name: &str, app: &str, found: Option<&Found>, playing: Option<(f32, f32, bool)>) {
        let cy = TOP / 2.0;
        for (i, (rgb, cmd, glyph)) in [(0xff5f57, Cmd::Close, "\u{e8bb}"), (0x28c840, Cmd::Zoom, "\u{e740}")].into_iter().enumerate() {
            let x = 18.0 + i as f32 * 20.0;
            let hot = self.zone(x - 4.0, cy - 10.0, 20.0, 20.0, Do::Finder(cmd));
            self.fill(x, cy - 6.0, 12.0, 12.0, 6.0, rgb, 1.0);
            if hot {
                self.text(glyph, x + 6.0, cy, 0.5, 7.0, 400, 0x202020);
            }
        }
        let label = if app.is_empty() { tr("Abrir", "Open").into() } else { say!("Abrir con {app}", "Open with {app}") };
        let bw = (self.mask(&label, 12.5, 400).w as f32 / self.s + 28.0).min(w * 0.42);
        self.pill(Rect { x: w - bw - 12.0, y: cy - 14.0, w: bw, h: 28.0 }, Do::Finder(Cmd::Open));
        self.fit(&label, w - 12.0 - bw / 2.0, cy, 0.5, 12.5, 400, self.fg, bw - 20.0);
        let facts = found.map(|f| &f.facts);
        let small = facts.map_or(String::new(), |f| [&f[1], &f[3]].into_iter().filter(|s| !s.is_empty()).map(String::as_str).collect::<Vec<_>>().join("  ·  "));
        let room = w - 70.0 - bw - 28.0;
        self.fit(name, 70.0, if small.is_empty() { cy } else { cy - 8.0 }, 0.0, 14.0, 600, self.fg, room);
        self.fit(&small, 70.0, cy + 10.0, 0.0, 11.5, 400, self.dim(), room);
        self.fill(0.0, TOP, w, 1.0 / self.s, 0.0, self.fg, 0.12);
        let Some(f) = found else {
            return self.text(tr("Un momento…", "One moment…"), w / 2.0, (h + TOP) / 2.0, 0.5, 13.0, 400, self.dim());
        };
        let mid = h - BAR / 2.0;
        match &f.kind {
            Kind::Info | Kind::Play(0, _) => {
                let sound = matches!(f.kind, Kind::Play(..));
                let (x, y) = if sound { (w / 2.0 - 64.0, TOP + 40.0) } else { (36.0, (h + TOP) / 2.0 - 64.0) };
                if let Some(i) = &f.icon {
                    let r = self.px(x, y, 128.0, 128.0);
                    self.c.image(i, r, 1.0);
                }
                if !sound {
                    let y = y + 30.0;
                    self.fit(name, 190.0, y, 0.0, 18.0, 600, self.fg, w - 210.0);
                    for (i, t) in f.facts[..3].iter().filter(|t| !t.is_empty()).enumerate() {
                        self.fit(t, 190.0, y + 26.0 + i as f32 * 20.0, 0.0, 13.0, 400, self.dim(), w - 210.0);
                    }
                }
            }
            Kind::Page(_, i, all) => {
                self.text(&say!("{} de {all}", "{} of {all}", i + 1), w / 2.0, mid, 0.5, 12.5, 400, self.fg);
                for (x, glyph, by, on) in [(w / 2.0 - 76.0, "\u{e76b}", -1, *i > 0), (w / 2.0 + 44.0, "\u{e76c}", 1, i + 1 < *all)] {
                    self.a = if on { 1.0 } else { 0.3 };
                    self.pill(Rect { x, y: mid - 14.0, w: 32.0, h: 28.0 }, Do::Finder(Cmd::Go(by)));
                    self.text(glyph, x + 16.0, mid, 0.5, 11.0, 400, self.fg);
                }
                self.a = 1.0;
            }
            _ => {}
        }
        if let Some((at, all, on)) = playing {
            self.pill(Rect { x: 14.0, y: mid - 14.0, w: 36.0, h: 28.0 }, Do::Media(media::Cmd::Toggle));
            self.text(if on { "\u{e769}" } else { "\u{e768}" }, 32.0, mid, 0.5, 13.0, 400, self.fg);
            self.text(&clock(at), 62.0, mid, 0.0, 12.0, 400, self.dim());
            self.text(&clock(all), w - 16.0, mid, 1.0, 12.0, 400, self.dim());
            let (x, bw) = (106.0, w - 170.0);
            self.zone(x, mid - 12.0, bw, 24.0, Do::Seek);
            self.fill(x, mid - 2.0, bw, 4.0, 2.0, self.fg, 0.2);
            if all > 0.0 {
                self.fill(x, mid - 2.0, (bw * at / all).clamp(4.0, bw), 4.0, 2.0, accent(), 1.0);
            }
        }
    }
}
