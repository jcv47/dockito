//! Gestos con tres dedos en el panel táctil. Vive en su propio hilo: mover el puntero no
//! despierta al dock, solo un gesto completo. Apagado no existe.

/// Lo que cuenta como deslizar o tocar, en partes del ancho del panel, y cuánto dura un toque.
const FAR: f32 = 0.09;
const STILL: f32 = 0.02;
const QUICK: f32 = 0.25;

/// En este orden: arriba, abajo, izquierda, derecha y toque.
pub const TAP: usize = 4;

/// Un dedo apoyado: su número y dónde está.
type Tip = (u32, f32, f32);

#[derive(Default)]
struct Fingers {
    /// Desde cuándo hay tres, cuáles y dónde estaba su centro.
    from: Option<(f32, [u32; 3], (f32, f32))>,
    far: f32,
    done: bool,
}

impl Fingers {
    /// Los dedos apoyados en el segundo `at`. Devuelve el gesto, una sola vez hasta levantarlos todos.
    fn feel(&mut self, tips: &[Tip], at: f32) -> Option<usize> {
        if tips.is_empty() {
            let tap = !self.done && self.far < STILL && self.from.is_some_and(|f| at - f.0 < QUICK);
            *self = Self::default();
            return tap.then_some(TAP);
        }
        // Con cuatro o cinco es otro gesto, el de Windows.
        self.done |= tips.len() > 3;
        if self.done || tips.len() < 3 {
            return None;
        }
        let mut who = [tips[0].0, tips[1].0, tips[2].0];
        who.sort();
        let mid = (tips.iter().map(|t| t.1).sum::<f32>() / 3.0, tips.iter().map(|t| t.2).sum::<f32>() / 3.0);
        // Si cambió alguno de los tres, se empieza a contar de nuevo.
        let start = match self.from {
            Some(f) if f.1 == who => f.2,
            _ => {
                self.from = Some((at, who, mid));
                mid
            }
        };
        let (dx, dy) = (mid.0 - start.0, mid.1 - start.1);
        let (x, y) = (dx.abs(), dy.abs());
        self.far = self.far.max(x.max(y));
        // En diagonal no se sabe qué se quiso.
        if x.max(y) < FAR || x.max(y) < 1.6 * x.min(y) {
            return None;
        }
        self.done = true;
        Some(match (y > x, dy > 0.0, dx > 0.0) {
            (true, false, _) => 0,
            (true, true, _) => 1,
            (_, _, false) => 2,
            _ => 3,
        })
    }
}

#[cfg(windows)]
pub use pad::{Listener, there};

#[cfg(windows)]
mod pad {
    use super::*;
    use std::{collections::HashMap, time::Instant};
    use windows::{
        Win32::{
            Devices::HumanInterfaceDevice::*,
            Foundation::*,
            System::Threading::GetCurrentThreadId,
            UI::{Input::*, WindowsAndMessaging::*},
        },
        core::w,
    };

    /// Panel táctil de precisión, y lo que dice de cada dedo: página y uso del estándar HID.
    const DIGITIZER: u16 = 0x0d;
    const PAD: u16 = 0x05;
    const TIP: u16 = 0x42;
    const ID: u16 = 0x51;
    const COUNT: u16 = 0x54;
    const DESKTOP: u16 = 0x01;
    const X: u16 = 0x30;
    const Y: u16 = 0x31;

    /// Un panel es más ancho que alto, y sus dos ejes no usan la misma escala.
    // ponytail: proporción fija; la real está en las medidas físicas, por si algún panel se siente raro.
    const SHAPE: f32 = 0.62;

    struct Pad {
        /// Lo que Windows sabe de sus informes. En `u64` para que quede alineado.
        about: Vec<u64>,
        /// Dónde va cada dedo en un informe, y hasta dónde llegan sus ejes.
        spots: Vec<(u16, f32, f32)>,
    }

    impl Pad {
        fn new(h: HANDLE) -> Option<Self> {
            let mut n = 0;
            unsafe { GetRawInputDeviceInfoW(Some(h), RIDI_PREPARSEDDATA, None, &mut n) };
            let mut about = vec![0u64; n.div_ceil(8) as usize];
            if n == 0 || unsafe { GetRawInputDeviceInfoW(Some(h), RIDI_PREPARSEDDATA, Some(about.as_mut_ptr() as _), &mut n) } == u32::MAX {
                return None;
            }
            let data = PHIDP_PREPARSED_DATA(about.as_mut_ptr() as _);
            let caps = |page, at, usage| {
                let (mut all, mut n) = (vec![HIDP_VALUE_CAPS::default(); 16], 16);
                let ok = unsafe { HidP_GetSpecificValueCaps(HidP_Input, Some(page), Some(at), Some(usage), all.as_mut_ptr(), &mut n, data) };
                all.truncate(if ok == HIDP_STATUS_SUCCESS { n as usize } else { 0 });
                all
            };
            let end = |at, usage| caps(DESKTOP, at, usage).first().map(|c| c.LogicalMax.max(1) as f32);
            let spots = caps(DIGITIZER, 0, ID).iter().filter_map(|c| Some((c.LinkCollection, end(c.LinkCollection, X)?, end(c.LinkCollection, Y)?))).collect();
            Some(Self { about, spots })
        }
    }

    #[derive(Default)]
    struct Reader {
        pads: HashMap<isize, Option<Pad>>,
        tips: Vec<Tip>,
        /// Algunos paneles cuentan los dedos en varios informes: los que faltan de esta vez.
        left: usize,
        fingers: Fingers,
        buf: Vec<u64>,
    }

    impl Reader {
        fn read(&mut self, input: HRAWINPUT, at: f32) -> Option<usize> {
            let (head, mut n) = (size_of::<RAWINPUTHEADER>(), 0);
            unsafe { GetRawInputData(input, RID_INPUT, None, &mut n, head as u32) };
            self.buf.resize(n.div_ceil(8) as usize, 0);
            if n == 0 || unsafe { GetRawInputData(input, RID_INPUT, Some(self.buf.as_mut_ptr() as _), &mut n, head as u32) } != n {
                return None;
            }
            let all = unsafe { std::slice::from_raw_parts_mut(self.buf.as_mut_ptr() as *mut u8, n as usize) };
            let device = unsafe { (*(all.as_ptr() as *const RAWINPUTHEADER)).hDevice };
            let pad = self.pads.entry(device.0 as isize).or_insert_with(|| Pad::new(device)).as_mut()?;
            let data = PHIDP_PREPARSED_DATA(pad.about.as_mut_ptr() as _);
            let (one, body) = (u32::from_ne_bytes(all.get(head..head + 4)?.try_into().ok()?) as usize, all.get_mut(head + 8..)?);
            let mut said = None;
            for report in body.chunks_exact_mut(one.max(1)) {
                let value = |page, at, usage, report: &[u8]| {
                    let mut v = 0;
                    (unsafe { HidP_GetUsageValue(HidP_Input, page, Some(at), usage, &mut v, data, report) } == HIDP_STATUS_SUCCESS).then_some(v)
                };
                match value(DIGITIZER, 0, COUNT, report) {
                    Some(n) if n > 0 => (self.left, self.tips) = (n as usize, vec![]),
                    _ => {}
                }
                for (at, w, h) in pad.spots.iter().take(self.left) {
                    let (mut on, mut n) = ([0u16; 16], 16);
                    let ok = unsafe { HidP_GetUsages(HidP_Input, DIGITIZER, Some(*at), on.as_mut_ptr(), &mut n, data, report) } == HIDP_STATUS_SUCCESS;
                    if ok && on[..n as usize].contains(&TIP) && let (Some(id), Some(x), Some(y)) = (value(DIGITIZER, *at, ID, report), value(DESKTOP, *at, X, report), value(DESKTOP, *at, Y, report)) {
                        self.tips.push((id, x as f32 / w, y as f32 / h * SHAPE));
                    }
                }
                if self.left > 0 {
                    self.left = self.left.saturating_sub(pad.spots.len());
                    if self.left == 0 {
                        said = self.fingers.feel(&self.tips, at).or(said);
                    }
                }
            }
            said
        }
    }

    /// Avisa a la ventana `tell` con `msg` y el número del gesto. Se apaga al soltarlo.
    pub struct Listener(u32);

    impl Listener {
        pub fn new(tell: HWND, msg: u32) -> Option<Self> {
            let (tell, (say, hear)) = (tell.0 as isize, std::sync::mpsc::channel());
            std::thread::spawn(move || unsafe {
                let ready = CreateWindowExW(WINDOW_EX_STYLE(0), w!("STATIC"), None, WINDOW_STYLE(0), 0, 0, 0, 0, Some(HWND_MESSAGE), None, None, None).and_then(|h| {
                    RegisterRawInputDevices(&[RAWINPUTDEVICE { usUsagePage: DIGITIZER, usUsage: PAD, dwFlags: RIDEV_INPUTSINK, hwndTarget: h }], size_of::<RAWINPUTDEVICE>() as u32).map(|_| h)
                });
                let _ = say.send(ready.is_ok().then(|| GetCurrentThreadId()));
                let Ok(h) = ready else { return };
                let (mut reader, born, mut m) = (Reader::default(), Instant::now(), MSG::default());
                while GetMessageW(&mut m, None, 0, 0).as_bool() {
                    if m.message == WM_INPUT && let Some(i) = reader.read(HRAWINPUT(m.lParam.0 as _), born.elapsed().as_secs_f32()) {
                        let _ = PostMessageW(Some(HWND(tell as _)), msg, WPARAM(i), LPARAM(0));
                    }
                    DispatchMessageW(&m);
                }
                let _ = RegisterRawInputDevices(&[RAWINPUTDEVICE { usUsagePage: DIGITIZER, usUsage: PAD, dwFlags: RIDEV_REMOVE, hwndTarget: HWND::default() }], size_of::<RAWINPUTDEVICE>() as u32);
                let _ = DestroyWindow(h);
            });
            hear.recv().ok()?.map(Self)
        }
    }

    impl Drop for Listener {
        fn drop(&mut self) {
            let _ = unsafe { PostThreadMessageW(self.0, WM_QUIT, WPARAM(0), LPARAM(0)) };
        }
    }

    /// Si este PC tiene un panel táctil de los que cuentan los dedos.
    pub fn there() -> bool {
        let (one, mut n) = (size_of::<RAWINPUTDEVICELIST>() as u32, 0);
        unsafe { GetRawInputDeviceList(None, &mut n, one) };
        let mut all = vec![RAWINPUTDEVICELIST::default(); n as usize];
        let n = unsafe { GetRawInputDeviceList(Some(all.as_mut_ptr()), &mut n, one) };
        all.iter().take(if n == u32::MAX { 0 } else { n as usize }).filter(|d| d.dwType == RIM_TYPEHID).any(|d| {
            let mut about = RID_DEVICE_INFO { cbSize: size_of::<RID_DEVICE_INFO>() as u32, ..Default::default() };
            let mut n = about.cbSize;
            let ok = unsafe { GetRawInputDeviceInfoW(Some(d.hDevice), RIDI_DEVICEINFO, Some(&mut about as *mut _ as _), &mut n) } != u32::MAX;
            ok && unsafe { (about.Anonymous.hid.usUsagePage, about.Anonymous.hid.usUsage) } == (DIGITIZER, PAD)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Tres dedos que van de un sitio a otro en `secs`, y se levantan.
    fn slide(count: u32, by: (f32, f32), secs: f32) -> Vec<usize> {
        let mut f = Fingers::default();
        let mut said = vec![];
        for i in 0..=20 {
            let t = i as f32 / 20.0;
            // Los dedos llegan uno por uno.
            let tips: Vec<Tip> = (0..count.min(i + 1)).map(|n| (n, 0.3 + 0.1 * n as f32 + by.0 * t, 0.3 + by.1 * t)).collect();
            said.extend(f.feel(&tips, t * secs));
        }
        said.extend(f.feel(&[], secs));
        said
    }

    #[test]
    fn three_fingers() {
        assert_eq!(slide(3, (0.0, -0.3), 0.3), [0]);
        assert_eq!(slide(3, (0.02, 0.3), 0.3), [1]);
        assert_eq!(slide(3, (-0.3, 0.05), 0.3), [2]);
        assert_eq!(slide(3, (0.3, 0.0), 0.3), [3]);
        assert_eq!(slide(3, (0.004, 0.0), 0.15), [TAP]);
        // Dejarlos apoyados, ir en diagonal, o usar dos o cuatro no es nada.
        assert!(slide(3, (0.0, 0.0), 2.0).is_empty());
        assert!(slide(3, (0.3, 0.3), 0.3).is_empty());
        assert!(slide(2, (0.0, -0.3), 0.3).is_empty());
        assert!(slide(4, (0.0, -0.3), 0.3).is_empty());
    }
}
