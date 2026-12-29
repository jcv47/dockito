//! Animaciones de ventanas: hacia su icono al minimizar o cerrar, y de vuelta.
//!
//! Windows no deja deformar la ventana de otro programa, así que lo que vuela
//! es una foto, dibujada en una ventana transparente que solo existe mientras
//! dura. La animación propia de Windows hay que apagarla de antemano: empieza
//! antes de que el dock se entere y no se puede cancelar (`App::calm`).
//!
//! ponytail: el dibujo es por CPU y sobra para 1080p; si en 4K pierde cuadros,
//! pasar la malla a Windows.UI.Composition como ya hace `glass`.

use super::*;
pub fn dbg(m: String) { use std::io::Write; if let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).open(shell::dir().join("depura.txt")) { let _ = writeln!(f, "{m}"); } }

use windows::Win32::{Graphics::Dwm::*, UI::Accessibility::*};

pub struct Flight {
    hwnd: HWND,
    overlay: HWND,
    dc: HDC,
    bmp: HBITMAP,
    px: *mut u32,
    area: RECT,
    win: Rect,
    slot: Rect,
    shot: Rc<Shot>,
    genie: bool,
    /// Del icono a la ventana.
    out: bool,
    restored: bool,
    start: Instant,
}

/// Ventana cuyo botón de cerrar se acaba de pulsar: cuando se cierre ya no
/// habrá qué fotografiar.
pub struct Closing {
    hwnd: HWND,
    shot: Shot,
    rect: RECT,
    slot: RECT,
    at: Instant,
    hook: HWINEVENTHOOK,
}

impl Drop for Closing {
    fn drop(&mut self) {
        let _ = unsafe { UnhookWinEvent(self.hook) };
    }
}

impl Drop for Flight {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyWindow(self.overlay);
            let _ = DeleteDC(self.dc);
            let _ = DeleteObject(self.bmp.into());
        }
    }
}

/// Última foto de una ventana minimizada, para sacarla volando otra vez.
pub struct Stored {
    pub hwnd: HWND,
    shot: Rc<Shot>,
    rect: RECT,
}

impl Flight {
    fn new(app: &App, hwnd: HWND, shot: Rc<Shot>, rect: RECT, slot: RECT, genie: bool, out: bool) -> Option<Self> {
        let scr = App::screen();
        let area = RECT {
            left: rect.left.min(slot.left).max(scr.left),
            top: rect.top.min(slot.top).max(scr.top),
            right: rect.right.max(slot.right).min(scr.right),
            bottom: rect.bottom.max(slot.bottom).min(scr.bottom),
        };
        let (w, h) = (area.right - area.left, area.bottom - area.top);
        // Sin parte visible en el monitor del dock no hay nada que animar.
        if w <= 0 || h <= 0 || rect.left >= scr.right || rect.right <= scr.left || rect.top >= scr.bottom || rect.bottom <= scr.top {
            return None;
        }
        let overlay = create_window(w!("DockitoGlass"), WS_EX_LAYERED | WS_EX_TRANSPARENT).ok()?;
        let Some((dc, bmp, px)) = shell::dib(w, h) else {
            let _ = unsafe { DestroyWindow(overlay) };
            return None;
        };
        let local = |r: RECT| Rect {
            x: (r.left - area.left) as f32,
            y: (r.top - area.top) as f32,
            w: (r.right - r.left) as f32,
            h: (r.bottom - r.top) as f32,
        };
        let mut f = Self {
            hwnd, overlay, dc, bmp, px, area, win: local(rect), slot: local(slot), shot, genie, out, restored: false, start: Instant::now(),
        };
        f.draw(app, 0.0);
        // Mostrar debajo del dock: la ventana entra por detrás de la barra.
        let under = app.glass.as_ref().map_or(app.hwnd, |g| g.hwnd);
        let _ = unsafe { SetWindowPos(overlay, Some(under), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW) };
        f.start = Instant::now();
        Some(f)
    }

    fn draw(&self, app: &App, progress: f32) {
        let (w, h) = (self.area.right - self.area.left, self.area.bottom - self.area.top);
        let px = unsafe { std::slice::from_raw_parts_mut(self.px, (w * h) as usize) };
        let t = if self.out { 1.0 - progress } else { progress };
        fly(&mut Canvas { w, h, px }, &self.shot, self.win, self.slot, app.cfg.edge, self.genie, t);
        update_layered(self.overlay, POINT { x: self.area.left, y: self.area.top }, SIZE { cx: w, cy: h }, self.dc);
    }
}

/// Aviso de Windows sobre otras ventanas (minimizar, pulsar un botón, cerrar).
pub unsafe extern "system" fn notice(_: HWINEVENTHOOK, event: u32, h: HWND, object: i32, _: i32, _: u32, _: u32) {
    if object == OBJID_WINDOW.0 || event == EVENT_SYSTEM_CAPTURESTART {
        QUEUE.with_borrow_mut(|q| q.push(Ev::Notice(event, h)));
        // Llega sin que GetMessage retorne: hay que despertar al bucle.
        let _ = unsafe { PostThreadMessageW(windows::Win32::System::Threading::GetCurrentThreadId(), WM_NULL, WPARAM(0), LPARAM(0)) };
    }
}

pub fn listen() {
    for (from, to) in [(EVENT_SYSTEM_CAPTURESTART, EVENT_SYSTEM_CAPTURESTART), (EVENT_SYSTEM_MOVESIZEEND, EVENT_SYSTEM_MOVESIZEEND), (EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MINIMIZEEND)] {
        unsafe { SetWinEventHook(from, to, None, Some(notice), 0, 0, WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS) };
    }
}

fn transitions(h: HWND, on: bool) {
    let off = BOOL::from(!on);
    let _ = unsafe { DwmSetWindowAttribute(h, DWMWA_TRANSITIONS_FORCEDISABLED, (&raw const off).cast(), 4) };
}

/// Rectángulo visible, sin los bordes invisibles de Windows 10/11.
fn bounds(h: HWND) -> Option<RECT> {
    let mut r = RECT::default();
    unsafe {
        if IsIconic(h).as_bool() || !IsWindowVisible(h).as_bool() {
            return None;
        }
        if DwmGetWindowAttribute(h, DWMWA_EXTENDED_FRAME_BOUNDS, (&raw mut r).cast(), size_of::<RECT>() as u32).is_err() {
            GetWindowRect(h, &mut r).ok()?;
        }
    }
    (r.right > r.left && r.bottom > r.top).then_some(r)
}

/// Foto de la pantalla en ese rectángulo. ~30 ms en un PC normal.
fn capture(r: RECT) -> Option<Shot> {
    let (w, h) = (r.right - r.left, r.bottom - r.top);
    unsafe {
        let (dc, bmp, px) = shell::dib(w, h)?;
        let screen = GetDC(None);
        let ok = BitBlt(dc, 0, 0, w, h, Some(screen), r.left, r.top, SRCCOPY).is_ok();
        let _ = GdiFlush();
        ReleaseDC(None, screen);
        let shot = ok.then(|| Shot { w, h, px: std::slice::from_raw_parts(px, (w * h) as usize).iter().map(|p| p | 0xff000000).collect() });
        let _ = DeleteDC(dc);
        let _ = DeleteObject(bmp.into());
        shot
    }
}

impl App {
    fn animates(&self) -> bool {
        self.cfg.effect != "no" && shell::animations_enabled() && !self.fullscreen
    }

    /// Prepara las ventanas nuevas y recuerda dónde está cada una: al
    /// minimizarse ya no se le puede preguntar.
    pub fn track(&mut self, wins: &[HWND]) {
        let on = self.animates();
        self.rects.retain(|h, _| wins.iter().any(|w| w.0 as isize == *h));
        for &h in wins {
            if self.settings.as_ref().is_some_and(|s| s.hwnd == h) {
                continue;
            }
            // Se repite siempre: algunas apps (Firefox) lo revierten.
            if on || self.calmed {
                transitions(h, !on);
            }
            if let Some(r) = bounds(h) {
                self.rects.insert(h.0 as isize, (r, unsafe { IsZoomed(h) }.as_bool()));
            }
        }
        self.calmed = on;
        let live = |s: &Stored| unsafe { IsIconic(s.hwnd) }.as_bool();
        self.stored.retain(live);
    }

    /// Al salir, las ventanas recuperan la animación de Windows.
    pub fn uncalm(&self) {
        if self.calmed {
            self.items.iter().flat_map(|i| &i.wins).for_each(|&h| transitions(h, true));
        }
    }

    /// Dónde está en pantalla el icono de esa ventana; si no tiene, el centro del dock.
    fn slot(&self, h: HWND) -> RECT {
        let (start, len, spots) = self.place();
        let (p, l) = self.items.iter().position(|i| i.wins.contains(&h)).map_or((start + (len - self.icon) / 2.0, self.icon), |i| spots[i]);
        let r = self.map(p, l, self.margin() + self.pad, l);
        let (x, y) = (self.pos.x + r.x as i32, self.pos.y + r.y as i32);
        RECT { left: x, top: y, right: x + r.w as i32, bottom: y + r.h as i32 }
    }

    fn photo(&self, h: HWND, rect: RECT) -> Option<Shot> {
        let mut shot = capture(rect)?;
        if shell::windows_11() && !unsafe { IsZoomed(h) }.as_bool() {
            shot.round(8.0 * self.dpi);
        }
        Some(shot)
    }

    fn launch_flight(&mut self, h: HWND, shot: Rc<Shot>, rect: RECT, slot: RECT, genie: bool, out: bool) -> bool {
        self.flights.retain(|f| f.hwnd != h);
        let f = Flight::new(self, h, shot, rect, slot, genie, out);
        let ok = f.is_some();
        self.flights.extend(f);
        ok
    }

    fn store(&mut self, h: HWND, shot: &Shot, rect: RECT) {
        self.stored.retain(|s| s.hwnd != h);
        self.stored.push(Stored { hwnd: h, shot: Rc::new(shot.half()), rect });
        // ~2 MB cada una en 1080p.
        if self.stored.len() > 6 {
            self.stored.remove(0);
        }
    }

    /// Minimizar desde el dock: la foto tapa la ventana antes de quitarla, sin parpadeo.
    pub fn minimize(&mut self, h: HWND) {
        if self.animates() {
            if let Some((r, shot)) = bounds(h).and_then(|r| Some((r, self.photo(h, r)?))) {
                self.store(h, &shot, r);
                let slot = self.slot(h);
                transitions(h, false);
                if self.launch_flight(h, Rc::new(shot), r, slot, self.cfg.effect == "genie", false) {
                    let _ = unsafe { DwmFlush() };
                }
            }
        }
        let _ = unsafe { ShowWindowAsync(h, SW_MINIMIZE) };
    }

    /// Enfocar una ventana; si está minimizada y hay foto, sale volando del icono.
    pub fn focus(&mut self, h: HWND) {
        let stored = self.stored.iter().position(|s| s.hwnd == h).filter(|_| self.animates() && unsafe { IsIconic(h) }.as_bool());
        if let Some(i) = stored {
            let s = self.stored.remove(i);
            let slot = self.slot(h);
            if self.launch_flight(h, s.shot, s.rect, slot, self.cfg.effect == "genie", true) {
                return; // Se restaura al terminar el vuelo.
            }
        }
        shell::focus(h);
    }

    /// Se minimizó por su cuenta (su botón, el teclado). Windows ya la quitó,
    /// pero DWM conserva su imagen: se pone en su sitio, se fotografía y vuela.
    fn minimized(&mut self, h: HWND) {
        dbg(format!("min {h:?} anim={} cfg={} spi={} full={} rect={:?} recent={:?}", self.animates(), self.cfg.effect, shell::animations_enabled(), self.fullscreen, self.rects.get(&(h.0 as isize)), self.last_minimize.map(|t| t.elapsed())));
        let recent = self.last_minimize.replace(Instant::now()).is_some_and(|t| t.elapsed() < Duration::from_millis(400));
        // Varias a la vez es "mostrar escritorio": animarlas todas sería un atasco.
        if recent || !self.animates() || self.flights.iter().any(|f| f.hwnd == h) {
            return;
        }
        let Some(&(rect, maximized)) = self.rects.get(&(h.0 as isize)) else { return };
        let scr = Self::screen();
        if rect == scr && !maximized {
            return; // Un juego a pantalla completa. Maximizada y sin espacio reservado mide lo mismo.
        }
        let (w, hh) = (rect.right - rect.left, rect.bottom - rect.top);
        let Ok(stand) = create_window(w!("DockitoGlass"), WS_EX_TRANSPARENT) else { return };
        let shown = unsafe {
            DwmRegisterThumbnail(stand, h).and_then(|t| {
                let props = DWM_THUMBNAIL_PROPERTIES {
                    dwFlags: DWM_TNP_VISIBLE | DWM_TNP_RECTDESTINATION | DWM_TNP_OPACITY | DWM_TNP_SOURCECLIENTAREAONLY,
                    rcDestination: RECT { left: 0, top: 0, right: w, bottom: hh },
                    opacity: 255,
                    fVisible: true.into(),
                    fSourceClientAreaOnly: false.into(),
                    ..Default::default()
                };
                DwmUpdateThumbnailProperties(t, &props)?;
                SetWindowPos(stand, Some(self.glass.as_ref().map_or(self.hwnd, |g| g.hwnd)), rect.left, rect.top, w, hh, SWP_NOACTIVATE | SWP_SHOWWINDOW)?;
                DwmFlush()?;
                DwmFlush()
            })
        };
        dbg(format!("  shown={shown:?} rect={rect:?}"));
        if let Some(shot) = shown.ok().and_then(|_| self.photo(h, rect)) {
            self.store(h, &shot, rect);
            let slot = self.slot(h);
            let ok = self.launch_flight(h, Rc::new(shot), rect, slot, self.cfg.effect == "genie", false);
            dbg(format!("  vuelo={ok} slot={slot:?}"));
            let _ = unsafe { DwmFlush() };
        }
        let _ = unsafe { DestroyWindow(stand) }; // Se lleva la miniatura.
    }

    /// Foto preventiva: la ventana puede cerrarse en cualquier momento.
    pub fn arm_close(&mut self, h: HWND) {
        self.closing = None;
        if !self.animates() {
            return;
        }
        let Some(rect) = bounds(h) else { return };
        let Some(shot) = self.photo(h, rect) else { return };
        let mut pid = 0;
        let hook = unsafe {
            GetWindowThreadProcessId(h, Some(&mut pid));
            SetWinEventHook(EVENT_OBJECT_DESTROY, EVENT_OBJECT_HIDE, None, Some(notice), pid, 0, WINEVENT_OUTOFCONTEXT)
        };
        self.closing = Some(Closing { hwnd: h, shot, rect, slot: self.slot(h), at: Instant::now(), hook });
    }

    pub fn notice(&mut self, event: u32, h: HWND) {
        match event {
            EVENT_SYSTEM_MINIMIZESTART => self.minimized(h),
            EVENT_SYSTEM_MINIMIZEEND | EVENT_SYSTEM_MOVESIZEEND => {
                if let Some(r) = bounds(h) {
                    self.rects.insert(h.0 as isize, (r, unsafe { IsZoomed(h) }.as_bool()));
                }
            }
            EVENT_SYSTEM_CAPTURESTART => {
                // Un botón pulsado en la esquina superior derecha: probablemente la X.
                let mut p = POINT::default();
                let h = unsafe {
                    let _ = GetCursorPos(&mut p);
                    GetAncestor(h, GA_ROOT)
                };
                let near = |r: RECT| {
                    let (w, t) = ((60.0 * self.dpi) as i32, (48.0 * self.dpi) as i32);
                    p.x >= r.right - w && p.x <= r.right && p.y >= r.top && p.y <= r.top + t
                };
                if self.rects.contains_key(&(h.0 as isize)) && bounds(h).is_some_and(near) {
                    self.arm_close(h);
                }
            }
            _ if self.closing.as_ref().is_some_and(|c| c.hwnd == h) => {
                let gone = unsafe { !IsWindow(Some(h)).as_bool() || !IsWindowVisible(h).as_bool() };
                if let Some(mut c) = self.closing.take_if(|_| gone) {
                    let shot = std::mem::replace(&mut c.shot, Shot { w: 0, h: 0, px: vec![] });
                    // Como en macOS, cerrar nunca usa el genie.
                    self.launch_flight(h, Rc::new(shot), c.rect, c.slot, false, false);
                }
            }
            _ => {}
        }
    }

    /// Dibuja el cuadro actual de cada vuelo. Devuelve si queda alguno.
    pub fn fly(&mut self) -> bool {
        self.closing.take_if(|c| c.at.elapsed() > Duration::from_secs(3));
        let mut flights = std::mem::take(&mut self.flights);
        flights.retain_mut(|f| {
            let secs = if f.genie { 0.45 } else { 0.28 };
            let t = f.start.elapsed().as_secs_f32() / secs;
            if t < 1.0 {
                f.draw(self, t);
                return true;
            }
            if !f.out {
                return false;
            }
            if !f.restored {
                f.draw(self, 1.0);
                transitions(f.hwnd, false);
                shell::focus(f.hwnd);
                f.restored = true;
            }
            // El último cuadro espera a que la ventana real se haya pintado debajo.
            f.start.elapsed().as_secs_f32() < secs + 0.2
        });
        self.flights = flights;
        !self.flights.is_empty()
    }
}
