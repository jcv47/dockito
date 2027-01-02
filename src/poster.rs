//! La letra de la canción como cartel: dónde va cada palabra, de qué tamaño y cómo entra, según el estilo y el segundo.
//! Sin Win32. Las medidas son partes del alto de la pantalla, con el cero en el centro y la `y` hacia abajo.

/// Los estilos, como se guardan en la configuración. El último no es uno: va pasando por todos.
pub const LOOKS: [&str; 5] = ["cartel", "tunel", "palabra", "renglon", "variado"];

/// Una palabra ya medida: cuánto mide de ancho por cada uno de alto, cuándo suena, y dónde termina cada letra (0 a 1).
#[derive(Clone, Debug)]
pub struct Said {
    pub wide: f32,
    pub from: f32,
    pub to: f32,
    pub cuts: Vec<f32>,
}

/// Un pedazo de palabra en la pantalla.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Quad {
    /// Cuál de las recibidas, y qué parte de ella, de izquierda a derecha.
    pub word: usize,
    pub part: (f32, f32),
    pub at: (f32, f32),
    /// Ancho y alto.
    pub size: (f32, f32),
    pub turn: f32,
    /// Cuánto se aleja por arriba, como el texto que se va hacia el fondo.
    pub far: f32,
    pub a: f32,
    /// Desenfoque, en copias a la mitad.
    pub soft: f32,
    /// 0, el color de la letra; 1, el que resalta.
    pub ink: usize,
    /// Lo gruesa que se ve, como si fuera un bloque.
    pub deep: f32,
}

impl Quad {
    fn new(word: usize, at: (f32, f32), size: (f32, f32)) -> Self {
        Self { word, part: (0.0, 1.0), at, size, turn: 0.0, far: 0.0, a: 1.0, soft: 0.0, ink: 0, deep: 0.0 }
    }
}

/// Qué estilo toca en ese monitor y ese verso. `looks`: uno por monitor, separados por comas; si faltan, el último.
pub fn look(looks: &str, screen: usize, verse: usize) -> usize {
    let list: Vec<usize> = looks.split(',').filter_map(|l| LOOKS.iter().position(|k| *k == l.trim())).collect();
    match list.get(screen).or(list.last()).copied() {
        Some(i) if i < 4 => i,
        // Cada cuatro versos, otro; y nunca el mismo en dos monitores vecinos.
        _ => (verse / 4 + screen) % 4,
    }
}

/// Lo que se ve del verso `now` (las palabras en `words`) en el segundo `t`. `last`: desde cuándo está el siguiente, si
/// ya llegó y este se va. En `tunel` las palabras son las de toda la canción alrededor de ahora.
pub fn lay(look: usize, words: &[Said], ar: f32, t: f32, gone: Option<f32>) -> Vec<Quad> {
    let mut out = match look {
        0 => stacked(words, ar, t),
        1 => tunnel(words, ar, t),
        2 => alone(words, ar, t),
        _ => line(words, ar, t),
    };
    if let Some(g) = gone {
        // Se va en un momento, un poco más grande y hacia arriba.
        let k = (g / 0.28).clamp(0.0, 1.0);
        out.iter_mut().for_each(|q| {
            (q.a, q.soft) = (q.a * (1.0 - k), q.soft + 3.0 * k);
            (q.at.0, q.at.1) = (q.at.0 * (1.0 + 0.06 * k), q.at.1 * (1.0 + 0.06 * k) - 0.05 * k);
        });
    }
    out.retain(|q| q.a > 0.004);
    out
}

fn out(x: f32) -> f32 {
    1.0 - (1.0 - x.clamp(0.0, 1.0)).powi(3)
}

/// Llega pasándose un poco, y vuelve.
fn spring(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0) - 1.0;
    1.0 + 2.4 * x * x * x + 1.4 * x * x
}

/// Un número fijo entre -1 y 1 para cada cosa.
fn dice(i: usize) -> f32 {
    ((i as f32 * 12.9898).sin() * 43758.547).fract()
}

/// Reparte en `n` renglones lo más parejos que se pueda, sin cambiar el orden: dónde empieza cada uno.
fn rows(wide: &[f32], n: usize) -> Vec<std::ops::Range<usize>> {
    let all: f32 = wide.iter().sum();
    let (mut out, mut start, mut sum) = (vec![], 0, 0.0);
    for (i, w) in wide.iter().enumerate() {
        let left = n - out.len();
        // Cambia de renglón cuando pasarse es peor que quedarse corto.
        let goal = all * (out.len() + 1) as f32 / n as f32;
        if left > 1 && i > start && sum + w / 2.0 > goal {
            out.push(start..i);
            start = i;
        }
        sum += w;
    }
    out.push(start..wide.len());
    out
}

/// Renglones apilados, cada uno tan ancho como el cartel: las palabras cortas quedan enormes.
fn stacked(words: &[Said], ar: f32, t: f32) -> Vec<Quad> {
    if words.is_empty() {
        return vec![];
    }
    let wide: Vec<f32> = words.iter().map(|w| w.wide).collect();
    let (room, tall) = ((ar * 0.82).min(1.55), 0.84);
    let plan = |n: usize| {
        let rows = rows(&wide, n);
        let h: Vec<f32> = rows.iter().map(|r| (room / wide[r.clone()].iter().sum::<f32>()).min(0.40)).collect();
        let k = (tall / h.iter().sum::<f32>()).min(1.0);
        let area: f32 = rows.iter().zip(&h).map(|(r, h)| (h * k).powi(2) * wide[r.clone()].iter().sum::<f32>()).sum();
        (area, rows, h.iter().map(|h| h * k).collect::<Vec<_>>())
    };
    let (_, rows, h) = (1..=words.len().min(5)).map(plan).max_by(|a, b| a.0.total_cmp(&b.0)).unwrap();
    let mut y = -h.iter().sum::<f32>() / 2.0;
    let mut out = vec![];
    let sway = 0.012 * (t * 0.7).sin();
    for (n, (r, h)) in rows.iter().zip(&h).enumerate() {
        let mut x = -wide[r.clone()].iter().sum::<f32>() * h / 2.0;
        for i in r.clone() {
            let w = wide[i] * h;
            let u = (t - words[i].from) / 0.24;
            if u > 0.0 {
                let k = 1.0 + 0.55 * (1.0 - spring(u));
                let mut q = Quad::new(i, (x + w / 2.0, y + h / 2.0), (w * k, h * k));
                (q.a, q.soft, q.ink, q.deep) = (self::out(u * 1.8), 2.0 * (1.0 - u).max(0.0), (n + 1) % 2, 0.02);
                out.push(q);
            }
            x += w;
        }
        y += h;
    }
    // Todo el cartel, un poco inclinado.
    let (s, c) = (-0.07f32 + sway).sin_cos();
    out.iter_mut().for_each(|q| (q.at, q.turn) = ((q.at.0 * c - q.at.1 * s, q.at.0 * s + q.at.1 * c), q.turn - 0.07 + sway));
    out
}


/// La palabra de ahora, enorme abajo; las de antes se van encogiendo hacia el fondo.
fn tunnel(words: &[Said], ar: f32, t: f32) -> Vec<Quad> {
    let Some(now) = words.partition_point(|w| w.from <= t).checked_sub(1) else { return vec![] };
    let e = spring((t - words[now].from) / 0.34);
    // Con todo callado un buen rato, también se va la última.
    let idle = ((t - words[now].to - 2.5) / 1.5).clamp(0.0, 1.0);
    let mut out = vec![];
    // Desde la de ahora hacia atrás: cada una se apoya en la que le sigue, y la nueva les va abriendo sitio.
    let mut floor = 0.47;
    for i in (now.saturating_sub(7)..=now).rev() {
        let age = (now - i) as f32 + e - 1.0;
        let k = 0.66f32.powf(age);
        // Más angosta que como viene, para que quepan altas.
        let wide = words[i].wide * 0.8;
        let h = (0.50f32).min(ar * 0.92 / wide) * k;
        let depth = 1.0 - 0.60f32.powf(age);
        let u = if i == now { (t - words[i].from) / 0.18 } else { 1.0 };
        let mut q = Quad::new(i, (-0.12 * depth + 0.05 * dice(i) * k, floor - h / 2.0), (wide * h, h));
        q.a = self::out(u) * (1.0 - (age - 4.0).max(0.0) / 3.0).clamp(0.0, 1.0) * (1.0 - 0.09 * age.max(0.0)) * (1.0 - idle);
        (q.far, q.soft, q.ink) = (0.10, 2.5 * (1.0 - u).clamp(0.0, 1.0), (i == now) as usize);
        floor -= h * 0.80 * if i == now { e.min(1.0) } else { 1.0 };
        out.push(q);
    }
    out
}

/// Una sola palabra. Las letras caen una por una, y si se queda sonando se van soltando.
fn alone(words: &[Said], ar: f32, t: f32) -> Vec<Quad> {
    let Some(i) = words.partition_point(|w| w.from <= t).checked_sub(1) else { return vec![] };
    let w = &words[i];
    let h = (0.46f32).min(ar * 0.84 / w.wide);
    let loose = out((t - w.to - 0.5) / 3.0);
    let fade = 1.0 - ((t - w.to - 2.5) / 1.5).clamp(0.0, 1.0);
    let whole = w.wide * h;
    let mut left = 0.0;
    w.cuts.iter().enumerate().map(|(n, &right)| {
        let u = (t - w.from - n as f32 * 0.028) / 0.26;
        let e = spring(u);
        let d = (dice(i * 31 + n), dice(i * 17 + n * 7 + 3));
        let mid = ((left + right) / 2.0 - 0.5) * whole;
        let mut q = Quad::new(i, (mid * (1.0 + 0.25 * loose) + 0.05 * d.0 * loose, 0.22 * d.1 * loose - 0.16 * (1.0 - e)), ((right - left) * whole, h));
        (q.part, q.turn, q.a) = ((left, right), 0.35 * d.0 * (1.0 - e) + 0.4 * d.1 * loose, out(u * 1.6) * fade);
        left = right;
        q
    }).collect()
}

/// El verso entero en el centro: lo cantado se enciende palabra por palabra.
fn line(words: &[Said], ar: f32, t: f32) -> Vec<Quad> {
    let Some(first) = words.first() else { return vec![] };
    let wide: Vec<f32> = words.iter().map(|w| w.wide).collect();
    let room = ar * 0.86;
    let fit = |n: usize| {
        let rows = rows(&wide, n);
        let most = rows.iter().map(|r| wide[r.clone()].iter().sum::<f32>()).fold(0.01, f32::max);
        ((room / most).min(0.2).min(0.62 / n as f32), rows)
    };
    let (h, rows) = (1..=words.len().min(4)).rev().map(fit).max_by(|a, b| a.0.total_cmp(&b.0)).unwrap();
    let now = words.partition_point(|w| w.from <= t).saturating_sub(1);
    let u = out((t - first.from) / 0.4);
    let mut out = vec![];
    for (n, r) in rows.iter().enumerate() {
        let mut x = -wide[r.clone()].iter().sum::<f32>() * h / 2.0;
        let y = (n as f32 - (rows.len() - 1) as f32 / 2.0) * h + 0.05 * (1.0 - u);
        for i in r.clone() {
            let w = wide[i] * h;
            let sung = self::out((t - words[i].from) / 0.2);
            let k = 1.0 + if i == now && t < words[i].to { 0.06 * sung } else { 0.0 };
            let mut q = Quad::new(i, (x + w / 2.0, y - 0.008 * sung), (w * k, h * k));
            (q.a, q.ink) = (u * (0.26 + 0.74 * sung), (i == now && t < words[i].to) as usize);
            out.push(q);
            x += w;
        }
    }
    out
}

/// Los colores de un cartel: cuatro para el fondo, y los dos de la letra.
pub type Inks = ([u32; 4], [u32; 2]);

fn parts(c: u32) -> [f32; 3] {
    [16, 8, 0].map(|s| (c >> s & 255) as f32 / 255.0)
}

fn pack(c: [f32; 3]) -> u32 {
    c.iter().fold(0, |v, x| v << 8 | (x.clamp(0.0, 1.0) * 255.0).round() as u32)
}

/// La luz que da un color, como la mide la norma de contraste.
fn light(c: u32) -> f32 {
    let p = parts(c).map(|x| if x <= 0.03928 { x / 12.92 } else { ((x + 0.055) / 1.055).powf(2.4) });
    0.2126 * p[0] + 0.7152 * p[1] + 0.0722 * p[2]
}

#[cfg(test)]
fn contrast(a: u32, b: u32) -> f32 {
    let (a, b) = (light(a), light(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// Del color de la carátula hacia el negro o el blanco, lo justo para que dé esa luz.
fn toward(c: u32, want: f32) -> u32 {
    let (to, p) = (if light(c) > want { 0.0 } else { 1.0 }, parts(c));
    let at = |k: f32| pack(p.map(|x| x + (to - x) * k));
    let (mut a, mut b) = (0.0, 1.0);
    for _ in 0..12 {
        let m = (a + b) / 2.0;
        if (light(at(m)) > want) == (to == 0.0) { a = m } else { b = m }
    }
    at(b)
}

/// Saca los colores de la carátula (`cover`, ya muy desenfocada) y los deja de modo que la letra se lea siempre.
/// `bright`: fondo claro y letra oscura, que es como va la de una sola palabra.
pub fn inks(cover: &[u32], tint: u32, bright: bool) -> Inks {
    let vivid = |c: u32| { let p = parts(c); p.iter().cloned().fold(0.0, f32::max) - p.iter().cloned().fold(1.0, f32::min) };
    let mut pick: Vec<u32> = vec![];
    for _ in 0..4 {
        // El más vivo de los que se distinguen de los que ya están.
        let far = |c: u32| pick.iter().map(|o| parts(c).iter().zip(parts(*o)).map(|(a, b)| (a - b).abs()).sum::<f32>()).fold(0.9, f32::min);
        let best = cover.iter().map(|c| c & 0xffffff).max_by(|a, b| (vivid(*a) * 0.6 + far(*a)).total_cmp(&(vivid(*b) * 0.6 + far(*b)))).unwrap_or(0x3a2a6b);
        pick.push(best);
    }
    let want: [f32; 4] = if bright { [0.62, 0.55, 0.72, 0.50] } else { [0.030, 0.075, 0.10, 0.055] };
    let back = std::array::from_fn(|i| toward(pick[i], want[i]));
    let ink = if bright { toward(tint, 0.012) } else { toward(tint, 0.86) };
    let pop = if bright { toward(pick[0], 0.045) } else { toward(tint, 0.52) };
    (back, [ink, pop])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said(wide: &[f32]) -> Vec<Said> {
        wide.iter().enumerate().map(|(i, &w)| Said { wide: w, from: 10.0 + i as f32 * 0.4, to: 10.4 + i as f32 * 0.4, cuts: vec![0.25, 0.5, 0.75, 1.0] }).collect()
    }

    #[test]
    fn nothing_leaves_the_screen() {
        let lists: [&[f32]; 6] = [&[2.0], &[9.0], &[1.0; 14], &[3.0, 1.0, 5.0, 2.0], &[12.0, 1.0], &[0.5, 0.5]];
        for (list, ar) in lists.iter().flat_map(|l| [(l, 1.78), (l, 0.56), (l, 3.55)]) {
            let w = said(list);
            let end = w.last().unwrap().to;
            for look in 0..4 {
                // Ya quietas, al final del verso.
                // En el túnel, las de antes sí se van por arriba.
                for q in lay(look, &w, ar, end + 0.3, None).into_iter().filter(|q| look != 1 || q.word + 1 == list.len()) {
                    let (x, y) = (q.at.0.abs() + q.size.0 / 2.0, q.at.1.abs() + q.size.1 / 2.0);
                    assert!(x < ar / 2.0 * 1.04 && y < 0.58, "{} {list:?} {ar}: {q:?}", LOOKS[look]);
                }
            }
        }
    }

    #[test]
    fn words_wait_their_turn() {
        let w = said(&[2.0, 3.0, 1.5]);
        for look in 0..3 {
            assert!(lay(look, &w, 1.78, 9.9, None).is_empty(), "{}", LOOKS[look]);
            assert!(lay(look, &w, 1.78, 10.3, None).iter().all(|q| q.word == 0));
            assert!(lay(look, &w, 1.78, 11.1, None).iter().any(|q| q.word == 2));
        }
        // En el renglón se ven todas desde el principio, y la que suena resalta.
        let l = lay(3, &w, 1.78, 10.6, None);
        assert_eq!((l.len(), l[1].ink, l[0].ink), (3, 1, 0));
        assert!(l[2].a < 0.5 && l[0].a > 0.9);
        // Con el siguiente ya puesto, el de antes desaparece.
        assert!((0..4).all(|k| lay(k, &w, 1.78, 11.5, Some(0.3)).is_empty()));
        assert!((0..4).all(|k| lay(k, &[], 1.78, 1.0, None).is_empty()));
    }

    #[test]
    fn even_rows() {
        assert_eq!(rows(&[1.0; 6], 3), [0..2, 2..4, 4..6]);
        assert_eq!(rows(&[5.0, 1.0, 1.0], 2), [0..1, 1..3]);
        assert_eq!(rows(&[1.0], 1), [0..1]);
    }

    #[test]
    fn each_screen_its_look() {
        assert_eq!([0, 1, 2].map(|s| look("cartel,renglon", s, 0)), [0, 3, 3]);
        assert_eq!([0, 4, 8, 16].map(|v| look("variado", 0, v)), [0, 1, 2, 0]);
        assert!((0..40).all(|v| look("variado", 0, v) != look("variado", 1, v)));
        assert_eq!(look("", 1, 0), 1);
    }

    #[test]
    fn always_readable() {
        let covers: [[u32; 4]; 6] = [[0; 4], [0xffffff; 4], [0xff0000, 0x00ff00, 0x0000ff, 0xffff00], [0x7f7f7f; 4], [0xffe0c0, 0x402010, 0xf08020, 0x101010], [0x0000ff; 4]];
        for (c, bright) in covers.iter().flat_map(|c| [(c, true), (c, false)]) {
            for tint in [0xffffff, 0xf5f5f7, 0x000000, 0xff2020, 0x46ff80] {
                let (back, ink) = inks(c, tint, bright);
                for b in back {
                    assert!(contrast(b, ink[0]) > 4.5 && contrast(b, ink[1]) > 3.0, "{c:x?} {bright} {tint:x}: {b:06x} {ink:x?}");
                }
            }
        }
    }
}
