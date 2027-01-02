//! Geometría del dock y dibujo por software (BGRA premultiplicado). Sin Win32.

use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

pub struct Canvas<'a> {
    pub w: i32,
    pub h: i32,
    pub px: &'a mut [u32],
}

/// Imagen cuadrada premultiplicada.
pub struct Img {
    pub n: i32,
    pub px: Vec<u32>,
}

/// Cómo se visten los iconos del dock: como son, oscuros, transparentes o de un color.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Skin {
    Plain,
    Dark,
    /// Del color de la tinta de la barra.
    Clear(u32),
    Tinted(u32),
}

impl Img {
    /// El icono con ese estilo. `plate`: sobre una placa redondeada, salvo que ya traiga la suya.
    pub fn dressed(&self, skin: Skin, plate: bool) -> Img {
        let n = self.n;
        // Un cuadrado casi lleno, aunque deje un margen, ya es una placa.
        let solid = |i: &i32| self.px[*i as usize] >> 24 > 200;
        let (mut from, mut to, mut full) = (n, 0, 0usize);
        for i in (0..n * n).filter(solid) {
            (from, to, full) = (from.min(i % n).min(i / n), to.max(i % n).max(i / n), full + 1);
        }
        let side = (to + 1 - from).max(1) as f32;
        let own = side > n as f32 * 0.8 && full as f32 > side * side * 0.9;
        let parts = |p: u32| {
            let a = (p >> 24).max(1) as f32;
            [16, 8, 0].map(|s| ((p >> s & 255) as f32 / a).min(1.0))
        };
        let gray = |c: [f32; 3]| light(c);
        let vivid = |c: [f32; 3]| c[0].max(c[1]).max(c[2]) - c[0].min(c[1]).min(c[2]);
        let mut tones: Vec<f32> = self.px.iter().filter(|p| **p >> 24 > 128).map(|p| gray(parts(*p))).collect();
        tones.sort_by(f32::total_cmp);
        let at = |k: f32| tones.get((tones.len() as f32 * k) as usize).copied().unwrap_or(0.5);
        let (low, high) = (at(0.04), at(0.96));
        // De lo más oscuro del icono a lo más claro, aunque todo él sea apagado.
        let tone = |v: f32| if high - low < 0.08 { 0.6 } else { ((v - low) / (high - low)).clamp(0.0, 1.0) };
        // Un icono sobre blanco pasa a estar sobre negro; uno de color solo se apaga.
        let pale = self.px.iter().filter(|p| **p >> 24 > 200 && gray(parts(**p)) > 0.8 && vivid(parts(**p)) < 0.15).count() * 5 > full * 2;
        let split = |rgb: u32| [16, 8, 0].map(|s| (rgb >> s & 255) as f32 / 255.0);
        let mix = |a: [f32; 3], b: [f32; 3], t: f32| [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * t);
        let pack = |c: [f32; 3], a: f32| premul(c.iter().fold(0, |v, x| v << 8 | (x.clamp(0.0, 1.0) * 255.0).round() as u32), a);
        let paint = |p: &u32| {
            if *p >> 24 == 0 {
                return 0;
            }
            let (c, a) = (parts(*p), (*p >> 24) as f32 / 255.0);
            match skin {
                Skin::Plain => *p,
                Skin::Dark if pale => {
                    // Solo lo gris se invierte: los colores de la marca se quedan.
                    let v = gray(c);
                    pack(mix([0.13 + (1.0 - v) * 0.82; 3], c, (vivid(c) * 3.0).min(1.0)), a)
                }
                Skin::Dark => pack(mix([0.0; 3], c, 0.6 + 0.4 * tone(gray(c)).powi(2)), a),
                // La tinta clara marca lo claro, y la oscura lo oscuro: así el dibujo no queda en negativo.
                Skin::Clear(ink) => {
                    let t = tone(gray(c));
                    pack(split(ink), a * (0.2 + 0.75 * if ink > 0x808080 { t } else { 1.0 - t }.powf(1.4)))
                }
                Skin::Tinted(rgb) => {
                    let (base, t) = (split(rgb), tone(gray(c)));
                    let deep = mix([0.0; 3], base, 0.45);
                    pack(if t < 0.55 { mix(deep, base, t / 0.55) } else { mix(base, [1.0; 3], (t - 0.55) / 0.45 * 0.92) }, a)
                }
            }
        };
        let art = Img { n, px: self.px.iter().map(paint).collect() };
        if !plate {
            return art;
        }
        let mut px = vec![0; self.px.len()];
        let mut c = Canvas { w: n, h: n, px: &mut px };
        let f = n as f32;
        let r = Rect { x: f * 0.05, y: f * 0.05, w: f * 0.9, h: f * 0.9 };
        if own {
            // La suya, del mismo tamaño y con las mismas esquinas que las demás.
            c.rrect(r, f * 0.2, 0, 1.0, 0.0);
            let shape: Vec<u32> = c.px.iter().map(|p| p >> 24).collect();
            c.px.fill(0);
            let k = r.w / side;
            c.image(&art, Rect { x: r.x - from as f32 * k, y: r.y - from as f32 * k, w: f * k, h: f * k }, 1.0);
            c.px.iter_mut().zip(shape).for_each(|(p, k)| *p = scale(*p, k + k / 255));
            return Img { n, px };
        }
        let (rgb, a) = match skin {
            Skin::Plain => (0xf2f2f6, 1.0),
            Skin::Dark => (0x2a2a2e, 1.0),
            Skin::Clear(ink) => (ink, 0.16),
            Skin::Tinted(rgb) => (pack(mix([0.06; 3], split(rgb), 0.16), 1.0) & 0xffffff, 1.0),
        };
        c.rrect(r, f * 0.2, rgb, a, 0.0);
        c.rrect(r, f * 0.2, 0xffffff, 0.28, (f * 0.012).max(1.0));
        c.image(&art, Rect { x: f * 0.145, y: f * 0.145, w: f * 0.71, h: f * 0.71 }, 1.0);
        Img { n, px }
    }
}

/// Texto como mapa de cobertura.
#[derive(Default)]
pub struct Mask {
    pub w: i32,
    pub h: i32,
    pub a: Vec<u8>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

/// Multiplica los cuatro canales por k/256.
fn scale(p: u32, k: u32) -> u32 {
    let a = ((p & 0x00ff00ff) * k >> 8) & 0x00ff00ff;
    let b = ((p >> 8) & 0x00ff00ff) * k & 0xff00ff00;
    a | b
}

fn over(dst: &mut u32, src: u32) {
    // 256 - alpha: con el truncado de `scale` la suma nunca desborda un canal.
    *dst = src + scale(*dst, 256 - (src >> 24));
}

/// Color 0xRRGGBB con alpha 0..1, premultiplicado.
fn premul(rgb: u32, a: f32) -> u32 {
    let a = (a.clamp(0.0, 1.0) * 255.0) as u32;
    let c = |s: u32| ((rgb >> s) & 255) * a / 255;
    a << 24 | c(16) << 16 | c(8) << 8 | c(0)
}

/// Color de texto legible sobre un fondo.
pub fn ink(bg: u32) -> u32 {
    let c = |s: u32| (bg >> s) & 255;
    if c(16) * 299 + c(8) * 587 + c(0) * 114 > 140_000 { 0x1c1c1e } else { 0xf5f5f7 }
}

/// Lo opaco que va el fondo de un widget para leerse sobre cualquier ventana, si el dock casi no se ve.
pub fn plate(opacity: f32) -> f32 {
    if opacity < 0.5 { (0.85 - opacity) / (1.0 - opacity) } else { 0.0 }
}

/// `a` de color `over` sobre `under`.
pub fn mixed(under: u32, over: u32, a: f32) -> u32 {
    [16, 8, 0].iter().fold(0, |out, s| {
        let (u, o) = ((under >> s & 255) as f32, (over >> s & 255) as f32);
        out | ((u + (o - u) * a) as u32) << s
    })
}

/// Si la ventana de `exe` pertenece a un fijado que abre `target`. Un `*` en
/// `target` cubre la carpeta de versión de apps como Discord.
pub fn owns(target: &str, exe: &str) -> bool {
    let (t, e) = (target.to_lowercase(), exe.to_lowercase());
    match t.split_once('*') {
        Some((dir, file)) => e.len() >= dir.len() + file.len() && e.starts_with(dir) && e.ends_with(file),
        None => t == e,
    }
}

/// Si este .exe es un juego, por la carpeta donde lo pone su tienda.
pub fn is_game(exe: &str) -> bool {
    const FOLDERS: [&str; 11] = [
        r"\steamapps\common\", r"\epic games\", r"\riot games\", r"\xboxgames\", r"\ea games\", r"\ubisoft game launcher\games\",
        r"\gog galaxy\games\", r"\gog games\", r"\rockstar games\", r"\roblox\versions\", r"\java-runtime-", // Minecraft
    ];
    let exe = exe.to_lowercase();
    // En las mismas carpetas viven las tiendas y editores, que son apps normales.
    let tool = [r"\launcher\", "launcher.exe", r"\riot client\", "robloxstudio", "wallpaper_engine"].iter().any(|t| exe.contains(t));
    !tool && FOLDERS.iter().any(|f| exe.contains(f))
}

/// De una carátula: sus colores muy desenfocados (8x8) y uno vivo para resaltar.
pub fn palette(px: &[u32], n: usize) -> (Img, u32) {
    let range = |c: &[u32; 3]| (c[0].max(c[1]).max(c[2]), c[0].min(c[1]).min(c[2]));
    let mut sum = [[0u32; 4]; 64];
    for (i, p) in px.iter().enumerate() {
        let cell = &mut sum[i / n * 8 / n * 8 + i % n * 8 / n];
        let c = [p >> 16 & 255, p >> 8 & 255, p & 255];
        // El blanco, el gris y el negro pesan poco: ensucian el fondo.
        let weight = 4 + range(&c).0 - range(&c).1;
        for i in 0..3 {
            cell[i] += c[i] * weight;
        }
        cell[3] += weight;
    }
    // Cada celda se mezcla con sus vecinas, dos a cada lado.
    let avg: [[u32; 3]; 64] = std::array::from_fn(|i| {
        let near = (0..64).filter(|j| (i % 8).abs_diff(j % 8) <= 2 && (i / 8).abs_diff(j / 8) <= 2);
        let c = near.fold([0u64; 4], |a, j| std::array::from_fn(|k| a[k] + sum[j][k] as u64));
        [0, 1, 2].map(|k| (c[k] / c[3].max(1)) as u32)
    });
    let best = avg.iter().max_by_key(|c| range(c).0 - range(c).1).copied().unwrap_or_default();
    let (max, min) = range(&best);
    let pack = |c: [u32; 3]| c[0] << 16 | c[1] << 8 | c[2];
    // Más claro hasta que se lea sobre negro; una carátula gris da blanco.
    let tint = if max - min < 24 { 0xf5f5f7 } else { pack(best.map(|v| 70 + v * 185 / max)) };
    (Img { n: 8, px: avg.map(|c| 0xff000000 | pack(c)).to_vec() }, tint)
}

/// Color de acento de toda la app; lo elige el usuario.
static ACCENT: AtomicU32 = AtomicU32::new(0x0a84ff);

/// Ese color con otro tono (en grados), saturación y brillo; con 1 quedan igual.
pub fn shifted(rgb: u32, hue: f32, vivid: f32, light: f32) -> u32 {
    let c = [16, 8, 0].map(|s| (rgb >> s & 255) as f32 / 255.0);
    let (max, min) = (c[0].max(c[1]).max(c[2]), c[0].min(c[1]).min(c[2]));
    let d = (max - min).max(1e-6);
    let h = if max == c[0] { (c[1] - c[2]) / d } else if max == c[1] { (c[2] - c[0]) / d + 2.0 } else { (c[0] - c[1]) / d + 4.0 };
    let h = (h + hue / 60.0).rem_euclid(6.0);
    let s = ((max - min) / max.max(1e-6) * vivid).min(1.0);
    let v = (max * light.min(1.0)).min(1.0);
    [5.0f32, 3.0, 1.0].iter().fold(0, |out, n| {
        let k = (n + h).rem_euclid(6.0);
        let x = v - v * s * k.min(4.0 - k).clamp(0.0, 1.0);
        // Más brillo que el del propio color solo puede ser más blanco.
        out << 8 | ((x + (1.0 - x) * (light - 1.0).max(0.0)) * 255.0).round() as u32
    })
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shape {
    Grid,
    Windows,
    Dockito,
}

/// El logo de Dockito en ese punto de una hoja de 512, si lo hay: el mismo dibujo que `dockito.svg`.
fn emblem(x: f32, y: f32, back: [u32; 3]) -> Option<u32> {
    let far = |x: f32, y: f32, k: f32| x.abs().powf(k) + y.abs().powf(k) <= 1.0;
    if !far((x - 256.0) / 232.0, (y - 256.0) / 232.0, 5.0) {
        return None;
    }
    // La D: recta y con esquinas a la izquierda, redonda a la derecha, y con una raya que la parte.
    let (dx, dy) = (x - 244.0, y - 256.0);
    let edge = ((164.0 - x) / 32.0, (dy.abs() - 112.0) / 32.0);
    let d = if dx > 0.0 { far(dx / 144.0, dy / 144.0, 2.2) } else { x >= 132.0 && dy.abs() <= 144.0 && (edge.0 < 0.0 || edge.1 < 0.0 || far(edge.0, edge.1, 2.0)) };
    let t = ((x * 0.8 + y) / (1.64 * 512.0)).clamp(0.0, 1.0) * 2.0;
    let under = if t < 1.0 { mixed(back[0], back[1], t) } else { mixed(back[1], back[2], t - 1.0) };
    Some(match y {
        _ if !d => under,
        _ if y <= 305.0 => mixed(0xffffff, 0xe3edff, (y - 112.0) / 193.0),
        _ if y >= 327.0 => mixed(0xffffff, back[0], 0.45),
        _ => under,
    })
}

/// Cómo se ve el botón de inicio.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StartLook {
    pub shape: Shape,
    /// Ninguno: los suyos.
    pub color: Option<u32>,
    /// Tono, saturación, brillo, opacidad y tamaño.
    pub tune: [f32; 5],
}

impl StartLook {
    pub fn tinted(&self, rgb: u32) -> u32 {
        shifted(rgb, self.tune[0], self.tune[1], self.tune[2])
    }

    pub fn icon(&self, n: i32) -> Img {
        let mut px = vec![0; (n * n) as usize];
        let (f, a) = (n as f32, self.tune[3]);
        let mut c = Canvas { w: n, h: n, px: &mut px };
        // De la hoja de 1 x 1 al icono, según el tamaño y desde el centro.
        let at = |x: f32, y: f32, side: f32| Rect { x: f * (0.5 + (x - 0.5) * self.tune[4]), y: f * (0.5 + (y - 0.5) * self.tune[4]), w: f * side * self.tune[4], h: f * side * self.tune[4] };
        let white = |rgb: u32, k: f32| [16, 8, 0].iter().fold(0, |out, s| { let v = (rgb >> s & 255) as f32; out << 8 | (v + (255.0 - v) * k) as u32 });
        if self.shape == Shape::Dockito {
            let back = self.color.map_or([0x43adff, 0x1c66f5, 0x3420c4], |c| [white(c, 0.3), c, shifted(c, 0.0, 1.0, 0.75)]).map(|c| self.tinted(c));
            // Llega tan lejos como la cuadrícula.
            let k = 464.0 / (0.88 * f * self.tune[4]);
            for (i, p) in c.px.iter_mut().enumerate() {
                let mut sum = [0.0; 4];
                for s in 0..16 {
                    let at = |v: i32, s: i32| (v as f32 + (s as f32 + 0.5) / 4.0 - f / 2.0) * k + 256.0;
                    if let Some(rgb) = emblem(at(i as i32 % n, s % 4), at(i as i32 / n, s / 4), back) {
                        [rgb >> 16 & 255, rgb >> 8 & 255, rgb & 255, 255].iter().zip(&mut sum).for_each(|(v, s)| *s += *v as f32 * a / 16.0);
                    }
                }
                *p = sum[..3].iter().fold(sum[3].round() as u32, |out, v| out << 8 | v.round() as u32);
            }
            return Img { n, px };
        }
        if self.shape == Shape::Windows {
            for (x, y, k) in [(0, 0, 0.3), (1, 0, 0.16), (0, 1, 0.12), (1, 1, 0.0)] {
                c.rrect(at(0.12 + 0.39 * x as f32, 0.12 + 0.39 * y as f32, 0.37), f * 0.03, white(self.tinted(self.color.unwrap_or(0x0a84ff)), k), a, 0.0);
            }
            return Img { n, px };
        }
        c.rrect(at(0.06, 0.06, 0.88), f * 0.2 * self.tune[4], 0xe8e8ee, a, 0.0);
        let own = [0xff5f57, 0xfebc2e, 0x28c840, 0x0a84ff, 0xbf5af2, 0xff9f0a, 0x30d5c8, 0xff375f, 0x5e5ce6];
        for (i, rgb) in own.into_iter().enumerate() {
            let rgb = self.color.map_or(rgb, |c| white(c, [0.45, 0.3, 0.15, 0.3, 0.15, 0.08, 0.15, 0.08, 0.0][i]));
            c.rrect(at(0.2 + 0.225 * (i % 3) as f32, 0.2 + 0.225 * (i / 3) as f32, 0.15), f * 0.04, self.tinted(rgb), a, 0.0);
        }
        Img { n, px }
    }
}

pub fn accent() -> u32 {
    ACCENT.load(Relaxed)
}

pub fn set_accent(rgb: u32) {
    ACCENT.store(rgb, Relaxed);
}

/// Lo que hay detrás de un panel, reducido `k` veces.
pub struct Photo {
    /// Dónde empieza, en píxeles de pantalla.
    pub at: (f32, f32),
    k: f32,
    w: i32,
    h: i32,
    px: Vec<u32>,
}

impl Photo {
    pub fn new(px: &[u32], w: i32, h: i32, at: (f32, f32), k: i32) -> Self {
        let (sw, sh) = ((w / k).max(1), (h / k).max(1));
        let cell = |i: i32| {
            let (x, y) = (i % sw * k, i / sw * k);
            let mut c = [0; 3];
            for (dx, dy) in (0..k * k).map(|j| (j % k, j / k)) {
                let p = px[((y + dy).min(h - 1) * w + (x + dx).min(w - 1)) as usize];
                c = [c[0] + (p >> 16 & 255), c[1] + (p >> 8 & 255), c[2] + (p & 255)];
            }
            let n = (k * k) as u32;
            c[0] / n << 16 | c[1] / n << 8 | c[2] / n
        };
        Self { at, k: k as f32, w: sw, h: sh, px: (0..sw * sh).map(cell).collect() }
    }

    /// Sin foto: todo del mismo color.
    /// Los puntos, y cuántos hay de ancho y de alto.
    pub fn grid(&self) -> (&[u32], usize, usize) {
        (&self.px, self.w as usize, self.h as usize)
    }

    /// Un pedazo de una foto a tamaño real, reducido `k` veces y contado desde su esquina.
    pub fn part(&self, (x, y): (i32, i32), (w, h): (i32, i32), k: i32) -> Self {
        let get = |i: i32| self.px[((y + i / w).clamp(0, self.h - 1) * self.w + (x + i % w).clamp(0, self.w - 1)) as usize];
        Self::new(&(0..w * h).map(get).collect::<Vec<_>>(), w, h, (0.0, 0.0), k)
    }

    pub fn plain(rgb: u32) -> Self {
        Self::new(&[rgb], 1, 1, (0.0, 0.0), 1)
    }

    /// `r`: cuánto se desenfoca, en píxeles de pantalla.
    pub fn blurred(&self, r: f32) -> Self {
        let r = (r / self.k / 2.0).round() as i32;
        let (mut w, mut h, mut px) = (self.w, self.h, self.px.clone());
        if r > 0 && w > 1 {
            // Cada pasada promedia las filas y gira la imagen: dos completan una vuelta.
            for _ in 0..4 {
                px = sweep(&px, w as usize, h as usize, r as usize);
                (w, h) = (h, w);
            }
        }
        Self { px, ..*self }
    }

    /// La misma foto, llenando `r` sin deformarse.
    pub fn fit(&self, r: Rect) -> Self {
        let k = (r.w / self.w as f32).max(r.h / self.h as f32);
        Self { at: (r.x - (self.w as f32 * k - r.w) / 2.0, r.y - (self.h as f32 * k - r.h) / 2.0), k, w: self.w, h: self.h, px: self.px.clone() }
    }

    /// Degradado suave entre varios colores repartidos por la pantalla, como los
    /// fondos del Mac. Con uno solo queda liso.
    pub fn mesh(colors: &[u32], w: i32, h: i32) -> Self {
        const SPOTS: [(f32, f32); 6] = [(0.08, 0.1), (0.9, 0.85), (0.85, 0.1), (0.15, 0.9), (0.5, 0.45), (0.5, 1.0)];
        let spots: Vec<_> = colors.iter().zip(SPOTS).map(|(c, (x, y))| ([16, 8, 0].map(|s| (c >> s & 255) as f32), x * w as f32, y * h as f32)).collect();
        let (fw, fh, soft) = (w as f32, h as f32, (w * h) as f32 * 0.035);
        let mut px = vec![0u32; (w * h) as usize];
        rows(&mut px, w as usize, |y, row| {
            // Un ruido mínimo evita que se vean escalones entre tonos.
            let mut seed = (y as u32).wrapping_mul(0x9e3779b9) | 1;
            for (x, p) in row.iter_mut().enumerate() {
                let (mut sum, mut all) = ([0.0f32; 3], 0.0);
                // Ondas largas, para que no se note la cuadrícula de colores.
                let (u, v) = (x as f32 / fw, y as f32 / fh);
                let (x, y) = (x as f32 + fw * 0.13 * (v * 5.2 + 0.6 + u * 1.7).sin(), y as f32 + fh * 0.16 * (u * 4.4 + v * 1.3).sin());
                for (c, sx, sy) in &spots {
                    let d = (x - sx).powi(2) + (y - sy).powi(2) + soft;
                    let k = 1.0 / (d * d.sqrt());
                    all += k;
                    (0..3).for_each(|i| sum[i] += c[i] * k);
                }
                (seed ^= seed << 13, seed ^= seed >> 17, seed ^= seed << 5);
                let noise = (seed & 255) as f32 / 256.0;
                *p = sum.iter().fold(0, |v, c| v << 8 | (c / all + noise).min(255.0) as u32);
            }
        });
        Self { at: (0.0, 0.0), k: 1.0, w, h, px }
    }

    pub fn pixels(&self) -> &[u32] {
        &self.px
    }

    /// Entera y en el centro de `w` × `h`; alrededor, `back` agrandada hasta llenar.
    pub fn framed(&self, back: &Self, w: i32, h: i32) -> Self {
        let k = (w as f32 / back.w as f32).max(h as f32 / back.h as f32);
        let (x0, y0) = ((w - self.w) / 2, (h - self.h) / 2);
        let mut px = vec![0u32; (w * h) as usize];
        rows(&mut px, w as usize, |y, row| {
            let y = y as i32;
            let from = |v: i32, all: i32, n: i32| (((v as f32 + 0.5 - all as f32 / 2.0) / k + n as f32 / 2.0) as i32).clamp(0, n - 1);
            let by = from(y, h, back.h) * back.w;
            for (x, p) in row.iter_mut().enumerate() {
                let (fx, fy) = (x as i32 - x0, y - y0);
                *p = if (0..self.w).contains(&fx) && (0..self.h).contains(&fy) { self.px[(fy * self.w + fx) as usize] } else { back.px[(by + from(x as i32, w, back.w)) as usize] };
            }
        });
        Self { at: (0.0, 0.0), k: 1.0, w, h, px }
    }

    pub fn wide(&self) -> f32 {
        self.w as f32
    }

    pub fn tall(&self) -> f32 {
        self.h as f32
    }

    /// Retoques: luz y color (1 = igual), y cuánto se tiñe de `rgb`.
    pub fn graded(mut self, light_: f32, color: f32, tint: f32, rgb: u32) -> Self {
        let to = [16, 8, 0].map(|s| (rgb >> s & 255) as f32 / 255.0);
        let w = self.w as usize;
        rows(&mut self.px, w, |_, row| {
            for p in row {
                let c = [16, 8, 0].map(|s| (*p >> s & 255) as f32);
                let gray = light(c);
                *p = [0, 1, 2].iter().fold(0, |v, &i| {
                    let x = gray + (c[i] - gray) * color;
                    // Teñido conserva las luces y las sombras.
                    let x = x + (to[i] * (gray * 0.8 + 40.0) - x) * tint;
                    v << 8 | (x * light_).clamp(0.0, 255.0) as u32
                });
            }
        });
        self
    }

    /// El color más vivo de la foto.
    pub fn tint(&self) -> u32 {
        let px: Vec<u32> = (0..1024).map(|i| self.px[((i / 32) * self.h / 32 * self.w + (i % 32) * self.w / 32) as usize]).collect();
        palette(&px, 32).1
    }

    /// El color promedio.
    pub fn mean(&self) -> u32 {
        let n = self.px.len().max(1) as u64;
        [16, 8, 0].iter().fold(0, |out, s| out | ((self.px.iter().map(|p| (p >> s & 255) as u64).sum::<u64>() / n) as u32) << s)
    }

    /// Como archivo de imagen. El BMP no necesita compresor, y Windows guarda su propia copia.
    pub fn bmp(&self) -> Vec<u8> {
        let row = (self.w as usize * 3).next_multiple_of(4);
        let size = row * self.h as usize;
        let mut out = Vec::with_capacity(54 + size);
        out.extend(b"BM");
        for v in [54 + size as u32, 0, 54, 40, self.w as u32, self.h as u32, 24 << 16 | 1, 0, size as u32, 3780, 3780, 0, 0] {
            out.extend(v.to_le_bytes());
        }
        // De abajo hacia arriba.
        for line in self.px.chunks(self.w as usize).rev() {
            line.iter().for_each(|p| out.extend(&p.to_le_bytes()[..3]));
            out.extend(&[0; 3][..row - self.w as usize * 3]);
        }
        out
    }

    /// Lo que guardó `bmp`. Solo eso: no lee cualquier archivo.
    pub fn from_bmp(b: &[u8]) -> Option<Self> {
        let long = |at: usize| Some(i32::from_le_bytes(b.get(at..at + 4)?.try_into().ok()?));
        let (w, h) = (long(18)?, long(22)?);
        let row = (usize::try_from(w).ok()? * 3).next_multiple_of(4);
        let px = b.get(54..)?;
        if !b.starts_with(b"BM") || w < 1 || h < 1 || px.len() != row.checked_mul(h as usize)? {
            return None;
        }
        let px: Vec<u32> = px.rchunks_exact(row).flat_map(|l| l[..w as usize * 3].as_chunks::<3>().0).map(|c| u32::from_le_bytes([c[0], c[1], c[2], 0])).collect();
        Some(Self::new(&px, w, h, (0.0, 0.0), 1))
    }

    /// Si es una página con letra: encima, la de un panel no se distingue. Una ola o un paisaje tienen
    /// pocos saltos de luz; un párrafo, muchos y juntos.
    pub fn busy(&self) -> bool {
        const N: usize = 48;
        let (w, h) = (self.w as usize, self.h as usize);
        let tone = |p: u32| light([16, 8, 0].map(|s| (p >> s & 255) as f32));
        let full = (0..h / N).flat_map(|y| (0..w / N).map(move |x| (x * N, y * N))).filter(|&(x, y)| {
            let jumps: usize = (y..y + N).step_by(2).map(|y| self.px[y * w + x..y * w + x + N].windows(2).filter(|p| (tone(p[0]) - tone(p[1])).abs() > 50.0).count()).sum();
            jumps * 100 > N * N / 2 * 8
        });
        full.take(2).count() == 2
    }

    /// Cuánto color necesita `l` para que el texto se lea en `r`.
    pub fn enough(&self, r: Rect, l: &Lens) -> f32 {
        let mut v: Vec<f32> = (0..64).map(|i| light(self.get(r.x + r.w * ((i % 8) as f32 + 0.5) / 8.0, r.y + r.h * ((i / 8) as f32 + 0.5) / 8.0))).collect();
        v.sort_by(f32::total_cmp);
        let tint = light([16, 8, 0].map(|s| (l.tint >> s & 255) as f32));
        // Cuenta la parte donde peor se leería.
        let (back, limit) = if tint < 140.0 { (v[48..].iter().sum::<f32>() / 16.0, 112.0) } else { (v[..16].iter().sum::<f32>() / 16.0, 165.0) };
        let far = if tint < 140.0 { back - limit } else { limit - back };
        if far <= 0.0 { l.opacity } else { l.opacity.max(far / (back - tint).abs()) }
    }

    fn get(&self, x: f32, y: f32) -> [f32; 3] {
        let at = |v: f32, o: f32, n: i32| {
            let f = ((v - o) / self.k - 0.5).clamp(0.0, n as f32 - 1.0);
            (f as i32, (f as i32 + 1).min(n - 1), f.fract())
        };
        let ((x0, x1, fx), (y0, y1, fy)) = (at(x, self.at.0, self.w), at(y, self.at.1, self.h));
        let p = |x: i32, y: i32| self.px[(y * self.w + x) as usize];
        let (a, b, c, d) = (p(x0, y0), p(x1, y0), p(x0, y1), p(x1, y1));
        [16, 8, 0].map(|s| {
            let v = |p: u32| (p >> s & 255) as f32;
            let top = v(a) + (v(b) - v(a)) * fx;
            top + (v(c) + (v(d) - v(c)) * fx - top) * fy
        })
    }
}

fn sweep(px: &[u32], w: usize, h: usize, r: usize) -> Vec<u32> {
    let mut out = vec![0; w * h];
    // Dividir es lo más lento de todo esto: se multiplica por el inverso.
    let n = (1u64 << 32).div_ceil(2 * r as u64 + 1);
    let mean = |s: u32| (s as u64 * n >> 32) as u32;
    let split = |p: u32| [p >> 16 & 255, p >> 8 & 255, p & 255];
    for y in 0..h {
        let row = &px[y * w..(y + 1) * w];
        let at = |x: isize| split(row[x.clamp(0, w as isize - 1) as usize]);
        let mut sum = [0u32; 3];
        for x in -(r as isize)..=r as isize {
            (0..3).for_each(|i| sum[i] += at(x)[i]);
        }
        for x in 0..w {
            out[x * h + y] = mean(sum[0]) << 16 | mean(sum[1]) << 8 | mean(sum[2]);
            let (new, old) = (at((x + r + 1) as isize), at(x as isize - r as isize));
            (0..3).for_each(|i| sum[i] = sum[i] + new[i] - old[i]);
        }
    }
    out
}

/// Hace `f(y, fila)` con cada fila, repartidas entre núcleos.
fn rows(px: &mut [u32], w: usize, f: impl Fn(usize, &mut [u32]) + Sync) {
    let jobs = std::thread::available_parallelism().map_or(1, |n| n.get().min(4));
    let some = (px.len() / w).div_ceil(jobs).max(1);
    let f = &f;
    std::thread::scope(|scope| {
        for (n, part) in px.chunks_mut(some * w).enumerate() {
            scope.spawn(move || part.chunks_mut(w).enumerate().for_each(|(i, row)| f(n * some + i, row)));
        }
    });
}

impl Mask {
    /// La misma, con ese ancho.
    pub fn narrowed(&self, w: i32) -> Mask {
        let w = w.clamp(1, self.w.max(1));
        let k = self.w as f32 / w as f32;
        let a = (0..w * self.h).map(|i| {
            let (from, to, row) = ((i % w) as f32 * k, ((i % w) + 1) as f32 * k, i / w * self.w);
            let sum: f32 = (from as i32..(to.ceil() as i32).min(self.w)).map(|x| self.a[(row + x) as usize] as f32 * (to.min(x as f32 + 1.0) - from.max(x as f32))).sum();
            (sum / k).round() as u8
        }).collect();
        Mask { w, h: self.h, a }
    }
}

/// Distancia de cada punto al borde de las letras, negativa por dentro, con `edge` puntos más por lado.
fn distance(m: &Mask, edge: i32, grow: f32) -> Vec<f32> {
    let (w, h) = ((m.w + 2 * edge) as usize, (m.h + 2 * edge) as usize);
    let ink = |i: usize| {
        let (x, y) = ((i % w) as i32 - edge, (i / w) as i32 - edge);
        if x < 0 || y < 0 || x >= m.w || y >= m.h { 0.0 } else { m.a[(y * m.w + x) as usize] as f32 / 255.0 }
    };
    // Lo más cerca de lo contrario, en dos pasadas: por columnas y después por filas.
    let reach = |inside: bool| {
        let mut col = vec![1e4f32; w * h];
        for i in 0..w * h {
            // El gris del borde dice por qué parte del punto pasa la línea.
            let v = if inside { 1.0 - ink(i) } else { ink(i) };
            if v > 0.0 { col[i] = 1.0 - v; }
            if i >= w { col[i] = col[i].min(col[i - w] + 1.0); }
        }
        for i in (0..w * (h - 1)).rev() {
            col[i] = col[i].min(col[i + w] + 1.0);
        }
        let mut out = vec![0; w * h];
        let much = (edge as f32 + 40.0) as usize;
        rows(&mut out, w, |y, row| {
            for (x, o) in row.iter_mut().enumerate() {
                let line = &col[y * w..(y + 1) * w];
                let mut best = line[x] * line[x];
                for d in 1..much {
                    let far = (d * d) as f32;
                    if far >= best { break; }
                    for v in [x.checked_sub(d), Some(x + d).filter(|v| *v < w)].into_iter().flatten() {
                        best = best.min(far + line[v] * line[v]);
                    }
                }
                *o = best.sqrt().to_bits();
            }
        });
        out
    };
    let (out, inn) = (reach(false), reach(true));
    let far: Vec<f32> = out.iter().zip(&inn).map(|(o, i)| f32::from_bits(*o) - f32::from_bits(*i) - grow).collect();
    // Alisado, para que la luz no marque los escalones.
    let soft = |v: &[f32], step: usize| (0..w * h).map(|i| {
        let get = |k: usize| v.get(k).copied().unwrap_or(v[i]);
        (get(i.wrapping_sub(2 * step)) + 4.0 * get(i.wrapping_sub(step)) + 6.0 * v[i] + 4.0 * get(i + step) + get(i + 2 * step)) / 16.0
    }).collect::<Vec<f32>>();
    let once = soft(&soft(&far, 1), w);
    soft(&soft(&once, 1), w)
}

/// Cómo es el cristal. Los largos, en píxeles.
#[derive(Clone, Copy, PartialEq)]
pub struct Lens {
    pub tint: u32,
    pub opacity: f32,
    /// Cuánto dobla la luz el borde.
    pub bend: f32,
    pub shine: f32,
    pub radius: f32,
    /// Hasta dónde llega la sombra.
    pub air: f32,
    /// La línea de luz que recorre el borde.
    pub line: f32,
}

impl Lens {
    /// Con al menos ese color: para textos largos. El cristal con borde se queda más claro.
    pub fn firm(self, least: f32) -> Self {
        Self { opacity: self.opacity.max(if self.line > 0.0 { least * 0.75 } else { least }), ..self }
    }
}

/// Cuánta luz lleva la línea del borde a `d` de él. Nunca se corta, y brilla más donde `lit`: arriba
/// a la izquierda y en la esquina opuesta.
fn edge(d: f32, line: f32, lit: f32) -> f32 {
    ((0.5 - d).clamp(0.0, 1.0) - (0.5 - d - line).clamp(0.0, 1.0)) * (0.5 + 0.45 * lit)
}

fn light(c: [f32; 3]) -> f32 {
    c[0] * 0.299 + c[1] * 0.587 + c[2] * 0.114
}

impl Canvas<'_> {
    /// Un cristal sobre `photo`: la tiñe, y en el borde la dobla y refleja la luz. `origin`: dónde está el lienzo en la pantalla.
    pub fn glass(&mut self, r: Rect, photo: &Photo, origin: (f32, f32), l: &Lens) {
        let (hw, hh) = (r.w / 2.0, r.h / 2.0);
        let rad = l.radius.min(hw).min(hh);
        let bevel = (l.bend * 1.6).clamp(1.0, hw.min(hh).max(1.0));
        // Distancia al borde (negativa por dentro) y hacia dónde queda.
        let side = |x: f32, y: f32| {
            let (sx, sy) = (x - r.x - hw, y - r.y - hh);
            let (qx, qy) = (sx.abs() - hw + rad, sy.abs() - hh + rad);
            if qx > 0.0 && qy > 0.0 {
                let n = qx.hypot(qy);
                return (n - rad, qx / n * sx.signum(), qy / n * sy.signum());
            }
            if qx > qy { (qx - rad, sx.signum(), 0.0) } else { (qy - rad, 0.0, sy.signum()) }
        };
        self.molten(r, side, bevel, photo, origin, l);
    }

    /// Solo la línea de luz del cristal, con fuerza `a`, para lo que no lleva foto detrás.
    pub fn rim(&mut self, r: Rect, radius: f32, line: f32, a: f32) {
        let (hw, hh) = (r.w / 2.0, r.h / 2.0);
        let rad = radius.min(hw).min(hh);
        let (x0, y0, x1, y1) = self.clip(r);
        for y in y0..y1 {
            for x in x0..x1 {
                let (sx, sy) = (x as f32 + 0.5 - r.x - hw, y as f32 + 0.5 - r.y - hh);
                let (qx, qy) = (sx.abs() - hw + rad, sy.abs() - hh + rad);
                let (d, nx, ny) = match qx.hypot(qy) {
                    n if qx > 0.0 && qy > 0.0 => (n - rad, qx / n * sx.signum(), qy / n * sy.signum()),
                    _ if qx > qy => (qx - rad, sx.signum(), 0.0),
                    _ => (qy - rad, 0.0, sy.signum()),
                };
                if d > -line - 0.5 && d < 0.5 {
                    over(&mut self.px[(y * self.w + x) as usize], premul(0xffffff, a * edge(d, line, (nx * 0.6 + ny * 0.8).powi(2))));
                }
            }
        }
    }

    /// Lo mismo con cualquier forma: `side` da la distancia al borde (negativa por dentro) y
    /// hacia dónde queda; `bevel`, hasta dónde llega el canto.
    fn molten(&mut self, r: Rect, side: impl Fn(f32, f32) -> (f32, f32, f32) + Sync, bevel: f32, photo: &Photo, origin: (f32, f32), l: &Lens) {
        let tint = [16, 8, 0].map(|s| (l.tint >> s & 255) as f32);
        let k = l.opacity;
        let drop = l.air * 0.22;
        let (x0, y0, x1, y1) = self.clip(Rect { x: r.x - l.air, y: r.y - l.air, w: r.w + 2.0 * l.air, h: r.h + 2.0 * l.air });
        if x1 <= x0 || y1 <= y0 {
            return;
        }
        let paint = |x: f32, y: f32, dst: &mut u32| {
            let (d, nx, ny) = side(x, y);
            if d > -0.5 && l.air > 0.0 {
                let far = (side(x, y - drop).0.max(0.0) / l.air).min(1.0);
                over(dst, premul(0, 0.34 * (1.0 - far).powi(3)));
            }
            if d >= 0.5 {
                return;
            }
            let t = (1.0 + d / bevel).clamp(0.0, 1.0);
            // El canto es un cuarto de círculo: dobla cada vez más hacia fuera.
            let bend = l.bend * (1.0 - (1.0 - t * t).sqrt());
            let c = photo.get(origin.0 + x - nx * bend, origin.1 + y - ny * bend);
            let gray = light(c);
            // La luz viene de arriba a la izquierda y sale por la esquina opuesta.
            let lit = (nx * 0.6 + ny * 0.8).powi(2);
            let rim = (1.0 - (d + 1.0).abs()).clamp(0.0, 1.0) * (0.2 + 0.7 * lit) + t.powi(3) * 0.2 * (0.25 + lit);
            let rim = (rim * l.shine).max(edge(d, l.line, lit));
            let cover = (0.5 - d).clamp(0.0, 1.0);
            let c = [0, 1, 2].map(|i| {
                let v = (gray + (c[i] - gray) * 1.3).clamp(0.0, 255.0);
                let v = v + (tint[i] - v) * k;
                ((v + (255.0 - v) * rim.min(1.0)) * cover) as u32
            });
            over(dst, ((cover * 255.0) as u32) << 24 | c[0] << 16 | c[1] << 8 | c[2]);
        };
        let w = self.w as usize;
        rows(&mut self.px[y0 as usize * w..y1 as usize * w], w, |i, row| {
            let y = (y0 as usize + i) as f32 + 0.5;
            (x0..x1).for_each(|x| paint(x as f32 + 0.5, y, &mut row[x as usize]));
        });
    }

    /// La hora en números de cristal: `lleno`, `plantilla` (cortados), `rieles` (solo el contorno) o
    /// `alto`. `mid` y `top`: su centro y desde dónde hay sitio, con la fecha arriba. Devuelve de dónde
    /// a dónde va cada número.
    #[allow(clippy::too_many_arguments)]
    pub fn clock(&mut self, time: &str, style: &str, s: f32, mid: i32, top: f32, photo: &Photo, tint: u32, mask: impl Fn(&str, f32, i32) -> Mask) -> Vec<(i32, i32)> {
        let (size, weight, grow, bevel, opacity) = match style {
            "plantilla" => (150.0, 600, 6.5, 14.0, 0.34),
            "rieles" => (150.0, 600, 4.0, 3.0, 0.62),
            "alto" => (290.0, 300, 7.0, 11.0, 0.40),
            _ => (150.0, 600, 6.5, 16.0, 0.32),
        };
        let gap = (grow * if style == "alto" { 1.9 } else { 1.1 } * s) as i32;
        let parts: Vec<Mask> = time.chars().map(|c| {
            let tall = style == "alto" && c.is_ascii_digit();
            let m = mask(c.encode_utf8(&mut [0; 4]), if tall { size } else { 150.0 } * s, weight);
            // Más angosto en vez de otra letra: así vale en cualquier Windows.
            if tall { m.narrowed(m.w * 38 / 100) } else { m }
        }).collect();
        // Cada número aparte: engordados, se tocarían.
        let mut all = Mask { w: parts.iter().map(|m| m.w + gap).sum(), h: parts.iter().map(|m| m.h).max().unwrap_or(0), a: vec![] };
        all.a = vec![0; (all.w * all.h) as usize];
        let (mut x, mut slits, mut spans) = (0, vec![], vec![]);
        for (m, c) in parts.iter().zip(time.chars()) {
            for (i, a) in m.a.iter().enumerate() {
                all.a[((i as i32 / m.w + (all.h - m.h) / 2) * all.w + x + i as i32 % m.w) as usize] = *a;
            }
            // El 1 y el 7 son casi un solo palo: cortados no se leen.
            if matches!(style, "plantilla" | "rieles") && c.is_ascii_digit() && !"17".contains(c) {
                slits.push(x as f32 + m.w as f32 / 2.0);
            }
            spans.push((x, x + m.w));
            x += m.w + gap;
        }
        let at = (mid - (all.w - gap) / 2, (top + if style == "alto" { 160.0 } else { 118.0 } * s) as i32 - all.h / 2);
        let lens = Lens { tint, opacity, bend: 20.0 * s, shine: 1.2, radius: 0.0, air: 14.0 * s, line: 0.0 };
        self.letters(&all, at, grow * s, bevel * s, if style == "rieles" { 2.7 * s } else { 0.0 }, (&slits, 2.6 * s), photo, (0.0, 0.0), &lens);
        spans.iter().map(|x| (x.0 + at.0, x.1 + at.0)).collect()
    }

    /// Unas letras de cristal, engordadas `grow` píxeles: así quedan llenitas y sin esquinas.
    /// `rail`: si no es cero, solo su contorno, un tubo de ese radio. `slits`: cortes de arriba
    /// abajo, por dónde pasan y la mitad de su ancho.
    #[allow(clippy::too_many_arguments)]
    fn letters(&mut self, m: &Mask, (x, y): (i32, i32), grow: f32, bevel: f32, rail: f32, (slits, half): (&[f32], f32), photo: &Photo, origin: (f32, f32), l: &Lens) {
        let edge = (grow + l.air).ceil() as i32 + 2;
        let (w, h) = ((m.w + 2 * edge) as usize, (m.h + 2 * edge) as usize);
        let mut far = distance(m, edge, grow);
        if rail > 0.0 {
            far.iter_mut().for_each(|d| *d = (*d + rail).abs() - rail);
        }
        for (i, d) in far.iter_mut().enumerate() {
            let x = (i % w) as f32 + 0.5 - edge as f32;
            slits.iter().for_each(|s| *d = d.max(half - (x - s).abs()));
        }
        let at = |x: usize, y: usize| far[y.min(h - 1) * w + x.min(w - 1)];
        let (left, top) = (x - edge, y - edge);
        let side = |px: f32, py: f32| {
            let (i, j) = ((px as i32 - left).max(0) as usize, (py as i32 - top).max(0) as usize);
            let (dx, dy) = (at(i + 2, j) - at(i.saturating_sub(2), j), at(i, j + 2) - at(i, j.saturating_sub(2)));
            let n = dx.hypot(dy).max(1e-3);
            // En el lomo no hay hacia dónde inclinarse: ahí se aplana.
            let k = (n / 3.0).min(1.0) / n;
            (at(i, j), dx * k, dy * k)
        };
        let r = Rect { x: (left as f32) + l.air, y: (top as f32) + l.air, w: w as f32 - 2.0 * l.air, h: h as f32 - 2.0 * l.air };
        self.molten(r, side, bevel, photo, origin, l);
    }

    /// La foto tal cual, llenando `r`, con las esquinas redondeadas.
    pub fn photo(&mut self, r: Rect, photo: &Photo, radius: f32) {
        self.placed(r, &photo.fit(r), radius);
    }

    /// La parte de la foto que cae en `r`, sin moverla.
    pub fn placed(&mut self, r: Rect, photo: &Photo, radius: f32) {
        let (x0, y0, x1, y1) = self.clip(r);
        let mut shape = vec![0; ((x1 - x0).max(0) * (y1 - y0).max(0)) as usize];
        let w = x1 - x0;
        Canvas { w, h: y1 - y0, px: &mut shape }.rrect(Rect { x: r.x - x0 as f32, y: r.y - y0 as f32, ..r }, radius, 0, 1.0, 0.0);
        for (i, k) in shape.iter().enumerate().filter(|(_, k)| **k > 0) {
            let (x, y) = (x0 + i as i32 % w, y0 + i as i32 / w);
            let c = photo.get(x as f32 + 0.5, y as f32 + 0.5).iter().fold(0xff, |v, c| v << 8 | *c as u32);
            let k = k >> 24;
            over(&mut self.px[(y * self.w + x) as usize], scale(c, k + k / 255));
        }
    }

    fn clip(&self, r: Rect) -> (i32, i32, i32, i32) {
        (
            (r.x.floor() as i32).max(0),
            (r.y.floor() as i32).max(0),
            ((r.x + r.w).ceil() as i32).min(self.w),
            ((r.y + r.h).ceil() as i32).min(self.h),
        )
    }

    /// Rectángulo redondeado con bordes suaves. `stroke` > 0 dibuja solo el contorno.
    pub fn rrect(&mut self, r: Rect, radius: f32, rgb: u32, alpha: f32, stroke: f32) {
        let (x0, y0, x1, y1) = self.clip(r);
        let (hw, hh) = (r.w / 2.0, r.h / 2.0);
        let rad = radius.min(hw).min(hh);
        let solid = premul(rgb, alpha);
        for y in y0..y1 {
            let dy = (y as f32 + 0.5 - r.y - hh).abs() - hh + rad;
            for x in x0..x1 {
                let dx = (x as f32 + 0.5 - r.x - hw).abs() - hw + rad;
                let d = if dx > 0.0 && dy > 0.0 { (dx * dx + dy * dy).sqrt() } else { dx.max(dy) } - rad;
                let mut cov = (0.5 - d).clamp(0.0, 1.0);
                if stroke > 0.0 {
                    cov -= (0.5 - d - stroke).clamp(0.0, 1.0);
                }
                if cov > 0.0 {
                    let src = if cov >= 1.0 { solid } else { scale(solid, (cov * 256.0) as u32) };
                    over(&mut self.px[(y * self.w + x) as usize], src);
                }
            }
        }
    }

    /// Escalado bilineal. Los iconos se cargan a su tamaño máximo y zoom <= 2,
    /// así que nunca se reduce a menos de la mitad y no hace falta mipmap.
    pub fn image(&mut self, img: &Img, r: Rect, alpha: f32) {
        let alpha = (alpha.clamp(0.0, 1.0) * 256.0) as u32;
        let (x0, y0, x1, y1) = self.clip(r);
        let step = img.n as f32 / r.w;
        let at = |v: i32, o: f32| {
            let f = (((v as f32 + 0.5 - o) * step - 0.5).max(0.0) * 256.0) as i32;
            ((f >> 8).min(img.n - 1), ((f >> 8) + 1).min(img.n - 1), (f & 255) as u32)
        };
        for y in y0..y1 {
            let (sy, sy1, fy) = at(y, r.y);
            for x in x0..x1 {
                let (sx, sx1, fx) = at(x, r.x);
                let p = |x: i32, y: i32| img.px[(y * img.n + x) as usize];
                let top = scale(p(sx, sy), 256 - fx) + scale(p(sx1, sy), fx);
                let bot = scale(p(sx, sy1), 256 - fx) + scale(p(sx1, sy1), fx);
                over(&mut self.px[(y * self.w + x) as usize], scale(scale(top, 256 - fy) + scale(bot, fy), alpha));
            }
        }
    }

    /// Deja ver de cada punto solo lo que diga `keep`, de 0 a 256.
    pub fn fade(&mut self, keep: &[u32]) {
        self.px.iter_mut().zip(keep).for_each(|(p, k)| *p = scale(*p, *k));
    }

    /// Cuánto quedaría tapado, de 0 a 1, el número peor parado si se aplicara `fade`. Desde la fila `top`.
    pub fn hidden(&self, spans: &[(i32, i32)], top: i32, keep: &[u32]) -> f32 {
        spans.iter().map(|&(from, to)| {
            let (mut all, mut gone) = (0u64, 0u64);
            for y in top.max(0)..self.h {
                for x in from.max(0)..to.min(self.w) {
                    let i = (y * self.w + x) as usize;
                    let a = (self.px[i] >> 24) as u64;
                    (all, gone) = (all + a * 256, gone + a * (256 - keep[i].min(256)) as u64);
                }
            }
            gone as f32 / all.max(1) as f32
        }).fold(0.0, f32::max)
    }

    /// Un vinilo que llena `r`, girado `turn` radianes, con la carátula en el centro.
    pub fn record(&mut self, r: Rect, art: Option<&Img>, rgb: u32, turn: f32) {
        let (cx, cy, big) = (r.x + r.w / 2.0, r.y + r.h / 2.0, r.w / 2.0);
        let label = big * 0.62;
        let ((sin, cos), bright) = (turn.sin_cos(), (1.2f32.cos(), 1.2f32.sin()));
        let (x0, y0, x1, y1) = self.clip(r);
        for y in y0..y1 {
            for x in x0..x1 {
                let (dx, dy) = (x as f32 + 0.5 - cx, y as f32 + 0.5 - cy);
                let far = dx.hypot(dy);
                let cover = (big - far + 0.5).clamp(0.0, 1.0);
                if cover <= 0.0 {
                    continue;
                }
                let dot = &mut self.px[(y * self.w + x) as usize];
                let inner = (label - far + 0.5).clamp(0.0, 1.0);
                // Los surcos, y dos brillos que no giran. Debajo de la carátula no se ven.
                if inner < 1.0 {
                    // cos(2·ángulo − 1,2), sin calcular el ángulo.
                    let shine = ((bright.0 * (dx * dx - dy * dy) + bright.1 * 2.0 * dx * dy) / (far * far)).max(0.0).powi(6);
                    let groove = 0.5 + 0.5 * (far * 2.1).sin();
                    let v = (16.0 + groove * 8.0 + shine * 58.0) as u32;
                    over(dot, premul(v << 16 | v << 8 | v, cover));
                }
                if inner > 0.0 {
                    let (u, v) = ((dx * cos + dy * sin) / label, (dy * cos - dx * sin) / label);
                    let c = art.map_or(rgb, |a| {
                        let at = |t: f32| (((t + 1.0) / 2.0 * a.n as f32) as i32).clamp(0, a.n - 1);
                        a.px[(at(v) * a.n + at(u)) as usize]
                    });
                    over(dot, premul(c & 0xffffff, inner));
                }
                let hole = (big * 0.07 - far + 0.5).clamp(0.0, 1.0);
                if hole > 0.0 {
                    over(dot, premul(0x101012, hole));
                }
            }
        }
    }

    /// Notch: pegado arriba, redondeado abajo, y con las esquinas de arriba
    /// abriéndose hacia los lados para fundirse con el borde de la pantalla.
    pub fn notch(&mut self, r: Rect, radius: f32, ear: f32, rgb: u32) {
        self.rrect(Rect { y: r.y - radius, h: r.h + radius, ..r }, radius, rgb, 1.0, 0.0);
        let solid = premul(rgb, 1.0);
        for y in 0..(ear.ceil() as i32).min(self.h) {
            for i in 0..ear.ceil() as i32 {
                let (dx, dy) = (i as f32 + 0.5, ear - y as f32 - 0.5);
                let cov = ((dx * dx + dy * dy).sqrt() - ear + 0.5).clamp(0.0, 1.0);
                // `i` cuenta desde fuera hacia el notch, a cada lado.
                for x in [(r.x - ear) + i as f32, r.x + r.w + ear - 1.0 - i as f32] {
                    let x = x.round() as i32;
                    if x >= 0 && x < self.w && (dx < ear && cov > 0.0) {
                        over(&mut self.px[(y * self.w + x) as usize], scale(solid, (cov * 256.0) as u32));
                    }
                }
            }
        }
    }

    /// Ilumina lo ya pintado de negro dentro de `r` con una imagen diminuta
    /// ampliada, más fuerte hacia abajo.
    pub fn glow(&mut self, img: &Img, r: Rect, k: f32) {
        let (x0, y0, x1, y1) = self.clip(r);
        let at = |v: f32| {
            let f = (v * img.n as f32 - 0.5).clamp(0.0, img.n as f32 - 1.001);
            let t = f.fract();
            (f as i32, (t * t * (3.0 - 2.0 * t) * 256.0) as u32)
        };
        let cols: Vec<_> = (x0..x1).map(|x| at((x as f32 + 0.5 - r.x) / r.w)).collect();
        for y in y0..y1 {
            let v = (y as f32 + 0.5 - r.y) / r.h;
            let (sy, fy) = at(v);
            let k = (k * smooth(v) * 256.0) as u32;
            for (x, &(sx, fx)) in (x0..x1).zip(&cols) {
                let dst = &mut self.px[(y * self.w + x) as usize];
                if *dst >> 24 == 0 {
                    continue;
                }
                let p = |x: i32, y: i32| img.px[(y * img.n + x) as usize];
                let top = scale(p(sx, sy), 256 - fx) + scale(p(sx + 1, sy), fx);
                let bot = scale(p(sx, sy + 1), 256 - fx) + scale(p(sx + 1, sy + 1), fx);
                let c = scale(scale(top, 256 - fy) + scale(bot, fy), k * (*dst >> 24) / 255);
                *dst += c & 0x00ffffff;
            }
        }
    }

    /// Un trazo de puntas redondas.
    pub fn line(&mut self, a: (f32, f32), b: (f32, f32), wide: f32, rgb: u32) {
        let r = wide / 2.0;
        let (x0, y0, x1, y1) = self.clip(Rect { x: a.0.min(b.0) - r - 1.0, y: a.1.min(b.1) - r - 1.0, w: (a.0 - b.0).abs() + wide + 2.0, h: (a.1 - b.1).abs() + wide + 2.0 });
        let (ex, ey) = (b.0 - a.0, b.1 - a.1);
        let long = (ex * ex + ey * ey).max(0.001);
        let solid = premul(rgb, 1.0);
        for y in y0..y1 {
            for x in x0..x1 {
                let (px, py) = (x as f32 + 0.5 - a.0, y as f32 + 0.5 - a.1);
                let t = ((px * ex + py * ey) / long).clamp(0.0, 1.0);
                let cov = (0.5 + r - (px - ex * t).hypot(py - ey * t)).clamp(0.0, 1.0);
                if cov > 0.0 {
                    over(&mut self.px[(y * self.w + x) as usize], scale(solid, (cov * 256.0) as u32));
                }
            }
        }
    }

    /// Una flecha que señala `b`.
    pub fn arrow(&mut self, a: (f32, f32), b: (f32, f32), wide: f32, rgb: u32) {
        let (dx, dy) = (a.0 - b.0, a.1 - b.1);
        let long = dx.hypot(dy);
        self.line(a, b, wide, rgb);
        if long > wide {
            let k = (wide * 5.0).min(long) / long;
            for (sin, cos) in [0.5f32.sin_cos(), (-0.5f32).sin_cos()] {
                self.line(b, (b.0 + (dx * cos - dy * sin) * k, b.1 + (dx * sin + dy * cos) * k), wide, rgb);
            }
        }
    }

    /// Lo tapa con cuadros grandes de un solo color: lo que había no se puede adivinar.
    pub fn blocks(&mut self, r: Rect, n: i32) {
        let (x0, y0, x1, y1) = self.clip(r);
        for y in (y0..y1).step_by(n as usize) {
            for x in (x0..x1).step_by(n as usize) {
                let (xe, ye) = ((x + n).min(x1), (y + n).min(y1));
                let (mut sum, mut all) = ([0u32; 3], 0);
                for i in (y..ye).flat_map(|y| (x..xe).map(move |x| (x, y))) {
                    let p = self.px[(i.1 * self.w + i.0) as usize];
                    sum = [sum[0] + (p >> 16 & 255), sum[1] + (p >> 8 & 255), sum[2] + (p & 255)];
                    all += 1;
                }
                // En pocos tonos: con el promedio exacto, un texto corto se podría reconstruir probando.
                let [a, b, c] = sum.map(|v| (v / all + 16) / 32 * 32).map(|v| v.min(255));
                for y in y..ye {
                    self.px[(y * self.w + x) as usize..(y * self.w + xe) as usize].fill(0xff00_0000 | a << 16 | b << 8 | c);
                }
            }
        }
    }

    /// Borra lo que se haya salido de `r`.
    pub fn crop(&mut self, r: Rect) {
        let (x0, y0, x1, y1) = self.clip(r);
        for (i, p) in self.px.iter_mut().enumerate() {
            let (x, y) = (i as i32 % self.w, i as i32 / self.w);
            if x < x0 || x >= x1 || y < y0 || y >= y1 {
                *p = 0;
            }
        }
    }

    /// Triángulo de puntas redondeadas que apunta a la derecha (o a la izquierda).
    pub fn triangle(&mut self, r: Rect, left: bool, round: f32, rgb: u32, alpha: f32) {
        let (x0, y0, x1, y1) = self.clip(r);
        let solid = premul(rgb, alpha);
        let v = [(round, round * 1.6), (r.w - round * 1.8, r.h / 2.0), (round, r.h - round * 1.6)];
        for y in y0..y1 {
            for x in x0..x1 {
                let (px, py) = (x as f32 + 0.5 - r.x, y as f32 + 0.5 - r.y);
                let px = if left { r.w - px } else { px };
                // Distancia al borde más cercano, negativa por dentro.
                let (mut d, mut inside) = (f32::MAX, true);
                for i in 0..3 {
                    let ((ax, ay), (bx, by)) = (v[i], v[(i + 1) % 3]);
                    let (ex, ey, wx, wy) = (bx - ax, by - ay, px - ax, py - ay);
                    let t = ((wx * ex + wy * ey) / (ex * ex + ey * ey)).clamp(0.0, 1.0);
                    d = d.min((wx - ex * t).hypot(wy - ey * t));
                    inside &= ex * wy - ey * wx >= 0.0;
                }
                let cov = (0.5 + round - if inside { -d } else { d }).clamp(0.0, 1.0);
                if cov > 0.0 {
                    over(&mut self.px[(y * self.w + x) as usize], scale(solid, (cov * 256.0) as u32));
                }
            }
        }
    }

    pub fn text(&mut self, m: &Mask, x: i32, y: i32, rgb: u32, alpha: f32) {
        let solid = premul(rgb, alpha);
        for my in 0..m.h {
            for mx in 0..m.w {
                let (px, py) = (x + mx, y + my);
                let a = m.a[(my * m.w + mx) as usize];
                if a > 0 && px >= 0 && py >= 0 && px < self.w && py < self.h {
                    over(&mut self.px[(py * self.w + px) as usize], scale(solid, a as u32 + 1));
                }
            }
        }
    }
}

/// Coloca los elementos sobre el eje principal. `items` = (largo, ¿crece con el
/// mouse?); `mouse` va en coordenadas de la barra en reposo; `amount` = zoom - 1.
/// Devuelve el inicio y largo de la barra, y (posición, largo) de cada elemento.
pub fn layout(items: &[(f32, bool)], pad: f32, gap: f32, mouse: f32, amount: f32) -> (f32, f32, Vec<(f32, f32)>) {
    let mut out = Vec::with_capacity(items.len());
    let (mut rest, mut pos) = (pad, pad);
    // Dónde cae el mouse una vez agrandados los iconos.
    let mut mapped = mouse;
    for &(len, zooms) in items {
        let mut grown = len;
        if zooms && amount > 0.0 {
            let d = (rest + len / 2.0 - mouse).abs() / (REACH * (len + gap));
            if d < 1.0 {
                grown *= 1.0 + amount * (d * std::f32::consts::FRAC_PI_2).cos().powi(2);
            }
        }
        out.push((pos, grown));
        if mouse >= rest {
            mapped = pos + (mouse - rest).min(len) * grown / len + (mouse - rest - len).max(0.0);
        }
        rest += len + gap;
        pos += grown + gap;
    }
    // Desplazar todo para que lo que está bajo el cursor siga bajo el cursor.
    let shift = mouse - mapped;
    for o in &mut out {
        o.0 += shift;
    }
    (shift, pos - gap + pad, out)
}

/// De `a` a `b`, canal por canal.
pub fn melt(out: &mut [u32], a: &[u32], b: &[u32], t: f32) {
    let t = (t.clamp(0.0, 1.0) * 256.0) as u32;
    for ((o, a), b) in out.iter_mut().zip(a).zip(b) {
        let two = |a: u32, b: u32| ((a & 0xff00ff) * (256 - t) + (b & 0xff00ff) * t) >> 8 & 0xff00ff;
        *o = if a == b { *b } else { two(*a, *b) | two(a >> 8, b >> 8) << 8 };
    }
}

/// Cuántos iconos a cada lado del mouse alcanza la magnificación.
pub const REACH: f32 = 2.5;

/// Foto de una ventana.
pub struct Shot {
    pub w: i32,
    pub h: i32,
    pub px: Vec<u32>,
}

impl Shot {
    /// Copia a la mitad: un cuarto de la memoria, para guardarla mientras la
    /// ventana está minimizada.
    pub fn half(&self) -> Shot {
        let (w, h) = ((self.w / 2).max(1), (self.h / 2).max(1));
        let at = |x: i32, y: i32| scale(self.px[(y.min(self.h - 1) * self.w + x.min(self.w - 1)) as usize], 64);
        let px = (0..w * h)
            .map(|i| {
                let (x, y) = (i % w * 2, i / w * 2);
                at(x, y) + at(x + 1, y) + at(x, y + 1) + at(x + 1, y + 1)
            })
            .collect();
        Shot { w, h, px }
    }

    /// Recorta las esquinas, que en la foto traen el fondo de detrás.
    pub fn round(&mut self, r: f32) {
        let n = (r.ceil() as i32).min(self.w / 2).min(self.h / 2);
        for y in 0..n {
            for x in 0..n {
                let (dx, dy) = (r - x as f32 - 0.5, r - y as f32 - 0.5);
                let k = ((r - (dx * dx + dy * dy).sqrt() + 0.5).clamp(0.0, 1.0) * 256.0) as u32;
                for (x, y) in [(x, y), (self.w - 1 - x, y), (x, self.h - 1 - y), (self.w - 1 - x, self.h - 1 - y)] {
                    let p = &mut self.px[(y * self.w + x) as usize];
                    *p = scale(*p, k);
                }
            }
        }
    }
}

fn smooth(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// Un cuadro de la animación entre la ventana (`t` = 0) y su icono (`t` = 1).
///
/// Genie: los lados se curvan hacia el icono mientras la imagen se desliza
/// entre ellos. Con `genie` = false solo se encoge y se desvanece. `flow` es
/// el eje hacia el dock: abajo, izquierda o derecha.
pub fn fly(c: &mut Canvas, shot: &Shot, win: Rect, slot: Rect, flow: super::config::Edge, genie: bool, t: f32) {
    use super::config::Edge;
    let (cw, ch) = (c.w as f32, c.h as f32);
    // (a, b): a avanza hacia el dock; b es la perpendicular.
    let to = |r: Rect| match flow {
        Edge::Bottom => (r.y, r.y + r.h, r.x, r.x + r.w),
        Edge::Right => (r.x, r.x + r.w, r.y, r.y + r.h),
        Edge::Left => (cw - r.x - r.w, cw - r.x, r.y, r.y + r.h),
    };
    let ((a0, a1, b0, b1), (s0, s1, r0, r1)) = (to(win), to(slot));
    let mix = |x: f32, y: f32, k: f32| x + (y - x) * k;
    let len = if flow == Edge::Bottom { ch } else { cw } as usize;
    let fade = if genie { 256 } else { ((1.0 - smooth(t * 1.1 - 0.1)) * 256.0) as u32 };
    // Por cada posición del eje: fila de la foto y dónde empieza y termina.
    let line = |i: usize| {
        let a = i as f32 + 0.5;
        if !genie {
            let k = smooth(t);
            let (a0, a1) = (mix(a0, s0, k), mix(a1, s1, k));
            let v = (a - a0) / (a1 - a0).max(1.0);
            return (0.0..1.0).contains(&v).then(|| (v, mix(b0, r0, k), mix(b1, r1, k)));
        }
        let slide = ((t - 0.15) / 0.85).clamp(0.0, 1.0);
        let v = (a - slide * slide * (s1 - a0).max(0.0) - a0) / (a1 - a0).max(1.0);
        let along = ((a - a0) / (s0 - a0).max(1.0)).clamp(0.0, 1.0);
        let k = (1.0 - (std::f32::consts::PI * along).cos()) / 2.0 * smooth(t * 2.0);
        // Pasado el icono ya entró; antes de despegar la ventana puede taparlo.
        ((0.0..1.0).contains(&v) && (a < s1 || t == 0.0)).then(|| (v, mix(b0, r0, k), mix(b1, r1, k)))
    };
    let lines: Vec<_> = (0..len).map(line).collect();
    let (sw, sh) = (shot.w as f32, shot.h as f32);
    let put = |dst: &mut u32, (v, b0, b1): (f32, f32, f32), b: f32| {
        let cover = (b + 0.5 - b0).min(b1 - b + 0.5).clamp(0.0, 1.0);
        if cover <= 0.0 {
            return;
        }
        let step = 1.0 / (b1 - b0).max(1.0);
        let u = (b - b0) * step;
        let get = |u: f32| {
            let u = u.clamp(0.0, 1.0);
            let (x, y) = match flow {
                Edge::Bottom => (u, v),
                Edge::Right => (v, u),
                Edge::Left => (1.0 - v, u),
            };
            let (x, y) = (((x * sw) as i32).min(shot.w - 1), ((y * sh) as i32).min(shot.h - 1));
            shot.px[(y * shot.w + x) as usize]
        };
        // Dos muestras por píxel bastan para que al estrecharse no parpadee.
        let p = if t == 0.0 { get(u) } else { scale(get(u - step / 4.0), 128) + scale(get(u + step / 4.0), 128) };
        let k = (cover * fade as f32) as u32;
        *dst = if k >= 256 { p } else { scale(p, k) };
    };
    // Repartido entre núcleos: a pantalla completa son millones de píxeles.
    let jobs = std::thread::available_parallelism().map_or(1, |n| n.get().min(4));
    let w = c.w as usize;
    let rows = (c.h as usize).div_ceil(jobs).max(1);
    let (lines, put) = (&lines, &put);
    std::thread::scope(|scope| {
        for (n, part) in c.px.chunks_mut(rows * w).enumerate() {
            scope.spawn(move || {
                for (y, row) in part.chunks_mut(w).enumerate() {
                    let y = n * rows + y;
                    row.fill(0);
                    match flow {
                        Edge::Bottom => {
                            if let Some(l) = lines[y] {
                                let (from, to) = ((l.1 - 1.0).max(0.0) as usize, ((l.2 + 1.0).max(0.0) as usize).min(w));
                                for x in from..to {
                                    put(&mut row[x], l, x as f32 + 0.5);
                                }
                            }
                        }
                        _ => {
                            for (x, dst) in row.iter_mut().enumerate() {
                                let i = if flow == Edge::Right { x } else { w - 1 - x };
                                if let Some(l) = lines[i] {
                                    put(dst, l, y as f32 + 0.5);
                                }
                            }
                        }
                    }
                }
            });
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bmp_comes_back() {
        let p = Photo::new(&[0x010203, 0xff0000, 0x00ff00, 0x0000ff, 0xffffff, 0x123456], 3, 2, (0.0, 0.0), 1);
        let b = p.bmp();
        let back = Photo::from_bmp(&b).unwrap();
        assert!(back.pixels().iter().zip(p.pixels()).all(|(a, b)| a & 0xffffff == b & 0xffffff) && back.wide() == 3.0);
        assert!(Photo::from_bmp(&b[..b.len() - 1]).is_none() && Photo::from_bmp(b"BM").is_none());
    }

    #[test]
    fn blur_is_an_exact_mean() {
        let px: Vec<u32> = (0..64 * 9u32).map(|i| i.wrapping_mul(2654435761) & 0xffffff).collect();
        for r in [1usize, 7, 40] {
            let out = sweep(&px, 64, 9, r);
            for (x, y) in [(0, 0), (31, 4), (63, 8)] {
                let sum: u32 = (0..=2 * r).map(|d| px[y * 64 + (x + d).saturating_sub(r).min(63)] & 255).sum();
                assert_eq!(out[x * 9 + y] & 255, sum / (2 * r as u32 + 1));
            }
        }
        assert!(Photo::new(&[0xffffff; 64], 8, 8, (0.0, 0.0), 1).blurred(6.0).px.iter().all(|p| *p == 0xffffff));
    }

    #[test]
    fn the_logo_is_a_d() {
        let look = StartLook { shape: Shape::Dockito, color: None, tune: [0.0, 1.0, 1.0, 1.0, 1.0] };
        let img = look.icon(128);
        let at = |x: usize, y: usize| img.px[y * 128 + x];
        // Esquina vacía, fondo azul, la D blanca, y la raya que la parte.
        assert_eq!(at(1, 1), 0);
        assert!(at(12, 64) & 255 > 230 && at(12, 64) >> 16 & 255 < 90);
        assert!(at(50, 50) & 0xffffff > 0xe00000);
        assert!(at(50, 80) >> 16 & 255 < 90);
    }

    #[test]
    fn layout_rest_and_zoom() {
        let items = vec![(48.0, true); 10];
        let (s, len, v) = layout(&items, 10.0, 8.0, 200.0, 0.0);
        assert_eq!((s, len), (0.0, 20.0 + 480.0 + 72.0));
        assert_eq!(v[1], (66.0, 48.0));

        // En cualquier punto: sin solapes, y el icono bajo el mouse no cambia.
        for m in 0..572 {
            let m = m as f32;
            let (s, len, z) = layout(&items, 10.0, 8.0, m, 1.0);
            assert!(z.windows(2).all(|w| (w[1].0 - w[0].0 - w[0].1 - 8.0).abs() < 0.01));
            for (r, z) in v.iter().zip(&z) {
                let inside = |p: (f32, f32)| m > p.0 + 0.01 && m < p.0 + p.1 - 0.01;
                assert_eq!(inside(*r), inside(*z), "mouse {m}");
            }
            // La ventana reserva este margen a cada lado (ver App::relayout).
            let room = 48.0 * (REACH + 1.0);
            assert!(s >= -room && s + len <= 572.0 + room, "mouse {m}: {s} {len}");
        }
    }

    #[test]
    fn flight() {
        use crate::config::Edge;
        let shot = Shot { w: 80, h: 60, px: (0..4800).map(|i| 0xff000000 | i).collect() };
        for (edge, slot) in [
            (Edge::Bottom, Rect { x: 150.0, y: 180.0, w: 16.0, h: 16.0 }),
            (Edge::Left, Rect { x: 4.0, y: 150.0, w: 16.0, h: 16.0 }),
            (Edge::Right, Rect { x: 180.0, y: 150.0, w: 16.0, h: 16.0 }),
        ] {
            let win = Rect { x: 60.0, y: 40.0, w: 80.0, h: 60.0 };
            for genie in [true, false] {
                let mut px = vec![7; 200 * 200];
                let mut frame = |t| {
                    fly(&mut Canvas { w: 200, h: 200, px: &mut px }, &shot, win, slot, edge, genie, t);
                    px.clone()
                };
                // Empieza idéntica a la ventana: si no, se vería un salto.
                let first = frame(0.0);
                for y in 0..200 {
                    for x in 0..200 {
                        let inside = (60..140).contains(&x) && (40..100).contains(&y);
                        let want = if inside { 0xff000000 | ((y - 40) * 80 + x - 60) as u32 } else { 0 };
                        assert_eq!(first[y * 200 + x], want, "{edge:?} {genie} {x},{y}");
                    }
                }
                // Termina recogida: nada queda fuera del icono.
                let last = frame(1.0);
                assert!(last.iter().enumerate().all(|(i, p)| {
                    let (x, y) = ((i % 200) as f32, (i / 200) as f32);
                    *p == 0 || (x >= slot.x - 1.0 && x <= slot.x + 17.0 && y >= slot.y - 1.0 && y <= slot.y + 17.0)
                }));
                assert!(frame(0.5).iter().any(|p| *p != 0));
            }
        }
        assert_eq!(shot.half().px.len(), 40 * 30);
    }

    #[test]
    fn marks_on_a_screenshot() {
        let mut px = vec![0xffff_ffffu32; 100 * 60];
        for (i, p) in px.iter_mut().enumerate() {
            if i % 100 > 50 && i % 3 == 0 {
                *p = 0xff00_0000;
            }
        }
        let mut c = Canvas { w: 100, h: 60, px: &mut px };
        c.arrow((5.0, 30.0), (40.0, 30.0), 4.0, 0xff0000);
        c.line((-20.0, -20.0), (300.0, -20.0), 4.0, 0xff0000);
        c.blocks(Rect { x: 60.0, y: 10.0, w: 80.0, h: 20.0 }, 10);
        assert_eq!((px[30 * 100 + 20], px[24 * 100 + 30] & 0xff00_ffff), (0xffff_0000, 0xff00_0000), "la línea y su punta");
        assert_eq!(px[50 * 100 + 20], 0xffff_ffff);
        assert!((60..70).all(|x| px[15 * 100 + x] == px[1060]), "un cuadro es de un solo color");
        assert_eq!(px[5 * 100 + 63], 0xffff_ffff, "lo de afuera sigue igual");
    }

    #[test]
    fn games() {
        for g in [r"D:\SteamLibrary\steamapps\common\Portal 2\portal2.exe", r"C:\Riot Games\VALORANT\live\VALORANT.exe", r"C:\XboxGames\Halo\Content\halo.exe"] {
            assert!(is_game(g), "{g}");
        }
        for a in [r"C:\Program Files\Google\Chrome\Application\chrome.exe", r"C:\Program Files\Epic Games\Launcher\Portal\EpicGamesLauncher.exe", r"C:\Riot Games\Riot Client\RiotClientServices.exe", ""] {
            assert!(!is_game(a), "{a}");
        }
    }

    #[test]
    fn notch_art() {
        // Mitad roja, mitad negra: el color vivo es el rojo y se aclara.
        let px: Vec<u32> = (0..32 * 32).map(|i| if i % 32 < 16 { 0xff800000 } else { 0xff000000 }).collect();
        let (blur, tint) = palette(&px, 32);
        assert_eq!((blur.px[0], blur.px[7], tint), (0xff800000, 0xff000000, 0xff4646));
        assert_eq!(palette(&[0xff808080; 64], 8).1, 0xf5f5f7);
        let mut px = vec![0; 100 * 40];
        let mut c = Canvas { w: 100, h: 40, px: &mut px };
        let r = Rect { x: 20.0, y: 0.0, w: 60.0, h: 30.0 };
        c.notch(r, 10.0, 8.0, 0);
        c.glow(&blur, r, 1.0);
        c.triangle(Rect { x: 40.0, y: 5.0, w: 12.0, h: 12.0 }, false, 1.0, 0xffffff, 1.0);
        // Premultiplicado siempre: ningún canal pasa de su alfa.
        assert!(px.iter().all(|p| (0..3).all(|i| (p >> (i * 8)) & 255 <= p >> 24)));
        assert_eq!((px[13] >> 24 > 200, px[50] >> 24, px[39 * 100 + 50]), (false, 255, 0));
        assert_eq!(px[11 * 100 + 44] & 0xffffff, 0xffffff);
        assert!(px[19] >> 24 > 200 && px[80] >> 24 > 200 && px[7 * 100 + 13] == 0);
    }

    #[test]
    fn pins_and_ink() {
        assert!(owns(r"C:\Chrome\chrome.exe", r"c:\chrome\CHROME.exe"));
        assert!(owns(r"C:\Discord\*\Discord.exe", r"C:\Discord\app-1.0.9\Discord.exe"));
        assert!(!owns(r"C:\Discord\*\Discord.exe", r"C:\Discord\Update.exe"));
        assert!(!owns(r"C:\a.exe", r"C:\b.exe"));
        assert_eq!((ink(0xffffff), ink(0x0b2545)), (0x1c1c1e, 0xf5f5f7));
        // Con el dock casi invisible, lo de detrás no decide si se lee: ni una ventana blanca ni una negra.
        for (bg, behind) in [(0x26262a, 0xffffff), (0xf4f4f6, 0)] {
            for o in [0.05, 0.25, 0.4] {
                assert_eq!(ink(mixed(mixed(behind, bg, o), bg, plate(o))), ink(bg));
            }
        }
        assert_eq!(plate(0.75), 0.0);
        // Un cristal oscuro casi transparente sobre un fondo claro lleva letra oscura.
        assert_eq!((ink(mixed(0xffd1e8, 0x26262a, 0.05)), mixed(0x102030, 0xffffff, 0.0), mixed(0, 0xffffff, 1.0)), (0x1c1c1e, 0x102030, 0xffffff));
        assert_eq!(Photo::plain(0x345678).mean(), 0x345678);
    }

    #[test]
    fn blending() {
        // Blanco sobre blanco a cualquier alpha no desborda canales.
        for a in 0..=255u32 {
            for d in 0..=255u32 {
                let mut dst = d * 0x01010101;
                over(&mut dst, a * 0x01010101);
                let c = dst & 255;
                assert_eq!(dst, c * 0x01010101);
                assert!(c >= a);
            }
        }
        let mut px = vec![0; 400];
        let mut c = Canvas { w: 20, h: 20, px: &mut px };
        c.rrect(Rect { x: 0.0, y: 0.0, w: 20.0, h: 20.0 }, 10.0, 0xff8000, 1.0, 0.0);
        assert_eq!((px[0], px[210]), (0, 0xffff8000));
        // Una imagen lisa sigue lisa al escalarla, y puede salirse del lienzo.
        let img = Img { n: 8, px: vec![0xffffffff; 64] };
        let mut c = Canvas { w: 20, h: 20, px: &mut px };
        c.image(&img, Rect { x: -5.5, y: -5.5, w: 13.0, h: 13.0 }, 1.0);
        assert!(px[0] >> 24 >= 0xfc);
    }

    #[test]
    fn glass_stays_readable_and_inside() {
        for (tint, back) in [(0x202024, 0xffffff), (0xf4f4f6, 0x000000), (0x202024, 0x203040)] {
            let mut px = vec![0; 60 * 40];
            let mut c = Canvas { w: 60, h: 40, px: &mut px };
            let (r, photo) = (Rect { x: 10.0, y: 10.0, w: 40.0, h: 20.0 }, Photo::new(&[back; 16], 4, 4, (0.0, 0.0), 1).blurred(2.0));
            let l = Lens { tint, opacity: 0.1, bend: 6.0, shine: 0.7, radius: 8.0, air: 4.0, line: 1.5 };
            c.glass(r, &photo, (0.0, 0.0), &Lens { opacity: photo.enough(r, &l), ..l });
            let mid = px[20 * 60 + 30];
            let gray = light([16, 8, 0].map(|s| (mid >> s & 255) as f32));
            assert!(mid >> 24 == 255 && if tint < 0x808080 { gray < 116.0 } else { gray > 160.0 }, "{tint:x} {gray}");
            assert_eq!((px[0], px[20 * 60 + 5]), (0, 0));
        }
    }

    #[test]
    fn a_page_is_busy_and_a_wave_is_not() {
        let paint = |f: &dyn Fn(i32, i32) -> bool| Photo::new(&(0..200 * 200).map(|i| if f(i % 200, i / 200) { 0xffffff } else { 0x101020 }).collect::<Vec<_>>(), 200, 200, (0.0, 0.0), 1).busy();
        assert!(paint(&|x, y| y % 16 > 8 || x % 7 > 1));
        assert!(!paint(&|x, y| (x - y).abs() < 30 || x > 150));
    }

    #[test]
    fn made_wallpapers() {
        let one = Photo::mesh(&[0x204060], 40, 30);
        assert!(one.px.iter().all(|p| [16, 8, 0].iter().all(|s| (p >> s & 255).abs_diff(0x204060 >> s & 255) <= 1)));
        let two = Photo::mesh(&[0xff0000, 0x0000ff], 64, 40);
        assert!(two.px[64 * 4 + 5] >> 16 > 200 && two.px[64 * 34 + 58] & 255 > 200);
        let gray = Photo::mesh(&[0xc08040], 8, 8).graded(1.0, 0.0, 0.0, 0).px[9];
        assert!((gray >> 16).abs_diff(gray & 255) <= 1);
        let same = two.px.clone();
        assert_eq!(Photo { px: same.clone(), ..two }.graded(1.0, 1.0, 0.0, 0xffffff).px.iter().zip(&same).filter(|(a, b)| a.abs_diff(**b) > 0x020202).count(), 0);
        assert_eq!(Photo::mesh(&[0xffffff], 4, 4).graded(0.5, 1.0, 0.0, 0).px[0] & 255, 127);
        // Filas de 5 píxeles: 15 bytes y uno de relleno.
        let b = Photo::new(&[0x010203; 10], 5, 2, (0.0, 0.0), 1).bmp();
        assert_eq!((b.len(), &b[..2], &b[54..57], b[69], &b[28..30]), (54 + 32, &b"BM"[..], &[3, 2, 1][..], 0, &[24, 0][..]));
    }

    #[test]
    fn a_hidden_number_is_noticed() {
        let mut px = vec![0xffffffff; 40];
        let c = Canvas { w: 10, h: 4, px: &mut px };
        // Tapa la mitad de abajo del segundo.
        let keep: Vec<u32> = (0..40).map(|i| if i >= 20 && i % 10 >= 5 { 0 } else { 256 }).collect();
        assert_eq!((c.hidden(&[(0, 5)], 0, &keep), c.hidden(&[(0, 5), (5, 10)], 0, &keep), c.hidden(&[], 0, &keep)), (0.0, 0.5, 0.0));
    }

    /// Para verlos sin Windows: DOCKITO_FONDOS=archivo.bmp cargo test wallpapers_sample
    #[test]
    fn wallpapers_sample() {
        let Ok(file) = std::env::var("DOCKITO_FONDOS") else { return };
        let (w, h) = (1280, 720);
        let mut px = vec![0xff000000; (w * h) as usize];
        let mut c = Canvas { w, h, px: &mut px };
        for (i, list) in crate::config::MESHES.iter().enumerate() {
            let p = Photo::mesh(&crate::config::mesh(list).unwrap(), 640, 360);
            let r = Rect { x: 10.0 + (i % 4) as f32 * 317.0, y: 10.0 + (i / 4) as f32 * 180.0, w: 300.0, h: 168.0 };
            c.photo(r, &p, 12.0);
        }
        std::fs::write(file, Photo::new(&px, w, h, (0.0, 0.0), 1).bmp()).unwrap();
    }

    /// Vestidos, los iconos siguen premultiplicados, y cada estilo hace lo suyo.
    #[test]
    fn icons_get_dressed() {
        let n = 32;
        // Placa blanca con un punto azul, y una silueta suelta.
        let mut card = vec![0; 1024];
        Canvas { w: n, h: n, px: &mut card }.rrect(Rect { x: 1.0, y: 1.0, w: 30.0, h: 30.0 }, 6.0, 0xffffff, 1.0, 0.0);
        Canvas { w: n, h: n, px: &mut card }.rrect(Rect { x: 12.0, y: 12.0, w: 8.0, h: 8.0 }, 4.0, 0x1060ff, 1.0, 0.0);
        let card = Img { n, px: card };
        let mut dot = vec![0; 1024];
        Canvas { w: n, h: n, px: &mut dot }.rrect(Rect { x: 8.0, y: 8.0, w: 16.0, h: 16.0 }, 8.0, 0x20c040, 1.0, 0.0);
        let dot = Img { n, px: dot };
        for skin in [Skin::Plain, Skin::Dark, Skin::Clear(0xf5f5f7), Skin::Clear(0x1c1c1e), Skin::Tinted(0xff9500)] {
            for plate in [false, true] {
                for img in [&card, &dot] {
                    let d = img.dressed(skin, plate);
                    assert!(d.px.iter().all(|p| (0..3).all(|i| p >> (i * 8) & 255 <= p >> 24)), "{skin:?}");
                    assert_eq!(d.px[0], 0);
                }
            }
        }
        let at = |i: &Img, x: usize, y: usize| i.px[y * 32 + x];
        let dark = card.dressed(Skin::Dark, false);
        assert!(at(&dark, 5, 5) & 255 < 60 && at(&dark, 16, 16) == at(&card, 16, 16), "fondo negro, marca igual");
        let (clear, tint) = (card.dressed(Skin::Clear(0xf5f5f7), false), card.dressed(Skin::Tinted(0xff0000), false));
        assert!(at(&clear, 16, 16) >> 24 < 80 && at(&clear, 5, 5) >> 24 > 200);
        assert!(at(&tint, 16, 16) >> 16 & 255 > at(&tint, 16, 16) & 255);
        // La silueta gana placa; la que ya la trae, solo se ajusta.
        assert!(at(&dot, 3, 3) == 0 && at(&dot.dressed(Skin::Plain, true), 4, 6) != 0);
        assert!(at(&card.dressed(Skin::Plain, true), 16, 16) & 255 > 250 && at(&card.dressed(Skin::Plain, true), 5, 16) & 255 > 250);
    }

    /// Para verlo sin Windows: DOCKITO_ICONOS=n,archivo.bgra (iconos de n×n en columna) cargo test icons_sample
    #[test]
    fn icons_sample() {
        let Ok(v) = std::env::var("DOCKITO_ICONOS") else { return };
        let (n, file) = v.split_once(',').unwrap();
        let n: usize = n.parse().unwrap();
        let all: Vec<u32> = std::fs::read(file).unwrap().as_chunks::<4>().0.iter().map(|b| u32::from_le_bytes(*b)).collect();
        let mut out = vec![];
        for (skin, plate) in [Skin::Plain, Skin::Dark, Skin::Clear(0xf5f5f7), Skin::Clear(0x1c1c1e), Skin::Tinted(0x0a84ff), Skin::Tinted(0xff9f7a)].into_iter().flat_map(|s| [(s, false), (s, true)]) {
            for px in all.chunks(n * n) {
                out.extend(Img { n: n as i32, px: px.to_vec() }.dressed(skin, plate).px.iter().flat_map(|p| p.to_le_bytes()));
            }
        }
        std::fs::write(format!("{file}.sale"), out).unwrap();
    }

    /// Para verlo sin Windows: DOCKITO_FOTO=ancho,alto,archivo.bgra cargo test muestra
    #[test]
    fn muestra() {
        let Ok(v) = std::env::var("DOCKITO_FOTO") else { return };
        let v: Vec<_> = v.split(',').collect();
        let (w, h): (i32, i32) = (v[0].parse().unwrap(), v[1].parse().unwrap());
        let mut px: Vec<u32> = std::fs::read(v[2]).unwrap().as_chunks::<4>().0.iter().map(|b| u32::from_le_bytes(*b)).collect();
        let t = std::time::Instant::now();
        let raw = Photo::new(&px, w, h, (0.0, 0.0), 2);
        let mut c = Canvas { w, h, px: &mut px };
        for (i, (blur, opacity, bend)) in [(2.0, 0.15, 16.0), (10.0, 0.2, 36.0), (40.0, 0.5, 14.0)].into_iter().enumerate() {
            let l = Lens { tint: 0x26262a, opacity, bend, shine: if i == 0 { 1.0 } else { 0.8 }, radius: 26.0, air: 30.0, line: if i == 0 { 1.5 } else { 0.0 } };
            c.glass(Rect { x: 60.0 + 440.0 * i as f32, y: 80.0, w: 400.0, h: 600.0 }, &raw.blurred(blur), (0.0, 0.0), &l);
        }
        eprintln!("{:?}", t.elapsed());
        std::fs::write(format!("{}.sale", v[2]), px.iter().flat_map(|p| p.to_le_bytes()).collect::<Vec<_>>()).unwrap();
    }

    #[test]
    fn colors_shift_and_return() {
        for rgb in [0x0a84ff, 0xff375f, 0x28c840, 0x808080, 0xffffff, 0x000000, 0xfebc2e] {
            assert_eq!(shifted(rgb, 0.0, 1.0, 1.0), rgb, "{rgb:06x}");
            assert_eq!(shifted(rgb, 360.0, 1.0, 1.0), rgb, "{rgb:06x}");
        }
        assert_eq!((shifted(0xff0000, 120.0, 1.0, 1.0), shifted(0xff0000, -120.0, 1.0, 1.0)), (0x00ff00, 0x0000ff));
        assert_eq!((shifted(0xff0000, 0.0, 0.0, 1.0), shifted(0xff0000, 0.0, 1.0, 0.0)), (0xffffff, 0x000000));
    }
}
