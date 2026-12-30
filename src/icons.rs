//! Carpetas e iconos de sistema al estilo del Mac, dibujados aquí mismo: archivos `.ico` de verdad.

use crate::cursor::{area, away, pack, ring};

type Dot = (f32, f32);

/// Todo se mide en una hoja de 64 x 64.
enum Shape {
    /// Un polígono, y cuánto se redondea hacia afuera.
    Area(Vec<Dot>, f32),
    Line(f32, f32, f32, f32, f32),
}

struct Layer {
    shapes: Vec<Shape>,
    /// Color de arriba y de abajo, y cuánto tapa.
    top: u32,
    low: u32,
    alpha: f32,
    /// Borde difuso, para las sombras.
    soft: f32,
}

pub const SIZES: [usize; 8] = [16, 20, 24, 32, 48, 64, 128, 256];

/// Los que hay: carpetas primero, con su dibujo, y después lo demás.
pub const NAMES: [&str; 14] = ["carpeta", "escritorio", "documentos", "descargas", "imagenes", "musica", "videos", "usuario", "equipo", "red", "papelera", "papelera-llena", "disco", "panel"];

pub fn mix(a: u32, b: u32, t: f32) -> u32 {
    [16, 8, 0].iter().map(|s| { let (x, y) = ((a >> s & 255) as f32, (b >> s & 255) as f32); ((x + (y - x) * t).round() as u32) << s }).sum()
}

fn rect(x: f32, y: f32, w: f32, h: f32, r: f32) -> Shape {
    Shape::Area(vec![(x + r, y + r), (x + w - r, y + r), (x + w - r, y + h - r), (x + r, y + h - r)], r)
}

fn path(dots: &[Dot], thick: f32) -> Vec<Shape> {
    dots.windows(2).map(|d| Shape::Line(d[0].0, d[0].1, d[1].0, d[1].1, thick)).collect()
}

fn circle(x: f32, y: f32, r: f32, thick: f32) -> Vec<Shape> {
    ring(x, y, r, thick).into_iter().map(|l| Shape::Line(l.0, l.1, l.2, l.3, l.4)).collect()
}

fn flat(shapes: Vec<Shape>, rgb: u32, alpha: f32) -> Layer {
    Layer { shapes, top: rgb, low: rgb, alpha, soft: 0.0 }
}

fn fade(shapes: Vec<Shape>, top: u32, low: u32) -> Layer {
    Layer { shapes, top, low, alpha: 1.0, soft: 0.0 }
}

fn shadow(shapes: Vec<Shape>) -> Layer {
    Layer { shapes, top: 0, low: 0, alpha: 0.3, soft: 3.0 }
}

/// El dibujo hundido en la carpeta, centrado en (32, 38.5).
fn glyph(name: &str) -> Vec<Shape> {
    match name {
        "escritorio" => vec![rect(22.0, 30.0, 20.0, 13.0, 2.0), rect(30.0, 43.0, 4.0, 3.0, 0.2), rect(26.0, 45.5, 12.0, 2.0, 1.0)],
        "documentos" => [33.0, 38.5, 44.0].iter().map(|y| rect(23.0, y - 1.25, if *y > 40.0 { 11.0 } else { 18.0 }, 2.5, 1.2)).collect(),
        "descargas" => [path(&[(32.0, 30.0), (32.0, 42.5)], 1.6), path(&[(26.0, 37.5), (32.0, 43.5), (38.0, 37.5)], 1.6), path(&[(25.0, 47.5), (39.0, 47.5)], 1.4)].into_iter().flatten().collect(),
        "imagenes" => [path(&[(22.5, 31.0), (41.5, 31.0), (41.5, 46.0), (22.5, 46.0), (22.5, 31.0)], 1.2), vec![Shape::Line(28.0, 35.8, 28.0, 35.9, 1.7), Shape::Area(vec![(24.0, 45.5), (30.0, 40.0), (33.0, 42.5), (37.0, 37.5), (40.5, 41.5), (40.5, 45.5)], 0.3)]].into_iter().flatten().collect(),
        "musica" => vec![Shape::Line(29.0, 32.5, 29.0, 44.5, 1.1), Shape::Line(38.5, 30.5, 38.5, 42.5, 1.1), Shape::Area(vec![(29.0, 31.5), (38.5, 29.5), (38.5, 33.0), (29.0, 35.0)], 1.0), Shape::Line(26.2, 45.2, 27.4, 44.8, 2.7), Shape::Line(35.7, 43.2, 36.9, 42.8, 2.7)],
        "videos" => vec![Shape::Area(vec![(28.5, 32.5), (39.0, 38.5), (28.5, 44.5)], 1.8)],
        "usuario" => vec![Shape::Line(32.0, 34.0, 32.0, 34.1, 4.2), Shape::Area(vec![(25.5, 46.0), (27.0, 43.2), (32.0, 42.0), (37.0, 43.2), (38.5, 46.0)], 1.5)],
        _ => vec![],
    }
}

/// `c`: el color de las carpetas y las pantallas.
fn layers(name: &str, c: u32) -> Vec<Layer> {
    let (light, dark) = (|t| mix(c, 0xffffff, t), |t| mix(c, 0, t));
    let bin = || Shape::Area(vec![(16.5, 17.0), (47.5, 17.0), (44.0, 57.0), (20.0, 57.0)], 2.5);
    match name {
        "equipo" => vec![
            shadow(vec![rect(5.0, 10.0, 54.0, 38.0, 4.0)]),
            fade(vec![Shape::Area(vec![(27.0, 46.0), (37.0, 46.0), (38.5, 56.0), (25.5, 56.0)], 0.3)], 0xa9adb5, 0xd9dce1),
            flat(vec![rect(20.0, 55.0, 24.0, 2.6, 1.3)], 0xc4c8ce, 1.0),
            fade(vec![rect(5.0, 8.0, 54.0, 39.0, 4.0)], 0xf1f3f6, 0xc3c7ce),
            fade(vec![rect(8.0, 11.0, 48.0, 30.0, 1.8)], light(0.38), dark(0.22)),
            flat(vec![Shape::Area(vec![(8.6, 38.0), (8.6, 12.4), (39.0, 12.4)], 0.6)], 0xffffff, 0.13),
        ],
        "red" => vec![
            shadow(vec![Shape::Line(32.0, 34.0, 32.0, 34.1, 26.0)]),
            fade(vec![Shape::Line(32.0, 32.0, 32.0, 32.1, 26.0)], light(0.35), dark(0.12)),
            flat([circle(32.0, 32.0, 17.0, 1.25), path(&[(15.0, 32.0), (49.0, 32.0)], 1.25), path(&[(32.0, 15.0), (32.0, 49.0)], 1.25), (0..2).flat_map(|k| {
                let side = [-8.0, 8.0][k];
                path(&(0..=12).map(|i| { let (s, c) = (i as f32 / 12.0 * std::f32::consts::PI).sin_cos(); (32.0 + side * s, 32.0 - 17.0 * c) }).collect::<Vec<_>>(), 1.25)
            }).collect()].into_iter().flatten().collect(), 0xffffff, 0.95),
        ],
        "papelera" | "papelera-llena" => {
            let mut all = vec![shadow(vec![bin()]), Layer { alpha: 0.92, ..fade(vec![bin()], 0xdfe3e8, 0xb4bac3) }];
            all.push(fade(vec![Shape::Area(vec![(17.0, 15.5), (47.0, 15.5), (45.5, 19.0), (18.5, 19.0)], 2.0)], 0x868d98, 0xa3a9b3));
            if name == "papelera-llena" {
                all.push(fade(vec![Shape::Area(vec![(19.0, 18.0), (21.5, 9.5), (28.0, 12.0), (31.0, 18.0)], 1.5), Shape::Area(vec![(34.0, 18.0), (37.0, 10.5), (44.0, 12.5), (45.0, 18.0)], 1.5)], 0xf2f4f7, 0xd5d9df));
                all.push(fade(vec![Shape::Area(vec![(26.0, 18.5), (29.0, 7.0), (36.0, 8.0), (39.0, 18.5)], 1.5)], 0xffffff, 0xe2e5ea));
            }
            all.push(flat([24.0, 32.0, 40.0].iter().map(|&x| Shape::Line(x, 26.0, 32.0 + (x - 32.0) * 0.82, 51.0, 0.95)).collect(), 0x7d8490, 0.75));
            all.push(flat(path(&[(15.6, 20.6), (48.4, 20.6)], 1.7), 0xf7f8fa, 1.0));
            all
        }
        "disco" => vec![
            shadow(vec![rect(7.0, 14.0, 50.0, 40.0, 7.0)]),
            fade(vec![rect(7.0, 11.0, 50.0, 42.0, 7.0)], 0xe9ebef, 0xbfc4cc),
            fade(vec![rect(7.0, 38.0, 50.0, 15.0, 6.5)], 0xaab0ba, 0x8d949f),
            flat(vec![Shape::Line(49.0, 45.5, 49.0, 45.6, 1.9)], light(0.25), 1.0),
            flat(vec![Shape::Line(15.0, 45.5, 28.0, 45.5, 1.0)], 0xffffff, 0.5),
        ],
        "panel" => vec![
            shadow(vec![rect(7.0, 9.0, 50.0, 50.0, 12.0)]),
            fade(vec![rect(7.0, 7.0, 50.0, 50.0, 12.0)], 0xa4aab4, 0x666c77),
            flat([circle(32.0, 32.0, 10.5, 2.6), (0..8).map(|i| {
                let (s, c) = (i as f32 * std::f32::consts::FRAC_PI_4).sin_cos();
                Shape::Line(32.0 + 13.0 * c, 32.0 + 13.0 * s, 32.0 + 16.2 * c, 32.0 + 16.2 * s, 2.3)
            }).collect(), vec![Shape::Line(32.0, 32.0, 32.0, 32.1, 3.2)]].into_iter().flatten().collect(), 0xf4f5f8, 1.0),
        ],
        // Para tapar la flecha de los accesos directos.
        "vacio" => vec![],
        _ => vec![
            shadow(vec![rect(4.0, 14.0, 56.0, 42.0, 4.5)]),
            fade(vec![Shape::Area(vec![(7.5, 13.5), (22.0, 13.5), (26.5, 18.0), (56.5, 18.0), (56.5, 49.0), (7.5, 49.0)], 3.5)], dark(0.12), dark(0.28)),
            fade(vec![rect(4.0, 21.5, 56.0, 34.0, 4.5)], light(0.42), light(0.04)),
            flat(path(&[(8.5, 22.2), (55.5, 22.2)], 0.5), 0xffffff, 0.5),
            flat(glyph(name), dark(0.42), 0.62),
        ],
    }
}

/// Una imagen de `n` puntos de lado, sin premultiplicar.
pub fn draw(name: &str, c: u32, n: usize) -> Vec<u32> {
    let k = n as f32 / 64.0;
    let all = layers(name, c);
    (0..n * n).map(|i| {
        let (x, y) = (((i % n) as f32 + 0.5) / k, ((i / n) as f32 + 0.5) / k);
        let (mut rgb, mut a) = ([0.0f32; 3], 0.0f32);
        for l in &all {
            let d = l.shapes.iter().map(|s| match s {
                Shape::Area(p, r) => area(x, y, p) - r,
                // En pequeño, un trazo de menos de un punto se perdería.
                Shape::Line(x1, y1, x2, y2, t) => away(x, y, (*x1, *y1, *x2, *y2)) - t.max(0.45 / k),
            }).fold(f32::MAX, f32::min);
            let cover = if l.soft > 0.0 { (0.5 - d / (2.0 * l.soft)).clamp(0.0, 1.0).powi(2) } else { (0.5 - d * k).clamp(0.0, 1.0) } * l.alpha;
            if cover > 0.0 {
                let tone = mix(l.top, l.low, ((y - 10.0) / 44.0).clamp(0.0, 1.0));
                for (v, s) in rgb.iter_mut().zip([16, 8, 0]) {
                    *v = *v * (1.0 - cover) + (tone >> s & 255) as f32 * cover;
                }
                a += cover * (1.0 - a);
            }
        }
        if a < 0.004 { 0 } else { ((a * 255.0) as u32) << 24 | rgb.iter().fold(0, |v, c| v << 8 | ((c / a) as u32).min(255)) }
    }).collect()
}

pub fn file(name: &str, c: u32) -> Vec<u8> {
    pack(&SIZES, None, |n| draw(name, c, n))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn they_are_real_icon_files() {
        for name in NAMES {
            let b = file(name, 0x3b9cf5);
            let last = 6 + 16 * (SIZES.len() - 1);
            let at = |i: usize| u32::from_le_bytes(b[i..i + 4].try_into().unwrap()) as usize;
            // El tamaño 256 se escribe como 0.
            assert_eq!((b[2], b[last], at(last + 8) + at(last + 12)), (1, 0, b.len()), "{name}");
            for n in SIZES {
                let px = draw(name, 0x3b9cf5, n);
                assert!(px[0] >> 24 == 0 && px[n * n / 2 + n / 2] >> 24 > 200, "{name} {n}");
            }
        }
    }
}
