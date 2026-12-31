//! Dockito-Z: los componentes del PC a detalle. Lee lo que ya cuentan el procesador, la BIOS y Windows, sin
//! controlador propio ni permisos de administrador; por eso no hay voltaje del procesador ni latencias de la RAM.
//! Nada de esto queda en memoria al salir de la página.

use crate::lang::tr;

/// Nombre y dato. Sin dato, es un título.
pub type Line = (String, String);

fn row(out: &mut Vec<Line>, name: &str, value: impl Into<String>) {
    let value = value.into();
    if !value.is_empty() {
        out.push((name.into(), value));
    }
}

/// Una ficha de la BIOS (SMBIOS): sus bytes y sus textos. Pedir de más da cero.
struct Card<'a> {
    kind: u8,
    data: &'a [u8],
    texts: &'a [u8],
}

fn cards(raw: &[u8]) -> Vec<Card<'_>> {
    // Los primeros ocho bytes los pone Windows: la versión y el largo.
    let (mut rest, mut out) = (raw.get(8..).unwrap_or_default(), vec![]);
    while rest.len() > 4 && rest[1] >= 4 && rest.len() > rest[1] as usize {
        let (data, tail) = rest.split_at(rest[1] as usize);
        let end = tail.windows(2).position(|w| w == [0, 0]).unwrap_or(tail.len());
        out.push(Card { kind: data[0], data, texts: &tail[..end] });
        rest = tail.get(end + 2..).unwrap_or_default();
    }
    out
}

impl Card<'_> {
    fn num(&self, at: usize, bytes: usize) -> u64 {
        self.data.get(at..at + bytes).map_or(0, |b| b.iter().rev().fold(0, |n, b| n << 8 | *b as u64))
    }

    /// El texto al que apunta ese byte; vacío si el fabricante no lo llenó.
    fn text(&self, at: usize) -> String {
        let Some(n) = (self.num(at, 1) as usize).checked_sub(1) else { return String::new() };
        let t = self.texts.split(|b| *b == 0).nth(n).map(|t| String::from_utf8_lossy(t).trim().to_string()).unwrap_or_default();
        const EMPTY: [&str; 14] = ["to be filled by o.e.m.", "default string", "not specified", "not provided", "none", "unknown", "undefined", "system manufacturer", "system product name", "system version", "n/a", "o.e.m.", "empty", "x.x"];
        let low = t.to_lowercase();
        if EMPTY.contains(&low.as_str()) || low.chars().all(|c| c == '0' || c == ' ') { String::new() } else { t }
    }
}

/// Un módulo de memoria, en MB y en millones de transferencias por segundo.
struct Module {
    size: u64,
    slot: String,
    kind: &'static str,
    form: &'static str,
    speed: u64,
    now: u64,
    volts: u64,
    ranks: u64,
    maker: String,
    part: String,
}

fn modules(cards: &[Card]) -> Vec<Module> {
    cards.iter().filter(|c| c.kind == 17).map(|c| {
        let size = match c.num(0x0c, 2) {
            0 | 0xffff => 0,
            0x7fff => c.num(0x1c, 4) & 0x7fff_ffff,
            n if n & 0x8000 != 0 => (n & 0x7fff) / 1024,
            n => n,
        };
        let speed = |short, long| match c.num(short, 2) { 0xffff => c.num(long, 4), n => n };
        Module {
            size,
            slot: Some(c.text(0x10)).filter(|t| !t.is_empty()).unwrap_or_else(|| c.text(0x11)),
            kind: match c.num(0x12, 1) { 0x12 => "DDR", 0x13 => "DDR2", 0x18 => "DDR3", 0x1a => "DDR4", 0x1d => "LPDDR3", 0x1e => "LPDDR4", 0x22 => "DDR5", 0x23 => "LPDDR5", _ => "" },
            form: match c.num(0x0e, 1) { 0x09 => "DIMM", 0x0d => "SO-DIMM", 0x05 | 0x0b => tr("soldada", "soldered"), _ => "" },
            speed: speed(0x15, 0x54),
            now: speed(0x20, 0x58),
            volts: c.num(0x26, 2),
            ranks: c.num(0x1b, 1) & 15,
            maker: c.text(0x17),
            part: c.text(0x1a),
        }
    }).collect()
}

fn size(mb: u64) -> String {
    crate::query::bytes(mb << 20)
}

fn memory(cards: &[Card]) -> Vec<Line> {
    let (all, mut out) = (modules(cards), vec![]);
    let used: Vec<_> = all.iter().filter(|m| m.size > 0).collect();
    let Some(one) = used.first() else { return out };
    let (en_slots, rate) = (all.len(), |n: u64| if n > 0 { format!("{n} MT/s") } else { String::new() });
    row(&mut out, tr("Instalada", "Installed"), size(used.iter().map(|m| m.size).sum()));
    row(&mut out, tr("Tipo", "Type"), one.kind);
    row(&mut out, tr("Velocidad", "Speed"), rate(used.iter().map(|m| if m.now > 0 { m.now } else { m.speed }).min().unwrap_or(0)));
    row(&mut out, tr("Ranuras", "Slots"), say!("{} de {} en uso", "{} of {} in use", used.len(), en_slots));
    let most: u64 = cards.iter().filter(|c| c.kind == 16 && c.num(5, 1) == 3).map(|c| match c.num(7, 4) { 0x8000_0000 => c.num(0x0f, 8) >> 20, kb => kb >> 10 }).sum();
    // Hay placas que declaran un máximo menor que lo que ya tienen puesto.
    if most >= used.iter().map(|m| m.size).sum() {
        row(&mut out, tr("Máximo de la placa", "Board maximum"), size(most));
    }
    for m in used {
        out.push((if m.slot.is_empty() { size(m.size) } else { format!("{} · {}", m.slot, size(m.size)) }, String::new()));
        row(&mut out, tr("Fabricante", "Manufacturer"), &*m.maker);
        row(&mut out, tr("Modelo", "Part number"), &*m.part);
        row(&mut out, tr("Tipo", "Type"), format!("{} {}", m.kind, m.form).trim());
        row(&mut out, tr("Velocidad que anuncia", "Rated speed"), rate(m.speed));
        row(&mut out, tr("Velocidad puesta", "Configured speed"), rate(m.now));
        if m.volts > 0 {
            row(&mut out, tr("Voltaje", "Voltage"), crate::lang::decimals(format!("{:.2} V", m.volts as f32 / 1000.0)));
        }
        if m.ranks > 0 {
            row(&mut out, tr("Rangos", "Ranks"), m.ranks.to_string());
        }
    }
    out
}

fn board(cards: &[Card]) -> Vec<Line> {
    let mut out = vec![];
    let mut part = |kind: u8, title: &str, fields: &[(&str, usize)]| {
        let Some(c) = cards.iter().find(|c| c.kind == kind) else { return };
        let from = out.len();
        fields.iter().for_each(|(name, at)| row(&mut out, name, c.text(*at)));
        if out.len() > from {
            out.insert(from, (title.into(), String::new()));
        }
    };
    let (maker, model, version) = (tr("Fabricante", "Manufacturer"), tr("Modelo", "Model"), tr("Versión", "Version"));
    part(2, tr("Placa base", "Motherboard"), &[(maker, 4), (model, 5), (version, 6)]);
    part(0, "BIOS", &[(maker, 4), (version, 5), (tr("Fecha", "Date"), 8)]);
    part(1, tr("Equipo", "Computer"), &[(maker, 4), (model, 5), (version, 6)]);
    let slots: Vec<_> = cards.iter().filter(|c| c.kind == 9 && !c.text(4).is_empty()).collect();
    if !slots.is_empty() {
        out.push((tr("Ranuras de expansión", "Expansion slots").into(), String::new()));
    }
    for c in slots {
        row(&mut out, &c.text(4), match c.num(7, 1) { 3 => tr("Libre", "Free"), 4 => tr("En uso", "In use"), _ => "—" });
    }
    out
}

/// La generación, por marca, familia y modelo. Si no está en la lista no se adivina.
fn breed(intel: bool, family: u32, model: u32) -> &'static str {
    match (intel, family, model) {
        (true, 6, 0x2a | 0x2d) => "Sandy Bridge",
        (true, 6, 0x3a | 0x3e) => "Ivy Bridge",
        (true, 6, 0x3c | 0x3f | 0x45 | 0x46) => "Haswell",
        (true, 6, 0x3d | 0x47 | 0x4f | 0x56) => "Broadwell",
        (true, 6, 0x4e | 0x5e) => "Skylake",
        (true, 6, 0x8e | 0x9e) => "Kaby Lake / Coffee Lake",
        (true, 6, 0xa5 | 0xa6) => "Comet Lake",
        (true, 6, 0x7d | 0x7e) => "Ice Lake",
        (true, 6, 0x8c | 0x8d) => "Tiger Lake",
        (true, 6, 0xa7) => "Rocket Lake",
        (true, 6, 0x97 | 0x9a) => "Alder Lake",
        (true, 6, 0xb7 | 0xba | 0xbf) => "Raptor Lake",
        (true, 6, 0xaa) => "Meteor Lake",
        (true, 6, 0xc5 | 0xc6) => "Arrow Lake",
        (true, 6, 0xbd) => "Lunar Lake",
        (false, 0x17, 0x01 | 0x11 | 0x20) => "Zen",
        (false, 0x17, 0x08 | 0x18) => "Zen+",
        (false, 0x17, 0x31 | 0x47 | 0x60 | 0x68 | 0x71 | 0x90 | 0xa0) => "Zen 2",
        (false, 0x19, 0x01 | 0x08 | 0x21 | 0x50) => "Zen 3",
        (false, 0x19, 0x40..=0x4f) => "Zen 3+",
        (false, 0x19, 0x11 | 0x18 | 0x60..=0x7f) => "Zen 4",
        (false, 0x1a, _) => "Zen 5",
        _ => "",
    }
}

/// Familia, modelo y revisión, como los escribe el fabricante.
fn signature(eax: u32) -> (u32, u32, u32) {
    let (family, model) = (eax >> 8 & 15, eax >> 4 & 15);
    (
        if family == 15 { family + (eax >> 20 & 255) } else { family },
        if family == 6 || family == 15 { model | (eax >> 16 & 15) << 4 } else { model },
        eax & 15,
    )
}

#[cfg(target_arch = "x86_64")]
#[allow(unused_unsafe)]
fn chip() -> Vec<Line> {
    use std::arch::x86_64::{__cpuid, __cpuid_count};
    let (zero, one, more) = unsafe { (__cpuid(0), __cpuid(1), __cpuid(0x8000_0000).eax) };
    let seven = if zero.eax >= 7 { unsafe { __cpuid_count(7, 0) }.ebx } else { 0 };
    let maker: Vec<u8> = [zero.ebx, zero.edx, zero.ecx].iter().flat_map(|r| r.to_le_bytes()).collect();
    let (intel, amd) = (maker == b"GenuineIntel", maker == b"AuthenticAMD");
    let (family, model, step) = signature(one.eax);
    let mut out = vec![];
    row(&mut out, tr("Fabricante", "Manufacturer"), if intel { "Intel" } else if amd { "AMD" } else { std::str::from_utf8(&maker).unwrap_or("") });
    if intel || amd {
        row(&mut out, tr("Generación", "Generation"), breed(intel, family, model));
    }
    row(&mut out, tr("Familia, modelo, revisión", "Family, model, stepping"), format!("{family:X} · {model:X} · {step:X}"));
    let on = |list: &[(&str, u32, u32)]| list.iter().filter(|(_, r, bit)| r >> bit & 1 == 1).map(|l| l.0).collect::<Vec<_>>().join(" · ");
    let sse4a = if more >= 0x8000_0001 { unsafe { __cpuid(0x8000_0001) }.ecx } else { 0 };
    row(&mut out, tr("Instrucciones", "Instructions"), on(&[("SSE4.2", one.ecx, 20), ("AVX", one.ecx, 28), ("AVX2", seven, 5), ("AVX-512", seven, 16), ("FMA3", one.ecx, 12), ("AES", one.ecx, 25), ("SHA", seven, 29)]));
    let tricks = on(&[("VT-x", if intel { one.ecx } else { 0 }, 5), ("AMD-V", if amd { sse4a } else { 0 }, 2)]);
    row(&mut out, tr("Virtualización", "Virtualization"), tricks);
    out
}

#[cfg(not(target_arch = "x86_64"))]
fn chip() -> Vec<Line> {
    vec![]
}

/// Todo, para pegarlo en un chat o en un foro.
pub fn report(pages: &[Vec<Line>]) -> String {
    let mut out = String::from("Dockito-Z\r\n");
    for (page, title) in pages.iter().zip(titles()) {
        out += &format!("\r\n=== {title} ===\r\n");
        for (name, value) in page {
            out += &if value.is_empty() { format!("{name}\r\n") } else { format!("  {name}: {value}\r\n") };
        }
    }
    out
}

pub const PAGES: usize = 5;

pub fn titles() -> [&'static str; PAGES] {
    [tr("Procesador", "Processor"), tr("Placa", "Board"), tr("Memoria", "Memory"), tr("Gráfica", "Graphics"), tr("Discos", "Disks")]
}

#[cfg(windows)]
pub use live::Specs;

#[cfg(windows)]
mod live {
    use super::*;
    use crate::{pc, query, shell::{self, wide}};
    use std::{sync::{Arc, Mutex, atomic::{AtomicUsize, Ordering::Relaxed}}, time::Duration};
    use windows::{
        Wdk::Graphics::Direct3D::*,
        Win32::{
            Devices::Display::*, Foundation::*,
            Storage::FileSystem::*,
            System::{IO::DeviceIoControl, Ioctl::*, LibraryLoader::*, Performance::*, Registry::*, SystemInformation::*, Threading::{IsProcessorFeaturePresent, PF_VIRT_FIRMWARE_ENABLED}},
            UI::WindowsAndMessaging::{IsIconic, PostMessageW},
        },
        core::*,
    };

    pub struct Specs {
        /// Procesador, placa, memoria, gráfica y discos.
        pub pages: Mutex<[Vec<Line>; PAGES]>,
        /// La que se está viendo: las otras no se vuelven a medir.
        pub page: AtomicUsize,
        pub copied: std::sync::atomic::AtomicBool,
    }

    impl Specs {
        /// Un hilo que lee todo una vez y después, cada segundo, lo que cambia. Termina al soltar `Specs`.
        pub fn new(hwnd: HWND, msg: u32) -> Arc<Self> {
            let all = Arc::new(Self { pages: Default::default(), page: AtomicUsize::new(0), copied: Default::default() });
            let (weak, hwnd) = (Arc::downgrade(&all), hwnd.0 as isize);
            std::thread::spawn(move || {
                let hwnd = HWND(hwnd as *mut _);
                let raw = firmware();
                let cards = cards(&raw);
                let fixed = [processor(&cards), machine(&cards), memory(&cards), vec![], disks()];
                let (mut meter, screens) = (Meter::new(), screens());
                let mut first = true;
                loop {
                    let Some(s) = weak.upgrade() else { return };
                    if first || !unsafe { IsIconic(hwnd) }.as_bool() {
                        for page in (0..PAGES).filter(|p| first || *p == s.page.load(Relaxed)) {
                            let new = match page {
                                0 => {
                                    let (top, cores) = meter.look();
                                    top.into_iter().chain(fixed[0].iter().cloned()).chain(cores).collect()
                                }
                                2 => free().into_iter().chain(fixed[2].iter().cloned()).collect(),
                                3 => graphics().into_iter().chain(screens.iter().cloned()).collect(),
                                _ if !first => continue,
                                p => fixed[p].clone(),
                            };
                            s.pages.lock().unwrap()[page] = new;
                        }
                        first = false;
                        let _ = unsafe { PostMessageW(Some(hwnd), msg, WPARAM(0), LPARAM(0)) };
                    }
                    drop(s);
                    std::thread::sleep(Duration::from_secs(1));
                }
            });
            all
        }
    }

    fn firmware() -> Vec<u8> {
        if let Ok(b) = std::fs::read(shell::dir().join("bios.bin")) { return b; }
        let kind = FIRMWARE_TABLE_PROVIDER(u32::from_be_bytes(*b"RSMB"));
        let mut raw = vec![0; unsafe { GetSystemFirmwareTable(kind, 0, None) } as usize];
        let n = unsafe { GetSystemFirmwareTable(kind, 0, Some(&mut raw)) } as usize;
        raw.truncate(n);
        raw
    }

    const CPU: &str = r"HARDWARE\DESCRIPTION\System\CentralProcessor\";

    /// La velocidad de fábrica de cada hilo, en MHz.
    fn base(i: usize) -> f32 {
        let key = wide(&format!("{CPU}{i}"));
        let (mut v, mut n) = (0u32, 4u32);
        let _ = unsafe { RegGetValueW(HKEY_LOCAL_MACHINE, PCWSTR(key.as_ptr()), w!("~MHz"), RRF_RT_REG_DWORD, None, Some((&raw mut v).cast()), Some(&mut n)) };
        v as f32
    }

    fn ghz(mhz: f32) -> String {
        crate::lang::decimals(format!("{:.2} GHz", mhz / 1000.0))
    }

    fn processor(cards: &[Card]) -> Vec<Line> {
        let mut out = vec![];
        row(&mut out, tr("Nombre", "Name"), pc::text(w!(r"HARDWARE\DESCRIPTION\System\CentralProcessor\0"), w!("ProcessorNameString")));
        out.extend(chip());
        let socket = cards.iter().find(|c| c.kind == 4);
        row(&mut out, tr("Zócalo", "Socket"), socket.map_or(String::new(), |c| c.text(4)));
        // Los datos vienen uno tras otro, cada uno con su largo.
        let mut n = 0;
        let _ = unsafe { GetLogicalProcessorInformationEx(RelationAll, None, &mut n) };
        let mut raw = vec![0u64; n as usize / 8 + 1];
        let (mut cores, mut threads, mut classes, mut caches) = (0, 0, vec![], std::collections::BTreeMap::new());
        if unsafe { GetLogicalProcessorInformationEx(RelationAll, Some(raw.as_mut_ptr().cast()), &mut n) }.is_ok() {
            let mut at = 0;
            while at + 8 <= n as usize {
                let i = unsafe { &*raw.as_ptr().byte_add(at).cast::<SYSTEM_LOGICAL_PROCESSOR_INFORMATION_EX>() };
                if i.Relationship == RelationProcessorCore {
                    let p = unsafe { &i.Anonymous.Processor };
                    cores += 1;
                    threads += p.GroupMask[0].Mask.count_ones();
                    classes.push(p.EfficiencyClass);
                } else if i.Relationship == RelationCache {
                    let c = unsafe { &i.Anonymous.Cache };
                    *caches.entry((c.Level, c.Type.0, std::cmp::Reverse(c.CacheSize))).or_insert(0) += 1;
                }
                at += (i.Size as usize).max(8);
            }
        }
        let fast = classes.iter().filter(|c| Some(*c) == classes.iter().max()).count();
        row(&mut out, tr("Núcleos", "Cores"), if fast < cores { say!("{cores} ({fast} de rendimiento, {} de eficiencia)", "{cores} ({fast} performance, {} efficiency)", cores - fast) } else { cores.to_string() });
        row(&mut out, tr("Hilos", "Threads"), threads.to_string());
        row(&mut out, tr("Velocidad base", "Base speed"), ghz(base(0)));
        for (level, kind, name) in [(1, CacheData.0, tr("Caché L1 de datos", "L1 data cache")), (1, CacheInstruction.0, tr("Caché L1 de instrucciones", "L1 instruction cache")), (2, CacheUnified.0, tr("Caché L2", "L2 cache")), (3, CacheUnified.0, tr("Caché L3", "L3 cache"))] {
            let all: Vec<_> = caches.iter().filter(|(k, _)| (k.0, k.1) == (level, kind)).map(|(k, n)| if *n > 1 { format!("{n} × {}", query::bytes(k.2.0 as u64)) } else { query::bytes(k.2.0 as u64) }).collect();
            row(&mut out, name, all.join(" + "));
        }
        if let Some(v) = out.iter_mut().find(|l| l.0 == tr("Virtualización", "Virtualization")) {
            // Con Hyper-V andando, Windows contesta que no aunque esté encendida.
            let on = unsafe { IsProcessorFeaturePresent(PF_VIRT_FIRMWARE_ENABLED) }.as_bool() || hosted();
            v.1 += if on { tr(", encendida", ", on") } else { tr(", apagada en la BIOS", ", off in the BIOS") };
        }
        out
    }

    #[allow(unused_unsafe)]
    fn hosted() -> bool {
        #[cfg(target_arch = "x86_64")]
        return unsafe { std::arch::x86_64::__cpuid(1) }.ecx >> 31 == 1;
        #[cfg(not(target_arch = "x86_64"))]
        false
    }

    fn machine(cards: &[Card]) -> Vec<Line> {
        let mut out = board(cards);
        out.push((tr("Arranque", "Startup").into(), String::new()));
        let mut kind = FIRMWARE_TYPE::default();
        let _ = unsafe { GetFirmwareType(&mut kind) };
        row(&mut out, tr("Modo", "Mode"), if kind == FirmwareTypeUefi { "UEFI" } else { tr("BIOS antigua", "Legacy BIOS") });
        let (mut on, mut n) = (0u32, 4u32);
        let r = unsafe { RegGetValueW(HKEY_LOCAL_MACHINE, w!(r"SYSTEM\CurrentControlSet\Control\SecureBoot\State"), w!("UEFISecureBootEnabled"), RRF_RT_REG_DWORD, None, Some((&raw mut on).cast()), Some(&mut n)) };
        row(&mut out, tr("Arranque seguro", "Secure Boot"), if r == ERROR_SUCCESS && on == 1 { tr("Encendido", "On") } else { tr("Apagado", "Off") });
        out
    }

    fn free() -> Vec<Line> {
        let mut out = vec![];
        if let Some((left, all)) = pc::memory() {
            row(&mut out, tr("En uso ahora", "In use now"), say!("{} de {} ({} %)", "{} of {} ({}%)", query::bytes(all - left), query::bytes(all), (all - left) * 100 / all));
        }
        out
    }

    /// Velocidad y uso de cada hilo, con los contadores de Windows. Su biblioteca se carga aquí y se suelta
    /// al salir: el dock no se queda con ella en memoria.
    struct Meter {
        dll: HMODULE,
        query: PDH_HQUERY,
        speed: PDH_HCOUNTER,
        used: PDH_HCOUNTER,
        base: Vec<f32>,
    }

    type Open = unsafe extern "system" fn(PCWSTR, usize, *mut PDH_HQUERY) -> u32;
    type Add = unsafe extern "system" fn(PDH_HQUERY, PCWSTR, usize, *mut PDH_HCOUNTER) -> u32;
    type One = unsafe extern "system" fn(PDH_HQUERY) -> u32;
    type Read = unsafe extern "system" fn(PDH_HCOUNTER, PDH_FMT, *mut u32, *mut u32, *mut PDH_FMT_COUNTERVALUE_ITEM_W) -> u32;
    /// Con decimales y sin tope: a más de su velocidad base, un hilo pasa del 100 %.
    const PLAIN: PDH_FMT = PDH_FMT(0x200 | 0x8000);

    impl Meter {
        fn new() -> Self {
            let dll = unsafe { LoadLibraryExW(w!("pdh.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32) }.unwrap_or_default();
            let mut m = Self { dll, query: Default::default(), speed: Default::default(), used: Default::default(), base: vec![] };
            if let (Some(open), Some(add), Some(collect)) = (m.api::<Open>(s!("PdhOpenQueryW")), m.api::<Add>(s!("PdhAddEnglishCounterW")), m.api::<One>(s!("PdhCollectQueryData"))) {
                unsafe {
                    if open(PCWSTR::null(), 0, &mut m.query) == 0 {
                        add(m.query, w!(r"\Processor Information(*)\% Processor Performance"), 0, &mut m.speed);
                        add(m.query, w!(r"\Processor Information(*)\% Processor Time"), 0, &mut m.used);
                        // Son promedios entre dos lecturas: esta es la primera.
                        collect(m.query);
                        std::thread::sleep(Duration::from_millis(200));
                    }
                }
            }
            m
        }

        fn api<T: Copy>(&self, name: PCSTR) -> Option<T> {
            if self.dll.is_invalid() {
                return None;
            }
            // `T` es siempre un puntero a función, del mismo tamaño.
            unsafe { GetProcAddress(self.dll, name).map(|f| std::mem::transmute_copy(&f)) }
        }

        /// Solo los hilos, en orden: los nombres son "grupo,hilo" y hay además totales.
        fn read(&self, c: PDH_HCOUNTER) -> Vec<f32> {
            let Some(read) = self.api::<Read>(s!("PdhGetFormattedCounterArrayW")).filter(|_| !c.is_invalid()) else { return vec![] };
            let (mut size, mut n) = (0, 0);
            unsafe { read(c, PLAIN, &mut size, &mut n, std::ptr::null_mut()) };
            let mut raw = vec![0u64; size as usize / 8 + 1];
            if size == 0 || unsafe { read(c, PLAIN, &mut size, &mut n, raw.as_mut_ptr().cast()) } != 0 {
                return vec![];
            }
            let all = unsafe { std::slice::from_raw_parts(raw.as_ptr().cast::<PDH_FMT_COUNTERVALUE_ITEM_W>(), n as usize) };
            let mut out: Vec<((u32, u32), f32)> = all.iter().filter_map(|i| {
                let name = unsafe { i.szName.to_string() }.ok()?;
                let (g, t) = name.split_once(',')?;
                Some(((g.parse().ok()?, t.parse().ok()?), unsafe { i.FmtValue.Anonymous.doubleValue } as f32))
            }).collect();
            out.sort_by_key(|o| o.0);
            out.into_iter().map(|o| o.1).collect()
        }

        fn look(&mut self) -> (Vec<Line>, Vec<Line>) {
            let (mut top, mut cores) = (vec![], vec![]);
            let Some(collect) = self.api::<One>(s!("PdhCollectQueryData")).filter(|_| !self.query.is_invalid()) else { return (top, cores) };
            unsafe { collect(self.query) };
            let (speed, used) = (self.read(self.speed), self.read(self.used));
            if self.base.len() != speed.len() {
                self.base = (0..speed.len()).map(base).collect();
            }
            let now: Vec<f32> = speed.iter().zip(&self.base).map(|(s, b)| s * b / 100.0).collect();
            let Some((best, most)) = now.iter().copied().enumerate().max_by(|a, b| a.1.total_cmp(&b.1)).filter(|b| b.1 > 0.0) else { return (top, cores) };
            let part = |v: f32| say!("{:.0} %", "{:.0}%", v.clamp(0.0, 100.0));
            row(&mut top, tr("Velocidad ahora", "Speed now"), say!("{} de promedio, {} el más rápido", "{} average, {} fastest", ghz(now.iter().sum::<f32>() / now.len() as f32), ghz(most)));
            if !used.is_empty() {
                row(&mut top, tr("Uso", "Usage"), part(used.iter().sum::<f32>() / used.len() as f32));
            }
            cores.push((tr("Hilo por hilo", "Thread by thread").into(), String::new()));
            for (i, v) in now.iter().enumerate() {
                row(&mut cores, &format!("{} {i}{}", tr("Hilo", "Thread"), if i == best { " ★" } else { "" }), format!("{} · {}", ghz(*v), part(used.get(i).copied().unwrap_or(0.0))));
            }
            (top, cores)
        }
    }

    impl Drop for Meter {
        fn drop(&mut self) {
            if let Some(close) = self.api::<One>(s!("PdhCloseQuery")).filter(|_| !self.query.is_invalid()) {
                unsafe { close(self.query) };
            }
            if !self.dll.is_invalid() {
                let _ = unsafe { FreeLibrary(self.dll) };
            }
        }
    }

    /// Lo que el controlador de la tarjeta le cuenta a Windows; lo mismo que ve el Administrador de tareas.
    fn ask<T: Default>(adapter: u32, what: KMTQUERYADAPTERINFOTYPE) -> Option<T> {
        let mut out = T::default();
        let mut q = D3DKMT_QUERYADAPTERINFO { hAdapter: adapter, Type: what, pPrivateDriverData: (&raw mut out).cast(), PrivateDriverDataSize: size_of::<T>() as u32 };
        unsafe { D3DKMTQueryAdapterInfo(&mut q) }.is_ok().then_some(out)
    }

    /// Versión y fecha del controlador, buscándolo por el nombre de la tarjeta.
    fn driver(name: &str) -> (String, String) {
        (0..32).find_map(|i| {
            let key = wide(&format!(r"SYSTEM\CurrentControlSet\Control\Class\{{4d36e968-e325-11ce-bfc1-08002be10318}}\{i:04}"));
            let get = |n| pc::text(PCWSTR(key.as_ptr()), n);
            (get(w!("DriverDesc")) == name).then(|| (get(w!("DriverVersion")), get(w!("DriverDate"))))
        }).unwrap_or_default()
    }

    fn graphics() -> Vec<Line> {
        let mut out = vec![];
        // Se le pregunta directo al núcleo de Windows: Direct3D cargaría en el dock el controlador entero.
        let mut q = D3DKMT_ENUMADAPTERS2::default();
        let _ = unsafe { D3DKMTEnumAdapters2(&mut q) };
        let mut all = vec![D3DKMT_ADAPTERINFO::default(); q.NumAdapters as usize];
        q.pAdapters = all.as_mut_ptr();
        if unsafe { D3DKMTEnumAdapters2(&mut q) }.is_err() {
            return out;
        }
        all.truncate(q.NumAdapters as usize);
        let fake = |a: &D3DKMT_ADAPTERINFO| ask::<D3DKMT_ADAPTERTYPE>(a.hAdapter, KMTQAITYPE_ADAPTERTYPE).is_some_and(|t| unsafe { t.Anonymous.Value } & 4 != 0);
        // La de mentira, que dibuja con el procesador, solo si no hay otra.
        let real = all.iter().any(|a| !fake(a));
        for a in &all {
            if !(real && fake(a)) {
                let i = ask::<D3DKMT_ADAPTERREGISTRYINFO>(a.hAdapter, KMTQAITYPE_ADAPTERREGISTRYINFO).unwrap_or_default();
                let mut name = ask::<D3DKMT_DRIVER_DESCRIPTION>(a.hAdapter, KMTQAITYPE_DRIVER_DESCRIPTION).map_or(String::new(), |d| shell::text_of(&d.DriverDescription));
                if name.is_empty() {
                    name = shell::text_of(&i.AdapterString);
                }
                out.push((if name.is_empty() { tr("Tarjeta gráfica", "Graphics card").into() } else { name.clone() }, String::new()));
                let mhz = |hz: u64| format!("{} MHz", hz / 1_000_000);
                if let Some(p) = ask::<D3DKMT_ADAPTER_PERFDATA>(a.hAdapter, KMTQAITYPE_ADAPTERPERFDATA) {
                    // Las que no lo saben contestan cero.
                    if p.Temperature > 0 {
                        row(&mut out, tr("Temperatura", "Temperature"), format!("{} °C", p.Temperature / 10));
                    }
                    if p.FanRPM > 0 {
                        row(&mut out, tr("Ventilador", "Fan"), format!("{} RPM", p.FanRPM));
                    }
                    if p.Power > 0 {
                        row(&mut out, tr("Consumo", "Power"), say!("{} % de su límite", "{}% of its limit", p.Power / 10));
                    }
                    if p.MemoryFrequency > 0 {
                        row(&mut out, tr("Velocidad de su memoria", "Memory clock"), mhz(p.MemoryFrequency));
                    }
                }
                if let Some(n) = ask::<D3DKMT_NODE_PERFDATA>(a.hAdapter, KMTQAITYPE_NODEPERFDATA) {
                    if n.Frequency > 0 {
                        row(&mut out, tr("Velocidad", "Core clock"), if n.MaxFrequency > n.Frequency { say!("{} (hasta {})", "{} (up to {})", mhz(n.Frequency), mhz(n.MaxFrequency)) } else { mhz(n.Frequency) });
                    }
                    if n.Voltage > 0 {
                        row(&mut out, tr("Voltaje", "Voltage"), crate::lang::decimals(format!("{:.3} V", n.Voltage as f32 / 1000.0)));
                    }
                }
                if let Some(m) = ask::<D3DKMT_SEGMENTSIZEINFO>(a.hAdapter, KMTQAITYPE_GETSEGMENTSIZE) {
                    if m.DedicatedVideoMemorySize > 0 {
                        row(&mut out, tr("Memoria propia", "Dedicated memory"), query::bytes(m.DedicatedVideoMemorySize));
                    }
                    row(&mut out, tr("Memoria compartida", "Shared memory"), query::bytes(m.SharedSystemMemorySize));
                }
                row(&mut out, tr("BIOS de la tarjeta", "Card BIOS"), shell::text_of(&i.BiosString).trim());
                let (version, date) = driver(&name);
                row(&mut out, tr("Controlador", "Driver"), version);
                row(&mut out, tr("Fecha del controlador", "Driver date"), date);
            }
            let _ = unsafe { D3DKMTCloseAdapter(&D3DKMT_CLOSEADAPTER { hAdapter: a.hAdapter }) };
        }
        out
    }

    fn screens() -> Vec<Line> {
        let (mut out, mut np, mut nm) = (vec![], 0, 0);
        unsafe {
            if GetDisplayConfigBufferSizes(QDC_ONLY_ACTIVE_PATHS, &mut np, &mut nm).is_err() {
                return out;
            }
            let (mut paths, mut modes) = (vec![DISPLAYCONFIG_PATH_INFO::default(); np as usize], vec![DISPLAYCONFIG_MODE_INFO::default(); nm as usize]);
            if QueryDisplayConfig(QDC_ONLY_ACTIVE_PATHS, &mut np, paths.as_mut_ptr(), &mut nm, modes.as_mut_ptr(), None).is_err() {
                return out;
            }
            for p in &paths[..np as usize] {
                let mut t = DISPLAYCONFIG_TARGET_DEVICE_NAME { header: DISPLAYCONFIG_DEVICE_INFO_HEADER { r#type: DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME, size: size_of::<DISPLAYCONFIG_TARGET_DEVICE_NAME>() as u32, adapterId: p.targetInfo.adapterId, id: p.targetInfo.id }, ..Default::default() };
                let _ = DisplayConfigGetDeviceInfo(&mut t.header);
                let name = shell::text_of(&t.monitorFriendlyDeviceName);
                out.push((if name.is_empty() { tr("Pantalla", "Display").into() } else { format!("{}: {name}", tr("Pantalla", "Display")) }, String::new()));
                if let Some(m) = modes.get(p.sourceInfo.Anonymous.modeInfoIdx as usize).filter(|m| m.infoType == DISPLAYCONFIG_MODE_INFO_TYPE_SOURCE) {
                    row(&mut out, tr("Resolución", "Resolution"), format!("{} × {}", m.Anonymous.sourceMode.width, m.Anonymous.sourceMode.height));
                }
                let r = p.targetInfo.refreshRate;
                if r.Denominator > 0 && r.Numerator > 0 {
                    row(&mut out, tr("Frecuencia", "Refresh rate"), format!("{:.0} Hz", r.Numerator as f32 / r.Denominator as f32));
                }
            }
        }
        out
    }

    #[allow(non_upper_case_globals)]
    fn disks() -> Vec<Line> {
        let mut out = vec![];
        for i in 0..16 {
            let path = wide(&format!(r"\\.\PhysicalDrive{i}"));
            // Sin pedir leer ni escribir: preguntar no necesita ser administrador.
            let Ok(h) = (unsafe { CreateFileW(PCWSTR(path.as_ptr()), 0, FILE_SHARE_READ | FILE_SHARE_WRITE, None, OPEN_EXISTING, FILE_FLAGS_AND_ATTRIBUTES(0), None) }) else { continue };
            // De ocho en ocho, para que lo que hay dentro quede alineado.
            let ask = |code: u32, prop: Option<STORAGE_PROPERTY_ID>| {
                let (mut raw, mut n) = (vec![0u64; 128], 0);
                let q = STORAGE_PROPERTY_QUERY { PropertyId: prop.unwrap_or_default(), QueryType: PropertyStandardQuery, ..Default::default() };
                let (q, len) = if prop.is_some() { (Some((&raw const q).cast()), size_of_val(&q) as u32) } else { (None, 0) };
                unsafe { DeviceIoControl(h, code, q, len, Some(raw.as_mut_ptr().cast()), 1024, Some(&mut n), None) }.ok().map(|_| (raw, n as usize))
            };
            if let Some((raw, n)) = ask(IOCTL_STORAGE_QUERY_PROPERTY, Some(StorageDeviceProperty)) {
                let d = unsafe { &*raw.as_ptr().cast::<STORAGE_DEVICE_DESCRIPTOR>() };
                let bytes = unsafe { std::slice::from_raw_parts(raw.as_ptr().cast::<u8>(), n.min(1024)) };
                let text = |at: u32| bytes.get(at as usize..).filter(|_| at > 0).map(|b| String::from_utf8_lossy(b.split(|c| *c == 0).next().unwrap_or_default()).trim().to_string()).unwrap_or_default();
                let bus = match d.BusType { BusTypeNvme => "NVMe", BusTypeSata => "SATA", BusTypeAta => "ATA", BusTypeUsb => "USB", BusTypeScsi => "SCSI", BusTypeSas => "SAS", BusTypeRAID => "RAID", BusTypeSd => "SD", BusTypeMmc => "eMMC", BusTypeVirtual | BusTypeFileBackedVirtual => "Virtual", BusTypeSpaces => "Storage Spaces", _ => "" };
                // En los NVMe, el fabricante es solo "NVMe".
                let name = [text(d.VendorIdOffset), text(d.ProductIdOffset)].into_iter().filter(|t| !t.is_empty() && t != "NVMe").collect::<Vec<_>>().join(" ");
                out.push((if name.is_empty() { say!("Disco {i}", "Disk {i}") } else { name }, String::new()));
                if let Some((g, _)) = ask(IOCTL_DISK_GET_DRIVE_GEOMETRY_EX, None) {
                    row(&mut out, tr("Capacidad", "Capacity"), query::bytes(unsafe { &*g.as_ptr().cast::<DISK_GEOMETRY_EX>() }.DiskSize as u64));
                }
                let spins = ask(IOCTL_STORAGE_QUERY_PROPERTY, Some(StorageDeviceSeekPenaltyProperty)).map(|(p, _)| unsafe { &*p.as_ptr().cast::<DEVICE_SEEK_PENALTY_DESCRIPTOR>() }.IncursSeekPenalty);
                row(&mut out, tr("Tipo", "Type"), match spins { Some(true) => tr("Disco duro", "Hard drive"), Some(false) => "SSD", None => "" });
                row(&mut out, tr("Conexión", "Connection"), bus);
                row(&mut out, tr("Versión interna", "Firmware"), text(d.ProductRevisionOffset));
                if let Some(t) = ask(IOCTL_STORAGE_QUERY_PROPERTY, Some(StorageDeviceTemperatureProperty)).map(|(t, _)| unsafe { *t.as_ptr().cast::<STORAGE_TEMPERATURE_DATA_DESCRIPTOR>() }).filter(|t| t.InfoCount > 0).map(|t| t.TemperatureInfo[0].Temperature).filter(|t| (1..120).contains(t)) {
                    row(&mut out, tr("Temperatura al abrir", "Temperature when opened"), format!("{t} °C"));
                }
            }
            let _ = unsafe { CloseHandle(h) };
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Una ficha: sus datos desde el byte 4, y sus textos.
    fn card(kind: u8, set: &[(usize, &[u8])], len: usize, texts: &[&str]) -> Vec<u8> {
        let mut d = vec![0; len];
        (d[0], d[1]) = (kind, len as u8);
        set.iter().for_each(|(at, b)| d[*at..at + b.len()].copy_from_slice(b));
        texts.iter().for_each(|t| d.extend([t.as_bytes(), &[0]].concat()));
        d.extend(if texts.is_empty() { &[0, 0][..] } else { &[0] });
        d
    }

    fn sample() -> Vec<u8> {
        let ram = |slot: &str, mb: u16| card(17, &[(0x0c, &mb.to_le_bytes()), (0x0e, &[9]), (0x10, &[1]), (0x12, &[0x22]), (0x15, &5600u16.to_le_bytes()), (0x17, &[2]), (0x1a, &[3]), (0x1b, &[1]), (0x20, &6000u16.to_le_bytes()), (0x26, &1350u16.to_le_bytes())], 0x28, &[slot, "Kingston", "KF560C36-16"]);
        [
            vec![0; 8],
            card(0, &[(4, &[1, 2]), (8, &[3])], 0x18, &["American Megatrends", "1.80", "05/14/2025"]),
            card(2, &[(4, &[1, 2, 3])], 0x0f, &["ACME", "B650 Prueba", "To be filled by O.E.M."]),
            card(16, &[(5, &[3]), (7, &(128u32 << 20).to_le_bytes())], 0x17, &[]),
            ram("DIMM_A1", 0),
            ram("DIMM_A2", 16384),
            ram("DIMM_B2", 16384),
            card(9, &[(4, &[1]), (7, &[4])], 0x11, &["PCIEX16"]),
            card(127, &[], 4, &[]),
        ].concat()
    }

    #[test]
    fn the_firmware_is_read() {
        let raw = sample();
        let all = cards(&raw);
        assert_eq!(all.iter().map(|c| c.kind).collect::<Vec<_>>(), [0, 2, 16, 17, 17, 17, 9, 127]);
        let has = |list: &[Line], v: &str| list.iter().any(|l| l.1 == v || l.0 == v);
        let ram = memory(&all);
        for v in ["32 GB", "DDR5", "6000 MT/s", "128 GB", "DIMM_A2 · 16 GB", "Kingston", "KF560C36-16", "DDR5 DIMM"] {
            assert!(has(&ram, v), "{v} {ram:?}");
        }
        let b = board(&all);
        assert!(has(&b, "B650 Prueba") && has(&b, "1.80") && has(&b, "PCIEX16") && !b.iter().any(|l| l.1.contains("O.E.M")), "{b:?}");
        // Cortada en cualquier parte, no se cae.
        (0..raw.len()).for_each(|n| _ = (memory(&cards(&raw[..n])), board(&cards(&raw[..n]))));
    }

    #[test]
    fn the_processor_is_named() {
        assert_eq!(signature(0x000b0671), (6, 0xb7, 1));
        assert_eq!(signature(0x00a60f12), (0x19, 0x61, 2));
        assert_eq!((breed(true, 6, 0xb7), breed(false, 0x19, 0x61), breed(true, 6, 0xff)), ("Raptor Lake", "Zen 4", ""));
        assert!(report(&[vec![("CPU".into(), String::new()), ("A".into(), "B".into())]]).contains("===\r\nCPU\r\n  A: B"));
    }
}
