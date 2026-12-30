//! Separa lo que está delante en una foto de su fondo, sin internet ni modelos: compara los
//! colores de cada parte y respeta los bordes. Donde se equivoque, un toque lo corrige.

use std::{cmp::Reverse, collections::BinaryHeap};

/// Colores parecidos comparten casilla.
const BINS: usize = 16;
const PASSES: usize = 8;

/// Un toque sobre la foto, de 0 a 1: `true`, va delante; `false`, va detrás.
pub type Touch = (f32, f32, bool);

fn rgb(p: u32) -> [f32; 3] {
    [16, 8, 0].map(|s| (p >> s & 255) as f32)
}

fn apart(a: u32, b: u32) -> f32 {
    let (a, b) = (rgb(a), rgb(b));
    (0..3).map(|i| (a[i] - b[i]).powi(2)).sum()
}

/// Los colores de un lado, repartidos en casillas; cada color cuenta también en las vecinas.
fn palette(px: &[u32], weight: impl Fn(usize) -> f32) -> Vec<f32> {
    let mut h = vec![0.0f32; BINS * BINS * BINS];
    let mut all = 0.0;
    for (i, p) in px.iter().enumerate() {
        let k = weight(i);
        let c = rgb(*p).map(|v| v / 256.0 * BINS as f32 - 0.5);
        for n in 0..8 {
            let (mut at, mut part) = (0, k);
            for (j, v) in c.iter().enumerate() {
                let (low, up) = (v.floor(), n >> j & 1);
                part *= if up == 1 { v - low } else { 1.0 - (v - low) };
                at = at * BINS + (low as i32 + up).clamp(0, BINS as i32 - 1) as usize;
            }
            h[at] += part;
        }
        all += k;
    }
    h.iter_mut().for_each(|v| *v = (*v + 0.02) / (all + 1.0));
    h
}

fn chance(h: &[f32], p: u32) -> f32 {
    let at = rgb(p).iter().fold(0, |at, v| at * BINS + (v / 256.0 * BINS as f32) as usize);
    h[at]
}

/// Cuánto cuesta llegar a cada punto desde uno sin cruzar cambios de color.
fn reach(px: &[u32], w: usize, h: usize, from: usize) -> Vec<f32> {
    let mut far = vec![u32::MAX; w * h];
    let mut next = BinaryHeap::from([(Reverse(0), from)]);
    far[from] = 0;
    while let Some((Reverse(d), i)) = next.pop() {
        if d > far[i] {
            continue;
        }
        let (x, y) = (i % w, i / w);
        for j in [(x > 0).then(|| i - 1), (x + 1 < w).then_some(i + 1), (y > 0).then(|| i - w), (y + 1 < h).then_some(i + w)].into_iter().flatten() {
            // Ni un escalón ni alejarse poco a poco del color tocado sale gratis.
            let step = d + 4 + (apart(px[i], px[j]).sqrt() * 10.0) as u32 + (apart(px[from], px[j]).sqrt() * 1.5) as u32;
            if step < far[j] {
                far[j] = step;
                next.push((Reverse(step), j));
            }
        }
    }
    far.iter().map(|d| *d as f32 / 1000.0).collect()
}

/// Cuánto está delante cada punto, de 0 a 255.
pub fn cut(px: &[u32], w: usize, h: usize, touches: &[Touch]) -> Vec<u8> {
    if w < 3 || h < 3 || px.len() != w * h {
        return vec![0; px.len()];
    }
    // Lo que está delante suele ocupar el centro y la parte de abajo; el cielo, la de arriba.
    let place = |i: usize| {
        let (u, v) = ((i % w) as f32 / w as f32 * 2.0 - 1.0, (i / w) as f32 / h as f32);
        v - 0.95 + 0.65 * (-(u / 0.55).powi(2)).exp()
    };
    let mut hints = vec![0.0f32; w * h];
    for &(x, y, front) in touches {
        let at = ((y * h as f32) as usize).min(h - 1) * w + ((x * w as f32) as usize).min(w - 1);
        for (k, d) in hints.iter_mut().zip(reach(px, w, h, at)) {
            let force = 14.0 * (-d / 1.6).exp();
            // El último toque manda sobre los anteriores.
            *k = if front { k.max(-14.0 + force) + force } else { k.min(14.0 - force) - force }.clamp(-14.0, 14.0);
        }
    }
    // Arriba casi siempre hay fondo.
    let edge = |i: usize| if i / w * 10 < h && hints[i] < 1.0 { -4.0 } else { 0.0 };
    // Los vecinos parecidos van juntos.
    let steps = [(1, 0), (0, 1), (1, 1), (-1i32, 1)];
    let pair = |i: usize, (dx, dy): (i32, i32)| {
        let (x, y) = ((i % w) as i32 + dx, i / w + dy as usize);
        ((0..w as i32).contains(&x) && y < h).then(|| y * w + x as usize)
    };
    let (mut sum, mut n) = (0.0, 0.0);
    for (i, p) in px.iter().enumerate() {
        for j in steps.iter().filter_map(|s| pair(i, *s)) {
            (sum, n) = (sum + apart(*p, px[j]), n + 1.0);
        }
    }
    let beta = n / (2.0 * sum).max(1.0);
    let ties: Vec<[f32; 4]> = (0..w * h).map(|i| steps.map(|s| pair(i, s).map_or(0.0, |j| 5.0 * (-beta * apart(px[i], px[j])).exp()))).collect();

    let mut front: Vec<bool> = (0..w * h).map(|i| place(i) * 4.0 + edge(i) + hints[i] > 0.0).collect();
    for _ in 0..PASSES {
        let seen = |i: usize, side: bool| if front[i] == side { 1.0 + hints[i].abs() * f32::from(u8::from((hints[i] > 0.0) == side)) } else { 0.0 };
        let (a, b) = (palette(px, |i| seen(i, true)), palette(px, |i| seen(i, false)));
        let pull: Vec<f32> = (0..w * h).map(|i| (chance(&a, px[i]) / chance(&b, px[i])).ln().clamp(-6.0, 6.0) + edge(i) + 4.0 * hints[i]).collect();
        let new = split(&pull, &ties, w, h);
        if new == front {
            break;
        }
        front = new;
    }
    islands(&mut front, w, h, &hints);
    front.iter().map(|v| if *v { 255 } else { 0 }).collect()
}

/// Cuánto tapa lo de delante un punto a tamaño real: manda lo recortado cerca con su mismo color.
pub fn refine(px: &[u32], mask: &[u8], (w, h): (usize, usize), (x, y): (f32, f32), color: u32) -> f32 {
    let (cx, cy) = ((x * w as f32 - 0.5).round() as i32, (y * h as f32 - 0.5).round() as i32);
    let (mut sum, mut all) = (0.0, 1e-6);
    for dy in -2..=2 {
        for dx in -2..=2 {
            let (i, j) = ((cx + dx).clamp(0, w as i32 - 1) as usize, (cy + dy).clamp(0, h as i32 - 1) as usize);
            let k = (-apart(px[j * w + i], color) / 900.0 - (dx * dx + dy * dy) as f32 / 4.0).exp() + 1e-5;
            (sum, all) = (sum + k * mask[j * w + i] as f32 / 255.0, all + k);
        }
    }
    ((sum / all - 0.3) / 0.4).clamp(0.0, 1.0)
}

/// El corte más barato entre lo de delante y lo de detrás (flujo máximo, Dinic). `pull`: hacia
/// dónde tira cada punto; `ties`: cuánto cuesta separarlo de cada vecino.
fn split(pull: &[f32], ties: &[[f32; 4]], w: usize, h: usize) -> Vec<bool> {
    let n = w * h;
    let near = [1, w as isize, w as isize + 1, w as isize - 1, -1, -(w as isize), -(w as isize) - 1, 1 - w as isize];
    let to = |i: usize, k: usize| (i as isize + near[k]) as usize;
    // Lo que aún cabe hacia cada vecino, y lo que sobra o falta en cada punto. En enteros: sin restos.
    let fix = |v: f32| (v * 1000.0) as i32;
    let mut room = vec![[0i32; 8]; n];
    for i in 0..n {
        for k in 0..4 {
            let v = fix(ties[i][k]);
            if v > 0 {
                room[i][k] = v;
                room[to(i, k)][k + 4] = v;
            }
        }
    }
    let mut left: Vec<i32> = pull.iter().map(|v| fix(*v)).collect();
    loop {
        // A cuántos pasos está cada punto de donde sobra.
        let mut level = vec![u32::MAX; n];
        let mut line: Vec<usize> = (0..n).filter(|i| left[*i] > 0).collect();
        line.iter().for_each(|i| level[*i] = 0);
        let (mut at, mut found) = (0, false);
        while let Some(&i) = line.get(at) {
            at += 1;
            found |= left[i] < 0;
            for k in 0..8 {
                if room[i][k] > 0 && level[to(i, k)] == u32::MAX {
                    level[to(i, k)] = level[i] + 1;
                    line.push(to(i, k));
                }
            }
        }
        if !found {
            return level.iter().map(|l| *l != u32::MAX).collect();
        }
        let mut tried = vec![0u8; n];
        for start in 0..n {
            while left[start] > 0 && level[start] == 0 {
                // Un camino hasta donde falta.
                let (mut path, mut i) = (vec![], start);
                while left[i] >= 0 {
                    match (tried[i] as usize..8).find(|k| room[i][*k] > 0 && level[to(i, *k)] == level[i] + 1) {
                        Some(k) => {
                            tried[i] = k as u8;
                            path.push((i, k));
                            i = to(i, k);
                        }
                        None => {
                            tried[i] = 8;
                            let Some((back, _)) = path.pop() else { break };
                            tried[back] += 1;
                            i = back;
                        }
                    }
                }
                if left[i] >= 0 {
                    break;
                }
                let much = path.iter().map(|&(i, k)| room[i][k]).min().unwrap_or(0).min(left[start]).min(-left[i]);
                for &(i, k) in &path {
                    room[i][k] -= much;
                    room[to(i, k)][(k + 4) % 8] += much;
                }
                left[start] -= much;
                left[i] += much;
            }
        }
    }
}

/// Quita las manchas sueltas y tapa los agujeros pequeños.
fn islands(front: &mut [bool], w: usize, h: usize, hints: &[f32]) {
    let mut seen = vec![false; w * h];
    for start in 0..w * h {
        if seen[start] {
            continue;
        }
        let on = front[start];
        let (mut spot, mut k) = (vec![start], 0);
        seen[start] = true;
        while let Some(&i) = spot.get(k) {
            k += 1;
            let (x, y) = (i % w, i / w);
            for j in [(x > 0).then(|| i - 1), (x + 1 < w).then_some(i + 1), (y > 0).then(|| i - w), (y + 1 < h).then_some(i + w)].into_iter().flatten() {
                if !seen[j] && front[j] == on {
                    seen[j] = true;
                    spot.push(j);
                }
            }
        }
        // Salvo que alguien lo haya pedido así.
        if spot.len() < w * h / 120 && !spot.iter().any(|i| (hints[*i] > 6.0) == on && hints[*i].abs() > 6.0) {
            spot.iter().for_each(|i| front[*i] = !on);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_figure_comes_out_of_its_background() {
        let (w, h) = (96, 54);
        // Una montaña verde con ruido delante de un cielo azul.
        let px: Vec<u32> = (0..w * h).map(|i| {
            let (x, y) = ((i % w) as i32, (i / w) as i32);
            let noise = ((i * 7919) % 13) as u32;
            if y > 18 + (x - 48).abs() / 2 { 0x206030 + noise * 0x010101 } else { 0x70a0e0 + noise * 0x010101 }
        }).collect();
        let m = cut(&px, w, h, &[]);
        assert!(m[40 * w + 48] > 200 && m[5 * w + 10] < 50);
        // Un toque la manda atrás.
        let m = cut(&px, w, h, &[(0.5, 0.8, false)]);
        assert!(m[40 * w + 48] < 50);
        assert_eq!(cut(&[], 0, 0, &[]).len(), 0);
    }
}
