//! Fondos de pantalla en movimiento: un video, o una escena que dibuja la tarjeta
//! gráfica. Vive en un proceso aparte (`--fondo`), en ventanas detrás de los iconos:
//! el dock no carga con nada, y en un juego se cierra y devuelve toda su memoria.

use crate::{config::{self, Config}, shell};
use std::{cell::Cell, ffi::c_void, time::{Duration, Instant}};
use windows::{
    Win32::{
        Foundation::*,
        Graphics::{Direct3D::*, Direct3D11::*, Dwm::*, Dxgi::{Common::*, *}, Gdi::*},
        Media::MediaFoundation::*,
        System::{Com::*, LibraryLoader::GetModuleHandleW, Power::*, Threading::*},
        UI::WindowsAndMessaging::*,
    },
    core::*,
};

/// Con este código se avisa que el video no se puede leer.
pub const UNREADABLE: i32 = 3;
const WM_READY: u32 = WM_APP + 1;
const WM_BAD: u32 = WM_APP + 2;

const HEAD: &str = "
cbuffer b : register(b0) { float2 r; float t; float z; float2 m; float2 y; float4 c[4]; }
float4 vs(uint i : SV_VertexID) : SV_Position { return float4(i == 2 ? 3 : -1, i == 1 ? 3 : -1, 0, 1); }
float h(float2 p) { p = frac(p * float2(123.34, 456.21)); p += dot(p, p + 45.32); return frac(p.x * p.y); }
float n(float2 p) { float2 i = floor(p), f = frac(p); f = f * f * (3 - 2 * f);
  return lerp(lerp(h(i), h(i + float2(1, 0)), f.x), lerp(h(i + float2(0, 1)), h(i + 1), f.x), f.y); }
float f(float2 p) { float v = 0, a = .5; for (int i = 0; i < 4; i++) { v += a * n(p); p = p * 2.03 + 7.1; a *= .5; } return v; }
float4 ps(float4 at : SV_Position) : SV_Target {
  float2 u = at.xy / r, q = (at.xy - .5 * r) / r.y + m * .03; float3 o;
";
const TAIL: &str = "
  // Un ruido mínimo evita que se vean escalones entre tonos.
  return float4(o + (h(at.xy + frac(t)) - .5) / 255, 1); }
";

/// Cada escena, y a qué parte de la resolución se dibuja: las suaves, a la mitad.
fn scene(name: &str) -> (&'static str, i32) {
    match name {
        "olas" => ("
  o = lerp(c[0].rgb, c[1].rgb, u.y);
  for (int i = 0; i < 6; i++) { float k = i / 5.;
    float w = .42 + k * .34 + .06 * sin(q.x * (2.4 - k) + t * (.22 + k * .22) + i * 1.7) + .02 * sin(q.x * (5 + i) - t * .4 + i);
    o = lerp(o, lerp(c[2].rgb, c[3].rgb, k), smoothstep(0, .003, u.y - w) * .5); }", 1),
        "estrellas" => ("
  o = lerp(c[0].rgb, c[1].rgb, u.y) + c[2].rgb * pow(f(q * 2 + t * .015), 3) * 1.3;
  for (int l = 0; l < 3; l++) { float2 g = (q + m * .02 * l) * (16 + l * 14) + float2(t * .04 * (l + 1), l * 9.1), d = floor(g);
    float a = h(d + l * 17.3); float2 e = frac(g) - .5 - (float2(h(d + 3.1), h(d + 9.7)) - .5) * .7;
    o += c[3].rgb * step(.72, a) * smoothstep(.07, 0, length(e)) * (.55 + .45 * sin(t * (1 + a * 2) + a * 40)); }", 1),
        "lluvia" => ("
  o = lerp(c[0].rgb, c[1].rgb, u.y);
  for (int i = 0; i < 14; i++) { float a = h(float2(i, 1.7)), b = h(float2(i, 8.3)); float w = .05 + .09 * a;
    float d = length(q - float2((b - .5) * 2, .05 + .4 * a));
    o += lerp(c[2].rgb, c[3].rgb, b) * smoothstep(w, w * .7, d) * (.10 + .05 * sin(t * .5 + i)); }
  for (int l = 0; l < 4; l++) { float2 g = float2((q.x + q.y * .06) * (34 + l * 26), 0); float d = floor(g.x), a = h(float2(d, l + 2.3));
    float w = frac(u.y * (.55 + .25 * l) - t * (.55 + a * .7) + a * 7);
    o += c[3].rgb * smoothstep(.78, 1, w) * smoothstep(.5, .1, abs(frac(g.x) - .5) * (2.6 - l * .4)) * step(.35, a) * (.32 - l * .05); }", 1),
        "burbujas" => ("
  o = lerp(c[0].rgb, c[1].rgb, u.y);
  for (int i = 0; i < 24; i++) { float a = h(float2(i, 3.1)), b = h(float2(i, 7.7)), w = .03 + .12 * b;
    float2 p = float2((a - .5) * 2 + .04 * sin(t * .3 + i), .5 + w - frac(h(float2(i, 5.9)) + t * .018 * (.5 + a)) * (1 + 2 * w));
    float d = length(q - p);
    o += lerp(c[2].rgb, c[3].rgb, a) * (smoothstep(w, w * .92, d) * (.10 + .25 * d / w * d / w) + smoothstep(w * .2, 0, length(q - p + w * .4)) * .25); }", 1),
        "neon" => ("
  o = lerp(c[0].rgb, c[1].rgb, u.y);
  for (int i = 0; i < 7; i++) {
    float w = .24 * sin(q.x * (1.4 + i * .13) + t * (.25 + i * .04) + i * .5) * cos(q.x * .7 + t * .17 + i * .22);
    o += lerp(c[2].rgb, c[3].rgb, i / 6.) * .0045 / (abs(q.y - w) + .004); }", 1),
        _ => ("
  float2 w = float2(f(q * 1.2 + t * .05), f(q * 1.2 + 5.2 - t * .04)); float v = f(q * 1.3 + w * 2.2 + t * .03);
  o = lerp(c[0].rgb, c[1].rgb, smoothstep(.2, .7, v));
  o = lerp(o, c[2].rgb, smoothstep(.35, .8, w.x)); o = lerp(o, c[3].rgb, smoothstep(.45, .85, w.y) * .85);", 2),
    }
}

/// Lo que recibe el dibujo en cada cuadro.
#[repr(C)]
struct Push {
    size: [f32; 2],
    t: f32,
    z: f32,
    mouse: [f32; 2],
    y: [f32; 2],
    colors: [[f32; 4]; 4],
}

struct Scene {
    ctx: ID3D11DeviceContext,
    swap: IDXGISwapChain,
    push: ID3D11Buffer,
    size: (i32, i32),
    colors: [[f32; 4]; 4],
}

type Compile = unsafe extern "system" fn(*const c_void, usize, PCSTR, *const c_void, *const c_void, PCSTR, PCSTR, u32, u32, *mut Option<ID3DBlob>, *mut Option<ID3DBlob>) -> HRESULT;
type Create = unsafe extern "system" fn(*mut c_void, D3D_DRIVER_TYPE, HMODULE, u32, *const D3D_FEATURE_LEVEL, u32, u32, *const DXGI_SWAP_CHAIN_DESC, *mut Option<IDXGISwapChain>, *mut Option<ID3D11Device>, *mut D3D_FEATURE_LEVEL, *mut Option<ID3D11DeviceContext>) -> HRESULT;

/// Las bibliotecas de video se piden aquí y no al enlazar: así el dock no las carga.
fn api<T: Copy>(dll: PCWSTR, name: PCSTR) -> Result<T> {
    let f = shell::function(dll, name).ok_or_else(|| Error::from(E_NOINTERFACE))?;
    // `T` es siempre un puntero a función, del mismo tamaño.
    Ok(unsafe { std::mem::transmute_copy(&f) })
}

/// Si no hay más tarjeta gráfica que la de mentira de Windows.
fn painted_by_cpu() -> bool {
    unsafe {
        let Ok(make) = api::<unsafe extern "system" fn(*const GUID, *mut Option<IDXGIFactory1>) -> HRESULT>(w!("dxgi.dll"), s!("CreateDXGIFactory1")) else { return true };
        let mut all = None;
        let _ = make(&IDXGIFactory1::IID, &mut all);
        // 0x1414 es Microsoft: su "adaptador básico" dibuja con el procesador.
        all.and_then(|f| f.EnumAdapters1(0).ok()).and_then(|a| a.GetDesc1().ok()).is_none_or(|d| d.VendorId == 0x1414)
    }
}

impl Scene {
    fn new(hwnd: HWND, w: i32, h: i32, name: &str, colors: &[u32]) -> Result<Self> {
        let (body, part) = scene(name);
        let code = format!("{HEAD}{body}{TAIL}");
        let compile: Compile = api(w!("d3dcompiler_47.dll"), s!("D3DCompile"))?;
        let create: Create = api(w!("d3d11.dll"), s!("D3D11CreateDeviceAndSwapChain"))?;
        unsafe {
            let build = |entry, target| -> Result<ID3DBlob> {
                let (mut out, mut bad) = (None, None);
                compile(code.as_ptr().cast(), code.len(), PCSTR::null(), std::ptr::null(), std::ptr::null(), entry, target, 0, 0, &mut out, &mut bad).ok()?;
                out.ok_or_else(|| E_FAIL.into())
            };
            let bytes = |b: &ID3DBlob| std::slice::from_raw_parts(b.GetBufferPointer().cast::<u8>(), b.GetBufferSize());
            let desc = |w: i32, h: i32| DXGI_SWAP_CHAIN_DESC {
                BufferDesc: DXGI_MODE_DESC { Width: w as u32, Height: h as u32, Format: DXGI_FORMAT_B8G8R8A8_UNORM, ..Default::default() },
                SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
                BufferCount: 1,
                OutputWindow: hwnd,
                Windowed: true.into(),
                SwapEffect: DXGI_SWAP_EFFECT_DISCARD,
                Flags: 0,
            };
            let (mut swap, mut dev, mut ctx) = (None, None, None);
            let mut start = |kind, part: i32| {
                let (w, h) = ((w / part).max(1), (h / part).max(1));
                create(std::ptr::null_mut(), kind, HMODULE::default(), 0, std::ptr::null(), 0, D3D11_SDK_VERSION, &desc(w, h), &mut swap, &mut dev, std::ptr::null_mut(), &mut ctx).ok().map(|_| (w, h))
            };
            // Sin tarjeta gráfica (una máquina virtual) dibuja el procesador: mucho más pequeño.
            let (w, h) = if painted_by_cpu() { start(D3D_DRIVER_TYPE_WARP, part.max(2) * 2)? } else { start(D3D_DRIVER_TYPE_HARDWARE, part)? };
            let (Some(swap), Some(dev), Some(ctx)) = (swap, dev, ctx) else { return Err(E_FAIL.into()) };
            let (vs, ps) = (build(s!("vs"), s!("vs_4_0"))?, build(s!("ps"), s!("ps_4_0"))?);
            let (mut v, mut p, mut push, mut view) = (None, None, None, None);
            dev.CreateVertexShader(bytes(&vs), None, Some(&mut v))?;
            dev.CreatePixelShader(bytes(&ps), None, Some(&mut p))?;
            let room = D3D11_BUFFER_DESC { ByteWidth: size_of::<Push>() as u32, BindFlags: D3D11_BIND_CONSTANT_BUFFER.0 as u32, ..Default::default() };
            dev.CreateBuffer(&room, None, Some(&mut push))?;
            let back: ID3D11Texture2D = swap.GetBuffer(0)?;
            dev.CreateRenderTargetView(&back, None, Some(&mut view))?;
            ctx.VSSetShader(v.as_ref(), None);
            ctx.PSSetShader(p.as_ref(), None);
            ctx.PSSetConstantBuffers(0, Some(&[push.clone()]));
            ctx.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
            ctx.RSSetViewports(Some(&[D3D11_VIEWPORT { Width: w as f32, Height: h as f32, MaxDepth: 1.0, ..Default::default() }]));
            ctx.OMSetRenderTargets(Some(&[view]), None);
            let mut to = [[0.0; 4]; 4];
            for (i, c) in to.iter_mut().enumerate() {
                let rgb = colors[i % colors.len()];
                *c = [16, 8, 0, 24].map(|s| (rgb >> s & 255) as f32 / 255.0);
            }
            Ok(Self { ctx, swap, push: push.ok_or_else(|| Error::from(E_FAIL))?, size: (w, h), colors: to })
        }
    }

    fn draw(&self, t: f32, mouse: [f32; 2], every: u32) -> bool {
        let push = Push { size: [self.size.0 as f32, self.size.1 as f32], t, z: 0.0, mouse, y: [0.0; 2], colors: self.colors };
        unsafe {
            self.ctx.UpdateSubresource(&self.push, 0, None, (&raw const push).cast(), 0, 0);
            self.ctx.Draw(3, 0);
            self.swap.Present(every, DXGI_PRESENT(0)).is_ok()
        }
    }
}

/// Lo que cuenta el reproductor, desde otro hilo.
#[implement(IMFMediaEngineNotify)]
struct Ears(isize);

impl IMFMediaEngineNotify_Impl for Ears_Impl {
    fn EventNotify(&self, event: u32, _: usize, _: u32) -> Result<()> {
        let msg = match MF_MEDIA_ENGINE_EVENT(event as i32) {
            MF_MEDIA_ENGINE_EVENT_LOADEDMETADATA => WM_READY,
            MF_MEDIA_ENGINE_EVENT_ERROR => WM_BAD,
            _ => return Ok(()),
        };
        unsafe { PostMessageW(Some(HWND(self.0 as *mut _)), msg, WPARAM(0), LPARAM(0)) }
    }
}

fn gpu() -> Result<IMFDXGIDeviceManager> {
    type Create = unsafe extern "system" fn(*mut c_void, D3D_DRIVER_TYPE, HMODULE, D3D11_CREATE_DEVICE_FLAG, *const D3D_FEATURE_LEVEL, u32, u32, *mut Option<ID3D11Device>, *mut D3D_FEATURE_LEVEL, *mut Option<ID3D11DeviceContext>) -> HRESULT;
    unsafe {
        let (mut dev, mut ctx, mut token, mut all) = (None, None, 0, None);
        let flags = D3D11_CREATE_DEVICE_VIDEO_SUPPORT | D3D11_CREATE_DEVICE_BGRA_SUPPORT;
        api::<Create>(w!("d3d11.dll"), s!("D3D11CreateDevice"))?(std::ptr::null_mut(), D3D_DRIVER_TYPE_HARDWARE, HMODULE::default(), flags, std::ptr::null(), 0, D3D11_SDK_VERSION, &mut dev, std::ptr::null_mut(), &mut ctx).ok()?;
        let dev = dev.ok_or_else(|| Error::from(E_FAIL))?;
        // El reproductor la usa desde varios hilos a la vez.
        let _ = dev.cast::<ID3D11Multithread>()?.SetMultithreadProtected(true);
        api::<unsafe extern "system" fn(*mut u32, *mut Option<IMFDXGIDeviceManager>) -> HRESULT>(w!("mfplat.dll"), s!("MFCreateDXGIDeviceManager"))?(&mut token, &mut all).ok()?;
        let all = all.ok_or_else(|| Error::from(E_FAIL))?;
        all.ResetDevice(&dev, token)?;
        Ok(all)
    }
}

fn video(hwnd: HWND, path: &str, speed: f64) -> Result<IMFMediaEngineEx> {
    unsafe {
        api::<unsafe extern "system" fn(u32, u32) -> HRESULT>(w!("mfplat.dll"), s!("MFStartup"))?(MF_VERSION, MFSTARTUP_LITE).ok()?;
        let mut set: Option<IMFAttributes> = None;
        api::<unsafe extern "system" fn(*mut Option<IMFAttributes>, u32) -> HRESULT>(w!("mfplat.dll"), s!("MFCreateAttributes"))?(&mut set, 4).ok()?;
        let set = set.ok_or_else(|| Error::from(E_FAIL))?;
        let ears: IMFMediaEngineNotify = Ears(hwnd.0 as isize).into();
        set.SetUnknown(&MF_MEDIA_ENGINE_CALLBACK, &ears)?;
        set.SetUINT64(&MF_MEDIA_ENGINE_PLAYBACK_HWND, hwnd.0 as u64)?;
        // Con esto el video lo descifra la tarjeta gráfica. Sin ella, el procesador.
        if let Ok(gpu) = gpu() {
            set.SetUnknown(&MF_MEDIA_ENGINE_DXGI_MANAGER, &gpu)?;
        }
        set.SetUINT32(&MF_MEDIA_ENGINE_VIDEO_OUTPUT_FORMAT, DXGI_FORMAT_B8G8R8A8_UNORM.0 as u32)?;
        let make: IMFMediaEngineClassFactory = CoCreateInstance(&CLSID_MFMediaEngineClassFactory, None, CLSCTX_INPROC_SERVER)?;
        let e: IMFMediaEngineEx = make.CreateInstance(MF_MEDIA_ENGINE_FORCEMUTE.0 as u32, &set)?.cast()?;
        e.SetMuted(true)?;
        e.SetLoop(true)?;
        e.SetDefaultPlaybackRate(speed)?;
        e.SetSource(&BSTR::from(path))?;
        e.Play()?;
        Ok(e)
    }
}

/// La parte del video que llena la pantalla sin deformarse.
fn crop((vw, vh): (f32, f32), (w, h): (f32, f32)) -> MFVideoNormalizedRect {
    let k = (w / h) / (vw / vh);
    let (x, y) = ((1.0 - k.min(1.0)) / 2.0, (1.0 - (1.0 / k).min(1.0)) / 2.0);
    MFVideoNormalizedRect { left: x, top: y, right: 1.0 - x, bottom: 1.0 - y }
}

/// Dónde se pone la ventana: dentro de quién, y debajo de cuál.
fn behind() -> Option<(HWND, Option<HWND>, bool)> {
    unsafe extern "system" fn look(h: HWND, out: LPARAM) -> BOOL {
        unsafe {
            if FindWindowExW(Some(h), None, w!("SHELLDLL_DefView"), None).is_ok() {
                // El fondo es la siguiente a la que tiene los iconos.
                *(out.0 as *mut HWND) = FindWindowExW(None, Some(h), w!("WorkerW"), None).unwrap_or_default();
                return false.into();
            }
        }
        true.into()
    }
    unsafe {
        let desk = FindWindowW(w!("Progman"), None).ok()?;
        // Le pide a Explorer que separe los iconos del fondo.
        SendMessageTimeoutW(desk, 0x052C, WPARAM(0xD), LPARAM(1), SMTO_NORMAL, 1000, None);
        // Desde Windows 11 24H2 todo sigue en la misma ventana, en capas.
        if GetWindowLongPtrW(desk, GWL_EXSTYLE) as u32 & WS_EX_NOREDIRECTIONBITMAP.0 != 0 {
            let icons = FindWindowExW(Some(desk), None, w!("SHELLDLL_DefView"), None).ok();
            return Some((desk, icons, true));
        }
        let mut back = HWND::default();
        let _ = EnumWindows(Some(look), LPARAM(&raw mut back as isize));
        if !back.is_invalid() {
            return Some((back, None, false));
        }
        FindWindowExW(Some(desk), None, w!("WorkerW"), None).ok().map(|w| (w, None, false))
    }
}

fn monitors() -> Vec<RECT> {
    unsafe extern "system" fn add(_: HMONITOR, _: HDC, r: *mut RECT, out: LPARAM) -> BOOL {
        unsafe { (*(out.0 as *mut Vec<RECT>)).push(*r) };
        true.into()
    }
    let mut out: Vec<RECT> = vec![];
    let _ = unsafe { EnumDisplayMonitors(None, None, Some(add), LPARAM(&raw mut out as isize)) };
    out
}

/// Qué monitores están tapados por una ventana a pantalla completa o maximizada.
fn hidden(all: &[RECT]) -> Vec<bool> {
    struct Seen<'a>(&'a [RECT], Vec<bool>);
    unsafe extern "system" fn look(h: HWND, out: LPARAM) -> BOOL {
        unsafe {
            let s = &mut *(out.0 as *mut Seen);
            let mut r = RECT::default();
            if !IsWindowVisible(h).as_bool() || IsIconic(h).as_bool() || GetWindowRect(h, &mut r).is_err() {
                return true.into();
            }
            let mut name = [0u16; 32];
            let n = GetClassNameW(h, &mut name) as usize;
            let name = String::from_utf16_lossy(&name[..n]);
            let mut cloaked = 0u32;
            let _ = DwmGetWindowAttribute(h, DWMWA_CLOAKED, (&raw mut cloaked).cast(), 4);
            if cloaked != 0 || name.starts_with("Dockito") || ["Progman", "WorkerW"].contains(&&*name) || GetWindowLongPtrW(h, GWL_EXSTYLE) as u32 & (WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW).0 != 0 {
                return true.into();
            }
            for (i, m) in s.0.iter().enumerate() {
                let mid = POINT { x: (m.left + m.right) / 2, y: (m.top + m.bottom) / 2 };
                let full = r.left <= m.left && r.top <= m.top && r.right >= m.right && r.bottom >= m.bottom;
                s.1[i] |= full || IsZoomed(h).as_bool() && PtInRect(&r, mid).as_bool();
            }
        }
        true.into()
    }
    let mut s = Seen(all, vec![false; all.len()]);
    let _ = unsafe { EnumWindows(Some(look), LPARAM(&raw mut s as isize)) };
    s.1
}

fn unplugged() -> bool {
    let mut p = SYSTEM_POWER_STATUS::default();
    unsafe { GetSystemPowerStatus(&mut p) }.is_ok() && p.ACLineStatus == 0
}

enum Show {
    Video(IMFMediaEngineEx),
    Scene(Scene),
}

struct Screen {
    area: RECT,
    show: Show,
    asleep: bool,
}

thread_local!(static LEAVE: Cell<Option<i32>> = const { Cell::new(None) });
thread_local!(static READY: Cell<bool> = const { Cell::new(false) });

extern "system" fn proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        // Se reinició Explorer: el dock abre otro.
        WM_DESTROY => LEAVE.set(LEAVE.get().or(Some(0))),
        WM_BAD => LEAVE.set(Some(UNREADABLE)),
        WM_READY => READY.set(true),
        WM_ERASEBKGND => return LRESULT(1),
        WM_NCHITTEST => return LRESULT(HTTRANSPARENT as isize),
        _ => return unsafe { DefWindowProcW(h, msg, wp, lp) },
    }
    LRESULT(0)
}

/// `--fondo <ventana del dock>`. Lo que hay que mostrar está en la configuración.
pub fn run(dock: Option<&str>) {
    let dock = HWND(dock.and_then(|d| d.parse::<isize>().ok()).unwrap_or_default() as *mut _);
    let code = show(dock, &shell::config()).unwrap_or_else(|e| {
        let _ = std::fs::write(shell::dir().join("error-fondo.txt"), e.to_string());
        UNREADABLE
    });
    std::process::exit(code);
}

fn show(dock: HWND, cfg: &Config) -> Result<i32> {
    unsafe {
        let _ = SetPriorityClass(GetCurrentProcess(), BELOW_NORMAL_PRIORITY_CLASS);
        let inst: HINSTANCE = GetModuleHandleW(None)?.into();
        let class = w!("DockitoFondo");
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), hInstance: inst, lpszClassName: class, ..Default::default() });
        // Al encender, o si Explorer se reinició, el escritorio tarda en aparecer.
        let found = (0..40).find_map(|i| {
            if i > 0 {
                std::thread::sleep(Duration::from_millis(500));
            }
            behind()
        });
        let Some((host, under, layers)) = found else { return Ok(0) };
        let areas = monitors();
        let mut all = vec![];
        for area in &areas {
            let mut p = [POINT { x: area.left, y: area.top }];
            MapWindowPoints(None, Some(host), &mut p);
            let (w, h) = (area.right - area.left, area.bottom - area.top);
            let ex = WS_EX_NOACTIVATE | WS_EX_TRANSPARENT | if layers { WS_EX_LAYERED } else { WINDOW_EX_STYLE(0) };
            let hwnd = CreateWindowExW(ex, class, None, WS_CHILD | WS_DISABLED | WS_CLIPSIBLINGS, p[0].x, p[0].y, w, h, Some(host), None, Some(inst), None)?;
            if layers {
                let _ = SetLayeredWindowAttributes(hwnd, COLORREF(0), 255, LWA_ALPHA);
            }
            let show = match config::live(&cfg.live) {
                Some((name, colors)) => Show::Scene(Scene::new(hwnd, w, h, name, &colors)?),
                None => Show::Video(video(hwnd, &cfg.live, cfg.live_speed as f64)?),
            };
            // Justo debajo de los iconos y encima del fondo quieto.
            let _ = SetWindowPos(hwnd, under, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW);
            all.push(Screen { area: *area, show, asleep: false });
        }
        let hz = GetDeviceCaps(GetDC(None).into(), VREFRESH).max(30) as f32;
        let every = (hz / cfg.live_fps).round().clamp(1.0, 4.0) as u32;
        let frame = Duration::from_secs_f32(1.0 / cfg.live_fps);
        // Empieza en cualquier momento: así no se ve siempre igual al encender.
        let mut t = (std::process::id() % 1000) as f32;
        let (mut last, mut looked, mut mouse) = (Instant::now(), None::<Instant>, [0.0f32; 2]);
        loop {
            let mut msg = MSG::default();
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                DispatchMessageW(&msg);
            }
            if let Some(code) = LEAVE.get() {
                return Ok(code);
            }
            if READY.take() {
                for s in &all {
                    if let Show::Video(e) = &s.show {
                        let (mut w, mut h) = (0, 0);
                        let _ = e.GetNativeVideoSize(Some(&mut w), Some(&mut h));
                        let (sw, sh) = (s.area.right - s.area.left, s.area.bottom - s.area.top);
                        if w > 0 && h > 0 {
                            let to = RECT { right: sw, bottom: sh, ..Default::default() };
                            let _ = e.UpdateVideoStream(Some(&crop((w as f32, h as f32), (sw as f32, sh as f32))), Some(&to), None);
                        }
                    }
                }
            }
            if looked.is_none_or(|l| l.elapsed() > Duration::from_millis(500)) {
                looked = Some(Instant::now());
                // Una ventana dentro de otra no recibe el aviso de que cambió la pantalla,
                // ni siempre el de que Explorer se cerró con todo adentro.
                if !IsWindow(Some(host)).as_bool() || monitors() != areas || !dock.is_invalid() && !IsWindow(Some(dock)).as_bool() {
                    // El dock abre otro, ya medido.
                    return Ok(0);
                }
                let rest = cfg.live_battery && unplugged();
                for (s, hid) in all.iter_mut().zip(hidden(&areas)) {
                    let asleep = hid || rest;
                    if asleep != s.asleep {
                        s.asleep = asleep;
                        if let Show::Video(e) = &s.show {
                            let _ = if asleep { e.Pause() } else { e.Play() };
                        }
                    }
                }
            }
            let drawn = all.iter().filter(|s| !s.asleep && matches!(s.show, Show::Scene(_))).count();
            let now = Instant::now();
            if drawn == 0 {
                last = now;
                MsgWaitForMultipleObjects(None, false, 500, QS_ALLINPUT);
                continue;
            }
            // Después de una pausa sigue donde iba, sin dar un salto.
            t += (now - last).as_secs_f32().min(0.1) * cfg.live_speed;
            last = now;
            let mut p = POINT::default();
            let _ = GetCursorPos(&mut p);
            let mut first = true;
            for s in &all {
                let Show::Scene(d) = &s.show else { continue };
                if s.asleep {
                    continue;
                }
                let (w, h) = ((s.area.right - s.area.left) as f32, (s.area.bottom - s.area.top) as f32);
                if first {
                    // El dibujo se inclina un poco hacia el mouse, con calma.
                    let to = [(p.x - s.area.left) as f32 / w - 0.5, (p.y - s.area.top) as f32 / h - 0.5];
                    (0..2).for_each(|i| mouse[i] += (to[i].clamp(-0.5, 0.5) - mouse[i]) * 0.06);
                }
                // La tarjeta se reinició (un controlador nuevo): se empieza de cero.
                if !d.draw(t, mouse, if first { every } else { 0 }) {
                    return Ok(0);
                }
                first = false;
            }
            // Con la pantalla apagada no hay a quién esperar.
            if now.elapsed() < frame / 2 {
                std::thread::sleep(frame - now.elapsed());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_video_fills_the_screen() {
        let c = crop((1920.0, 1080.0), (1920.0, 1080.0));
        assert_eq!((c.left, c.top, c.right, c.bottom), (0.0, 0.0, 1.0, 1.0));
        // Uno vertical en una pantalla ancha pierde arriba y abajo, no a los lados.
        let c = crop((1080.0, 1920.0), (1920.0, 1080.0));
        assert!(c.left == 0.0 && c.top > 0.3 && (c.top + c.bottom - 1.0).abs() < 1e-6);
        let c = crop((2000.0, 1000.0), (1000.0, 1000.0));
        assert!((c.left - 0.25).abs() < 1e-6 && c.top == 0.0);
    }

    #[test]
    fn every_scene_exists() {
        for (_, _, spec) in config::LIVE {
            let (name, colors) = config::live(spec).unwrap();
            assert_eq!(colors.len(), 4);
            assert!(name == "seda" || scene(name).0 != scene("seda").0, "{name}");
        }
    }
}
