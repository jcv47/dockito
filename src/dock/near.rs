//! Los iconos junto al reloj: la ventanita de Windows donde viven, debajo del botón de la barra superior. Son los de
//! verdad, así que el clic y el clic derecho abren lo que cada app tenga, como el menú de Steam o el de OneDrive.
//!
//! Windows no ofrece una forma pública de leerlos ni de pulsarlos. Aquí solo se le pide que abra su ventanita, y se
//! cambia de sitio. Si algún día cambia por dentro y no abre, Dockito lo dice y no pasa nada más.

use super::*;
use windows::Win32::{System::Com::*, UI::Accessibility::*};

/// La de Windows 11 y la de Windows 10.
const FLYOUTS: [PCWSTR; 2] = [w!("TopLevelWindowForOverflowXamlIsland"), w!("NotifyIconOverflowWindow")];

fn flyout() -> Option<HWND> {
    FLYOUTS.iter().filter_map(|c| unsafe { FindWindowW(*c, None) }.ok()).find(|h| unsafe { IsWindowVisible(*h) }.as_bool() && !toast::cloaked(*h))
}

/// Pulsa la flechita de la barra de Windows, que responde aunque esté escondida.
fn press_arrow() -> Result<()> {
    unsafe {
        let bar = FindWindowW(w!("Shell_TrayWnd"), None)?;
        // En Windows 10 es un botón de los de siempre.
        if let Ok(b) = FindWindowExW(Some(bar), None, w!("TrayNotifyWnd"), None).and_then(|t| FindWindowExW(Some(t), None, w!("Button"), None))
            && IsWindowVisible(b).as_bool()
        {
            return PostMessageW(Some(b), BM_CLICK, WPARAM(0), LPARAM(0));
        }
        let auto: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER)?;
        let all = auto.ElementFromHandle(bar)?.FindAll(TreeScope_Descendants, &auto.CreateTrueCondition()?)?;
        for i in 0..all.Length()? {
            let e = all.GetElement(i)?;
            // Los iconos de las apps son de la misma clase, pero con otro nombre interno.
            if e.CurrentClassName()? == "SystemTray.NormalButton" && e.CurrentAutomationId()? == "SystemTrayIcon" {
                return e.GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId)?.Invoke();
            }
        }
        Err(Error::empty())
    }
}

/// Espera a que salga.
fn wait(ms: u64) -> Option<HWND> {
    (0..ms / 15).find_map(|_| {
        std::thread::sleep(Duration::from_millis(15));
        flyout()
    })
}

impl App {
    /// La abre ahí, o la cierra si ya estaba. `from`: el punto donde se hizo clic.
    pub fn clock_icons(&mut self, from: POINT) {
        if flyout().is_some() {
            return shell::keys(&[VK_ESCAPE]);
        }
        let (me, scr, d) = (self.hwnd.0 as isize, Self::screen(), self.dpi);
        std::thread::spawn(move || {
            let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
            let open = press_arrow().ok().and_then(|_| wait(700)).or_else(|| {
                // El atajo de siempre: Windows + B lleva a la flechita, e Intro la pulsa.
                shell::keys(&[VK_LWIN, VK_B]);
                std::thread::sleep(Duration::from_millis(120));
                shell::keys(&[VK_RETURN]);
                wait(700)
            });
            let Some(h) = open else {
                shell::toast(HWND(me as *mut _), WM_NEWS, tr("No hay iconos escondidos", "There are no hidden icons"), tr("Ninguna app tiene uno junto al reloj, o Windows no quiso abrirlos.", "No app has one next to the clock, or Windows would not open them."));
                return;
            };
            // Windows la acomoda un par de veces mientras aparece.
            let gap = (8.0 * d) as i32;
            for _ in 0..25 {
                let mut r = RECT::default();
                unsafe {
                    if GetWindowRect(h, &mut r).is_err() || !IsWindowVisible(h).as_bool() {
                        return;
                    }
                    let (w, tall) = (r.right - r.left, r.bottom - r.top);
                    let x = (from.x - w / 2).min(scr.right - w - gap).max(scr.left + gap);
                    // Debajo del botón; si se pidió desde el dock, encima.
                    let y = if from.y < (scr.top + scr.bottom) / 2 { from.y.max(scr.top) + gap } else { from.y - tall - gap };
                    if (r.left, r.top) != (x, y) {
                        let _ = SetWindowPos(h, None, x, y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
                    }
                }
                std::thread::sleep(Duration::from_millis(16));
            }
        });
    }
}
