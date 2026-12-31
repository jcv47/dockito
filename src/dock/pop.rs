//! Los menús de clic derecho, de cristal. Lee cualquier menú de Windows (los de
//! Dockito y los de los archivos, con "Abrir con" y "Enviar a") y lo muestra con
//! el estilo de los paneles. Como el de Windows, no vuelve hasta que se elige.

use super::{liquid::{AIR, Liquid, behind, crystal}, settings::{Texts, Ui}, top::Pane, *};

const ROW: f32 = 28.0;
const SEP: f32 = 11.0;
const EDGE: f32 = 6.0;
/// Lo que espera un submenú para abrirse al pasar el mouse.
const WAIT: Duration = Duration::from_millis(160);

#[derive(Default)]
struct Entry {
    id: u32,
    text: String,
    /// Su atajo de teclado, a la derecha.
    keys: String,
    /// Letra que lo elige.
    letter: Option<char>,
    icon: Option<Img>,
    sub: Option<HMENU>,
    sep: bool,
    off: bool,
    check: bool,
}

struct Level {
    pane: Pane,
    liquid: Liquid,
    texts: Texts,
    list: Vec<Entry>,
    /// Esquina de la ventana, con el aire de la sombra.
    at: POINT,
    w: f32,
    h: f32,
    hot: Option<usize>,
    /// Primera fila a la vista, si no caben todas.
    top: usize,
}

pub struct Style {
    pub cfg: Config,
    pub dpi: f32,
    pub tint: u32,
    pub scr: RECT,
}

/// Dónde sale: un punto y qué parte del menú cae en él, de 0 a 1.
pub type Spot = (POINT, f32, f32);

fn entries(menu: HMENU) -> Vec<Entry> {
    let mut out: Vec<Entry> = vec![];
    for i in 0..unsafe { GetMenuItemCount(Some(menu)) } {
        let mut b = [0u16; 512];
        let mut m = MENUITEMINFOW { cbSize: size_of::<MENUITEMINFOW>() as u32, fMask: MIIM_FTYPE | MIIM_STATE | MIIM_ID | MIIM_SUBMENU | MIIM_BITMAP | MIIM_STRING, dwTypeData: PWSTR(b.as_mut_ptr()), cch: b.len() as u32, ..Default::default() };
        if unsafe { GetMenuItemInfoW(menu, i as u32, true, &mut m) }.is_err() {
            continue;
        }
        if m.fType.contains(MFT_SEPARATOR) {
            // Ni al principio ni dos seguidos.
            if out.last().is_some_and(|e| !e.sep) {
                out.push(Entry { sep: true, ..Default::default() });
            }
            continue;
        }
        let raw = shell::text_of(&b);
        let (name, keys) = raw.split_once('\t').unwrap_or((&raw, ""));
        let (text, letter) = plain(name);
        if text.trim().is_empty() {
            continue;
        }
        // Los números bajos son dibujos de Windows, no imágenes.
        let real = m.hbmpItem.0 as isize > 16;
        out.push(Entry {
            id: m.wID, text, keys: keys.into(), letter, icon: real.then(|| shell::from_bitmap(m.hbmpItem, 0)).flatten(), sub: (!m.hSubMenu.is_invalid()).then_some(m.hSubMenu),
            sep: false, off: m.fState.0 & MFS_DISABLED.0 != 0, check: m.fState.contains(MFS_CHECKED),
        });
    }
    if out.last().is_some_and(|e| e.sep) {
        out.pop();
    }
    out
}

/// El nombre sin el `&` que marca su letra.
fn plain(t: &str) -> (String, Option<char>) {
    let (mut out, mut letter) = (String::new(), None);
    let mut c = t.chars();
    while let Some(x) = c.next() {
        match x {
            '&' => {
                if let Some(n) = c.next() {
                    out.push(n);
                    letter = letter.or(n.to_lowercase().next().filter(|_| n != '&'));
                }
            }
            _ => out.push(x),
        }
    }
    (out, letter)
}

impl Style {
    pub fn new(p: POINT) -> Self {
        let cfg = shell::config();
        let light = match &*cfg.theme { "claro" => true, "oscuro" => false, _ => shell::light_theme() };
        let mut mi = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        let dpi = unsafe {
            let _ = GetMonitorInfoW(MonitorFromPoint(p, MONITOR_DEFAULTTONEAREST), &mut mi);
            GetDpiForSystem()
        };
        Self { dpi: dpi as f32 / 96.0, tint: cfg.color.unwrap_or(if light { 0xf4f4f6 } else { 0x26262a }), scr: mi.rcMonitor, cfg }
    }
}

impl Level {
    /// `beside`: el submenú se abre a un lado de esta fila y no la tapa.
    fn new(menu: HMENU, index: usize, s: &Style, spot: Option<Spot>, mouse: POINT, beside: Option<RECT>) -> Option<Self> {
        shell::menu_message(WM_INITMENUPOPUP, WPARAM(menu.0 as usize), LPARAM(index as isize));
        let list = entries(menu);
        let d = s.dpi;
        let mut texts = Texts::new();
        let mut wide = |t: &str| if t.is_empty() { 0.0 } else { texts.entry((t.into(), (13.0 * d) as u32, 400)).or_insert_with(|| Rc::new(shell::text(&[(t, 13.0 * d, 400)]))).w as f32 / d };
        let names = list.iter().map(|e| wide(&e.text)).fold(0.0, f32::max);
        let keys = list.iter().map(|e| wide(&e.keys)).fold(0.0, f32::max);
        let w = (names + left(&list) + if keys > 0.0 { keys + 24.0 } else { 0.0 } + 34.0).clamp(150.0, 380.0);
        let tall = |e: &Entry| if e.sep { SEP } else { ROW };
        let all = list.iter().map(tall).sum::<f32>() + 2.0 * EDGE;
        let (sw, sh) = ((s.scr.right - s.scr.left) as f32 / d, (s.scr.bottom - s.scr.top) as f32 / d);
        let h = all.min(sh - 16.0);
        let local = |x: i32, y: i32| ((x - s.scr.left) as f32 / d, (y - s.scr.top) as f32 / d);
        let (x, y) = match (beside, spot) {
            (Some(r), _) => {
                let ((l, t), (e, _)) = (local(r.left, r.top), local(r.right, r.top));
                (if e + w + 4.0 > sw { l - w - 2.0 } else { e + 2.0 }, t - EDGE)
            }
            (_, Some((p, ax, ay))) => {
                let p = local(p.x, p.y);
                (p.0 - ax * w, p.1 - ay * h)
            }
            _ => {
                let p = local(mouse.x, mouse.y);
                (if p.0 + w > sw - 6.0 { p.0 - w } else { p.0 + 1.0 }, if p.1 + h > sh - 6.0 { p.1 - h } else { p.1 + 1.0 })
            }
        };
        let (x, y) = (x.clamp(6.0, (sw - w - 6.0).max(6.0)), y.clamp(6.0, (sh - h - 6.0).max(6.0)));
        let at = POINT { x: s.scr.left + ((x - AIR) * d) as i32, y: s.scr.top + ((y - AIR) * d) as i32 };
        let size = SIZE { cx: ((w + 2.0 * AIR) * d) as i32, cy: ((h + 2.0 * AIR) * d) as i32 };
        let liquid = behind(&s.cfg, s.tint, d, s.scr, at, size);
        let mut pane = Pane::new(w!("DockitoMenu"), size.cx as f32, size.cy as f32)?;
        pane.alpha = 0.0;
        pane.lingers = true;
        (!list.is_empty()).then_some(Self { pane, liquid, texts, list, at, w, h, hot: None, top: 0 })
    }

    /// Las filas que se ven: número, dónde empieza y su alto.
    fn rows(&self) -> Vec<(usize, f32, f32)> {
        let mut y = EDGE;
        let mut out = vec![];
        for (i, e) in self.list.iter().enumerate().skip(self.top) {
            let h = if e.sep { SEP } else { ROW };
            if y + h > self.h - EDGE + 0.5 {
                break;
            }
            out.push((i, y, h));
            y += h;
        }
        out
    }

    /// Dónde está el mouse: fuera, dentro o sobre una fila que se puede elegir.
    fn over(&self, p: POINT, d: f32) -> Option<Option<usize>> {
        let (x, y) = ((p.x - self.at.x) as f32 / d - AIR, (p.y - self.at.y) as f32 / d - AIR);
        let inside = x >= 0.0 && y >= 0.0 && x < self.w && y < self.h;
        inside.then(|| self.rows().into_iter().find(|&(i, t, h)| y >= t && y < t + h && !self.list[i].sep).map(|r| r.0))
    }

    /// La fila en la pantalla, para poner su submenú al lado.
    fn place(&self, i: usize, d: f32) -> RECT {
        let y = self.rows().iter().find(|r| r.0 == i).map_or(EDGE, |r| r.1);
        let at = |x: f32, y: f32| (self.at.x + ((x + AIR) * d) as i32, self.at.y + ((y + AIR) * d) as i32);
        let (a, b) = (at(0.0, y), at(self.w, y + ROW));
        RECT { left: a.0, top: a.1, right: b.0, bottom: b.1 }
    }

    /// Con las flechas: la siguiente que se pueda elegir, y que quede a la vista.
    fn step(&mut self, by: isize) {
        let n = self.list.len() as isize;
        let mut i = self.hot.map_or(if by > 0 { -1 } else { n }, |h| h as isize);
        for _ in 0..n {
            i = (i + by).rem_euclid(n);
            if !self.list[i as usize].sep && !self.list[i as usize].off {
                break;
            }
        }
        self.hot = Some(i as usize);
        self.top = self.top.min(i as usize);
        while self.rows().last().is_some_and(|r| r.0 < i as usize) {
            self.top += 1;
        }
        self.pane.dirty = true;
    }

    fn scroll(&mut self, up: bool) {
        if up {
            self.top = self.top.saturating_sub(1);
        } else if self.rows().last().is_some_and(|r| r.0 + 1 < self.list.len()) {
            self.top += 1;
        }
        self.pane.dirty = true;
    }

    fn draw(&mut self, s: &Style) {
        let d = s.dpi;
        let card = Rect { x: (AIR * d).round(), y: (AIR * d).round(), w: (self.w * d).round(), h: (self.h * d).round() };
        let l = crystal(&s.cfg, s.tint, d);
        // Pequeño: ni tan redondo ni tan doblado como un panel, y siempre legible.
        let lens = Lens { radius: l.radius.min(14.0 * d), bend: l.bend * 0.6, opacity: l.opacity.max(0.55), ..l };
        let (rows, left) = (self.rows(), left(&self.list));
        let (list, hot, w, liquid, at, seen) = (&self.list, self.hot, self.w, &mut self.liquid, self.at, rows.len());
        self.pane.paint(&s.cfg, d, &mut self.texts, ink(s.tint), at, i32::MAX, |ui: &mut Ui| {
            liquid.draw(&mut ui.c, at, vec![card], s.cfg.glass[0] * d, lens);
            for (i, y, h) in rows {
                let (e, x, y) = (&list[i], AIR, AIR + y);
                if e.sep {
                    ui.fill(x + 14.0, y + h / 2.0, w - 28.0, 1.0 / d, 0.0, ui.fg, 0.22);
                    continue;
                }
                let on = hot == Some(i) && !e.off;
                let (mut fg, mut dim) = (ui.fg, ui.dim());
                if on {
                    ui.fill(x + EDGE, y, w - 2.0 * EDGE, h, 8.0, accent(), 1.0);
                    (fg, dim) = (0xffffff, 0xffffff);
                }
                let cy = y + h / 2.0;
                ui.a = if e.off { 0.45 } else { 1.0 };
                if e.check {
                    ui.text("\u{e73e}", x + 20.0, cy, 0.5, 11.0, 400, fg);
                } else if let Some(img) = &e.icon {
                    let r = ui.px(x + 13.0, cy - 8.0, 16.0, 16.0);
                    ui.c.image(img, r, ui.a);
                }
                ui.fit(&e.text, x + left, cy, 0.0, 13.0, 400, fg, w - left - 20.0);
                if e.sub.is_some() {
                    ui.text("\u{e76c}", x + w - 17.0, cy, 0.5, 9.0, 400, dim);
                } else if !e.keys.is_empty() {
                    ui.text(&e.keys, x + w - 16.0, cy, 1.0, 12.0, 400, dim);
                }
                ui.a = 1.0;
            }
            if seen < list.len() {
                let first = list.len().min(self.top);
                ui.bar(Rect { x: AIR, y: AIR, w, h: self.h }, first as f32, seen as f32, list.len() as f32);
            }
        });
    }
}

/// Donde empieza el texto: más adentro si alguno lleva icono o marca.
fn left(list: &[Entry]) -> f32 {
    if list.iter().any(|e| e.check || e.icon.is_some()) { 36.0 } else { 18.0 }
}

/// Muestra el menú y devuelve lo que se eligió, o cero.
pub fn track(menu: HMENU, owner: HWND, spot: Option<Spot>) -> u32 {
    let mut mouse = POINT::default();
    unsafe {
        let _ = GetCursorPos(&mut mouse);
        // Con el foco aquí, un clic en otra app se nota.
        let _ = SetForegroundWindow(owner);
    }
    let style = Style::new(spot.map_or(mouse, |s| s.0));
    let Some(root) = Level::new(menu, 0, &style, spot, mouse, None) else { return 0 };
    let mut front = unsafe { GetForegroundWindow() };
    let born = Instant::now();
    let timer = unsafe { SetTimer(Some(root.pane.hwnd), 1, 15, None) };
    let mut levels = vec![root];
    // Que el menú aparezca bajo el mouse no elige nada: hay que moverlo.
    let mut last = mouse;
    let mut since = Instant::now();
    let mut chosen = None;
    let mut msg = MSG::default();
    while chosen.is_none() {
        // Las teclas van a la ventana que tenga el foco en este hilo.
        if !unsafe { GetMessageW(&mut msg, None, 0, 0) }.as_bool() {
            unsafe { PostQuitMessage(msg.wParam.0 as i32) };
            break;
        }
        let ours = levels.iter().any(|l| l.pane.hwnd == msg.hwnd);
        let deep = levels.len() - 1;
        let mut open = false;
        match msg.message {
            WM_KEYDOWN | WM_SYSKEYDOWN => match VIRTUAL_KEY(msg.wParam.0 as u16) {
                VK_ESCAPE | VK_LEFT if deep > 0 => _ = levels.pop(),
                VK_ESCAPE | VK_MENU | VK_F10 => chosen = Some(0),
                VK_DOWN => levels[deep].step(1),
                VK_UP => levels[deep].step(-1),
                VK_RIGHT => open = true,
                VK_RETURN | VK_SPACE => {
                    open = true;
                    chosen = levels[deep].pick();
                }
                k => {
                    let c = char::from_u32(unsafe { MapVirtualKeyW(k.0 as u32, MAPVK_VK_TO_CHAR) } & 0xffff).and_then(|c| c.to_lowercase().next());
                    let l = &mut levels[deep];
                    if let Some(i) = c.and_then(|c| l.list.iter().position(|e| e.letter == Some(c) && !e.off)) {
                        (l.hot, l.pane.dirty, open) = (Some(i), true, true);
                        chosen = l.pick();
                    }
                }
            },
            WM_KEYUP | WM_SYSKEYUP | WM_CHAR | WM_SYSCHAR => {}
            WM_HOTKEY if msg.wParam.0 == super::deskmenu::DESK => {
                // Otro clic derecho en el escritorio: este se cierra y sale el nuevo.
                let _ = unsafe { PostMessageW(Some(msg.hwnd), msg.message, msg.wParam, msg.lParam) };
                chosen = Some(0);
            }
            WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN | WM_NCLBUTTONDOWN | WM_NCRBUTTONDOWN if !ours => {
                // Cierra el menú, y el clic sigue su camino.
                let _ = unsafe { PostMessageW(Some(msg.hwnd), msg.message, msg.wParam, msg.lParam) };
                chosen = Some(0);
            }
            WM_LBUTTONUP | WM_RBUTTONUP if ours => {
                let hit = levels.iter().rposition(|l| matches!(l.over(cursor(), style.dpi), Some(Some(_))));
                if let Some(k) = hit {
                    levels[k].hot = levels[k].over(cursor(), style.dpi).flatten();
                    levels.truncate(k + 1);
                    chosen = levels[k].pick();
                    open = true;
                }
            }
            WM_MOUSEWHEEL => {
                let up = (msg.wParam.0 >> 16) as i16 > 0;
                levels[deep].scroll(up);
            }
            _ => unsafe {
                let _ = DispatchMessageW(&msg);
            },
        }
        let now = cursor();
        if now != last {
            last = now;
            // El de más arriba manda: los submenús tapan a su padre.
            if let Some((k, at)) = levels.iter().enumerate().rev().find_map(|(k, l)| Some((k, l.over(now, style.dpi)?))) {
                if levels[k].hot != at {
                    // Al ir hacia el submenú abierto se cruza el borde: no se cierra.
                    if at.is_some() || k == levels.len() - 1 {
                        levels.truncate(k + 1);
                        (levels[k].hot, levels[k].pane.dirty, since) = (at, true, Instant::now());
                    }
                }
            } else if levels.last().is_some_and(|l| l.hot.is_some()) && let Some(l) = levels.last_mut() {
                (l.hot, l.pane.dirty) = (None, true);
            }
        }
        let deep = levels.len() - 1;
        let under = matches!(levels[deep].over(now, style.dpi), Some(Some(_)));
        let sub = levels[deep].hot.and_then(|i| Some((i, levels[deep].list[i].sub.filter(|_| !levels[deep].list[i].off)?)));
        if let Some((i, m)) = sub.filter(|_| chosen.is_none() && (open || under && since.elapsed() > WAIT)) {
            let row = levels[deep].place(i, style.dpi);
            if let Some(mut l) = Level::new(m, i, &style, None, mouse, Some(row)) {
                if open && !under {
                    l.step(1);
                }
                levels.push(l);
            } else {
                // Vacío: que no lo intente en cada cuadro.
                levels[deep].list[i].sub = None;
                levels[deep].list[i].off = true;
                levels[deep].pane.dirty = true;
            }
        }
        for l in &mut levels {
            let fresh = l.pane.alpha < 1.0;
            l.pane.alpha = (l.pane.alpha + 0.2).min(1.0);
            if l.pane.dirty {
                l.draw(&style);
            } else if fresh {
                l.pane.show(l.at, l.pane.size.cy);
            }
        }
        let fg = unsafe { GetForegroundWindow() };
        if born.elapsed() < Duration::from_millis(150) {
            front = fg; // El cambio de ventana aún puede estar llegando.
        } else if fg != front {
            chosen = Some(0);
        }
    }
    unsafe {
        let _ = KillTimer(Some(levels[0].pane.hwnd), timer);
    }
    chosen.unwrap_or(0)
}

impl Level {
    /// Lo que se elige con la fila señalada, si no abre otro menú.
    fn pick(&self) -> Option<u32> {
        let e = &self.list[self.hot?];
        (!e.off && e.sub.is_none()).then_some(e.id)
    }
}

pub fn cursor() -> POINT {
    let mut p = POINT::default();
    let _ = unsafe { GetCursorPos(&mut p) };
    p
}

#[cfg(test)]
mod tests {
    #[test]
    fn letters() {
        assert_eq!(super::plain("&Abrir con"), ("Abrir con".into(), Some('a')));
        assert_eq!(super::plain("Tom && Jerry"), ("Tom & Jerry".into(), None));
    }
}
