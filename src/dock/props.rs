//! La ventana de Propiedades de Finder: qué es un archivo o una carpeta, dónde está, cuánto pesa y de cuándo es. Los
//! permisos, las versiones y lo demás siguen en la de Windows, a un botón. Vive en su propio proceso, que termina al
//! cerrarla.

use super::{finder::{self, Cmd}, look::{fact, item}, settings::*, *};
use crate::{query, swift};
use std::{cell::Cell, os::windows::fs::MetadataExt, path::Path, sync::{Arc, atomic::{AtomicBool, AtomicU64, Ordering::Relaxed}}};
use windows::Win32::{Graphics::Dwm::DwmExtendFrameIntoClientArea, Storage::{EnhancedStorage::*, FileSystem::*}, UI::{Controls::MARGINS, Shell::*}};

const W: f32 = 430.0;
const TOP: f32 = 44.0;
const ROW: f32 = 26.0;
const T_COUNT: usize = 1;
const T_SHEET: usize = 2;

#[derive(Default)]
struct Sum {
    bytes: AtomicU64,
    files: AtomicU64,
    dirs: AtomicU64,
    over: AtomicBool,
}

struct Props {
    hwnd: HWND,
    cfg: Config,
    light: bool,
    path: PathBuf,
    name: String,
    icon: Option<Img>,
    facts: Vec<(&'static str, String)>,
    /// Si es carpeta, lo que va sumando otro hilo.
    sum: Option<Arc<Sum>>,
    zones: RefCell<Vec<(Rect, Do)>>,
    mouse: Cell<(f32, f32)>,
    s: Cell<f32>,
    /// Lo que respondió Windows si no dejó cambiar algo.
    said: RefCell<String>,
}

thread_local!(static THIS: RefCell<Option<Rc<Props>>> = const { RefCell::new(None) });

/// Si esta ventana sabe mostrarlo: algo del disco, que no sea un disco entero ni un acceso directo (los suyos
/// se editan en la de Windows).
pub fn suits(path: &Path) -> bool {
    let link = path.extension().is_some_and(|e| ["lnk", "url"].iter().any(|l| e.eq_ignore_ascii_case(l)));
    path.is_absolute() && path.parent().is_some() && !link && path.symlink_metadata().is_ok()
}

fn sum_up(path: PathBuf) -> Arc<Sum> {
    let all = Arc::new(Sum::default());
    let out = all.clone();
    std::thread::spawn(move || {
        swift::sweep(vec![(path, ())], false, &AtomicBool::new(false), |dir, ()| {
            let mut more = vec![];
            swift::each(dir, |name, d| {
                if d.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY.0 == 0 {
                    all.files.fetch_add(1, Relaxed);
                    all.bytes.fetch_add((d.nFileSizeHigh as u64) << 32 | d.nFileSizeLow as u64, Relaxed);
                } else {
                    all.dirs.fetch_add(1, Relaxed);
                    // Un enlace a otra carpeta no es de esta.
                    if d.dwFileAttributes & FILE_ATTRIBUTE_REPARSE_POINT.0 == 0 {
                        more.push((dir.join(name), ()));
                    }
                }
                true
            });
            more
        });
        all.over.store(true, Relaxed);
    });
    out
}

fn weight(n: u64) -> String {
    if n < 1000 { query::bytes(n) } else { format!("{} ({} bytes)", query::bytes(n), query::grouped(n)) }
}

/// `--finder --propiedades ruta`
pub fn run(path: &str) {
    if open(PathBuf::from(path)).is_none() {
        return;
    }
    let mut msg = MSG::default();
    while unsafe { GetMessageW(&mut msg, None, 0, 0) }.as_bool() {
        if msg.message == WM_KEYDOWN && [VK_ESCAPE, VK_RETURN].contains(&VIRTUAL_KEY(msg.wParam.0 as u16)) && let Some(p) = this().filter(|p| p.hwnd == msg.hwnd) {
            p.close();
            continue;
        }
        unsafe {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

fn this() -> Option<Rc<Props>> {
    THIS.with_borrow(Clone::clone)
}

fn open(path: PathBuf) -> Option<()> {
    let meta = path.symlink_metadata().ok()?;
    let what = item(&path.to_string_lossy())?;
    let cfg = shell::config();
    let light = finder::is_light(&cfg);
    let s = unsafe { GetDpiForSystem() } as f32 / 96.0;
    let facts = [
        (tr("Clase", "Kind"), fact(&what, &PKEY_ItemTypeText)),
        (tr("Ubicación", "Where"), path.parent()?.to_string_lossy().into_owned()),
        // La de una carpeta se va sumando.
        (tr("Tamaño", "Size"), if meta.is_dir() { String::new() } else { weight(meta.file_size()) }),
        (tr("Contiene", "Contains"), String::new()),
        (tr("Creado", "Created"), fact(&what, &PKEY_DateCreated)),
        (tr("Modificado", "Modified"), fact(&what, &PKEY_DateModified)),
        (tr("Abierto", "Opened"), fact(&what, &PKEY_DateAccessed)),
    ];
    let facts: Vec<_> = facts.into_iter().enumerate().filter(|(i, f)| meta.is_dir() && [2, 3].contains(i) || !f.1.is_empty()).map(|f| f.1).collect();
    let tall = TOP + 92.0 + facts.len() as f32 * ROW + 14.0 + 2.0 * 34.0 + 64.0;
    unsafe {
        let inst: HINSTANCE = GetModuleHandleW(None).ok()?.into();
        let class = w!("DockitoPropiedades");
        let wc = WNDCLASSW { lpfnWndProc: Some(proc), hInstance: inst, lpszClassName: class, hCursor: LoadCursorW(None, IDC_ARROW).ok()?, hIcon: LoadIconW(Some(inst), PCWSTR(std::ptr::without_provenance(1))).unwrap_or_default(), ..Default::default() };
        RegisterClassW(&wc);
        // Junto al mouse, que es donde se pidió, y entera en su monitor.
        let mut p = POINT::default();
        let _ = GetCursorPos(&mut p);
        let area = visit::area(MonitorFromPoint(p, MONITOR_DEFAULTTONEAREST)).rcWork;
        let (w, h) = ((W * s) as i32, (tall * s) as i32);
        let (x, y) = ((p.x - w / 2).min(area.right - w).max(area.left), (p.y - h / 3).min(area.bottom - h).max(area.top));
        let name = path.file_name()?.to_string_lossy().into_owned();
        let title = say!("Propiedades de {name}", "{name} Properties");
        let style = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX;
        let hwnd = CreateWindowExW(WINDOW_EX_STYLE(0), class, PCWSTR(wide(&title).as_ptr()), style, x, y, w, h, None, None, Some(inst), None).ok()?;
        let _ = DwmExtendFrameIntoClientArea(hwnd, &MARGINS { cyTopHeight: 1, ..Default::default() });
        let p = Rc::new(Props {
            hwnd, cfg, light, icon: shell::icon(&path.to_string_lossy(), (64.0 * s) as i32, true), name, facts, sum: meta.is_dir().then(|| sum_up(path.clone())), path,
            zones: Default::default(), mouse: Cell::new((-1.0, -1.0)), s: Cell::new(s), said: Default::default(),
        });
        if p.sum.is_some() {
            SetTimer(Some(hwnd), T_COUNT, 200, None);
        }
        THIS.set(Some(p));
        // Que Windows vuelva a medir el marco, ahora sin título.
        let _ = SetWindowPos(hwnd, None, 0, 0, 0, 0, SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
        let _ = ShowWindow(hwnd, SW_SHOWNORMAL);
        shell::focus(hwnd);
    }
    Some(())
}

/// Si este proceso tiene otra ventana a la vista: la de Windows.
fn another(mine: HWND) -> bool {
    unsafe extern "system" fn look(h: HWND, data: LPARAM) -> BOOL {
        let seen = unsafe { &mut *(data.0 as *mut (HWND, bool)) };
        let mut pid = 0;
        unsafe { GetWindowThreadProcessId(h, Some(&mut pid)) };
        seen.1 |= pid == std::process::id() && h != seen.0 && unsafe { IsWindowVisible(h) }.as_bool();
        (!seen.1).into()
    }
    let mut seen = (mine, false);
    let _ = unsafe { EnumWindows(Some(look), LPARAM(&raw mut seen as isize)) };
    seen.1
}

impl Props {
    fn attributes(&self) -> u32 {
        self.path.symlink_metadata().map_or(0, |m| m.file_attributes())
    }

    /// Cambia solo esa marca. Lo que hay dentro del archivo no se toca.
    fn flip(&self, mark: FILE_FLAGS_AND_ATTRIBUTES) {
        let now = self.attributes() ^ mark.0;
        // Estas son las que se pueden poner; las demás las lleva Windows por su cuenta.
        let all = FILE_ATTRIBUTE_READONLY | FILE_ATTRIBUTE_HIDDEN | FILE_ATTRIBUTE_SYSTEM | FILE_ATTRIBUTE_ARCHIVE | FILE_ATTRIBUTE_NOT_CONTENT_INDEXED | FILE_ATTRIBUTE_OFFLINE | FILE_ATTRIBUTE_TEMPORARY;
        let to = if now & all.0 == 0 { FILE_ATTRIBUTE_NORMAL } else { FILE_FLAGS_AND_ATTRIBUTES(now & all.0) };
        let done = unsafe { SetFileAttributesW(PCWSTR(swift::long(&self.path).as_ptr()), to) };
        self.said.replace(done.err().map_or(String::new(), |e| e.message()));
        let name = wide(&self.path.to_string_lossy());
        unsafe { SHChangeNotify(SHCNE_ATTRIBUTES, SHCNF_PATHW, Some(name.as_ptr().cast()), None) };
        self.redraw();
    }

    fn redraw(&self) {
        let _ = unsafe { InvalidateRect(Some(self.hwnd), None, false) };
    }

    fn close(&self) {
        unsafe { PostQuitMessage(0) };
    }

    /// La de Windows es de este proceso: la nuestra se esconde, y todo termina cuando se cierre aquella.
    fn windows_own(&self) {
        unsafe {
            if SHObjectProperties(None, SHOP_FILEPATH, PCWSTR(wide(&self.path.to_string_lossy()).as_ptr()), None).as_bool() {
                let _ = ShowWindow(self.hwnd, SW_HIDE);
                SetTimer(Some(self.hwnd), T_SHEET, 3000, None);
            }
        }
    }

    fn hit(&self, p: (f32, f32)) -> Option<Do> {
        self.zones.borrow().iter().rfind(|z| inside(&z.0, p)).map(|z| z.1.clone())
    }

    fn paint(&self) {
        unsafe {
            let mut ps = PAINTSTRUCT::default();
            let dc = BeginPaint(self.hwnd, &mut ps);
            let (mut r, s) = (RECT::default(), self.s.get());
            let _ = GetClientRect(self.hwnd, &mut r);
            let (w, h) = (r.right, r.bottom);
            if let Some((from, bmp, px)) = shell::dib(w, h) {
                let px = std::slice::from_raw_parts_mut(px, (w * h) as usize);
                let paper = if self.light { 0xf6f6f8 } else { 0x222225 };
                px.fill(0xff000000 | paper);
                let mut texts = Texts::new();
                let mut ui = Ui { c: Canvas { w, h, px }, s, texts: &mut texts, zones: vec![], mouse: self.mouse.get(), cfg: &self.cfg, fg: ink(paper), card: 0, veil: 1.0, y: 0.0, a: 1.0, press: None, deep: None };
                ui.props(self, w as f32 / s, h as f32 / s);
                self.zones.replace(ui.zones);
                let _ = BitBlt(dc, 0, 0, w, h, Some(from), 0, 0, SRCCOPY);
                let _ = DeleteDC(from);
                let _ = DeleteObject(bmp.into());
            }
            let _ = EndPaint(self.hwnd, &ps);
        }
    }

    fn event(&self, msg: u32, wp: WPARAM, lp: LPARAM) -> Option<LRESULT> {
        let point = || ((lp.0 as i16) as f32, ((lp.0 >> 16) as i16) as f32);
        unsafe {
            match msg {
                WM_PAINT => self.paint(),
                WM_ERASEBKGND => return Some(LRESULT(1)),
                WM_NCCALCSIZE if wp.0 != 0 => return Some(finder::frame(self.hwnd, wp, lp)),
                WM_NCHITTEST => return Some(finder::grip(self.hwnd, wp, lp, (TOP * self.s.get()) as i32, |p| self.hit(p).is_some())),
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
                    Some(Do::Finder(Cmd::Close)) => self.close(),
                    Some(Do::Finder(_)) => self.windows_own(),
                    Some(Do::Hit(0)) => self.flip(FILE_ATTRIBUTE_READONLY),
                    Some(Do::Hit(_)) => self.flip(FILE_ATTRIBUTE_HIDDEN),
                    _ => {}
                },
                WM_TIMER if wp.0 == T_COUNT => {
                    self.redraw();
                    if self.sum.as_ref().is_none_or(|s| s.over.load(Relaxed)) {
                        let _ = KillTimer(Some(self.hwnd), T_COUNT);
                    }
                }
                WM_TIMER => {
                    if another(self.hwnd) {
                        SetTimer(Some(self.hwnd), T_SHEET, 600, None);
                    } else {
                        self.close();
                    }
                }
                WM_DPICHANGED => {
                    self.s.set((wp.0 & 0xffff) as f32 / 96.0);
                    let r = &*(lp.0 as *const RECT);
                    let _ = SetWindowPos(self.hwnd, None, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE);
                }
                WM_CLOSE => self.close(),
                _ => return None,
            }
        }
        Some(LRESULT(0))
    }
}

extern "system" fn proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let done = this().filter(|p| p.hwnd == h).and_then(|p| p.event(msg, wp, lp));
    done.unwrap_or_else(|| unsafe { DefWindowProcW(h, msg, wp, lp) })
}

impl Ui<'_> {
    fn props(&mut self, p: &Props, w: f32, h: f32) {
        let cy = TOP / 2.0;
        let hot = self.zone(14.0, cy - 10.0, 20.0, 20.0, Do::Finder(Cmd::Close));
        self.fill(18.0, cy - 6.0, 12.0, 12.0, 6.0, 0xff5f57, 1.0);
        if hot {
            self.text("\u{e8bb}", 24.0, cy, 0.5, 7.0, 400, 0x202020);
        }
        self.text(tr("Propiedades", "Properties"), w / 2.0, cy, 0.5, 13.0, 600, self.fg);
        if let Some(i) = &p.icon {
            let r = self.px(24.0, TOP + 8.0, 64.0, 64.0);
            self.c.image(i, r, 1.0);
        }
        self.fit(&p.name, 104.0, TOP + 40.0, 0.0, 16.0, 600, self.fg, w - 128.0);
        let mut y = TOP + 92.0;
        for (name, text) in &p.facts {
            let text = match &p.sum {
                Some(s) if text.is_empty() => {
                    let wait = if s.over.load(Relaxed) { "" } else { "…" };
                    let (files, dirs) = (s.files.load(Relaxed), s.dirs.load(Relaxed));
                    if *name == tr("Tamaño", "Size") { weight(s.bytes.load(Relaxed)) + wait } else { say!("{} archivos y {} carpetas", "{} files and {} folders", query::grouped(files), query::grouped(dirs)) + wait }
                }
                _ => text.clone(),
            };
            self.text(name, 104.0, y + ROW / 2.0, 1.0, 12.5, 400, self.dim());
            self.fit(&text, 116.0, y + ROW / 2.0, 0.0, 12.5, 400, self.fg, w - 136.0);
            y += ROW;
        }
        y += 14.0;
        self.fill(24.0, y - 7.0, w - 48.0, 1.0 / self.s, 0.0, self.fg, 0.14);
        let now = p.attributes();
        for (i, (name, mark)) in [(tr("Solo lectura", "Read only"), FILE_ATTRIBUTE_READONLY), (tr("Escondido", "Hidden"), FILE_ATTRIBUTE_HIDDEN)].into_iter().enumerate() {
            // En una carpeta, «solo lectura» quiere decir otra cosa.
            let on = i == 1 || p.sum.is_none();
            if on {
                self.zone(16.0, y, w - 32.0, 34.0, Do::Hit(i));
                self.text(name, 28.0, y + 17.0, 0.0, 13.0, 400, self.fg);
                self.toggle(w - 70.0, y + 17.0, now & mark.0 != 0);
                y += 34.0;
            }
        }
        let said = p.said.borrow();
        if !said.is_empty() {
            self.fit(&say!("Windows no dejó: {said}", "Windows did not allow it: {said}"), 28.0, h - 56.0, 0.0, 11.5, 400, 0xff453a, w - 56.0);
        }
        self.button(tr("Las de Windows…", "Windows Ones…"), 24.0, h - 28.0, 150.0, self.fg, Do::Finder(Cmd::Open));
        self.button(tr("Listo", "Done"), w - 24.0 - 110.0, h - 28.0, 110.0, self.fg, Do::Finder(Cmd::Close));
    }
}
