//! Búsqueda en medio de la pantalla, como Spotlight. Lo que se escribe va a un
//! campo de texto de Windows que no se ve (así funcionan solas las tildes, pegar,
//! deshacer…) y aquí se dibuja lo que contiene. El menú Inicio es esta misma
//! ventana con más cosas debajo (ver `start`).

use super::{liquid::{AIR, Liquid}, settings::*, start::Home, top::Pane, *};
use crate::tidy;
use crate::find::{Finder, Found, Hit, Kind as What, MAX};
use windows::Win32::{Graphics::Gdi::ScreenToClient, UI::Controls::{EM_GETSEL, EM_LIMITTEXT, EM_SETSEL}};

const W: f32 = 640.0;
const FIELD: f32 = 56.0;
pub const LINE: f32 = 48.0;
const FULL: f32 = FIELD + MAX as f32 * LINE + 9.0;

pub struct Spot {
    pub pane: Pane,
    liquid: Liquid,
    at: POINT,
    /// El resto del menú Inicio, si es eso lo que se abrió.
    pub home: Option<Home>,
    /// Resultados que caben a la vez.
    max: usize,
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
    pub fn text(&self) -> String {
        read(self.edit)
    }

    /// Corre la lista lo justo para que se vea lo elegido.
    fn reveal(&mut self) {
        self.first = self.first.clamp((self.sel + 1).saturating_sub(self.max), self.sel);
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

    fn rows(&self, dpi: f32) -> i32 {
        if self.home.is_some() { self.pane.size.cy } else { ((self.height + 2.0 * AIR) * dpi).ceil() as i32 }
    }

    /// Al aparecer sube los últimos píxeles.
    fn place(&self, dpi: f32) -> POINT {
        POINT { y: self.at.y + ((1.0 - self.shown).powi(2) * 14.0 * dpi) as i32, ..self.at }
    }

    fn present(&mut self, dpi: f32) {
        self.pane.alpha = self.shown;
        self.pane.show(self.place(dpi), self.rows(dpi));
    }
}

/// El campo de Windows donde cae lo que se escribe en esa ventana.
pub fn field(owner: HWND, limit: usize) -> Option<HWND> {
    unsafe {
        // Fuera de la vista pero "visible": una ventana oculta no recibe el teclado.
        let style = WS_CHILD | WS_VISIBLE | WINDOW_STYLE(ES_AUTOHSCROLL as u32);
        let edit = CreateWindowExW(WINDOW_EX_STYLE(0), w!("EDIT"), None, style, -20, -20, 10, 10, Some(owner), None, None, None).ok()?;
        SendMessageW(edit, EM_LIMITTEXT, Some(WPARAM(limit)), None);
        // De paso activa Ctrl+Retroceso.
        let _ = SHAutoComplete(edit, SHACF_AUTOAPPEND_FORCE_OFF | SHACF_AUTOSUGGEST_FORCE_OFF);
        Some(edit)
    }
}

pub fn read(edit: HWND) -> String {
    let mut buf = [0u16; 256];
    let n = unsafe { GetWindowTextW(edit, &mut buf) };
    String::from_utf16_lossy(&buf[..n as usize])
}

/// Lo que queda antes de cada extremo de lo seleccionado en el campo.
pub fn ends(edit: HWND, text: &str) -> (String, String) {
    let (mut from, mut to) = (0u32, 0u32);
    unsafe { SendMessageW(edit, EM_GETSEL, Some(WPARAM(&raw mut from as usize)), Some(LPARAM(&raw mut to as isize))) };
    // Windows cuenta en UTF-16.
    let upto = |n: u32| String::from_utf16_lossy(&text.encode_utf16().take(n as usize).collect::<Vec<_>>());
    (upto(from), upto(to))
}

impl App {
    /// Abre la búsqueda, o la cierra si ya estaba.
    pub fn toggle_search(&mut self) {
        if self.spot.as_ref().is_some_and(|s| s.home.is_none()) {
            return self.close_search(true);
        }
        let (scr, dpi) = (Self::screen(), self.dpi);
        let size = SIZE { cx: ((W + 2.0 * AIR) * dpi) as i32, cy: ((FULL + 2.0 * AIR) * dpi) as i32 };
        // Un poco por encima del centro, como en el Mac, y con sitio para todos los resultados.
        let y = scr.top + ((scr.bottom - scr.top) as f32 * 0.3 - AIR * dpi) as i32;
        self.open_spot(POINT { x: (scr.left + scr.right - size.cx) / 2, y: y.min(scr.bottom - size.cy).max(scr.top) }, size, MAX, None);
    }

    pub fn open_spot(&mut self, at: POINT, size: SIZE, max: usize, home: Option<Home>) {
        let s = self.dpi;
        let before = self.spot.as_ref().map(|s| s.before).unwrap_or_else(|| unsafe { GetForegroundWindow() });
        self.close_panels();
        let liquid = self.behind(at, size);
        let Some(mut pane) = Pane::new(w!("DockitoBuscar"), size.cx as f32, size.cy as f32) else { return };
        (pane.fades, pane.lingers) = (true, true);
        let Some(edit) = field(pane.hwnd, 200) else { return };
        let mut cursor = POINT::default();
        unsafe {
            // Al revés que el dock, esta ventana sí necesita el teclado.
            let style = GetWindowLongPtrW(pane.hwnd, GWL_EXSTYLE) & !(WS_EX_NOACTIVATE.0 as isize);
            SetWindowLongPtrW(pane.hwnd, GWL_EXSTYLE, style);
            let _ = GetCursorPos(&mut cursor);
            SetTimer(Some(pane.hwnd), 1, 530, None);
        }
        self.finder.get_or_insert_with(|| Finder::new(self.hwnd, WM_FOUND, (32.0 * s) as i32)).ask("");
        let hwnd = pane.hwnd;
        self.spot = Some(Spot {
            pane, liquid, at, home, max, edit, texts: Texts::new(), found: Found { done: true, ..Default::default() }, sel: 0, first: 0, enter: false,
            shown: 0.0, height: FIELD, caret: true, cursor, before,
        });
        self.draw_spot();
        shell::focus(hwnd);
        let _ = unsafe { SetFocus(Some(edit)) };
    }

    pub fn close_search(&mut self, give_back: bool) {
        let Some(s) = self.spot.take() else { return };
        let before = s.before;
        // Antes de cerrarla: después ya no somos quien puede ceder el foco.
        if give_back && !before.is_invalid() {
            let _ = unsafe { SetForegroundWindow(before) };
        }
    }

    pub fn step_spot(&mut self, dt: f32) -> bool {
        let Some(s) = &mut self.spot else { return false };
        let mut busy = s.shown < 1.0;
        if busy {
            s.shown = (s.shown + dt / 0.14).min(1.0);
        }
        if let Some(h) = &mut s.home {
            let moved = h.step(dt);
            s.pane.dirty |= moved;
            busy |= moved;
        } else {
            let goal = s.goal();
            if s.height != goal {
                s.height += (goal - s.height) * (1.0 - (-dt * 24.0).exp());
                if (s.height - goal).abs() < 0.4 {
                    s.height = goal;
                }
                (busy, s.pane.dirty) = (true, true);
            }
        }
        if busy && !s.pane.dirty {
            s.present(self.dpi);
        }
        busy
    }

    pub fn draw_spot(&mut self) {
        let Some(mut s) = self.spot.take_if(|s| s.pane.dirty) else { return };
        if s.texts.len() > 400 {
            s.texts.clear();
        }
        let dpi = self.dpi;
        let text = s.text();
        let (from, to) = ends(s.edit, &text);
        let typed = Typed { text: &text, from: &from, to: &to, caret: s.caret, note: &s.found.note };
        let list = List { hits: &s.found.hits, sel: s.sel, first: s.first, max: s.max, done: s.found.done };
        let cards = match &s.home {
            Some(h) => h.plan.cards.clone(),
            None => vec![Rect { x: 0.0, y: 0.0, w: W, h: s.height }],
        };
        let cards = cards.iter().map(|r| Rect { x: ((r.x + AIR) * dpi).round(), y: ((r.y + AIR) * dpi).round(), w: (r.w * dpi).round(), h: (r.h * dpi).round() }).collect();
        let (blur, lens, rows) = (self.cfg.glass[0] * dpi, self.crystal(), s.rows(dpi));
        s.pane.alpha = s.shown;
        let (at, liquid) = (s.place(dpi), &mut s.liquid);
        let home = s.home.as_ref();
        s.pane.paint(&self.cfg, self.dpi, &mut s.texts, ink(self.background()), at, rows, |ui| {
            liquid.draw(&mut ui.c, s.at, cards, blur, lens);
            match home {
                Some(h) => ui.home(self, h, &typed, &list, &liquid.base),
                None => {
                    ui.field(Rect { x: AIR, y: AIR, w: W, h: FIELD }, 21.0, &typed);
                    if s.height > FIELD + 1.0 {
                        ui.fill(AIR + 16.0, AIR + FIELD, W - 32.0, 1.0 / ui.s, 0.0, ui.fg, 0.15);
                        ui.hits(Rect { x: AIR, y: AIR + FIELD + 5.0, w: W, h: s.height - FIELD - 5.0 }, &list);
                    }
                }
            }
        });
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
            // El menú Inicio tiene algo nuevo que mostrar.
            WM_FOUND if wp.0 == 1 => {}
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
                let key = VIRTUAL_KEY(wp.0 as u16);
                if s.home.is_some() && s.text().trim().is_empty() && key != VK_ESCAPE {
                    return self.home_key(key);
                }
                match key {
                    VK_DOWN | VK_TAB => s.sel = (s.sel + 1) % n,
                    VK_UP => s.sel = (s.sel + n - 1) % n,
                    // Primero borra lo escrito, y después cierra.
                    VK_ESCAPE if !s.text().is_empty() => _ = unsafe { SetWindowTextW(s.edit, None) },
                    VK_ESCAPE => self.close_search(true),
                    VK_RETURN => self.open_hit(),
                    _ => {}
                }
                if let Some(s) = &mut self.spot {
                    s.reveal();
                }
            }
            WM_MOUSEWHEEL => {
                let up = (wp.0 >> 16) as i16 > 0;
                if let Some(h) = s.home.as_mut().filter(|_| unsafe { GetWindowTextLengthW(s.edit) } == 0) {
                    return h.scroll(if up { -1 } else { 1 });
                }
                let last = s.found.hits.len().saturating_sub(s.max);
                s.first = if up { s.first.saturating_sub(1) } else { (s.first + 1).min(last) };
                s.sel = s.sel.clamp(s.first, s.first + s.max - 1);
            }
            WM_MOUSEMOVE => {
                s.pane.mouse = ((lp.0 as i16) as f32, ((lp.0 >> 16) as i16) as f32);
                // Windows también avisa si es la ventana la que apareció debajo del mouse.
                let mut p = POINT::default();
                let _ = unsafe { GetCursorPos(&mut p) };
                if p != std::mem::replace(&mut s.cursor, p) {
                    match s.pane.hit() {
                        Some((_, Do::Hit(i))) => s.sel = i,
                        _ => s.home.iter_mut().for_each(|h| h.sel = None),
                    }
                }
            }
            WM_LBUTTONUP | WM_RBUTTONUP => {
                let mut p = s.cursor;
                let _ = unsafe { GetCursorPos(&mut p) };
                let _ = unsafe { ScreenToClient(s.pane.hwnd, &mut p) };
                s.pane.mouse = (p.x as f32, p.y as f32);
                if let Some(act) = s.home.as_ref().and_then(|_| s.pane.hit()).map(|h| h.1).filter(|a| !matches!(a, Do::Hit(_))) {
                    return self.home_click(act, msg == WM_RBUTTONUP);
                }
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
        if h.kind == What::Sum && h.path.is_empty() {
            return;
        }
        if let Some(ask) = super::orders::sure(&h) {
            (s.found.hits, s.sel, s.first) = (ask, 0, 0);
            return;
        }
        if h.kind == What::Sum {
            unsafe {
                let _ = SetWindowTextW(s.edit, PCWSTR(wide(&h.path).as_ptr()));
                SendMessageW(s.edit, EM_SETSEL, Some(WPARAM(0)), Some(LPARAM(-1)));
                SendMessageW(s.edit, WM_COPY, None, None);
            }
            return self.close_search(true);
        }
        if let What::Go(..) = h.kind {
            self.close_search(true);
            return self.run_order(&h.path);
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

/// Lo escrito. `from` y `to`: lo que queda antes de cada extremo de lo seleccionado.
pub struct Typed<'a> {
    pub text: &'a str,
    pub from: &'a str,
    pub to: &'a str,
    pub caret: bool,
    pub note: &'a str,
}

pub struct List<'a> {
    pub hits: &'a [Hit],
    pub sel: usize,
    pub first: usize,
    pub max: usize,
    pub done: bool,
}

impl Ui<'_> {
    /// Campo de búsqueda con letra de tamaño `size`.
    pub fn field(&mut self, r: Rect, size: f32, t: &Typed) {
        let cy = r.y + r.h / 2.0;
        self.text("\u{e721}", r.x + r.h * 0.54, cy, 0.5, size * 0.9, 400, self.dim());
        let left = r.x + r.h;
        let note = if t.note.is_empty() || t.text.is_empty() { 0.0 } else { self.mask(t.note, 13.0, 400).w as f32 / self.s + 16.0 };
        self.text(t.note, r.x + r.w - 24.0, cy, 1.0, 13.0, 400, self.dim());
        self.typed(left, cy, r.w - r.h - 24.0 - note, size, t, tr("Buscar apps, archivos o “pdf de ayer”", "Search apps, files or “yesterday's pdfs”"));
    }

    /// Lo escrito en un campo, con lo seleccionado y el cursor. Vacío, muestra `hint`.
    pub fn typed(&mut self, left: f32, cy: f32, max: f32, size: f32, t: &Typed, hint: &str) {
        let k = size / 21.0;
        let width = |ui: &mut Self, t: &str| if t.is_empty() { 0.0 } else { ui.mask(t, size, 400).w as f32 / ui.s };
        let (a, b) = (width(self, t.from), width(self, t.to));
        // Si no cabe, se ve el final, que es donde se escribe.
        let skip = (b - max).max(0.0);
        if t.from != t.to {
            self.fill(left + (a - skip).max(0.0), cy - 14.0 * k, b - skip - (a - skip).max(0.0), 28.0 * k, 3.0, accent(), 0.45);
        }
        if t.text.is_empty() {
            self.fit(hint, left + 2.0, cy, 0.0, size, 400, self.dim(), max);
        } else if skip == 0.0 {
            self.fit(t.text, left, cy, 0.0, size, 400, self.fg, max);
        } else {
            let n = t.to.chars().count();
            let cut = (n as f32 * skip / b).ceil() as usize + 1;
            let tail: String = t.to.chars().skip(cut).collect();
            self.text(&tail, left + max, cy, 1.0, size, 400, self.fg);
        }
        if t.caret && t.from == t.to {
            self.fill(left + b - skip, cy - 13.0 * k, 2.0, 26.0 * k, 1.0, accent(), 1.0);
        }
    }

    pub fn hits(&mut self, r: Rect, l: &List) {
        for (i, hit) in l.hits.iter().enumerate().skip(l.first).take(l.max) {
            let ty = r.y + (i - l.first) as f32 * LINE;
            // Mientras se despliega, cada fila aparece cuando ya cabe.
            self.a = ((r.y + r.h - ty - LINE * 0.6) / (LINE * 0.4)).clamp(0.0, 1.0);
            if self.a == 0.0 {
                break;
            }
            self.zone(r.x + 8.0, ty, r.w - 16.0, LINE, Do::Hit(i));
            let (mut fg, mut dim) = (self.fg, self.dim());
            if i == l.sel {
                self.fill(r.x + 8.0, ty + 1.0, r.w - 16.0, LINE - 2.0, 10.0, accent(), 1.0);
                (fg, dim) = (0xffffff, 0xe0edff);
            }
            let (mx, my) = (r.x + 36.0, ty + LINE / 2.0);
            let glyph = match hit.kind {
                What::Sum => "\u{e8ef}",
                What::Web => "\u{e774}",
                What::File => "\u{e8a5}",
                What::Tidy => "\u{e8de}",
                What::Undo => "\u{e7a7}",
                What::App => "\u{ecaa}",
                What::Go(glyph, _) => glyph,
            };
            match &hit.icon {
                Some(img) => {
                    let r = self.px(mx - 16.0, my - 16.0, 32.0, 32.0);
                    self.c.image(img, r, self.a);
                }
                // Al icono de verdad le falta un instante.
                None if !l.done && [What::App, What::File].contains(&hit.kind) => {}
                None if let What::Go(_, rgb) = hit.kind => {
                    self.fill(mx - 14.0, my - 14.0, 28.0, 28.0, 8.0, rgb, 1.0);
                    self.text(glyph, mx, my, 0.5, 15.0, 400, 0xffffff);
                }
                None => self.text(glyph, mx, my, 0.5, 21.0, 400, fg),
            }
            self.fit(&hit.name, r.x + 64.0, my - 9.0, 0.0, 14.5, 400, fg, r.w - 64.0 - 28.0);
            self.fit(&hit.detail, r.x + 64.0, my + 10.0, 0.0, 12.0, 400, dim, r.w - 64.0 - 28.0);
        }
        self.a = 1.0;
        self.bar(Rect { h: l.max as f32 * LINE, ..r }, l.first as f32, l.max as f32, l.hits.len() as f32);
    }

    /// Barra de desplazamiento, si hay más de lo que se ve.
    pub fn bar(&mut self, r: Rect, first: f32, seen: f32, all: f32) {
        if all > seen {
            let h = r.h - 8.0;
            self.fill(r.x + r.w - 6.0, r.y + 4.0 + h * first / all, 3.0, h * seen / all, 1.5, self.fg, 0.35);
        }
    }
}
