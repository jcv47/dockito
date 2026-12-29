//! Geometría del dock y dibujo por software (BGRA premultiplicado). Sin Win32.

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

impl Canvas<'_> {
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
    pub fn image(&mut self, img: &Img, r: Rect) {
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
                over(&mut self.px[(y * self.w + x) as usize], scale(top, 256 - fy) + scale(bot, fy));
            }
        }
    }

    pub fn text(&mut self, m: &Mask, x: i32, y: i32, rgb: u32) {
        let solid = premul(rgb, 1.0);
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
        c.image(&img, Rect { x: -5.5, y: -5.5, w: 13.0, h: 13.0 });
        assert!(px[0] >> 24 >= 0xfc);
    }
}
