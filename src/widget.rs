//! Lo que saben los widgets del dock, sin Win32: el clima, tal como lo da
//! Open-Meteo, y el tiempo que se usa cada app, que nunca sale de este PC.

use std::collections::HashMap;

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Weather {
    pub now: f32,
    pub code: u32,
    pub day: bool,
    /// Máxima, mínima y cielo de los próximos días, empezando por hoy.
    pub days: Vec<(f32, f32, u32)>,
}

impl Weather {
    /// ponytail: busca cada dato por su nombre en vez de leer JSON entero; la respuesta es siempre igual.
    pub fn parse(json: &str) -> Option<Self> {
        let now = json.split_once("\"current\":{")?.1;
        let one = |key: &str| now.split_once(&format!("\"{key}\":"))?.1.split([',', '}']).next()?.trim().parse::<f32>().ok().filter(|v| v.is_finite());
        let daily = json.split_once("\"daily\":{").map_or("", |d| d.1);
        let many = |key: &str| -> Vec<f32> {
            let list = daily.split_once(&format!("\"{key}\":[")).and_then(|d| d.1.split(']').next()).unwrap_or("");
            list.split(',').map_while(|v| v.trim().parse().ok()).collect()
        };
        let (max, min, code) = (many("temperature_2m_max"), many("temperature_2m_min"), many("weather_code"));
        let days = max.iter().zip(&min).zip(&code).map(|((a, b), c)| (*a, *b, *c as u32)).take(5).collect();
        Some(Self { now: one("temperature_2m")?, code: one("weather_code")? as u32, day: one("is_day") != Some(0.0), days })
    }
}

/// Primer lugar que devuelve la búsqueda de ciudades, como se guarda: `4.61,-74.08 Bogotá`.
pub fn place(json: &str) -> Option<String> {
    let one = json.split_once("\"results\":[")?.1;
    let text = |key: &str| Some(one.split_once(&format!("\"{key}\":\""))?.1.split('"').next()?.to_string()).filter(|t| !t.contains('\\'));
    let num = |key: &str| one.split_once(&format!("\"{key}\":"))?.1.split([',', '}']).next()?.trim().parse::<f64>().ok();
    let place = format!("{:.3},{:.3} {}", num("latitude")?, num("longitude")?, text("name")?);
    spot(&place).is_some().then_some(place)
}

/// Latitud, longitud y nombre. Acaba en una dirección web: solo números de verdad.
pub fn spot(place: &str) -> Option<(f64, f64, &str)> {
    let (at, name) = place.split_once(' ')?;
    let (lat, lon) = at.split_once(',')?;
    let (lat, lon) = (lat.parse::<f64>().ok()?, lon.parse::<f64>().ok()?);
    (lat.abs() <= 90.0 && lon.abs() <= 180.0).then_some((lat, lon, name.trim()))
}

/// El cielo en pocas palabras, y qué dibujo lleva.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Sky {
    Clear,
    Partly,
    Cloudy,
    Fog,
    Rain,
    Snow,
    Storm,
}

/// Código de la Organización Meteorológica Mundial.
pub fn sky(code: u32) -> (Sky, [&'static str; 2]) {
    match code {
        0 | 1 => (Sky::Clear, ["Despejado", "Clear"]),
        2 => (Sky::Partly, ["Parcialmente nublado", "Partly cloudy"]),
        3 => (Sky::Cloudy, ["Nublado", "Cloudy"]),
        45 | 48 => (Sky::Fog, ["Niebla", "Fog"]),
        51..=57 => (Sky::Rain, ["Llovizna", "Drizzle"]),
        71..=77 | 85 | 86 => (Sky::Snow, ["Nieve", "Snow"]),
        95..=99 => (Sky::Storm, ["Tormenta", "Thunderstorm"]),
        61..=67 | 80..=82 => (Sky::Rain, ["Lluvia", "Rain"]),
        _ => (Sky::Cloudy, ["Nublado", "Cloudy"]),
    }
}

/// Segundos que se usó cada app, por día.
#[derive(Default, PartialEq, Debug)]
pub struct Usage {
    days: HashMap<i64, HashMap<String, u32>>,
}

impl Usage {
    pub fn add(&mut self, day: i64, app: &str, secs: u32) {
        let apps = self.days.entry(day).or_default();
        match apps.get_mut(app) {
            Some(n) => *n += secs,
            None => _ = apps.insert(app.into(), secs),
        }
        // Una semana basta.
        self.days.retain(|d, _| (day - 7..=day).contains(d));
    }

    pub fn total(&self, day: i64) -> u32 {
        self.days.get(&day).map_or(0, |a| a.values().sum())
    }

    /// Las más usadas de ese día.
    pub fn top(&self, day: i64, max: usize) -> Vec<(&str, u32)> {
        let mut all: Vec<_> = self.days.get(&day).into_iter().flatten().map(|(a, n)| (a.as_str(), *n)).collect();
        all.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
        all.truncate(max);
        all
    }

    /// Los siete días que terminan en `last`: el total, las más usadas y lo de cada día, del más viejo a `last`.
    pub fn week(&self, last: i64, max: usize) -> (u32, Vec<(&str, u32)>, Vec<u32>) {
        let mut apps: HashMap<&str, u32> = HashMap::new();
        for (a, n) in (last - 6..=last).filter_map(|d| self.days.get(&d)).flatten() {
            *apps.entry(a.as_str()).or_default() += n;
        }
        let mut top: Vec<_> = apps.into_iter().collect();
        top.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
        let total = top.iter().map(|a| a.1).sum();
        top.truncate(max);
        (total, top, (last - 6..=last).map(|d| self.total(d)).collect())
    }

    pub fn dump(&self) -> String {
        self.days.iter().flat_map(|(d, apps)| apps.iter().map(move |(a, n)| format!("{d} {n} {a}\n"))).collect()
    }

    pub fn parse(text: &str) -> Self {
        let mut u = Self::default();
        for l in text.lines() {
            let mut p = l.splitn(3, ' ');
            if let (Some(Ok(d)), Some(Ok(n)), Some(a)) = (p.next().map(str::parse::<i64>), p.next().map(str::parse::<u32>), p.next()) {
                *u.days.entry(d).or_default().entry(a.into()).or_default() += n.min(86400);
            }
        }
        u
    }
}

/// Si ese día (desde el 1 de enero de 1970, que fue jueves) es domingo.
pub fn sunday(day: i64) -> bool {
    (day + 4).rem_euclid(7) == 0
}

/// `6 h 5 min`.
pub fn span(secs: u32) -> String {
    match secs / 60 {
        m if m < 60 => format!("{m} min"),
        m if m % 60 == 0 => format!("{} h", m / 60),
        m => format!("{} h {} min", m / 60, m % 60),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn weather() {
        let json = r#"{"latitude":4.6,"current_units":{"temperature_2m":"°C"},"current":{"time":"2026-12-30T10:00","interval":900,"temperature_2m":14.2,"weather_code":61,"is_day":1},"daily_units":{"weather_code":"wmo code"},"daily":{"time":["2026-12-30","2026-12-31"],"weather_code":[3,95],"temperature_2m_max":[19.1,18.0],"temperature_2m_min":[8.0,-1.5]}}"#;
        let w = Weather::parse(json).unwrap();
        assert_eq!(w, Weather { now: 14.2, code: 61, day: true, days: vec![(19.1, 8.0, 3), (18.0, -1.5, 95)] });
        assert_eq!((sky(w.code).0, sky(12345).0), (Sky::Rain, Sky::Cloudy));
        for bad in ["", "<html>", r#"{"error":true}"#, r#"{"current":{"temperature_2m":null,"weather_code":1}}"#] {
            assert_eq!(Weather::parse(bad), None);
        }
    }

    #[test]
    fn places() {
        let json = r#"{"results":[{"id":3688689,"name":"Bogotá","latitude":4.60971,"longitude":-74.08175,"country":"Colombia"},{"name":"X","latitude":1}],"generationtime_ms":0.5}"#;
        let p = place(json).unwrap();
        assert_eq!((p.as_str(), spot(&p)), ("4.610,-74.082 Bogotá", Some((4.61, -74.082, "Bogotá"))));
        assert_eq!(place(r#"{"generationtime_ms":0.5}"#), None);
        for bad in ["", "4.6 x", "1&a=b,2 x", "91,0 x", "NaN,0 x", "0,inf x"] {
            assert_eq!(spot(bad), None, "{bad}");
        }
    }

    #[test]
    fn week() {
        let mut u = Usage::default();
        for (day, app, n) in [(93, "vieja", 900), (94, "a", 60), (97, "b", 7200), (100, "a", 3600), (100, "b", 60)] {
            u.add(day, app, n);
        }
        let (total, top, days) = u.week(100, 5);
        assert_eq!((total, top), (10920, vec![("b", 7260), ("a", 3660)]), "el día 93 ya no es de esta semana");
        assert_eq!(days, [60, 0, 0, 7200, 0, 0, 3660]);
        assert_eq!(u.week(100, 1).1, [("b", 7260)]);
        // El 4 de enero de 1970 fue domingo, y el 3 de enero de 2027 también.
        assert!(sunday(3) && !sunday(0) && sunday(crate::query::days(2027, 1, 3)) && !sunday(crate::query::days(2027, 1, 4)));
    }

    #[test]
    fn usage() {
        let mut u = Usage::default();
        for (day, app, n) in [(1, "vieja", 9), (20, r"C:\a b\x.exe", 60), (20, "y", 4000), (20, r"C:\a b\x.exe", 5)] {
            u.add(day, app, n);
        }
        assert_eq!((u.total(20), u.total(1), u.top(20, 1)), (4065, 0, vec![("y", 4000)]));
        assert_eq!(Usage::parse(&u.dump()), u);
        assert_eq!(Usage::parse("x\n1 2\n1 -2 a\n"), Usage::default());
        assert_eq!([59, 3600, 21900].map(span), ["0 min", "1 h", "6 h 5 min"]);
    }
}
