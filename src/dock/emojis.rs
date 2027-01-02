//! El panel de emojis: Windows + punto. Se buscan por su nombre y el elegido se escribe donde se estaba.
//!
//! Los dibujos de color los hace DirectWrite, que se carga al abrirlo y se suelta al cerrarlo: el dock no lo necesita.

use super::{liquid::{AIR, Liquid}, settings::*, spot::{ends, field, read, Typed}, top::Pane, *};
use crate::{emoji::{self, Group}, live::api};
use std::fs;
use windows::Win32::{
    Graphics::{
        Direct2D::{Common::*, *},
        DirectWrite::*,
        Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM,
        Gdi::{ClientToScreen, GdiFlush, HBITMAP},
    },
};

const COLS: usize = 9;
const ROWS: usize = 6;
const CELL: f32 = 42.0;
const PAD: f32 = 14.0;
const FIELD: f32 = 52.0;
const TABS: f32 = 42.0;
const FOOT: f32 = 32.0;
const W: f32 = COLS as f32 * CELL + 2.0 * PAD;
const H: f32 = FIELD + TABS + ROWS as f32 * CELL + FOOT;
/// Lo que mide cada dibujo, y el de las pestañas.
const FACE: f32 = 34.0;
const SMALL: f32 = 22.0;

pub struct Emojis {
    pub pane: Pane,
    liquid: Liquid,
    texts: Texts,
    at: POINT,
    pub edit: HWND,
    groups: Vec<Group>,
    recent: Vec<&'static str>,
    /// 0 son los recientes.
    tab: usize,
    /// Los que se ven ahora, de esa pestaña o de lo buscado.
    list: Vec<&'static str>,
    sel: usize,
    /// Primera fila a la vista.
    first: usize,
    faces: HashMap<&'static str, Rc<Img>>,
    brush: Option<Brush>,
    caret: bool,
    cursor: POINT,
    before: HWND,
    shown: f32,
}

/// Con lo que se pinta un emoji con sus colores.
struct Brush {
    target: ID2D1DCRenderTarget,
    ink: ID2D1SolidColorBrush,
    format: IDWriteTextFormat,
    dc: HDC,
    bmp: HBITMAP,
    px: *mut u32,
    n: i32,
}

impl Drop for Brush {
    fn drop(&mut self) {
        unsafe {
            let _ = DeleteDC(self.dc);
            let _ = DeleteObject(self.bmp.into());
        }
    }
}

impl Brush {
    fn new(n: i32, fg: u32) -> Result<Self> {
        type Make = unsafe extern "system" fn(D2D1_FACTORY_TYPE, *const GUID, *const D2D1_FACTORY_OPTIONS, *mut *mut std::ffi::c_void) -> HRESULT;
        type Write = unsafe extern "system" fn(DWRITE_FACTORY_TYPE, *const GUID, *mut *mut std::ffi::c_void) -> HRESULT;
        unsafe {
            let (mut a, mut b) = (std::ptr::null_mut(), std::ptr::null_mut());
            api::<Make>(w!("d2d1.dll"), s!("D2D1CreateFactory"))?(D2D1_FACTORY_TYPE_SINGLE_THREADED, &ID2D1Factory::IID, std::ptr::null(), &mut a).ok()?;
            let draws = ID2D1Factory::from_raw(a);
            api::<Write>(w!("dwrite.dll"), s!("DWriteCreateFactory"))?(DWRITE_FACTORY_TYPE_SHARED, &IDWriteFactory::IID, &mut b).ok()?;
            let writes = IDWriteFactory::from_raw(b);
            let how = D2D1_RENDER_TARGET_PROPERTIES {
                // Con el procesador: son dibujos chicos, y así no se carga el controlador de la tarjeta gráfica.
                r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE,
                pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
                dpiX: 96.0,
                dpiY: 96.0,
                ..Default::default()
            };
            let target = draws.CreateDCRenderTarget(&how)?;
            let part = |s: u32| (fg >> s & 255) as f32 / 255.0;
            let ink = target.CreateSolidColorBrush(&D2D1_COLOR_F { r: part(16), g: part(8), b: part(0), a: 1.0 }, None)?;
            let format = writes.CreateTextFormat(w!("Segoe UI Emoji"), None, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, n as f32 * 0.74, w!("es"))?;
            format.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER)?;
            format.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
            format.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
            let (dc, bmp, px) = shell::dib(n, n).ok_or(E_OUTOFMEMORY)?;
            Ok(Self { target, ink, format, dc, bmp, px, n })
        }
    }

    fn draw(&self, e: &str) -> Result<Img> {
        let n = self.n;
        let text: Vec<u16> = e.encode_utf16().collect();
        unsafe {
            self.target.BindDC(self.dc, &RECT { right: n, bottom: n, ..Default::default() })?;
            self.target.BeginDraw();
            self.target.Clear(Some(&D2D1_COLOR_F::default()));
            let all = D2D_RECT_F { left: 0.0, top: 0.0, right: n as f32, bottom: n as f32 };
            self.target.DrawText(&text, &self.format, &all, &self.ink, D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT, DWRITE_MEASURING_MODE_NATURAL);
            self.target.EndDraw(None, None)?;
            let _ = GdiFlush();
            Ok(Img { n, px: std::slice::from_raw_parts(self.px, (n * n) as usize).to_vec() })
        }
    }
}

/// Dónde está el cursor de texto de la app de delante, si lo dice.
fn caret(top: HWND) -> Option<POINT> {
    let mut g = GUITHREADINFO { cbSize: size_of::<GUITHREADINFO>() as u32, ..Default::default() };
    unsafe {
        GetGUIThreadInfo(GetWindowThreadProcessId(top, None), &mut g).ok()?;
        if g.hwndCaret.is_invalid() || g.rcCaret.bottom <= g.rcCaret.top {
            return None;
        }
        let mut p = POINT { x: g.rcCaret.left, y: g.rcCaret.bottom };
        ClientToScreen(g.hwndCaret, &mut p).as_bool().then_some(p)
    }
}

fn recents() -> PathBuf {
    shell::dir().join("emojis.txt")
}

impl Emojis {
    /// Pone los de la pestaña, o los que coinciden con lo escrito.
    fn fill(&mut self) {
        let text = read(self.edit);
        self.list = match (text.trim(), self.tab) {
            ("", 0) => self.recent.clone(),
            ("", t) => self.groups[t - 1].all.iter().map(|e| e.0).collect(),
            (text, _) => emoji::search(&self.groups, text),
        };
        (self.sel, self.first, self.pane.dirty) = (0, 0, true);
    }

    fn rows(&self) -> usize {
        self.list.len().div_ceil(COLS)
    }

    fn go(&mut self, by: isize) {
        let last = self.list.len().saturating_sub(1);
        self.sel = self.sel.saturating_add_signed(by).min(last);
        let row = self.sel / COLS;
        self.first = self.first.clamp((row + 1).saturating_sub(ROWS), row);
    }

    fn show(&mut self, tab: usize) {
        self.tab = tab % (self.groups.len() + 1);
        // Al cambiar de pestaña, lo buscado se borra: eso ya vuelve a llenar la lista.
        let _ = unsafe { SetWindowTextW(self.edit, None) };
        self.fill();
    }
}

impl App {
    pub fn toggle_emojis(&mut self) {
        if self.emojis.is_some() {
            return self.close_emojis(true);
        }
        let before = unsafe { GetForegroundWindow() };
        self.close_panels();
        let d = self.dpi;
        let r = visit::area(unsafe { MonitorFromWindow(before, MONITOR_DEFAULTTOPRIMARY) }).rcWork;
        let size = SIZE { cx: ((W + 2.0 * AIR) * d) as i32, cy: ((H + 2.0 * AIR) * d) as i32 };
        let air = (AIR * d) as i32;
        let at = match caret(before) {
            // Debajo de donde se escribe, o encima si no cabe.
            Some(p) => {
                let below = p.y + (10.0 * d) as i32 - air;
                let y = if below + size.cy - air <= r.bottom { below } else { p.y - (34.0 * d) as i32 - size.cy + air };
                POINT { x: p.x - air, y }
            }
            None => POINT { x: (r.left + r.right - size.cx) / 2, y: r.bottom - size.cy },
        };
        let at = POINT { x: at.x.min(r.right - size.cx + air).max(r.left - air), y: at.y.min(r.bottom - size.cy + air).max(r.top - air) };
        let liquid = self.behind(at, size);
        let Some(mut pane) = Pane::new(w!("DockitoEmojis"), size.cx as f32, size.cy as f32) else { return };
        (pane.fades, pane.lingers) = (true, true);
        let hwnd = pane.hwnd;
        let Some(edit) = field(hwnd, 60) else { return };
        let mut cursor = POINT::default();
        unsafe {
            // Como la búsqueda, necesita el teclado.
            let style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) & !(WS_EX_NOACTIVATE.0 as isize);
            SetWindowLongPtrW(hwnd, GWL_EXSTYLE, style);
            let _ = GetCursorPos(&mut cursor);
            SetTimer(Some(hwnd), 1, 530, None);
        }
        let groups = emoji::groups();
        let known = |l: &str| groups.iter().flat_map(|g| &g.all).find(|e| e.0 == l).map(|e| e.0);
        let recent: Vec<_> = fs::read_to_string(recents()).unwrap_or_default().lines().filter_map(known).take(emoji::RECENT).collect();
        let brush = Brush::new((FACE * d) as i32, ink(self.background())).ok();
        let mut e = Emojis {
            pane, liquid, texts: Texts::new(), at, edit, tab: recent.is_empty() as usize, groups, recent, list: vec![], sel: 0, first: 0,
            faces: HashMap::new(), brush, caret: true, cursor, before, shown: 0.0,
        };
        e.fill();
        self.emojis = Some(e);
        self.draw_emojis();
        shell::focus(hwnd);
        let _ = unsafe { SetFocus(Some(edit)) };
    }

    fn close_emojis(&mut self, back: bool) {
        // Antes de cerrarla: después ya no somos quien puede ceder el foco.
        if let Some(e) = self.emojis.take() && back {
            let _ = unsafe { SetForegroundWindow(e.before) };
        }
    }

    /// Escribe el elegido donde se estaba.
    fn write_emoji(&mut self, i: usize) {
        let Some(e) = &mut self.emojis else { return };
        let Some(&face) = e.list.get(i) else { return };
        emoji::used(&mut e.recent, face);
        let _ = fs::write(recents(), e.recent.join("\n"));
        let to = e.before.0 as isize;
        self.close_emojis(true);
        std::thread::spawn(move || if tray::settled(to) { shell::write(face) });
    }

    pub fn step_emojis(&mut self, dt: f32) -> bool {
        let Some(e) = self.emojis.as_mut().filter(|e| e.shown < 1.0) else { return false };
        e.shown = (e.shown + dt / 0.14).min(1.0);
        e.pane.alpha = e.shown;
        if !e.pane.dirty {
            e.pane.show(e.at, e.pane.size.cy);
        }
        true
    }

    pub fn draw_emojis(&mut self) {
        let Some(mut e) = self.emojis.take_if(|e| e.pane.dirty) else { return };
        let d = self.dpi;
        if let Some(b) = &e.brush {
            // Solo los que se van a ver.
            let seen = e.list.iter().copied().skip(e.first * COLS).take(ROWS * COLS).chain(e.groups.iter().map(|g| g.face));
            for face in seen {
                if !e.faces.contains_key(face) && let Ok(img) = b.draw(face) {
                    e.faces.insert(face, Rc::new(img));
                }
            }
        }
        let text = read(e.edit);
        let (from, to) = ends(e.edit, &text);
        let card = Rect { x: (AIR * d).round(), y: (AIR * d).round(), w: (W * d).round(), h: (H * d).round() };
        let (blur, lens, at) = (self.cfg.glass[0] * d, self.crystal(), e.at);
        e.pane.alpha = e.shown;
        let Emojis { pane, liquid, texts, list, groups, faces, sel, first, tab, caret, .. } = &mut e;
        pane.paint(&self.cfg, d, texts, ink(self.background()), at, i32::MAX, |ui| {
            liquid.draw(&mut ui.c, at, vec![card], blur, lens);
            let typed = Typed { text: &text, from: &from, to: &to, caret: *caret, note: "" };
            ui.text("\u{e721}", AIR + 28.0, AIR + FIELD / 2.0, 0.5, 15.0, 400, ui.dim());
            ui.typed(AIR + 48.0, AIR + FIELD / 2.0, W - 70.0, 16.0, &typed, tr("Buscar un emoji", "Search emoji"));
            let (y, step) = (AIR + FIELD, (W - 2.0 * PAD) / (groups.len() + 1) as f32);
            for i in 0..=groups.len() {
                let x = AIR + PAD + i as f32 * step;
                let hot = ui.zone(x, y, step, TABS - 8.0, Do::Page(i));
                let on = text.trim().is_empty() && i == *tab;
                if on || hot {
                    ui.fill(x + 3.0, y, step - 6.0, TABS - 8.0, 10.0, ui.fg, if on { 0.2 } else { 0.1 });
                }
                let (mx, my) = (x + step / 2.0, y + (TABS - 8.0) / 2.0);
                match i.checked_sub(1).map(|i| groups[i].face) {
                    Some(face) => ui.emoji(faces.get(face), face, mx, my, SMALL),
                    None => ui.text("\u{e823}", mx, my, 0.5, 16.0, 400, ui.fg),
                }
            }
            let top = y + TABS;
            for (i, face) in list.iter().enumerate().skip(*first * COLS).take(ROWS * COLS) {
                let (x, y) = (AIR + PAD + (i % COLS) as f32 * CELL, top + (i / COLS - *first) as f32 * CELL);
                ui.zone(x, y, CELL, CELL, Do::Hit(i));
                if i == *sel {
                    ui.fill(x + 1.0, y + 1.0, CELL - 2.0, CELL - 2.0, 10.0, accent(), 1.0);
                }
                ui.emoji(faces.get(face), face, x + CELL / 2.0, y + CELL / 2.0, FACE);
            }
            if list.is_empty() {
                let none = if text.trim().is_empty() { tr("Los que uses aparecerán aquí", "The ones you use will show up here") } else { tr("Ninguno se llama así", "None by that name") };
                ui.text(none, AIR + W / 2.0, top + CELL * 2.5, 0.5, 13.0, 400, ui.dim());
            }
            ui.bar(Rect { x: AIR, y: top, w: W, h: ROWS as f32 * CELL }, *first as f32, ROWS as f32, list.len().div_ceil(COLS) as f32);
            if let Some(face) = list.get(*sel) {
                ui.fit(emoji::name(groups, face, lang::en()), AIR + PAD + 8.0, AIR + H - FOOT / 2.0 - 1.0, 0.0, 12.5, 400, ui.dim(), W - 2.0 * PAD - 16.0);
            }
        });
        self.emojis = Some(e);
    }

    pub fn emojis_event(&mut self, msg: u32, wp: WPARAM, lp: LPARAM) {
        let Some(e) = &mut self.emojis else { return };
        e.pane.dirty = true;
        match msg {
            WM_TIMER => e.caret = !e.caret,
            WM_ACTIVATE if wp.0 as u32 & 0xffff == WA_INACTIVE => self.close_emojis(false),
            WM_COMMAND if (wp.0 >> 16) as u32 == EN_CHANGE => {
                e.caret = true;
                e.fill();
            }
            WM_KEYDOWN => match VIRTUAL_KEY(wp.0 as u16) {
                // Primero borra lo escrito, y después cierra.
                VK_ESCAPE if !read(e.edit).is_empty() => _ = unsafe { SetWindowTextW(e.edit, None) },
                VK_ESCAPE => self.close_emojis(true),
                VK_RETURN => {
                    let i = e.sel;
                    self.write_emoji(i);
                }
                VK_LEFT => e.go(-1),
                VK_RIGHT => e.go(1),
                VK_UP => e.go(-(COLS as isize)),
                VK_DOWN => e.go(COLS as isize),
                VK_TAB => {
                    let n = e.groups.len() + 1;
                    let to = e.tab + if unsafe { GetKeyState(VK_SHIFT.0 as i32) } < 0 { n - 1 } else { 1 };
                    e.show(to);
                }
                _ => {}
            },
            WM_MOUSEWHEEL => {
                let last = e.rows().saturating_sub(ROWS);
                e.first = if (wp.0 >> 16) as i16 > 0 { e.first.saturating_sub(1) } else { (e.first + 1).min(last) };
            }
            WM_MOUSEMOVE => {
                e.pane.mouse = ((lp.0 as i16) as f32, ((lp.0 >> 16) as i16) as f32);
                // Windows también avisa si es la ventana la que apareció debajo del mouse.
                let mut p = POINT::default();
                let _ = unsafe { GetCursorPos(&mut p) };
                if p != std::mem::replace(&mut e.cursor, p) && let Some((_, Do::Hit(i))) = e.pane.hit() {
                    e.sel = i;
                }
            }
            WM_MOUSELEAVE => e.pane.mouse = (-1.0, -1.0),
            WM_LBUTTONUP => {
                e.pane.mouse = ((lp.0 as i16) as f32, ((lp.0 >> 16) as i16) as f32);
                match e.pane.hit() {
                    Some((_, Do::Hit(i))) => self.write_emoji(i),
                    Some((_, Do::Page(i))) => e.show(i),
                    _ => {}
                }
            }
            _ => {}
        }
    }
}

impl Ui<'_> {
    /// Un emoji centrado ahí. Si no se pudo pintar con colores, sale en uno solo.
    fn emoji(&mut self, img: Option<&Rc<Img>>, e: &str, x: f32, y: f32, n: f32) {
        match img {
            Some(img) => {
                let r = self.px(x - n / 2.0, y - n / 2.0, n, n);
                self.c.image(img, r, self.a);
            }
            None => self.text(e, x, y, 0.5, n * 0.7, 400, self.fg),
        }
    }
}
