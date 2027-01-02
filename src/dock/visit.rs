//! El dock en los demás monitores, como en el Mac: al dejar el mouse en su borde, el dock va allá de visita,
//! y al soltarlo vuelve al suyo. De visita no reserva espacio, así que ninguna ventana se mueve.
//! Cada borde es una ventana de dos píxeles, como las esquinas de `tips`: sin nadie encima no gasta nada.
//! ponytail: se dibuja con la escala del monitor principal; en uno de otra escala sale más grande o más chico.

use super::*;

/// Lo que hay que quedarse en el borde. Entre dos monitores se pasa de largo muchas veces.
const WAIT: u32 = 350;
/// Lo que espera a que llegue el mouse, y lo que tarda en irse después.
const COME: Duration = Duration::from_millis(1600);
const LEAVE: Duration = Duration::from_millis(700);

/// Lo que mide un monitor, y lo que Windows deja libre en él.
pub fn area(m: HMONITOR) -> MONITORINFO {
    let mut mi = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    let _ = unsafe { GetMonitorInfoW(m, &mut mi) };
    mi
}

/// La orilla de ese monitor donde va el dock.
fn strip(r: RECT, edge: Edge, side: i32) -> RECT {
    match edge {
        Edge::Bottom => RECT { top: r.bottom - side, ..r },
        Edge::Left => RECT { right: r.left + side, ..r },
        Edge::Right => RECT { left: r.right - side, ..r },
    }
}

impl App {
    pub fn visiting(&self) -> bool {
        self.visit.is_some()
    }

    /// El monitor donde está el dock.
    pub fn home(&self) -> RECT {
        self.visit.unwrap_or_else(Self::screen)
    }

    /// Al día con los ajustes y los monitores que haya.
    pub fn keep_bridges(&mut self) {
        self.bridges.drain(..).for_each(|b| _ = unsafe { DestroyWindow(b.0) });
        if self.cfg.monitors != "seguir" || self.cfg.base {
            self.go_home();
            return;
        }
        let main = Self::screen();
        for r in crate::live::monitors().into_iter().filter(|r| *r != main) {
            let s = strip(r, self.cfg.edge, 2);
            let size = SIZE { cx: s.right - s.left, cy: s.bottom - s.top };
            let (Ok(h), Some((dc, bmp, px))) = (create_window(w!("DockitoPuente"), WS_EX_LAYERED), shell::dib(size.cx, size.cy)) else { continue };
            // Casi transparente: con cero, el mouse la atravesaría.
            unsafe { std::slice::from_raw_parts_mut(px, (size.cx * size.cy) as usize) }.fill(0x01000000);
            update_layered(h, POINT { x: s.left, y: s.top }, size, dc, 1.0);
            unsafe {
                let _ = DeleteDC(dc);
                let _ = DeleteObject(bmp.into());
                let _ = ShowWindow(h, SW_SHOWNOACTIVATE);
            }
            self.bridges.push((h, r));
        }
    }

    pub fn bridge_event(&mut self, h: HWND, msg: u32) {
        let Some(&(_, r)) = self.bridges.iter().find(|b| b.0 == h) else { return };
        match msg {
            // Cada movimiento vuelve a empezar la cuenta: hay que quedarse.
            WM_MOUSEMOVE if self.visit != Some(r) => _ = unsafe { SetTimer(Some(h), 1, WAIT, None) },
            WM_MOUSELEAVE => _ = unsafe { KillTimer(Some(h), 1) },
            WM_TIMER => {
                let _ = unsafe { KillTimer(Some(h), 1) };
                // Con un botón apretado se está arrastrando algo; y en un juego el mouse es del juego.
                if shell::under_mouse(h) && unsafe { GetAsyncKeyState(VK_LBUTTON.0 as i32) } >= 0 && self.game.is_none() && !taken(r, self.cfg.edge) {
                    self.visit_to(r);
                }
            }
            _ => {}
        }
    }

    fn visit_to(&mut self, r: RECT) {
        self.hide_glance();
        self.visit = Some(r);
        // Sale desde el borde, y espera a que llegue el mouse.
        (self.hide, self.hover, self.left_at) = (1.0, false, Instant::now() + COME);
        self.relayout();
        self.show_dock();
    }

    /// Ya nadie lo usa ahí.
    pub fn visit_over(&self) -> bool {
        !self.hover && !self.glancing() && self.press.is_none() && self.spot.as_ref().is_none_or(|s| s.home.is_none()) && self.left_at.elapsed() > LEAVE
    }

    /// Devuelve si hay que seguir mirando: de visita y sin el mouse, cuenta lo que falta para irse.
    pub fn step_visit(&mut self) -> bool {
        if !self.visiting() {
            return false;
        }
        if self.visit_over() && self.hide == 1.0 {
            self.go_home();
        }
        !self.hover && !self.glancing()
    }

    /// Vuelve a su monitor, entrando desde el borde.
    pub fn go_home(&mut self) {
        if self.visit.take().is_some() {
            self.hide = 1.0;
            self.relayout();
            self.show_dock();
        }
    }
}

/// Si ahí hay algo a pantalla completa: un video o un juego mandan en su monitor.
fn taken(r: RECT, edge: Edge) -> bool {
    let s = strip(r, edge, 24);
    let p = POINT { x: if edge == Edge::Right { s.left } else { (s.left + s.right) / 2 }, y: if edge == Edge::Bottom { s.top } else { (s.top + s.bottom) / 2 } };
    shell::covers(unsafe { GetAncestor(WindowFromPoint(p), GA_ROOT) }, r)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_strip_is_on_the_edge_of_its_monitor() {
        let r = RECT { left: 1920, top: -200, right: 3840, bottom: 880 };
        assert_eq!(strip(r, Edge::Bottom, 2), RECT { left: 1920, top: 878, right: 3840, bottom: 880 });
        assert_eq!(strip(r, Edge::Left, 2), RECT { left: 1920, top: -200, right: 1922, bottom: 880 });
        assert_eq!(strip(r, Edge::Right, 2), RECT { left: 3838, top: -200, right: 3840, bottom: 880 });
    }
}
