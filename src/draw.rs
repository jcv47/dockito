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

    /// La misma foto, ajustada al ancho de `r`.
    pub fn fit(&self, r: Rect) -> Self {
        let k = r.w / self.w as f32;
        Self { at: (r.x, r.y - (self.h as f32 * k - r.h) / 2.0), k, w: self.w, h: self.h, px: self.px.clone() }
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
    let n = (2 * r + 1) as u32;
    let split = |p: u32| [p >> 16 & 255, p >> 8 & 255, p & 255];
    for y in 0..h {
        let row = &px[y * w..(y + 1) * w];
        let at = |x: isize| split(row[x.clamp(0, w as isize - 1) as usize]);
        let mut sum = [0u32; 3];
        for x in -(r as isize)..=r as isize {
            (0..3).for_each(|i| sum[i] += at(x)[i]);
        }
        for x in 0..w {
            out[x * h + y] = sum[0] / n << 16 | sum[1] / n << 8 | sum[2] / n;
            let (new, old) = (at((x + r + 1) as isize), at(x as isize - r as isize));
            (0..3).for_each(|i| sum[i] = sum[i] + new[i] - old[i]);
        }
    }
    out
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
            let cover = (0.5 - d).clamp(0.0, 1.0);
            let c = [0, 1, 2].map(|i| {
                let v = (gray + (c[i] - gray) * 1.3).clamp(0.0, 255.0);
                let v = v + (tint[i] - v) * k;
                ((v + (255.0 - v) * (rim * l.shine).min(1.0)) * cover) as u32
            });
            over(dst, ((cover * 255.0) as u32) << 24 | c[0] << 16 | c[1] << 8 | c[2]);
        };
        // Repartido entre núcleos, igual que `fly`.
        let jobs = std::thread::available_parallelism().map_or(1, |n| n.get().min(4));
        let w = self.w as usize;
        let rows = ((y1 - y0) as usize).div_ceil(jobs);
        let paint = &paint;
        std::thread::scope(|scope| {
            for (n, part) in self.px[y0 as usize * w..y1 as usize * w].chunks_mut(rows * w).enumerate() {
                scope.spawn(move || {
                    for (i, row) in part.chunks_mut(w).enumerate() {
                        let y = y0 as f32 + (n * rows + i) as f32 + 0.5;
                        (x0..x1).for_each(|x| paint(x as f32 + 0.5, y, &mut row[x as usize]));
                    }
                });
            }
        });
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
            let l = Lens { tint, opacity: 0.1, bend: 6.0, shine: 0.7, radius: 8.0, air: 4.0 };
            c.glass(r, &photo, (0.0, 0.0), &Lens { opacity: photo.enough(r, &l), ..l });
            let mid = px[20 * 60 + 30];
            let gray = light([16, 8, 0].map(|s| (mid >> s & 255) as f32));
            assert!(mid >> 24 == 255 && if tint < 0x808080 { gray < 116.0 } else { gray > 160.0 }, "{tint:x} {gray}");
            assert_eq!((px[0], px[20 * 60 + 5]), (0, 0));
        }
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
        for (i, (blur, opacity, bend)) in [(6.0, 0.18, 26.0), (30.0, 0.35, 16.0), (40.0, 0.7, 0.0)].into_iter().enumerate() {
            let l = Lens { tint: if i == 1 { 0xf4f4f6 } else { 0x26262a }, opacity, bend, shine: 0.8, radius: 28.0, air: 30.0 };
            c.glass(Rect { x: 60.0 + 440.0 * i as f32, y: 80.0, w: 400.0, h: 600.0 }, &raw.blurred(blur), (0.0, 0.0), &l);
        }
        eprintln!("{:?}", t.elapsed());
        std::fs::write(format!("{}.sale", v[2]), px.iter().flat_map(|p| p.to_le_bytes()).collect::<Vec<_>>()).unwrap();
    }
}
