//! El dock y el notch laten con la música: un borde de luz del color de la carátula que sube con cada golpe.
//! Sin oír nada: es el medidor de Windows de lo que suena por los altavoces (como el brillo al hablar en una
//! llamada). El borde del dock se dibuja una vez en su propia ventana, y a cada cuadro solo cambia cuánto se ve.
//! Solo mientras suena música, y nunca en los juegos.

use super::*;

/// Lo que sobra alrededor del dock para el brillo.
const SPREAD: f32 = 16.0;

pub struct Beat {
    meter: shell::Mic,
    ring: HWND,
    /// El dibujo del borde y para qué dock y color se hizo.
    canvas: Option<(HDC, HBITMAP, POINT, SIZE)>,
    drawn: Option<(Rect, u32)>,
    /// Cuánto brilla ahora (0 a 1), y el promedio del sonido con el que se compara cada golpe.
    pub glow: f32,
    /// El color de la carátula. Se guarda aquí: mientras la barra se dibuja no se puede preguntar por la canción.
    rgb: u32,
    avg: f32,
    last: Instant,
}

impl Beat {
    fn new() -> Option<Self> {
        let meter = shell::Mic::speakers()?;
        let ring = create_window(w!("DockitoLatido"), WS_EX_LAYERED | WS_EX_TRANSPARENT).ok()?;
        unsafe { SetTimer(Some(ring), 1, 33, None) };
        Some(Self { meter, ring, canvas: None, drawn: None, glow: 0.0, rgb: 0, avg: 0.0, last: Instant::now() })
    }

    /// El borde de luz alrededor de `plate` (en la pantalla), con su redondeo.
    fn draw(&mut self, plate: Rect, radius: f32, rgb: u32, dpi: f32) {
        if self.drawn == Some((plate, rgb)) {
            return;
        }
        self.drawn = Some((plate, rgb));
        self.free();
        let g = SPREAD * dpi;
        let size = SIZE { cx: (plate.w + 2.0 * g).ceil() as i32, cy: (plate.h + 2.0 * g).ceil() as i32 };
        let Some((dc, bmp, px)) = shell::dib(size.cx, size.cy) else { return };
        let px = unsafe { std::slice::from_raw_parts_mut(px, (size.cx * size.cy) as usize) };
        px.fill(0);
        let mut c = Canvas { w: size.cx, h: size.cy, px };
        // Se desvanece hacia afuera, y justo en el borde una línea nítida.
        for i in (0..8).rev() {
            let d = (i as f32 + 1.0) * 2.0 * dpi;
            let k = 1.0 - i as f32 / 8.0;
            c.rrect(Rect { x: g - d, y: g - d, w: plate.w + 2.0 * d, h: plate.h + 2.0 * d }, radius + d, rgb, 0.45 * k * k, 2.0 * dpi);
        }
        c.rrect(Rect { x: g, y: g, w: plate.w, h: plate.h }, radius, rgb, 0.9, 1.5 * dpi);
        let at = POINT { x: (plate.x - g).round() as i32, y: (plate.y - g).round() as i32 };
        self.canvas = Some((dc, bmp, at, size));
    }

    fn free(&mut self) {
        if let Some((dc, bmp, ..)) = self.canvas.take() {
            unsafe {
                let _ = DeleteDC(dc);
                let _ = DeleteObject(bmp.into());
            }
        }
    }
}

impl Drop for Beat {
    fn drop(&mut self) {
        self.free();
        let _ = unsafe { DestroyWindow(self.ring) };
    }
}

impl App {
    /// Una vez por segundo: late solo si está encendido y suena música, y se apaga en los juegos.
    pub fn beat_tick(&mut self) {
        let playing = self.media().and_then(|m| m.song()).is_some_and(|s| s.playing);
        let want = self.cfg.beat && playing && !self.fullscreen && self.game.is_none();
        if want && self.beat.is_none() {
            self.beat = Beat::new();
        } else if !want && self.beat.take().is_some() {
            self.touch_island();
        }
    }

    /// Cada cuadro mientras late: lo que suena ahora decide cuánto brilla.
    pub fn beat_step(&mut self) {
        let Some(b) = &mut self.beat else { return };
        let dt = b.last.elapsed().as_secs_f32().min(0.1);
        b.last = Instant::now();
        let was = b.glow;
        (b.glow, b.avg) = crate::isle::pulse(b.glow, b.avg, b.meter.level(), dt);
        let rgb = self.media().and_then(|m| m.song()).and_then(|s| s.art.as_ref().map(|a| a.tint)).unwrap_or(self.cfg.accent);
        let Some(b) = &mut self.beat else { return };
        b.rgb = rgb;
        let (plate, radius) = self.plate;
        let seen = if self.cfg.base || self.fullscreen { 0.0 } else { 1.0 - self.hide };
        if plate.w > 0.0 && seen > 0.0 {
            b.draw(plate, radius, rgb, self.dpi);
        }
        if let Some((dc, _, at, size)) = b.canvas {
            update_layered(b.ring, at, size, dc, b.glow * seen);
            let _ = unsafe { ShowWindow(b.ring, SW_SHOWNOACTIVATE) };
        }
        // Solo el notch: la barra de lado a lado no cambia.
        if (b.glow - was).abs() > 0.01 {
            self.touch_island();
        }
    }

    /// Lo que late el notch: cuánto y de qué color, o nada.
    pub fn beat_look(&self) -> (f32, u32) {
        self.beat.as_ref().map_or((0.0, 0), |b| (b.glow, b.rgb))
    }
}
