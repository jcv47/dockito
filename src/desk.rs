//! Los iconos del escritorio.
use windows::{
    Win32::{Foundation::*, System::{Com::*, Variant::VARIANT}, UI::{Shell::*, WindowsAndMessaging::*}},
    core::*,
};

pub fn view() -> Result<IFolderView2> {
    unsafe {
        let all: IShellWindows = CoCreateInstance(&ShellWindows, None, CLSCTX_ALL)?;
        let mut h = 0;
        let d = all.FindWindowSW(&VARIANT::from(0i32), &VARIANT::default(), SWC_DESKTOP, &mut h, SWFO_NEEDDISPATCH)?;
        let browser: IShellBrowser = d.cast::<IServiceProvider>()?.QueryService(&SID_STopLevelBrowser)?;
        browser.QueryActiveShellView()?.cast()
    }
}

pub fn area() -> RECT {
    let mut r = RECT::default();
    let _ = unsafe { SystemParametersInfoW(SPI_GETWORKAREA, 0, Some(&raw mut r as *mut _), Default::default()) };
    r
}

/// Nombre y posición de cada icono.
pub fn read(v: &IFolderView2) -> Result<Vec<(String, POINT)>> {
    unsafe {
        let mut out = vec![];
        for i in 0..v.ItemCount(SVGIO_ALLVIEW)? {
            let id = v.Item(i)?;
            let at = v.GetItemPosition(id);
            let name = SHGetNameFromIDList(id, SIGDN_DESKTOPABSOLUTEPARSING);
            CoTaskMemFree(Some(id as *const _));
            let name = name?;
            out.push((name.to_string().unwrap_or_default(), at?));
            CoTaskMemFree(Some(name.0 as *const _));
        }
        Ok(out)
    }
}
