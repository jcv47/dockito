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
