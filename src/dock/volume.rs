//! El volumen, el brillo y Bloq Mayús al cambiarlos: una píldora de cristal en vez del cuadro de Windows.

use super::{liquid::{AIR, Liquid}, settings::*, top::Pane, *};
use crate::quick::{Cmd, Quick};
use std::sync::Mutex;

const W: f32 = 268.0;
const H: f32 = 52.0;
/// Lo que cambia cada pulsación, como en Windows.
const STEP: f32 = 0.02;

/// Qué cuenta la píldora: el volumen, el brillo de 0 a 1, o si Bloq Mayús quedó puesto.
#[derive(Clone, Copy, PartialEq)]
enum Face {
    Sound,
    Light(f32),
    Caps(bool),
}

pub struct Volume {
    pane: Pane,
    liquid: Liquid,
    texts: Texts,
    at: POINT,
    face: Face,
    quick: Option<Quick>,
    /// Lo pulsado antes de saber cuánto volumen había.
    owed: Vec<i32>,
    until: Instant,
}

impl App {
    /// La píldora a la vista un momento más, con eso.
    fn pill(&mut self, face: Face) -> Option<&mut Volume> {
        if self.volume.is_none() {
            let (scr, d) = (Self::screen(), self.dpi);
            let size = SIZE { cx: ((W + 2.0 * AIR) * d) as i32, cy: ((H + 2.0 * AIR) * d) as i32 };
            let below = if self.cfg.edge == Edge::Bottom { self.thick() + self.margin() } else { 0.0 };
            let at = POINT { x: (scr.left + scr.right - size.cx) / 2, y: scr.bottom - (below + 24.0 * d) as i32 - size.cy + (AIR * d) as i32 };
            let liquid = self.behind(at, size);
            let pane = Pane::new(w!("DockitoVolumen"), size.cx as f32, size.cy as f32)?;
            // Los clics llegan a lo que hay debajo.
            unsafe { SetWindowLongPtrW(pane.hwnd, GWL_EXSTYLE, GetWindowLongPtrW(pane.hwnd, GWL_EXSTYLE) | WS_EX_TRANSPARENT.0 as isize) };
            self.volume = Some(Volume { quick: None, face, pane, liquid, texts: Texts::new(), at, owed: vec![], until: Instant::now() });
        }
        let v = self.volume.as_mut()?;
        (v.face, v.pane.dirty, v.until) = (face, true, Instant::now() + Duration::from_millis(1600));
        Some(v)
    }

    /// `by`: 1 sube, -1 baja, 0 silencia, y de 100 a 200 lo pone entre 0 y 100 %.
    pub fn volume_key(&mut self, by: i32) {
        let Some(v) = self.pill(Face::Sound) else { return };
        v.quick.get_or_insert_with(|| Quick::new(v.pane.hwnd, WM_QUICK, None, false));
        v.owed.push(by);
        self.volume_news();
    }

    /// Se soltó Bloq Mayús: Windows ya sabe cómo quedó.
    pub fn caps_key(&mut self) {
        if shell::dir().join("brillo.txt").exists() { self.pill(Face::Light(0.7)); return hush(); }
        self.pill(Face::Caps(unsafe { GetKeyState(VK_CAPITAL.0 as i32) } & 1 != 0));
    }

    /// Cambió el brillo de la pantalla, en porcentaje. Windows lo cuenta también al empezar y al
    /// enchufar el cargador: eso no lo pidió nadie.
    pub fn light_news(&mut self, now: u32) {
        let mut power = Default::default();
        let _ = unsafe { windows::Win32::System::Power::GetSystemPowerStatus(&mut power) };
        let now = (power.ACLineStatus, now);
        let before = self.lit.replace(now);
        let mut pid = 0;
        unsafe { GetWindowThreadProcessId(GetForegroundWindow(), Some(&mut pid)) };
        // Con la barra de Dockito ya se ve ahí mismo.
        if before.is_none_or(|b| b.0 != now.0 || b == now) || !self.cfg.hints || self.fullscreen || self.game.is_some() || pid == std::process::id() {
            return;
        }
        self.pill(Face::Light(now.1.min(100) as f32 / 100.0));
        hush();
    }

    /// Ya se sabe el volumen, o cambió: se aplica lo pulsado.
    pub fn volume_news(&mut self) {
        let Some(v) = &mut self.volume else { return };
        v.pane.dirty = true;
        let Some(q) = v.quick.as_ref().filter(|q| q.state().volume.is_some()) else { return };
        for by in std::mem::take(&mut v.owed) {
            let Some((now, quiet)) = q.state().volume else { return };
            q.send(match by {
                0 => Cmd::Mute(!quiet),
                100.. => Cmd::Volume((by - 100) as f32 / 100.0),
                _ => Cmd::Volume((now + by as f32 * STEP).clamp(0.0, 1.0)),
            });
        }
    }

    pub fn step_volume(&mut self, dt: f32) -> bool {
        let Some(v) = &mut self.volume else { return false };
        let go = Instant::now() >= v.until;
        v.pane.alpha = (v.pane.alpha + if go { -dt / 0.25 } else { dt / 0.08 }).clamp(0.0, 1.0);
        if go && v.pane.alpha == 0.0 {
            self.volume = None;
            return false;
        }
        if go && !v.pane.dirty {
            v.pane.show(v.at, v.pane.size.cy);
        }
        // Quieta, espera al siguiente segundo sin gastar.
        go
    }

    pub fn draw_volume(&mut self) {
        let Some(mut v) = self.volume.take_if(|v| v.pane.dirty) else { return };
        let d = self.dpi;
        v.pane.alpha = 1.0;
        let sound = v.quick.as_ref().and_then(|q| q.state().volume);
        let card = Rect { x: (AIR * d).round(), y: (AIR * d).round(), w: (W * d).round(), h: (H * d).round() };
        let lens = Lens { radius: H * d / 2.0, ..self.crystal() };
        let (blur, at, liquid) = (self.cfg.glass[0] * d, v.at, &mut v.liquid);
        let (glyph, much) = match (v.face, sound) {
            (Face::Sound, Some((much, quiet))) => (super::top::loud(much, quiet), Ok((much, !quiet))),
            (Face::Light(much), _) => ("\u{e706}", Ok((much, true))),
            (Face::Caps(on), _) => ("", Err(on)),
            // Hasta saberlo, nada: dura un instante.
            _ => {
                v.pane.dirty = false;
                self.volume = Some(v);
                return;
            }
        };
        v.pane.paint(&self.cfg, d, &mut v.texts, ink(self.background()), at, i32::MAX, |ui| {
            liquid.draw(&mut ui.c, at, vec![card], blur, lens);
            let cy = AIR + H / 2.0;
            let (much, full) = match much {
                Ok(m) => m,
                Err(on) => {
                    ui.fill(AIR + 17.0, cy - 11.0, 22.0, 22.0, 6.0, if on { accent() } else { ui.fg }, if on { 1.0 } else { 0.16 });
                    ui.text(if on { "A" } else { "a" }, AIR + 28.0, cy, 0.5, 14.0, 600, if on { 0xffffff } else { ui.fg });
                    return ui.text(if on { tr("Mayúsculas activadas", "Caps Lock on") } else { tr("Mayúsculas desactivadas", "Caps Lock off") }, AIR + 54.0, cy, 0.0, 14.0, 600, ui.fg);
                }
            };
            ui.text(glyph, AIR + 28.0, cy, 0.5, 18.0, 400, ui.fg);
            let (x, w) = (AIR + 50.0, W - 104.0);
            ui.fill(x, cy - 3.0, w, 6.0, 3.0, ui.fg, 0.2);
            if full && much > 0.0 {
                ui.fill(x, cy - 3.0, (w * much).max(6.0), 6.0, 3.0, ui.fg, 0.95);
            }
            ui.text(&format!("{:.0}", much * 100.0), AIR + W - 28.0, cy, 0.5, 13.0, 600, ui.fg);
        });
        self.volume = Some(v);
    }
}

/// Esconde el cuadro de brillo de Windows mientras se cambia y un poco después. Es el mismo que él usa para
/// el volumen; las otras ventanas de esa clase (Alt + Tab, la Vista de tareas) son mucho más grandes.
fn hush() {
    // Hasta cuándo buscarlo.
    static UNTIL: Mutex<Option<Instant>> = Mutex::new(None);
    if UNTIL.lock().unwrap().replace(Instant::now() + Duration::from_secs(3)).is_some() {
        return;
    }
    std::thread::spawn(|| {
        // Solo las del Explorador: hay instaladores con ventanas de esa misma clase.
        let owner = |h| {
            let mut pid = 0;
            unsafe { GetWindowThreadProcessId(h, Some(&mut pid)) };
            pid
        };
        let shell = owner(unsafe { GetShellWindow() });
        loop {
            unsafe {
                // El de Windows 11 no sale en `EnumWindows`: hay que buscarlo por su clase.
                for class in [w!("XamlExplorerHostIslandWindow"), w!("NativeHWNDHost")] {
                    let mut last = None;
                    while let Ok(h) = FindWindowExW(None, last, class, None) {
                        let mut r = RECT::default();
                        let small = GetWindowRect(h, &mut r).is_ok() && r.right - r.left < GetSystemMetrics(SM_CXSCREEN) / 3 && r.bottom - r.top < GetSystemMetrics(SM_CYSCREEN) / 3;
                        if small && owner(h) == shell && IsWindowVisible(h).as_bool() {
                            let _ = ShowWindowAsync(h, SW_HIDE);
                        }
                        last = Some(h);
                    }
                }
            }
            std::thread::sleep(Duration::from_millis(20));
            let mut until = UNTIL.lock().unwrap();
            if until.is_none_or(|t| Instant::now() > t) {
                *until = None;
                return;
            }
        }
    });
}
