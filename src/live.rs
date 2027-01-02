//! Fondos de pantalla en movimiento: un video, una escena que dibuja la tarjeta
//! gráfica, o una foto quieta a la que se le da vida. Vive en un proceso aparte (`--fondo`), en ventanas detrás de los iconos:
//! el dock no carga con nada, y en un juego se cierra y devuelve toda su memoria.

use crate::{config::{self, Config}, dock::wall, draw::Photo, shell};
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
pub const WM_READY: u32 = WM_APP + 1;
pub const WM_BAD: u32 = WM_APP + 2;

const HEAD: &str = "
cbuffer b : register(b0) { float2 r; float t; float z; float2 m; float2 y; float4 c[4]; }
float4 vs(uint i : SV_VertexID) : SV_Position { return float4(i == 2 ? 3 : -1, i == 1 ? 3 : -1, 0, 1); }
float h(float2 p) { p = frac(p * float2(123.34, 456.21)); p += dot(p, p + 45.32); return frac(p.x * p.y); }
float n(float2 p) { float2 i = floor(p), f = frac(p); f = f * f * (3 - 2 * f);
  return lerp(lerp(h(i), h(i + float2(1, 0)), f.x), lerp(h(i + float2(0, 1)), h(i + 1), f.x), f.y); }
float f(float2 p) { float v = 0, a = .5; for (int i = 0; i < 4; i++) { v += a * n(p); p = p * 2.03 + 7.1; a *= .5; } return v; }

Texture2D pic : register(t0); Texture2D map : register(t1); SamplerState ss : register(s0);
// La foto, llenando la pantalla; `b` la desenfoca. `z` es la fuerza del movimiento: empieza en cero.
float3 pho(float2 u, float b) { return pic.SampleLevel(ss, (u - .5) * y + .5, b).rgb; }
// Una cámara que se acerca, se aleja y mira hacia el mouse, sin salirse nunca de la foto.
float2 cam(float2 u, float a) { a *= z;
  return (u - .5) / (1 + a * (1 + .6 * sin(t * .15))) + .5 + a * (.11 * float2(sin(t * .11), cos(t * .13)) + .14 * m); }
float4 ps(float4 at : SV_Position) : SV_Target {
  float2 u = at.xy / r, q = (at.xy - .5 * r) / r.y + m * .03; float3 o; float k = min(z, 1);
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
        // Los que siguen le dan vida a una foto quieta.
        "camara" => ("
  o = pho(cam(u, .11), 0);", 1),
        // Lo del centro y de abajo suele estar más cerca: se mueve más que el resto.
        "relieve" => ("
  float2 v = cam(u, .045), e = (u - float2(.5, .72)) * float2(2.3, 1.5);
  o = pho(v + z * (exp(-dot(e, e)) - .4) * (float2(sin(t * .55) * .011, cos(t * .4) * .005) + m * float2(.035, .02)), 0);", 1),
        // El cielo y el agua corren; las plantas se mecen. Dos copias que se turnan esconden el salto.
        "brisa" => ("
  float2 v = cam(u, .03), a = map.SampleLevel(ss, (v - .5) * y + .5, 0).rg, w = float2(f(v * 7 + t * .2), f(v * 7 + 31 - t * .17)) - .47;
  float2 s = float2(sin(t * 1.5 + v.x * 9 + w.x * 9), .4 * sin(t * 1.2 + v.y * 8)) * .0045 * (.4 + n(v * 3 - t * .4)); o = 0;
  for (int i = 0; i < 2; i++) { float p = frac(t * .06 + i * .5);
    float2 d = z * (float2(p - .5, 0) * .045 + w * .012);
    // Si por ahí llega a algo quieto, no lo arrastra.
    d *= min(a.x, map.SampleLevel(ss, (v + d * a.x - .5) * y + .5, 0).r);
    o += pho(v + d + z * a.y * s, 0) * (1 - abs(2 * p - 1)); }", 1),
        "agua" => ("
  float2 v = cam(u, .03); float d = v.y - .72, a = saturate(d / .28), e = 1 / (a + .14);
  float w = n(float2((v.x - .5) * e * 5, e * 8 + t * .9)) + n(float2((v.x - .5) * e * 10 + 5, e * 15 - t * .7)) - 1;
  float3 c = pho(float2(v.x + w * .035 * a, .72 - d * 1.7 + w * .05 * (a + .1)), 1) * float3(.70, .83, .94) + pow(saturate(w), 3) * .5;
  o = lerp(pho(v, 0), c, smoothstep(0, .006, d) * k * .94);", 1),
        // Gotas en un vidrio, que voltean lo de atrás, y la lluvia más allá.
        "goteo" => ("
  float2 v = cam(u, .03), a = float2(r.x / r.y, 1), b = 0; float g = 0;
  for (int l = 0; l < 4; l++) { float2 s = l < 2 ? float2(34 + l * 21, 20 + l * 12) : float2(13 + l * 3, 3), p = u * s;
    if (l > 1) p.y -= t * (.12 + .16 * h(float2(floor(p.x), l)));
    float2 i = floor(p); float c = h(i + l * 7.7), w = (l < 2 ? .0045 : .010) * (.6 + c);
    float2 d = (frac(p) - .5 - (float2(h(i + 3.3), h(i + 8.1)) - .5) * .7) / s * a; if (l > 1) d.y *= .7;
    float x = smoothstep(w, w * .75, length(d)) * step(l < 2 ? .62 : .5, c) * (l < 2 ? smoothstep(0, .2, frac(t * .04 + c * 9)) : 1);
    b = lerp(b, d / w, x); g = max(g, x); }
  o = lerp(pho(v, 0), pho(v, 2.5), .3 * k) * lerp(1, float3(.80, .86, .94), k);
  for (int j = 0; j < 3; j++) { float p = (q.x + q.y * .07) * (46 + j * 30), c = h(float2(floor(p), j + 2.3));
    o += .16 * k * smoothstep(.8, 1, frac(u.y * (.6 + .25 * j) - t * (.9 + c * .8) + c * 7)) * smoothstep(.5, .1, abs(frac(p) - .5) * 2) * step(.5, c); }
  o = lerp(o, pho(v - b * .07, 1) * (.95 - .35 * b.y) + .5 * smoothstep(.45, .1, length(b + .45)), g * k);", 1),
        "nieve" => ("
  o = pho(cam(u, .035), 0) * lerp(1, float3(.86, .92, 1), k);
  for (int l = 0; l < 6; l++) { float s = 3.5 + l * 2.6; float2 p = q * s + float2(.5 * sin(t * .35 + l * 2) + l * 4.4, -t * (.9 + l * .13)), i = floor(p);
    float a = h(i + l * 5.1), w = .05 + .09 * a;
    float2 e = frac(p) - .5 - (float2(h(i + 2.7), h(i + 6.3)) - .5) * .7; e.x += .08 * sin(t + a * 30);
    o += smoothstep(w, w * (l < 2 ? 0 : .4), length(e)) * step(.45, a) * (l < 2 ? .45 : .85 - l * .08) * k; }", 1),
        "luces" => ("
  o = pho(cam(u, .035), 0); float3 g = float3(1, .58, .26) * pow(f(q * 1.1 + float2(t * .06, -t * .03)), 2) * 1.1;
  for (int i = 0; i < 26; i++) { float a = h(float2(i, 3.1)), b = h(float2(i, 7.7)), w = .008 + .045 * b * b;
    float2 p = float2((a - .5) * 2 + .05 * sin(t * .3 + i), .55 - frac(h(float2(i, 5.9)) + t * .02 * (.5 + a)) * 1.1); float d = length(q - p);
    g += lerp(float3(1, .74, .42), float3(1, .92, .8), a) * smoothstep(w, w * .8, d) * (.3 + .4 * (1 - b)) * (.6 + .4 * sin(t * (.6 + a) + i)); }
  o = 1 - (1 - o) * (1 - saturate(g * k * .8));", 1),
        "niebla" => ("
  float2 v = cam(u, .035), p = q * float2(1.3, 2.3) + float2(t * .07, 0);
  float a = smoothstep(.28, .75, f(p + f(p * 1.7 - t * .04) * .9)) * (.3 + .7 * smoothstep(.1, 1, u.y)) * k * .85;
  o = lerp(pho(v, 0), pho(.5, 9) * .4 + float3(.48, .52, .56), a);", 1),
        // El de la letra de la canción: la seda, pero barata, que va a toda resolución.
        "letra" => ("
  float2 w = float2(n(q * 1.3 + t * .07), n(q * 1.3 + 7.2 - t * .06)); float v = n(q * 1.5 + w * 1.9 + t * .05);
  o = lerp(c[0].rgb, c[1].rgb, smoothstep(.15, .85, v)); o = lerp(o, c[2].rgb, smoothstep(.45, .95, w.x) * .85);
  o = lerp(o, c[3].rgb, smoothstep(.5, 1, w.y) * .75);", 1),
        // Y la carátula, enorme, desenfocada y oscura.
        "caratula" => ("
  o = pho(cam(u, .14), 4.5) * .42;", 1),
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

pub struct Scene {
    pub ctx: ID3D11DeviceContext,
    swap: IDXGISwapChain,
    push: ID3D11Buffer,
    pub size: (i32, i32),
    /// La parte de la foto que se ve.
    part: [f32; 2],
    pub colors: [[f32; 4]; 4],
    /// Con qué se dibuja: quien dibuje otra cosa encima los vuelve a poner (`rebind`).
    how: (Option<ID3D11VertexShader>, Option<ID3D11PixelShader>, [Option<ID3D11ShaderResourceView>; 2]),
}

type Compile = unsafe extern "system" fn(*const c_void, usize, PCSTR, *const c_void, *const c_void, PCSTR, PCSTR, u32, u32, *mut Option<ID3DBlob>, *mut Option<ID3DBlob>) -> HRESULT;
type Create = unsafe extern "system" fn(*mut c_void, D3D_DRIVER_TYPE, HMODULE, u32, *const D3D_FEATURE_LEVEL, u32, u32, *const DXGI_SWAP_CHAIN_DESC, *mut Option<IDXGISwapChain>, *mut Option<ID3D11Device>, *mut D3D_FEATURE_LEVEL, *mut Option<ID3D11DeviceContext>) -> HRESULT;

/// Las bibliotecas de video se piden aquí y no al enlazar: así el dock no las carga.
pub fn api<T: Copy>(dll: PCWSTR, name: PCSTR) -> Result<T> {
    let f = shell::function(dll, name).ok_or_else(|| Error::from(E_NOINTERFACE))?;
    // `T` es siempre un puntero a función, del mismo tamaño.
    Ok(unsafe { std::mem::transmute_copy(&f) })
}

/// Si no hay más tarjeta gráfica que la de mentira de Windows.
pub fn painted_by_cpu() -> bool {
    unsafe {
        let Ok(make) = api::<unsafe extern "system" fn(*const GUID, *mut Option<IDXGIFactory1>) -> HRESULT>(w!("dxgi.dll"), s!("CreateDXGIFactory1")) else { return true };
        let mut all = None;
        let _ = make(&IDXGIFactory1::IID, &mut all);
        // 0x1414 es Microsoft: su "adaptador básico" dibuja con el procesador.
        all.and_then(|f| f.EnumAdapters1(0).ok()).and_then(|a| a.GetDesc1().ok()).is_none_or(|d| d.VendorId == 0x1414)
    }
}

pub fn build(code: &str, entry: PCSTR, target: PCSTR) -> Result<ID3DBlob> {
    let compile: Compile = api(w!("d3dcompiler_47.dll"), s!("D3DCompile"))?;
    let (mut out, mut bad) = (None, None);
    unsafe { compile(code.as_ptr().cast(), code.len(), PCSTR::null(), std::ptr::null(), std::ptr::null(), entry, target, 0, 0, &mut out, &mut bad) }.ok()?;
    out.ok_or_else(|| E_FAIL.into())
}

/// Una foto en la tarjeta gráfica, con sus copias cada vez más pequeñas: sirven de desenfoque.
pub fn texture(dev: &ID3D11Device, ctx: &ID3D11DeviceContext, p: &Photo) -> Result<Option<ID3D11ShaderResourceView>> {
    let (w, h) = (p.wide() as u32, p.tall() as u32);
    let desc = D3D11_TEXTURE2D_DESC {
        Width: w,
        Height: h,
        ArraySize: 1,
        Format: DXGI_FORMAT_B8G8R8A8_UNORM,
        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
        BindFlags: (D3D11_BIND_SHADER_RESOURCE | D3D11_BIND_RENDER_TARGET).0 as u32,
        MiscFlags: D3D11_RESOURCE_MISC_GENERATE_MIPS.0 as u32,
        ..Default::default()
    };
    let (mut tex, mut view) = (None, None);
    unsafe {
        dev.CreateTexture2D(&desc, None, Some(&mut tex))?;
        let tex: ID3D11Texture2D = tex.ok_or_else(|| Error::from(E_FAIL))?;
        ctx.UpdateSubresource(&tex, 0, None, p.pixels().as_ptr().cast(), w * 4, 0);
        dev.CreateShaderResourceView(&tex, None, Some(&mut view))?;
        view.iter().for_each(|v| ctx.GenerateMips(v));
    }
    Ok(view)
}

/// Qué se mueve en una foto, en pequeño: en rojo el cielo y el agua, en verde las plantas.
/// ponytail: lo adivina por el color; si falla mucho, que se pueda pintar a mano.
fn moves(p: &Photo) -> Photo {
    let step = |x: f32, a: f32, b: f32| { let t = ((x - a) / (b - a)).clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) };
    let p = Photo::new(p.pixels(), p.wide() as i32, p.tall() as i32, (0.0, 0.0), (p.wide() as i32 / 160).max(1));
    let (w, h) = (p.wide() as usize, p.tall() as usize);
    let rgb = |c: u32| [16, 8, 0].map(|s| (c >> s & 255) as f32 / 255.0);
    let blue = |[r, g, b]: [f32; 3]| step((g + b) / 2.0 - r, 0.02, 0.08) * step(b - g, -0.1, -0.04);
    let high = &p.pixels()[..w * (h / 3).max(1)];
    // Lo blanco de arriba son nubes solo si el resto es cielo; si no, puede ser una pared.
    let sky = (high.iter().map(|c| blue(rgb(*c))).sum::<f32>() / high.len() as f32 * 4.0).min(1.0);
    // Lo que cambia de golpe es un borde, y al correrlo se vería doble.
    let calm = |i: usize| {
        let near = |j: usize| (0..3).map(|k| (rgb(p.pixels()[i])[k] - rgb(p.pixels()[j.min(w * h - 1)])[k]).abs()).fold(0.0, f32::max);
        1.0 - step(near(if i % w + 1 < w { i + 1 } else { i }).max(near(if i / w + 1 < h { i + w } else { i })), 0.06, 0.14)
    };
    let of = |(i, c): (usize, &u32)| {
        let c = rgb(*c);
        let [r, g, b] = c;
        let gray = 1.0 - step(r.max(g).max(b) - r.min(g).min(b), 0.08, 0.16);
        let cloud = if i / w * 100 < h * 55 { step((r + g + b) / 3.0, 0.55, 0.75) * gray * sky } else { 0.0 };
        let plant = step((g - r + 0.05).min(g - b), 0.02, 0.07);
        ((blue(c).max(cloud) * calm(i) * 255.0) as u32) << 16 | ((plant * 255.0) as u32) << 8
    };
    let px: Vec<u32> = p.pixels().iter().enumerate().map(of).collect();
    // Suave, y un poco hacia adentro: el borde de lo que está quieto no se toca.
    let soft = Photo::new(&px, w as i32, h as i32, (0.0, 0.0), 1).blurred(4.0);
    let px: Vec<u32> = soft.pixels().iter().map(|c| rgb(*c).iter().fold(0, |v, x| v << 8 | (step(*x, 0.75, 1.0) * 255.0) as u32)).collect();
    Photo::new(&px, w as i32, h as i32, (0.0, 0.0), 1)
}

/// Los cuatro colores de una escena, como los quiere la tarjeta. Si son menos, se repiten.
pub fn paints(colors: &[u32]) -> [[f32; 4]; 4] {
    std::array::from_fn(|i| [16, 8, 0, 24].map(|s| (colors[i % colors.len()] >> s & 255) as f32 / 255.0))
}

impl Scene {
    /// `whole`: a toda resolución aunque dibuje el procesador; es para un solo cuadro. `sharp`: también las escenas
    /// suaves, porque encima lleva letra; sin tarjeta gráfica, a la mitad.
    pub fn new(hwnd: HWND, w: i32, h: i32, name: &str, colors: &[u32], photo: Option<Photo>, whole: bool, sharp: bool) -> Result<Self> {
        let (body, part) = scene(name);
        let code = format!("{HEAD}{body}{TAIL}");
        let create: Create = api(w!("d3d11.dll"), s!("D3D11CreateDeviceAndSwapChain"))?;
        unsafe {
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
            let (small, part) = if whole { (1, 1) } else if sharp { (2, 1) } else { (if photo.is_some() { 2 } else { part.max(2) * 2 }, part) };
            let gpu = if painted_by_cpu() { Err(E_FAIL.into()) } else { start(D3D_DRIVER_TYPE_HARDWARE, part) };
            // O si la tarjeta no pudo.
            let (w, h) = gpu.or_else(|_| start(D3D_DRIVER_TYPE_WARP, small))?;
            let (Some(swap), Some(dev), Some(ctx)) = (swap, dev, ctx) else { return Err(E_FAIL.into()) };
            let (vs, ps) = (build(&code, s!("vs"), s!("vs_4_0"))?, build(&code, s!("ps"), s!("ps_4_0"))?);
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
            let (mut seen, mut pics) = ([1.0; 2], [None, None]);
            if let Some(p) = photo {
                let c = crop((p.wide(), p.tall()), (w as f32, h as f32));
                seen = [c.right - c.left, c.bottom - c.top];
                pics = [texture(&dev, &ctx, &p)?, texture(&dev, &ctx, &moves(&p))?];
                ctx.PSSetShaderResources(0, Some(&pics));
            }
            Ok(Self { ctx, swap, push: push.ok_or_else(|| Error::from(E_FAIL))?, size: (w, h), part: seen, colors: paints(colors), how: (v, p, pics) })
        }
    }

    pub fn rebind(&self) {
        unsafe {
            self.ctx.VSSetShader(self.how.0.as_ref(), None);
            self.ctx.PSSetShader(self.how.1.as_ref(), None);
            self.ctx.PSSetConstantBuffers(0, Some(&[Some(self.push.clone())]));
            self.ctx.PSSetShaderResources(0, Some(&self.how.2));
            self.ctx.OMSetBlendState(None, None, u32::MAX);
            self.ctx.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
        }
    }

    /// Lo dibujado, para guardarlo.
    pub fn copy(&self) -> Result<Photo> {
        unsafe {
            let back: ID3D11Texture2D = self.swap.GetBuffer(0)?;
            let (dev, mut desc, mut tex) = (back.GetDevice()?, D3D11_TEXTURE2D_DESC::default(), None);
            back.GetDesc(&mut desc);
            (desc.Usage, desc.BindFlags, desc.CPUAccessFlags, desc.MiscFlags) = (D3D11_USAGE_STAGING, 0, D3D11_CPU_ACCESS_READ.0 as u32, 0);
            dev.CreateTexture2D(&desc, None, Some(&mut tex))?;
            let tex = tex.ok_or_else(|| Error::from(E_FAIL))?;
            self.ctx.CopyResource(&tex, &back);
            let mut map = D3D11_MAPPED_SUBRESOURCE::default();
            self.ctx.Map(&tex, 0, D3D11_MAP_READ, 0, Some(&mut map))?;
            let (w, h) = self.size;
            let px: Vec<u32> = (0..h as usize).flat_map(|y| std::slice::from_raw_parts(map.pData.cast::<u8>().add(y * map.RowPitch as usize).cast::<u32>(), w as usize)).map(|c| c & 0xffffff).collect();
            self.ctx.Unmap(&tex, 0);
            Ok(Photo::new(&px, w, h, (0.0, 0.0), 1))
        }
    }

    pub fn paint(&self, t: f32, z: f32, mouse: [f32; 2]) {
        let push = Push { size: [self.size.0 as f32, self.size.1 as f32], t, z, mouse, y: self.part, colors: self.colors };
        unsafe {
            self.ctx.UpdateSubresource(&self.push, 0, None, (&raw const push).cast(), 0, 0);
            self.ctx.Draw(3, 0);
        }
    }

    fn draw(&self, t: f32, z: f32, mouse: [f32; 2], every: u32) -> bool {
        self.paint(t, z, mouse);
        self.show(every)
    }

    pub fn show(&self, every: u32) -> bool {
        unsafe { self.swap.Present(every, DXGI_PRESENT(0)) }.is_ok()
    }
}

/// Lo que cuenta el reproductor, desde otro hilo.
#[implement(IMFMediaEngineNotify)]
struct Ears(isize);

impl IMFMediaEngineNotify_Impl for Ears_Impl {
    fn EventNotify(&self, event: u32, _: usize, _: u32) -> Result<()> {
        let msg = match MF_MEDIA_ENGINE_EVENT(event as i32) {
            // Con el primer cuadro otra vez: antes de él, a veces no hace caso de la medida.
            MF_MEDIA_ENGINE_EVENT_LOADEDMETADATA | MF_MEDIA_ENGINE_EVENT_FIRSTFRAMEREADY => WM_READY,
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

/// El motor de video de Windows, que dibuja en esa ventana y le avisa con `WM_READY` y `WM_BAD`.
pub fn engine(hwnd: HWND, mute: bool) -> Result<IMFMediaEngineEx> {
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
        make.CreateInstance(if mute { MF_MEDIA_ENGINE_FORCEMUTE.0 as u32 } else { 0 }, &set)?.cast()
    }
}

fn video(hwnd: HWND, path: &str, speed: f64) -> Result<IMFMediaEngineEx> {
    let e = engine(hwnd, true)?;
    unsafe {
        e.SetMuted(true)?;
        e.SetLoop(true)?;
        e.SetDefaultPlaybackRate(speed)?;
        e.SetSource(&BSTR::from(path))?;
        e.Play()?;
        Ok(e)
    }
}

/// La parte del video o la foto que llena la pantalla sin deformarse.
fn crop((vw, vh): (f32, f32), (w, h): (f32, f32)) -> MFVideoNormalizedRect {
    let k = (w / h) / (vw / vh);
    let (x, y) = ((1.0 - k.min(1.0)) / 2.0, (1.0 - (1.0 / k).min(1.0)) / 2.0);
    MFVideoNormalizedRect { left: x, top: y, right: 1.0 - x, bottom: 1.0 - y }
}

/// Dónde se pone la ventana: dentro de quién, y debajo de cuál.
pub fn behind() -> Option<(HWND, Option<HWND>, bool)> {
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

pub fn monitors() -> Vec<RECT> {
    unsafe extern "system" fn add(_: HMONITOR, _: HDC, r: *mut RECT, out: LPARAM) -> BOOL {
        unsafe { (*(out.0 as *mut Vec<RECT>)).push(*r) };
        true.into()
    }
    let mut out: Vec<RECT> = vec![];
    let _ = unsafe { EnumDisplayMonitors(None, None, Some(add), LPARAM(&raw mut out as isize)) };
    out
}

/// Qué monitores están tapados por una ventana a pantalla completa o maximizada.
pub fn hidden(all: &[RECT]) -> Vec<bool> {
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

pub fn unplugged() -> bool {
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
    /// Ya se vio algo: antes de eso no descansa, o se quedaría vacío.
    seen: bool,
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

/// `--escenas <carpeta> <ancho> <alto> [cuál]`: un cuadro de cada escena, para las muestras y
/// para la imagen quieta. En su proceso, para que el dock no cargue la tarjeta gráfica.
pub fn shots(args: &[String]) -> Result<()> {
    let [dir, w, h, which @ ..] = args else { return Err(E_INVALIDARG.into()) };
    let (w, h) = (w.parse().unwrap_or(1), h.parse().unwrap_or(1));
    if which == ["letras"] {
        return crate::verse::shots(std::path::Path::new(dir), w, h);
    }
    let hwnd = unsafe { CreateWindowExW(WINDOW_EX_STYLE(0), w!("STATIC"), None, WS_POPUP, 0, 0, w, h, None, None, None, None)? };
    for (i, spec) in config::LIVE.iter().map(|l| l.2).enumerate().filter(|(_, s)| which.is_empty() || which[0] == *s) {
        let (name, colors) = config::live(spec).ok_or_else(|| Error::from(E_INVALIDARG))?;
        let s = Scene::new(hwnd, w, h, name, &colors, None, true, false)?;
        s.paint(40.0, 1.0, [0.0; 2]);
        std::fs::write(std::path::Path::new(dir).join(format!("{i}.bmp")), s.copy()?.bmp()).map_err(|_| Error::from(E_FAIL))?;
    }
    Ok(())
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
            let show = match (config::motion(&cfg.live), config::live(&cfg.live)) {
                (Some(name), _) => {
                    // La borraron o no se puede leer: queda la quieta.
                    let Some(photo) = wall::photo(cfg, w, h) else { return Ok(UNREADABLE) };
                    Show::Scene(Scene::new(hwnd, w, h, name, &[0], Some(photo), false, false)?)
                }
                (_, Some((name, colors))) => Show::Scene(Scene::new(hwnd, w, h, name, &colors, None, false, false)?),
                _ => Show::Video(video(hwnd, &cfg.live, cfg.live_speed as f64)?),
            };
            // Justo debajo de los iconos y encima del fondo quieto.
            let _ = SetWindowPos(hwnd, under, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW);
            all.push(Screen { area: *area, show, asleep: false, seen: false });
        }
        let hz = GetDeviceCaps(GetDC(None).into(), VREFRESH).max(30) as f32;
        let every = (hz / cfg.live_fps).round().clamp(1.0, 4.0) as u32;
        let frame = Duration::from_secs_f32(1.0 / cfg.live_fps);
        // Empieza en cualquier momento: así no se ve siempre igual al encender.
        let mut t = (std::process::id() % 1000) as f32;
        let (mut last, mut looked, mut mouse) = (Instant::now(), None::<Instant>, [0.0f32; 2]);
        // Arranca igual a la foto quieta y se va soltando: no se nota el cambio.
        let mut calm = 0.0f32;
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
                // Con la letra de la canción encima no se ve: también descansa.
                let sung = FindWindowExW(Some(host), None, w!("DockitoLetras"), None).is_ok_and(|h| IsWindowVisible(h).as_bool());
                let rest = cfg.live_battery && unplugged() || sung;
                for (s, hid) in all.iter_mut().zip(hidden(&areas)) {
                    if let Show::Video(e) = &s.show {
                        s.seen |= e.GetCurrentTime() > 0.0;
                    }
                    let asleep = s.seen && (hid || rest);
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
            let dt = (now - last).as_secs_f32().min(0.1);
            t += dt * cfg.live_speed;
            calm = (calm + dt / 3.0).min(1.0);
            let z = calm * calm * (3.0 - 2.0 * calm) * cfg.live_force;
            last = now;
            let mut p = POINT::default();
            let _ = GetCursorPos(&mut p);
            let mut first = true;
            for s in &mut all {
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
                if !d.draw(t, z, mouse, if first { every } else { 0 }) {
                    return Ok(0);
                }
                (first, s.seen) = (false, true);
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
        for (_, _, spec) in config::MOTIONS {
            assert!(scene(config::motion(spec).unwrap()).0 != scene("seda").0, "{spec}");
        }
    }

    #[test]
    fn every_scene_compiles() {
        let own = config::LIVE.iter().chain(&config::MOTIONS).map(|l| config::motion(l.2).unwrap_or_else(|| config::live(l.2).unwrap().0));
        for name in own.chain(["letra", "caratula"]) {
            build(&format!("{HEAD}{}{TAIL}", scene(name).0), s!("ps"), s!("ps_4_0")).unwrap_or_else(|e| panic!("{name}: {e}"));
        }
    }

    #[test]
    fn only_nature_moves() {
        // Cielo arriba, piel en el medio y pasto abajo.
        let px: Vec<u32> = (0..160 * 90).map(|i| match i / 160 { 0..30 => 0x7ab0e8, 30..60 => 0xe0a888, _ => 0x4a8a30 }).collect();
        let m = moves(&Photo::new(&px, 160, 90, (0.0, 0.0), 1));
        assert_eq!([10, 45, 80].map(|y| m.pixels()[y * 160 + 80]), [0xff0000, 0, 0x00ff00]);
        // Una pared blanca no es una nube.
        let m = moves(&Photo::new(&vec![0xf0eeec; 160 * 90], 160, 90, (0.0, 0.0), 1));
        assert!(m.pixels().iter().all(|p| *p == 0));
    }
}
