//! Todas las ventanas a la vez, como el Mission Control de macOS: se apartan sin taparse, se elige una
//! y vuelve a su sitio con ella delante. Arriba, los escritorios de Windows. Ninguna ventana se mueve
//! de verdad: lo que se ve son miniaturas vivas de Windows, como en `stage`.
//!
//! Windows no deja que otro programa pase una ventana de un escritorio a otro, ni ofrece la lista: se
//! lee de su registro, y se cambia con sus propios atajos.

use super::{settings::*, stage::between, top::Pane, *};
use std::sync::atomic::Ordering::Relaxed;
use windows::Win32::{Graphics::Dwm::*, System::RemoteDesktop::ProcessIdToSessionId};

/// Windows + Tab, y desde aquí las teclas mientras está abierto, en el orden de `KEYS`.
pub const MISSION: usize = 20;
pub const KEYS: [VIRTUAL_KEY; 6] = [VK_ESCAPE, VK_RETURN, VK_LEFT, VK_RIGHT, VK_UP, VK_DOWN];
pub static OPEN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

const SECS: f32 = 0.32;
const GAP: f32 = 34.0;
/// Bajo cada ventana, para su icono y su nombre.
const FOOT: f32 = 40.0;
/// Los escritorios, arriba.
const DESK: (f32, f32) = (148.0, 84.0);
const STRIP: f32 = DESK.1 + 48.0;

struct Tile {
    win: HWND,
    board: usize,
    thumb: isize,
    icon: Option<Rc<Img>>,
    full: Rect,
    spot: Rect,
}

/// Lo de un monitor.
struct Board {
    /// Donde Windows dibuja: los clics la atraviesan.
    stand: HWND,
    pane: Pane,
    scr: Rect,
    /// El escritorio de fondo y sus widgets, y las copias pequeñas de los escritorios.
    still: Vec<isize>,
}

struct Desk {
    name: String,
    /// Dónde va su tarjeta, en medidas de la pantalla.
    at: Rect,
}

pub struct Mission {
    boards: Vec<Board>,
    tiles: Vec<Tile>,
    desks: Vec<Desk>,
    now: usize,
    texts: Texts,
    /// 0 las ventanas en su sitio, 1 apartadas.
    t: f32,
    leaving: bool,
    /// Lo que se hace al terminar de irse: teclas para Windows.
    then: Vec<Vec<VIRTUAL_KEY>>,
    sel: Option<usize>,
    cursor: POINT,
}

impl Drop for Mission {
    fn drop(&mut self) {
        OPEN.store(false, Relaxed);
        for t in self.tiles.iter().map(|t| t.thumb).chain(self.boards.iter().flat_map(|b| b.still.iter().copied())) {
            let _ = unsafe { DwmUnregisterThumbnail(t) };
        }
        for b in &self.boards {
            let _ = unsafe { DestroyWindow(b.stand) };
        }
    }
}

/// El sitio de cada ventana en `area`: todas a la misma escala, en filas, cada una cerca de donde estaba.
fn arrange(all: &[Rect], area: Rect, gap: f32, foot: f32) -> Vec<Rect> {
    let mid = |r: &Rect| (r.x + r.w / 2.0, r.y + r.h / 2.0);
    let mut order: Vec<usize> = (0..all.len()).collect();
    order.sort_by(|&a, &b| mid(&all[a]).1.total_cmp(&mid(&all[b]).1).then(mid(&all[a]).0.total_cmp(&mid(&all[b]).0)));
    let total: f32 = all.iter().map(|r| r.w).sum::<f32>().max(1.0);
    let mut best: (f32, Vec<Vec<usize>>) = (0.0, vec![]);
    for n in 1..=all.len() {
        let mut rows = vec![vec![]; n];
        let mut past = 0.0;
        for &i in &order {
            rows[(((past + all[i].w / 2.0) / total * n as f32) as usize).min(n - 1)].push(i);
            past += all[i].w;
        }
        rows.retain(|r| !r.is_empty());
        let wide = rows.iter().map(|r| (area.w - gap * (r.len() - 1) as f32) / r.iter().map(|&i| all[i].w).sum::<f32>()).fold(1.0, f32::min);
        let tall: f32 = rows.iter().map(|r| r.iter().map(|&i| all[i].h).fold(0.0, f32::max)).sum();
        let k = wide.min((area.h - gap * (rows.len() - 1) as f32 - foot * rows.len() as f32) / tall);
        // Con empate, menos filas.
        if k > best.0 * 1.001 {
            best = (k, rows);
        }
    }
    let (k, mut rows) = best;
    let mut out = vec![Rect::default(); all.len()];
    let high = |r: &Vec<usize>| r.iter().map(|&i| all[i].h * k).fold(0.0, f32::max);
    let used = rows.iter().map(high).sum::<f32>() + rows.len() as f32 * foot + (rows.len().max(1) - 1) as f32 * gap;
    let mut y = area.y + (area.h - used) / 2.0;
    for r in &mut rows {
        r.sort_by(|&a, &b| mid(&all[a]).0.total_cmp(&mid(&all[b]).0));
        let h = high(r);
        let mut x = area.x + (area.w - r.iter().map(|&i| all[i].w * k).sum::<f32>() - gap * (r.len() - 1) as f32) / 2.0;
        for &i in r.iter() {
            let (w, own) = (all[i].w * k, all[i].h * k);
            out[i] = Rect { x, y: y + (h - own) / 2.0, w, h: own };
            x += w + gap;
        }
        y += h + foot + gap;
    }
    out
}

/// La vecina de `from` hacia ese lado: la más cerca, y mejor si está en línea.
fn beside(all: &[Rect], from: usize, (dx, dy): (f32, f32)) -> Option<usize> {
    let mid = |r: &Rect| (r.x + r.w / 2.0, r.y + r.h / 2.0);
    let a = mid(&all[from]);
    let far = |i: &usize| {
        let b = mid(&all[*i]);
        let (x, y) = (b.0 - a.0, b.1 - a.1);
        let (along, off) = (x * dx + y * dy, (x * dy + y * dx).abs());
        (along > 1.0 && off <= along * 2.0 + 1.0).then_some(along + off * 2.0)
    };
    (0..all.len()).filter(|i| *i != from).filter_map(|i| Some((i, far(&i)?))).min_by(|a, b| a.1.total_cmp(&b.1)).map(|b| b.0)
}

/// Los escritorios de Windows, en orden, y cuál es el de ahora. Si nunca se creó otro, no anota nada.
fn desks() -> (Vec<String>, usize) {
    const AT: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\VirtualDesktops";
    let bytes = |name| crate::theme::read(AT, name).map(|v| v.1).unwrap_or_default();
    let (all, mut now) = (bytes("VirtualDesktopIDs"), bytes("CurrentVirtualDesktop"));
    if now.is_empty() {
        // Windows 10 lo anota aparte, por sesión.
        let mut id = 0;
        let _ = unsafe { ProcessIdToSessionId(std::process::id(), &mut id) };
        now = crate::theme::read(&format!(r"Software\Microsoft\Windows\CurrentVersion\Explorer\SessionInfo\{id}\VirtualDesktops"), "CurrentVirtualDesktop").map(|v| v.1).unwrap_or_default();
    }
    let names = all.chunks_exact(16).enumerate().map(|(i, g)| {
        let n = |a: &[u8]| a.iter().rev().map(|b| format!("{b:02X}")).collect::<String>();
        let id = format!("{{{}-{}-{}-{}-{}}}", n(&g[..4]), n(&g[4..6]), n(&g[6..8]), hex(&g[8..10]), hex(&g[10..]));
        let own = crate::theme::read(&format!(r"{AT}\Desktops\{id}"), "Name").map(|v| {
            let w: Vec<u16> = v.1.chunks_exact(2).map(|b| u16::from_le_bytes([b[0], b[1]])).take_while(|c| *c != 0).collect();
            String::from_utf16_lossy(&w)
        });
        own.filter(|n| !n.is_empty()).unwrap_or_else(|| say!("Escritorio {}", "Desktop {}", i + 1))
    }).collect::<Vec<_>>();
    let here = all.chunks_exact(16).position(|g| g == now).unwrap_or(0);
    if names.is_empty() { (vec![say!("Escritorio {}", "Desktop {}", 1)], 0) } else { (names, here) }
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|b| format!("{b:02X}")).collect()
}

fn monitors() -> Vec<RECT> {
    unsafe extern "system" fn each(_: HMONITOR, _: HDC, r: *mut RECT, out: LPARAM) -> BOOL {
        unsafe { (*(out.0 as *mut Vec<RECT>)).push(*r) };
        true.into()
    }
    let mut all: Vec<RECT> = vec![];
    let _ = unsafe { EnumDisplayMonitors(None, None, Some(each), LPARAM(&raw mut all as isize)) };
    all
}

fn show(thumb: isize, r: Rect, from: Option<RECT>, scr: Rect) {
    let edge = |a: f32, b: f32| (a - b).round() as i32;
    let props = DWM_THUMBNAIL_PROPERTIES {
        dwFlags: DWM_TNP_VISIBLE | DWM_TNP_RECTDESTINATION | DWM_TNP_OPACITY | DWM_TNP_SOURCECLIENTAREAONLY | if from.is_some() { DWM_TNP_RECTSOURCE } else { 0 },
        rcDestination: RECT { left: edge(r.x, scr.x), top: edge(r.y, scr.y), right: edge(r.x + r.w, scr.x), bottom: edge(r.y + r.h, scr.y) },
        rcSource: from.unwrap_or_default(),
        opacity: 255,
        fVisible: true.into(),
        fSourceClientAreaOnly: false.into(),
    };
    let _ = unsafe { DwmUpdateThumbnailProperties(thumb, &props) };
}

impl App {
    /// Abre, o cierra si ya estaba.
    pub fn toggle_mission(&mut self) {
        if self.mission.is_some() {
            return self.leave_mission(None);
        }
        if self.fullscreen || self.game.is_some() || self.change.is_some() {
            return;
        }
        // Sin otra tecla de por medio, soltar Windows abriría su menú.
        shell::keys(&[VIRTUAL_KEY(0xe8)]);
        self.refresh();
        self.mission = self.new_mission();
        OPEN.store(self.mission.is_some(), Relaxed);
        self.stage_aside(self.mission.is_some());
    }

    fn new_mission(&mut self) -> Option<Mission> {
        let d = self.dpi;
        let under = self.glass.as_ref().map_or(self.hwnd, |g| g.hwnd);
        let back = desktop::host()?;
        let mut whole = RECT::default();
        unsafe { GetWindowRect(back, &mut whole) }.ok()?;
        let mut m = Mission { boards: vec![], tiles: vec![], desks: vec![], now: 0, texts: Texts::new(), t: 0.0, leaving: false, then: vec![], sel: None, cursor: POINT::default() };
        let _ = unsafe { GetCursorPos(&mut m.cursor) };
        let main = Self::screen();
        for scr in monitors() {
            let r = stage::rect(scr);
            let stand = stage::stand(scr)?;
            m.boards.push(Board { stand, pane: Pane::new(w!("DockitoMision"), r.w, r.h)?, scr: r, still: vec![] });
            let b = m.boards.last_mut()?;
            stage::polite(b.pane.hwnd);
            let from = RECT { left: scr.left - whole.left, top: scr.top - whole.top, right: scr.right - whole.left, bottom: scr.bottom - whole.top };
            let mut still = |win: HWND, to: Rect, from| if let Ok(t) = unsafe { DwmRegisterThumbnail(stand, win) } {
                show(t, to, from, r);
                b.still.push(t);
            };
            still(back, r, Some(from));
            // Los widgets del escritorio son ventanas aparte.
            for (h, at) in self.desktop.places().filter(|(_, at)| meets(at, &r)) {
                still(h, at, None);
            }
        }
        // De atrás hacia delante: la última que se registra queda encima.
        for win in shell::windows().into_iter().rev() {
            let Some(full) = motion::bounds(win).map(stage::rect).or_else(|| self.stage_spot(win)) else { continue };
            let mid = (full.x + full.w / 2.0, full.y + full.h / 2.0);
            let board = m.boards.iter().position(|b| inside(&b.scr, mid)).unwrap_or(0);
            let icon = self.items.iter().position(|i| i.wins.contains(&win)).and_then(|i| self.icon_of(i));
            let thumb = unsafe { DwmRegisterThumbnail(m.boards[board].stand, win) }.unwrap_or(0);
            m.tiles.push(Tile { win, board, thumb, icon, full, spot: full });
        }
        let (names, now) = desks();
        let bar = if self.top.is_some() { top::BAR * d } else { 0.0 };
        let wide = names.len() as f32 * (DESK.0 + 16.0) - 16.0;
        let left = (main.left + main.right) as f32 / 2.0 - wide * d / 2.0;
        m.now = now;
        m.desks = names.into_iter().enumerate().map(|(i, name)| Desk { name, at: Rect { x: left + i as f32 * (DESK.0 + 16.0) * d, y: main.top as f32 + bar + 14.0 * d, w: DESK.0 * d, h: DESK.1 * d } }).collect();
        self.lay_mission(&mut m);
        for b in &mut m.boards {
            let at = POINT { x: b.scr.x as i32, y: b.scr.y as i32 };
            // Desde el primer momento recibe el mouse; lo escrito llega al final.
            b.pane.paint(&self.cfg, d, &mut m.texts, 0, at, i32::MAX, |ui| ui.c.px.fill(0x01000000));
            unsafe {
                let _ = SetWindowPos(b.pane.hwnd, Some(under), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW);
                let _ = SetWindowPos(b.stand, Some(b.pane.hwnd), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW);
            }
        }
        place(&m);
        Some(m)
    }

    /// A dónde va cada una.
    fn lay_mission(&self, m: &mut Mission) {
        let (d, main) = (self.dpi, stage::rect(Self::screen()));
        for (n, b) in m.boards.iter().enumerate() {
            let mine: Vec<usize> = (0..m.tiles.len()).filter(|&i| m.tiles[i].board == n).collect();
            let mut a = Rect { x: b.scr.x + 48.0 * d, y: b.scr.y + 48.0 * d, w: b.scr.w - 96.0 * d, h: b.scr.h - 96.0 * d };
            if (b.scr.x, b.scr.y) == (main.x, main.y) {
                let bar = if self.top.is_some() { top::BAR * d } else { 0.0 };
                let dock = self.margin() + 2.0 * self.pad + self.icon + 24.0 * d;
                (a.y, a.h) = (b.scr.y + bar + STRIP * d, b.scr.h - bar - STRIP * d - 24.0 * d);
                match self.cfg.edge {
                    Edge::Bottom => a.h -= dock,
                    Edge::Left => (a.x, a.w) = (a.x + dock, a.w - dock),
                    Edge::Right => a.w -= dock,
                }
            }
            let full: Vec<Rect> = mine.iter().map(|&i| m.tiles[i].full).collect();
            for (i, r) in mine.into_iter().zip(arrange(&full, a, GAP * d, FOOT * d)) {
                m.tiles[i].spot = r;
            }
        }
    }

    pub fn leave_mission(&mut self, pick: Option<usize>) {
        let Some(m) = self.mission.as_mut().filter(|m| !m.leaving) else { return };
        m.leaving = true;
        OPEN.store(false, Relaxed);
        for b in &m.boards {
            let _ = unsafe { ShowWindow(b.pane.hwnd, SW_HIDE) };
        }
        let Some(t) = pick.and_then(|i| m.tiles.get_mut(i)) else { return };
        // Registrarla otra vez la pone encima de las demás.
        unsafe {
            if let Ok(new) = DwmRegisterThumbnail(m.boards[t.board].stand, t.win) {
                show(new, between(t.full, t.spot, m.t), None, m.boards[t.board].scr);
                let _ = DwmUnregisterThumbnail(std::mem::replace(&mut t.thumb, new));
            }
        }
        let win = t.win;
        // La de verdad ya pasa delante, tapada por la imagen hasta que llega.
        if !self.stage_bring(win) {
            shell::focus(win);
        }
    }

    pub fn step_mission(&mut self, dt: f32) -> bool {
        let Some(m) = &mut self.mission else { return false };
        // Se cerró alguna, o se abrió otra.
        let was = m.t;
        m.t = (m.t + if m.leaving { -dt } else { dt } / SECS).clamp(0.0, 1.0);
        if m.leaving && m.t == 0.0 {
            let then = std::mem::take(&mut m.then);
            self.mission = None;
            self.stage_aside(false);
            then.iter().for_each(|k| shell::keys(k));
            return true;
        }
        if was != m.t {
            place(m);
            if m.t == 1.0 {
                m.boards.iter_mut().for_each(|b| b.pane.dirty = true);
            }
        }
        m.t != 1.0 || m.leaving
    }

    /// Una vez por segundo: lo que se cerró ya no está, y las demás se acomodan.
    pub fn tick_mission(&mut self) {
        let Some(mut m) = self.mission.take_if(|m| !m.leaving) else { return };
        let had = m.tiles.len();
        m.tiles.retain(|t| {
            let here = unsafe { IsWindow(Some(t.win)) }.as_bool() && unsafe { IsWindowVisible(t.win) }.as_bool();
            if !here {
                let _ = unsafe { DwmUnregisterThumbnail(t.thumb) };
            }
            here
        });
        if had != m.tiles.len() {
            self.lay_mission(&mut m);
            m.sel = None;
            place(&m);
            m.boards.iter_mut().for_each(|b| b.pane.dirty = true);
        }
        self.mission = Some(m);
    }

    pub fn draw_mission(&mut self) {
        let Some(mut m) = self.mission.take_if(|m| m.t == 1.0 && !m.leaving && m.boards.iter().any(|b| b.pane.dirty)) else { return };
        let d = self.dpi;
        let main = Self::screen();
        let Mission { boards, tiles, desks, now, texts, sel, .. } = &mut m;
        for (n, b) in boards.iter_mut().enumerate().filter(|(_, b)| b.pane.dirty) {
            let o = (b.scr.x, b.scr.y);
            let to = |r: &Rect| Rect { x: (r.x - o.0) / d, y: (r.y - o.1) / d, w: r.w / d, h: r.h / d };
            b.pane.paint(&self.cfg, d, texts, 0xffffff, POINT { x: o.0 as i32, y: o.1 as i32 }, i32::MAX, |ui| {
                ui.c.px.fill(0x01000000);
                if o == (main.left as f32, main.top as f32) {
                    ui.desks(desks, *now, &to);
                }
                for (i, t) in tiles.iter().enumerate().filter(|(_, t)| t.board == n) {
                    let r = to(&t.spot);
                    let over = ui.zone(r.x, r.y, r.w, r.h + FOOT, Do::Hit(i));
                    // Con las flechas, el mouse quieto ya no cuenta.
                    let hot = sel.map_or(over, |s| s == i);
                    if hot {
                        ui.ring(r.x - 3.0, r.y - 3.0, r.w + 6.0, r.h + 6.0, 6.0, accent(), 1.0, 3.0);
                    }
                    let mid = r.x + r.w / 2.0;
                    if let Some(icon) = &t.icon {
                        let at = ui.px(mid - 20.0, r.y + r.h - 22.0, 40.0, 40.0);
                        ui.c.image(icon, at, 1.0);
                    }
                    if hot {
                        let name = shell::title(t.win);
                        let w = (ui.mask(&name, 13.0, 600).w as f32 / d).min(r.w.max(180.0)) + 20.0;
                        ui.fill(mid - w / 2.0, r.y + r.h + 18.0, w, 22.0, 11.0, 0x1c1c1e, 0.78);
                        ui.fit(&name, mid, r.y + r.h + 29.0, 0.5, 13.0, 600, 0xffffff, w - 20.0);
                    }
                    if over {
                        let (x, y) = (r.x - 11.0, r.y - 11.0);
                        let on = ui.zone(x, y, 24.0, 24.0, Do::Dismiss(i as u32));
                        ui.fill(x, y, 24.0, 24.0, 12.0, if on { 0xff453a } else { 0x3a3a3c }, 1.0);
                        ui.text("\u{e8bb}", x + 12.0, y + 12.0, 0.5, 9.0, 400, 0xffffff);
                    }
                }
            });
        }
        self.mission = Some(m);
    }

    pub fn mission_event(&mut self, h: HWND, msg: u32, lp: LPARAM) {
        let Some(m) = self.mission.as_mut().filter(|m| !m.leaving) else { return };
        let Some(b) = m.boards.iter_mut().find(|b| b.pane.hwnd == h) else { return };
        b.pane.mouse = if msg == WM_MOUSELEAVE { (-1.0, -1.0) } else { ((lp.0 as i16) as f32, ((lp.0 >> 16) as i16) as f32) };
        let mut p = POINT::default();
        let _ = unsafe { GetCursorPos(&mut p) };
        let hit = b.pane.hit().map(|z| z.1);
        // Que se abra debajo del mouse no es señalar nada.
        if p != std::mem::replace(&mut m.cursor, p) {
            m.sel = None;
            b.pane.dirty = true;
        }
        if msg != WM_LBUTTONUP {
            return;
        }
        let win = |k: VIRTUAL_KEY| vec![VK_LWIN, VK_CONTROL, k];
        match hit {
            Some(Do::Hit(i)) => self.leave_mission(Some(i)),
            Some(Do::Dismiss(i)) => {
                if let Some(t) = m.tiles.get(i as usize) {
                    let _ = unsafe { PostMessageW(Some(t.win), WM_CLOSE, WPARAM(0), LPARAM(0)) };
                }
            }
            Some(Do::Desk(i)) => {
                m.then = match i {
                    ADD => vec![win(VK_D)],
                    DROP => vec![win(VK_F4)],
                    i => vec![win(if i > m.now { VK_RIGHT } else { VK_LEFT }); i.abs_diff(m.now)],
                };
                self.leave_mission(None);
            }
            _ => self.leave_mission(None),
        }
    }

    pub fn mission_key(&mut self, k: usize) {
        if self.change.is_some() {
            return self.change_key(KEYS[k]);
        }
        let Some(m) = self.mission.as_mut().filter(|m| !m.leaving) else { return };
        let to = match KEYS[k] {
            VK_ESCAPE => return self.leave_mission(None),
            VK_RETURN => {
                let sel = m.sel;
                return self.leave_mission(sel);
            }
            VK_LEFT => (-1.0, 0.0),
            VK_RIGHT => (1.0, 0.0),
            VK_UP => (0.0, -1.0),
            _ => (0.0, 1.0),
        };
        let spots: Vec<Rect> = m.tiles.iter().map(|t| t.spot).collect();
        m.sel = match m.sel {
            Some(i) => beside(&spots, i, to).or(m.sel),
            // La de delante es la última.
            None => spots.len().checked_sub(1),
        };
        m.boards.iter_mut().for_each(|b| b.pane.dirty = true);
    }
}

const ADD: usize = usize::MAX;
const DROP: usize = usize::MAX - 1;

fn meets(a: &Rect, b: &Rect) -> bool {
    a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h
}

/// Cada miniatura donde va en este cuadro.
fn place(m: &Mission) {
    m.tiles.iter().for_each(|t| show(t.thumb, between(t.full, t.spot, m.t), None, m.boards[t.board].scr));
}

impl Ui<'_> {
    fn desks(&mut self, all: &[Desk], now: usize, to: &impl Fn(&Rect) -> Rect) {
        for (i, k) in all.iter().enumerate() {
            let r = to(&k.at);
            let hot = self.zone(r.x, r.y, r.w, r.h + 24.0, Do::Desk(i));
            self.fill(r.x, r.y, r.w, r.h, 10.0, if i == now { accent() } else { 0x1c1c1e }, if hot { 0.7 } else { 0.5 });
            self.ring(r.x, r.y, r.w, r.h, 10.0, 0xffffff, if i == now { 0.9 } else { 0.35 }, if i == now { 2.0 } else { 1.0 });
            self.fit(&k.name, r.x + r.w / 2.0, r.y + r.h / 2.0, 0.5, 13.0, 600, 0xffffff, r.w - 16.0);
            if i == now && all.len() > 1 && hot {
                self.bead(r.x - 9.0, r.y - 9.0, "\u{e8bb}", DROP);
            }
        }
        let r = to(&all[all.len() - 1].at);
        self.bead(r.x + r.w + 18.0, r.y + r.h / 2.0 - 12.0, "\u{e710}", ADD);
    }

    fn bead(&mut self, x: f32, y: f32, glyph: &str, what: usize) {
        let on = self.zone(x, y, 24.0, 24.0, Do::Desk(what));
        self.fill(x, y, 24.0, 24.0, 12.0, if on { accent() } else { 0x3a3a3c }, 1.0);
        self.text(glyph, x + 12.0, y + 12.0, 0.5, 9.0, 400, 0xffffff);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nobody_covers_anybody() {
        let area = Rect { x: 50.0, y: 160.0, w: 1800.0, h: 760.0 };
        for n in 1..30usize {
            let all: Vec<Rect> = (0..n).map(|i| Rect { x: (i * 137 % 900) as f32, y: (i * 89 % 500) as f32, w: 300.0 + (i * 211 % 1600) as f32, h: 200.0 + (i * 173 % 850) as f32 }).collect();
            let out = arrange(&all, area, 34.0, 40.0);
            for (i, a) in out.iter().enumerate() {
                assert!(a.x >= area.x - 0.5 && a.y >= area.y - 0.5 && a.x + a.w <= area.x + area.w + 0.5 && a.y + a.h <= area.y + area.h + 0.5, "{n} {i} {a:?}");
                assert!(a.w > 8.0 && (a.w / a.h - all[i].w / all[i].h).abs() < 0.02, "{n} {i}");
                assert!(out[..i].iter().all(|b| !meets(a, b)), "{n} {i}");
            }
        }
        assert!(arrange(&[], area, 34.0, 40.0).is_empty());
    }

    #[test]
    fn arrows_reach_the_neighbour() {
        let at = |x: f32, y: f32| Rect { x, y, w: 100.0, h: 100.0 };
        let all = [at(0.0, 0.0), at(200.0, 0.0), at(0.0, 200.0), at(220.0, 200.0)];
        assert_eq!(beside(&all, 0, (1.0, 0.0)), Some(1));
        assert_eq!(beside(&all, 0, (0.0, 1.0)), Some(2));
        assert_eq!(beside(&all, 3, (0.0, -1.0)), Some(1));
        assert_eq!(beside(&all, 0, (-1.0, 0.0)), None);
    }
}
