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
}
