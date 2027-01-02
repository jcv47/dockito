//! Letras sincronizadas para el notch. Vienen de LRCLIB (lrclib.net), que es gratis, no pide cuenta y solo
//! recibe el título y el artista. Aquí, sin Win32: leer su respuesta y saber qué verso suena en cada segundo.

/// Cada verso con el segundo en que empieza, en orden. Uno vacío es un silencio entre versos.
pub type Verses = Vec<(f32, String)>;

/// La búsqueda que se le hace: solo el título y el artista.
pub fn url(title: &str, artist: &str, encode: impl Fn(&str) -> String) -> String {
    format!("https://lrclib.net/api/search?track_name={}&artist_name={}", encode(title), encode(artist))
}

/// Las líneas `[mm:ss.xx] verso` de un LRC. Una línea con varias marcas se repite en cada una.
pub fn parse(lrc: &str) -> Verses {
    let mut all = vec![];
    for line in lrc.lines() {
        let (mut rest, mut marks) = (line.trim(), vec![]);
        while let Some((mark, after)) = rest.strip_prefix('[').and_then(|r| r.split_once(']')) {
            let Some((m, s)) = mark.split_once(':') else { break };
            let (Ok(m), Ok(s)) = (m.parse::<u32>(), s.parse::<f32>()) else { break };
            marks.push(m as f32 * 60.0 + s);
            rest = after;
        }
        all.extend(marks.into_iter().map(|t| (t, rest.trim().to_string())));
    }
    all.sort_by(|a, b| a.0.total_cmp(&b.0));
    all
}

/// El verso que suena en el segundo `at`. Nada antes del primero ni en un silencio.
pub fn at(verses: &Verses, at: f32) -> Option<&str> {
    let i = verses.partition_point(|v| v.0 <= at);
    verses.get(i.checked_sub(1)?).map(|v| v.1.as_str()).filter(|v| !v.is_empty())
}

/// Una palabra de un verso, y de cuándo a cuándo suena.
#[derive(Clone, Debug, PartialEq)]
pub struct Word {
    pub text: String,
    pub from: f32,
    pub to: f32,
}

/// Las palabras del verso `i`, repartidas en el tiempo que dura. LRCLIB solo dice cuándo empieza cada verso: dentro
/// de él es un cálculo, las largas tardan más. Si el siguiente está lejos no se estiran hasta allá: nadie canta tan lento.
pub fn words(verses: &Verses, i: usize) -> Vec<Word> {
    let Some((start, text)) = verses.get(i) else { return vec![] };
    let mut list: Vec<String> = vec![];
    for w in text.split_whitespace() {
        // El chino y el japonés van sin espacios: de a tres.
        let dense = w.chars().any(|c| ('\u{3040}'..='\u{9fff}').contains(&c));
        if dense && w.chars().count() > 4 {
            let all: Vec<char> = w.chars().collect();
            list.extend(all.chunks(3).map(|c| c.iter().collect()));
        } else {
            list.push(w.into());
        }
    }
    let long = |w: &String| 0.14 + 0.055 * w.chars().count() as f32;
    let all: f32 = list.iter().map(long).sum();
    let room = verses.get(i + 1).map_or(f32::MAX, |n| (n.0 - start) * 0.94);
    let k = room.min(all * 1.5) / all.max(0.01);
    let mut at = *start;
    list.into_iter().map(|w| {
        let from = at;
        at += long(&w) * k;
        Word { text: w, from, to: at }
    }).collect()
}

/// De lo que responde la búsqueda, la letra sincronizada cuya duración más se parece a `length`, con diez segundos
/// de margen: otra versión de la canción iría a destiempo.
pub fn pick(json: &str, length: f32) -> Option<Verses> {
    let (b, mut i) = (json.as_bytes(), 0);
    let (mut best, mut key): (Option<(f32, String)>, String) = (None, String::new());
    let (mut dur, mut lrc) = (None, None);
    while i < b.len() {
        match b[i] {
            b'"' => {
                let s = string(b, &mut i)?;
                while b.get(i).is_some_and(u8::is_ascii_whitespace) {
                    i += 1;
                }
                if b.get(i) == Some(&b':') {
                    key = s;
                } else if key == "syncedLyrics" {
                    lrc = Some(s);
                }
                continue;
            }
            b'0'..=b'9' if key == "duration" => {
                let end = b[i..].iter().position(|c| !(c.is_ascii_digit() || *c == b'.')).map_or(b.len(), |n| i + n);
                dur = std::str::from_utf8(&b[i..end]).ok().and_then(|n| n.parse::<f32>().ok());
                i = end;
                continue;
            }
            b'}' => {
                if let (Some(d), Some(l)) = (dur.take(), lrc.take()) {
                    let off = (d - length).abs();
                    if off <= 10.0 && best.as_ref().is_none_or(|b| off < b.0) {
                        best = Some((off, l));
                    }
                }
                key.clear();
            }
            b',' => key.clear(),
            _ => {}
        }
        i += 1;
    }
    Some(parse(&best?.1)).filter(|v| !v.is_empty())
}

/// Una cadena de JSON que empieza en `b[*i]`, ya sin escapes. Deja `i` justo después.
fn string(b: &[u8], i: &mut usize) -> Option<String> {
    let mut out: Vec<u16> = vec![];
    *i += 1;
    loop {
        let c = *b.get(*i)?;
        *i += 1;
        match c {
            b'"' => return String::from_utf16(&out).ok(),
            b'\\' => {
                let e = *b.get(*i)?;
                *i += 1;
                match e {
                    b'n' => out.push(10),
                    b't' => out.push(9),
                    b'r' => out.push(13),
                    b'b' => out.push(8),
                    b'f' => out.push(12),
                    b'u' => {
                        let hex = std::str::from_utf8(b.get(*i..*i + 4)?).ok()?;
                        out.push(u16::from_str_radix(hex, 16).ok()?);
                        *i += 4;
                    }
                    e => out.push(e as u16),
                }
            }
            c if c < 0x80 => out.push(c as u16),
            _ => {
                // Un carácter de varios bytes, entero.
                let n = match c { 0xf0.. => 4, 0xe0.. => 3, _ => 2 };
                let s = std::str::from_utf8(b.get(*i - 1..*i - 1 + n)?).ok()?;
                out.extend(s.encode_utf16());
                *i += n - 1;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verses_in_time() {
        let v = parse("[ar:Nadie]\n[00:01.50] Primera\n[00:04.00]\n[00:05.25][01:02.00] Coro ñandú\nsin marca\n[00:03.00] Segunda ");
        assert_eq!(v.iter().map(|v| v.0).collect::<Vec<_>>(), [1.5, 3.0, 4.0, 5.25, 62.0]);
        assert_eq!([0.5, 1.5, 3.9, 4.5, 6.0, 90.0].map(|t| at(&v, t)), [None, Some("Primera"), Some("Segunda"), None, Some("Coro ñandú"), Some("Coro ñandú")]);
        assert!(parse("hola\n[xx:yy] no").is_empty());
    }

    #[test]
    fn words_share_the_verse() {
        let v = parse("[00:10.00] Hoy extraordinariamente sí\n[00:12.00] uno dos\n[00:40.00] 夜の街を歩いて");
        let w = words(&v, 0);
        assert_eq!(w.iter().map(|w| &*w.text).collect::<Vec<_>>(), ["Hoy", "extraordinariamente", "sí"]);
        // Seguidas, en orden, y todas antes del verso siguiente.
        assert!(w[0].from == 10.0 && w.windows(2).all(|p| p[0].to == p[1].from && p[0].to > p[0].from) && w[2].to < 12.0);
        assert!(w[1].to - w[1].from > 2.0 * (w[0].to - w[0].from));
        // Con 28 segundos por delante no se arrastran.
        assert!(words(&v, 1)[1].to < 14.0);
        assert_eq!(words(&v, 2).iter().map(|w| &*w.text).collect::<Vec<_>>(), ["夜の街", "を歩い", "て"]);
        assert!(words(&v, 9).is_empty() && words(&vec![(1.0, String::new())], 0).is_empty());
    }

    #[test]
    fn closest_version() {
        let json = r#"[{"id":1,"trackName":"A","duration":300.0,"syncedLyrics":"[00:01.00] Larga"},
            {"id":2,"trackName":"A \"en vivo\"","duration":212,"instrumental":false,"plainLyrics":"x","syncedLyrics":"[00:01.00] Canci\u00f3n \u2014 s\u00ed\n[00:02.00] \u00a1Dos! caf\u00e9"},
            {"id":3,"duration":215.5,"syncedLyrics":null},
            {"id":4,"duration":219.0,"syncedLyrics":"[00:01.00] Otra"}]"#;
        let v = pick(json, 210.0).unwrap();
        assert_eq!(v, vec![(1.0, "Canción — sí".to_string()), (2.0, "¡Dos! café".into())]);
        assert_eq!(pick(json, 220.0).unwrap()[0].1, "Otra");
        assert!(pick(json, 100.0).is_none(), "ninguna dura parecido");
        for bad in ["", "[]", "<html>", r#"[{"duration":200,"syncedLyrics":"sin marcas"}]"#, r#"[{"duration":200,"syncedLyrics":"[00:01.00] cortada"#] {
            assert!(pick(bad, 200.0).is_none(), "{bad}");
        }
        assert_eq!(url("Lo & mío", "Él", |t| t.replace(' ', "%20")), "https://lrclib.net/api/search?track_name=Lo%20&%20mío&artist_name=Él");
    }
}
