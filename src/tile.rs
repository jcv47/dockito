//! Dónde va una ventana al acomodarla: mitades, cuartos y demás, como en el Mac. Sin Win32: se prueba en cualquier sistema.

/// Izquierda, arriba, ancho y alto, de 0 a 1.
pub type Part = (f32, f32, f32, f32);

const LEFT: Part = (0.0, 0.0, 0.5, 1.0);
const RIGHT: Part = (0.5, 0.0, 0.5, 1.0);
const QUARTERS: [Part; 4] = [(0.0, 0.0, 0.5, 0.5), (0.5, 0.0, 0.5, 0.5), (0.0, 0.5, 0.5, 0.5), (0.5, 0.5, 0.5, 0.5)];

/// Lo que se puede elegir: qué parte le toca a la ventana de delante y a las que le siguen. Vacío = como estaba.
pub const PLACES: [&[Part]; 12] = [
    &[LEFT], &[RIGHT], &[(0.0, 0.0, 1.0, 0.5)], &[(0.0, 0.5, 1.0, 0.5)], &[(0.0, 0.0, 1.0, 1.0)], &[],
    &[QUARTERS[0]], &[QUARTERS[1]], &[QUARTERS[2]], &[QUARTERS[3]], &[LEFT, RIGHT], &QUARTERS,
];
/// Cuántos hay por fila.
pub const COLS: usize = 6;

/// Esa parte de un espacio (izquierda, arriba, derecha, abajo), con `gap` píxeles de aire alrededor y entre ventanas.
pub fn spot((l, t, r, b): (i32, i32, i32, i32), p: Part, gap: i32) -> (i32, i32, i32, i32) {
    // Se reparte lo que queda sin el aire de un lado: así el de en medio no sale doble.
    let (w, h) = ((r - l - gap) as f32, (b - t - gap) as f32);
    let at = |from: i32, all: f32, k: f32| from + (all * k).round() as i32;
    (at(l, w, p.0) + gap, at(t, h, p.1) + gap, at(l, w, p.0 + p.2), at(t, h, p.1 + p.3))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn halves_and_quarters_fill_the_space() {
        let all = (1920, 28, 3841, 1001);
        for places in PLACES.iter().filter(|p| p.len() > 1) {
            let spots: Vec<_> = places.iter().map(|p| spot(all, *p, 0)).collect();
            let area: i64 = spots.iter().map(|s| (s.2 - s.0) as i64 * (s.3 - s.1) as i64).sum();
            // Ni un hueco ni nada encima de otra, aunque mida impar.
            assert_eq!(area, 1921 * 973);
        }
        // Con aire, el mismo a los lados que en medio.
        let (a, b) = (spot(all, LEFT, 8), spot(all, RIGHT, 8));
        assert_eq!((a.0 - all.0, b.0 - a.2, all.2 - b.2, a.1 - all.1, all.3 - a.3), (8, 8, 8, 8, 8));
        assert_eq!(PLACES.len() % COLS, 0);
    }
}
