//! Eventos del calendario: los propios, en un archivo de texto, y los de otros
//! calendarios, en el formato iCal que dan Google, Outlook y iCloud. Sin Win32.
//!
//! Las horas son minutos desde 1970 en hora de pared: la de aquí o la del evento.

use crate::query::{date, days};

pub const DAY: i64 = 1440;

/// De qué lugar es una hora.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Zone {
    /// La de este computador.
    Here,
    /// Minutos de diferencia con UTC: en invierno y en verano, y cuándo empieza cada uno.
    Away { winter: i64, summer: i64, to_summer: Turn, to_winter: Turn },
}

/// Cambio de hora: mes, qué domingo (-1 = el último), día de la semana y minuto.
type Turn = (i64, i64, i64, i64);

const UTC: Zone = Zone::Away { winter: 0, summer: 0, to_summer: (0, 0, 0, 0), to_winter: (0, 0, 0, 0) };

impl Zone {
    /// De la hora de allá a UTC.
    fn utc(&self, t: i64) -> i64 {
        let Zone::Away { winter, summer, to_summer, to_winter } = *self else { return t };
        if winter == summer {
            return t - winter;
        }
        let y = date(t.div_euclid(DAY)).0;
        let turn = |(m, n, wd, min): Turn| nth(y, m, n, wd).unwrap_or(0) * DAY + min;
        let (a, b) = (turn(to_summer), turn(to_winter));
        // En el sur, el verano cruza el fin de año.
        let hot = if a < b { t >= a && t < b } else { t >= a || t < b };
        t - if hot { summer } else { winter }
    }
}

/// 0 = lunes.
fn weekday(day: i64) -> i64 {
    (day + 3).rem_euclid(7)
}

/// El `n`-ésimo día `wd` del mes; negativo, contando desde el final.
fn nth(y: i64, m: i64, n: i64, wd: i64) -> Option<i64> {
    let (first, end) = (days(y, m, 1), days(y, m + 1, 1));
    let d = if n > 0 { first + (wd - weekday(first)).rem_euclid(7) + (n - 1) * 7 } else { end - 1 - (weekday(end - 1) - wd).rem_euclid(7) + (n + 1) * 7 };
    (d >= first && d < end).then_some(d)
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Every {
    Day,
    Week,
    Month,
    Year,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Rule {
    every: Every,
    step: i64,
    count: Option<i64>,
    /// En UTC, o en la hora del evento si no lo dice.
    until: Option<(i64, bool)>,
    /// Cuál (0 = todos) y día de la semana.
    weekdays: Vec<(i64, i64)>,
    monthdays: Vec<i64>,
    month: Option<i64>,
}

impl Rule {
    pub fn simple(every: Every) -> Self {
        Self { every, step: 1, count: None, until: None, weekdays: vec![], monthdays: vec![], month: None }
    }

    /// ponytail: sin BYSETPOS ni BYYEARDAY, que los calendarios de siempre no generan.
    fn parse(text: &str) -> Option<Self> {
        let mut r = Self::simple(Every::Day);
        let mut known = false;
        for (k, v) in text.split(';').filter_map(|p| p.split_once('=')) {
            match k {
                "FREQ" => {
                    r.every = match v { "DAILY" => Every::Day, "WEEKLY" => Every::Week, "MONTHLY" => Every::Month, "YEARLY" => Every::Year, _ => return None };
                    known = true;
                }
                "INTERVAL" => r.step = v.parse().unwrap_or(1).clamp(1, 1000),
                "COUNT" => r.count = v.parse().ok(),
                "UNTIL" => r.until = stamp(v).map(|(t, all, utc)| (if all { t + DAY - 1 } else { t }, utc)),
                "BYDAY" => r.weekdays = v.split(',').filter_map(|d| {
                    let (n, wd) = d.split_at_checked(d.len().checked_sub(2)?)?;
                    let wd = ["MO", "TU", "WE", "TH", "FR", "SA", "SU"].iter().position(|w| *w == wd)? as i64;
                    Some((if n.is_empty() { 0 } else { n.parse().ok()? }, wd))
                }).collect(),
                "BYMONTHDAY" => r.monthdays = v.split(',').filter_map(|d| d.parse().ok()).collect(),
                "BYMONTH" => r.month = v.split(',').next().and_then(|m| m.parse().ok()),
                _ => {}
            }
        }
        known.then_some(r)
    }

    /// Si toca ese día, contando desde `start`.
    fn falls(&self, start: i64, day: i64) -> bool {
        let ((y0, m0, d0), (y, m, d)) = (date(start), date(day));
        let any = |v: &[(i64, i64)]| v.iter().any(|w| w.1 == weekday(day) && (w.0 == 0 || nth(y, m, w.0, w.1) == Some(day)));
        let in_month = || match (&self.weekdays[..], &self.monthdays[..]) {
            ([], []) => d == d0,
            ([], list) => list.iter().any(|n| *n == d || (*n < 0 && days(y, m + 1, 1) + n == day)),
            (list, _) => any(list),
        };
        match self.every {
            Every::Day => (day - start) % self.step == 0 && (self.weekdays.is_empty() || any(&self.weekdays)),
            Every::Week => {
                let week = |d: i64| (d + 3).div_euclid(7);
                (week(day) - week(start)) % self.step == 0 && if self.weekdays.is_empty() { weekday(day) == weekday(start) } else { any(&self.weekdays) }
            }
            Every::Month => ((y - y0) * 12 + m - m0) % self.step == 0 && in_month(),
            Every::Year => (y - y0) % self.step == 0 && m == self.month.unwrap_or(m0) && in_month(),
        }
    }
}

#[derive(Clone, PartialEq, Debug)]
pub struct Entry {
    pub start: i64,
    pub len: i64,
    pub all: bool,
    pub title: String,
    pub place: String,
    /// Videollamada, si la hay.
    pub link: String,
    pub zone: Zone,
    pub rule: Option<Rule>,
    /// Repeticiones que no van.
    skip: Vec<i64>,
}

/// Un evento en un día concreto, ya en la hora de aquí. `from` es su sitio en la lista.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Occurrence {
    pub start: i64,
    pub len: i64,
    pub all: bool,
    pub from: usize,
}

impl Occurrence {
    /// Si cae, aunque sea en parte, en ese día.
    pub fn on(&self, day: i64) -> bool {
        self.start < (day + 1) * DAY && (self.start + self.len > day * DAY || self.start >= day * DAY)
    }
}

impl Entry {
    /// Lo que cae entre los días `from` y `to`. `here` pasa de UTC a la hora de aquí.
    pub fn between(&self, from: i64, to: i64, here: &dyn Fn(i64) -> i64, out: &mut dyn FnMut(i64)) {
        let local = |t: i64| if self.all || self.zone == Zone::Here { t } else { here(self.zone.utc(t)) };
        let mut add = |t: i64| {
            let at = local(t);
            if at < (to + 1) * DAY && (at + self.len > from * DAY || at >= from * DAY) {
                out(at);
            }
        };
        let Some(rule) = &self.rule else { return add(self.start) };
        let (first, min) = (self.start.div_euclid(DAY), self.start.rem_euclid(DAY));
        // Un día de más a cada lado, por la diferencia horaria.
        let near = from - self.len / DAY - 2;
        // Si se acaba a las tantas veces, hay que contarlas todas.
        let mut left = rule.count.unwrap_or(i64::MAX);
        for day in (if rule.count.is_some() { first } else { near.max(first) })..=to + 1 {
            if !rule.falls(first, day) {
                continue;
            }
            let t = day * DAY + min;
            if left == 0 || rule.until.is_some_and(|(end, utc)| end < if utc && !self.all { self.zone.utc(t) } else { t }) {
                break;
            }
            left -= 1;
            if day >= near && !self.skip.contains(&t) {
                add(t);
            }
        }
    }
}

/// Todo lo que cae entre esos días, en orden; lo de día entero, primero.
pub fn between<'a>(all: impl Iterator<Item = &'a Entry>, from: i64, to: i64, here: &dyn Fn(i64) -> i64) -> Vec<Occurrence> {
    let mut out = vec![];
    for (i, e) in all.enumerate() {
        e.between(from, to, here, &mut |start| out.push(Occurrence { start, len: e.len, all: e.all, from: i }));
    }
    out.sort_by_key(|o| (o.start.div_euclid(DAY), !o.all, o.start, o.from));
    out
}

// ---------------------------------------------------------------- iCal

/// `20261230T101500Z` -> minutos, si es de día entero y si está en UTC.
fn stamp(v: &str) -> Option<(i64, bool, bool)> {
    let n = |a: usize, b: usize| v.get(a..b)?.parse::<i64>().ok();
    let day = days(n(0, 4)?, n(4, 6)?, n(6, 8)?) * DAY;
    if v.len() < 13 {
        return Some((day, true, false));
    }
    Some((day + n(9, 11)? * 60 + n(11, 13)?, false, v.ends_with('Z')))
}

/// `PT1H30M`, `P1D` -> minutos.
fn duration(v: &str) -> i64 {
    let (mut all, mut n) = (0, 0);
    for c in v.chars() {
        match c {
            '0'..='9' => n = (n * 10 + c as i64 - 48).min(1_000_000),
            'W' | 'D' | 'H' | 'M' => (all, n) = (all + n * match c { 'W' => 7 * DAY, 'D' => DAY, 'H' => 60, _ => 1 }, 0),
            _ => n = 0,
        }
    }
    all
}

fn plain(v: &str) -> String {
    let mut out = String::new();
    let mut chars = v.chars();
    while let Some(c) = chars.next() {
        out.push(match c {
            '\\' => match chars.next() { Some('n' | 'N') | None => ' ', Some(c) => c },
            c => c,
        });
    }
    out.trim().chars().take(200).collect()
}

/// La dirección de la videollamada que haya en ese texto.
fn call(v: &str) -> Option<String> {
    v.match_indices("https://").find_map(|(i, _)| {
        let url: String = v[i..].chars().take_while(|c| c.is_ascii_graphic() && !"\"<>\\,;)".contains(*c)).take(500).collect();
        let host = url[8..].split('/').next()?.to_lowercase();
        ["meet.google.com", "zoom.us", "teams.microsoft.com", "teams.live.com", "webex.com", "whereby.com"].iter().any(|h| host == *h || host.ends_with(&format!(".{h}"))).then_some(url)
    })
}

fn offset(v: &str) -> i64 {
    let n = |a: usize, b: usize| v.get(a..b).and_then(|n| n.parse::<i64>().ok()).unwrap_or(0);
    (n(1, 3) * 60 + n(3, 5)) * if v.starts_with('-') { -1 } else { 1 }
}

pub fn parse_ics(text: &str) -> Vec<Entry> {
    // Las líneas largas vienen partidas, y siguen con un espacio.
    let text = text.replace("\r\n", "\n").replace("\n ", "").replace("\n\t", "");
    let mut zones: Vec<(String, Zone)> = vec![];
    // (nombre, [invierno, verano]); de cada uno, su diferencia y cuándo empieza.
    let mut zone: (String, [Option<(i64, Turn, i64)>; 2]) = Default::default();
    let mut out: Vec<(String, Entry)> = vec![];
    let mut moved: Vec<(String, i64)> = vec![];
    let mut path: Vec<&str> = vec![];
    let mut now: Option<(String, Entry, Option<i64>, Option<i64>, bool)> = None;
    let blank = || Entry { start: 0, len: 0, all: false, title: String::new(), place: String::new(), link: String::new(), zone: Zone::Here, rule: None, skip: vec![] };
    for line in text.lines() {
        // Un `:` entre comillas es parte de un parámetro.
        let mut quoted = false;
        let Some(cut) = line.char_indices().find_map(|(i, c)| { quoted ^= c == '"'; (c == ':' && !quoted).then_some(i) }) else { continue };
        let (head, v) = (&line[..cut], line[cut + 1..].trim());
        let (key, params) = head.split_once(';').unwrap_or((head, ""));
        let key = key.to_ascii_uppercase();
        match key.as_str() {
            "BEGIN" => {
                path.push(v);
                match v {
                    "VEVENT" => now = Some((String::new(), blank(), None, None, false)),
                    "VTIMEZONE" => zone = Default::default(),
                    _ => {}
                }
                continue;
            }
            "END" => {
                path.pop();
                if v == "VTIMEZONE" {
                    let [winter, summer] = zone.1;
                    let w = winter.or(summer).unwrap_or_default();
                    let s = summer.unwrap_or(w);
                    // Un horario de verano que ya no se usa no trae regla de cuándo empieza.
                    let s = if s.1.0 == 0 || w.1.0 == 0 { w } else { s };
                    zones.push((std::mem::take(&mut zone.0), Zone::Away { winter: w.0, summer: s.0, to_summer: s.1, to_winter: w.1 }));
                }
                if v == "VEVENT" && let Some((uid, mut e, end, changed, off)) = now.take() {
                    if let Some(t) = changed {
                        moved.push((uid.clone(), t));
                    }
                    if off || e.start == 0 {
                        continue;
                    }
                    if let Some(end) = end {
                        e.len = (end - e.start).max(0);
                    } else if e.all && e.len == 0 {
                        e.len = DAY;
                    }
                    out.push((uid, e));
                }
                continue;
            }
            _ => {}
        }
        match (path.last(), &mut now) {
            (Some(&"VTIMEZONE"), _) if key == "TZID" => zone.0 = v.into(),
            (Some(&kind @ ("STANDARD" | "DAYLIGHT")), _) => {
                let slot = &mut zone.1[(kind == "DAYLIGHT") as usize];
                let at = stamp(v).map_or(0, |s| s.0);
                match key.as_str() {
                    // Puede haber uno por cada época: vale el último.
                    "DTSTART" if slot.is_none_or(|s| at >= s.2) => *slot = Some((slot.map_or(0, |s| s.0), (0, 0, 0, at.rem_euclid(DAY)), at)),
                    "TZOFFSETTO" => *slot = Some((offset(v), slot.unwrap_or_default().1, slot.unwrap_or_default().2)),
                    "RRULE" => {
                        if let (Some(s), Some(r)) = (slot.as_mut(), Rule::parse(v)) && let (Some(m), Some(&(n, wd))) = (r.month, r.weekdays.first()) {
                            (s.1.0, s.1.1, s.1.2) = (m, n, wd);
                        }
                    }
                    _ => {}
                }
            }
            (Some(&"VEVENT"), Some((uid, e, end, changed, off))) => {
                let place = || {
                    let id = params.split(';').find_map(|p| p.strip_prefix("TZID=")).map(|p| p.trim_matches('"'));
                    id.and_then(|id| zones.iter().find(|z| z.0 == id)).map_or(Zone::Here, |z| z.1)
                };
                match key.as_str() {
                    "UID" => *uid = v.into(),
                    "SUMMARY" => e.title = plain(v),
                    "LOCATION" => {
                        e.place = plain(v);
                        e.link = call(v).unwrap_or(std::mem::take(&mut e.link));
                    }
                    "DESCRIPTION" | "URL" | "X-GOOGLE-CONFERENCE" | "X-MICROSOFT-SKYPETEAMSMEETINGURL" if e.link.is_empty() => e.link = call(v).unwrap_or_default(),
                    "DTSTART" => {
                        if let Some((t, all, utc)) = stamp(v) {
                            (e.start, e.all, e.zone) = (t, all, if utc { UTC } else { place() });
                        }
                    }
                    "DTEND" => {
                        // Puede acabar en otra zona horaria; se pasa a la del comienzo.
                        if let Some((t, all, utc)) = stamp(v) {
                            let z = if utc { UTC } else { place() };
                            *end = Some(if all || z == e.zone { t } else { e.start + z.utc(t) - e.zone.utc(e.start) });
                        }
                    }
                    "DURATION" => e.len = duration(v),
                    "RRULE" => e.rule = Rule::parse(v),
                    "EXDATE" => e.skip.extend(v.split(',').filter_map(stamp).map(|s| s.0)),
                    "RECURRENCE-ID" => *changed = stamp(v).map(|s| s.0),
                    "STATUS" => *off = v == "CANCELLED",
                    _ => {}
                }
            }
            _ => {}
        }
    }
    // Una repetición movida a otra hora no sale también en la suya.
    for (uid, t) in moved {
        out.iter_mut().filter(|(u, e)| *u == uid && e.rule.is_some()).for_each(|(_, e)| e.skip.push(t));
    }
    out.into_iter().map(|(_, e)| e).collect()
}

/// `2026-12-30T10:15:00-05:00` o `2026-12-30` -> como lo escribe iCal.
fn ics_time(v: &str) -> Option<String> {
    let n = |a: usize, b: usize| v.get(a..b)?.parse::<i64>().ok();
    let (y, m, d) = (n(0, 4)?, n(5, 7)?, n(8, 10)?);
    if v.len() == 10 {
        return Some(format!("{y:04}{m:02}{d:02}"));
    }
    let away = v.get(19..)?.trim_start_matches(|c: char| c == '.' || c.is_ascii_digit()).replace(':', "");
    let t = days(y, m, d) * DAY + n(11, 13)? * 60 + n(14, 16)? - offset(&away);
    let (y, m, d) = date(t.div_euclid(DAY));
    Some(format!("{y:04}{m:02}{d:02}T{:02}{:02}00Z", t.rem_euclid(DAY) / 60, t.rem_euclid(60)))
}

/// Un evento suelto, escrito en iCal. En `more` se busca la videollamada.
pub fn ics_event(from: &str, to: &str, title: &str, place: &str, more: &str) -> Option<String> {
    let line = |t: &str| t.replace('\\', "\\\\").replace(['\r', '\n'], " ");
    Some(format!("BEGIN:VEVENT\nDTSTART:{}\nDTEND:{}\nSUMMARY:{}\nLOCATION:{}\nURL:{}\nEND:VEVENT\n", ics_time(from)?, ics_time(to)?, line(title), line(place), call(more).unwrap_or_default()))
}

// ---------------------------------------------------------------- los propios

/// Una línea por evento: `2026-12-30 10:30 60 semana | Reunión`. Sin hora: `todo`.
pub fn parse_own(text: &str) -> Vec<Entry> {
    text.trim_start_matches('\u{feff}').lines().filter_map(|l| {
        let (head, title) = l.split_once('|')?;
        let mut head = head.split_whitespace();
        let mut d = head.next()?.splitn(3, '-').map(|n| n.parse::<i64>().ok());
        let day = days(d.next()??, d.next()??, d.next()??) * DAY;
        let hour = head.next()?;
        let min = if hour == "todo" { None } else { let (h, m) = hour.split_once(':')?; Some(h.parse::<i64>().ok()? * 60 + m.parse::<i64>().ok()?) };
        let len = head.next()?.parse().ok()?;
        let rule = match head.next() { Some("dia") => Some(Every::Day), Some("semana") => Some(Every::Week), Some("mes") => Some(Every::Month), Some("ano") => Some(Every::Year), _ => None };
        Some(own(day / DAY, min, len, title.trim(), rule))
    }).collect()
}

pub fn own(day: i64, min: Option<i64>, len: i64, title: &str, every: Option<Every>) -> Entry {
    Entry { start: day * DAY + min.unwrap_or(0), len, all: min.is_none(), title: title.into(), place: String::new(), link: call(title).unwrap_or_default(), zone: Zone::Here, rule: every.map(Rule::simple), skip: vec![] }
}

pub fn dump_own(list: &[Entry]) -> String {
    list.iter().map(|e| {
        let ((y, m, d), min) = (date(e.start.div_euclid(DAY)), e.start.rem_euclid(DAY));
        let hour = if e.all { "todo".into() } else { format!("{:02}:{:02}", min / 60, min % 60) };
        let every = e.rule.as_ref().map_or("", |r| match r.every { Every::Day => " dia", Every::Week => " semana", Every::Month => " mes", Every::Year => " ano" });
        format!("{y:04}-{m:02}-{d:02} {hour} {}{every} | {}\n", e.len, e.title)
    }).collect()
}

/// Lo contrario de `read`, para cambiar un evento ya puesto.
pub fn write(e: &Entry, en: bool) -> String {
    let hour = |t: i64| format!("{}:{:02}", t.rem_euclid(DAY) / 60, t % 60);
    let at = match (e.all, e.len) { (true, _) => String::new(), (_, 60) => format!("{} ", hour(e.start)), _ => format!("{}-{} ", hour(e.start), hour(e.start + e.len)) };
    let every = e.rule.as_ref().map_or("", |r| match r.every {
        Every::Day => [" cada día", " every day"],
        Every::Week => [" cada semana", " every week"],
        Every::Month => [" cada mes", " every month"],
        Every::Year => [" cada año", " every year"],
    }[en as usize]);
    format!("{at}{}{every}", e.title)
}

/// Lo que se escribe para añadir un evento: "10:30 Dentista", "Gym a las 7 pm cada semana".
/// Devuelve la hora, si la hay, cuánto dura, el título y si se repite.
pub fn read(text: &str) -> Option<(Option<i64>, i64, String, Option<Every>)> {
    let mut title = format!(" {} ", text.split_whitespace().collect::<Vec<_>>().join(" "));
    let mut every = None;
    for (words, e) in [
        (["cada día", "cada dia", "todos los días", "todos los dias", "every day", "daily"], Every::Day),
        (["cada semana", "todas las semanas", "semanalmente", "every week", "weekly", "semanal"], Every::Week),
        (["cada mes", "todos los meses", "mensualmente", "every month", "monthly", "mensual"], Every::Month),
        (["cada año", "cada ano", "todos los años", "every year", "yearly", "anual"], Every::Year),
    ] {
        for w in words {
            // En minúsculas puede cambiar de largo: se busca letra a letra.
            let w = format!(" {w} ");
            let found = title.char_indices().map(|(i, _)| i).find(|&i| title[i..].chars().flat_map(char::to_lowercase).take(w.chars().count()).eq(w.chars()));
            if let Some(i) = found {
                let end = i + title[i..].chars().take(w.chars().count()).map(char::len_utf8).sum::<usize>();
                title = format!("{} {}", &title[..i], &title[end..]);
                every = Some(e);
            }
        }
    }
    let mut words: Vec<&str> = title.split_whitespace().collect();
    let hour = |w: &str, half: Option<&str>| -> Option<i64> {
        let w = w.to_lowercase();
        let (w, tail) = match w.strip_suffix("am").map(|w| (w, "am")).or(w.strip_suffix("pm").map(|w| (w, "pm"))) { Some(x) => x, None => (&w[..], "") };
        let half = if tail.is_empty() { half.unwrap_or("") } else { tail };
        let (h, m) = match w.split_once(':') { Some((h, m)) if m.len() == 2 => (h, m.parse::<i64>().ok()?), Some(_) => return None, None => (w, 0) };
        // Un número suelto no es una hora: "Capítulo 7".
        if half.is_empty() && !w.contains(':') {
            return None;
        }
        let h = h.parse::<i64>().ok()?;
        let h = match half { "" => h, _ if !(1..=12).contains(&h) => return None, "pm" => h % 12 + 12, _ => h % 12 };
        (h < 24 && m < 60 && h >= 0 && m >= 0).then_some(h * 60 + m)
    };
    let half = |w: Option<&&str>| match w?.to_lowercase().replace('.', "").as_str() { "am" => Some("am"), "pm" => Some("pm"), _ => None };
    let mut start = None;
    let mut len = 60;
    for i in 0..words.len() {
        // "10:00-11:30"
        let (a, b) = words[i].split_once(['-', '–']).map_or((words[i], None), |(a, b)| (a, Some(b)));
        let next = half(words.get(i + 1));
        let Some(t) = hour(a, next) else { continue };
        if let Some(end) = b.and_then(|b| hour(b, next)) {
            len = (end - t).rem_euclid(DAY).max(1);
        }
        start = Some(t);
        words.drain(i..i + 1 + (next.is_some() as usize));
        // "a las", "at"
        for i in (0..i).rev().take(2) {
            if !["las", "la", "a", "at"].contains(&words[i].to_lowercase().as_str()) {
                break;
            }
            words.remove(i);
        }
        break;
    }
    let title = words.join(" ").replace('|', "/");
    // El archivo es una línea por evento.
    let title: String = title.chars().filter(|c| !c.is_control()).take(120).collect();
    (!title.is_empty()).then_some((start, if start.is_some() { len } else { DAY }, title, every))
}

/// Un recordatorio como se diría: "llamar a mamá mañana a las 9", "in 20 minutes turn off the stove".
/// Devuelve el minuto y el resto; `None` si no dice cuándo.
pub fn when(text: &str, now: i64) -> Option<(i64, String)> {
    let mut text = format!(" {} ", text.split_whitespace().collect::<Vec<_>>().join(" "));
    // Antes que "mañana", que también es un día.
    for (from, to) in [(" de la mañana ", " am "), (" de la tarde ", " pm "), (" de la noche ", " pm "), (" in the morning ", " am "), (" in the afternoon ", " pm "), (" in the evening ", " pm "), (" pasado mañana ", " pasadomañana "), (" media hora ", " 30 min "), (" half an hour ", " 30 min "), (" una hora ", " 1 hora "), (" an hour ", " 1 hour "), (" un minuto ", " 1 min "), (" a minute ", " 1 min ")] {
        text = text.replace(from, to);
    }
    let mut words: Vec<String> = text.split_whitespace().map(String::from).collect();
    let low: Vec<String> = words.iter().map(|w| w.to_lowercase().trim_end_matches([',', '.']).to_string()).collect();
    // "en 20 minutos"
    for i in 0..low.len().saturating_sub(2) {
        let (Ok(n), true) = (low[i + 1].parse::<i64>(), ["en", "in", "dentro"].contains(&&*low[i])) else { continue };
        let unit = match &*low[i + 2] {
            "min" | "mins" | "minuto" | "minutos" | "minute" | "minutes" => 1,
            "h" | "hora" | "horas" | "hour" | "hours" => 60,
            "día" | "días" | "dia" | "dias" | "day" | "days" => DAY,
            _ => continue,
        };
        words.drain(i..i + 3);
        let title = words.join(" ");
        return ((1..=10_000).contains(&n) && !title.is_empty()).then_some((now + n * unit, title));
    }
    const WEEK: [[&str; 3]; 7] = [["lunes", "monday", "lunes"], ["martes", "tuesday", "martes"], ["miércoles", "wednesday", "miercoles"], ["jueves", "thursday", "jueves"], ["viernes", "friday", "viernes"], ["sábado", "saturday", "sabado"], ["domingo", "sunday", "domingo"]];
    let today = now.div_euclid(DAY);
    let mut day = None;
    for i in 0..low.len() {
        let on = match &*low[i] {
            "hoy" | "today" => 0,
            "mañana" | "tomorrow" => 1,
            "pasadomañana" => 2,
            w => match WEEK.iter().position(|d| d.contains(&w)) {
                // El día 0 fue jueves. El mismo día de la semana es el de la próxima.
                Some(d) => match (d as i64 - (today + 3)).rem_euclid(7) { 0 => 7, n => n },
                None => continue,
            },
        };
        day = Some(today + on);
        words.remove(i);
        if i > 0 && ["el", "on", "este"].contains(&&*low[i - 1]) {
            words.remove(i - 1);
        }
        break;
    }
    // "a las 9": aquí sí es una hora.
    let mut loose = false;
    for i in 1..words.len() {
        let next = words.get(i + 1).map(|w| w.to_lowercase().replace('.', ""));
        if ["las", "la", "at"].contains(&&*words[i - 1].to_lowercase()) && words[i].parse::<i64>().is_ok_and(|h| (0..24).contains(&h)) && !next.is_some_and(|n| n == "am" || n == "pm") {
            loose = words[i].parse::<i64>().is_ok_and(|h| (1..12).contains(&h));
            words[i] += ":00";
        }
    }
    let (min, _, title, _) = read(&words.join(" "))?;
    let at = match (day, min) {
        (None, None) => return None,
        // Un día sin hora: a las 9.
        (Some(d), None) => d * DAY + 540,
        (Some(d), Some(m)) if d > today => d * DAY + m,
        (_, Some(m)) => {
            let at = today * DAY + m;
            // Las 9 ya pasaron: las de la noche, y si no, las de mañana.
            if at > now { at } else if loose && at + 720 > now { at + 720 } else { at + DAY }
        }
    };
    Some((if at > now { at } else { now + 60 }, title))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Bogotá: siempre cinco horas menos.
    fn here(t: i64) -> i64 {
        t - 300
    }

    fn list(ics: &str, from: (i64, i64, i64), to: (i64, i64, i64)) -> Vec<String> {
        let all = parse_ics(&format!("BEGIN:VCALENDAR\r\n{}\r\nEND:VCALENDAR\r\n", ics.trim().replace('\n', "\r\n")));
        between(all.iter(), days(from.0, from.1, from.2), days(to.0, to.1, to.2), &here).iter().map(|o| {
            let (_, m, d) = date(o.start.div_euclid(DAY));
            let t = o.start.rem_euclid(DAY);
            format!("{m}/{d} {}:{:02} {} {}", t / 60, t % 60, o.len, all[o.from].title)
        }).collect()
    }

    #[test]
    fn written_as_ics() {
        let one = |a, b, t, p, m| parse_ics(&format!("BEGIN:VCALENDAR\n{}END:VCALENDAR\n", ics_event(a, b, t, p, m).unwrap())).remove(0);
        let e = one("2026-12-30T20:15:00-05:00", "2026-12-30T21:00:00.000-05:00", "Cita: a\\b\nEND:VEVENT", "Calle 1", "x https://meet.google.com/abc-defg y");
        assert_eq!((e.start, e.len, e.all, e.zone), (days(2026, 12, 31) * DAY + 75, 45, false, UTC));
        assert_eq!((&*e.title, &*e.place, &*e.link), ("Cita: a\\b END:VEVENT", "Calle 1", "https://meet.google.com/abc-defg"));
        let e = one("2026-12-30", "2027-01-01", "Viaje", "", "");
        assert_eq!((e.start, e.len, e.all), (days(2026, 12, 30) * DAY, 2 * DAY, true));
        assert_eq!(ics_time("2026-12-30T10:15:00Z").as_deref(), Some("20261230T101500Z"));
        assert_eq!((ics_time("ñandú"), ics_time("")), (None, None));
    }

    #[test]
    fn single_events() {
        let ics = "BEGIN:VEVENT\nUID:1\nSUMMARY:Reunión\\, con\n  Ana\nDTSTART:20261230T153000Z\nDTEND:20261230T161500Z\nLOCATION:Sala 2\nDESCRIPTION:Entra en https://us02web.zoom.us/j/123?pwd=a\\nGracias\nEND:VEVENT
BEGIN:VEVENT\nUID:2\nSUMMARY:Vacaciones\nDTSTART;VALUE=DATE:20261230\nDTEND;VALUE=DATE:20270102\nEND:VEVENT
BEGIN:VEVENT\nUID:3\nSUMMARY:No va\nSTATUS:CANCELLED\nDTSTART:20261230T100000Z\nEND:VEVENT";
        assert_eq!(list(ics, (2026, 12, 30), (2026, 12, 30)), ["12/30 0:00 4320 Vacaciones", "12/30 10:30 45 Reunión, con Ana"]);
        assert_eq!(list(ics, (2027, 1, 1), (2027, 1, 1)), ["12/30 0:00 4320 Vacaciones"]);
        assert!(list(ics, (2027, 1, 2), (2027, 1, 9)).is_empty());
        let e = &parse_ics(ics)[0];
        assert_eq!((e.link.as_str(), e.place.as_str()), ("https://us02web.zoom.us/j/123?pwd=a", "Sala 2"));
    }

    #[test]
    fn links_only_to_calls() {
        assert_eq!(call("https://evil.com/zoom.us https://meet.google.com/abc-defg"), Some("https://meet.google.com/abc-defg".into()));
        for bad in ["https://notzoom.us/j/1", "http://zoom.us/j/1", "https://zoom.us.evil.com/j", "file://zoom.us", "https://"] {
            assert_eq!(call(bad), None, "{bad}");
        }
    }

    #[test]
    fn repeats() {
        let ev = |rule: &str| format!("BEGIN:VEVENT\nUID:1\nSUMMARY:x\nDTSTART:20260105T140000Z\nDURATION:PT1H30M\nRRULE:{rule}\nEND:VEVENT");
        let days_of = |rule: &str, from, to| list(&ev(rule), from, to).iter().map(|s| s.split(' ').next().unwrap().to_string()).collect::<Vec<_>>().join(" ");
        let (jan, dec) = ((2026, 1, 1), (2026, 12, 31));
        assert_eq!(days_of("FREQ=WEEKLY;BYDAY=MO,WE;COUNT=5", jan, dec), "1/5 1/7 1/12 1/14 1/19");
        assert_eq!(days_of("FREQ=WEEKLY;INTERVAL=2;UNTIL=20260202T140000Z", jan, dec), "1/5 1/19 2/2");
        assert_eq!(days_of("FREQ=DAILY;INTERVAL=10", (2026, 3, 1), (2026, 3, 31)), "3/6 3/16 3/26");
        assert_eq!(days_of("FREQ=MONTHLY;BYDAY=-1FR;COUNT=3", jan, dec), "1/30 2/27 3/27");
        assert_eq!(days_of("FREQ=MONTHLY;BYMONTHDAY=31", jan, (2026, 5, 31)), "1/31 3/31 5/31");
        assert_eq!(days_of("FREQ=YEARLY", (2030, 1, 1), (2031, 12, 31)), "1/5 1/5");
        assert_eq!(days_of("FREQ=WEEKLY;COUNT=3", (2026, 1, 15), dec), "1/19");
        assert_eq!(days_of("FREQ=SECONDLY", jan, dec), "1/5");
    }

    #[test]
    fn time_zones_and_moved_ones() {
        let ny = "BEGIN:VTIMEZONE\nTZID:America/New_York\nBEGIN:DAYLIGHT\nTZOFFSETFROM:-0500\nTZOFFSETTO:-0400\nDTSTART:19700308T020000\nRRULE:FREQ=YEARLY;BYMONTH=3;BYDAY=2SU\nEND:DAYLIGHT\nBEGIN:STANDARD\nTZOFFSETFROM:-0400\nTZOFFSETTO:-0500\nDTSTART:19701101T020000\nRRULE:FREQ=YEARLY;BYMONTH=11;BYDAY=1SU\nEND:STANDARD\nEND:VTIMEZONE";
        let ics = format!("{ny}\nBEGIN:VEVENT\nUID:7\nSUMMARY:Daily\nDTSTART;TZID=America/New_York:20260302T090000\nDTEND;TZID=America/New_York:20260302T091500\nRRULE:FREQ=WEEKLY\nEXDATE;TZID=America/New_York:20260316T090000\nEND:VEVENT\nBEGIN:VEVENT\nUID:7\nSUMMARY:Movida\nRECURRENCE-ID;TZID=America/New_York:20260323T090000\nDTSTART;TZID=America/New_York:20260324T110000\nDTEND;TZID=America/New_York:20260324T120000\nEND:VEVENT");
        // Al empezar el verano en Nueva York, en Bogotá pasa a ser una hora antes.
        assert_eq!(list(&ics, (2026, 3, 1), (2026, 3, 31)), ["3/2 9:00 15 Daily", "3/9 8:00 15 Daily", "3/24 10:00 60 Movida", "3/30 8:00 15 Daily"]);
    }

    #[test]
    fn own_events() {
        let text = "2026-12-30 10:30 60 | Dentista\n2026-12-31 todo 1440 ano | Fin de año | fiesta\nbasura\n2026-1 x | y\n";
        let all = parse_own(text);
        assert_eq!((all.len(), all[0].title.as_str(), all[1].title.as_str()), (2, "Dentista", "Fin de año | fiesta"));
        assert_eq!(parse_own(&dump_own(&all)), all);
        assert_eq!(between(all.iter(), days(2028, 12, 31), days(2028, 12, 31), &here).len(), 1);
    }

    #[test]
    fn typed_events() {
        for (text, start, len, title, every) in [
            ("10:30 Dentista", Some(630), 60, "Dentista", None),
            ("Gym a las 7 pm cada semana", Some(1140), 60, "Gym", Some(Every::Week)),
            ("Lunch with Maya at 1pm", Some(780), 60, "Lunch with Maya", None),
            ("Clase 14:00-15:30 de inglés", Some(840), 90, "Clase de inglés", None),
            ("Cumpleaños de Ana cada año", None, DAY, "Cumpleaños de Ana", Some(Every::Year)),
            ("CUMPLEAÑOS Todos Los Años", None, DAY, "CUMPLEAÑOS", Some(Every::Year)),
            ("Leer capítulo 7", None, DAY, "Leer capítulo 7", None),
            ("Ir a la playa", None, DAY, "Ir a la playa", None),
            ("Cena 8 p.m. a | b", Some(1200), 60, "Cena a / b", None),
            ("Vuelo 99:99", None, DAY, "Vuelo 99:99", None),
            ("23:30-00:30 Turno", Some(1410), 60, "Turno", None),
        ] {
            assert_eq!(read(text), Some((start, len, title.into(), every)), "{text}");
        }
        assert_eq!((read("  "), read("10:30")), (None, None));
    }

    #[test]
    fn garbage_does_not_break_it() {
        for t in ["", "BEGIN:VEVENT", "END:VEVENT\nEND:X", "BEGIN:VEVENT\nDTSTART:2026\nEND:VEVENT", "BEGIN:VEVENT\nDTSTART:20261399T999999\nRRULE:FREQ=MONTHLY;INTERVAL=0;BYDAY=ñ,9XX,,MO;BYMONTHDAY=x\nEND:VEVENT", "<html>ñ:ñ;ñ</html>", "BEGIN:VEVENT\nDTSTART:2026ñ230T1\nEND:VEVENT"] {
            let all = parse_ics(t);
            between(all.iter(), days(2026, 1, 1), days(2027, 12, 31), &here);
        }
    }

    #[test]
    fn reminders() {
        // Un miércoles, a las 10:00.
        let d = days(2026, 12, 30);
        let now = d * DAY + 600;
        for (text, at, title) in [
            ("llamar a mamá mañana a las 9", (1, 540), "llamar a mamá"),
            ("en 20 minutos apagar la estufa", (0, 620), "apagar la estufa"),
            ("turn off the stove in half an hour", (0, 630), "turn off the stove"),
            ("reunión a las 9", (0, 1260), "reunión"),
            ("reunión 3 pm", (0, 900), "reunión"),
            ("gym a las 7 de la mañana", (1, 420), "gym"),
            ("pagar la luz el viernes", (2, 540), "pagar la luz"),
            ("call Ana on wednesday at 5pm", (7, 1020), "call Ana"),
            ("pasado mañana dentista 8:30", (2, 510), "dentista"),
            ("mañana a las 8 de la noche cena", (1, 1200), "cena"),
            ("correr hoy a las 8:00", (1, 480), "correr"),
        ] {
            assert_eq!(when(text, now), Some(((d + at.0) * DAY + at.1, title.into())), "{text}");
        }
        for text in ["comprar pan", "", "en 20 minutos", "leer capítulo 7", "in 0 minutes x"] {
            assert_eq!(when(text, now), None, "{text}");
        }
    }

    #[test]
    fn written_and_read_again() {
        for (text, en) in [("9:05 Dentista", false), ("22:30-1:00 Película", false), ("Vacaciones cada año", false), ("7:00 Gym every week", true)] {
            let (min, len, title, every) = read(text).unwrap();
            assert_eq!(write(&own(20000, min, len, &title, every), en), text);
        }
    }
}
