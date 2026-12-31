//! El clic derecho del escritorio, con el cristal de los demás menús. Un gancho se queda con ese clic
//! solo si cae en el escritorio, y lo elegido se le pide a la ventana de Windows que tiene los iconos.
//! Si algo no se puede leer, el clic se repite y sale el menú de siempre; con Mayús, también.

use super::{desktop::host, *};
use std::sync::atomic::{AtomicI64, AtomicIsize, Ordering::Relaxed};
use windows::Win32::{
    Foundation::PROPERTYKEY,
    System::{Threading::{GetCurrentThread, GetCurrentThreadId, SetThreadPriority, THREAD_PRIORITY_TIME_CRITICAL}, Variant::VARIANT},
    UI::{Accessibility::AccessibleObjectFromPoint, WindowsAndMessaging::STATE_SYSTEM_SELECTED, Shell::Common::ITEMIDLIST},
};

pub const DESK: usize = 16;
/// Moverse más que esto con el botón pulsado es arrastrar.
const SLACK: i32 = 4;
const NONE: i64 = i64::MIN;
/// Las entradas propias; las de Windows van de 1 a `OWN`.
const OWN: u32 = 0x7000;

static DOCK: AtomicIsize = AtomicIsize::new(0);
/// Dónde se pulsó, mientras no se suelte; y dónde fue el último clic.
static DOWN: AtomicI64 = AtomicI64::new(NONE);
static LAST: AtomicI64 = AtomicI64::new(0);

fn pack(p: POINT) -> i64 {
    (p.x as i64) << 32 | p.y as u32 as i64
}

fn unpack(v: i64) -> POINT {
    POINT { x: (v >> 32) as i32, y: v as i32 }
}

/// Mirar cada clic solo hace falta cuando el escritorio se puede ver: así ni un juego ni una ventana
/// maximizada pasan por aquí. ponytail: si Windows quita el gancho por lento, vuelve su menú hasta la
/// próxima vez que se ponga.
#[derive(Default)]
pub struct Clicks(Option<u32>);

impl Clicks {
    pub fn set(&mut self, dock: HWND, on: bool) {
        if on == self.0.is_some() {
            return;
        }
        if let Some(id) = self.0.take() {
            let _ = unsafe { PostThreadMessageW(id, WM_QUIT, WPARAM(0), LPARAM(0)) };
            return;
        }
        DOCK.store(dock.0 as isize, Relaxed);
        DOWN.store(NONE, Relaxed);
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || unsafe {
            let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_TIME_CRITICAL);
            let hook = SetWindowsHookExW(WH_MOUSE_LL, Some(clicked), None, 0);
            let _ = tx.send(hook.is_ok().then(|| GetCurrentThreadId()));
            let Ok(hook) = hook else { return };
            let mut msg = MSG::default();
            while GetMessageW(&mut msg, None, 0, 0).as_bool() {}
            let _ = UnhookWindowsHookEx(hook);
        });
        self.0 = rx.recv().ok().flatten();
    }
}

unsafe extern "system" fn clicked(code: i32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        let m = &*(lp.0 as *const MSLLHOOKSTRUCT);
        if code >= 0 && m.dwExtraInfo != shell::OURS && !hands::AWAY.load(Relaxed) {
            let from = DOWN.load(Relaxed);
            match wp.0 as u32 {
                WM_RBUTTONDOWN if GetAsyncKeyState(VK_SHIFT.0 as i32) >= 0 && on_desk(m.pt) => {
                    DOWN.store(pack(m.pt), Relaxed);
                    return LRESULT(1);
                }
                // Arrastrar con el derecho es cosa de Windows: se le devuelve el botón.
                WM_MOUSEMOVE if from != NONE => {
                    let p = unpack(from);
                    if (m.pt.x - p.x).abs().max((m.pt.y - p.y).abs()) > SLACK {
                        DOWN.store(NONE, Relaxed);
                        press(&[true]);
                    }
                }
                WM_RBUTTONUP if from != NONE => {
                    DOWN.store(NONE, Relaxed);
                    LAST.store(from, Relaxed);
                    let _ = PostMessageW(Some(HWND(DOCK.load(Relaxed) as *mut _)), WM_HOTKEY, WPARAM(DESK), LPARAM(0));
                    return LRESULT(1);
                }
                _ => {}
            }
        }
        CallNextHookEx(None, code, wp, lp)
    }
}

/// El botón derecho donde está el mouse: `true` lo pulsa.
fn press(steps: &[bool]) {
    let swapped = unsafe { GetSystemMetrics(SM_SWAPBUTTON) } != 0;
    let list: Vec<_> = steps.iter().map(|down| {
        let flags = match (*down, swapped) { (true, false) => MOUSEEVENTF_RIGHTDOWN, (false, false) => MOUSEEVENTF_RIGHTUP, (true, true) => MOUSEEVENTF_LEFTDOWN, _ => MOUSEEVENTF_LEFTUP };
        INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi: MOUSEINPUT { dwFlags: flags, dwExtraInfo: shell::OURS, ..Default::default() } } }
    }).collect();
    unsafe { SendInput(&list, size_of::<INPUT>() as i32) };
}

/// Si ahí se ve el escritorio, con sus iconos o sin ellos.
fn on_desk(p: POINT) -> bool {
    unsafe {
        let mut h = WindowFromPoint(p);
        for inside in [w!("SysListView32"), w!("SHELLDLL_DefView")] {
            if shell::class_is(h, inside) {
                h = GetParent(h).unwrap_or_default();
            }
        }
        shell::class_is(h, w!("Progman")) || shell::class_is(h, w!("WorkerW"))
    }
}

/// El icono bajo ese punto, por su número, y si ya estaba elegido.
fn icon_at(p: POINT) -> Option<(i32, bool)> {
    let (mut acc, mut child) = (None, VARIANT::default());
    unsafe {
        AccessibleObjectFromPoint(p, &mut acc, &mut child).ok()?;
        let n = i32::try_from(&child).ok().filter(|n| *n > 0)?;
        let state = i32::try_from(&acc?.get_accState(&child).ok()?).unwrap_or(0);
        Some((n - 1, state as u32 & STATE_SYSTEM_SELECTED != 0))
    }
}

fn called(i: &IShellItem) -> Result<String> {
    unsafe {
        let t = i.GetDisplayName(SIGDN_DESKTOPABSOLUTEPARSING)?;
        let name = t.to_string().unwrap_or_default();
        CoTaskMemFree(Some(t.0 as *const _));
        Ok(name)
    }
}

/// El menú de esos archivos, hecho aquí: el que da la ventana de Windows no se puede usar desde fuera.
fn menu_of(names: &[String]) -> Result<IContextMenu> {
    unsafe {
        let mut ids: Vec<*mut ITEMIDLIST> = vec![];
        for n in names {
            let mut id = std::ptr::null_mut();
            if SHParseDisplayName(PCWSTR(wide(n).as_ptr()), None, &mut id, 0, None).is_ok() {
                ids.push(id);
            }
        }
        let list: Vec<_> = ids.iter().map(|p| p.cast_const()).collect();
        // Si falta alguno, no es lo que se eligió.
        let menu = if ids.len() == names.len() && !ids.is_empty() { SHCreateShellItemArrayFromIDLists(&list).and_then(|a| a.BindToHandler(None, &BHID_SFUIObject)) } else { Err(E_FAIL.into()) };
        ids.iter().for_each(|p| ILFree(Some(*p)));
        menu
    }
}

fn folder() -> PathBuf {
    crate::find::folder(0).unwrap_or_default()
}

fn inside(d: &std::path::Path) -> Vec<PathBuf> {
    fs::read_dir(d).into_iter().flatten().flatten().map(|e| e.path()).collect()
}

/// Lo que aparezca nuevo se pone donde fue el clic, listo para escribir su nombre.
fn welcome(before: Vec<PathBuf>, p: POINT) {
    std::thread::spawn(move || unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE);
        let end = Instant::now() + Duration::from_millis(2500);
        let mut new = None;
        while Instant::now() < end {
            std::thread::sleep(Duration::from_millis(40));
            new = new.or_else(|| inside(&folder()).into_iter().find(|f| !before.contains(f)));
            // Existe, pero la ventana de los iconos se entera un momento después.
            if let Some(f) = &new && place(&f.to_string_lossy(), p).is_ok() {
                return;
            }
        }
    });
}

unsafe fn place(name: &str, p: POINT) -> Result<()> {
    unsafe {
        let v = finder::desktop().ok_or(E_FAIL)?;
        let window = v.cast::<IShellView>()?.GetWindow()?;
        for i in (0..v.ItemCount(SVGIO_ALLVIEW)?).rev() {
            let id = v.Item(i)?;
            let t = SHGetNameFromIDList(id, SIGDN_DESKTOPABSOLUTEPARSING)?;
            let same = t.to_string().unwrap_or_default().eq_ignore_ascii_case(name);
            CoTaskMemFree(Some(t.0 as *const _));
            let done = same.then(|| {
                let (mut at, mut cell) = (p, POINT::default());
                let _ = ScreenToClient(window, &mut at);
                v.GetSpacing(&mut cell)?;
                let at = POINT { x: at.x - cell.x / 2, y: at.y - cell.y / 2 };
                v.SelectAndPositionItems(1, &id.cast_const(), Some(&at), (SVSI_SELECT.0 | SVSI_DESELECTOTHERS.0 | SVSI_FOCUSED.0 | SVSI_EDIT.0 | SVSI_POSITIONITEM.0) as u32)
            });
            CoTaskMemFree(Some(id as *const _));
            if let Some(r) = done {
                return r;
            }
        }
        Err(E_FAIL.into())
    }
}

/// Las columnas por las que se ordena: el juego de propiedades de los archivos, por número.
const SORTS: [(u32, [&str; 2]); 4] = [(10, ["Nombre", "Name"]), (12, ["Tamaño", "Size"]), (4, ["Tipo", "Item type"]), (14, ["Fecha de modificación", "Date modified"])];
const SIZES: [(i32, [&str; 2]); 3] = [(96, ["Iconos grandes", "Large icons"]), (48, ["Iconos medianos", "Medium icons"]), (32, ["Iconos pequeños", "Small icons"])];

#[derive(Clone, Copy)]
enum Pick {
    Folder,
    Size(i32),
    /// Una opción de la vista, y si queda puesta.
    Flag(i32, bool),
    Piles,
    Sort(u32),
    Refresh,
    Wall,
    Widgets,
    More,
}

/// Arma el menú propio alrededor del de Windows.
struct Maker {
    all: Vec<Pick>,
}

impl Maker {
    fn put(&mut self, m: HMENU, at: u32, text: &str, on: bool, what: Pick) {
        self.all.push(what);
        let flags = MF_BYPOSITION | MF_STRING | if on { MF_CHECKED } else { MF_UNCHECKED };
        let _ = unsafe { InsertMenuW(m, at, flags, (OWN as usize) + self.all.len() - 1, &HSTRING::from(text)) };
    }
}

fn line(m: HMENU, at: u32) {
    let _ = unsafe { InsertMenuW(m, at, MF_BYPOSITION | MF_SEPARATOR, 0, None) };
}

impl App {
    pub fn desk_menu(&mut self) {
        let p = unpack(LAST.load(Relaxed));
        let there = host().filter(|h| !unsafe { IsHungAppWindow(*h) }.as_bool()).and_then(|_| finder::desktop());
        let shown = there.ok_or(E_FAIL.into()).and_then(|v| unsafe {
            match icon_at(p) {
                Some(i) => self.icon_menu(&v, i),
                None => self.back_menu(&v, p),
            }
        });
        if shown.is_err() {
            press(&[true, false]);
        }
    }

    /// Lo elegido pasa en el escritorio: que quede delante, si nadie más lo está.
    fn yield_desk(&self) {
        unsafe {
            if GetForegroundWindow() == self.hwnd && let Some(h) = host() {
                let _ = SetForegroundWindow(h);
            }
        }
    }

    unsafe fn icon_menu(&mut self, v: &IFolderView2, (i, chosen): (i32, bool)) -> Result<()> {
        unsafe {
            if !chosen {
                v.SelectItem(i, (SVSI_SELECT.0 | SVSI_DESELECTOTHERS.0 | SVSI_FOCUSED.0) as u32)?;
            }
            let all = v.GetSelection(false)?;
            let names = (0..all.GetCount()?).map(|n| called(&all.GetItemAt(n)?)).collect::<Result<Vec<_>>>()?;
            let menu = menu_of(&names)?;
            shell::focus(self.hwnd);
            shell::context_menu(&menu, self.hwnd, self.hwnd, CMF_CANRENAME, None, None, |verb| {
                self.yield_desk();
                verb == "rename" && v.DoRename().is_ok()
            });
            self.yield_desk();
            Ok(())
        }
    }

    unsafe fn back_menu(&mut self, v: &IFolderView2, p: POINT) -> Result<()> {
        unsafe {
            let list: IShellView = v.cast()?;
            let _ = list.SelectItem(std::ptr::null(), SVSI_DESELECTOTHERS.0 as u32);
            let menu: IContextMenu = SHGetDesktopFolder()?.CreateViewObject(self.hwnd)?;
            let m = CreatePopupMenu()?;
            let _ = menu.QueryContextMenu(m, 0, 1, OWN - 1, CMF_NORMAL);

            let l = lang::en() as usize;
            let mut k = Maker { all: vec![] };
            let (mut mode, mut size) = (FVM_ICON, 0);
            let _ = v.GetViewModeAndIconSize(&mut mode, &mut size);
            let flags = v.GetCurrentFolderFlags().unwrap_or(0) as i32;
            let piles = self.on_desktop("pilas");
            let (view, sort) = (CreatePopupMenu()?, CreatePopupMenu()?);
            let near = SIZES.iter().map(|s| s.0).min_by_key(|s| (s - size).abs());
            for (px, name) in SIZES {
                k.put(view, u32::MAX, name[l], near == Some(px), Pick::Size(px));
            }
            line(view, u32::MAX);
            let has = |f: i32| flags & f != 0;
            k.put(view, u32::MAX, tr("Organizar automáticamente", "Auto arrange icons"), has(FWF_AUTOARRANGE.0), Pick::Flag(FWF_AUTOARRANGE.0, !has(FWF_AUTOARRANGE.0)));
            k.put(view, u32::MAX, tr("Alinear a la cuadrícula", "Align icons to grid"), has(FWF_SNAPTOGRID.0), Pick::Flag(FWF_SNAPTOGRID.0, !has(FWF_SNAPTOGRID.0)));
            if !piles {
                k.put(view, u32::MAX, tr("Mostrar iconos", "Show icons"), !has(FWF_NOICONS.0), Pick::Flag(FWF_NOICONS.0, !has(FWF_NOICONS.0)));
            }
            k.put(view, u32::MAX, tr("Usar pilas", "Use stacks"), piles, Pick::Piles);
            for (id, name) in SORTS {
                k.put(sort, u32::MAX, name[l], false, Pick::Sort(id));
            }
            k.put(m, 0, tr("Nueva carpeta", "New folder"), false, Pick::Folder);
            line(m, 1);
            for (at, name, sub) in [(2, tr("Ver", "View"), view), (3, tr("Ordenar por", "Sort by"), sort)] {
                let _ = InsertMenuW(m, at, MF_BYPOSITION | MF_POPUP, sub.0 as usize, &HSTRING::from(name));
            }
            k.put(m, 4, tr("Actualizar", "Refresh"), false, Pick::Refresh);
            line(m, 5);
            line(m, u32::MAX);
            k.put(m, u32::MAX, tr("Cambiar fondo…", "Change wallpaper…"), false, Pick::Wall);
            k.put(m, u32::MAX, "Widgets…", false, Pick::Widgets);
            k.put(m, u32::MAX, tr("Menú de Windows", "Windows menu"), false, Pick::More);

            let before = inside(&folder());
            shell::focus(self.hwnd);
            let mut pick = None;
            shell::run_menu(&menu, m, self.hwnd, self.hwnd, None, |id, _| {
                self.yield_desk();
                pick = id.checked_sub(OWN).and_then(|i| k.all.get(i as usize)).copied();
                // «Nuevo» es el único submenú de Windows aquí.
                if pick.is_none() && (0..GetMenuItemCount(Some(m))).any(|i| GetMenuState(GetSubMenu(m, i), id, MF_BYCOMMAND) != u32::MAX) {
                    welcome(before.clone(), p);
                }
                pick.is_some()
            });
            self.yield_desk();
            let Some(pick) = pick else { return Ok(()) };
            // Ya se eligió: si algo falla, el menú de Windows no viene al caso.
            let _ = match pick {
                Pick::Folder => {
                    let name = tr("Nueva carpeta", "New folder");
                    let free = (1..).map(|n| folder().join(if n == 1 { name.into() } else { format!("{name} ({n})") })).find(|f| !f.exists());
                    if free.is_some_and(|f| fs::create_dir(f).is_ok()) {
                        welcome(before, p);
                    }
                    Ok(())
                }
                Pick::Size(px) => v.SetViewModeAndIconSize(FVM_ICON, px),
                Pick::Flag(f, on) => v.SetCurrentFolderFlags(f as u32, if on { f as u32 } else { 0 }),
                Pick::Sort(id) => {
                    let by = PROPERTYKEY { fmtid: GUID::from_u128(0xb725f130_47ef_101a_a5f1_02608c9eebac), pid: id };
                    v.SetSortColumns(&[SORTCOLUMN { propkey: by, direction: if id == 14 { SORT_DESCENDING } else { SORT_ASCENDING } }])
                }
                Pick::Refresh => list.Refresh(),
                Pick::More => {
                    if let Some(h) = host() && let Ok(view) = FindWindowExW(Some(h), None, w!("SHELLDLL_DefView"), None) {
                        let icons = FindWindowExW(Some(view), None, w!("SysListView32"), None).unwrap_or(view);
                        let _ = PostMessageW(Some(view), WM_CONTEXTMENU, WPARAM(icons.0 as usize), LPARAM((p.y << 16 | p.x & 0xffff) as isize));
                    }
                    Ok(())
                }
                Pick::Piles => Ok(self.toggle_board(crate::config::BOARDS.iter().position(|b| *b == "pilas").unwrap())),
                Pick::Wall => Ok(self.open_settings(Some(settings::WALL))),
                Pick::Widgets => Ok(self.open_settings(Some(settings::GADGETS))),
            };
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn points_travel() {
        for (x, y) in [(0, 0), (1500, 800), (-1920, -40), (-1, 2000)] {
            let p = super::unpack(super::pack(super::POINT { x, y }));
            assert_eq!((p.x, p.y), (x, y));
        }
    }
}
