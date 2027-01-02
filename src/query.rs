//! Lo que la búsqueda decide sin preguntarle nada a Windows: qué tanto se
//! parece un nombre a lo escrito, y las cuentas. Se prueba en cualquier sistema.

/// Minúsculas y sin tildes: "Música" se encuentra escribiendo "musica".
pub fn fold(s: &str) -> String {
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
/// En inglés, la coma de "1,500" separa los miles.
pub fn calc(text: &str, en: bool) -> Option<String> {
    let s: Vec<char> = text.trim().trim_end_matches('=').chars().filter(|c| !c.is_whitespace()).collect();
    // Sin una operación no es una cuenta: "2024" o "-5" se buscan.
    if !s.first()?.is_ascii_digit() && !['(', '-', '.', ','].contains(s.first()?) || !s[1..].iter().any(|c| "+-*/x×÷^%".contains(*c)) {
        return None;
    }
    let mut p = Parser { s: &s, i: 0, depth: 0, en };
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
    Some(if en || text.contains('.') { out } else { out.replace('.', ",") })
}

/// Un número como se lee: `1.234,5` o, en inglés, `1,234.5`. Sin ceros de sobra.
pub fn written(v: f64, decimals: usize, en: bool) -> String {
    let t = format!("{:.decimals$}", v.abs());
    let (whole, rest) = t.split_once('.').unwrap_or((&t, ""));
    let (rest, n) = (rest.trim_end_matches('0'), whole.len());
    let (comma, point) = if en { (',', '.') } else { ('.', ',') };
    let mut out = String::from(if v < 0.0 && t.contains(|c| ('1'..='9').contains(&c)) { "-" } else { "" });
    for (i, c) in whole.chars().enumerate() {
        if i > 0 && (n - i) % 3 == 0 {
            out.push(comma);
        }
        out.push(c);
    }
    if !rest.is_empty() {
        out.push(point);
        out += rest;
    }
    out
}

struct Parser<'a> {
    s: &'a [char],
    i: usize,
    depth: u32,
    en: bool,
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
            let n: String = self.s[from..self.i].iter().collect();
            let whole = n.split('.').next()?;
            let thousands = self.en && whole.contains(',') && whole.split(',').enumerate().all(|(i, g)| if i == 0 { (1..4).contains(&g.len()) } else { g.len() == 3 });
            n.replace(',', if thousands { "" } else { "." }).parse().ok()?
        };
        while self.take("%").is_some() {
            v /= 100.0;
        }
        Some(if self.take("^").is_some() { v.powf(self.signed()?) } else { v })
    }
}

/// Tipos de archivo: carpeta en la que se ordenan (en español y en inglés), cómo se piden y extensiones.
pub const TYPES: [([&str; 2], &str, &str); 6] = [
    (["Imágenes", "Images"], "imagen imagenes foto fotos fotografia fotografias image images photo photos picture pictures", "jpg jpeg png gif webp bmp heic svg tif tiff avif ico"),
    (["Videos", "Videos"], "video videos pelicula peliculas movie movies", "mp4 mkv avi mov wmv webm m4v"),
    (["Música", "Music"], "musica cancion canciones audio audios music song songs", "mp3 wav flac m4a ogg opus aac wma"),
    (["Documentos", "Documents"], "documento documentos document documents docs", "pdf doc docx odt rtf txt md epub xls xlsx csv ods ppt pptx odp"),
    (["Comprimidos", "Archives"], "comprimido comprimidos zips archive archives", "zip rar 7z tar gz"),
    (["Instaladores", "Installers"], "instalador instaladores installer installers", "exe msi msix msixbundle appx iso"),
];
/// Otras formas de pedir unas extensiones.
const MORE: [(&str, &str); 4] = [
    ("pdfs", "pdf"),
    ("word", "doc docx odt rtf"),
    ("excel hoja hojas spreadsheet spreadsheets", "xls xlsx csv ods"),
    ("powerpoint presentacion presentaciones diapositivas presentation presentations slides", "ppt pptx odp"),
];
/// Carpetas del usuario, en el orden de `find::folder`.
pub const PLACES: [[&str; 2]; 6] = [["Escritorio", "Desktop"], ["Documentos", "Documents"], ["Descargas", "Downloads"], ["Imágenes", "Pictures"], ["Música", "Music"], ["Videos", "Videos"]];
const MONTHS: [&str; 12] = ["enero january", "febrero february", "marzo march", "abril april", "mayo may", "junio june", "julio july", "agosto august", "septiembre september", "octubre october", "noviembre november", "diciembre december"];
/// Palabras de relleno al pedir archivos.
const FILLER: &str = "a al busca buscar buscame con cual cuales dame de del el ella en encuentra encontrar es esta estan este hay la las lo los me mi mis mostrar \
    muestra muestrame mayor mayores mas o para pesa pesan por que quiero son tengo todas todos tipo ultima un una unas unos ver y carpeta espacio donde peso tamano \
    about above all an and any are at before bigger by day did do does find folder for from get give got greater had has have heavier how i in is it kind larger last least list \
    made modified more my of on or over past previous show size space taken than that the there these this to type was were what where which with";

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

/// Primer día que se dibuja en la hoja del mes `m`. `first`: con qué día
/// empieza la semana, 0 = lunes.
pub fn sheet(y: i64, m: i64, first: i64) -> i64 {
    let start = days(y, m, 1);
    // El 1 de enero de 1970 fue jueves.
    start - (start + 3 - first).rem_euclid(7)
}

/// Hace cuánto pasó algo.
pub fn ago(secs: i64, en: bool) -> String {
    let (n, es, english) = match secs {
        ..60 => return if en { "Now" } else { "Ahora" }.into(),
        60..3600 => (secs / 60, "min", "min"),
        3600..86400 => (secs / 3600, "h", "h"),
        86400..172800 => return if en { "Yesterday" } else { "Ayer" }.into(),
        _ => (secs / 86400, "días", "days"),
    };
    if en { format!("{n} {english} ago") } else { format!("Hace {n} {es}") }
}

/// Con sus miles separados: 1.234.567 en español, 1,234,567 en inglés.
pub fn grouped(n: u64) -> String {
    let s = n.to_string();
    let sep = crate::lang::tr(".", ",");
    s.as_bytes().rchunks(3).rev().map(|c| String::from_utf8_lossy(c).into_owned()).collect::<Vec<_>>().join(sep)
}

/// Tamaño como se lee: "1,2 GB".
pub fn bytes(n: u64) -> String {
    let (mut v, mut u) = (n as f64, 0);
    while v >= 1000.0 && u < 4 {
        v /= 1024.0;
        u += 1;
    }
    let decimals = (u > 0 && v < 10.0) as usize;
    crate::lang::decimals(format!("{v:.decimals$} {}", ["bytes", "KB", "MB", "GB", "TB"][u]))
}

fn has(list: &str, w: &str) -> bool {
    list.split_whitespace().any(|x| x == w)
}

impl Ask {
    /// `None` si no pide nada más que un nombre.
    pub fn parse(text: &str, now: i64) -> Option<Self> {
        let text = fold(text);
        let clean = |w: &'_ str| { let w = w.trim_matches(|c: char| !c.is_alphanumeric()); w.strip_suffix("'s").or(w.strip_suffix("’s")).unwrap_or(w).to_string() };
        let t: Vec<String> = text.split_whitespace().map(clean).filter(|w| !w.is_empty()).collect();
        let t: Vec<&str> = t.iter().map(String::as_str).collect();
        let mut a = Ask { exts: vec![], since: None, until: None, min: 0, max: u64::MAX, place: None, words: vec![], inside: vec![], largest: false, count: false, job: None };
        let place = |w: &str| PLACES.iter().position(|p| p.iter().any(|p| fold(p) == w));
        let verb = has("ordena ordenar organiza organizar organize organise sort tidy", t.first()?);
        a.job = match t.as_slice() {
            ["deshacer" | "deshaz" | "undo"] => Some(Job::Undo),
            // Solo donde los archivos caen sueltos.
            [.., last, "folder"] | [.., last] if verb => place(last).filter(|p| *p < 3).map(Job::Tidy),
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
            let last = past || has("last previous", before);
            let this = has("esta este ultima ultimo this", before);
            // "en mis documentos" es la carpeta; "documentos de ayer", el tipo.
            let inside_of = has("en in", before) || (i > 2 && has("en in on from", t[i - 3]) && has("mi mis la el los las carpeta my the", before));
            // "github desktop" es una app, no el escritorio.
            let place = place(w).filter(|p| inside_of || *p == 2 || (*p == 0 && (w != "desktop" || before == "my")));
            let digits = w.len() - w.trim_start_matches(|c: char| c.is_ascii_digit() || c == ',' || c == '.').len();
            let number: Option<f64> = w[..digits].replace(',', ".").parse().ok();
            let unit = |u: &str| match u {
                "kb" => Some(1u64 << 10),
                "mb" | "mega" | "megas" | "megabytes" => Some(1 << 20),
                "gb" | "giga" | "gigas" | "gigabytes" => Some(1 << 30),
                _ => None,
            };
            if let Some(n) = number {
                let split = digits == w.len();
                let size = unit(if split { next } else { &w[digits..] });
                let span = if split { [("dia dias day days", 1), ("semana semanas week weeks", 7), ("mes meses month months", 30)].iter().find(|s| has(s.0, next)) } else { None };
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
            if let Some(p) = place {
                a.place = Some(p);
            } else if let Some(k) = TYPES.iter().find(|k| has(k.1, w)) {
                a.exts.extend(k.2.split(' '));
            } else if let Some(k) = MORE.iter().find(|k| has(k.0, w)) {
                a.exts.extend(k.1.split(' '));
            } else if let Some(e) = TYPES.iter().flat_map(|k| k.2.split(' ')).find(|e| *e == w) {
                a.exts.push(e);
            } else if has("hoy today", w) {
                range(today, None);
            } else if has("anteayer antier", w) || (w == "yesterday" && before == "before") {
                range(today - 2, Some(today - 1));
            } else if has("ayer yesterday", w) {
                range(today - 1, Some(today));
            } else if let Some(k) = ["semana week", "mes month", "ano year"].iter().position(|u| has(u, w)).filter(|_| last || this || before == "past") {
                // El 1 de enero de 1970 fue jueves; la semana empieza el lunes.
                let monday = today - (today + 3).rem_euclid(7);
                let (from, to) = [(monday - 7, monday), (days(y, m - 1, 1), days(y, m, 1)), (days(y - 1, 1, 1), days(y, 1, 1))][k];
                if last {
                    range(from, Some(to));
                } else if this {
                    range(to, None);
                } else {
                    range(today - [7, 30, 365][k], None); // "the past week"
                }
                i += past as usize;
            } else if has("grande grandes pesado pesados pesadas ocupa ocupan biggest largest heaviest", w) || (has("takes taking uses using", w) && t.contains(&"space")) {
                a.largest = true;
            } else if has("archivo archivos reciente recientes ultimo ultimos ultimas file files recent latest newest", w) {
            } else if has("cuanto cuantos cuanta cuantas", w) || (has("many much", w) && before == "how") {
                a.count = true;
                continue;
            } else if has("diga digan dice dicen contenga contengan contiene contienen mencione mencionen menciona mencionan", w) && before == "que"
                || has("say says contain contains mention mentions", w) && has("that which", before)
                || has("saying containing mentioning", w) {
                in_text = true;
            } else {
                match MONTHS.iter().position(|x| has(x, w)) {
                    Some(p) => month = Some(p as i64 + 1),
                    None if has("menos menor menores less smaller under below", w) => less = true,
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
        // En inglés "space" solo puede ser parte de un nombre: "space invaders".
        let room = t.contains(&"espacio") || (t.contains(&"space") && ["much", "left", "free", "disk", "available"].iter().any(|w| t.contains(w)));
        if room && a.exts.is_empty() && !a.largest && a.place.is_none() {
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
            assert_eq!(calc(q, false).as_deref(), Some(a), "{q}");
        }
        for (q, a) in [("10/4", "2.5"), ("1,500*2", "3000"), ("1,234.5+1", "1235.5"), ("0,1+0,2", "0.3"), ("12,34*1", "12.34")] {
            assert_eq!(calc(q, true).as_deref(), Some(a), "{q}");
        }
        let nested = "(".repeat(5000) + "1+1";
        for q in ["", "2024", "-5", "1/0", "2+", "word-2", "1.2.3+1", "c++", "9^999", "2024-informe", &nested] {
            assert_eq!(calc(q, false), None, "{q}");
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
            ("fotos de la última semana", (2026, 12, 28), None),
            ("yesterday's pdfs", (2026, 12, 28), Some((2026, 12, 29))),
            ("pdfs from the day before yesterday", (2026, 12, 27), Some((2026, 12, 28))),
            ("files from today", (2026, 12, 29), None),
            ("photos from this week", (2026, 12, 28), None),
            ("photos from last week", (2026, 12, 21), Some((2026, 12, 28))),
            ("photos from the past week", (2026, 12, 22), None),
            ("last month's videos", (2026, 11, 1), Some((2026, 12, 1))),
            ("spreadsheets from last year", (2025, 1, 1), Some((2026, 1, 1))),
            ("files from the last 7 days", (2026, 12, 22), None),
            ("photos from march", (2026, 3, 1), Some((2026, 4, 1))),
            ("documents from december 2025", (2025, 12, 1), Some((2026, 1, 1))),
        ] {
            assert_eq!(when(q), Some((Some(from), to)), "{q}");
            assert_eq!(ask(q).unwrap().words, [""; 0], "{q}");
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
        // Lo mismo en inglés.
        let a = ask("What are the biggest videos in my downloads?").unwrap();
        assert!(a.largest && a.place == Some(2) && a.exts.contains(&"mkv") && a.words.is_empty());
        let a = ask("word contract larger than 1.5 mb").unwrap();
        assert_eq!((a.min, a.words, a.exts.contains(&"docx")), (1572864, vec!["contract".to_string()], true));
        assert_eq!((ask("photos under 100kb").unwrap().max, ask("videos over 1 gb").unwrap().min), (102400, 1 << 30));
        for q in ["pdfs that mention electricity bill", "pdf containing electricity bill"] {
            let a = ask(q).unwrap();
            assert_eq!((a.inside, a.words), (vec!["electricity".to_string(), "bill".into()], vec![]), "{q}");
        }
        let a = ask("how many photos do I have").unwrap();
        assert!(a.count && a.words.is_empty() && a.exts.contains(&"jpg"));
        assert_eq!((ask("music in documents").unwrap().place, ask("photos on my desktop").unwrap().place, ask("documents").unwrap().place), (Some(1), Some(0), None));
        assert_eq!((job("sort downloads"), job("tidy up my desktop folder"), job("undo")), (Some(Job::Tidy(2)), Some(Job::Tidy(0)), Some(Job::Undo)));
        assert_eq!((job("how much space is left"), job("free disk space"), job("what takes up the most space")), (Some(Job::Space), Some(Job::Space), None));
        assert!(ask("what takes up the most space").unwrap().largest);
        // Nombres normales: nada que filtrar.
        for q in ["", "¿?", "informe 2024", "chrome", "marzo", "2025", "semana 3", "cuanto", "deshacer cambios", "100", "ñandú 5x", "github desktop", "space invaders", "undo tree", "march", "week 3", "the last of us", "big hero"] {
            assert_eq!(ask(q), None, "{q}");
        }
    }

    #[test]
    fn filtering() {
        let a = Ask::parse("fotos playa de más de 1 mb", 0).unwrap();
        assert!(a.matches("Playa 1.JPG", 2 << 20, 0));
        assert!(!a.matches("Playa 1.JPG", 2000, 0) && !a.matches("playa.pdf", 2 << 20, 0) && !a.matches("campo.jpg", 2 << 20, 0) && !a.matches("playa", 2 << 20, 0));
        assert_eq!([grouped(0), grouped(999), grouped(1000), grouped(1234567)], ["0", "999", "1.000", "1.234.567"]);
        assert_eq!([bytes(0), bytes(1536), bytes(120 << 30), bytes(1023 << 20)], ["0 bytes", "1,5 KB", "120 GB", "1,0 GB"]);
    }

    #[test]
    fn month_sheets() {
        // Diciembre de 2026 empieza en martes; marzo de 2026, en domingo.
        assert_eq!(date(sheet(2026, 12, 0)), (2026, 11, 30));
        assert_eq!(date(sheet(2026, 12, 6)), (2026, 11, 29));
        assert_eq!(date(sheet(2026, 3, 6)), (2026, 3, 1));
        assert_eq!(date(sheet(2026, 13, 0)), (2026, 12, 28));
        assert_eq!([30, 7200, 90000, 260000].map(|s| ago(s, false)), ["Ahora", "Hace 2 h", "Ayer", "Hace 3 días"]);
    }
}
