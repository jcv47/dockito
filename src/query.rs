//! Lo que la búsqueda decide sin preguntarle nada a Windows: qué tanto se
//! parece un nombre a lo escrito, y las cuentas. Se prueba en cualquier sistema.

/// Minúsculas y sin tildes: "Música" se encuentra escribiendo "musica".
fn fold(s: &str) -> String {
    let plain = |c| match c {
        'á' | 'à' | 'â' | 'ä' | 'ã' => 'a',
        'é' | 'è' | 'ê' | 'ë' => 'e',
        'í' | 'ì' | 'î' | 'ï' => 'i',
        'ó' | 'ò' | 'ô' | 'ö' | 'õ' => 'o',
        'ú' | 'ù' | 'û' | 'ü' => 'u',
        'ñ' => 'n',
        'ç' => 'c',
        c => c,
    };
    s.to_lowercase().chars().map(plain).collect()
}

/// Parecido entre un nombre y lo escrito; menos es mejor, `None` si no coincide.
pub fn score(name: &str, query: &str) -> Option<usize> {
    let (name, query) = (fold(name), fold(query.trim()));
    if query.is_empty() {
        return None;
    }
    let words: Vec<&str> = name.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
    let rank = if name == query {
        0
    } else if name.starts_with(&query) {
        1
    } else if query.split_whitespace().all(|q| words.iter().any(|w| w.starts_with(q))) {
        2
    } else if query.chars().count() > 1 && words.iter().filter_map(|w| w.chars().next()).collect::<String>().starts_with(&query) {
        3 // Iniciales: "vsc" es Visual Studio Code.
    } else if query.split_whitespace().all(|q| name.contains(q)) {
        4
    } else {
        return None;
    };
    // A igual parecido, el nombre más corto.
    Some(rank * 1000 + name.chars().count().min(999))
}

/// Resultado de una cuenta como `12,5 * (3 + 1)` o `200 * 15%`, ya escrito.
pub fn calc(text: &str) -> Option<String> {
    let s: Vec<char> = text.trim().trim_end_matches('=').chars().filter(|c| !c.is_whitespace()).collect();
    // Sin una operación no es una cuenta: "2024" o "-5" se buscan.
    if !s.first()?.is_ascii_digit() && !['(', '-', '.', ','].contains(s.first()?) || !s[1..].iter().any(|c| "+-*/x×÷^%".contains(*c)) {
        return None;
    }
    let mut p = Parser { s: &s, i: 0, depth: 0 };
    let v = p.sum()?;
    if p.i != s.len() || !v.is_finite() || v.abs() >= 1e15 {
        return None;
    }
    // Doce cifras: 0,1 + 0,2 da 0,3.
    let decimals = 12usize.saturating_sub(v.abs().max(1.0).log10() as usize + 1);
    let mut out = format!("{v:.decimals$}");
    if out.contains('.') {
        out.truncate(out.trim_end_matches('0').trim_end_matches('.').len());
    }
    if out == "-0" {
        out = "0".into();
    }
    Some(if text.contains('.') { out } else { out.replace('.', ",") })
}

struct Parser<'a> {
    s: &'a [char],
    i: usize,
    depth: u32,
}

impl Parser<'_> {
    fn take(&mut self, any: &str) -> Option<char> {
        let c = *self.s.get(self.i).filter(|c| any.contains(**c))?;
        self.i += 1;
        Some(c)
    }

    fn sum(&mut self) -> Option<f64> {
        let mut v = self.product()?;
        while let Some(op) = self.take("+-") {
            let b = self.product()?;
            v = if op == '+' { v + b } else { v - b };
        }
        Some(v)
    }

    fn product(&mut self) -> Option<f64> {
        let mut v = self.signed()?;
        while let Some(op) = self.take("*x×/÷") {
            let b = self.signed()?;
            v = if "/÷".contains(op) { v / b } else { v * b };
        }
        Some(v)
    }

    fn signed(&mut self) -> Option<f64> {
        // Tope de anidado: un texto largo de "((((" no debe agotar la pila.
        self.depth += 1;
        if self.depth > 60 {
            return None;
        }
        let v = if self.take("-").is_some() { -self.signed()? } else { self.power()? };
        self.depth -= 1;
        Some(v)
    }

    fn power(&mut self) -> Option<f64> {
        let mut v = if self.take("(").is_some() {
            let v = self.sum()?;
            self.take(")")?;
            v
        } else {
            let from = self.i;
            while self.take("0123456789.,").is_some() {}
            self.s[from..self.i].iter().map(|&c| if c == ',' { '.' } else { c }).collect::<String>().parse().ok()?
        };
        while self.take("%").is_some() {
            v /= 100.0;
        }
        Some(if self.take("^").is_some() { v.powf(self.signed()?) } else { v })
    }
}

/// Tipos de archivo: carpeta en la que se ordenan, cómo se piden y extensiones.
pub const TYPES: [(&str, &str, &str); 6] = [
    ("Imágenes", "imagen imagenes foto fotos fotografia fotografias", "jpg jpeg png gif webp bmp heic svg tif tiff avif ico"),
    ("Videos", "video videos pelicula peliculas", "mp4 mkv avi mov wmv webm m4v"),
    ("Música", "musica cancion canciones audio audios", "mp3 wav flac m4a ogg opus aac wma"),
    ("Documentos", "documento documentos", "pdf doc docx odt rtf txt md epub xls xlsx csv ods ppt pptx odp"),
    ("Comprimidos", "comprimido comprimidos zips", "zip rar 7z tar gz"),
    ("Instaladores", "instalador instaladores", "exe msi msix msixbundle appx iso"),
];
/// Otras formas de pedir unas extensiones.
const MORE: [(&str, &str); 4] = [
    ("pdfs", "pdf"),
    ("word", "doc docx odt rtf"),
    ("excel hoja hojas", "xls xlsx csv ods"),
    ("powerpoint presentacion presentaciones diapositivas", "ppt pptx odp"),
];
/// Carpetas del usuario, en el orden de `find::folder`.
pub const PLACES: [&str; 6] = ["Escritorio", "Documentos", "Descargas", "Imágenes", "Música", "Videos"];
const MONTHS: [&str; 12] = ["enero", "febrero", "marzo", "abril", "mayo", "junio", "julio", "agosto", "septiembre", "octubre", "noviembre", "diciembre"];
/// Palabras de relleno al pedir archivos.
const FILLER: &str = "a al busca buscar buscame con cual cuales dame de del el ella en encuentra encontrar es esta estan este hay la las lo los me mi mis mostrar \
    muestra muestrame mayor mayores mas o para pesa pesan por que quiero son tengo todas todos tipo un una unas unos ver y carpeta espacio donde peso tamano";

#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Job {
    /// Cuánto queda libre en los discos.
    Space,
    /// Ordenar una de `PLACES`.
    Tidy(usize),
    /// Volver atrás lo último que se ordenó.
    Undo,
}

/// Lo que se pide de los archivos: "pdf de ayer", "videos de más de 100 mb"…
/// Las fechas son segundos desde 1970 en hora local.
#[derive(Debug, PartialEq, Clone)]
pub struct Ask {
    pub exts: Vec<&'static str>,
    pub since: Option<i64>,
    pub until: Option<i64>,
    pub min: u64,
    pub max: u64,
    pub place: Option<usize>,
    /// Palabras del nombre y del contenido.
    pub words: Vec<String>,
    pub inside: Vec<String>,
    /// Del más grande al más pequeño, y no por fecha.
    pub largest: bool,
    /// Pregunta cuántos son o cuánto ocupan.
    pub count: bool,
    pub job: Option<Job>,
}

const DAY: i64 = 86400;

/// Días desde 1970 de una fecha; el mes puede pasarse de 1..=12.
pub fn days(y: i64, m: i64, d: i64) -> i64 {
    let (y, m) = (y + (m - 1).div_euclid(12), (m - 1).rem_euclid(12) + 1);
    let y = if m <= 2 { y - 1 } else { y };
    let doy = (153 * ((m + 9) % 12) + 2) / 5 + d - 1;
    365 * y + y.div_euclid(4) - y.div_euclid(100) + y.div_euclid(400) + doy - 719468
}

/// Lo contrario de `days`.
pub fn date(days: i64) -> (i64, i64, i64) {
    let z = days + 719468;
    let era = z.div_euclid(146097);
    let doe = z.rem_euclid(146097);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let m = (mp + 2) % 12 + 1;
    (yoe + era * 400 + (m <= 2) as i64, m, doy - (153 * mp + 2) / 5 + 1)
}

/// Tamaño como se lee: "1,2 GB".
pub fn bytes(n: u64) -> String {
    let (mut v, mut u) = (n as f64, 0);
    while v >= 1000.0 && u < 4 {
        v /= 1024.0;
        u += 1;
    }
    let decimals = (u > 0 && v < 10.0) as usize;
    format!("{v:.decimals$} {}", ["bytes", "KB", "MB", "GB", "TB"][u]).replace('.', ",")
}

fn has(list: &str, w: &str) -> bool {
    list.split_whitespace().any(|x| x == w)
}

impl Ask {
    /// `None` si no pide nada más que un nombre.
    pub fn parse(text: &str, now: i64) -> Option<Self> {
        let text = fold(text);
        let t: Vec<&str> = text.split_whitespace().map(|w| w.trim_matches(|c: char| !c.is_alphanumeric())).filter(|w| !w.is_empty()).collect();
        let mut a = Ask { exts: vec![], since: None, until: None, min: 0, max: u64::MAX, place: None, words: vec![], inside: vec![], largest: false, count: false, job: None };
        let place = |w: &str| PLACES.iter().position(|p| fold(p) == w);
        let verb = has("ordena ordenar organiza organizar", t.first()?);
        a.job = match t.as_slice() {
            ["deshacer" | "deshaz"] => Some(Job::Undo),
            // Solo donde los archivos caen sueltos.
            [.., last] if verb => place(last).filter(|p| *p < 3).map(Job::Tidy),
            _ => None,
        };
        if a.job.is_some() {
            return Some(a);
        }
        let today = now.div_euclid(DAY);
        let (y, m, _) = date(today);
        let mut range = |from: i64, to: Option<i64>| (a.since, a.until) = (Some(from * DAY), to.map(|d| d * DAY));
        // `sure`: seguro que habla de archivos. Un mes o un año sueltos pueden ser parte de un nombre.
        let (mut sure, mut less, mut in_text) = (false, false, false);
        let (mut month, mut year) = (None, None);
        let mut i = 0;
        while i < t.len() {
            let w = t[i];
            let (next, before) = (t.get(i + 1).copied().unwrap_or(""), if i > 0 { t[i - 1] } else { "" });
            i += 1;
            let past = has("pasada pasado", next);
            let this = has("esta este ultima ultimo", before);
            // "en mis documentos" es la carpeta; "documentos de ayer", el tipo.
            let inside_of = has("en", before) || (i > 2 && t[i - 3] == "en" && has("mi mis la el los las carpeta", before));
            let digits = w.len() - w.trim_start_matches(|c: char| c.is_ascii_digit() || c == ',' || c == '.').len();
            let number: Option<f64> = w[..digits].replace(',', ".").parse().ok();
            let unit = |u: &str| match u {
                "kb" => Some(1u64 << 10),
                "mb" | "mega" | "megas" => Some(1 << 20),
                "gb" | "giga" | "gigas" => Some(1 << 30),
                _ => None,
            };
            if let Some(n) = number {
                let split = digits == w.len();
                let size = unit(if split { next } else { &w[digits..] });
                let span = if split { [("dia dias", 1), ("semana semanas", 7), ("mes meses", 30)].iter().find(|s| has(s.0, next)) } else { None };
                if let Some(u) = size {
                    let n = (n * u as f64) as u64;
                    if less { a.max = n } else { a.min = n }
                    i += split as usize;
                    sure = true;
                    continue;
                }
                if let Some((_, d)) = span.filter(|_| n < 10000.0) {
                    range(today - n as i64 * d, None);
                    i += 1;
                    sure = true;
                    continue;
                }
                if split && w.len() == 4 && (1990.0..2100.0).contains(&n) {
                    year = Some(n as i64);
                    continue;
                }
            }
            if let Some(p) = place(w).filter(|p| inside_of || *p == 0 || *p == 2) {
                a.place = Some(p);
            } else if let Some(k) = TYPES.iter().find(|k| has(k.1, w)) {
                a.exts.extend(k.2.split(' '));
            } else if let Some(k) = MORE.iter().find(|k| has(k.0, w)) {
                a.exts.extend(k.1.split(' '));
            } else if let Some(e) = TYPES.iter().flat_map(|k| k.2.split(' ')).find(|e| *e == w) {
                a.exts.push(e);
            } else if w == "hoy" {
                range(today, None);
            } else if w == "ayer" {
                range(today - 1, Some(today));
            } else if has("anteayer antier", w) {
                range(today - 2, Some(today - 1));
            } else if w == "semana" && (past || this) {
                // El 1 de enero de 1970 fue jueves; la semana empieza el lunes.
                let monday = today - (today + 3).rem_euclid(7);
                if past { range(monday - 7, Some(monday)) } else { range(monday, None) }
                i += past as usize;
            } else if w == "mes" && (past || this) {
                if past { range(days(y, m - 1, 1), Some(days(y, m, 1))) } else { range(days(y, m, 1), None) }
                i += past as usize;
            } else if w == "ano" && (past || this) {
                if past { range(days(y - 1, 1, 1), Some(days(y, 1, 1))) } else { range(days(y, 1, 1), None) }
                i += past as usize;
            } else if has("grande grandes pesado pesados pesadas ocupa ocupan", w) {
                a.largest = true;
            } else if has("archivo archivos reciente recientes ultimo ultimos ultimas", w) {
            } else if has("cuanto cuantos cuanta cuantas", w) {
                a.count = true;
                continue;
            } else if has("diga digan dice dicen contenga contengan contiene contienen mencione mencionen menciona mencionan", w) && before == "que" {
                in_text = true;
            } else {
                match MONTHS.iter().position(|x| *x == w) {
                    Some(p) => month = Some(p as i64 + 1),
                    None if has("menos menor menores", w) => less = true,
                    None if has(FILLER, w) => {}
                    None => {
                        let to = if in_text { &mut a.inside } else { &mut a.words };
                        to.extend(w.split(|c: char| !c.is_alphanumeric()).filter(|p| !p.is_empty()).map(String::from));
                    }
                }
                continue;
            }
            sure = true;
        }
        if t.contains(&"espacio") && a.exts.is_empty() && !a.largest && a.place.is_none() {
            a.job = Some(Job::Space);
            return Some(a);
        }
        if !sure {
            return None;
        }
        if a.since.is_none() && (month.is_some() || year.is_some()) {
            // Un mes sin año es el último que hubo.
            let y = year.unwrap_or(if month > Some(m) { y - 1 } else { y });
            let (from, to) = match month {
                Some(m) => (days(y, m, 1), days(y, m + 1, 1)),
                None => (days(y, 1, 1), days(y + 1, 1, 1)),
            };
            (a.since, a.until) = (Some(from * DAY), Some(to * DAY));
        }
        Some(a)
    }

    /// Todo menos la carpeta y el contenido.
    pub fn matches(&self, name: &str, size: u64, modified: i64) -> bool {
        let name = fold(name);
        let ext = name.rsplit_once('.').map_or("", |e| e.1);
        (self.exts.is_empty() || self.exts.contains(&ext))
            && self.words.iter().all(|w| name.contains(w.as_str()))
            && (self.min..=self.max).contains(&size)
            && self.since.is_none_or(|t| modified >= t)
            && self.until.is_none_or(|t| modified < t)
    }
}

/// Para meter lo escrito en una dirección web.
pub fn encode(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ranking() {
        let best = |q: &str, names: &[&str]| names.iter().filter_map(|n| Some((score(n, q)?, n.to_string()))).min().map(|b| b.1);
        let apps = ["Visual Studio Code", "Visual Studio Installer", "Microsoft Edge", "Música", "Bloc de notas", "Código QR"];
        for (q, a) in [("vsc", "Visual Studio Code"), ("edge", "Microsoft Edge"), ("musica", "Música"), ("notas", "Bloc de notas"), ("studio vis", "Visual Studio Code"), ("cod", "Código QR"), ("oft", "Microsoft Edge")] {
            assert_eq!(best(q, &apps).as_deref(), Some(a), "{q}");
        }
        assert_eq!((best("zzz", &apps), score("algo", " ")), (None, None));
    }

    #[test]
    fn sums() {
        for (q, a) in [("2+2", "4"), ("0,1 + 0,2", "0,3"), ("0.1+0.2", "0.3"), ("2+3*4^2", "50"), ("(1+2)x-3=", "-9"), ("10/4", "2,5"), ("200*15%", "30"), ("-2^2", "-4"), ("1000000*3", "3000000"), ("2^-1", "0,5")] {
            assert_eq!(calc(q).as_deref(), Some(a), "{q}");
        }
        let nested = "(".repeat(5000) + "1+1";
        for q in ["", "2024", "-5", "1/0", "2+", "word-2", "1.2.3+1", "c++", "9^999", "2024-informe", &nested] {
            assert_eq!(calc(q), None, "{q}");
        }
    }

    #[test]
    fn urls() {
        assert_eq!(encode("año & más"), "a%C3%B1o%20%26%20m%C3%A1s");
    }

    #[test]
    fn dates() {
        assert_eq!((days(1970, 1, 1), days(2026, 12, 29), date(20816)), (0, 20816, (2026, 12, 29)));
        assert_eq!((days(2026, 13, 1), days(2026, 0, 1)), (days(2027, 1, 1), days(2025, 12, 1)));
        assert!((-800_000..800_000).step_by(37).all(|d| { let (y, m, n) = date(d); days(y, m, n) == d }));
    }

    #[test]
    fn asking_for_files() {
        // Martes 29 de diciembre de 2026, 10:00.
        let now = days(2026, 12, 29) * DAY + 36000;
        let ask = |q: &str| Ask::parse(q, now);
        let when = |q: &str| ask(q).map(|a| (a.since.map(|t| date(t / DAY)), a.until.map(|t| date(t / DAY))));
        for (q, from, to) in [
            ("pdf de ayer", (2026, 12, 28), Some((2026, 12, 29))),
            ("archivos de hoy", (2026, 12, 29), None),
            ("fotos de esta semana", (2026, 12, 28), None),
            ("fotos de la semana pasada", (2026, 12, 21), Some((2026, 12, 28))),
            ("videos del mes pasado", (2026, 11, 1), Some((2026, 12, 1))),
            ("excel del año pasado", (2025, 1, 1), Some((2026, 1, 1))),
            ("archivos de los últimos 7 días", (2026, 12, 22), None),
            ("pdf de marzo", (2026, 3, 1), Some((2026, 4, 1))),
            ("documentos de diciembre de 2025", (2025, 12, 1), Some((2026, 1, 1))),
        ] {
            assert_eq!(when(q), Some((Some(from), to)), "{q}");
        }
        let a = ask("¿Cuáles son los videos más grandes en mis descargas?").unwrap();
        assert!(a.largest && a.place == Some(2) && a.exts.contains(&"mkv") && a.words.is_empty());
        let a = ask("contrato word de más de 1,5 mb").unwrap();
        assert_eq!((a.min, a.max, a.words, a.exts.contains(&"docx")), (1572864, u64::MAX, vec!["contrato".to_string()], true));
        assert_eq!(ask("fotos de menos de 100kb").unwrap().max, 102400);
        let a = ask("pdf que diga factura de luz").unwrap();
        assert_eq!((a.inside, a.words), (vec!["factura".to_string(), "luz".into()], vec![]));
        let a = ask("cuántas fotos tengo").unwrap();
        assert!(a.count && a.words.is_empty() && a.exts.contains(&"jpg"));
        assert_eq!((ask("música en documentos").unwrap().place, ask("documentos").unwrap().place), (Some(1), None));
        let job = |q: &str| ask(q).and_then(|a| a.job);
        assert_eq!((job("ordenar descargas"), job("organiza mi escritorio"), job("deshacer")), (Some(Job::Tidy(2)), Some(Job::Tidy(0)), Some(Job::Undo)));
        assert_eq!((job("cuánto espacio me queda"), job("qué ocupa más espacio"), job("ordenar musica")), (Some(Job::Space), None, None));
        assert!(ask("qué ocupa más espacio").unwrap().largest);
        // Nombres normales: nada que filtrar.
        for q in ["", "¿?", "informe 2024", "chrome", "marzo", "2025", "semana 3", "cuanto", "deshacer cambios", "100", "ñandú 5x"] {
            assert_eq!(ask(q), None, "{q}");
        }
    }

    #[test]
    fn filtering() {
        let a = Ask::parse("fotos playa de más de 1 mb", 0).unwrap();
        assert!(a.matches("Playa 1.JPG", 2 << 20, 0));
        assert!(!a.matches("Playa 1.JPG", 2000, 0) && !a.matches("playa.pdf", 2 << 20, 0) && !a.matches("campo.jpg", 2 << 20, 0) && !a.matches("playa", 2 << 20, 0));
        assert_eq!([bytes(0), bytes(1536), bytes(120 << 30), bytes(1023 << 20)], ["0 bytes", "1,5 KB", "120 GB", "1,0 GB"]);
    }
}
