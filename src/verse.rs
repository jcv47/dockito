//! La letra de la canción que suena, como fondo de pantalla: cada palabra entra con la música, enorme y animada.
//! Vive en su proceso (`--letras`), en ventanas detrás de los iconos y encima del fondo de siempre: aparece cuando una
//! canción con letra sincronizada suena, se queda quieta con la pausa, y se quita dejando ver el fondo de cada quien.
//! El dock lo abre al sonar música y lo cierra en los juegos; aquí se va solo al rato de no sonar nada.

use crate::{config::{self, Config}, dock::{self, wall}, draw::Photo, live::{self, Scene}, lyrics::{self, Verses, Word}, media::{self, Media, Song}, poster::{self, Inks, Quad, Said}, shell};
use std::{collections::HashMap, sync::{Arc, Mutex}, time::{Duration, Instant}};
use windows::{
    Win32::{
        Foundation::*,
        Graphics::{Direct3D::*, Direct3D11::*, Dxgi::Common::*, Gdi::*},
        System::{LibraryLoader::GetModuleHandleW, Threading::*},
        UI::WindowsAndMessaging::*,
    },
    core::*,
};

/// Con la música en pausa tanto rato, vuelve el fondo; y si no suena nada, el proceso se cierra.
const PATIENCE: Duration = Duration::from_secs(30);
/// Lo que se espera la letra de la canción siguiente antes de devolver el fondo: suele llegar en medio segundo.
const BETWEEN: Duration = Duration::from_secs(3);

const CODE: &str = "
cbuffer b : register(b0) { float4 m; float4 p; float4 uv; float4 c0; float4 c1; float4 r; }
Texture2D pic : register(t0); SamplerState ss : register(s0);
struct V { float4 at : SV_Position; float2 u : TEXCOORD0; };
V vs(uint i : SV_VertexID) { float2 k = float2(i & 1, i >> 1), s = k * 2 - 1; float w = 1 - p.z * s.y; V o;
  float2 q = p.xy + float2(dot(m.xy, s), dot(m.zw, s)) / w;
  o.at = float4(float2(q.x / r.x * 2, -q.y * 2) * w, 0, w); o.u = lerp(uv.xy, uv.zw, k); return o; }
float4 ps(V i) : SV_Target {
  if (p.w > 1.5) return c0;
  if (p.w > .5) return float4(pic.Sample(ss, i.u).rgb, c0.a);
  return float4(lerp(c0.rgb, c1.rgb, i.u.y), pic.SampleBias(ss, i.u, r.y).r * c0.a); }
";

#[repr(C)]
#[derive(Default, Clone, Copy)]
struct Push {
    m: [f32; 4],
    p: [f32; 4],
    uv: [f32; 4],
    c0: [f32; 4],
    c1: [f32; 4],
    r: [f32; 4],
}

/// Una palabra ya dibujada en la tarjeta gráfica.
struct Cast {
    view: Option<ID3D11ShaderResourceView>,
    wide: f32,
    cuts: Vec<f32>,
}

/// Lo que escribe palabras encima de una escena.
struct Pen {
    vs: Option<ID3D11VertexShader>,
    ps: Option<ID3D11PixelShader>,
    push: ID3D11Buffer,
    blend: Option<ID3D11BlendState>,
    dev: ID3D11Device,
    cast: HashMap<(usize, String), Cast>,
}

/// La letra de cada estilo: su fuente, su grosor y si va en mayúsculas.
const FACES: [(PCWSTR, i32, bool); 4] = [(w!("Segoe UI Black"), 900, true), (w!("Georgia"), 700, true), (w!("Georgia"), 700, false), (w!("Segoe UI Black"), 900, false)];

fn cased(look: usize, text: &str) -> String {
    if FACES[look].2 { text.to_uppercase() } else { text.into() }
}

/// La palabra en blanco y transparente, de `em` píxeles la letra: ancho, alto, cuánto tapa cada punto, y dónde acaba cada letra.
fn drawn(look: usize, text: &str, em: i32) -> Option<(i32, i32, Vec<u8>, Vec<f32>)> {
    let (face, weight, _) = FACES[look];
    let s: Vec<u16> = text.encode_utf16().take(60).collect();
    unsafe {
        let probe = CreateCompatibleDC(None);
        let font = CreateFontW(-em, 0, 0, 0, weight, 0, 0, 0, DEFAULT_CHARSET, OUT_TT_PRECIS, CLIP_DEFAULT_PRECIS, ANTIALIASED_QUALITY, 0, face);
        let old = SelectObject(probe, font.into());
        let (mut size, mut ends, mut tm, mut cap) = (SIZE::default(), vec![0i32; s.len()], TEXTMETRICW::default(), GLYPHMETRICS::default());
        let _ = GetTextExtentExPointW(probe, PCWSTR(s.as_ptr()), s.len() as i32, 0, None, Some(ends.as_mut_ptr()), &mut size);
        let _ = GetTextMetricsW(probe, &mut tm);
        let same = MAT2 { eM11: FIXED { value: 1, fract: 0 }, eM22: FIXED { value: 1, fract: 0 }, ..Default::default() };
        GetGlyphOutlineW(probe, 'H' as u32, GGO_METRICS, &mut cap, 0, None, &same);
        SelectObject(probe, old);
        let _ = DeleteDC(probe);
        // Lo que sobra arriba es para las tildes, y abajo para las colas.
        let tall = if cap.gmBlackBoxY == 0 { em * 7 / 10 } else { cap.gmBlackBoxY as i32 };
        let (side, over, below) = (em / 12, em * 19 / 100, em * if FACES[look].2 { 14 } else { 24 } / 100);
        let (w, h) = (size.cx + 2 * side, tall + over + below);
        let made = shell::dib(w, h).map(|(dc, bmp, px)| {
            let old = SelectObject(dc, font.into());
            SetTextColor(dc, COLORREF(0xffffff));
            SetBkMode(dc, TRANSPARENT);
            let _ = TextOutW(dc, side, over + tall - tm.tmAscent, &s);
            let _ = GdiFlush();
            SelectObject(dc, old);
            let a = std::slice::from_raw_parts(px, (w * h) as usize).iter().map(|c| (c >> 8 & 255) as u8).collect();
            let _ = DeleteDC(dc);
            let _ = DeleteObject(bmp.into());
            a
        });
        let _ = DeleteObject(font.into());
        // Las letras que se unen (árabe, hindi…) y las que ocupan dos sitios no se pueden separar.
        let apart = text.chars().all(|c| (c as u32) < 0x590 || ('\u{3000}'..='\u{9fff}').contains(&c));
        let mut cuts: Vec<f32> = if apart { ends.iter().map(|e| (side + e) as f32 / w as f32).collect() } else { vec![1.0] };
        cuts.last_mut().iter_mut().for_each(|c| **c = 1.0);
        Some((w, h, made?, cuts))
    }
}

impl Pen {
    fn new(scene: &Scene) -> Result<Self> {
        unsafe {
            let dev = scene.ctx.GetDevice()?;
            let bytes = |b: &ID3DBlob| std::slice::from_raw_parts(b.GetBufferPointer().cast::<u8>(), b.GetBufferSize());
            let (v, p) = (live::build(CODE, s!("vs"), s!("vs_4_0"))?, live::build(CODE, s!("ps"), s!("ps_4_0"))?);
            let (mut vs, mut ps, mut push, mut blend) = (None, None, None, None);
            dev.CreateVertexShader(bytes(&v), None, Some(&mut vs))?;
            dev.CreatePixelShader(bytes(&p), None, Some(&mut ps))?;
            let room = D3D11_BUFFER_DESC { ByteWidth: size_of::<Push>() as u32, BindFlags: D3D11_BIND_CONSTANT_BUFFER.0 as u32, ..Default::default() };
            dev.CreateBuffer(&room, None, Some(&mut push))?;
            let mut how = D3D11_BLEND_DESC::default();
            how.RenderTarget[0] = D3D11_RENDER_TARGET_BLEND_DESC {
                BlendEnable: true.into(), SrcBlend: D3D11_BLEND_SRC_ALPHA, DestBlend: D3D11_BLEND_INV_SRC_ALPHA, BlendOp: D3D11_BLEND_OP_ADD,
                SrcBlendAlpha: D3D11_BLEND_ONE, DestBlendAlpha: D3D11_BLEND_ONE, BlendOpAlpha: D3D11_BLEND_OP_MAX, RenderTargetWriteMask: D3D11_COLOR_WRITE_ENABLE_ALL.0 as u8,
            };
            dev.CreateBlendState(&how, Some(&mut blend))?;
            Ok(Self { vs, ps, push: push.ok_or_else(|| Error::from(E_FAIL))?, blend, dev, cast: HashMap::new() })
        }
    }

    /// Deja lista una palabra. `em`: el alto de la letra, en píxeles.
    fn prepare(&mut self, ctx: &ID3D11DeviceContext, look: usize, text: &str, em: i32) {
        let key = (look, cased(look, text));
        if self.cast.contains_key(&key) {
            return;
        }
        let made = || -> Result<Cast> {
            let (w, h, a, cuts) = drawn(look, &key.1, em).ok_or_else(|| Error::from(E_FAIL))?;
            let desc = D3D11_TEXTURE2D_DESC {
                Width: w as u32, Height: h as u32, ArraySize: 1, Format: DXGI_FORMAT_R8_UNORM, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                BindFlags: (D3D11_BIND_SHADER_RESOURCE | D3D11_BIND_RENDER_TARGET).0 as u32, MiscFlags: D3D11_RESOURCE_MISC_GENERATE_MIPS.0 as u32, ..Default::default()
            };
            let (mut tex, mut view) = (None, None);
            unsafe {
                self.dev.CreateTexture2D(&desc, None, Some(&mut tex))?;
                let tex: ID3D11Texture2D = tex.ok_or_else(|| Error::from(E_FAIL))?;
                ctx.UpdateSubresource(&tex, 0, None, a.as_ptr().cast(), w as u32, 0);
                self.dev.CreateShaderResourceView(&tex, None, Some(&mut view))?;
                view.iter().for_each(|v| ctx.GenerateMips(v));
            }
            Ok(Cast { view, wide: w as f32 / h as f32, cuts })
        };
        // Si no se pudo (una palabra larguísima), queda vacía: las demás siguen.
        let c = made().unwrap_or(Cast { view: None, wide: 1.0, cuts: vec![1.0] });
        self.cast.insert(key, c);
    }

    fn begin(&self, ctx: &ID3D11DeviceContext) {
        unsafe {
            ctx.VSSetShader(self.vs.as_ref(), None);
            ctx.PSSetShader(self.ps.as_ref(), None);
            let b = [Some(self.push.clone())];
            ctx.VSSetConstantBuffers(0, Some(&b));
            ctx.PSSetConstantBuffers(0, Some(&b));
            ctx.OMSetBlendState(self.blend.as_ref(), None, u32::MAX);
            ctx.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLESTRIP);
        }
    }

    fn put(&self, ctx: &ID3D11DeviceContext, view: Option<&ID3D11ShaderResourceView>, push: &Push) {
        unsafe {
            ctx.PSSetShaderResources(0, Some(&[view.cloned()]));
            ctx.UpdateSubresource(&self.push, 0, None, std::ptr::from_ref(push).cast(), 0, 0);
            ctx.Draw(4, 0);
        }
    }

    /// Toda la pantalla: una imagen (`view`) o un color.
    fn sheet(&self, ctx: &ID3D11DeviceContext, view: Option<&ID3D11ShaderResourceView>, rgb: u32, a: f32, ar: f32) {
        let kind = if view.is_some() { 1.0 } else { 2.0 };
        self.put(ctx, view, &Push { m: [ar / 2.0, 0.0, 0.0, 0.5], p: [0.0, 0.0, 0.0, kind], uv: [0.0, 0.0, 1.0, 1.0], c0: paint(rgb, a), r: [ar, 0.0, 0.0, 0.0], ..Default::default() });
    }

    fn word(&self, ctx: &ID3D11DeviceContext, c: &Cast, q: &Quad, inks: [u32; 2], ar: f32) {
        let (s, k) = q.turn.sin_cos();
        let (x, y) = (q.size.0 / 2.0, q.size.1 / 2.0);
        let rgb = inks[q.ink];
        let base = Push { m: [k * x, -s * y, s * x, k * y], p: [q.at.0, q.at.1, q.far, 0.0], uv: [q.part.0, 0.0, q.part.1, 1.0], c0: paint(rgb, q.a), c1: paint(crate::icons::mix(rgb, inks[1 - q.ink], 0.22), q.a), r: [ar, q.soft, 0.0, 0.0] };
        let moved = |by: f32, rgb: u32, a: f32, soft: f32| Push { p: [q.at.0 + by * 0.45, q.at.1 + by, q.far, 0.0], c0: paint(rgb, a), c1: paint(rgb, a), r: [ar, soft, 0.0, 0.0], ..base };
        if q.deep > 0.0 {
            // Una sombra suave, y el canto del bloque hacia abajo.
            self.put(ctx, c.view.as_ref(), &moved(q.deep * 1.7, 0, q.a * 0.45, q.soft + 3.5));
            let side = crate::icons::mix(rgb, 0, 0.58);
            for n in (1..=6).rev() {
                self.put(ctx, c.view.as_ref(), &moved(q.deep * q.size.1.min(0.4) * 2.5 * n as f32 / 6.0, side, q.a, q.soft));
            }
        }
        self.put(ctx, c.view.as_ref(), &base);
    }
}

fn paint(rgb: u32, a: f32) -> [f32; 4] {
    let [r, g, b, _] = live::paints(&[rgb])[0];
    [r, g, b, a]
}

/// Una canción con su letra, ya repartida en palabras.
struct Sheet {
    verses: Verses,
    /// Todas las palabras seguidas, y dónde empieza cada verso en ellas.
    words: Vec<Word>,
    starts: Vec<usize>,
    /// Sus colores: con fondo oscuro, y con fondo claro.
    inks: [Inks; 2],
}

impl Sheet {
    fn new(verses: Verses, song: &Song, accent: u32) -> Self {
        let (mut words, mut starts) = (vec![], vec![]);
        for i in 0..verses.len() {
            starts.push(words.len());
            words.extend(lyrics::words(&verses, i));
        }
        starts.push(words.len());
        let (cover, tint) = song.art.as_ref().map_or((vec![accent], accent), |a| (a.blur.px.clone(), a.tint));
        Self { verses, words, starts, inks: [false, true].map(|b| poster::inks(&cover, tint, b)) }
    }

    fn verse(&self, t: f32) -> Option<usize> {
        self.verses.partition_point(|v| v.0 <= t).checked_sub(1)
    }
}

/// El fondo de una pantalla.
struct Screen {
    area: RECT,
    hwnd: HWND,
    scene: Scene,
    pen: Pen,
    /// El fondo de siempre, para pasar de uno a otro sin corte.
    old: Option<ID3D11ShaderResourceView>,
    hid: bool,
    /// Ya se dibujó algo.
    seen: bool,
}

impl Drop for Screen {
    fn drop(&mut self) {
        let _ = unsafe { DestroyWindow(self.hwnd) };
    }
}

/// Un dibujo entero: la escena, las palabras y, si está entrando o saliendo, el fondo de siempre encima.
struct Frame<'a> {
    sheet: &'a Sheet,
    cfg: &'a Config,
    /// En qué segundo va la canción, y el reloj de la escena.
    t: f32,
    clock: f32,
    dt: f32,
    /// Cuánto se ve: 0 es el fondo de siempre.
    shown: f32,
}

impl Frame<'_> {
    fn draw(&self, n: usize, scene: &mut Scene, pen: &mut Pen, old: Option<&ID3D11ShaderResourceView>) {
        let (w, h) = (scene.size.0 as f32, scene.size.1 as f32);
        let (ar, em) = (w / h, (h * 0.34).clamp(60.0, 560.0) as i32);
        let s = self.sheet;
        let now = s.verse(self.t);
        let plain = self.cfg.words_back == "colores";
        let look = |v: usize| poster::look(&self.cfg.words_looks, n, v);
        let inks = |l: usize| &s.inks[(plain && l == 2) as usize];
        // Las de este verso, las del que sigue y, en el túnel, las de antes.
        let about = now.unwrap_or(0);
        let mut keep = vec![];
        for v in about.saturating_sub(1)..(about + 2).min(s.verses.len()) {
            let l = look(v);
            let from = if l == 1 { s.starts[v].saturating_sub(8) } else { s.starts[v] };
            for w in &s.words[from..s.starts[v + 1]] {
                pen.prepare(&scene.ctx, l, &w.text, em);
                keep.push((l, cased(l, &w.text)));
            }
        }
        if pen.cast.len() > 90 {
            pen.cast.retain(|k, _| keep.contains(k));
        }
        // El color pasa con calma de una canción o un estilo al otro.
        let want = live::paints(&inks(look(about)).0);
        let k = if self.dt == 0.0 { 1.0 } else { (self.dt * 3.5).min(1.0) };
        scene.colors.iter_mut().flatten().zip(want.iter().flatten()).for_each(|(c, to)| *c += (to - *c) * k);
        scene.rebind();
        scene.paint(self.clock, self.cfg.live_force, [0.0; 2]);
        pen.begin(&scene.ctx);
        if self.cfg.words_back == "mio" {
            pen.sheet(&scene.ctx, None, 0, 0.5, ar);
        }
        let show = |v: usize, gone: Option<f32>| {
            let l = look(v);
            let range = if l == 1 { s.starts[v].saturating_sub(8)..s.starts[v + 1] } else { s.starts[v]..s.starts[v + 1] };
            let words = &s.words[range];
            let cast: Vec<&Cast> = words.iter().filter_map(|w| pen.cast.get(&(l, cased(l, &w.text)))).collect();
            if cast.len() != words.len() {
                return;
            }
            let said: Vec<Said> = words.iter().zip(&cast).map(|(w, c)| Said { wide: c.wide, from: w.from, to: w.to, cuts: c.cuts.clone() }).collect();
            for q in poster::lay(l, &said, ar, self.t, gone) {
                pen.word(&scene.ctx, cast[q.word], &q, inks(l).1, ar);
            }
        };
        if let Some(v) = now {
            // El verso de antes se está yendo. Entre dos del túnel no hay corte: son las mismas palabras.
            if let Some(b) = v.checked_sub(1).filter(|b| !(look(*b) == 1 && look(v) == 1 && s.starts[v + 1] > s.starts[v])) {
                let gone = self.t - s.verses[v].0;
                if gone < 0.3 {
                    show(b, Some(gone));
                }
            }
            show(v, None);
        }
        if self.shown < 1.0 {
            let k = self.shown * self.shown * (3.0 - 2.0 * self.shown);
            // Sin foto, el color liso de Windows.
            let flat = unsafe { GetSysColor(COLOR_DESKTOP) };
            pen.sheet(&scene.ctx, old, (flat & 255) << 16 | flat & 0xff00 | flat >> 16 & 255, 1.0 - k, ar);
        }
    }
}

/// La escena de atrás, según lo elegido: colores de la carátula, la carátula, o el fondo de cada quien.
fn backdrop(hwnd: HWND, (w, h): (i32, i32), cfg: &Config, sheet: &Sheet, song: Option<&Song>, whole: bool) -> Result<Scene> {
    let colors = sheet.inks[0].0;
    let cover = song.and_then(|s| s.art.as_ref()).map(|a| Photo::new(&a.big.px, a.big.n, a.big.n, (0.0, 0.0), 1));
    let mine = || match (config::motion(&cfg.live), config::live(&cfg.live)) {
        (None, Some((name, colors))) => Some((name, colors, None)),
        (m, _) => wall::sample(cfg, w, h).map(|p| (m.unwrap_or("camara"), vec![0], Some(p))),
    };
    let (name, colors, photo) = match &*cfg.words_back {
        "caratula" if cover.is_some() => ("caratula", vec![0], cover),
        "mio" => mine().unwrap_or(("letra", colors.to_vec(), None)),
        _ => ("letra", colors.to_vec(), None),
    };
    Scene::new(hwnd, w, h, name, &colors, photo, whole, true)
}

extern "system" fn proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_ERASEBKGND => LRESULT(1),
        WM_NCHITTEST => LRESULT(HTTRANSPARENT as isize),
        _ => unsafe { DefWindowProcW(h, msg, wp, lp) },
    }
}

/// `--letras <ventana del dock>`.
pub fn run(dock: Option<&str>) {
    let dock = HWND(dock.and_then(|d| d.parse::<isize>().ok()).unwrap_or_default() as *mut _);
    let code = hear(dock, &shell::config()).map(|_| 0).unwrap_or_else(|e| {
        let _ = std::fs::write(shell::dir().join("error-letras.txt"), e.to_string());
        live::UNREADABLE
    });
    std::process::exit(code);
}

/// Abre una ventana por pantalla, todavía igual al fondo de siempre.
fn open(host: HWND, under: Option<HWND>, layers: bool, areas: &[RECT], cfg: &Config, sheet: &Sheet, song: &Song) -> Result<Vec<Screen>> {
    let class = w!("DockitoLetras");
    let wall = crate::pc::current_wallpaper();
    areas.iter().map(|area| unsafe {
        let mut p = [POINT { x: area.left, y: area.top }];
        MapWindowPoints(None, Some(host), &mut p);
        let (w, h) = (area.right - area.left, area.bottom - area.top);
        let ex = WS_EX_NOACTIVATE | WS_EX_TRANSPARENT | if layers { WS_EX_LAYERED } else { WINDOW_EX_STYLE(0) };
        let hwnd = CreateWindowExW(ex, class, None, WS_CHILD | WS_DISABLED | WS_CLIPSIBLINGS, p[0].x, p[0].y, w, h, Some(host), None, Some(GetModuleHandleW(None)?.into()), None)?;
        if layers {
            let _ = SetLayeredWindowAttributes(hwnd, COLORREF(0), 255, LWA_ALPHA);
        }
        let made = backdrop(hwnd, (w, h), cfg, sheet, Some(song), false).and_then(|scene| {
            let pen = Pen::new(&scene)?;
            let old = Some(&wall).filter(|w| !w.is_empty()).and_then(|wall| media::picture(wall, (scene.size.0 as u32, scene.size.1 as u32), true).ok()).and_then(|s| live::texture(&pen.dev, &scene.ctx, &centered(&s, scene.size)).ok().flatten());
            Ok((scene, pen, old))
        });
        let (scene, pen, old) = made.inspect_err(|_| _ = DestroyWindow(hwnd))?;
        Ok(Screen { area: *area, hwnd, scene, pen, old, hid: false, seen: false })
    }).collect::<Result<Vec<_>>>().inspect(|all| all.iter().for_each(|s| {
        // Justo debajo de los iconos: por encima del fondo en movimiento, si hay.
        let _ = unsafe { SetWindowPos(s.hwnd, under.or(Some(HWND_TOP)), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE) };
    }))
}

/// El centro de la imagen, del tamaño de la pantalla: así la pone Windows al «rellenar».
fn centered(s: &crate::draw::Shot, (w, h): (i32, i32)) -> Photo {
    let (x0, y0) = (((s.w - w) / 2).max(0), ((s.h - h) / 2).max(0));
    let (w, h) = (w.min(s.w), h.min(s.h));
    let px: Vec<u32> = (0..h).flat_map(|y| (0..w).map(move |x| (x, y))).map(|(x, y)| s.px[((y + y0) * s.w + x + x0) as usize]).collect();
    Photo::new(&px, w, h, (0.0, 0.0), 1)
}

type Asked = Arc<Mutex<Option<Verses>>>;

fn hear(dock: HWND, cfg: &Config) -> Result<()> {
    // A esta le avisa la música. No se ve.
    let ears = unsafe { CreateWindowExW(WINDOW_EX_STYLE(0), w!("STATIC"), None, WS_POPUP, 0, 0, 1, 1, None, None, None, None)? };
    let music = Media::new(ears, WM_APP, 320);
    show(dock, cfg, || music.song(), dock::words)
}

/// `song`: lo que suena; `ask`: pide la letra de `artista\ntítulo`, que llega después.
fn show(dock: HWND, cfg: &Config, song_now: impl Fn() -> Option<Arc<Song>>, ask: impl Fn(String, f32) -> Asked) -> Result<()> {
    unsafe {
        let _ = SetPriorityClass(GetCurrentProcess(), BELOW_NORMAL_PRIORITY_CLASS);
        let inst: HINSTANCE = GetModuleHandleW(None)?.into();
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), hInstance: inst, lpszClassName: w!("DockitoLetras"), ..Default::default() });
        let Some((host, under, layers)) = live::behind() else { return Ok(()) };
        let areas = live::monitors();
        let hz = GetDeviceCaps(GetDC(None).into(), VREFRESH).max(30) as f32;
        let every = (hz / cfg.live_fps).round().clamp(1.0, 4.0) as u32;
        let frame = Duration::from_secs_f32(1.0 / cfg.live_fps);
        let mut all: Vec<Screen> = vec![];
        let mut asked: Option<(String, Asked)> = None;
        let mut since = Instant::now();
        // Por dónde iba la canción: al irse, las palabras se quedan donde estaban.
        let mut spot = 0.0f32;
        let mut sheet: Option<(String, Sheet)> = None;
        let (mut last, mut looked, mut played) = (Instant::now(), None::<Instant>, Instant::now());
        let (mut clock, mut shown, mut still) = ((std::process::id() % 500) as f32, 0.0f32, false);
        loop {
            let mut msg = MSG::default();
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                DispatchMessageW(&msg);
            }
            let song = song_now();
            let playing = song.as_ref().is_some_and(|s| s.playing);
            if playing {
                played = Instant::now();
            }
            if looked.is_none_or(|l| l.elapsed() > Duration::from_millis(500)) {
                looked = Some(Instant::now());
                // Como el fondo en movimiento: si cambia la pantalla o se va Explorer, el dock abre otro.
                if !IsWindow(Some(host)).as_bool() || live::monitors() != areas || !dock.is_invalid() && !IsWindow(Some(dock)).as_bool() {
                    return Ok(());
                }
                for (s, hid) in all.iter_mut().zip(live::hidden(&areas)) {
                    s.hid = hid && s.seen;
                }
            }
            // La letra se pide una vez por canción.
            let key = song.as_ref().filter(|s| s.length > 0.0 && !s.artist.is_empty()).map(|s| (format!("{}\n{}", s.artist, s.title), s.length));
            if key.as_ref().map(|k| &k.0) != asked.as_ref().map(|a| &a.0) {
                asked = key.map(|(k, length)| (k.clone(), ask(k, length)));
                since = Instant::now();
            }
            let got = asked.as_ref().filter(|a| sheet.as_ref().is_none_or(|s| s.0 != a.0)).and_then(|a| Some((a.0.clone(), a.1.lock().ok()?.take()?)));
            if let (Some((k, verses)), Some(song)) = (got, &song) {
                let new = Sheet::new(verses, song, cfg.accent);
                // La carátula es de cada canción: otra escena.
                if cfg.words_back == "caratula" {
                    for s in &mut all {
                        let size = (s.area.right - s.area.left, s.area.bottom - s.area.top);
                        s.scene = backdrop(s.hwnd, size, cfg, &new, Some(song), false)?;
                        s.pen = Pen::new(&s.scene)?;
                        s.old = None;
                    }
                }
                sheet = Some((k, new));
            }
            let ready = sheet.as_ref().filter(|s| asked.as_ref().is_some_and(|a| a.0 == s.0));
            let rest = cfg.live_battery && live::unplugged();
            // Entre una canción y otra se queda el fondo de color, sin palabras.
            let soon = ready.is_none() && asked.is_some() && !all.is_empty() && since.elapsed() < BETWEEN;
            let want = (ready.is_some() || soon) && !rest && (playing || played.elapsed() < PATIENCE);
            if soon {
                spot = f32::MIN;
            } else if ready.is_some() {
                spot = song.as_ref().map_or(spot, |s| s.position());
            }
            if !playing && played.elapsed() > PATIENCE && all.is_empty() {
                return Ok(());
            }
            if let (true, Some((_, sheet)), Some(song), true) = (want, ready, &song, all.is_empty()) {
                all = open(host, under, layers, &areas, cfg, sheet, song)?;
                (shown, last) = (0.0, Instant::now());
            }
            let now = Instant::now();
            let dt = (now - last).as_secs_f32().min(0.1);
            last = now;
            shown = (shown + if want { dt / 0.9 } else { -dt / 0.7 }).clamp(0.0, 1.0);
            if !want && shown == 0.0 && !all.is_empty() {
                all.clear();
            }
            // En pausa queda quieto como está, sin gastar nada.
            let paused = want && !playing && shown == 1.0;
            let idle = all.iter().all(|s| s.hid) || paused && still;
            still = paused;
            if idle {
                MsgWaitForMultipleObjects(None, false, 250, QS_ALLINPUT);
                continue;
            }
            let Some((_, sheet)) = &sheet else { continue };
            if playing {
                clock += dt * cfg.live_speed;
            }
            let mut first = true;
            for (n, s) in all.iter_mut().enumerate().filter(|s| !s.1.hid) {
                Frame { sheet, cfg, t: spot, clock, dt, shown }.draw(n, &mut s.scene, &mut s.pen, s.old.as_ref());
                if !s.scene.show(if first { every } else { 0 }) {
                    return Ok(());
                }
                if !s.seen {
                    let _ = ShowWindow(s.hwnd, SW_SHOWNOACTIVATE);
                }
                (first, s.seen) = (false, true);
            }
            if now.elapsed() < frame / 2 {
                std::thread::sleep(frame - now.elapsed());
            }
        }
    }
}

/// Un cuadro de cada estilo, para elegir viéndolos. Lo pide `--escenas`.
pub fn shots(dir: &std::path::Path, w: i32, h: i32) -> Result<()> {
    shell::speak(&shell::config());
    let hwnd = unsafe { CreateWindowExW(WINDOW_EX_STYLE(0), w!("STATIC"), None, WS_POPUP, 0, 0, w, h, None, None, None, None)? };
    let text = crate::lang::tr("La música llena tu pantalla", "Music fills your whole screen");
    let verses = vec![(0.0, text.to_string()), (60.0, String::new())];
    let covers = [[0xff3d77u32, 0x6a3de8, 0x2b1a6b, 0xff9a5a], [0x12a6c9, 0x1b2a6b, 0x30d5c8, 0x0a84ff], [0xffd60a, 0xff9f0a, 0xfff1a8, 0xffb340], [0x30d158, 0x0f4c81, 0x12372a, 0x64d2ff]];
    for (look, cover) in covers.iter().enumerate() {
        let cfg = Config { words_looks: poster::LOOKS[look].into(), words_back: "colores".into(), ..Config::default() };
        let words = lyrics::words(&verses, 0);
        let sheet = Sheet { verses: verses.clone(), starts: vec![0, words.len(), words.len()], words, inks: [false, true].map(|b| poster::inks(cover, cover[3], b)) };
        let mut scene = backdrop(hwnd, (w, h), &cfg, &sheet, None, true)?;
        let mut pen = Pen::new(&scene)?;
        // Con todo dicho; la de una sola palabra, en una que llene.
        let t = if look == 2 { sheet.words[3].to - 0.01 } else { sheet.words.last().map_or(0.0, |w| w.to - 0.02) };
        Frame { sheet: &sheet, cfg: &cfg, t, clock: 21.0, dt: 0.0, shown: 1.0 }.draw(0, &mut scene, &mut pen, None);
        std::fs::write(dir.join(format!("{look}.bmp")), scene.copy()?.bmp()).map_err(|_| Error::from(E_FAIL))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pen_compiles() {
        for (entry, kind) in [(s!("vs"), s!("vs_4_0")), (s!("ps"), s!("ps_4_0"))] {
            live::build(CODE, entry, kind).unwrap();
        }
    }

    /// Con un escritorio de mentira: la letra sale, se queda quieta con la pausa y se quita con una canción sin letra.
    /// A mano (`--ignored`), con una pantalla donde mirarlo; `LETRAS_ESTILO` y `LETRAS_DETRAS` eligen cómo.
    #[test]
    #[ignore]
    fn on_a_desktop() {
        std::thread::spawn(|| unsafe {
            let make = |class, over, h| {
                RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(plain), lpszClassName: class, hbrBackground: CreateSolidBrush(COLORREF(0x804020)), ..Default::default() });
                let s = live::monitors()[0];
                CreateWindowExW(WINDOW_EX_STYLE(0), class, None, if over { WS_CHILD } else { WS_POPUP } | WS_VISIBLE, 0, 0, s.right, s.bottom, Some(h), None, None, None).unwrap()
            };
            let desk = make(w!("Progman"), false, HWND::default());
            make(w!("WorkerW"), true, desk);
            let mut m = MSG::default();
            while GetMessageW(&mut m, None, 0, 0).as_bool() {
                DispatchMessageW(&m);
            }
        });
        extern "system" fn plain(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
            unsafe { DefWindowProcW(h, msg, wp, lp) }
        }
        std::thread::sleep(Duration::from_millis(600));
        let var = |k: &str, d: &str| std::env::var(k).unwrap_or(d.into());
        let cfg = Config { words_looks: var("LETRAS_ESTILO", "variado"), words_back: var("LETRAS_DETRAS", "colores"), live_battery: false, ..Config::default() };
        let start = Instant::now();
        // Suena 7 s, 3 de pausa, y después otra que no tiene letra.
        let song = move || {
            let t = start.elapsed().as_secs_f32();
            Some(Arc::new(match t {
                0.0..7.0 => Song::fake("Una", 60.0, 9.0 + t, true),
                7.0..10.0 => Song::fake("Una", 60.0, 16.0, false),
                _ => Song::fake("Sin letra", 60.0, t, true),
            }))
        };
        let ask = |k: String, _| {
            let v = k.ends_with("Una").then(|| [(9.5, "La ciudad despierta conmigo"), (12.0, "y bailamos sin parar"), (14.0, "hasta que salga el sol"), (30.0, "")].map(|(t, v)| (t, v.to_string())).to_vec());
            Arc::new(Mutex::new(v))
        };
        let dock = unsafe { CreateWindowExW(WINDOW_EX_STYLE(0), w!("STATIC"), None, WS_POPUP, 0, 0, 1, 1, None, None, None, None) }.unwrap();
        let gone = dock.0 as isize;
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_secs(13));
            println!("trece segundos: {gone}");
            std::process::exit(0);
        });
        show(dock, &cfg, song, ask).unwrap();
    }

    #[test]
    fn a_word_is_cut_by_its_letters() {
        for look in 0..4 {
            let (w, h, a, cuts) = drawn(look, "Ñandú", 200).unwrap();
            assert_eq!((a.len(), cuts.len()), ((w * h) as usize, 5));
            assert!(cuts.windows(2).all(|c| c[0] < c[1]) && cuts[4] == 1.0);
            // Algo escrito en medio, y nada tocando el borde.
            assert!(a.iter().any(|a| *a > 200) && (0..h).all(|y| a[(y * w) as usize] == 0 && a[((y + 1) * w - 1) as usize] == 0));
        }
        assert_eq!(drawn(2, "سلام", 100).unwrap().3, [1.0]);
    }
}
