//! Vidrio esmerilado detrás de la barra. `SetWindowCompositionAttribute` lo
//! dibuja siempre en un rectángulo aunque la ventana esté recortada, así que
//! se usa la API de composición, que lo recorta con las esquinas redondeadas.

use crate::{dock::create_window, draw::Rect, shell};
use std::cell::OnceCell;
use windows::{
    System::DispatcherQueueController,
    UI::Composition::{CompositionRoundedRectangleGeometry, Compositor, Desktop::DesktopWindowTarget},
    Win32::{
        Foundation::*,
        System::WinRT::{Composition::ICompositorDesktopInterop, *},
        UI::WindowsAndMessaging::*,
    },
    core::*,
};
use windows_numerics::Vector2;

pub struct Glass {
    pub hwnd: HWND,
    shape: CompositionRoundedRectangleGeometry,
    // Es dueño de lo que se ve: soltarlo lo borra.
    _target: DesktopWindowTarget,
}

// La composición exige una cola en el hilo, y solo puede haber una.
thread_local!(static DISPATCHER: OnceCell<Option<DispatcherQueueController>> = const { OnceCell::new() });

impl Glass {
    pub fn new() -> Result<Self> {
        DISPATCHER.with(|d| {
            d.get_or_init(|| unsafe {
                // Se carga a mano: solo hace falta con el vidrio encendido.
                type Create = unsafe extern "system" fn(DispatcherQueueOptions, *mut *mut std::ffi::c_void) -> HRESULT;
                let f = shell::function(w!("coremessaging.dll"), s!("CreateDispatcherQueueController"))?;
                let options = DispatcherQueueOptions {
                    dwSize: size_of::<DispatcherQueueOptions>() as u32,
                    threadType: DQTYPE_THREAD_CURRENT,
                    apartmentType: DQTAT_COM_NONE,
                };
                let mut out = std::ptr::null_mut();
                std::mem::transmute::<unsafe extern "system" fn() -> isize, Create>(f)(options, &mut out).ok().ok()?;
                (!out.is_null()).then(|| DispatcherQueueController::from_raw(out))
            });
        });
        let hwnd = create_window(w!("DockitoGlass"), WS_EX_NOREDIRECTIONBITMAP)?;
        Self::fill(hwnd).inspect_err(|_| {
            let _ = unsafe { DestroyWindow(hwnd) };
        })
    }

    fn fill(hwnd: HWND) -> Result<Self> {
        shell::allow_backdrop(hwnd)?;
        let full = Vector2 { X: 1.0, Y: 1.0 };
        let c = Compositor::new()?;
        let target = unsafe { c.cast::<ICompositorDesktopInterop>()?.CreateDesktopWindowTarget(hwnd, false)? };
        let glass = c.CreateSpriteVisual()?;
        glass.SetRelativeSizeAdjustment(full)?;
        glass.SetBrush(&c.CreateHostBackdropBrush()?)?;
        let shape = c.CreateRoundedRectangleGeometry()?;
        let root = c.CreateContainerVisual()?;
        root.SetRelativeSizeAdjustment(full)?;
        root.SetClip(&c.CreateGeometricClipWithGeometry(&shape)?)?;
        root.Children()?.InsertAtTop(&glass)?;
        target.SetRoot(&root)?;
        Ok(Self { hwnd, shape, _target: target })
    }

    pub fn fade(&self, alpha: f32) {
        let _ = self._target.Root().and_then(|r| r.SetOpacity(alpha));
    }

    /// `bar` en píxeles de pantalla; queda justo debajo de `above`.
    pub fn place(&self, above: HWND, bar: Rect, radius: f32) {
        let (x, y, w, h) = (bar.x.round(), bar.y.round(), bar.w.round(), bar.h.round());
        let r = radius.min(w / 2.0).min(h / 2.0);
        let _ = self.shape.SetSize(Vector2 { X: w, Y: h });
        let _ = self.shape.SetCornerRadius(Vector2 { X: r, Y: r });
        let _ = unsafe { SetWindowPos(self.hwnd, Some(above), x as i32, y as i32, w as i32, h as i32, SWP_NOACTIVATE | SWP_SHOWWINDOW) };
    }
}

impl Drop for Glass {
    fn drop(&mut self) {
        let _ = unsafe { DestroyWindow(self.hwnd) };
    }
}
