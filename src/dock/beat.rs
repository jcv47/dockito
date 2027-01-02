//! El dock y el notch laten con la música: un borde de luz del color de la carátula que sube con cada golpe.
//! Sin oír nada: son los medidores de Windows de lo que suena por cada salida (como el brillo al hablar en una
//! llamada). El borde del dock se dibuja una vez en su propia ventana, y a cada cuadro solo cambia cuánto se ve.
//! Solo mientras suena música, y nunca en los juegos.

use super::*;
use crate::isle::Pulse;
use std::sync::atomic::{AtomicU8, Ordering::Relaxed};
use windows::Win32::Media::Audio::Endpoints::IAudioMeterInformation;

/// Lo que sobra alrededor del dock para el brillo.
const SPREAD: f32 = 16.0;

/// Sin oír nada tanto rato con música puesta, se vuelven a buscar las salidas: se cambió de audífonos, o una se fue.
const DEAF: Duration = Duration::from_millis(1500);

/// Por qué no late, para decirlo en los ajustes: 1, ninguna app dice que suene música; 2, suena pero ninguna salida
/// de Windows lo marca (por ejemplo, una app que toma los audífonos solo para ella); 0, nada de eso.
static WHY: AtomicU8 = AtomicU8::new(0);

pub fn why() -> u8 {
    WHY.load(Relaxed)
}

pub struct Beat {
    /// ponytail: cuenta lo que suene por cualquier salida, también una llamada en otra. Medir solo la app de la
    /// música pediría seguirle la sesión a cada una.
    meters: Vec<IAudioMeterInformation>,
    /// La última vez que se oyó algo.
    heard: Instant,
    ring: HWND,
    /// El dibujo del borde y para qué dock y color se hizo.
    canvas: Option<(HDC, HBITMAP, POINT, SIZE)>,
    drawn: Option<(Rect, u32)>,
    pulse: Pulse,
    /// El color de la carátula. Se guarda aquí: mientras la barra se dibuja no se puede preguntar por la canción.
    rgb: u32,
    last: Instant,
}

impl Beat {
    fn new() -> Option<Self> {
        let ring = create_window(w!("DockitoLatido"), WS_EX_LAYERED | WS_EX_TRANSPARENT).ok()?;
        unsafe { SetTimer(Some(ring), 1, 33, None) };
        Some(Self { meters: shell::outputs(), heard: Instant::now(), ring, canvas: None, drawn: None, pulse: Pulse::default(), rgb: 0, last: Instant::now() })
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
            c.rrect(Rect { x: g - d, y: g - d, w: plate.w + 2.0 * d, h: plate.h + 2.0 * d }, radius + d, rgb, 0.7 * k * k, 2.0 * dpi);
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
        let dock = self.hwnd;
        let deaf = self.beat.as_mut().is_some_and(|b| {
            // Justo encima del dock: si él sube, el borde de luz quedaría tapado.
            let above = unsafe { GetWindow(dock, GW_HWNDPREV) }.unwrap_or(HWND_TOPMOST);
            if above != b.ring {
                let _ = unsafe { SetWindowPos(b.ring, Some(above), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE) };
            }
            let deaf = b.heard.elapsed() > DEAF;
            if deaf {
                b.meters = shell::outputs();
            }
            deaf
        });
        let why = if !self.cfg.beat { 0 } else if !playing { 1 } else { 2 * deaf as u8 };
        if WHY.swap(why, Relaxed) != why {
            self.settings.iter_mut().for_each(|s| s.dirty = true);
        }
    }

    /// Cada cuadro mientras late: lo que suena ahora decide cuánto brilla.
    pub fn beat_step(&mut self) {
        let Some(b) = &mut self.beat else { return };
        let dt = b.last.elapsed().as_secs_f32().min(0.1);
        b.last = Instant::now();
        let was = b.pulse.glow;
        let peak = b.meters.iter().filter_map(|m| unsafe { m.GetPeakValue() }.ok()).fold(0.0, f32::max);
        if peak > 0.0 {
            b.heard = Instant::now();
        }
        b.pulse.step(peak, dt);
        let rgb = self.media().and_then(|m| m.song()).and_then(|s| s.art.as_ref().map(|a| a.tint)).unwrap_or(self.cfg.accent);
        let Some(b) = &mut self.beat else { return };
        b.rgb = rgb;
        let (plate, radius) = self.plate;
        let seen = if self.cfg.base || self.fullscreen { 0.0 } else { 1.0 - self.hide };
        if plate.w > 0.0 && seen > 0.0 {
            b.draw(plate, radius, rgb, self.dpi);
        }
        if let Some((dc, _, at, size)) = b.canvas {
            update_layered(b.ring, at, size, dc, b.pulse.glow * seen);
            let _ = unsafe { ShowWindow(b.ring, SW_SHOWNOACTIVATE) };
        }
        // Solo el notch: la barra de lado a lado no cambia.
        if (b.pulse.glow - was).abs() > 0.01 {
            self.touch_island();
        }
    }

    /// Lo que late el notch: cuánto y de qué color, o nada.
    pub fn beat_look(&self) -> (f32, u32) {
        self.beat.as_ref().map_or((0.0, 0), |b| (b.pulse.glow, b.rgb))
    }
}
