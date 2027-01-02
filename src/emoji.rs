//! Los emojis del panel: cuáles hay, cómo se llaman en los dos idiomas y cuáles se usaron hace poco. Sin Win32:
//! se prueba en cualquier sistema.
//!
//! No están las banderas de los países: la letra de Windows no las trae y saldrían dos letras.
//! ponytail: tampoco los tonos de piel; harían falta otro menú y cinco dibujos por cada mano.

use crate::query::fold;

const ALL: &str = include_str!("emoji.txt");
/// Cuántos recientes se guardan.
pub const RECENT: usize = 36;

pub struct Group {
    /// El que la representa.
    pub face: &'static str,
    pub name: [&'static str; 2],
    /// Cada uno, y sus palabras en español y en inglés.
    pub all: Vec<(&'static str, [&'static str; 2])>,
}

pub fn groups() -> Vec<Group> {
    let mut out: Vec<Group> = vec![];
    for l in ALL.lines() {
        // El numeral también es un emoji: el título lleva un espacio detrás.
        let title = l.strip_prefix("# ");
        let Some((face, words)) = title.unwrap_or(l).split_once(' ') else { continue };
        let Some((es, en)) = words.split_once('|') else { continue };
        if title.is_some() {
            out.push(Group { face, name: [es, en], all: vec![] });
        } else if let Some(g) = out.last_mut() {
            g.all.push((face, [es, en]));
        }
    }
    out
}

/// Los que tienen una palabra que empiece por cada una de las escritas, en cualquiera de los dos idiomas. Primero
/// los que la tienen entera y de primera.
pub fn search(groups: &[Group], text: &str) -> Vec<&'static str> {
    let text = fold(text);
    let asked: Vec<&str> = text.split_whitespace().collect();
    let mut out: Vec<(usize, &str)> = vec![];
    if asked.is_empty() {
        return vec![];
    }
    for (e, names) in groups.iter().flat_map(|g| &g.all) {
        let best = names.iter().filter_map(|n| {
            let n = fold(n);
            let words: Vec<&str> = n.split_whitespace().collect();
            asked.iter().map(|a| words.iter().enumerate().filter(|(_, w)| w.starts_with(a)).map(|(i, w)| 2 * i + (w != a) as usize).min()).sum::<Option<usize>>()
        }).min();
        if let Some(p) = best && !out.iter().any(|o| o.1 == *e) {
            out.push((p, e));
        }
    }
    out.sort_by_key(|o| o.0);
    out.into_iter().map(|o| o.1).collect()
}

/// Cómo se llama ese, para leerlo abajo.
pub fn name(groups: &[Group], e: &str, en: bool) -> &'static str {
    groups.iter().flat_map(|g| &g.all).find(|x| x.0 == e).map_or("", |x| x.1[en as usize])
}

/// El usado pasa al frente de los recientes.
pub fn used(list: &mut Vec<&'static str>, e: &'static str) {
    list.retain(|o| *o != e);
    list.insert(0, e);
    list.truncate(RECENT);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_line_counts_and_can_be_found() {
        let g = groups();
        assert_eq!(g.len(), 8);
        // Cada línea es un título o un emoji, sin repetir y con nombre en los dos idiomas.
        let all: Vec<_> = g.iter().flat_map(|g| &g.all).collect();
        assert_eq!(all.len() + g.len(), ALL.lines().count());
        for (i, (e, names)) in all.iter().enumerate() {
            assert!(!e.is_ascii() && names.iter().all(|n| !n.trim().is_empty()), "{e}");
            assert!(!all[..i].iter().any(|o| o.0 == *e), "repetido: {e}");
        }
        assert_eq!(search(&g, "corazón roto"), ["💔"]);
        assert_eq!(search(&g, "pizza"), ["🍕"]);
        assert_eq!(search(&g, "fuego")[0], "🔥");
        assert!(search(&g, "  ").is_empty() && search(&g, "zzzz").is_empty());
        assert_eq!(name(&g, "🚀", true), "rocket launch");
        let mut r: Vec<_> = all.iter().take(40).map(|e| e.0).collect();
        used(&mut r, "😅");
        assert_eq!((r.len(), r[0], r[1]), (RECENT, "😅", "😀"));
    }
}
