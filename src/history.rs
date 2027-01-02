//! La caja negra del PC: cada minuto anota cuánto se usó el procesador, la memoria, el disco, internet y la gráfica, y
//! las cinco apps que más gastaron. Un archivo de texto por día en la carpeta de Dockito, y a los treinta días se borra
//! solo. Solo nombres de apps: ni títulos de ventanas ni archivos. Nada sale del PC.

use crate::load::{App, Pc};
use std::{fs, io::Write, path::{Path, PathBuf}};

/// Cuántos días se guardan, con el de hoy.
pub const DAYS: i64 = 30;
const TOP: usize = 5;

#[derive(Clone, Debug, PartialEq)]
pub struct Used {
    pub name: String,
    pub cpu: f32,
    /// En megas.
    pub mem: u32,
    /// KB por segundo.
    pub disk: u32,
    pub gpu: f32,
}

/// Lo que pasó en un rato: desde `span` minutos antes hasta `minute`, que se cuenta desde la medianoche.
#[derive(Clone, Debug, PartialEq)]
pub struct Mark {
    pub minute: u32,
    pub span: u32,
    pub cpu: f32,
    pub mem: f32,
    /// La memoria usada, en megas.
    pub used: u32,
    pub disk: f32,
    /// KB por segundo, bajando y subiendo.
    pub down: u32,
    pub up: u32,
    /// Sin dato si Windows no lo cuenta.
    pub gpu: Option<f32>,
    pub apps: Vec<Used>,
}

/// En qué se fija cada gráfica.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum What {
    Cpu,
    Mem,
    Disk,
    Net,
    Gpu,
}

impl Mark {
    pub fn new(minute: u32, span: u32, pc: &Pc, apps: &[App], name: impl FnMut(&str) -> String) -> Self {
        Self {
            minute, span, cpu: pc.cpu, mem: pc.mem as f32 / pc.all_mem.max(1) as f32 * 100.0, used: (pc.mem >> 20) as u32, disk: pc.disk,
            down: (pc.down / 1024.0) as u32, up: (pc.up / 1024.0) as u32, gpu: pc.gpu, apps: most(apps, name),
        }
    }

    pub fn value(&self, what: What) -> f32 {
        match what {
            What::Cpu => self.cpu,
            What::Mem => self.mem,
            What::Disk => self.disk,
            What::Net => (self.down + self.up) as f32,
            What::Gpu => self.gpu.unwrap_or(0.0),
        }
    }

    /// La que más gastó de eso. De internet no se sabe por app.
    pub fn culprit(&self, what: What) -> Option<&Used> {
        self.apps.iter().filter(|a| a.weight(what) > 0.0).max_by(|a, b| a.weight(what).total_cmp(&b.weight(what)))
    }

    fn line(&self) -> String {
        let gpu = self.gpu.map_or("-".into(), |g| format!("{g:.1}"));
        let mut t = format!("{};{};{:.1};{:.1};{};{:.1};{};{};{gpu}", self.minute, self.span, self.cpu, self.mem, self.used, self.disk, self.down, self.up);
        for a in &self.apps {
            t += &format!("|{};{:.1};{};{};{:.1}", a.name, a.cpu, a.mem, a.disk, a.gpu);
        }
        t + "\n"
    }

    /// Un renglón a medias, por un apagón, se salta.
    fn read(line: &str) -> Option<Self> {
        let mut parts = line.split('|');
        let head: Vec<&str> = parts.next()?.split(';').collect();
        let [minute, span, cpu, mem, used, disk, down, up, gpu] = head[..] else { return None };
        let apps = parts.filter_map(|p| {
            let f: Vec<&str> = p.split(';').collect();
            let [name, cpu, mem, disk, gpu] = f[..] else { return None };
            Some(Used { name: name.into(), cpu: cpu.parse().ok()?, mem: mem.parse().ok()?, disk: disk.parse().ok()?, gpu: gpu.parse().ok()? })
        }).collect();
        Some(Self {
            minute: minute.parse().ok().filter(|m| *m < 1440)?, span: span.parse().ok()?, cpu: cpu.parse().ok()?, mem: mem.parse().ok()?, used: used.parse().ok()?,
            disk: disk.parse().ok()?, down: down.parse().ok()?, up: up.parse().ok()?, gpu: gpu.parse().ok(), apps,
        })
    }
}

impl Used {
    pub fn weight(&self, what: What) -> f32 {
        match what {
            What::Cpu => self.cpu,
            What::Mem => self.mem as f32,
            What::Disk => self.disk as f32,
            What::Gpu => self.gpu,
            What::Net => 0.0,
        }
    }
}

/// La que más gastó de cada cosa, para que ningún pico quede sin culpable, y las de más memoria hasta completar cinco.
fn most(apps: &[App], mut name: impl FnMut(&str) -> String) -> Vec<Used> {
    let mut out: Vec<usize> = vec![];
    let keys: [fn(&App) -> f64; 4] = [|a| a.cpu as f64, |a| a.mem as f64, |a| a.disk as f64, |a| a.gpu as f64];
    for key in keys {
        out.extend((0..apps.len()).filter(|&i| key(&apps[i]) > 0.0).max_by(|&a, &b| key(&apps[a]).total_cmp(&key(&apps[b]))).filter(|i| !out.contains(i)));
    }
    let mut rest: Vec<usize> = (0..apps.len()).filter(|i| !out.contains(i)).collect();
    rest.sort_by_key(|&i| std::cmp::Reverse(apps[i].mem));
    out.extend(rest.into_iter().take(TOP - out.len()));
    out.into_iter().map(|i| {
        let a = &apps[i];
        // Lo que separa los datos no puede ir en un nombre.
        Used { name: name(&a.path).replace([';', '|', '\n', '\r'], " ").chars().take(40).collect(), cpu: a.cpu, mem: (a.mem >> 20) as u32, disk: (a.disk / 1024.0) as u32, gpu: a.gpu }
    }).collect()
}

/// Los momentos más altos de un día, separados media hora.
pub fn peaks(day: &[Mark], what: What, most: usize) -> Vec<usize> {
    let mut all: Vec<usize> = (0..day.len()).filter(|&i| day[i].value(what) > 0.0).collect();
    all.sort_by(|&a, &b| day[b].value(what).total_cmp(&day[a].value(what)));
    let mut out: Vec<usize> = vec![];
    for i in all {
        if out.len() == most {
            break;
        }
        if out.iter().all(|&o| day[o].minute.abs_diff(day[i].minute) >= 30) {
            out.push(i);
        }
    }
    out
}

/// "2027-01-02.txt": el número del día, si es uno de los nuestros.
fn day_of(name: &str) -> Option<i64> {
    let mut f = name.strip_suffix(".txt")?.split('-').map(|n| n.parse::<i64>().ok());
    let (y, m, d) = (f.next()??, f.next()??, f.next()??);
    let day = crate::query::days(y, m, d);
    (f.next().is_none() && crate::query::date(day) == (y, m, d)).then_some(day)
}

fn path(dir: &Path, day: i64) -> PathBuf {
    let (y, m, d) = crate::query::date(day);
    dir.join(format!("{y:04}-{m:02}-{d:02}.txt"))
}

/// Los días guardados, del más viejo al de ahora, y cuánto ocupan en bytes.
pub fn days(dir: &Path) -> (Vec<i64>, u64) {
    let all: Vec<(i64, u64)> = fs::read_dir(dir).into_iter().flatten().flatten().filter_map(|e| Some((day_of(&e.file_name().to_string_lossy())?, e.metadata().map_or(0, |m| m.len())))).collect();
    let mut out: Vec<i64> = all.iter().map(|d| d.0).collect();
    out.sort();
    (out, all.iter().map(|d| d.1).sum())
}

pub fn read(dir: &Path, day: i64) -> Vec<Mark> {
    let mut all: Vec<Mark> = fs::read(path(dir, day)).map(|b| String::from_utf8_lossy(&b).lines().filter_map(Mark::read).collect()).unwrap_or_default();
    // Al cambiar la hora del PC pueden quedar en desorden.
    all.sort_by_key(|m| m.minute);
    all
}

fn write(dir: &Path, day: i64, m: &Mark) {
    let _ = fs::create_dir_all(dir);
    if let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).open(path(dir, day)) {
        let _ = f.write_all(m.line().as_bytes());
    }
}

/// Borra los de hace más de treinta días. Con `all`, todos. Solo toca archivos con nombre de día.
pub fn tidy(dir: &Path, today: i64, all: bool) {
    for day in days(dir).0.into_iter().filter(|d| all || *d <= today - DAYS) {
        let _ = fs::remove_file(path(dir, day));
    }
    if all {
        // Si queda algo ajeno, no se borra.
        let _ = fs::remove_dir(dir);
    }
}

#[cfg(windows)]
pub use live::{Recorder, folder};

#[cfg(windows)]
mod live {
    use super::*;
    use crate::{load::{Meter, called}, shell};
    use std::{collections::HashMap, sync::{Arc, Condvar, Mutex}, time::{Duration, Instant}};
    use windows::Win32::System::{Com::{COINIT_APARTMENTTHREADED, CoInitializeEx}, Threading::{GetCurrentThread, SetThreadPriority, THREAD_MODE_BACKGROUND_BEGIN}};

    pub fn folder() -> PathBuf {
        shell::dir().join("historial")
    }

    #[derive(Default)]
    struct Note {
        over: bool,
        /// Hay un juego: se mide menos y no se pregunta por la gráfica.
        game: bool,
    }

    /// Anota mientras exista. Un hilo que duerme casi todo el tiempo.
    pub struct Recorder(Arc<(Mutex<Note>, Condvar)>);

    /// Cada cuántos minutos se mira en un juego o con batería. Lo gastado entre dos lecturas no se pierde: se promedia.
    const LIGHT: u32 = 5;

    impl Recorder {
        pub fn new() -> Self {
            let note: Arc<(Mutex<Note>, Condvar)> = Default::default();
            let mine = note.clone();
            std::thread::spawn(move || {
                let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
                // Detrás de todo lo demás, también para el disco.
                let _ = unsafe { SetThreadPriority(GetCurrentThread(), THREAD_MODE_BACKGROUND_BEGIN) };
                let mut meter = Meter::new(false);
                let mut names = HashMap::new();
                meter.look(false);
                let (mut last, mut clean) = (Instant::now(), 0);
                loop {
                    let light = mine.0.lock().unwrap().game || shell::battery().is_some_and(|b| !b.1);
                    let span = if light { LIGHT } else { 1 };
                    let wait = Duration::from_secs(span as u64 * 60);
                    let n = mine.1.wait_timeout_while(mine.0.lock().unwrap(), wait, |n| !n.over).unwrap().0;
                    if n.over {
                        return;
                    }
                    meter.skip_gpu = n.game;
                    drop(n);
                    let Some((pc, apps)) = meter.look(false) else { continue };
                    // El PC estuvo dormido: ese promedio no dice nada.
                    if std::mem::replace(&mut last, Instant::now()).elapsed() > wait + Duration::from_secs(90) {
                        continue;
                    }
                    let now = shell::minute();
                    let (day, minute) = (now.div_euclid(1440), now.rem_euclid(1440) as u32);
                    let mark = Mark::new(minute, span, &pc, &apps, |p| names.entry(p.to_string()).or_insert_with(|| called(p)).clone());
                    write(&folder(), day, &mark);
                    if clean != day {
                        clean = day;
                        names.clear();
                        tidy(&folder(), day, false);
                    }
                }
            });
            Self(note)
        }

        pub fn game(&self, on: bool) {
            self.0.0.lock().unwrap().game = on;
        }
    }

    /// Cuánto cuesta anotar: `cargo test -- --ignored --nocapture what_it_costs`.
    #[cfg(test)]
    #[test]
    #[ignore]
    fn what_it_costs() {
        use windows::Win32::{Foundation::FILETIME, System::Threading::GetProcessTimes};
        let spent = || unsafe {
            let mut t = [FILETIME::default(); 4];
            let [a, b, k, u] = &mut t;
            let _ = GetProcessTimes(windows::Win32::System::Threading::GetCurrentProcess(), a, b, k, u);
            (k.dwLowDateTime as u64 + u.dwLowDateTime as u64) as f64 / 10_000.0
        };
        let mut meter = Meter::new(false);
        let n = crate::lean::procs().len();
        meter.look(false);
        let before = spent();
        for _ in 0..30 {
            std::thread::sleep(Duration::from_millis(60));
            let (pc, apps) = meter.look(false).unwrap();
            std::hint::black_box(Mark::new(1, 1, &pc, &apps, |p| p.into()).line());
        }
        println!("{n} procesos: {:.1} ms de procesador por anotación", (spent() - before) / 30.0);
    }

    impl Drop for Recorder {
        fn drop(&mut self) {
            self.0.0.lock().unwrap().over = true;
            self.0.1.notify_all();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(path: &str, cpu: f32, gigas: u64, disk: f32, gpu: f32) -> App {
        App { path: path.into(), pids: vec![1], shown: true, system: false, cpu, mem: gigas << 30, disk, gpu, links: 0 }
    }

    fn mark(minute: u32, cpu: f32) -> Mark {
        let apps = [app("Chrome", 5.0, 6, 0.0, 1.0), app("Juego", cpu, 4, 0.0, 90.0), app("Copia;rara|", 1.0, 0, 9e6, 0.0), app("A", 0.0, 1, 0.0, 0.0), app("B", 0.0, 2, 0.0, 0.0), app("C", 0.0, 3, 0.0, 0.0)];
        let pc = Pc { cpu, mem: 12 << 30, all_mem: 16 << 30, disk: 40.0, down: 2e6, up: 1e5, gpu: Some(91.0), ..Default::default() };
        Mark::new(minute, 1, &pc, &apps, |p| p.into())
    }

    #[test]
    fn every_peak_has_someone_to_blame() {
        let m = mark(1240, 80.0);
        assert_eq!(m.apps.len(), TOP);
        let who = |w| m.culprit(w).map(|a| a.name.as_str());
        assert_eq!((who(What::Cpu), who(What::Mem), who(What::Disk), who(What::Gpu), who(What::Net)), (Some("Juego"), Some("Chrome"), Some("Copia rara "), Some("Juego"), None));
        // Lo que se escribe se lee igual, y un renglón cortado se salta.
        assert_eq!(Mark::read(m.line().trim_end()), Some(m.clone()));
        assert_eq!((Mark::read("12;1;3"), Mark::read(""), Mark::read("9999;1;1;1;1;1;1;1;-")), (None, None, None));
        assert_eq!(Mark::read("9;5;1;1;1;1;1;1;-").unwrap().gpu, None);
    }

    #[test]
    fn peaks_are_apart() {
        let day: Vec<Mark> = (0..200).map(|i| mark(i, match i { 50 => 99.0, 51 => 98.0, 120 => 90.0, _ => 5.0 })).collect();
        assert_eq!(peaks(&day, What::Cpu, 2), [50, 120]);
    }

    /// Treinta días enteros: cuánto ocupan, que se lean, y que se borren los viejos y nada más.
    #[test]
    fn a_month_is_small_and_goes_away() {
        let dir = std::env::temp_dir().join(format!("dockito-historial-{}", std::process::id()));
        let today = crate::query::days(2027, 1, 31);
        for day in [today - 31, today - 30, today - 29, today] {
            let all: String = (0..1440).map(|i| mark(i, 23.4).line()).collect();
            fs::create_dir_all(&dir).unwrap();
            fs::write(path(&dir, day), all).unwrap();
        }
        fs::write(dir.join("mio.txt"), "x").unwrap();
        let (all, size) = days(&dir);
        let month = size / 4 * 30;
        println!("30 días: {} KB", month / 1024);
        assert!(all.len() == 4 && month < 10 << 20 && read(&dir, today).len() == 1440, "{month}");
        tidy(&dir, today, false);
        assert_eq!(days(&dir).0, [today - 29, today]);
        write(&dir, today + 1, &mark(0, 1.0));
        assert_eq!(read(&dir, today + 1).len(), 1);
        tidy(&dir, today, true);
        assert!(days(&dir).0.is_empty() && dir.join("mio.txt").exists());
        let _ = fs::remove_dir_all(dir);
    }
}
