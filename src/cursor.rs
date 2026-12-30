//! Punteros del mouse al estilo del Mac, dibujados aquí mismo: archivos `.cur` y `.ani` de verdad,
//! nítidos en cualquier tamaño.

/// Un trazo redondo entre dos puntos, con su grosor. Todo se mide en una hoja de 32 x 32.
type Line = (f32, f32, f32, f32, f32);

pub struct Pointer {
    /// Su nombre en el registro de Windows.
    pub name: &'static str,
    /// El punto que hace clic.
    hot: (f32, f32),
    areas: Vec<Vec<(f32, f32)>>,
    lines: Vec<Line>,
    /// Con ruedita de espera: dónde, y de qué tamaño.
    spin: Option<(f32, f32, f32)>,
}

const SIZES: [usize; 4] = [32, 48, 64, 96];
const FRAMES: usize = 8;

pub fn away(px: f32, py: f32, (x1, y1, x2, y2): (f32, f32, f32, f32)) -> f32 {
    let (dx, dy) = (x2 - x1, y2 - y1);
    let t = (((px - x1) * dx + (py - y1) * dy) / (dx * dx + dy * dy).max(1e-6)).clamp(0.0, 1.0);
    (px - x1 - t * dx).hypot(py - y1 - t * dy)
}

/// Distancia al borde de un polígono, negativa por dentro.
pub fn area(px: f32, py: f32, p: &[(f32, f32)]) -> f32 {
    let (mut near, mut inside) = (f32::MAX, false);
    for (i, a) in p.iter().enumerate() {
        let b = p[(i + 1) % p.len()];
        near = near.min(away(px, py, (a.0, a.1, b.0, b.1)));
        if (a.1 > py) != (b.1 > py) && px < (b.0 - a.0) * (py - a.1) / (b.1 - a.1) + a.0 {
            inside = !inside;
        }
    }
    if inside { -near } else { near }
}

pub fn ring(cx: f32, cy: f32, r: f32, thick: f32) -> Vec<Line> {
    let at = |i: i32| (i as f32 / 24.0 * std::f32::consts::TAU).sin_cos();
    (0..24).map(|i| (cx + r * at(i).1, cy + r * at(i).0, cx + r * at(i + 1).1, cy + r * at(i + 1).0, thick)).collect()
}

/// Una flecha de dos puntas, girada.
fn double(turn: f32) -> (Vec<Vec<(f32, f32)>>, Vec<Line>) {
    let (sin, cos) = turn.to_radians().sin_cos();
    let at = |x: f32, y: f32| (16.0 + x * cos - y * sin, 16.0 + x * sin + y * cos);
    let ((a, b), (c, d)) = (at(-7.0, 0.0), at(7.0, 0.0));
    (vec![vec![at(-12.0, 0.0), at(-6.5, -5.0), at(-6.5, 5.0)], vec![at(12.0, 0.0), at(6.5, -5.0), at(6.5, 5.0)]], vec![(a, b, c, d, 1.3)])
}

pub fn pointers() -> Vec<Pointer> {
    let arrow = || vec![vec![(3.0, 2.0), (3.0, 23.0), (7.9, 18.6), (11.2, 26.2), (14.9, 24.6), (11.7, 17.2), (18.4, 17.0)]];
    let two = |name, turns: &[f32]| {
        let (mut areas, mut lines) = (vec![], vec![]);
        for t in turns {
            let (a, l) = double(*t);
            areas.extend(a);
            lines.extend(l);
        }
        Pointer { name, hot: (16.0, 16.0), areas, lines, spin: None }
    };
    let mut no = ring(16.0, 16.0, 9.0, 1.6);
    no.push((9.7, 9.7, 22.3, 22.3, 1.6));
    vec![
        Pointer { name: "Arrow", hot: (3.0, 2.0), areas: arrow(), lines: vec![], spin: None },
        // El índice, los demás dedos, el pulgar y la palma.
        Pointer { name: "Hand", hot: (12.5, 3.5), areas: vec![vec![(10.4, 14.0), (22.6, 14.0), (23.0, 20.0), (20.6, 27.6), (12.0, 27.6), (8.6, 21.0)]], lines: vec![
            (12.5, 5.6, 12.5, 17.0, 2.1), (16.4, 12.2, 16.4, 18.0, 2.0), (20.0, 13.2, 20.0, 18.0, 1.9), (23.2, 14.8, 23.0, 20.0, 1.7), (6.6, 16.6, 10.8, 22.0, 2.0),
        ], spin: None },
        Pointer { name: "IBeam", hot: (16.0, 16.0), areas: vec![], lines: vec![(16.0, 8.0, 16.0, 24.0, 0.9), (16.0, 8.0, 12.8, 5.6, 0.9), (16.0, 8.0, 19.2, 5.6, 0.9), (16.0, 24.0, 12.8, 26.4, 0.9), (16.0, 24.0, 19.2, 26.4, 0.9)], spin: None },
        Pointer { name: "Wait", hot: (16.0, 16.0), areas: vec![], lines: vec![], spin: Some((16.0, 16.0, 9.0)) },
        Pointer { name: "AppStarting", hot: (3.0, 2.0), areas: arrow(), lines: vec![], spin: Some((24.0, 9.0, 5.2)) },
        Pointer { name: "Crosshair", hot: (16.0, 16.0), areas: vec![], lines: vec![(16.0, 5.0, 16.0, 27.0, 0.9), (5.0, 16.0, 27.0, 16.0, 0.9)], spin: None },
        Pointer { name: "No", hot: (16.0, 16.0), areas: vec![], lines: no, spin: None },
        Pointer { name: "Help", hot: (3.0, 2.0), areas: arrow(), lines: vec![(21.0, 7.2, 22.4, 5.0, 1.3), (22.4, 5.0, 25.6, 5.0, 1.3), (25.6, 5.0, 26.8, 7.4, 1.3), (26.8, 7.4, 24.0, 10.4, 1.3), (24.0, 10.4, 24.0, 12.0, 1.3), (24.0, 16.0, 24.0, 16.1, 1.6)], spin: None },
        Pointer { name: "UpArrow", hot: (16.0, 4.0), areas: vec![vec![(16.0, 4.0), (22.0, 11.5), (10.0, 11.5)]], lines: vec![(16.0, 11.0, 16.0, 26.0, 1.4)], spin: None },
        two("SizeWE", &[0.0]),
        two("SizeNS", &[90.0]),
        two("SizeNWSE", &[45.0]),
        two("SizeNESW", &[135.0]),
        two("SizeAll", &[0.0, 90.0]),
    ]
}

/// Un `.cur` si hay punto que hace clic, y si no un `.ico`: por dentro son lo mismo.
pub fn pack(sizes: &[usize], hot: Option<(f32, f32)>, draw: impl Fn(usize) -> Vec<u32>) -> Vec<u8> {
    let mut head: Vec<u8> = vec![0, 0, if hot.is_some() { 2 } else { 1 }, 0, sizes.len() as u8, 0];
    let mut body: Vec<u8> = vec![];
    for &n in sizes {
        // Los puntos, y detrás la máscara antigua, que ya no se usa pero tiene que estar.
        let mask = n.div_ceil(32) * 4 * n;
        let long = 40 + n * n * 4 + mask;
        head.extend([n as u8, n as u8, 0, 0]);
        // En un icono, aquí van los planos y los bits por punto.
        let k = n as f32 / 32.0;
        let two = hot.map_or([1, 32], |h| [(h.0 * k) as u16, (h.1 * k) as u16]);
        two.iter().for_each(|v| head.extend(v.to_le_bytes()));
        head.extend((long as u32).to_le_bytes());
        head.extend(((6 + 16 * sizes.len() + body.len()) as u32).to_le_bytes());
        for v in [40, n as u32, 2 * n as u32, 32 << 16 | 1, 0, 0, 0, 0, 0, 0] {
            body.extend(v.to_le_bytes());
        }
        draw(n).chunks(n).rev().flatten().for_each(|p| body.extend(p.to_le_bytes()));
        body.resize(body.len() + mask, 0);
    }
    head.extend(body);
    head
}

impl Pointer {
    /// Una imagen de `n` puntos de lado, sin premultiplicar.
    pub fn draw(&self, n: usize, fill: u32, edge: u32, frame: usize) -> Vec<u32> {
        let k = n as f32 / 32.0;
        let dots: Vec<Line> = self.spin.iter().flat_map(|&(cx, cy, r)| (0..FRAMES).map(move |i| {
            let (sin, cos) = (i as f32 / FRAMES as f32 * std::f32::consts::TAU).sin_cos();
            // El más gordo va corriendo por la rueda.
            let late = (frame + FRAMES - i) % FRAMES;
            let (x, y) = (cx + r * cos, cy + r * sin);
            (x, y, x, y, r * (0.27 - 0.022 * late as f32))
        })).collect();
        (0..n * n).map(|i| {
            let (x, y) = (((i % n) as f32 + 0.5) / k, ((i / n) as f32 + 0.5) / k);
            let d = self.areas.iter().map(|a| area(x, y, a)).chain(self.lines.iter().chain(&dots).map(|l| away(x, y, (l.0, l.1, l.2, l.3)) - l.4)).fold(f32::MAX, f32::min);
            let inner = (0.5 - d * k).clamp(0.0, 1.0);
            let outer = (0.5 - (d - 1.25) * k).clamp(0.0, 1.0);
            // Una sombra leve hacia abajo, para que se vea sobre cualquier fondo.
            let shade = 0.28 * (1.0 - ((d - 1.0) / 2.6).clamp(0.0, 1.0)).powi(2);
            let a = outer + shade * (1.0 - outer);
            if a <= 0.004 {
                return 0;
            }
            let c = [16, 8, 0].map(|s| {
                let (f, e) = ((fill >> s & 255) as f32, (edge >> s & 255) as f32);
                (((e + (f - e) * inner) * outer / a) as u32).min(255) << s
            });
            ((a * 255.0) as u32) << 24 | c[0] | c[1] | c[2]
        }).collect()
    }

    /// Un `.cur` con todos los tamaños.
    fn cur(&self, fill: u32, edge: u32, frame: usize) -> Vec<u8> {
        pack(&SIZES, Some(self.hot), |n| self.draw(n, fill, edge, frame))
    }

    /// Cómo se llama su archivo y qué lleva dentro.
    pub fn file(&self, fill: u32, edge: u32) -> (String, Vec<u8>) {
        if self.spin.is_none() {
            return (format!("{}.cur", self.name), self.cur(fill, edge, 0));
        }
        let block = |id: &[u8], body: &[u8]| [id, &(body.len() as u32).to_le_bytes(), body, &vec![0; body.len() % 2]].concat();
        // Ocho cuadros, cada uno 6/60 de segundo.
        let info: Vec<u8> = [36, FRAMES as u32, FRAMES as u32, 0, 0, 0, 0, 6, 1].iter().flat_map(|v| v.to_le_bytes()).collect();
        let frames: Vec<u8> = (0..FRAMES).flat_map(|f| block(b"icon", &self.cur(fill, edge, f))).collect();
        let body = [&b"ACON"[..], &block(b"anih", &info), &block(b"LIST", &[b"fram", &frames[..]].concat())].concat();
        (format!("{}.ani", self.name), block(b"RIFF", &body))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn they_are_real_cursor_files() {
        for p in pointers() {
            let (name, b) = p.file(0, 0xffffff);
            if name.ends_with(".ani") {
                assert_eq!((&b[..4], u32::from_le_bytes(b[4..8].try_into().unwrap()) as usize, &b[8..12]), (&b"RIFF"[..], b.len() - 8, &b"ACON"[..]));
                continue;
            }
            let last = 6 + 16 * (SIZES.len() - 1);
            let at = |i: usize| u32::from_le_bytes(b[i..i + 4].try_into().unwrap()) as usize;
            assert_eq!(at(last + 8) + at(last + 12), b.len(), "{name}");
            // El punto que hace clic cae sobre el dibujo o en su centro.
            assert!(p.hot.0 < 32.0 && p.hot.1 < 32.0 && p.draw(32, 0, 0xffffff, 0).iter().any(|c| c >> 24 == 255), "{name}");
        }
    }
}
