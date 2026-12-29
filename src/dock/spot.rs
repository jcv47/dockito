//! Búsqueda en medio de la pantalla, como Spotlight. Lo que se escribe va a un
//! campo de texto de Windows que no se ve (así funcionan solas las tildes, pegar,
//! deshacer…) y aquí se dibuja lo que contiene.

use super::{settings::*, top::Pane, *};
use crate::tidy;
use crate::find::{Finder, Found, Hit, Kind as What, MAX};
use windows::Win32::{Graphics::Gdi::ScreenToClient, UI::Controls::{EM_GETSEL, EM_LIMITTEXT, EM_SETSEL}};

const W: f32 = 640.0;
const FIELD: f32 = 56.0;
const LINE: f32 = 48.0;
/// Aire alrededor, para la sombra.
const AIR: f32 = 26.0;
const FULL: f32 = FIELD + MAX as f32 * LINE + 9.0;

pub struct Spot {
    pub pane: Pane,
    glass: Option<Glass>,
    pub edit: HWND,
    texts: Texts,
    found: Found,
    sel: usize,
    /// Primer resultado a la vista.
    first: usize,
    /// Se pulsó Enter antes de que llegaran los resultados.
    enter: bool,
    /// 0 recién abierta, 1 del todo visible.
    shown: f32,
    height: f32,
    caret: bool,
    cursor: POINT,
    /// A quién se le devuelve el foco.
    before: HWND,
}

impl Spot {
    fn text(&self) -> String {
        let mut buf = [0u16; 256];
        let n = unsafe { GetWindowTextW(self.edit, &mut buf) };
        String::from_utf16_lossy(&buf[..n as usize])
    }

    /// Corre la lista lo justo para que se vea lo elegido.
    fn reveal(&mut self) {
        self.first = self.first.clamp((self.sel + 1).saturating_sub(MAX), self.sel);
    }

    /// Alto que piden los resultados. Mientras faltan por llegar no se encoge:
    /// daría un salto con cada letra.
    fn goal(&self) -> f32 {
        let full = match self.found.hits.len() {
            0 => FIELD,
            n => FIELD + n.min(MAX) as f32 * LINE + 9.0,
        };
        if self.found.done { full } else { full.max(self.height) }
    }
}

impl App {
    /// Abre la búsqueda, o la cierra si ya estaba.
    pub fn toggle_search(&mut self) {
        if self.spot.is_some() {
            return self.close_search(true);
        }
        let s = self.dpi;
        let before = unsafe { GetForegroundWindow() };
        let Some(pane) = Pane::new(w!("DockitoBuscar"), (W + 2.0 * AIR) * s, (FULL + 2.0 * AIR) * s) else { return };
        let edit = unsafe {
            // Fuera de la vista pero "visible": una ventana oculta no recibe el teclado.
            let style = WS_CHILD | WS_VISIBLE | WINDOW_STYLE(ES_AUTOHSCROLL as u32);
            CreateWindowExW(WINDOW_EX_STYLE(0), w!("EDIT"), None, style, -20, -20, 10, 10, Some(pane.hwnd), None, None, None)
        };
        let Ok(edit) = edit else { return };
        let mut cursor = POINT::default();
        unsafe {
            // Al revés que el dock, esta ventana sí necesita el teclado.
            let style = GetWindowLongPtrW(pane.hwnd, GWL_EXSTYLE) & !(WS_EX_NOACTIVATE.0 as isize);
            SetWindowLongPtrW(pane.hwnd, GWL_EXSTYLE, style);
            SendMessageW(edit, EM_LIMITTEXT, Some(WPARAM(200)), None);
            // De paso activa Ctrl+Retroceso.
            let _ = SHAutoComplete(edit, SHACF_AUTOAPPEND_FORCE_OFF | SHACF_AUTOSUGGEST_FORCE_OFF);
            let _ = GetCursorPos(&mut cursor);
            SetTimer(Some(pane.hwnd), 1, 530, None);
        }
        let glass = if self.cfg.blur { Glass::new().ok() } else { None };
        self.finder.get_or_insert_with(|| Finder::new(self.hwnd, WM_FOUND, (32.0 * s) as i32)).ask("");
        let hwnd = pane.hwnd;
        self.spot = Some(Spot {
            pane, glass, edit, texts: Texts::new(), found: Found { done: true, ..Default::default() }, sel: 0, first: 0, enter: false,
            shown: 0.0, height: FIELD, caret: true, cursor, before,
        });
        self.draw_spot();
        shell::focus(hwnd);
        let _ = unsafe { SetFocus(Some(edit)) };
    }

    fn close_search(&mut self, give_back: bool) {
        let Some(s) = self.spot.take() else { return };
        let before = s.before;
        // Antes de cerrarla: después ya no somos quien puede ceder el foco.
        if give_back && !before.is_invalid() {
            let _ = unsafe { SetForegroundWindow(before) };
        }
    }

    pub fn step_spot(&mut self, dt: f32) -> bool {
        let Some(s) = &mut self.spot else { return false };
        let goal = s.goal();
        let busy = s.shown < 1.0 || s.height != goal;
        if busy {
            s.shown = (s.shown + dt / 0.13).min(1.0);
            s.height += (goal - s.height) * (1.0 - (-dt * 24.0).exp());
            if (s.height - goal).abs() < 0.4 {
                s.height = goal;
            }
            s.pane.dirty = true;
        }
        busy
    }

    pub fn draw_spot(&mut self) {
        let Some(mut s) = self.spot.take_if(|s| s.pane.dirty) else { return };
        if s.texts.len() > 90 {
            s.texts.clear();
        }
        let (scr, dpi) = (Self::screen(), self.dpi);
        let size = s.pane.size;
        // Un poco por encima del centro, como en el Mac, y con sitio para todos los resultados.
        let y = scr.top + ((scr.bottom - scr.top) as f32 * 0.3 - AIR * dpi) as i32;
        let at = POINT { x: (scr.left + scr.right - size.cx) / 2, y: y.min(scr.bottom - size.cy).max(scr.top) };
        let text = s.text();
        let (mut from, mut to) = (0u32, 0u32);
        unsafe { SendMessageW(s.edit, EM_GETSEL, Some(WPARAM(&raw mut from as usize)), Some(LPARAM(&raw mut to as isize))) };
        // Windows cuenta en UTF-16.
        let upto = |n: u32| String::from_utf16_lossy(&text.encode_utf16().take(n as usize).collect::<Vec<_>>());
        let (from, to) = (upto(from), upto(to));
        let bg = self.background();
        let alpha = if s.glass.is_some() { self.cfg.opacity.max(0.85) } else { 0.97 };
        let rows = ((s.height + 2.0 * AIR) * dpi).ceil() as i32;
        let look = Look { bg, alpha, height: s.height, shown: s.shown, sel: s.sel, first: s.first, caret: s.caret, done: s.found.done, note: &s.found.note };
        s.pane.paint(self, &mut s.texts, ink(bg), at, rows, |ui| ui.spot(&text, &from, &to, &s.found.hits, &look));
        if let Some(g) = &s.glass {
            let r = Rect { x: at.x as f32 + AIR * dpi, y: at.y as f32 + AIR * dpi, w: W * dpi, h: s.height * dpi };
            g.place(s.pane.hwnd, r, 18.0 * dpi);
        }
        self.spot = Some(s);
    }

    pub fn spot_event(&mut self, msg: u32, wp: WPARAM, lp: LPARAM) {
        let Some(s) = &mut self.spot else { return };
        s.pane.dirty = true;
        match msg {
            WM_TIMER => s.caret = !s.caret,
            // Se hizo clic en otra parte.
            WM_ACTIVATE if wp.0 as u32 & 0xffff == WA_INACTIVE => self.close_search(false),
            WM_COMMAND if (wp.0 >> 16) as u32 == EN_CHANGE => {
                s.caret = true;
                s.enter = false;
                let text = s.text();
                let text = text.trim();
                if text.is_empty() {
                    s.found = Found { done: true, ..Default::default() };
                }
                if let Some(f) = &self.finder {
                    f.ask(text);
                }
            }
            WM_FOUND => {
                let Some(f) = self.finder.as_ref().map(Finder::found).filter(|f| f.query == s.text().trim()) else { return };
                if f.query.is_empty() {
                    return;
                }
                // Lo elegido sigue elegido aunque lleguen más resultados.
                let old = s.found.hits.get(s.sel).filter(|_| s.found.query == f.query).map(|h| h.path.clone());
                s.sel = old.and_then(|p| f.hits.iter().position(|h| h.path == p)).unwrap_or(0);
                s.found = f;
                s.reveal();
                if s.enter && !s.found.hits.is_empty() {
                    self.open_hit();
                }
            }
            WM_KEYDOWN => {
                s.caret = true;
                let n = s.found.hits.len().max(1);
                match VIRTUAL_KEY(wp.0 as u16) {
                    VK_DOWN | VK_TAB => s.sel = (s.sel + 1) % n,
                    VK_UP => s.sel = (s.sel + n - 1) % n,
                    VK_ESCAPE => self.close_search(true),
                    VK_RETURN => self.open_hit(),
                    _ => {}
                }
                if let Some(s) = &mut self.spot {
                    s.reveal();
                }
            }
            WM_MOUSEWHEEL => {
                let last = s.found.hits.len().saturating_sub(MAX);
                s.first = if (wp.0 >> 16) as i16 > 0 { s.first.saturating_sub(1) } else { (s.first + 1).min(last) };
                s.sel = s.sel.clamp(s.first, s.first + MAX - 1);
            }
            WM_MOUSEMOVE => {
                s.pane.mouse = ((lp.0 as i16) as f32, ((lp.0 >> 16) as i16) as f32);
                // Windows también avisa si es la ventana la que apareció debajo del mouse.
                let mut p = POINT::default();
                let _ = unsafe { GetCursorPos(&mut p) };
                if p != std::mem::replace(&mut s.cursor, p) && let Some((_, Do::Hit(i))) = s.pane.hit() {
                    s.sel = i;
                }
            }
            WM_LBUTTONUP | WM_RBUTTONUP => {
                let mut p = s.cursor;
                let _ = unsafe { GetCursorPos(&mut p) };
                let _ = unsafe { ScreenToClient(s.pane.hwnd, &mut p) };
                s.pane.mouse = (p.x as f32, p.y as f32);
                if let Some((_, Do::Hit(i))) = s.pane.hit() {
                    s.sel = i;
                    let files = s.found.hits.get(i).filter(|h| [What::File, What::App].contains(&h.kind));
                    if msg == WM_LBUTTONUP {
                        self.open_hit();
                    } else if files.is_some_and(|h| shell::file_menu(s.pane.hwnd, self.hwnd, &h.path)) {
                        self.close_search(false);
                    }
                }
            }
            _ => {}
        }
    }

    fn open_hit(&mut self) {
        let Some(s) = &mut self.spot else { return };
        let text = s.text();
        // Lo que hay en la lista puede ser de lo que se había escrito antes.
        let ready = s.found.query == text.trim() && !s.found.hits.is_empty();
        s.enter = !ready && !text.trim().is_empty();
        let Some(h) = s.found.hits.get(s.sel).filter(|_| ready).cloned() else { return };
        if h.kind == What::Sum {
            unsafe {
                let _ = SetWindowTextW(s.edit, PCWSTR(wide(&h.path).as_ptr()));
                SendMessageW(s.edit, EM_SETSEL, Some(WPARAM(0)), Some(LPARAM(-1)));
                SendMessageW(s.edit, WM_COPY, None, None);
            }
            return self.close_search(true);
        }
        self.close_search(false);
        match h.kind {
            What::Tidy | What::Undo => _ = std::thread::spawn(move || tidy_up(&h)),
            // Ctrl + Enter: verlo en su carpeta.
            What::File if unsafe { GetKeyState(VK_CONTROL.0 as i32) } < 0 => self.reveal(&h.path),
            _ => self.act(Act::Launch(h.path)),
        }
    }
}

/// Mueve archivos solo si se acepta; va en su propio hilo para no detener el dock.
fn tidy_up(h: &Hit) {
    static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let Ok(_one) = ONE.try_lock() else { return };
    let log = crate::find::notes();
    let result = if h.kind == What::Undo {
        if !log.exists() {
            return;
        }
        tidy::undo(&log)
    } else {
        let text = say!("¿{}?\n\n{}\n\n{}\n\nNo se borra nada, y las carpetas y accesos directos se quedan donde están. Para volver atrás, escribe “deshacer” en la búsqueda.", "{}?\n\n{}\n\n{}\n\nNothing is deleted, and folders and shortcuts stay where they are. To go back, type “undo” in the search.", h.name, h.path, h.detail);
        if h.path.is_empty() || install::ask(&text, MB_OKCANCEL | MB_ICONQUESTION) != IDOK {
            return;
        }
        let result = tidy::run(std::path::Path::new(&h.path), &log, lang::en());
        shell::open(&h.path, "");
        result
    };
    match result {
        Ok((n, 0)) if h.kind == What::Undo => _ = install::ask(&say!("Listo: {n} archivos volvieron a su lugar.", "Done: {n} files went back to where they were."), MB_ICONINFORMATION),
        Ok((_, 0)) => {}
        Ok((n, failed)) => _ = install::ask(&say!("Se movieron {n} archivos, pero {failed} no: puede que estén abiertos en otra app o que ya haya otro con ese nombre.", "{n} files were moved, but {failed} were not: they may be open in another app, or there may already be a file with that name."), MB_ICONWARNING),
        Err(e) => _ = install::ask(&say!("No se pudo terminar: {e}", "Could not finish: {e}"), MB_ICONWARNING),
    }
}

struct Look<'a> {
    bg: u32,
    alpha: f32,
    height: f32,
    shown: f32,
    sel: usize,
    first: usize,
    caret: bool,
    done: bool,
    note: &'a str,
}

impl Ui<'_> {
    /// `from` y `to`: el texto que queda antes de cada extremo de lo seleccionado.
    fn spot(&mut self, text: &str, from: &str, to: &str, hits: &[Hit], l: &Look) {
        let (x, y, h) = (AIR, AIR, l.height);
        self.a = l.shown;
        for i in 0..11 {
            let e = 2.0 * i as f32 + 1.0;
            self.fill(x - e, y - e + 5.0, W + 2.0 * e, h + 2.0 * e - 5.0, 18.0 + e, 0x000000, 0.022);
        }
        self.fill(x, y, W, h, 18.0, l.bg, l.alpha);
        self.ring(x, y, W, h, 18.0, self.fg, 0.14, 1.0);

        let cy = y + FIELD / 2.0;
        self.text("\u{e721}", x + 30.0, cy, 0.5, 19.0, 400, self.dim());
        let left = x + 56.0;
        let note = if l.note.is_empty() || text.is_empty() { 0.0 } else { self.mask(l.note, 13.0, 400).w as f32 / self.s + 16.0 };
        self.text(l.note, x + W - 24.0, cy, 1.0, 13.0, 400, self.dim());
        let max = W - 56.0 - 24.0 - note;
        let width = |ui: &mut Self, t: &str| if t.is_empty() { 0.0 } else { ui.mask(t, 21.0, 400).w as f32 / ui.s };
        let (a, b) = (width(self, from), width(self, to));
        // Si no cabe, se ve el final, que es donde se escribe.
        let skip = (b - max).max(0.0);
        if from != to {
            self.fill(left + (a - skip).max(0.0), cy - 14.0, b - skip - (a - skip).max(0.0), 28.0, 3.0, ACCENT, 0.45);
        }
        if text.is_empty() {
            self.text(tr("Buscar apps, archivos o “pdf de ayer”", "Search apps, files or “yesterday's pdfs”"), left + 2.0, cy, 0.0, 21.0, 400, self.dim());
        } else if skip == 0.0 {
            self.fit(text, left, cy, 0.0, 21.0, 400, self.fg, max);
        } else {
            let n = to.chars().count();
            let cut = (n as f32 * skip / b).ceil() as usize + 1;
            let tail: String = to.chars().skip(cut).collect();
            self.text(&tail, left + max, cy, 1.0, 21.0, 400, self.fg);
        }
        if l.caret && from == to {
            self.fill(left + b - skip, cy - 13.0, 2.0, 26.0, 1.0, ACCENT, 1.0);
        }
        if h <= FIELD + 1.0 {
            return;
        }

        self.fill(x + 16.0, y + FIELD, W - 32.0, 1.0 / self.s, 0.0, self.fg, 0.15);
        for (i, hit) in hits.iter().enumerate().skip(l.first).take(MAX) {
            let ty = y + FIELD + 5.0 + (i - l.first) as f32 * LINE;
            // Mientras se despliega, cada fila aparece cuando ya cabe.
            self.a = l.shown * ((y + h - ty - LINE * 0.6) / (LINE * 0.4)).clamp(0.0, 1.0);
            if self.a == 0.0 {
                break;
            }
            self.zone(x + 8.0, ty, W - 16.0, LINE, Do::Hit(i));
            let (mut fg, mut dim) = (self.fg, self.dim());
            if i == l.sel {
                self.fill(x + 8.0, ty + 1.0, W - 16.0, LINE - 2.0, 10.0, ACCENT, 1.0);
                (fg, dim) = (0xffffff, 0xe0edff);
            }
            let (mx, my) = (x + 36.0, ty + LINE / 2.0);
            let glyph = match hit.kind {
                What::Sum => "\u{e8ef}",
                What::Web => "\u{e774}",
                What::File => "\u{e8a5}",
                What::Tidy => "\u{e8de}",
                What::Undo => "\u{e7a7}",
                What::App => "\u{ecaa}",
            };
            match &hit.icon {
                Some(img) => {
                    let r = self.px(mx - 16.0, my - 16.0, 32.0, 32.0);
                    self.c.image(img, r, self.a);
                }
                // Al icono de verdad le falta un instante.
                None if !l.done && [What::App, What::File].contains(&hit.kind) => {}
                None => self.text(glyph, mx, my, 0.5, 21.0, 400, fg),
            }
            self.fit(&hit.name, x + 64.0, my - 9.0, 0.0, 14.5, 400, fg, W - 64.0 - 28.0);
            self.fit(&hit.detail, x + 64.0, my + 10.0, 0.0, 12.0, 400, dim, W - 64.0 - 28.0);
        }
        if hits.len() > MAX {
            let (all, n) = (MAX as f32 * LINE - 8.0, hits.len() as f32);
            self.a = l.shown;
            self.fill(x + W - 6.0, y + FIELD + 9.0 + all * l.first as f32 / n, 3.0, all * MAX as f32 / n, 1.5, self.fg, 0.35);
        }
    }
}
