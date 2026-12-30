//! Medidas y monedas de la búsqueda: "5 km a millas", "100 usd en pesos". Sin Win32.

use crate::query::{fold, written};

/// Una clase de medida es una fila de `KINDS`: cada unidad, cuánto vale en la primera, cómo se
/// muestra y cómo se puede escribir (ya sin tildes ni mayúsculas).
type Unit = (f64, &'static str, &'static str);
const KINDS: [&[Unit]; 8] = [
    &[
        (1.0, "m", "m metro metros meter meters metre metres"), (1000.0, "km", "km kms kilometro kilometros kilometer kilometers"), (0.01, "cm", "cm centimetro centimetros centimeter centimeters"),
        (0.001, "mm", "mm milimetro milimetros millimeter millimeters"), (1609.344, "mi", "mi milla millas mile miles"), (0.3048, "ft", "ft pie pies foot feet"),
        (0.0254, "in", "in pulgada pulgadas inch inches \""), (0.9144, "yd", "yd yarda yardas yard yards"), (1852.0, "nmi", "nmi"),
    ],
    &[
        (1.0, "kg", "kg kgs kilo kilos kilogramo kilogramos kilogram kilograms"), (0.001, "g", "g gr gramo gramos gram grams"), (1e-6, "mg", "mg miligramo miligramos milligram milligrams"),
        (1000.0, "t", "t tonelada toneladas tonne tonnes"), (0.45359237, "lb", "lb lbs libra libras pound pounds"), (0.028349523125, "oz", "oz onza onzas ounce ounces"), (12.5, "@", "arroba arrobas"),
    ],
    &[
        (1.0, "L", "l lt litro litros liter liters litre litres"), (0.001, "ml", "ml mililitro mililitros milliliter milliliters cc"), (3.785411784, "gal", "gal galon galones gallon gallons"),
        (0.2365882365, "cup", "taza tazas cup cups"), (0.0295735295625, "fl oz", "floz"), (0.01478676478125, "tbsp", "cucharada cucharadas tbsp tablespoon tablespoons"),
        (0.00492892159375, "tsp", "cucharadita cucharaditas tsp teaspoon teaspoons"), (1000.0, "m³", "m3 m³"),
    ],
    &[
        (1.0, "s", "s seg segundo segundos sec second seconds"), (60.0, "min", "min minuto minutos minute minutes"), (3600.0, "h", "h hora horas hour hours hr hrs"),
        (86400.0, "d", "dia dias day days"), (604800.0, "sem", "semana semanas week weeks"), (31557600.0, "a", "ano anos year years"),
    ],
    &[
        (1.0, "B", "b byte bytes"), (1024.0, "KB", "kb"), (1048576.0, "MB", "mb mega megas"), (1073741824.0, "GB", "gb giga gigas"), (1099511627776.0, "TB", "tb tera teras"),
    ],
    &[
        (1.0, "km/h", "km/h kmh kph"), (1.609344, "mph", "mph mi/h"), (3.6, "m/s", "m/s"), (1.852, "kn", "nudo nudos knot knots"),
    ],
    &[
        (1.0, "m²", "m2 m²"), (10000.0, "ha", "ha hectarea hectareas hectare hectares"), (1e6, "km²", "km2 km²"), (0.09290304, "ft²", "ft2 ft² pie2 pies2"), (4046.8564224, "ac", "acre acres"),
    ],
    // La temperatura no es solo multiplicar: ver `heat`.
    &[(0.0, "°C", "c °c celsius centigrados"), (1.0, "°F", "f °f fahrenheit"), (2.0, "K", "k kelvin")],
];

/// Monedas que se pueden pedir por su nombre. Las demás, por su código de tres letras.
const COINS: [(&str, &str); 19] = [
    ("usd", "dolar dolares dollar dollars us$ $"), ("eur", "euro euros €"), ("gbp", "esterlina esterlinas sterling £"), ("jpy", "yen yenes yens ¥"), ("cny", "yuan yuanes rmb"),
    ("brl", "real reales reais"), ("inr", "rupia rupias rupee rupees ₹"), ("krw", "won wones"), ("chf", "franco francos franc francs"), ("btc", "bitcoin bitcoins"), ("eth", "ether ethereum"),
    ("pen", "sol soles"), ("ves", "bolivar bolivares"), ("gtq", "quetzal quetzales"), ("crc", "colon colones"), ("hnl", "lempira lempiras"), ("pyg", "guarani guaranies"), ("cad", "canadienses"), ("aud", "australianos"),
];

fn unit(w: &str) -> Option<(usize, usize)> {
    KINDS.iter().enumerate().find_map(|(k, all)| Some((k, all.iter().position(|u| u.2.split(' ').any(|n| n == w))?)))
}

/// `home`: la moneda del país del usuario; "pesos" a secas son los suyos.
fn coin(w: &str, home: &str) -> Option<String> {
    if ["peso", "pesos"].contains(&w) {
        return Some(if ["cop", "mxn", "ars", "clp", "uyu", "dop", "cup", "php"].contains(&home) { home } else { "mxn" }.into());
    }
    let named = COINS.iter().find(|c| c.1.split(' ').any(|n| n == w)).map(|c| c.0);
    named.map(String::from).or_else(|| (w.len() == 3 && w.bytes().all(|b| b.is_ascii_lowercase())).then(|| w.into()))
}

fn heat(v: f64, from: usize, to: usize) -> f64 {
    let c = match from { 0 => v, 1 => (v - 32.0) / 1.8, _ => v - 273.15 };
    match to { 0 => c, 1 => c * 1.8 + 32.0, _ => c + 273.15 }
}

#[derive(Debug, PartialEq, Clone)]
pub enum Asked {
    /// Ya convertido.
    Done(String),
    /// Cantidad, de qué moneda y a cuál. Hace falta el cambio de hoy.
    Money(f64, String, String),
}

/// "5 km a millas", "72f in c", "20 usd" (a la moneda de casa).
pub fn convert(text: &str, en: bool, home: &str) -> Option<Asked> {
    let text = fold(text.trim().trim_end_matches('?'));
    let sign = |c: char| "$€£¥₹".contains(c);
    // "$20" se lee como "20 $".
    let (lead, text) = match text.chars().next().filter(|c| sign(*c)) {
        Some(c) => (Some(c.to_string()), text[c.len_utf8()..].trim_start().to_string()),
        None => (None, text),
    };
    let cut = text.char_indices().find(|(i, c)| !(c.is_ascii_digit() || ".,".contains(*c) || *i == 0 && *c == '-')).map_or(text.len(), |c| c.0);
    let v = number(&text[..cut], en)?;
    let mut words: Vec<&str> = text[cut..].split_whitespace().collect();
    let from = match &lead {
        Some(c) => c.as_str(),
        None if words.is_empty() => return None,
        None => words.remove(0),
    };
    let to = match words.as_slice() {
        [] => None,
        ["a" | "en" | "to" | "in" | "into" | "=" | "->", w] | ["a" | "to", "grados" | "degrees", w] => Some(*w),
        _ => return None,
    };
    if let (Some((k, a)), Some(to)) = (unit(from), to) && let Some((_, b)) = unit(to).filter(|u| u.0 == k) {
        let (a_, b_) = (KINDS[k][a], KINDS[k][b]);
        let out = if k == KINDS.len() - 1 { heat(v, a, b) } else { v * a_.0 / b_.0 };
        return Some(Asked::Done(format!("{} {}", neat(out, en), b_.1)));
    }
    let (from, bare) = (coin(from, home)?, to.is_none());
    let to = to.map_or(Some(home.to_string()), |w| coin(w, home))?;
    // "20 usd" sí; "20 big" es un nombre cualquiera.
    (from != to && (!bare || lead.is_some() || known(&from))).then_some(Asked::Money(v, from, to))
}

/// Las que valen sin decir a qué moneda se pasan.
fn known(c: &str) -> bool {
    COINS.iter().any(|k| k.0 == c) || ["cop", "mxn", "ars", "clp", "uyu", "dop"].contains(&c)
}

/// `1.234,5`, `1,234.5`, `1000000`. En inglés la coma de tres cifras separa los miles, y en español, el punto.
fn number(t: &str, en: bool) -> Option<f64> {
    let (thousands, point) = if en { (',', '.') } else { ('.', ',') };
    let whole = t.split(point).next()?;
    let grouped = whole.contains(thousands) && whole.trim_start_matches('-').split(thousands).enumerate().all(|(i, g)| if i == 0 { (1..4).contains(&g.len()) } else { g.len() == 3 });
    let plain = if grouped { t.replace(thousands, "") } else { t.into() };
    plain.replace(',', ".").parse().ok().filter(|v: &f64| v.is_finite() && v.abs() < 1e15)
}

/// Con las cifras que se leen de un vistazo: dos decimales, o cuatro que digan algo si es muy pequeño.
fn neat(v: f64, en: bool) -> String {
    let small = v.abs() < 1.0 && v != 0.0;
    let decimals = if small { (3.0 - v.abs().log10().floor()).min(12.0) as usize } else { 2 };
    written(v, decimals, en)
}

/// El cambio del día: cuánto de cada moneda da un dólar.
pub struct Rates {
    pub date: String,
    list: std::collections::HashMap<String, f64>,
}

impl Rates {
    /// ponytail: lee `"cop":3420.8` a mano en vez de JSON entero; el archivo es siempre una lista plana.
    pub fn parse(json: &str) -> Option<Self> {
        let date = json.split_once("\"date\":")?.1.split('"').nth(1)?;
        let date = Some(date).filter(|d| d.len() == 10 && d.bytes().all(|b| b.is_ascii_digit() || b == b'-'))?;
        let list = json.split_once("\"usd\":")?.1.trim_start().strip_prefix('{')?.split('}').next()?;
        let one = |p: &str| {
            let (k, v) = p.split_once(':')?;
            let v: f64 = v.trim().parse().ok().filter(|v: &f64| v.is_finite() && *v > 0.0)?;
            Some((k.trim().trim_matches('"').to_string(), v))
        };
        let list: std::collections::HashMap<_, _> = list.split(',').filter_map(one).collect();
        list.contains_key("eur").then(|| Self { date: date.into(), list })
    }

    /// Lo que se copia: `342.083,26 COP`.
    pub fn change(&self, v: f64, from: &str, to: &str, en: bool) -> Option<String> {
        let one = |c: &str| if c == "usd" { Some(1.0) } else { self.list.get(c).copied() };
        Some(format!("{} {}", neat(v / one(from)? * one(to)?, en), to.to_uppercase()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn measures() {
        let es = |q: &str| convert(q, false, "cop");
        for (q, a) in [
            ("5 km a millas", "3,11 mi"), ("5km en m", "5.000 m"), ("72 f a c", "22,22 °C"), ("100 °C a °F", "212 °F"), ("-40 f a c", "-40 °C"), ("2 libras a kilos", "0,9072 kg"),
            ("1,5 L a ml", "1.500 ml"), ("1.500 g a kg", "1,5 kg"), ("90 min a horas", "1,5 h"), ("2 GB a MB", "2.048 MB"), ("10 pulgadas a cm", "25,4 cm"), ("100 km/h a mph", "62,14 mph"), ("1 mm a km", "0,000001 km"),
            ("20 grados", ""),
        ] {
            assert_eq!(es(q), (!a.is_empty()).then(|| Asked::Done(a.into())), "{q}");
        }
        assert_eq!(convert("1,500 g to kg", true, "usd"), Some(Asked::Done("1.5 kg".into())));
        assert_eq!(convert("6 feet in cm?", true, "usd"), Some(Asked::Done("182.88 cm".into())));
    }

    #[test]
    fn money() {
        let r = Rates::parse(r#"{"date":"2026-12-30","usd":{"1inch":20.1,"btc":0.00002,"cop":3420.83256676,"eur":0.94,"mxn":19.9,"mal":0,"peor":x}}"#).unwrap();
        let ask = |q: &str, home: &str| match convert(q, home == "usd", home) {
            Some(Asked::Money(v, a, b)) => r.change(v, &a, &b, home == "usd"),
            _ => None,
        };
        for (q, a) in [("100 usd a cop", "342.083,26 COP"), ("$1", "3.420,83 COP"), ("20 dólares en pesos", "68.416,65 COP"), ("94 eur a usd", "100 USD"), ("1 bitcoin a eur", "47.000 EUR"), ("50.000 pesos a dolares", "14,62 USD")] {
            assert_eq!(ask(q, "cop").as_deref(), Some(a), "{q}");
        }
        assert_eq!(ask("1,000 pesos to dollars", "usd").as_deref(), Some("50.25 USD"));
        // Nada de esto es una conversión.
        for q in ["", "100", "3 idiotas", "20 big", "2024 informe final", "5 km", "5 km a kilos", "10 usd", "7 zip", "100 a", "50 cent a xxx yyy", "1/2 km a m", "360 total", "99 mal a usd"] {
            assert_eq!(ask(q, "usd"), None, "{q}");
        }
        for bad in ["", "{}", "<html>", r#"{"date":"../../x.y","usd":{"eur":1}}"#, r#"{"date":"2026-12-30","usd":{}}"#] {
            assert!(Rates::parse(bad).is_none(), "{bad}");
        }
    }
}
