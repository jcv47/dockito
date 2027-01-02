//! Explorador de archivos con aspecto de Finder. El marco, la barra lateral y
//! la de herramientas se dibujan aquí; la lista de archivos es la de Windows
//! (`IExplorerBrowser`), así que copiar, arrastrar, las miniaturas y el clic
//! derecho son los de siempre. Cada ventana es un proceso aparte (`--finder`):
//! al cerrarla se va toda su memoria y el dock no carga con nada.

use super::{settings::*, *};
use crate::{query, shell::Pick, swift, unpack};
use std::{cell::{Cell, OnceCell}, path::Path, sync::{Arc, Mutex, atomic::{AtomicBool, AtomicU32, Ordering::Relaxed}, mpsc::{Receiver, TryRecvError, sync_channel}}};
use windows::Win32::{
    Graphics::Dwm::*,
    Storage::FileSystem::{GetDiskFreeSpaceExW, GetDriveTypeW, GetLogicalDrives},
    Storage::EnhancedStorage::PKEY_ItemNameDisplay,
    System::{DataExchange::*, Memory::{GlobalLock, GlobalUnlock}, Ole::{IObjectWithSite, OleInitialize}, Search::{Common::COP_VALUE_CONTAINS, *}, SystemServices::SFGAO_FOLDER, Variant::VARIANT},
    UI::{Accessibility::*, Controls::{LVBKIF_TYPE_WATERMARK, LVBKIMAGEW, LVM_GETSELECTEDCOLUMN, LVM_SETBKIMAGEW, LVM_SETEXTENDEDLISTVIEWSTYLE, LVS_EX_INFOTIP, LVM_SETSELECTEDCOLUMN, LVM_SETTEXTBKCOLOR, MARGINS}, Shell::Common::ITEMIDLIST},
};

const SIDE: f32 = 200.0;
const TOP: f32 = 52.0;
/// La tira de pestañas, cuando hay más de una.
const TABS: f32 = 30.0;
/// El nombre de cada mitad, con la ventana partida en dos.
const PANE: f32 = 26.0;
/// La franja de la ruta.
const BAR: f32 = 34.0;
const FOOT: f32 = 28.0;
const FIND: f32 = 190.0;
/// La franja de los botones, cuando se está eligiendo un archivo.
const DECIDE: f32 = 52.0;
/// Símbolo, vista de Windows y tamaño del icono.
const MODES: [(&str, FOLDERVIEWMODE, i32); 3] = [("\u{e80a}", FVM_ICON, 72), ("\u{e8fd}", FVM_DETAILS, 16), ("\u{e91b}", FVM_ICON, 224)];
const T_COUNT: usize = 1;
const T_FIND: usize = 2;
const T_ADOPT: usize = 3;
const T_NAME: usize = 4;
const T_NEXT: usize = 5;
const T_HUNT: usize = 6;
const T_COPY: usize = 7;
const T_ALONE: usize = 8;
const T_BACK: usize = 9;
const T_UNDO: usize = 10;
/// A la ventana que espera ya le dijeron qué abrir.
const WM_TAKE: u32 = WM_APP + 1;
/// Llegó la foto de fondo; con 1, hay que prepararla otra vez.
const WM_BACK: u32 = WM_APP + 2;
/// El título de la que espera.
const WAITING: PCWSTR = w!("DockitoEspera");
/// Con más resultados ya nadie los mira uno por uno.
const HUNTED: usize = 5000;

#[derive(Clone, Copy, PartialEq)]
pub enum Cmd {
    Close,
    Minimize,
    Zoom,
    Go(isize),
    Place(usize),
    Crumb(usize),
    Mode(usize),
    Tab(usize),
    Shut(usize),
    NewTab,
    /// Partir la ventana en dos o volver a una; pasar a una mitad, y quitarla. `true` es la de la derecha.
    Split,
    Half(bool),
    Drop(bool),
    NewFolder,
    Find,
    Clear,
    /// La ruta, como texto para copiar o escribir otra.
    Route,
    /// Parar la copia, y mandar a la papelera la que se acaba de hacer.
    Stop,
    Undo,
    /// De la vista previa: abrir el archivo.
    Open,
    /// Quedarse con lo elegido, cuando la ventana es para eso.
    Take,
}

struct Place {
    name: String,
    glyph: &'static str,
    path: String,
    item: Option<IShellItem>,
}

/// Una pestaña que no está a la vista. La lista de Windows es una sola para toda la
/// ventana, así que tener muchas abiertas casi no ocupa memoria.
// ponytail: al volver se recarga la carpeta y se ve lo elegido, no el punto exacto del desplazamiento.
#[derive(Default)]
struct Tab {
    title: String,
    trail: Vec<IShellItem>,
    at: usize,
    base: Option<IShellItem>,
    query: String,
    chosen: Option<IShellItem>,
}

#[derive(Default)]
struct Model {
    /// La de `tab` es la que está a la vista: lo suyo vive en los demás campos.
    tabs: Vec<Tab>,
    tab: usize,
    title: String,
    crumbs: Vec<(String, IShellItem)>,
    /// Carpetas visitadas y en cuál vamos, para atrás y adelante.
    trail: Vec<IShellItem>,
    at: usize,
    /// La próxima carpeta que llegue ya está en `trail`.
    moving: bool,
    /// La próxima carpeta que llegue son resultados de búsqueda.
    asking: bool,
    /// Dónde se está buscando.
    base: Option<IShellItem>,
    /// Archivo por elegir en cuanto su carpeta esté a la vista.
    pick: Option<IShellItem>,
    /// Carpeta recién creada a la que falta ponerle nombre, y cuántas veces se buscó.
    fresh: Option<(IShellItem, u32)>,
    count: (i32, i32),
    /// Lo que se llevaría «Elegir»: su nombre y su ruta.
    taken: Option<(String, String)>,
    free: String,
    mode: usize,
    places: Vec<Place>,
    place: Option<usize>,
    zones: Vec<(Rect, Do)>,
    texts: Texts,
    mouse: (f32, f32),
    press: Option<Cmd>,
    /// Ventana del Explorador a la que se reemplaza, y cuántas veces se miró
    /// si traía algo elegido.
    from: Option<(HWND, u32)>,
    copy: Option<Arc<swift::Copy>>,
    /// Lo que dejó la última copia, mientras se puede deshacer.
    made: Vec<PathBuf>,
    /// Esa copia no llegó al final.
    half: bool,
    hunt: Option<Hunt>,
    /// Con qué ajustes se preparó, mientras espera; y lo que le mandaron abrir.
    waiting: Option<Vec<u8>>,
    asked: Vec<String>,
}

/// La mitad que no se está usando. La otra vive en los campos de siempre: al pasar de una a otra se intercambian, así
/// que todo lo demás (atajos, pegar, buscar, clic derecho) trabaja siempre con la que se usa.
struct Half {
    id: u32,
    browser: IExplorerBrowser,
    classic: bool,
    hung: HBITMAP,
    title: String,
    crumbs: Vec<(String, IShellItem)>,
    trail: Vec<IShellItem>,
    at: usize,
    moving: bool,
    asking: bool,
    base: Option<IShellItem>,
    hunt: Option<Hunt>,
    count: (i32, i32),
    free: String,
    place: Option<usize>,
    query: String,
}

/// Una búsqueda propia. Al soltarla, se detiene.
struct Hunt {
    stop: Arc<AtomicBool>,
    found: Receiver<PathBuf>,
    folder: IResultsFolder,
    n: usize,
    over: bool,
}

impl Drop for Hunt {
    fn drop(&mut self) {
        self.stop.store(true, Relaxed);
    }
}

struct Finder {
    hwnd: HWND,
    edit: HWND,
    /// El campo de la ruta: solo se ve mientras se escribe en él.
    route: HWND,
    browser: RefCell<IExplorerBrowser>,
    /// El número de ese visor: sus avisos dicen de cuál vienen.
    id: Cell<u32>,
    other: RefCell<Option<Half>>,
    /// La que se usa es la mitad derecha.
    right: Cell<bool>,
    cfg: Config,
    light: bool,
    /// Solo para elegir algo y decírselo a quien la abrió.
    picking: Option<(Pick, HWND)>,
    brush: HBRUSH,
    font: Cell<HFONT>,
    /// La foto de fondo, ya mezclada con el color de la ventana, y el color liso que la lista cambia por ella.
    back: RefCell<Option<Photo>>,
    under: Cell<Option<u32>>,
    /// La lista es la clásica: en la clara, los iconos blancos no se distinguen del color liso.
    classic: Cell<bool>,
    /// La imagen que tiene la lista clásica.
    hung: Cell<HBITMAP>,
    s: Cell<f32>,
    // Llamar a Windows puede volver a entrar aquí: nunca se retiene prestado
    // mientras se llama a algo que no sea dibujar.
    m: RefCell<Model>,
}

thread_local!(static THIS: OnceCell<Rc<Finder>> = const { OnceCell::new() });

// Cuándo se escribió la última letra: a mitad de un nombre, Espacio no abre la vista previa.
thread_local!(static WROTE: Cell<u32> = const { Cell::new(0) });

/// Todavía no se sabe sobre qué color pinta la lista.
const UNSEEN: u32 = u32::MAX;

fn classic(light: bool) -> bool {
    light && !shell::config().finder_wall.is_empty()
}

/// La foto que terminó el otro hilo.
static READY: Mutex<Option<Photo>> = Mutex::new(None);

fn this() -> Option<Rc<Finder>> {
    THIS.with(|t| t.get().cloned())
}

// ---------------------------------------------------------------- lado del dock

/// La ventana que espera, si hay.
fn waiting() -> Option<HWND> {
    unsafe { FindWindowW(w!("DockitoFinder"), WAITING) }.ok()
}

/// Deja una ventana lista de fondo, o la quita. Se rehace un rato después del último cambio de ajustes,
/// que al arrastrar un control son muchos seguidos.
pub fn prepare(on: bool) {
    static TURN: AtomicU32 = AtomicU32::new(0);
    let turn = TURN.fetch_add(1, Relaxed) + 1;
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(3));
        if TURN.load(Relaxed) == turn {
            rest();
            if on {
                start(&["--espera"]);
            }
        }
    });
}

/// Las ventanas abiertas cambian de foto al momento.
pub fn redress() {
    let mut h = HWND::default();
    while let Ok(next) = unsafe { FindWindowExW(None, Some(h).filter(|h| !h.is_invalid()), w!("DockitoFinder"), None) } {
        let _ = unsafe { PostMessageW(Some(next), WM_BACK, WPARAM(1), LPARAM(0)) };
        h = next;
    }
}

/// Cierra la que espera.
pub fn rest() {
    if let Some(h) = waiting() {
        let _ = unsafe { PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0)) };
    }
}

fn settings() -> Vec<u8> {
    fs::read(shell::dir().join("config.ini")).unwrap_or_default()
}

/// Abre una ventana: la que ya espera, o una nueva. Devuelve si se pudo.
pub fn spawn(args: &[&str]) -> bool {
    !matches!(args.first(), Some(&("--vista" | "--propiedades" | "--quien" | "--abre"))) && hand(args) || start(args)
}

/// Se lo pasa a la que espera.
fn hand(args: &[&str]) -> bool {
    if let Some(h) = waiting() {
        let text = wide(&args.join("\n"));
        let data = COPYDATASTRUCT { dwData: 1, cbData: text.len() as u32 * 2, lpData: text.as_ptr() as *mut _ };
        let (mut pid, mut taken) = (0, 0);
        unsafe {
            GetWindowThreadProcessId(h, Some(&mut pid));
            let _ = AllowSetForegroundWindow(pid);
            SendMessageTimeoutW(h, WM_COPYDATA, WPARAM(0), LPARAM(&raw const data as isize), SMTO_ABORTIFHUNG, 300, Some(&mut taken));
        }
        return taken == 1;
    }
    false
}

fn start(args: &[&str]) -> bool {
    let Ok(exe) = std::env::current_exe() else { return false };
    let child = std::process::Command::new(exe).arg("--finder").args(args).spawn();
    // La que espera no se pone delante de nada.
    if let Ok(c) = &child && args != ["--espera"] {
        let _ = unsafe { AllowSetForegroundWindow(c.id()) };
    }
    child.is_ok()
}

/// Mientras vive, las carpetas que abra el Explorador (doble clic en el
/// escritorio, Win + E, "mostrar en carpeta") pasan a esta ventana. Nada queda
/// cambiado en Windows: sin Dockito abierto, todo sigue como siempre.
#[derive(Default)]
pub struct Watch(Option<HWINEVENTHOOK>);

impl Watch {
    pub fn set(&mut self, on: bool) {
        unsafe {
            // Se rehace siempre: si Explorer se reinició, su proceso es otro.
            if let Some(h) = self.0.take() {
                let _ = UnhookWinEvent(h);
            }
            let mut pid = 0;
            if on && let Ok(bar) = FindWindowW(w!("Shell_TrayWnd"), None) {
                GetWindowThreadProcessId(bar, Some(&mut pid));
            }
            if pid != 0 {
                self.0 = Some(SetWinEventHook(EVENT_OBJECT_CREATE, EVENT_OBJECT_CREATE, None, Some(opened), pid, 0, WINEVENT_OUTOFCONTEXT));
            }
        }
    }
}

unsafe extern "system" fn opened(_: HWINEVENTHOOK, _: u32, h: HWND, object: i32, child: i32, _: u32, _: u32) {
    if object == OBJID_WINDOW.0 && child == 0 {
        take(h);
    }
}

/// Si es una ventana del Explorador, la esconde y abre una de estas en su
/// lugar. Las que nacen en otro proceso no pasan por `Watch`: llegan aquí
/// cuando Windows avisa que ya están abiertas.
pub fn take(h: HWND) {
    if shell::class_is(h, w!("CabinetWClass")) && !shell::is_ghost(h) {
        shell::ghost(h, true);
        if !spawn(&["--de", &(h.0 as isize).to_string()]) {
            shell::ghost(h, false);
        }
    }
}

/// Icono para el dock: una carpeta sobre azul.
pub fn icon(n: i32) -> Img {
    let mut px = vec![0; (n * n) as usize];
    let f = n as f32;
    let mut c = Canvas { w: n, h: n, px: &mut px };
    let mut r = |x: f32, y: f32, w: f32, h: f32, round: f32, rgb, a| c.rrect(Rect { x: f * x, y: f * y, w: f * w, h: f * h }, f * round, rgb, a, 0.0);
    r(0.06, 0.06, 0.88, 0.88, 0.2, 0x1a8cff, 1.0);
    r(0.06, 0.06, 0.88, 0.5, 0.2, 0x5cb8ff, 0.35);
    r(0.22, 0.27, 0.28, 0.2, 0.05, 0xd6ecff, 1.0);
    r(0.22, 0.33, 0.56, 0.4, 0.06, 0xd6ecff, 1.0);
    r(0.22, 0.40, 0.56, 0.33, 0.06, 0xffffff, 1.0);
    Img { n, px }
}

// ---------------------------------------------------------------- ayudas del shell

fn parse(path: &str) -> Option<IShellItem> {
    unsafe { SHCreateItemFromParsingName(PCWSTR(wide(path).as_ptr()), None) }.ok()
}

pub fn called(i: &IShellItem, how: SIGDN) -> String {
    unsafe {
        let Ok(p) = i.GetDisplayName(how) else { return String::new() };
        let s = p.to_string().unwrap_or_default();
        CoTaskMemFree(Some(p.0 as *const _));
        s
    }
}

fn same(a: &IShellItem, b: &IShellItem) -> bool {
    // Documentos, por ejemplo, tiene dos caminos: el suyo y el del disco.
    let how = SICHINT_CANONICAL.0 | SICHINT_TEST_FILESYSPATH_IF_NOT_EQUAL.0;
    unsafe { a.Compare(b, how as u32) }.is_ok_and(|n| n == 0)
}

/// Carpeta virtual con todo lo que contenga `text` en el nombre dentro de `place`.
fn named(text: &str, place: &IShellItem) -> Result<IShellItem> {
    unsafe {
        let make: IConditionFactory2 = CoCreateInstance(&ConditionFactory, None, CLSCTX_INPROC_SERVER)?;
        let rule: ICondition = make.CreateStringLeaf(&PKEY_ItemNameDisplay, COP_VALUE_CONTAINS, PCWSTR(wide(text).as_ptr()), PCWSTR::null(), CONDITION_CREATION_DEFAULT)?;
        let folder: ISearchFolderItemFactory = CoCreateInstance(&SearchFolderItemFactory, None, CLSCTX_INPROC_SERVER)?;
        folder.SetScope(&SHCreateShellItemArrayFromShellItem::<_, IShellItemArray>(place)?)?;
        folder.SetCondition(&rule)?;
        folder.GetShellItem()
    }
}

fn view(d: &IDispatch) -> Option<IFolderView2> {
    unsafe {
        let b: IShellBrowser = d.cast::<IServiceProvider>().ok()?.QueryService(&SID_STopLevelBrowser).ok()?;
        b.QueryActiveShellView().ok()?.cast().ok()
    }
}

/// Los iconos del escritorio.
pub fn desktop() -> Option<IFolderView2> {
    unsafe {
        let all: IShellWindows = CoCreateInstance(&ShellWindows, None, CLSCTX_ALL).ok()?;
        let mut h = 0;
        view(&all.FindWindowSW(&VARIANT::from(0i32), &VARIANT::default(), SWC_DESKTOP, &mut h, SWFO_NEEDDISPATCH).ok()?)
    }
}

/// Lo elegido, si es una sola cosa.
pub fn chosen(v: &IFolderView2) -> Option<IShellItem> {
    unsafe {
        let all = v.GetSelection(false).ok()?;
        (all.GetCount().ok()? == 1).then(|| all.GetItemAt(0).ok())?
    }
}

/// La vista de una ventana del Explorador, cuando ya la tiene.
pub fn view_of(h: HWND) -> Option<IFolderView2> {
    unsafe {
        let all: IShellWindows = CoCreateInstance(&ShellWindows, None, CLSCTX_ALL).ok()?;
        let find = |i| -> Option<IFolderView2> {
            let d = all.Item(&VARIANT::from(i)).ok()?;
            let w: IWebBrowserApp = d.cast().ok()?;
            if w.HWND().ok()?.0 as isize != h.0 as isize {
                return None;
            }
            view(&d)
        };
        (0..all.Count().ok()?).find_map(find)
    }
}

/// Espera a que el Explorador sepa qué carpeta abre. El Panel de control
/// también es una ventana suya, y esa se le deja.
fn folder_of(h: HWND) -> Option<IShellItem> {
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(6) && unsafe { IsWindow(Some(h)) }.as_bool() {
        if let Some(i) = view_of(h).and_then(|v| unsafe { v.GetFolder::<IShellItem>() }.ok()) {
            return (!is_panel(&i)).then_some(i);
        }
        std::thread::sleep(Duration::from_millis(15));
    }
    None
}

/// El Panel de control se ve como carpeta, pero solo sirve en el Explorador.
fn is_panel(i: &IShellItem) -> bool {
    let id = called(i, SIGDN_DESKTOPABSOLUTEPARSING).to_uppercase();
    ["::{26EE0668-A00A-44D7-9371-BEB064C98683}", "::{21EC2020-3AEA-1069-A2DD-08002B30309D}"].iter().any(|p| id.starts_with(p))
}

const COMPUTER: &str = "::{20D04FE0-3AEA-1069-A2D8-08002B30309D}";

fn places() -> Vec<Place> {
    let mut out = vec![];
    let mut known = |id: &GUID, glyph| unsafe {
        let Ok(item) = SHGetKnownFolderItem::<IShellItem>(id, KF_FLAG_DEFAULT, None) else { return };
        out.push(Place { name: called(&item, SIGDN_NORMALDISPLAY), glyph, path: String::new(), item: Some(item) });
    };
    known(&FOLDERID_Desktop, "\u{e7f4}");
    known(&FOLDERID_Documents, "\u{e8a5}");
    known(&FOLDERID_Downloads, "\u{e896}");
    known(&FOLDERID_Pictures, "\u{e91b}");
    known(&FOLDERID_Music, "\u{e8d6}");
    known(&FOLDERID_Videos, "\u{e714}");
    known(&FOLDERID_Profile, "\u{e80f}");
    known(&FOLDERID_SkyDrive, "\u{e753}");
    // Sin nombre: separa favoritos de ubicaciones.
    out.push(Place { name: String::new(), glyph: "", path: String::new(), item: None });
    let mut add = |path: String, glyph| {
        let item = parse(&path);
        if let Some(i) = &item {
            out.push(Place { name: called(i, SIGDN_NORMALDISPLAY), glyph, path, item });
        }
    };
    add(COMPUTER.into(), "\u{e977}");
    let mask = unsafe { GetLogicalDrives() };
    let mut remote = vec![];
    for i in (0..26).filter(|i| mask >> i & 1 == 1) {
        let root = format!("{}:\\", (b'A' + i) as char);
        match unsafe { GetDriveTypeW(PCWSTR(wide(&root).as_ptr())) } {
            2 => add(root, "\u{e88e}"),
            3 => add(root, "\u{eda2}"),
            // Una unidad de red apagada tarda segundos en contestar: ni se le pregunta.
            4 => remote.push(root),
            5 => add(root, "\u{e958}"),
            _ => {}
        }
    }
    add(shell::TRASH.into(), "\u{e74d}");
    let end = out.len() - 1;
    for r in remote {
        out.insert(end, Place { name: say!("Red ({})", "Network ({})", &r[..2]), glyph: "\u{e8ce}", path: r, item: None });
    }
    out
}

// ---------------------------------------------------------------- avisos de la vista

#[windows::core::implement(IExplorerBrowserEvents)]
struct Events(u32);

impl IExplorerBrowserEvents_Impl for Events_Impl {
    fn OnNavigationPending(&self, _: *const ITEMIDLIST) -> Result<()> {
        Ok(())
    }
    fn OnViewCreated(&self, v: Ref<IShellView>) -> Result<()> {
        if let (Some(f), Some(v)) = (this(), v.as_ref()) {
            f.shape(&v.cast()?);
            // El menú de clic derecho lo pide esta ventana.
            unsafe { SetWindowSubclass(v.GetWindow()?, Some(list_proc), 1, 0).ok()? };
        }
        Ok(())
    }
    fn OnNavigationComplete(&self, id: *const ITEMIDLIST) -> Result<()> {
        if let Some(f) = this() {
            // La lista de una búsqueda no es un lugar: Windows no le da nombre.
            let item = unsafe { SHCreateItemFromIDList(id) }.ok();
            f.by(self.0, || f.arrived(item.clone()));
        }
        Ok(())
    }
    fn OnNavigationFailed(&self, _: *const ITEMIDLIST) -> Result<()> {
        if let Some(f) = this() {
            f.by(self.0, || {
                let mut m = f.m.borrow_mut();
                (m.moving, m.asking) = (false, false);
            });
        }
        Ok(())
    }
}

/// Doble clic o Enter en una carpeta: se entra aquí mismo. Windows abriría otra ventana si las carpetas son de Dockito.
#[windows::core::implement(IServiceProvider, ICommDlgBrowser)]
struct Site;

impl IServiceProvider_Impl for Site_Impl {
    fn QueryService(&self, what: *const GUID, kind: *const GUID, out: *mut *mut std::ffi::c_void) -> Result<()> {
        unsafe {
            *out = std::ptr::null_mut();
            if *what != ICommDlgBrowser::IID {
                return Err(E_NOINTERFACE.into());
            }
            self.to_interface::<ICommDlgBrowser>().query(kind, out).ok()
        }
    }
}

impl ICommDlgBrowser_Impl for Site_Impl {
    fn OnDefaultCommand(&self, _: Ref<IShellView>) -> Result<()> {
        // Con S_FALSE sigue Windows: abre el archivo con su programa.
        if let Some(f) = this().filter(|f| f.picking.is_some_and(|p| !p.0.folder())) {
            f.decide();
            return Ok(());
        }
        if this().is_some_and(|f| f.unpack(false)) {
            return Ok(());
        }
        let folder = this().and_then(|f| f.chosen_folder().map(|i| (f, i)));
        folder.map(|(f, i)| f.go(&i)).ok_or(S_FALSE.into())
    }
    fn OnStateChange(&self, _: Ref<IShellView>, _: u32) -> Result<()> {
        Ok(())
    }
    fn IncludeObject(&self, v: Ref<IShellView>, id: *const ITEMIDLIST) -> Result<()> {
        let Some((what, _)) = this().and_then(|f| f.picking) else { return Ok(()) };
        let item: IShellItem = unsafe { SHCreateItemWithParent(None, &v.ok()?.cast::<IFolderView2>()?.GetFolder::<IShellFolder>()?, id)? };
        // Con S_FALSE no se muestra.
        if suits(&item, what) || is_folder(&item) { Ok(()) } else { Err(S_FALSE.into()) }
    }
}

// ---------------------------------------------------------------- la ventana

impl Finder {
    fn px(&self, v: f32) -> i32 {
        (v * self.s.get()).round() as i32
    }

    fn client(&self) -> (i32, i32) {
        let mut r = RECT::default();
        let _ = unsafe { GetClientRect(self.hwnd, &mut r) };
        (r.right, r.bottom)
    }

    /// Una copia de la referencia: Windows puede volver a entrar aquí a mitad de una llamada.
    fn browser(&self) -> IExplorerBrowser {
        self.browser.borrow().clone()
    }

    fn redraw(&self) {
        let _ = unsafe { InvalidateRect(Some(self.hwnd), None, false) };
    }

    fn view(&self) -> Option<IFolderView2> {
        unsafe { self.browser().GetCurrentView() }.ok()
    }

    fn paper(&self) -> u32 {
        paper(self.light)
    }

    /// Dónde va la lista que se usa.
    fn room(&self) -> (i32, i32, i32, i32) {
        let (w, h) = self.client();
        let split = self.other.borrow().is_some();
        let top = under(&self.cfg) + if self.m.borrow().tabs.len() > 1 { TABS } else { 0.0 } + if split { PANE } else { 0.0 };
        let foot = if self.picking.is_some() { FOOT + DECIDE } else { FOOT };
        let (left, mid) = (self.px(SIDE), (self.px(SIDE) + w) / 2);
        let (left, w) = match (split, self.right.get()) { (false, _) => (left, w), (_, false) => (left, mid), _ => (mid + self.px(1.0).max(1), w) };
        (left, self.px(top), w, h - self.px(foot))
    }

    /// Cambia de mitad sin que se note: ni el teclado ni lo escrito se mueven.
    fn flip(&self) {
        let mut o = self.other.borrow_mut();
        let Some(h) = o.as_mut() else { return };
        use std::mem::swap;
        h.id = self.id.replace(h.id);
        h.classic = self.classic.replace(h.classic);
        h.hung = self.hung.replace(h.hung);
        swap(&mut *self.browser.borrow_mut(), &mut h.browser);
        let m = &mut *self.m.borrow_mut();
        swap(&mut m.title, &mut h.title);
        swap(&mut m.crumbs, &mut h.crumbs);
        swap(&mut m.trail, &mut h.trail);
        swap(&mut m.at, &mut h.at);
        swap(&mut m.moving, &mut h.moving);
        swap(&mut m.asking, &mut h.asking);
        swap(&mut m.base, &mut h.base);
        swap(&mut m.hunt, &mut h.hunt);
        swap(&mut m.count, &mut h.count);
        swap(&mut m.free, &mut h.free);
        swap(&mut m.place, &mut h.place);
        self.right.set(!self.right.get());
    }

    /// Hace algo con la mitad de ese visor, aunque no sea la que se usa.
    fn by(&self, id: u32, act: impl FnOnce()) {
        let away = self.id.get() != id && self.other.borrow().as_ref().is_some_and(|h| h.id == id);
        if away {
            self.flip();
        }
        act();
        if away {
            self.flip();
        }
    }

    /// Con las dos mitades, o con la única.
    fn both(&self, act: impl Fn()) {
        act();
        let id = self.other.borrow().as_ref().map(|h| h.id);
        if let Some(id) = id {
            self.by(id, act);
        }
    }

    /// Pasa a usar la otra mitad: el teclado, la ruta y lo que se busca son ahora los suyos.
    fn turn(&self) {
        look::close();
        let query = self.asked();
        let Some(next) = self.other.borrow_mut().as_mut().map(|h| std::mem::replace(&mut h.query, query)) else { return };
        self.flip();
        let title = self.m.borrow().title.clone();
        unsafe {
            let _ = SetWindowTextW(self.edit, PCWSTR(wide(&next).as_ptr()));
            let _ = KillTimer(Some(self.hwnd), T_FIND);
            let _ = ShowWindow(self.edit, if next.is_empty() { SW_HIDE } else { SW_SHOW });
            let _ = SetWindowTextW(self.hwnd, PCWSTR(wide(&title).as_ptr()));
            if self.m.borrow().hunt.as_ref().is_some_and(|h| !h.over) {
                SetTimer(Some(self.hwnd), T_HUNT, 30, None);
            }
        }
        self.count();
        self.redraw();
    }

    /// El clic cayó en la otra mitad: es la que se usa desde ya, antes de que Windows lo atienda.
    fn touch(&self, h: HWND) {
        let view = self.other.borrow().as_ref().map(|o| o.browser.clone());
        let Some(list) = view.and_then(|b| unsafe { b.GetCurrentView::<IShellView>().ok()?.GetWindow() }.ok()) else { return };
        if h == list || unsafe { IsChild(list, h) }.as_bool() {
            self.turn();
        }
    }

    /// Parte la ventana en dos: la mitad nueva queda a la derecha, en la misma carpeta, y es la que se usa.
    fn split(&self) {
        if self.picking.is_some() || self.other.borrow().is_some() || !self.cfg.finder_double {
            return;
        }
        let here = { let m = self.m.borrow(); m.base.clone().or_else(|| m.trail.get(m.at).cloned()) };
        let (mode, classic) = (self.m.borrow().mode, classic(self.light));
        let (Some(here), Ok((id, browser))) = (here, viewer(self.hwnd, mode, classic)) else { return };
        let new = Half { id, browser, classic, hung: Default::default(), title: String::new(), crumbs: vec![], trail: vec![], at: 0, moving: false, asking: false, base: None, hunt: None, count: (-1, 0), free: String::new(), place: None, query: String::new() };
        self.other.replace(Some(new));
        self.right.set(false);
        self.turn();
        self.arrange();
        self.go(&here);
        self.focus_list();
    }

    /// Quita una mitad. La otra queda con toda la ventana.
    fn drop_half(&self, right: bool) {
        if self.right.get() == right {
            self.turn();
        }
        let Some(old) = self.other.take() else { return };
        self.right.set(false);
        unsafe {
            let _ = old.browser.Destroy();
            let _ = DeleteObject(old.hung.into());
        }
        self.arrange();
        self.focus_list();
    }

    fn arrange(&self) {
        let (w, h) = self.client();
        self.both(|| {
            let (left, top, right, bottom) = self.room();
            let _ = unsafe { self.browser().SetRect(None, RECT { left, top, right, bottom }) };
        });
        unsafe {
            let tall = self.px(18.0);
            let _ = SetWindowPos(self.edit, None, w - self.px(FIND + 16.0 - 30.0), (self.px(TOP) - tall) / 2, self.px(FIND - 58.0), tall, SWP_NOZORDER | SWP_NOACTIVATE);
            let _ = SetWindowPos(self.route, None, self.px(SIDE + 40.0), self.px(TOP + BAR / 2.0 - 2.0) - tall / 2, w - self.px(SIDE + 64.0), tall, SWP_NOZORDER | SWP_NOACTIVATE);
        }
        // Al cambiar de tamaño se estira la que hay, y al rato se prepara otra.
        let size = self.back.borrow().as_ref().map(|p| p.grid()).map(|g| (g.1 as i32, g.2 as i32));
        if size != Some((w, h)) || self.other.borrow().is_some() {
            self.both(|| self.lay());
            let _ = unsafe { SetTimer(Some(self.hwnd), T_BACK, if size.is_some() { 150 } else { 1 }, None) };
        }
        self.redraw();
    }

    /// Prepara la foto de fondo en otro hilo: abrir una carpeta no la espera.
    fn dress(&self) {
        let ((w, h), paper, to) = (self.client(), self.paper(), self.hwnd.0 as isize);
        self.both(|| self.relist());
        let cfg = shell::config();
        if cfg.finder_wall.is_empty() {
            if self.back.take().is_some() {
                self.both(|| self.lay());
                self.redraw();
            }
            return;
        }
        std::thread::spawn(move || {
            let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
            let wall = if cfg.finder_wall == "escritorio" { crate::pc::current_wallpaper() } else { cfg.finder_wall };
            let k = cfg.finder_wall_show;
            let c = Config { wall, wall_blur: cfg.finder_wall_blur, ..Config::default() };
            // La borraron o no se puede leer: queda como estaba.
            let Some(p) = wall::photo(&c, w.max(1), h.max(1)) else { return };
            let (px, pw, ph) = p.grid();
            let px: Vec<u32> = px.iter().map(|&c| mixed(paper, c, k)).collect();
            *READY.lock().unwrap() = Some(Photo::new(&px, pw as i32, ph as i32, (0.0, 0.0), 1));
            let _ = unsafe { PostMessageW(Some(HWND(to as *mut _)), WM_BACK, WPARAM(0), LPARAM(0)) };
        });
    }

    /// Pone la foto detrás de la lista de Windows. Cada carpeta abre una lista nueva.
    /// La clásica la recibe. La moderna no tiene cómo: se pinta sobre un color liso, y `behind` lo cambia por la foto.
    fn lay(&self) {
        let Some(v) = self.view() else { return };
        let some = self.back.borrow().is_some();
        if !some && self.under.get().is_none() && !self.classic.get() {
            return;
        }
        self.under.set(some.then_some(UNSEEN));
        unsafe {
            let Ok(view) = v.cast::<IShellView>().and_then(|v| v.GetWindow()) else { return };
            let class = if self.classic.get() { w!("SysListView32") } else { w!("DirectUIHWND") };
            let Ok(list) = FindWindowExW(Some(view), None, class, None) else { return };
            let _ = SetWindowSubclass(list, Some(behind), 2, 0);
            if self.classic.get() {
                self.hang(list);
            }
            let _ = InvalidateRect(Some(list), None, false);
        }
    }

    /// Le da a la lista clásica su pedazo de la foto.
    unsafe fn hang(&self, list: HWND) {
        let (x, y, r, b) = self.room();
        let (w, h) = (r - x, b - y);
        let mut image = LVBKIMAGEW { ulFlags: LVBKIF_TYPE_WATERMARK, ..Default::default() };
        unsafe {
            if let Some(p) = &*self.back.borrow() && w > 0 && h > 0 && let Some((dc, bmp, px)) = shell::dib(w, h) {
                spread(p, std::slice::from_raw_parts_mut(px, (w * h) as usize), (x, y, w), self.client());
                let _ = DeleteDC(dc);
                image.hbm = bmp;
            }
            // Los globos de información: con ellos, Windows 11 no suelta la lista al cerrarla (unos 7 MB por carpeta).
            SendMessageW(list, LVM_SETEXTENDEDLISTVIEWSTYLE, Some(WPARAM(LVS_EX_INFOTIP as usize)), Some(LPARAM(0)));
            SendMessageW(list, LVM_SETTEXTBKCOLOR, None, Some(LPARAM(0xffff_ffff)));
            SendMessageW(list, LVM_SETBKIMAGEW, None, Some(LPARAM(&image as *const _ as isize)));
            // Unos Windows la borran con la lista y otros no: borrarla dos veces no hace nada.
            let _ = DeleteObject(self.hung.replace(image.hbm).into());
        }
    }

    /// Cambia de lista si al poner o quitar la foto hace falta la otra.
    fn relist(&self) {
        let here = { let m = self.m.borrow(); m.trail.get(m.at).cloned() };
        let Some(here) = here.filter(|_| classic(self.light) != self.classic.get()) else { return };
        // Al salir de una búsqueda ya se estrena lista.
        if self.m.borrow().hunt.is_none() && let Some(old) = self.renew() {
            let _ = unsafe { old.Destroy() };
        }
        self.go(&here);
    }

    /// Cambia el color liso de la lista `h`, ya pintada en `px`, por su pedazo de la foto. Solo en `r`.
    fn reveal(&self, h: HWND, px: &mut [u32], w: i32, r: &RECT) {
        let (Some(p), Some(mut base)) = (&*self.back.borrow(), self.under.get()) else { return };
        // Dónde está de verdad: puede ser la de cualquiera de las dos mitades.
        let mut at = [POINT::default()];
        unsafe { MapWindowPoints(Some(h), Some(self.hwnd), &mut at) };
        let (x, y) = (at[0].x, at[0].y);
        if base == UNSEEN {
            // La orilla izquierda nunca tiene nada encima.
            base = px.get(px.len().saturating_sub(w as usize)).map_or(0, |c| c & 0xffffff);
            self.under.set(Some(base));
        }
        let mut line = vec![0; (r.right - r.left).max(0) as usize];
        for j in r.top..r.bottom {
            spread(p, &mut line, (x + r.left, y + j, r.right - r.left), self.client());
            let row = &mut px[(j * w + r.left) as usize..];
            row.iter_mut().zip(&line).for_each(|(c, back)| *c = through(*c, base, *back));
        }
    }

    fn set_font(&self) {
        unsafe {
            let new = CreateFontW(-self.px(13.0), 0, 0, 0, 400, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, CLEARTYPE_QUALITY, 0, w!("Segoe UI"));
            for e in [self.edit, self.route] {
                SendMessageW(e, WM_SETFONT, Some(WPARAM(new.0 as usize)), Some(LPARAM(1)));
            }
            let _ = DeleteObject(self.font.replace(new).into());
        }
    }

    fn shape(&self, v: &IFolderView2) {
        let (_, mode, size) = MODES[self.m.borrow().mode];
        let _ = unsafe { v.SetViewModeAndIconSize(mode, self.px(size as f32)) };
    }

    /// El clic derecho de Windows, con el cristal de los demás menús.
    fn context(&self, at: LPARAM) -> bool {
        let Some(v) = self.view() else { return false };
        let run = || -> Result<()> {
            unsafe {
                let list: IShellView = v.cast()?;
                let some = v.ItemCount(SVGIO_SELECTION).unwrap_or(0) > 0;
                let menu: IContextMenu = list.GetItemObject(if some { SVGIO_SELECTION } else { SVGIO_BACKGROUND })?;
                if let Ok(m) = menu.cast::<IObjectWithSite>() {
                    let _ = m.SetSite(&list);
                }
                // Con el teclado no hay punto: en medio de la ventana.
                let mut r = RECT::default();
                GetWindowRect(self.hwnd, &mut r)?;
                let spot = (at.0 as i32 == -1).then_some((POINT { x: (r.left + r.right) / 2, y: (r.top + r.bottom) / 2 }, 0.5, 0.5));
                let folder = self.chosen_folder();
                let app = chosen(&v).map(|i| called(&i, SIGDN_FILESYSPATH)).unwrap_or_default();
                let extra = if folder.is_some() { Some(tr("Abrir en una pestaña nueva", "Open in new tab")) } else { pin_word(&app) };
                let mut extras = shell::extras(extra);
                if self.packed().is_some() {
                    extras.push(("extraer", tr("Extraer aquí", "Extract here")));
                }
                extras.extend(held::word(&self.cfg, &app));
                shell::context_menu(&menu, self.hwnd, self.hwnd, if some { CMF_CANRENAME } else { CMF_NORMAL }, spot, &extras, |verb| match verb {
                    held::VERB => held::open(&app),
                    "extraer" => self.unpack(true),
                    "rename" => v.DoRename().is_ok(),
                    "paste" => self.paste(),
                    "properties" => self.props(),
                    "extra" if folder.is_none() => ask_pin(&app),
                    "extra" => {
                        folder.iter().for_each(|i| self.open_tab(i));
                        true
                    }
                    // Una carpeta se abre aquí mismo, no en otra ventana.
                    "open" => {
                        folder.iter().for_each(|i| self.go(i));
                        folder.is_some() || self.decide() || self.unpack(false)
                    }
                    _ => false,
                });
            }
            Ok(())
        };
        run().is_ok()
    }

    /// La carpeta elegida, si es lo único elegido.
    fn chosen_folder(&self) -> Option<IShellItem> {
        // Un .zip también dice ser carpeta, y se abre igual.
        chosen(&self.view()?).filter(|one| unsafe { one.GetAttributes(SFGAO_FOLDER) }.is_ok_and(|a| a.0 != 0))
    }

    /// Lo elegido, si es un comprimido que Windows no abre como carpeta.
    fn packed(&self) -> Option<String> {
        if !self.cfg.finder_packed || self.picking.is_some() || self.chosen_folder().is_some() {
            return None;
        }
        Some(called(&chosen(&self.view()?)?, SIGDN_FILESYSPATH)).filter(|p| unpack::suits(p))
    }

    /// Lo abre como si fuera una carpeta o, con `here`, lo saca al lado. Lo hace otro proceso, que avisa al terminar.
    fn unpack(&self, here: bool) -> bool {
        let Some(path) = self.packed() else { return false };
        let back = (self.hwnd.0 as isize).to_string();
        let args = ["--abre", &path, &back, "aqui"];
        spawn(&args[..if here { 4 } else { 3 }])
    }

    fn open_tab(&self, item: &IShellItem) {
        self.store();
        let to = {
            let mut m = self.m.borrow_mut();
            let to = m.tab + 1;
            m.tabs.insert(to, Tab { title: called(item, SIGDN_NORMALDISPLAY), trail: vec![item.clone()], ..Default::default() });
            to
        };
        self.show(to);
    }

    /// Anota en la lista de pestañas cómo está la que se ve.
    fn store(&self) {
        let chosen = self.view().and_then(|v| unsafe { v.GetSelection(false).ok()?.GetItemAt(0).ok() });
        let query = self.asked();
        let mut m = self.m.borrow_mut();
        let i = m.tab;
        m.tabs[i] = Tab { title: m.title.clone(), trail: std::mem::take(&mut m.trail), at: m.at, base: m.base.take(), query, chosen };
    }

    fn show(&self, i: usize) {
        look::close();
        let (query, item) = {
            let mut m = self.m.borrow_mut();
            let t = std::mem::take(&mut m.tabs[i]);
            (m.tab, m.title, m.trail, m.at, m.base, m.pick) = (i, t.title, t.trail, t.at, t.base, t.chosen);
            (m.fresh, m.asking, m.moving) = (None, false, t.query.is_empty());
            (t.query, m.trail.get(m.at).cloned())
        };
        unsafe {
            let _ = SetWindowTextW(self.edit, PCWSTR(wide(&query).as_ptr()));
            let _ = KillTimer(Some(self.hwnd), T_FIND);
            let _ = ShowWindow(self.edit, if query.is_empty() { SW_HIDE } else { SW_SHOW });
        }
        self.arrange();
        if !query.is_empty() {
            self.find();
        } else if let Some(item) = item {
            self.go(&item);
            self.focus_list();
        }
    }

    fn shut(&self, i: usize) {
        let (now, n) = {
            let m = self.m.borrow();
            (m.tab, m.tabs.len())
        };
        if n < 2 {
            return self.run(Cmd::Close);
        }
        self.m.borrow_mut().tabs.remove(i);
        if i == now {
            self.show(i.min(n - 2));
        } else {
            self.m.borrow_mut().tab -= (i < now) as usize;
            self.arrange();
        }
    }

    /// Clic con la rueda: abre en otra pestaña, y sobre una pestaña la cierra.
    fn wheel(&self, c: Cmd) {
        let item = match c {
            Cmd::Tab(i) | Cmd::Shut(i) => return self.shut(i),
            Cmd::Place(i) => self.m.borrow().places.get(i).and_then(|p| p.item.clone().or_else(|| parse(&p.path))),
            Cmd::Crumb(i) => self.m.borrow().crumbs.get(i).map(|c| c.1.clone()),
            _ => None,
        };
        if let Some(i) = item {
            self.open_tab(&i);
        }
    }

    fn go(&self, item: &IShellItem) {
        // De una lista de resultados no se puede ir a una carpeta: otra vez con uno nuevo.
        let hunting = self.m.borrow_mut().hunt.take().is_some();
        if hunting && let Some(old) = self.renew() {
            let _ = unsafe { old.Destroy() };
        }
        // La lista será otra ventana: que el teclado la siga. Solo si ya lo tenía esta: la que
        // espera escondida también pasa por aquí, y se quedaría con lo que se escriba en otra app.
        let mine = unsafe { GetForegroundWindow() == self.hwnd && GetFocus() != self.edit };
        let _ = unsafe { self.browser().BrowseToObject(item, SBSP_ABSOLUTE) };
        if mine {
            self.focus_list();
        }
    }

    fn arrived(&self, item: Option<IShellItem>) {
        let asking = std::mem::take(&mut self.m.borrow_mut().asking);
        let mut title = say!("Buscando “{}”", "Searching “{}”", self.asked());
        if !asking {
            let Some(item) = item else { return };
            title = called(&item, SIGDN_NORMALDISPLAY);
            let mut crumbs = vec![];
            let mut up = Some(item.clone());
            while let Some(i) = up {
                up = unsafe { i.GetParent() }.ok();
                crumbs.insert(0, (called(&i, SIGDN_NORMALDISPLAY), i));
            }
            if crumbs.len() > 1 {
                crumbs.remove(0); // El escritorio, raíz de todo.
            }
            // Windows cuelga Documentos y las demás del escritorio o de Este equipo: se arma la ruta de verdad.
            let path = called(&item, SIGDN_FILESYSPATH);
            // Lo que se abrió de un comprimido se ve donde está el comprimido, no en la carpeta donde se sacó.
            let origin = origin(Path::new(&path));
            if path.get(1..3) == Some(":\\") {
                crumbs.drain(..crumbs.len() - 1);
                let inside = origin.as_ref().map_or(vec![], |(top, _)| Path::new(&path).ancestors().skip(1).take_while(|p| p.starts_with(top)).collect());
                let real = origin.as_ref().map_or(Path::new(&path), |o| &o.1);
                let up = inside.into_iter().chain(real.ancestors().skip(1)).filter_map(|p| parse(&p.to_string_lossy()));
                let pc = parse("::{20D04FE0-3AEA-1069-A2D8-08002B30309D}");
                up.chain(pc).for_each(|i| crumbs.insert(0, (called(&i, SIGDN_NORMALDISPLAY), i)));
            }
            let path = called(&item, SIGDN_FILESYSPATH);
            let mut free = 0u64;
            let ok = !path.is_empty() && unsafe { GetDiskFreeSpaceExW(PCWSTR(wide(&path).as_ptr()), Some(&mut free), None, None) }.is_ok();
            let place = self.m.borrow().places.iter().position(|p| p.item.as_ref().is_some_and(|p| same(p, &item)));
            let mut m = self.m.borrow_mut();
            m.crumbs = crumbs;
            m.free = if let Some((_, from)) = &origin {
                say!("copia de {}: los cambios no vuelven a él", "a copy of {}: changes do not go back to it", from.file_name().unwrap_or_default().to_string_lossy())
            } else if ok { say!("{} disponibles", "{} available", crate::query::bytes(free)) } else { String::new() };
            m.place = place;
            // Una carpeta que se recarga no es un paso más.
            let again = m.trail.get(m.at).is_some_and(|t| same(t, &item));
            if !std::mem::take(&mut m.moving) && !again {
                let keep = if m.trail.is_empty() { 0 } else { m.at + 1 };
                m.trail.truncate(keep);
                m.trail.push(item);
                m.at = m.trail.len() - 1;
            }
            m.hunt = None;
            // Se salió de la búsqueda entrando a una carpeta.
            let out = m.base.take().is_some();
            drop(m);
            if out {
                let _ = unsafe { SetWindowTextW(self.edit, None) };
                let _ = unsafe { ShowWindow(self.edit, SW_HIDE) };
            }
        }
        unsafe {
            // Mientras espera conserva su título, que es como la encuentran.
            if self.m.borrow().waiting.is_none() {
                let _ = SetWindowTextW(self.hwnd, PCWSTR(wide(&title).as_ptr()));
            }
            // El contenido va llegando: se cuenta unas cuantas veces y ya.
            self.m.borrow_mut().title = title;
            self.m.borrow_mut().count = (-1, 0);
            SetTimer(Some(self.hwnd), T_COUNT, 250, None);
            if asking {
                let _ = SetFocus(Some(self.edit));
            }
        }
        let pick = self.m.borrow_mut().pick.take();
        if let Some(p) = pick {
            self.select(&p, SVSI_SELECT.0);
        }
        self.lay();
        self.redraw();
    }

    fn select(&self, item: &IShellItem, how: i32) {
        unsafe {
            let (Ok(id), Ok(v)) = (SHGetIDListFromObject(item), self.browser().GetCurrentView::<IShellView>()) else { return };
            let flags = how | SVSI_DESELECTOTHERS.0 | SVSI_ENSUREVISIBLE.0 | SVSI_FOCUSED.0;
            let _ = v.SelectItem(ILFindLastID(id), flags as u32);
            CoTaskMemFree(Some(id as *const _));
        }
    }

    /// Cuántos hay y cuántos elegidos. Devuelve si cambió.
    fn count(&self) -> bool {
        let Some(v) = self.view() else { return false };
        let now = unsafe { (v.ItemCount(SVGIO_ALLVIEW).unwrap_or(0), v.ItemCount(SVGIO_SELECTION).unwrap_or(0)) };
        let taken = self.taken();
        let mut m = self.m.borrow_mut();
        let changed = (std::mem::replace(&mut m.count, now), std::mem::replace(&mut m.taken, taken.clone())) != (now, taken);
        drop(m);
        if changed {
            self.redraw();
        }
        changed
    }

    /// Lo que se elegiría ahora. Al elegir carpetas, sin ninguna marcada es la que se está viendo.
    fn taken(&self) -> Option<(String, String)> {
        let (what, _) = self.picking?;
        let one = || unsafe {
            let all = self.view()?.GetSelection(false).ok()?;
            if all.GetCount().ok()? == 1 { all.GetItemAt(0).ok() } else { None }
        };
        let item = one().filter(|i| suits(i, what)).or_else(|| self.m.borrow().crumbs.last().filter(|_| what.folder()).map(|c| c.1.clone()))?;
        let path = called(&item, SIGDN_FILESYSPATH);
        (!path.is_empty()).then(|| (called(&item, SIGDN_NORMALDISPLAY), path))
    }

    /// Doble clic, Enter o «Elegir». Devuelve `false` si la ventana no es para elegir.
    fn decide(&self) -> bool {
        let Some((what, _)) = self.picking else { return false };
        match (self.chosen_folder().filter(|_| !what.folder()), self.taken()) {
            (Some(i), _) => self.go(&i),
            (None, Some((_, path))) => {
                if let Some(d) = Path::new(&path).parent().filter(|_| what != Pick::App) {
                    let _ = fs::write(place_file(), d.to_string_lossy().as_bytes());
                }
                println!("{path}");
                self.run(Cmd::Close);
            }
            _ => {}
        }
        true
    }

    fn asked(&self) -> String {
        let mut buf = [0u16; 200];
        let n = unsafe { GetWindowTextW(self.edit, &mut buf) };
        String::from_utf16_lossy(&buf[..n as usize]).trim().into()
    }

    fn find(&self) {
        let q = self.asked();
        let (base, here) = {
            let m = self.m.borrow();
            (m.base.clone(), m.trail.get(m.at).cloned())
        };
        if q.is_empty() {
            if let Some(b) = base {
                self.m.borrow_mut().moving = true;
                self.go(&b);
            }
            return;
        }
        let Some(b) = base.or(here) else { return };
        if self.cfg.finder_find && self.hunt(&b, &q).is_some() {
            return;
        }
        let Ok(item) = named(&q, &b) else { return };
        {
            let mut m = self.m.borrow_mut();
            (m.base, m.asking) = (Some(b), true);
        }
        self.go(&item);
    }

    /// Busca recorriendo las carpetas, y los va poniendo en la lista según aparecen.
    fn hunt(&self, base: &IShellItem, q: &str) -> Option<()> {
        let path = PathBuf::from(called(base, SIGDN_FILESYSPATH));
        let roots = if path.is_absolute() {
            vec![path]
        } else if called(base, SIGDN_DESKTOPABSOLUTEPARSING).eq_ignore_ascii_case(COMPUTER) {
            let mask = unsafe { GetLogicalDrives() };
            (0..26).filter(|i| mask >> i & 1 == 1).map(|i| format!("{}:\\", (b'A' + i) as char)).filter(|r| unsafe { GetDriveTypeW(PCWSTR(wide(r).as_ptr())) } == 3).map(PathBuf::from).collect()
        } else {
            return None;
        };
        // Al seguir escribiendo se usa la misma lista: ni parpadea ni se pierde el cursor.
        let old = self.m.borrow_mut().hunt.take().map(|h| h.folder.clone());
        let folder = match old {
            Some(f) => f,
            None => self.blank()?,
        };
        let _ = unsafe { folder.RemoveAll() };
        let (stop, (out, found)) = (Arc::new(AtomicBool::new(false)), sync_channel(4096));
        swift::search(roots, q, stop.clone(), out);
        {
            let mut m = self.m.borrow_mut();
            m.base = Some(base.clone());
            m.asking = false;
            m.title = say!("Buscando “{q}”", "Searching “{q}”");
            m.hunt = Some(Hunt { stop, found, folder, n: 0, over: false });
        }
        unsafe {
            SetTimer(Some(self.hwnd), T_HUNT, 30, None);
            let _ = SetFocus(Some(self.edit));
        }
        self.redraw();
        Some(())
    }

    /// Cambia el visor por uno sin nada abierto. Devuelve el de antes.
    fn renew(&self) -> Option<IExplorerBrowser> {
        let mode = self.m.borrow().mode;
        let classic = classic(self.light);
        let (id, new) = viewer(self.hwnd, mode, classic).ok()?;
        self.id.set(id);
        let old = self.browser.replace(new);
        self.classic.set(classic);
        self.arrange();
        Some(old)
    }

    /// La lista de resultados no se entera del tema oscuro como las demás: se le pone a la vista y a su lista.
    /// El orden cuenta: primero el permiso a las dos, luego el tema, y al final el aviso. De otra forma sale blanca.
    // ponytail: la barra de desplazamiento sigue clara; ni el tema ni el permiso la cambian.
    fn darken(&self) {
        let Some(v) = self.view().filter(|_| !self.light) else { return };
        unsafe {
            let Ok(view) = v.cast::<IShellView>().and_then(|v| v.GetWindow()) else { return };
            let Ok(list) = FindWindowExW(Some(view), None, w!("DirectUIHWND"), None) else { return };
            if let Ok(p) = v.cast::<IVisualProperties>() {
                let _ = p.SetTheme(w!("DarkMode_ItemsView"), None);
                let _ = p.SetColor(VPCF_BACKGROUND, COLORREF(paper(false)));
                let _ = p.SetColor(VPCF_TEXT, COLORREF(0xffffff));
            }
            allow_dark(view);
            allow_dark(list);
            for h in [list, view] {
                let _ = windows::Win32::UI::Controls::SetWindowTheme(h, w!("DarkMode_Explorer"), None);
            }
            for h in [view, list] {
                SendMessageW(h, WM_THEMECHANGED, None, None);
            }
        }
    }

    /// Una lista vacía para los resultados. Windows solo la da en un visor que no haya abierto nada.
    fn blank(&self) -> Option<IResultsFolder> {
        let old = self.renew()?;
        self.m.borrow_mut().asking = true;
        unsafe {
            let folder = self.browser().FillFromObject(None, EBF_NODROPTARGET).ok().and_then(|_| self.view()?.GetFolder().ok());
            if folder.is_some() {
                let _ = old.Destroy();
                self.darken();
                self.lay();
            } else {
                self.m.borrow_mut().asking = false;
                // Sus avisos ya no vienen de la que se quita: se queda con el número nuevo, que nadie más usa.
                let _ = self.browser.replace(old).Destroy();
            }
            folder
        }
    }

    /// Pone en la lista lo que haya llegado, sin quedarse más de un momento.
    fn hunted(&self) {
        let start = Instant::now();
        while start.elapsed() < Duration::from_millis(12) {
            let (folder, path) = {
                let m = self.m.borrow();
                let Some(h) = m.hunt.as_ref().filter(|h| !h.over) else { break };
                match h.found.try_recv() {
                    Ok(p) if h.n < HUNTED => (h.folder.clone(), p),
                    Err(TryRecvError::Empty) => {
                        drop(m);
                        self.count();
                        return;
                    }
                    _ => break,
                }
            };
            if self.picking.is_some_and(|(w, _)| if w.folder() { !path.is_dir() } else { !w.fits(&path) }) {
                continue;
            }
            // Llamar a Windows puede volver a entrar aquí: sin nada prestado.
            if let Some(i) = parse(&path.to_string_lossy()) && unsafe { folder.AddItem(&i) }.is_ok() && let Some(h) = &mut self.m.borrow_mut().hunt {
                h.n += 1;
            }
        }
        self.count();
        if start.elapsed() < Duration::from_millis(12) {
            let _ = unsafe { KillTimer(Some(self.hwnd), T_HUNT) };
            let q = self.asked();
            let mut m = self.m.borrow_mut();
            let Some(h) = &mut m.hunt else { return };
            h.over = true;
            h.stop.store(true, Relaxed);
            m.title = say!("Resultados de “{q}”", "Results for “{q}”");
            drop(m);
            self.redraw();
        }
    }

    /// Pega lo copiado con varios hilos, si son muchos archivos. Si no, `false`: lo hace Windows.
    fn paste(&self) -> bool {
        let here = self.m.borrow().crumbs.last().map(|c| PathBuf::from(called(&c.1, SIGDN_FILESYSPATH)));
        let Some(here) = here.filter(|h| h.is_absolute()) else { return false };
        // Durante una búsqueda no hay una carpeta donde pegar.
        if self.m.borrow().copy.is_some() || self.m.borrow().base.is_some() {
            return false;
        }
        let Some(files) = copied(self.hwnd) else { return false };
        let copy = if swift::many(&files) {
            self.cfg.finder_copy.then(|| swift::paste(files, here))
        } else {
            self.cfg.finder_few.then(|| swift::few(&files, &here)).flatten().map(swift::start)
        };
        let Some(copy) = copy else { return false };
        {
            let mut m = self.m.borrow_mut();
            (m.copy, m.made) = (Some(copy), vec![]);
        }
        unsafe { SetTimer(Some(self.hwnd), T_COPY, 100, None) };
        self.redraw();
        true
    }

    /// Las propiedades de lo elegido o, sin nada elegido, de la carpeta. Si no es para la de aquí, `false`: la de Windows.
    fn props(&self) -> bool {
        let Some(v) = self.view().filter(|_| self.cfg.finder_props) else { return false };
        let path = match unsafe { v.ItemCount(SVGIO_SELECTION) }.unwrap_or(0) {
            0 => self.m.borrow().crumbs.last().map(|c| called(&c.1, SIGDN_FILESYSPATH)),
            1 => chosen(&v).map(|i| called(&i, SIGDN_FILESYSPATH)),
            _ => None,
        };
        path.is_some_and(|p| props::suits(Path::new(&p)) && spawn(&["--propiedades", &p]))
    }

    fn copying(&self) {
        self.redraw();
        let done = self.m.borrow().copy.clone().filter(|c| c.over.load(Relaxed));
        let Some(c) = done else { return };
        let _ = unsafe { KillTimer(Some(self.hwnd), T_COPY) };
        let made = std::mem::take(&mut *c.made.lock().unwrap());
        if !made.is_empty() {
            unsafe { SetTimer(Some(self.hwnd), T_UNDO, 10_000, None) };
        }
        {
            let mut m = self.m.borrow_mut();
            (m.copy, m.made, m.half) = (None, made, c.done.load(Relaxed) < c.total.load(Relaxed));
        }
        self.count();
        let failed = std::mem::take(&mut *c.failed.lock().unwrap());
        if let Some((path, why)) = failed.first() {
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            install::ask(&say!("No se pudieron copiar {}. El primero: {name}\n{why}", "{} could not be copied. The first one: {name}\n{why}", failed.len()), MB_ICONWARNING);
        }
        // La ventana ya se había cerrado: solo faltaba esto.
        if !unsafe { IsWindowVisible(self.hwnd) }.as_bool() {
            unsafe { PostQuitMessage(0) };
        }
    }

    /// La que esperaba pasa a ser una ventana normal.
    fn wake(&self) {
        let args = std::mem::take(&mut self.m.borrow_mut().asked);
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        // Si no era para aquí, sigue esperando.
        let Some((start, pick, from)) = wanted(&args) else { return };
        unsafe {
            let (mode, w, h) = saved();
            // Pudo conectarse una memoria desde que se preparó.
            let places = places();
            // Ya está en esa carpeta: Windows no avisaría de haber llegado.
            let there = self.m.borrow().trail.last().zip(start.as_ref()).is_some_and(|(a, b)| same(a, b));
            let title = {
                let mut m = self.m.borrow_mut();
                (m.waiting, m.from, m.mode, m.places) = (None, from.map(|h| (h, 0)), mode, places);
                if !there {
                    (m.trail, m.at) = (vec![], 0);
                    m.pick = pick.clone();
                }
                m.title.clone()
            };
            let _ = KillTimer(Some(self.hwnd), T_ALONE);
            let _ = SetWindowTextW(self.hwnd, PCWSTR(wide(&title).as_ptr()));
            if let Some(v) = self.view() {
                self.shape(&v);
            }
            let size = |v: i32| (v as f32 * self.s.get()) as i32;
            let area = App::screen();
            let _ = SetWindowPos(self.hwnd, None, 0, 0, size(w).min(area.right - area.left), size(h).min(area.bottom - area.top - size(60)), SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE);
            match (start, pick) {
                (Some(i), _) if !there => self.go(&i),
                (_, Some(p)) => self.select(&p, SVSI_SELECT.0),
                _ => {}
            }
            let _ = ShowWindow(self.hwnd, SW_SHOWNORMAL);
            shell::focus(self.hwnd);
            self.focus_list();
            if from.is_some() {
                SetTimer(Some(self.hwnd), T_ADOPT, 150, None);
            }
            // Cuando esta ya se pueda usar, otra queda esperando.
            SetTimer(Some(self.hwnd), T_NEXT, 1500, None);
        }
    }

    /// La crea y deja su nombre listo para escribirse.
    fn new_folder(&self) {
        let here = self.m.borrow().crumbs.last().map(|c| PathBuf::from(called(&c.1, SIGDN_FILESYSPATH)));
        let Some(here) = here.filter(|h| h.is_absolute()) else { return };
        let new = tr("Nueva carpeta", "New folder");
        let names = (1..1000).map(|i| if i == 1 { new.into() } else { format!("{new} {i}") });
        for path in names.map(|n| here.join(n)) {
            match fs::create_dir(&path) {
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
                Err(e) => {
                    install::ask(&say!("No se pudo crear la carpeta: {e}", "Could not create the folder: {e}"), MB_ICONWARNING);
                    return;
                }
                Ok(()) => {
                    let name = wide(&path.to_string_lossy());
                    unsafe { SHChangeNotify(SHCNE_MKDIR, SHCNF_PATHW | SHCNF_FLUSH, Some(name.as_ptr().cast()), None) };
                    // La lista se entera un momento después.
                    self.m.borrow_mut().fresh = parse(&path.to_string_lossy()).map(|i| (i, 0));
                    unsafe { SetTimer(Some(self.hwnd), T_NAME, 50, None) };
                    return;
                }
            }
        }
    }

    fn name_fresh(&self) {
        let fresh = self.m.borrow_mut().fresh.take();
        if let (Some((item, n)), Some(v)) = (fresh, self.view()) {
            let all = unsafe { v.ItemCount(SVGIO_ALLVIEW) }.unwrap_or(0);
            // Lo nuevo aparece al final.
            if (0..all).rev().any(|i| unsafe { v.GetItem::<IShellItem>(i) }.is_ok_and(|i| same(&i, &item))) {
                self.focus_list();
                self.select(&item, SVSI_EDIT.0);
            } else if n < 40 {
                self.m.borrow_mut().fresh = Some((item, n + 1));
                return;
            }
        }
        let _ = unsafe { KillTimer(Some(self.hwnd), T_NAME) };
        self.count();
    }

    fn run(&self, c: Cmd) {
        unsafe {
            match c {
                Cmd::Close => _ = PostMessageW(Some(self.hwnd), WM_CLOSE, WPARAM(0), LPARAM(0)),
                Cmd::Minimize => _ = ShowWindow(self.hwnd, SW_MINIMIZE),
                Cmd::Zoom => _ = ShowWindow(self.hwnd, if IsZoomed(self.hwnd).as_bool() { SW_RESTORE } else { SW_MAXIMIZE }),
                Cmd::Go(d) => {
                    let mut m = self.m.borrow_mut();
                    // En una búsqueda, atrás es volver a donde se buscaba.
                    let to = if m.base.is_some() && d < 0 { Some(m.at) } else { m.at.checked_add_signed(d) };
                    let Some((to, item)) = to.and_then(|t| Some((t, m.trail.get(t)?.clone()))) else { return };
                    (m.at, m.moving) = (to, true);
                    drop(m);
                    self.go(&item);
                }
                Cmd::Place(i) => {
                    let (item, path) = {
                        let m = self.m.borrow();
                        let Some(p) = m.places.get(i) else { return };
                        (p.item.clone(), p.path.clone())
                    };
                    if let Some(item) = item.or_else(|| parse(&path)) {
                        self.go(&item);
                    }
                }
                Cmd::Crumb(i) => {
                    let item = self.m.borrow().crumbs.get(i).map(|c| c.1.clone());
                    if let Some(item) = item {
                        self.go(&item);
                    }
                }
                Cmd::Mode(i) => {
                    self.m.borrow_mut().mode = i;
                    self.both(|| self.view().iter().for_each(|v| self.shape(v)));
                }
                Cmd::Tab(i) => {
                    if i != self.m.borrow().tab {
                        self.store();
                        self.show(i);
                    }
                }
                Cmd::Shut(i) => self.shut(i),
                Cmd::NewTab => {
                    let m = self.m.borrow();
                    let here = m.trail.get(m.at).cloned();
                    drop(m);
                    here.iter().for_each(|i| self.open_tab(i));
                }
                Cmd::Split => {
                    let split = self.other.borrow().is_some();
                    if split { self.drop_half(!self.right.get()) } else { self.split() }
                }
                Cmd::Half(right) => {
                    if right != self.right.get() {
                        self.turn();
                    }
                    self.focus_list();
                }
                Cmd::Drop(right) => self.drop_half(right),
                Cmd::NewFolder => self.new_folder(),
                Cmd::Find => {
                    let _ = ShowWindow(self.edit, SW_SHOW);
                    let _ = SetFocus(Some(self.edit));
                    SendMessageW(self.edit, windows::Win32::UI::Controls::EM_SETSEL, Some(WPARAM(0)), Some(LPARAM(-1)));
                }
                Cmd::Clear => {
                    let _ = SetWindowTextW(self.edit, None);
                    let _ = ShowWindow(self.edit, SW_HIDE);
                    self.focus_list();
                }
                Cmd::Route if self.cfg.finder_path => {
                    let here = self.m.borrow().crumbs.last().map(|c| called(&c.1, SIGDN_FILESYSPATH)).unwrap_or_default();
                    let _ = SetWindowTextW(self.route, PCWSTR(wide(&here).as_ptr()));
                    let _ = ShowWindow(self.route, SW_SHOW);
                    let _ = SetFocus(Some(self.route));
                    SendMessageW(self.route, windows::Win32::UI::Controls::EM_SETSEL, Some(WPARAM(0)), Some(LPARAM(-1)));
                }
                Cmd::Route => {}
                Cmd::Stop => self.m.borrow().copy.iter().for_each(|c| c.cancel()),
                Cmd::Undo => {
                    let made = std::mem::take(&mut self.m.borrow_mut().made);
                    if !made.is_empty() {
                        swift::undo(made);
                    }
                    self.redraw();
                }
                Cmd::Open => {}
                Cmd::Take => _ = self.decide(),
            }
        }
        self.redraw();
    }

    /// Va a la ruta escrita. Un archivo queda elegido en su carpeta; si no existe, suena y se puede corregir.
    fn travel(&self) {
        let mut buf = [0u16; 1024];
        let n = unsafe { GetWindowTextW(self.route, &mut buf) };
        let text = String::from_utf16_lossy(&buf[..n as usize]);
        // Como en Windows, también vale %appdata%.
        let mut full = [0u16; 2048];
        let n = unsafe { windows::Win32::System::Environment::ExpandEnvironmentStringsW(PCWSTR(wide(text.trim().trim_matches('"')).as_ptr()), Some(&mut full)) } as usize;
        let text = String::from_utf16_lossy(&full[..n.clamp(1, full.len()) - 1]);
        let file = Path::new(&text).is_file();
        let to = if file { Path::new(&text).parent().map(|p| p.to_string_lossy().into_owned()) } else { Some(text.clone()) };
        let Some(item) = to.filter(|t| !t.is_empty()).and_then(|t| parse(&t)) else {
            let _ = unsafe { windows::Win32::System::Diagnostics::Debug::MessageBeep(MB_ICONWARNING) };
            return;
        };
        if file {
            self.m.borrow_mut().pick = parse(&text);
        }
        self.focus_list();
        self.go(&item);
    }

    fn focus_list(&self) {
        if let Ok(v) = unsafe { self.browser().GetCurrentView::<IShellView>() } {
            let _ = unsafe { v.UIActivate(SVUIA_ACTIVATE_FOCUS.0 as u32) };
        }
    }

    /// Atajos propios, y después los de Windows (F2, Supr, Ctrl+C…). Devuelve
    /// si la tecla ya quedó atendida.
    fn key(&self, msg: &MSG) -> bool {
        let writing = unsafe { GetFocus() } == self.edit;
        if msg.hwnd == self.route && msg.message == WM_KEYDOWN {
            match VIRTUAL_KEY(msg.wParam.0 as u16) {
                VK_RETURN => self.travel(),
                VK_ESCAPE => self.focus_list(),
                _ => return false,
            }
            return true;
        }
        if msg.message == WM_KEYDOWN || msg.message == WM_SYSKEYDOWN {
            let held = |k: VIRTUAL_KEY| unsafe { GetKeyState(k.0 as i32) } < 0;
            let (ctrl, shift, alt) = (held(VK_CONTROL), held(VK_SHIFT), held(VK_MENU));
            // Los nombres también se escriben en un campo de texto.
            let naming = writing || shell::class_is(msg.hwnd, w!("Edit"));
            let key = VIRTUAL_KEY(msg.wParam.0 as u16);
            if (VK_0.0..=VK_Z.0).contains(&key.0) {
                WROTE.set(msg.time);
            }
            let cmd = match key {
                VK_SPACE if self.cfg.look && !naming && !ctrl && !shift && !alt && msg.time.wrapping_sub(WROTE.get()) > 900 => {
                    // Dejarla pulsada no la abre y cierra sin parar.
                    if msg.lParam.0 & 1 << 30 == 0 {
                        look::toggle(self.hwnd, || this()?.view());
                    }
                    return true;
                }
                VK_ESCAPE if !naming && look::close() => return true,
                VK_LEFT if alt => Cmd::Go(-1),
                VK_RIGHT if alt => Cmd::Go(1),
                VK_UP if alt => {
                    let n = self.m.borrow().crumbs.len();
                    if n < 2 {
                        return true;
                    }
                    Cmd::Crumb(n - 2)
                }
                VK_F if ctrl && !alt => Cmd::Find,
                VK_L if ctrl && !alt => Cmd::Route,
                VK_W if ctrl && shift => Cmd::Close,
                VK_W if ctrl && !alt => Cmd::Shut(self.m.borrow().tab),
                VK_T if ctrl && !alt => Cmd::NewTab,
                VK_TAB if ctrl => {
                    let m = self.m.borrow();
                    let n = m.tabs.len();
                    Cmd::Tab((m.tab + if shift { n - 1 } else { 1 }) % n)
                }
                VK_V if ctrl && !shift && !alt && !naming && self.paste() => return true,
                VK_RETURN if alt && !ctrl && !naming && self.props() => return true,
                VK_D if ctrl && shift => Cmd::Split,
                VK_F6 if self.other.borrow().is_some() => Cmd::Half(!self.right.get()),
                VK_N if ctrl && shift => Cmd::NewFolder,
                VK_N if ctrl && !alt && self.picking.is_none() => {
                    let here = self.m.borrow().crumbs.last().map(|c| called(&c.1, SIGDN_DESKTOPABSOLUTEPARSING));
                    spawn(&here.iter().map(String::as_str).collect::<Vec<_>>());
                    return true;
                }
                k @ (VK_1 | VK_2 | VK_3) if ctrl && !alt => Cmd::Mode((k.0 - VK_1.0) as usize),
                VK_ESCAPE if writing => Cmd::Clear,
                VK_ESCAPE if self.picking.is_some() && !naming => Cmd::Close,
                VK_RETURN | VK_DOWN if writing => {
                    self.focus_list();
                    return true;
                }
                VK_BACK if !naming => Cmd::Go(-1),
                // Aquí la lista de Windows no hace nada con Enter.
                VK_RETURN if !naming && !ctrl && !shift && !alt => {
                    // Al elegir carpetas, Enter entra en la marcada: para quedarse con ella está el botón.
                    if self.picking.is_some_and(|(w, _)| !w.folder()) && self.decide() {
                        return true;
                    }
                    match self.chosen_folder() {
                        Some(i) => self.go(&i),
                        None if self.unpack(false) => {}
                        None => _ = self.view().map(|v| unsafe { v.InvokeVerbOnSelection(None) }),
                    }
                    return true;
                }
                _ => return !writing && self.native_key(msg),
            };
            self.run(cmd);
            return true;
        }
        !writing && self.native_key(msg)
    }

    fn native_key(&self, msg: &MSG) -> bool {
        // El método con nombre no distingue "atendida" de "no era para mí".
        self.browser().cast::<IInputObject>().is_ok_and(|i| unsafe { (Interface::vtable(&i).TranslateAcceleratorIO)(i.as_raw(), msg) } == S_OK)
    }

    /// Reemplaza a una ventana del Explorador: si traía algo elegido ("mostrar
    /// en carpeta"), aquí también queda elegido. Después la cierra.
    fn adopt(&self) {
        let Some((h, n)) = self.m.borrow().from else { return };
        let chosen = view_of(h).and_then(|v| unsafe { v.GetSelection(false).ok()?.GetItemAt(0).ok() });
        if chosen.is_none() && n < 8 && unsafe { IsWindow(Some(h)) }.as_bool() {
            self.m.borrow_mut().from = Some((h, n + 1));
            return;
        }
        self.m.borrow_mut().from = None;
        unsafe {
            let _ = KillTimer(Some(self.hwnd), T_ADOPT);
            let _ = PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0));
        }
        if let Some(i) = chosen {
            self.select(&i, SVSI_SELECT.0);
        }
    }

    fn paint(&self) {
        unsafe {
            let mut ps = PAINTSTRUCT::default();
            let dc = BeginPaint(self.hwnd, &mut ps);
            let (w, h) = self.client();
            // El lienzo solo existe mientras se pinta: no ocupa memoria en reposo.
            if let (Some((from, bmp, px)), Ok(mut m)) = (shell::dib(w, h), self.m.try_borrow_mut()) {
                let px = std::slice::from_raw_parts_mut(px, (w * h) as usize);
                match &*self.back.borrow() {
                    Some(p) => spread(p, px, (0, 0, w), (w, h)),
                    None => px.fill(0xff000000 | self.paper()),
                }
                let mut texts = std::mem::take(&mut m.texts);
                if texts.len() > 150 {
                    texts.clear();
                }
                let fg = ink(self.paper());
                let mut ui = Ui { c: Canvas { w, h, px }, s: self.s.get(), texts: &mut texts, zones: vec![], mouse: m.mouse, cfg: &self.cfg, fg, card: 0, veil: 1.0, y: 0.0, a: 1.0, press: None, deep: None };
                let look = Look { active: GetForegroundWindow() == self.hwnd, zoomed: IsZoomed(self.hwnd).as_bool(), typing: IsWindowVisible(self.edit).as_bool(), routing: IsWindowVisible(self.route).as_bool(), picking: self.picking.map(|p| p.0), photo: self.back.borrow().is_some(), split: self.other.borrow().as_ref().map(|o| (self.right.get(), o.title.clone())), side: if self.light { 0xeaeaee } else { 0x2a2a2d } };
                ui.finder(&m, w as f32 / self.s.get(), h as f32 / self.s.get(), &look);
                let zones = ui.zones;
                m.zones = zones;
                m.texts = texts;
                let r = ps.rcPaint;
                let _ = BitBlt(dc, r.left, r.top, r.right - r.left, r.bottom - r.top, Some(from), r.left, r.top, SRCCOPY);
                let _ = DeleteDC(from);
                let _ = DeleteObject(bmp.into());
            }
            let _ = EndPaint(self.hwnd, &ps);
        }
    }

    fn hit(&self, p: (f32, f32)) -> Option<Cmd> {
        let m = self.m.borrow();
        m.zones.iter().rfind(|z| inside(&z.0, p)).and_then(|z| if let Do::Finder(c) = z.1 { Some(c) } else { None })
    }

    fn event(&self, msg: u32, wp: WPARAM, lp: LPARAM) -> Option<LRESULT> {
        let point = || ((lp.0 as i16) as f32, ((lp.0 >> 16) as i16) as f32);
        unsafe {
            match msg {
                WM_PAINT => self.paint(),
                WM_ERASEBKGND => return Some(LRESULT(1)),
                WM_SIZE if wp.0 as u32 != SIZE_MINIMIZED => self.arrange(),
                WM_NCCALCSIZE if wp.0 != 0 => return Some(frame(self.hwnd, wp, lp)),
                WM_NCHITTEST => return Some(grip(self.hwnd, wp, lp, self.px(TOP), |p| self.hit(p).is_some())),
                WM_GETMINMAXINFO => {
                    let i = &mut *(lp.0 as *mut MINMAXINFO);
                    i.ptMinTrackSize = POINT { x: self.px(if self.other.borrow().is_some() { 860.0 } else { 776.0 }), y: self.px(380.0) };
                }
                WM_ACTIVATE => {
                    self.redraw();
                    return None;
                }
                WM_SETFOCUS => self.focus_list(),
                WM_MOUSEMOVE => {
                    track_leave(self.hwnd);
                    let (old, new) = (self.m.borrow().mouse, point());
                    self.m.borrow_mut().mouse = new;
                    if self.hit(old) != self.hit(new) {
                        self.redraw();
                    }
                }
                WM_MOUSELEAVE => {
                    self.m.borrow_mut().mouse = (-1.0, -1.0);
                    self.redraw();
                }
                WM_LBUTTONDOWN => self.m.borrow_mut().press = self.hit(point()),
                WM_LBUTTONUP => {
                    let press = self.m.borrow_mut().press.take();
                    if let Some(c) = press.filter(|&c| self.hit(point()) == Some(c)) {
                        self.run(c);
                    }
                }
                WM_MBUTTONUP => {
                    if let Some(c) = self.hit(point()) {
                        self.wheel(c);
                    }
                }
                WM_COMMAND if lp.0 == self.edit.0 as isize => match (wp.0 >> 16) as u32 {
                    EN_CHANGE => _ = SetTimer(Some(self.hwnd), T_FIND, 350, None),
                    EN_KILLFOCUS if self.asked().is_empty() => {
                        let _ = ShowWindow(self.edit, SW_HIDE);
                        self.redraw();
                    }
                    _ => {}
                },
                WM_COMMAND if lp.0 == self.route.0 as isize && (wp.0 >> 16) as u32 == EN_KILLFOCUS => {
                    let _ = ShowWindow(self.route, SW_HIDE);
                    self.redraw();
                }
                WM_COPYDATA => {
                    let d = &*(lp.0 as *const COPYDATASTRUCT);
                    // El comprimido ya está abierto. Solo se va a una carpeta que exista.
                    if d.dwData == unzip::GO && !d.lpData.is_null() && d.cbData < 1 << 16 {
                        let path = shell::text_of(std::slice::from_raw_parts(d.lpData.cast::<u16>(), d.cbData as usize / 2));
                        let item = parse(&path).filter(|_| Path::new(&path).is_dir());
                        item.iter().for_each(|i| self.go(i));
                        return Some(LRESULT(item.is_some() as isize));
                    }
                    // Con otros ajustes ya no sirve: que se abra una nueva, y esta se va.
                    let mine = self.m.borrow().waiting.as_ref().is_some_and(|w| *w == settings()) && is_light(&self.cfg) == self.light;
                    if d.dwData != 1 || !mine || !self.m.borrow().asked.is_empty() {
                        let old = self.m.borrow().waiting.is_some() && !mine;
                        if old {
                            let _ = PostMessageW(Some(self.hwnd), WM_CLOSE, WPARAM(0), LPARAM(0));
                        }
                        return Some(LRESULT(0));
                    }
                    let text = std::slice::from_raw_parts(d.lpData.cast::<u16>(), d.cbData as usize / 2);
                    self.m.borrow_mut().asked = shell::text_of(text).split('\n').map(String::from).collect();
                    let _ = PostMessageW(Some(self.hwnd), WM_TAKE, WPARAM(0), LPARAM(0));
                    return Some(LRESULT(1));
                }
                WM_TAKE => self.wake(),
                WM_BACK if wp.0 == 1 => _ = SetTimer(Some(self.hwnd), T_BACK, 150, None),
                WM_BACK => {
                    if let Some(p) = READY.lock().unwrap().take() {
                        self.back.replace(Some(p));
                    }
                    self.both(|| self.lay());
                    self.redraw();
                }
                WM_TIMER => match wp.0 {
                    T_HUNT => self.hunted(),
                    T_COPY => self.copying(),
                    T_NEXT => {
                        let _ = KillTimer(Some(self.hwnd), T_NEXT);
                        if self.cfg.finder_ready && waiting().is_none() && FindWindowW(w!("Dockito"), None).is_ok() {
                            start(&["--espera"]);
                        }
                    }
                    // El dock se cerró de golpe: sin él, esta no hace falta.
                    T_ALONE => {
                        if FindWindowW(w!("Dockito"), None).is_err() {
                            PostQuitMessage(0);
                        }
                    }
                    T_COUNT => {
                        if !self.count() {
                            let _ = KillTimer(Some(self.hwnd), T_COUNT);
                        }
                    }
                    T_FIND => {
                        let _ = KillTimer(Some(self.hwnd), T_FIND);
                        self.find();
                    }
                    T_NAME => self.name_fresh(),
                    T_UNDO => {
                        let _ = KillTimer(Some(self.hwnd), T_UNDO);
                        self.m.borrow_mut().made.clear();
                        self.redraw();
                    }
                    T_BACK => {
                        let _ = KillTimer(Some(self.hwnd), T_BACK);
                        self.dress();
                    }
                    _ => self.adopt(),
                },
                WM_CTLCOLOREDIT => {
                    let dc = HDC(wp.0 as *mut _);
                    let swap = |c: u32| COLORREF((c & 255) << 16 | c & 0xff00 | c >> 16 & 255);
                    SetTextColor(dc, swap(ink(self.paper())));
                    SetBkColor(dc, swap(field(self.light)));
                    return Some(LRESULT(self.brush.0 as isize));
                }
                WM_DPICHANGED => {
                    self.s.set((wp.0 & 0xffff) as f32 / 96.0);
                    self.set_font();
                    let r = &*(lp.0 as *const RECT);
                    let _ = SetWindowPos(self.hwnd, None, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE);
                    self.arrange();
                }
                // Se conectó o se quitó una memoria USB.
                WM_DEVICECHANGE => {
                    let new = places();
                    self.m.borrow_mut().places = new;
                    self.redraw();
                }
                WM_CLOSE if self.m.borrow().waiting.is_some() => {
                    self.both(|| _ = self.browser().Destroy());
                    PostQuitMessage(0);
                }
                WM_CLOSE if let Some((_, over)) = self.picking => {
                    // Primero se le devuelve el turno a la de abajo: si no, Windows pondría otra delante.
                    if !over.is_invalid() {
                        let _ = windows::Win32::UI::Input::KeyboardAndMouse::EnableWindow(over, true);
                        let _ = SetForegroundWindow(over);
                    }
                    let _ = ShowWindow(self.hwnd, SW_HIDE);
                    self.both(|| _ = self.browser().Destroy());
                    PostQuitMessage(0);
                }
                WM_CLOSE => {
                    let mut p = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
                    let _ = GetWindowPlacement(self.hwnd, &mut p);
                    let r = p.rcNormalPosition;
                    let _ = fs::write(notes(), format!("{} {} {}", self.m.borrow().mode, self.dip(r.right - r.left), self.dip(r.bottom - r.top)));
                    let _ = ShowWindow(self.hwnd, SW_HIDE);
                    if let Some((h, _)) = self.m.borrow().from {
                        let _ = PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0));
                    }
                    // Una copia a medias termina antes, ya sin ventana.
                    if self.m.borrow().copy.is_none() {
                        self.both(|| _ = self.browser().Destroy());
                        PostQuitMessage(0);
                    }
                }
                _ => return None,
            }
        }
        Some(LRESULT(0))
    }

    fn dip(&self, v: i32) -> i32 {
        (v as f32 / self.s.get()) as i32
    }
}

/// Respuesta a `WM_NCCALCSIZE`: solo se quita la franja del título; los bordes
/// invisibles de los lados siguen siendo los de Windows.
pub fn frame(h: HWND, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        let p = &mut *(lp.0 as *mut NCCALCSIZE_PARAMS);
        let top = p.rgrc[0].top;
        let r = DefWindowProcW(h, WM_NCCALCSIZE, wp, lp);
        let dpi = GetDpiForWindow(h);
        let extra = GetSystemMetricsForDpi(SM_CYSIZEFRAME, dpi) + GetSystemMetricsForDpi(SM_CXPADDEDBORDER, dpi);
        p.rgrc[0].top = top + if IsZoomed(h).as_bool() { extra } else { 0 };
        r
    }
}

/// Respuesta a `WM_NCHITTEST`: los `bar` píxeles de arriba sirven de título,
/// menos donde haya un botón.
pub fn grip(h: HWND, wp: WPARAM, lp: LPARAM, bar: i32, button: impl Fn((f32, f32)) -> bool) -> LRESULT {
    unsafe {
        let r = DefWindowProcW(h, WM_NCHITTEST, wp, lp);
        if r.0 != HTCLIENT as isize {
            return r;
        }
        let mut p = POINT { x: (lp.0 as i16) as i32, y: ((lp.0 >> 16) as i16) as i32 };
        let _ = windows::Win32::Graphics::Gdi::ScreenToClient(h, &mut p);
        let code = if p.y < bar / 10 && !IsZoomed(h).as_bool() {
            HTTOP
        } else if p.y < bar && !button((p.x as f32, p.y as f32)) {
            HTCAPTION
        } else {
            HTCLIENT
        };
        LRESULT(code as isize)
    }
}

/// Las listas de Windows solo se ponen oscuras si el proceso lo pide antes de
/// crearlas. `SetPreferredAppMode` no tiene nombre público: es el 135.
pub fn dark_lists(light: bool) {
    if let Some(f) = shell::function(w!("uxtheme.dll"), PCSTR(std::ptr::without_provenance(135))) {
        unsafe { std::mem::transmute::<unsafe extern "system" fn() -> isize, unsafe extern "system" fn(i32) -> i32>(f)(if light { 3 } else { 2 }) };
    }
}

/// `AllowDarkModeForWindow` no tiene nombre público: es el 133.
fn allow_dark(h: HWND) {
    if let Some(f) = shell::function(w!("uxtheme.dll"), PCSTR(std::ptr::without_provenance(133))) {
        unsafe { std::mem::transmute::<unsafe extern "system" fn() -> isize, unsafe extern "system" fn(HWND, bool) -> bool>(f)(h, true) };
    }
}

pub fn is_light(cfg: &Config) -> bool {
    match cfg.theme.as_str() {
        "claro" => true,
        "oscuro" => false,
        _ => shell::light_theme(),
    }
}

/// Un punto pintado sobre `base`, como si detrás estuviera `back`. Mientras más distinto de `base`, menos la deja ver.
fn through(c: u32, base: u32, back: u32) -> u32 {
    let c = c & 0xffffff;
    if c == base {
        return back;
    }
    let at = |v: u32, s: u32| (v >> s & 255) as i32;
    let far = [16, 8, 0].iter().map(|&s| (at(c, s) - at(base, s)).abs()).max().unwrap_or(0);
    let k = (96 - far).max(0);
    [16, 8, 0].iter().fold(0xff, |v, &s| v << 8 | (at(c, s) + (at(back, s) - at(base, s)) * k / 96).clamp(0, 255) as u32)
}

/// Pone la foto en `px`, que empieza en (x, y) y tiene `wide` de ancho, como si la foto llenara `(w, h)`.
fn spread(p: &Photo, px: &mut [u32], (x, y, wide): (i32, i32, i32), (w, h): (i32, i32)) {
    let (from, pw, ph) = p.grid();
    let (w, h) = (w.max(1) as usize, h.max(1) as usize);
    for (j, row) in px.chunks_exact_mut(wide.max(1) as usize).enumerate() {
        let line = ((y as usize + j) * ph / h).min(ph - 1) * pw;
        for (i, c) in row.iter_mut().enumerate() {
            *c = 0xff000000 | from[line + ((x as usize + i) * pw / w).min(pw - 1)];
        }
    }
}

/// Color de la lista de Windows, para que no se note dónde empieza.
fn paper(light: bool) -> u32 {
    if light { 0xffffff } else { 0x191919 }
}

/// Dónde acaba la barra de arriba, con la franja de la ruta si se usa.
fn under(cfg: &Config) -> f32 {
    if cfg.finder_path { TOP + BAR } else { TOP }
}

fn field(light: bool) -> u32 {
    if light { 0xeeeef0 } else { 0x2c2c2f }
}

/// Vista y tamaño de la última ventana que se cerró.
fn notes() -> PathBuf {
    shell::dir().join("finder.txt")
}

/// Dónde se eligió algo la última vez.
fn place_file() -> PathBuf {
    shell::dir().join("finder-elegir.txt")
}

/// Si esa carpeta es de un comprimido abierto: dónde empieza, y el archivo de donde salió.
fn origin(path: &Path) -> Option<(PathBuf, PathBuf)> {
    let house = unpack::house();
    let mut inside = path.strip_prefix(&house).ok()?.components();
    let (id, name) = (inside.next()?, inside.next()?);
    let from = fs::read_to_string(house.join(id).join("origen")).ok()?;
    Some((house.join(id).join(name), from.into()))
}

fn is_folder(i: &IShellItem) -> bool {
    unsafe { i.GetAttributes(SFGAO_FOLDER) }.is_ok_and(|a| a == SFGAO_FOLDER)
}

/// Si sirve para lo que se está eligiendo.
fn suits(i: &IShellItem, what: Pick) -> bool {
    let path = called(i, SIGDN_FILESYSPATH);
    if what.folder() { is_folder(i) && Path::new(&path).is_dir() } else { what.fits(Path::new(&path)) }
}

/// Cómo se dejó la última: vista, ancho y alto.
fn saved() -> (usize, i32, i32) {
    let saved: Vec<i32> = fs::read_to_string(notes()).unwrap_or_default().split(' ').filter_map(|n| n.parse().ok()).collect();
    match saved[..] {
        [m, w, h] => (m.clamp(0, 2) as usize, w.clamp(776, 4000), h.clamp(380, 3000)),
        _ => (0, 980, 620),
    }
}

/// Los archivos copiados con Ctrl + C. Si se cortaron, nada: moverlos es cosa de Windows.
fn copied(owner: HWND) -> Option<Vec<PathBuf>> {
    unsafe {
        let effect = RegisterClipboardFormatW(w!("Preferred DropEffect"));
        OpenClipboard(Some(owner)).ok()?;
        let how = GetClipboardData(effect).ok().and_then(|h| {
            let p = GlobalLock(HGLOBAL(h.0)).cast::<u32>();
            let v = (!p.is_null()).then(|| *p);
            let _ = GlobalUnlock(HGLOBAL(h.0));
            v
        });
        let files = GetClipboardData(15).ok().map(|h| names(HDROP(h.0)));
        let _ = CloseClipboard();
        // Copiar es 1 y mover, 2.
        files.filter(|f| !f.is_empty() && how.is_none_or(|h| h & 3 == 1)).map(|f| f.into_iter().map(PathBuf::from).collect())
    }
}

/// La lista de Windows pinta primero aquí, y sale a la pantalla ya con la foto detrás.
unsafe extern "system" fn behind(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM, _: usize, _: usize) -> LRESULT {
    unsafe {
        let Some(f) = this().filter(|f| f.under.get().is_some()) else { return DefSubclassProc(h, msg, wp, lp) };
        // La columna por la que se ordena la llenaría de blanco.
        if msg == WM_PAINT && f.classic.get() && SendMessageW(h, LVM_GETSELECTEDCOLUMN, None, None).0 as i32 != -1 {
            SendMessageW(h, LVM_SETSELECTEDCOLUMN, Some(WPARAM(usize::MAX)), None);
            let _ = InvalidateRect(Some(h), None, false);
        }
        let Some(f) = Some(f).filter(|f| msg == WM_PAINT && !f.classic.get()) else { return DefSubclassProc(h, msg, wp, lp) };
        let mut c = RECT::default();
        let _ = GetClientRect(h, &mut c);
        let Some((dc, bmp, px)) = shell::dib(c.right, c.bottom) else { return DefSubclassProc(h, msg, wp, lp) };
        let mut ps = PAINTSTRUCT::default();
        let to = BeginPaint(h, &mut ps);
        let r = ps.rcPaint;
        if f.under.get() != Some(UNSEEN) {
            IntersectClipRect(dc, r.left, r.top, r.right, r.bottom);
        }
        DefSubclassProc(h, WM_PRINTCLIENT, WPARAM(dc.0 as usize), LPARAM((PRF_CLIENT | PRF_ERASEBKGND) as isize));
        let _ = GdiFlush();
        f.reveal(h, std::slice::from_raw_parts_mut(px, (c.right * c.bottom) as usize), c.right, &r);
        let _ = BitBlt(to, r.left, r.top, r.right - r.left, r.bottom - r.top, Some(dc), r.left, r.top, SRCCOPY);
        let _ = EndPaint(h, &ps);
        let _ = DeleteDC(dc);
        let _ = DeleteObject(bmp.into());
        LRESULT(0)
    }
}

/// La lista de archivos de Windows, sin nada abierto todavía.
fn viewer(hwnd: HWND, mode: usize, classic: bool) -> Result<(u32, IExplorerBrowser)> {
    static NEXT: AtomicU32 = AtomicU32::new(1);
    let id = NEXT.fetch_add(1, Relaxed);
    unsafe {
        let b: IExplorerBrowser = CoCreateInstance(&ExplorerBrowser, None, CLSCTX_INPROC_SERVER)?;
        b.SetOptions(EBO_NOBORDER | EBO_NOTRAVELLOG)?;
        if classic {
            b.cast::<IFolderViewOptions>()?.SetFolderViewOptions(FVO_VISTALAYOUT, FVO_VISTALAYOUT)?;
        }
        let fs = FOLDERSETTINGS { ViewMode: MODES[mode].1.0 as u32, fFlags: (FWF_NOCLIENTEDGE.0 | FWF_SHOWSELALWAYS.0 | FWF_NOHEADERINALLVIEWS.0) as u32 };
        b.Initialize(hwnd, &RECT { right: 100, bottom: 100, ..Default::default() }, Some(&fs))?;
        let events: IExplorerBrowserEvents = Events(id).into();
        b.Advise(&events)?;
        let site: IServiceProvider = Site.into();
        b.cast::<IObjectWithSite>()?.SetSite(&site)?;
        Ok((id, b))
    }
}

unsafe extern "system" fn list_proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM, _: usize, _: usize) -> LRESULT {
    if msg == WM_CONTEXTMENU && this().is_some_and(|f| f.context(lp)) {
        return LRESULT(0);
    }
    unsafe { DefSubclassProc(h, msg, wp, lp) }
}

extern "system" fn proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let done = this().filter(|f| f.hwnd == h).and_then(|f| f.event(msg, wp, lp));
    done.unwrap_or_else(|| unsafe { DefWindowProcW(h, msg, wp, lp) })
}

/// `--elegir qué ventana`: escribe en la salida lo elegido. Si algo falla, quien la abrió usa la de Windows.
fn choose(kind: &str, over: &str) {
    let what = kind.parse().ok().and_then(|i: usize| Pick::ALL.get(i).copied());
    let over = HWND(over.parse::<isize>().unwrap_or_default() as *mut _);
    let start = match what {
        Some(Pick::App) => parse("shell:Common Programs"),
        Some(w) => {
            let last = fs::read_to_string(place_file()).ok().filter(|p| Path::new(p).is_dir());
            let usual = match w { Pick::Photo | Pick::Icon => &FOLDERID_Pictures, Pick::Video => &FOLDERID_Videos, _ => &FOLDERID_Documents };
            last.and_then(|p| parse(&p)).or_else(|| unsafe { SHGetKnownFolderItem(usual, KF_FLAG_DEFAULT, None) }.ok())
        }
        None => None,
    };
    if start.is_none() || open_window(start, None, None, false, what.map(|w| (w, over))).is_err() {
        std::process::exit(1);
    }
    listen();
}

/// `--finder [carpeta | --ver archivo | --de ventana | --vista ventana | --propiedades ruta | --quien ruta | --abre ruta ventana [aqui]]`
pub fn run() {
    let args: Vec<String> = std::env::args().skip(2).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let _ = unsafe { OleInitialize(None) };
    if let ["--vista", h] = args[..] {
        return look::run(HWND(h.parse::<isize>().unwrap_or_default() as *mut _));
    }
    if let ["--propiedades", path] = args[..] {
        return props::run(path);
    }
    if let ["--quien", path] = args[..] {
        return held::run(path);
    }
    if let ["--abre", path, back, ref more @ ..] = args[..] {
        return unzip::run(path, back, more == ["aqui"]);
    }
    if let ["--elegir", kind, over] = args[..] {
        return choose(kind, over);
    }
    let wait = args[..] == ["--espera"];
    // Windows abre una carpeta con este .exe: si hay una lista, es más rápido dársela.
    if !wait && hand(&args) {
        return;
    }
    let Some((start, pick, from)) = wanted(if wait { &[] } else { &args }) else { return };
    if open_window(start, pick, from, wait, None).is_err() {
        return from.into_iter().for_each(give_back);
    }
    std::thread::spawn(|| unpack::tidy(Duration::from_secs(86_400)));
    listen();
}

/// Qué carpeta abrir, qué dejar elegido y a qué ventana del Explorador reemplaza.
type Wanted = (Option<IShellItem>, Option<IShellItem>, Option<HWND>);

/// `None` si la ventana del Explorador no era de carpetas: se le devuelve.
fn wanted(args: &[&str]) -> Option<Wanted> {
    let (mut from, mut pick) = (None, None);
    let start = match args[..] {
        ["--de", h] => {
            let h = HWND(h.parse::<isize>().unwrap_or_default() as *mut _);
            let Some(i) = folder_of(h) else {
                give_back(h);
                return None;
            };
            from = Some(h);
            Some(i)
        }
        ["--ver", path] => {
            pick = parse(path);
            pick.as_ref().and_then(|p| unsafe { p.GetParent() }.ok())
        }
        [path, ..] => {
            // Windows pasa la raíz como "C:\", y esa comilla escapada llega como parte del nombre.
            let path = path.replace('"', "\\");
            let path = path.trim();
            let item = parse(&path);
            if item.as_ref().is_some_and(is_panel) {
                let _ = std::process::Command::new("explorer.exe").arg(path).spawn();
                return None;
            }
            item.filter(|i| unsafe { i.GetAttributes(SFGAO_FOLDER) }.is_ok_and(|a| a == SFGAO_FOLDER))
        }
        [] => None,
    };
    let start = start.or_else(|| unsafe { SHGetKnownFolderItem(&FOLDERID_Documents, KF_FLAG_DEFAULT, None) }.ok());
    Some((start, pick, from))
}

fn listen() {
    let mut msg = MSG::default();
    while unsafe { GetMessageW(&mut msg, None, 0, 0) }.as_bool() {
        let Some(f) = this() else { break };
        // Con la rueda sobre una carpeta de la lista: se elige como con un clic normal,
        // y se abre en otra pestaña.
        let wheel = [WM_MBUTTONDOWN, WM_MBUTTONUP].contains(&msg.message) && msg.hwnd != f.hwnd && !look::owns(msg.hwnd);
        let up = msg.message == WM_MBUTTONUP;
        if [WM_LBUTTONDOWN, WM_RBUTTONDOWN, WM_MBUTTONDOWN].contains(&msg.message) && msg.hwnd != f.hwnd {
            f.touch(msg.hwnd);
        }
        if wheel {
            (msg.message, msg.wParam) = if up { (WM_LBUTTONUP, WPARAM(0)) } else { (WM_LBUTTONDOWN, WPARAM(1)) };
        }
        let key = (WM_KEYFIRST..=WM_KEYLAST).contains(&msg.message);
        if !(key && (look::key(&msg) || !look::owns(msg.hwnd) && f.key(&msg))) {
            unsafe {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        // Lo elegido solo cambia con el mouse o el teclado.
        if [WM_LBUTTONUP, WM_KEYDOWN, WM_KEYUP, WM_RBUTTONUP].contains(&msg.message) {
            f.count();
            look::follow();
        }
        if wheel && up && let Some(i) = f.chosen_folder() {
            f.open_tab(&i);
        }
    }
}

fn give_back(h: HWND) {
    shell::ghost(h, false);
    shell::focus(h);
}

fn open_window(start: Option<IShellItem>, pick: Option<IShellItem>, from: Option<HWND>, wait: bool, picking: Option<(Pick, HWND)>) -> Result<()> {
    let was = settings();
    let cfg = shell::config();
    let light = is_light(&cfg);
    dark_lists(light);
    let (mode, w, h) = match picking {
        // Las fotos y los videos se reconocen por su miniatura.
        Some((what, _)) => (if [Pick::Photo, Pick::Video].contains(&what) { 2 } else { 0 }, 1060, 660),
        None => saved(),
    };
    unsafe {
        let inst: HINSTANCE = GetModuleHandleW(None)?.into();
        let class = w!("DockitoFinder");
        let icon = LoadIconW(Some(inst), PCWSTR(std::ptr::without_provenance(1)))?;
        let wc = WNDCLASSW { lpfnWndProc: Some(proc), hInstance: inst, lpszClassName: class, hCursor: LoadCursorW(None, IDC_ARROW)?, hIcon: icon, ..Default::default() };
        RegisterClassW(&wc);
        let s = GetDpiForSystem() as f32 / 96.0;
        let area = App::screen();
        let (ww, wh) = (((w as f32 * s) as i32).min(area.right - area.left), ((h as f32 * s) as i32).min(area.bottom - area.top - (60.0 * s) as i32));
        // Para elegir, en el centro y siempre encima de la que lo pidió.
        let (over, x, y) = picking.map_or((None, CW_USEDEFAULT, CW_USEDEFAULT), |p| (Some(p.1).filter(|h| !h.is_invalid()), (area.left + area.right - ww) / 2, (area.top + area.bottom - wh) / 2));
        let hwnd = CreateWindowExW(WINDOW_EX_STYLE(0), class, if wait { WAITING } else { w!("Finder") }, WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN, x, y, ww, wh, over, None, Some(inst), None)?;
        let dark = BOOL::from(!light);
        let _ = DwmSetWindowAttribute(hwnd, DWMWA_USE_IMMERSIVE_DARK_MODE, (&raw const dark).cast(), 4);
        // Sin esto, al quitar el título se pierde la sombra.
        let _ = DwmExtendFrameIntoClientArea(hwnd, &MARGINS { cyTopHeight: 1, ..Default::default() });
        let line = || CreateWindowExW(WINDOW_EX_STYLE(0), w!("EDIT"), None, WS_CHILD | WINDOW_STYLE(ES_AUTOHSCROLL as u32), 0, 0, 10, 10, Some(hwnd), None, None, None);
        let (edit, route) = (line()?, line()?);
        let is_classic = classic(light);
        let (id, first) = viewer(hwnd, mode, is_classic)?;
        let browser = RefCell::new(first);
        let swap = |c: u32| COLORREF((c & 255) << 16 | c & 0xff00 | c >> 16 & 255);
        let f = Rc::new(Finder {
            hwnd, edit, route, browser, id: Cell::new(id), other: Default::default(), right: Default::default(), light, picking, cfg, brush: CreateSolidBrush(swap(field(light))), font: Default::default(), back: Default::default(), under: Default::default(), classic: Cell::new(is_classic), hung: Default::default(), s: Cell::new(GetDpiForWindow(hwnd) as f32 / 96.0),
            m: RefCell::new(Model { mode, tabs: vec![Tab::default()], places: places(), pick, from: from.map(|h| (h, 0)), mouse: (-1.0, -1.0), waiting: wait.then_some(was), ..Default::default() }),
        });
        THIS.with(|t| _ = t.set(f.clone()));
        f.set_font();
        // Que Windows vuelva a medir el marco, ahora sin título.
        SetWindowPos(hwnd, None, 0, 0, 0, 0, SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE)?;
        f.arrange();
        if wait {
            // Se abre una carpeta ya, para que Windows tenga cargado todo lo suyo.
            start.iter().for_each(|i| f.go(i));
            SetTimer(Some(hwnd), T_ALONE, 60_000, None);
            return Ok(());
        }
        let _ = ShowWindow(hwnd, SW_SHOWNORMAL);
        shell::focus(hwnd);
        let _ = UpdateWindow(hwnd);
        if let Some(i) = start {
            f.go(&i);
        }
        f.focus_list();
        if picking.is_some() {
            return Ok(());
        }
        if from.is_some() {
            SetTimer(Some(hwnd), T_ADOPT, 150, None);
        }
        // Sin una esperando, la próxima también tardaría.
        SetTimer(Some(hwnd), T_NEXT, 1500, None);
    }
    Ok(())
}

// ---------------------------------------------------------------- dibujo

struct Look {
    active: bool,
    zoomed: bool,
    /// El campo de búsqueda de verdad está a la vista.
    typing: bool,
    /// Y el de la ruta.
    routing: bool,
    picking: Option<Pick>,
    side: u32,
    /// Con una foto detrás, lo de los lados la deja ver.
    photo: bool,
    /// Partida en dos: si se usa la derecha, y cómo se llama la otra.
    split: Option<(bool, String)>,
}

impl Ui<'_> {
    fn finder(&mut self, m: &Model, w: f32, h: f32, l: &Look) {
        let line = 1.0 / self.s;
        self.fill(0.0, 0.0, SIDE, h, 0.0, l.side, if l.photo { 0.6 } else { 1.0 });
        self.fill(SIDE, 0.0, line, h, 0.0, self.fg, 0.14);

        // Semáforo: los símbolos aparecen al acercar el mouse, los tres a la vez.
        let near = inside(&self.px(10.0, 12.0, 66.0, 28.0), self.mouse);
        for (i, (rgb, sign, cmd)) in [(0xff5f57, "\u{e8bb}", Cmd::Close), (0xfebc2e, "\u{e921}", Cmd::Minimize), (0x28c840, if l.zoomed { "\u{e73f}" } else { "\u{e740}" }, Cmd::Zoom)].into_iter().enumerate() {
            let x = 24.0 + 20.0 * i as f32;
            // Una de elegir no sale en el dock: minimizada, se perdería.
            let on = l.picking.is_none() || cmd != Cmd::Minimize;
            if on {
                self.zone(x - 10.0, 14.0, 20.0, 24.0, Do::Finder(cmd));
            }
            if on && (l.active || near) {
                self.fill(x - 6.0, 20.0, 12.0, 12.0, 6.0, rgb, 1.0);
            } else {
                self.fill(x - 6.0, 20.0, 12.0, 12.0, 6.0, self.fg, 0.22);
            }
            if near && on {
                self.text(sign, x, 26.0, 0.5, 6.5, 700, 0x3a2a10);
            }
        }

        let mut y = TOP + 4.0;
        self.text(tr("Favoritos", "Favorites"), 18.0, y + 8.0, 0.0, 11.0, 600, self.dim());
        y += 20.0;
        for (i, p) in m.places.iter().enumerate() {
            if y + 26.0 > h {
                break;
            }
            if p.name.is_empty() {
                self.text(tr("Ubicaciones", "Locations"), 18.0, y + 18.0, 0.0, 11.0, 600, self.dim());
                y += 30.0;
                continue;
            }
            let hot = self.zone(8.0, y, SIDE - 16.0, 26.0, Do::Finder(Cmd::Place(i)));
            if m.place == Some(i) || hot {
                self.fill(8.0, y, SIDE - 16.0, 26.0, 6.0, self.fg, if m.place == Some(i) { 0.14 } else { 0.06 });
            }
            self.text(p.glyph, 26.0, y + 13.0, 0.5, 15.0, 400, accent());
            self.fit(&p.name, 42.0, y + 13.0, 0.0, 13.0, 400, self.fg, SIDE - 60.0);
            y += 27.0;
        }

        let cy = TOP / 2.0;
        let back = m.at > 0 || m.base.is_some();
        for (x, sign, on, d) in [(SIDE + 26.0, "\u{e76b}", back, -1), (SIDE + 56.0, "\u{e76c}", m.at + 1 < m.trail.len(), 1)] {
            let hot = on && self.zone(x - 14.0, cy - 14.0, 28.0, 28.0, Do::Finder(Cmd::Go(d)));
            if hot {
                self.fill(x - 14.0, cy - 14.0, 28.0, 28.0, 7.0, self.fg, 0.09);
            }
            self.a = if on { 0.85 } else { 0.28 };
            self.text(sign, x, cy, 0.5, 13.0, 400, self.fg);
            self.a = 1.0;
        }
        let right = w - 16.0 - FIND;
        // Al elegir un archivo basta con una.
        let double = self.cfg.finder_double && l.picking.is_none();
        let tools = right - 16.0 - 68.0 - if double { 34.0 } else { 0.0 } - 12.0 - 102.0;
        self.fit(&m.title, SIDE + 80.0, cy, 0.0, 15.0, 700, self.fg, tools - SIDE - 96.0);
        self.fill(tools, cy - 14.0, 102.0, 28.0, 7.0, self.fg, 0.07);
        for (i, (sign, ..)) in MODES.into_iter().enumerate() {
            let x = tools + 34.0 * i as f32;
            let hot = self.zone(x, cy - 14.0, 34.0, 28.0, Do::Finder(Cmd::Mode(i)));
            if m.mode == i || hot {
                self.fill(x + 2.0, cy - 12.0, 30.0, 24.0, 5.0, self.fg, if m.mode == i { 0.16 } else { 0.06 });
            }
            self.text(sign, x + 17.0, cy, 0.5, 14.0, 400, self.fg);
        }
        if double {
            let (x, on) = (right - 118.0, l.split.is_some());
            let hot = self.zone(x, cy - 14.0, 34.0, 28.0, Do::Finder(Cmd::Split));
            if hot || on {
                self.fill(x, cy - 14.0, 34.0, 28.0, 7.0, self.fg, if on { 0.16 } else { 0.09 });
            }
            // Una ventana partida, dibujada: no depende de la letra de símbolos.
            self.ring(x + 9.0, cy - 6.0, 16.0, 12.0, 2.5, self.fg, 1.0, 1.2);
            self.fill(x + 16.4, cy - 6.0, 1.2, 12.0, 0.0, self.fg, 1.0);
        }
        for (x, sign, size, cmd) in [(right - 84.0, "\u{e710}", 14.0, Cmd::NewTab), (right - 50.0, "\u{e8f4}", 16.0, Cmd::NewFolder)] {
            if self.zone(x, cy - 14.0, 34.0, 28.0, Do::Finder(cmd)) {
                self.fill(x, cy - 14.0, 34.0, 28.0, 7.0, self.fg, 0.09);
            }
            self.text(sign, x + 17.0, cy, 0.5, size, 400, self.fg);
        }

        let deep = field(self.fg < 0x808080);
        self.zone(right, cy - 14.0, FIND, 28.0, Do::Finder(Cmd::Find));
        self.fill(right, cy - 14.0, FIND, 28.0, 7.0, deep, 1.0);
        self.ring(right, cy - 14.0, FIND, 28.0, 7.0, if l.typing { accent() } else { self.fg }, if l.typing { 0.9 } else { 0.1 }, if l.typing { 1.5 } else { 1.0 });
        self.text("\u{e721}", right + 17.0, cy, 0.5, 12.5, 400, self.dim());
        if l.typing {
            self.zone(right + FIND - 28.0, cy - 14.0, 28.0, 28.0, Do::Finder(Cmd::Clear));
            self.text("\u{e711}", right + FIND - 15.0, cy, 0.5, 9.0, 400, self.dim());
        } else {
            self.text(tr("Buscar", "Search"), right + 32.0, cy, 0.0, 13.0, 400, self.dim());
        }
        let top = under(self.cfg);
        self.fill(SIDE, top - line, w - SIDE, line, 0.0, self.fg, 0.12);

        if m.tabs.len() > 1 {
            let each = (w - SIDE) / m.tabs.len() as f32;
            self.fill(SIDE, top, w - SIDE, TABS, 0.0, self.fg, 0.07);
            for (i, t) in m.tabs.iter().enumerate() {
                let (x, on) = (SIDE + each * i as f32, i == m.tab);
                let hot = self.zone(x, top, each, TABS, Do::Finder(Cmd::Tab(i)));
                if on {
                    self.fill(x, top, each, TABS, 0.0, paper(self.fg < 0x808080), if l.photo { 0.5 } else { 1.0 });
                } else if hot {
                    self.fill(x, top, each, TABS, 0.0, self.fg, 0.05);
                }
                if i > 0 {
                    self.fill(x, top, line, TABS, 0.0, self.fg, 0.12);
                }
                let cy = top + TABS / 2.0;
                self.fit(if on { &m.title } else { &t.title }, x + each / 2.0, cy, 0.5, 12.0, if on { 600 } else { 400 }, if on { self.fg } else { self.dim() }, if hot { each - 52.0 } else { each - 12.0 });
                if hot {
                    if self.zone(x + 6.0, cy - 9.0, 18.0, 18.0, Do::Finder(Cmd::Shut(i))) {
                        self.fill(x + 6.0, cy - 9.0, 18.0, 18.0, 5.0, self.fg, 0.12);
                    }
                    self.text("\u{e711}", x + 15.0, cy, 0.5, 8.0, 400, self.dim());
                }
            }
            self.fill(SIDE, top + TABS - line, w - SIDE, line, 0.0, self.fg, 0.12);
        }

        if let Some((right, other)) = &l.split {
            let top = top + if m.tabs.len() > 1 { TABS } else { 0.0 };
            let mid = (SIDE + w) / 2.0;
            for (i, x) in [SIDE, mid].into_iter().enumerate() {
                let (on, each) = ((i == 1) == *right, (w - SIDE) / 2.0);
                let hot = self.zone(x, top, each, PANE, Do::Finder(Cmd::Half(i == 1)));
                self.fill(x, top, each, PANE, 0.0, if on { accent() } else { self.fg }, if on { 0.28 } else if hot { 0.1 } else { 0.05 });
                let cy = top + PANE / 2.0;
                self.fit(if on { &m.title } else { other }, x + each / 2.0, cy, 0.5, 12.0, if on { 600 } else { 400 }, if on { self.fg } else { self.dim() }, each - 60.0);
                if self.zone(x + each - 26.0, cy - 9.0, 18.0, 18.0, Do::Finder(Cmd::Drop(i == 1))) {
                    self.fill(x + each - 26.0, cy - 9.0, 18.0, 18.0, 5.0, self.fg, 0.14);
                }
                self.text("\u{e711}", x + each - 17.0, cy, 0.5, 8.0, 400, self.dim());
            }
            self.fill(mid, top, line.max(1.0), h - top - FOOT, 0.0, self.fg, 0.2);
        }

        let mut h = h;
        if let Some(what) = l.picking {
            let cy = h - DECIDE / 2.0;
            h -= DECIDE;
            self.fill(SIDE, h, w - SIDE, line, 0.0, self.fg, 0.12);
            let name = m.taken.as_ref().map_or(what.title(), |t| &t.0);
            self.fit(name, SIDE + 18.0, cy, 0.0, 13.0, if m.taken.is_some() { 600 } else { 400 }, if m.taken.is_some() { self.fg } else { self.dim() }, w - SIDE - 270.0);
            self.button(tr("Cancelar", "Cancel"), w - 232.0, cy, 104.0, self.fg, Do::Finder(Cmd::Close));
            let on = m.taken.is_some();
            let hot = on && self.zone(w - 120.0, cy - 14.0, 104.0, 28.0, Do::Finder(Cmd::Take));
            self.fill(w - 120.0, cy - 14.0, 104.0, 28.0, 14.0, accent(), if hot { 1.0 } else if on { 0.88 } else { 0.3 });
            self.text(if what == Pick::Keep { tr("Guardar aquí", "Save Here") } else { tr("Elegir", "Choose") }, w - 68.0, cy, 0.5, 12.5, 600, ink(accent()));
        }
        // A la derecha, cuántos hay y cuánto espacio queda. La ruta va arriba o, sin su franja, aquí.
        let cy = h - FOOT / 2.0;
        self.fill(SIDE, h - FOOT, w - SIDE, line, 0.0, self.fg, 0.12);
        let mut said = match m.count {
            (-1, _) => String::new(),
            (1, 0) => tr("1 elemento", "1 item").into(),
            (n, 0) => say!("{n} elementos", "{n} items"),
            (n, 1) => say!("1 de {n} seleccionado", "1 of {n} selected"),
            (n, k) => say!("{k} de {n} seleccionados", "{k} of {n} selected"),
        };
        if !m.free.is_empty() && !said.is_empty() {
            said += &format!(", {}", m.free);
        }
        self.text(&said, w - 16.0, cy, 1.0, 11.5, 400, self.dim());
        let bar = self.cfg.finder_path;
        let (start, end, size) = if bar { (SIDE + 40.0, w - 28.0, 12.5) } else { (SIDE + 14.0, w - 32.0 - self.mask(&said, 11.5, 400).w as f32 / self.s, 11.5) };
        let wide: Vec<f32> = m.crumbs.iter().map(|c| self.mask(&c.0, size, 400).w as f32 / self.s + 18.0).collect();
        // Si no cabe, sobran las carpetas de más arriba.
        let mut first = 0;
        while first + 1 < wide.len() && start + wide[first..].iter().sum::<f32>() > end {
            first += 1;
        }
        if let Some(c) = &m.copy {
            let (done, all, size) = (c.done.load(Relaxed), c.total.load(Relaxed), c.size.load(Relaxed));
            let moved = c.moved.load(Relaxed).min(size);
            // Con pocos archivos dice más lo que pesan que cuántos van.
            let part = if size > 0 { moved as f32 / size as f32 } else { done as f32 / all.max(1) as f32 };
            let text = match (all, size) {
                (0, _) => tr("Preparando la copia…", "Getting ready to copy…").into(),
                (_, 0) => say!("Copiando {done} de {all}", "Copying {done} of {all}"),
                _ => say!("Copiando {} de {}", "Copying {} of {}", query::bytes(moved), query::bytes(size)),
            };
            self.text(&text, SIDE + 14.0, cy, 0.0, 11.5, 600, self.fg);
            self.fill(SIDE + 200.0, cy - 2.0, 140.0, 4.0, 2.0, self.fg, 0.14);
            self.fill(SIDE + 200.0, cy - 2.0, 140.0 * part, 4.0, 2.0, accent(), 1.0);
            if all > 0 {
                let hot = self.zone(SIDE + 350.0, cy - 11.0, 60.0, 22.0, Do::Finder(Cmd::Stop));
                self.text(tr("Cancelar", "Cancel"), SIDE + 354.0, cy, 0.0, 11.5, 400, if hot { self.fg } else { self.dim() });
            }
            if !bar {
                return;
            }
        } else if !m.made.is_empty() {
            let (glyph, rgb, text) = if m.half { ("\u{e7ba}", 0xff9f0a, tr("Quedó a medias", "Left halfway")) } else { ("\u{e73e}", 0x30d158, tr("Copiado", "Copied")) };
            self.text(glyph, SIDE + 20.0, cy, 0.5, 11.0, 400, rgb);
            self.text(text, SIDE + 32.0, cy, 0.0, 11.5, 600, self.fg);
            let x = SIDE + 44.0 + self.mask(text, 11.5, 600).w as f32 / self.s;
            let hot = self.zone(x - 8.0, cy - 11.0, 70.0, 22.0, Do::Finder(Cmd::Undo));
            self.text(tr("Deshacer", "Undo"), x, cy, 0.0, 11.5, 400, if hot { self.fg } else { self.dim() });
            if !bar {
                return;
            }
        }
        let cy = if bar { TOP + BAR / 2.0 - 2.0 } else { cy };
        if bar {
            let (x, y, wide, tall) = (SIDE + 12.0, cy - 13.0, w - SIDE - 24.0, 26.0);
            let hot = self.zone(x, y, wide, tall, Do::Finder(Cmd::Route));
            if l.routing {
                self.fill(x, y, wide, tall, 7.0, deep, 1.0);
                self.ring(x, y, wide, tall, 7.0, accent(), 0.9, 1.5);
            } else {
                self.fill(x, y, wide, tall, 7.0, self.fg, if hot { 0.09 } else { 0.06 });
            }
            self.text("\u{e8b7}", x + 15.0, cy, 0.5, 13.0, 400, accent());
            if l.routing {
                return;
            }
        }
        let mut x = start;
        for (i, (name, _)) in m.crumbs.iter().enumerate().skip(first) {
            if i > first {
                self.text("\u{e76c}", x - 9.0, cy, 0.5, 7.0, 400, self.dim());
            }
            let hot = self.zone(x - 3.0, cy - 11.0, wide[i] - 12.0, 22.0, Do::Finder(Cmd::Crumb(i)));
            let last = bar && i + 1 == m.crumbs.len();
            self.fit(name, x, cy, 0.0, size, if last { 600 } else { 400 }, if hot || last { self.fg } else { self.dim() }, end - x);
            x += wide[i];
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_photo_shows_only_where_the_list_is_empty() {
        let (base, back) = (0x202020, 0xff503040);
        assert_eq!(through(0xff202020, base, back), back);
        assert_eq!(through(0xffffffff, base, back), 0xffffffff);
        // Un borde suave queda entre los dos.
        assert_eq!(through(0x00505050, base, back), 0xff685860);
    }

    #[test]
    fn a_drive_arrives_with_its_quote() {
        let _ = unsafe { OleInitialize(None) };
        for (arg, is) in [("C:\"", "C:\\"), ("C:\" ", "C:\\"), ("C:\\", "C:\\"), ("C:\\Windows", "C:\\Windows")] {
            let (start, ..) = wanted(&[arg]).unwrap();
            assert_eq!(called(&start.unwrap(), SIGDN_FILESYSPATH), is, "{arg}");
        }
    }
}
