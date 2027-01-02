//! La salud de cada componente, sacada solo de lo que Windows lee de verdad: el desgaste y los errores que cuenta cada
//! disco, la capacidad que le queda a la batería, los errores de hardware del registro de eventos, la última prueba de
//! memoria y los controladores con problemas. Lo que Windows no dice, se dice que no lo dice: ni porcentajes
//! inventados ni vistos buenos sin dato.

use crate::lang::{decimals, tr};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum State {
    Good,
    Watch,
    Bad,
    /// Windows no lo informa.
    Unknown,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Part {
    pub glyph: &'static str,
    pub name: String,
    pub state: State,
    /// Lo principal, en pocas palabras; lo demás va debajo.
    pub main: String,
    pub more: Vec<String>,
}

pub fn untold() -> String {
    tr("Windows no lo informa", "Windows does not report it").into()
}

/// Días del registro de eventos que se miran.
const DAYS: u64 = 30;

fn part(glyph: &'static str, name: impl Into<String>, state: State, main: impl Into<String>, more: Vec<String>) -> Part {
    Part { glyph, name: name.into(), state, main: main.into(), more }
}

/// La hoja de salud de un NVMe: 512 bytes, los mismos en cualquier marca.
fn nvme(log: &[u8]) -> Option<(State, String, Vec<String>)> {
    let num = |at: usize, n: usize| log.get(at..at + n).map_or(0, |b| b.iter().rev().fold(0u128, |v, b| v << 8 | *b as u128));
    // Uno que no la llena devuelve ceros: eso no es estar sano.
    if log.len() < 192 || log[..192].iter().all(|b| *b == 0) {
        return None;
    }
    let (alarm, spare, least, used) = (log[0], log[3], log[4], log[5]);
    let (hours, cuts, errors) = (num(128, 16), num(144, 16), num(160, 16));
    let state = match () {
        // Sin repuestos, poco fiable o ya solo de lectura.
        _ if alarm & 0b1101 != 0 || spare < least => State::Bad,
        _ if alarm != 0 || used >= 90 || errors > 0 => State::Watch,
        _ => State::Good,
    };
    let main = match state {
        State::Bad => tr("El disco avisa que puede fallar: copia tus archivos ya", "The drive warns it may fail: back up your files now").into(),
        _ if errors > 0 => say!("{errors} errores al leer o escribir, contados por el disco", "{errors} read or write errors, counted by the drive"),
        _ if alarm & 2 != 0 => tr("El disco dice que está demasiado caliente", "The drive says it is too hot").into(),
        // Así lo mide el fabricante; puede pasar de 100 y seguir andando.
        _ => say!("{used} % de su vida útil gastada", "{used}% of its rated life used"),
    };
    let mut more = vec![say!("Repuesto interno: {spare} %", "Spare blocks: {spare}%")];
    if state != State::Good {
        more.push(say!("Vida útil gastada: {used} %", "Rated life used: {used}%"));
    }
    // Cada unidad son mil bloques de 512 bytes.
    more.push(say!("{} escritos", "{} written", crate::query::bytes((num(48, 16) * 512_000).min(u64::MAX as u128) as u64)));
    more.push(say!("{hours} horas encendido", "{hours} hours powered on"));
    more.push(say!("{cuts} apagones sin avisar", "{cuts} sudden power losses"));
    let kelvin = num(1, 2);
    if (200..400).contains(&kelvin) {
        more.push(format!("{} °C", kelvin - 273));
    }
    Some((state, main, more))
}

/// Lo que una batería guarda hoy, contra lo que guardaba nueva.
fn battery(new: i64, now: i64) -> Option<(State, String, Vec<String>)> {
    if new <= 0 || now <= 0 {
        return None;
    }
    let left = (now as f64 / new as f64 * 100.0).round().min(100.0) as i64;
    let state = match left { 80.. => State::Good, 50..80 => State::Watch, _ => State::Bad };
    let wh = |v: i64| decimals(format!("{:.1} Wh", v as f64 / 1000.0));
    Some((state, say!("Guarda el {left} % de lo que guardaba nueva", "Holds {left}% of what it held when new"), vec![say!("{} de {} de fábrica", "{} of {} from the factory", wh(now), wh(new))]))
}

/// Un renglón del registro de eventos de Windows.
#[derive(Clone, Debug, PartialEq)]
pub struct Event {
    pub id: u32,
    /// 1 y 2 son errores; 3, aviso; 4, información.
    pub level: u32,
    /// "2027-01-02T20:40"
    pub when: String,
}

fn event(xml: &str) -> Option<Event> {
    let tag = |name: &str| {
        let at = xml.find(&format!("<{name}"))?;
        let from = at + xml[at..].find('>')? + 1;
        Some(&xml[from..from + xml[from..].find('<')?])
    };
    let when = &xml[xml.find("SystemTime=")? + 12..];
    Some(Event { id: tag("EventID")?.trim().parse().ok()?, level: tag("Level").and_then(|l| l.trim().parse().ok()).unwrap_or(4), when: when.get(..16)?.into() })
}

/// "3 veces, la última el 2 ene" no hace falta: basta cuántas y qué día fue la última.
fn times(all: &[Event]) -> String {
    let day = all.iter().map(|e| &e.when[..10]).max().unwrap_or_default();
    match all.len() {
        1 => say!("1 vez, el {day}", "once, on {day}"),
        n => say!("{n} veces, la última el {day}", "{n} times, last on {day}"),
    }
}

/// Errores de hardware que Windows anotó: los corregidos son un aviso; los otros, graves.
fn faults(glyph: &'static str, name: &str, all: Option<Vec<Event>>, grave: &[u32], mut more: Vec<String>) -> Part {
    match all {
        None => part(glyph, name, State::Unknown, untold(), more),
        Some(all) if all.is_empty() => part(glyph, name, State::Good, say!("Sin errores en {DAYS} días", "No errors in {DAYS} days"), more),
        Some(all) => {
            let bad = all.iter().any(|e| grave.contains(&e.id));
            more.insert(0, times(&all));
            let main = if bad { tr("Tuvo errores graves", "Had serious errors") } else { tr("Tuvo errores que se corrigieron solos", "Had errors that were corrected") };
            part(glyph, name, if bad { State::Bad } else { State::Watch }, main, more)
        }
    }
}

/// La última prueba de memoria de Windows, si alguna vez se hizo.
fn tested(last: Option<&Event>) -> (State, String) {
    match last {
        Some(e) if [1101, 1201].contains(&e.id) => (State::Good, say!("La prueba de memoria del {} no encontró errores", "The memory test on {} found no errors", &e.when[..10])),
        Some(e) if [1102, 1202].contains(&e.id) || e.level <= 2 => (State::Bad, say!("La prueba de memoria del {} encontró errores", "The memory test on {} found errors", &e.when[..10])),
        Some(e) => (State::Unknown, say!("La prueba de memoria del {} no terminó", "The memory test on {} did not finish", &e.when[..10])),
        None => (State::Unknown, tr("Nunca se ha probado", "It has never been tested").into()),
    }
}

#[cfg(windows)]
pub use live::all;

#[cfg(windows)]
mod live {
    use super::*;
    use crate::{pc, shell::{self, wide}, specs};
    use windows::{
        Devices::Power::Battery,
        Win32::{
            Devices::DeviceAndDriverInstallation::*, Foundation::*, Storage::FileSystem::*,
            System::{IO::DeviceIoControl, Ioctl::*},
        },
        core::{BOOL, PCWSTR, Result, w},
    };

    crate::from_dll! { "wevtapi.dll",
        fn EvtQuery(session: isize, path: PCWSTR, query: PCWSTR, flags: u32) -> isize;
        fn EvtNext(set: isize, n: u32, out: *mut isize, wait: u32, flags: u32, got: *mut u32) -> BOOL;
        fn EvtRender(context: isize, event: isize, flags: u32, size: u32, buf: *mut std::ffi::c_void, used: *mut u32, count: *mut u32) -> BOOL;
        fn EvtClose(h: isize) -> BOOL;
    }

    /// Lo que ese programa de Windows anotó en el registro del sistema; lo más nuevo primero. `None` si no se pudo leer.
    fn events(from: &str, ids: &[u32], days: u64) -> Option<Vec<Event>> {
        let list = ids.iter().map(|i| format!("EventID={i}")).collect::<Vec<_>>().join(" or ");
        let ids = if ids.is_empty() { String::new() } else { format!(" and ({list})") };
        let query = wide(&format!("*[System[Provider[@Name='{from}']{ids} and TimeCreated[timediff(@SystemTime) <= {}]]]", days * 86_400_000));
        let mut out = vec![];
        unsafe {
            // Por canal, y al revés.
            let set = EvtQuery(0, w!("System"), PCWSTR(query.as_ptr()), 0x1 | 0x200).filter(|s| *s != 0)?;
            loop {
                let (mut some, mut n) = ([0isize; 32], 0);
                if !EvtNext(set, 32, some.as_mut_ptr(), 2000, 0, &mut n).is_some_and(|r| r.as_bool()) || n == 0 {
                    break;
                }
                for &e in &some[..n as usize] {
                    let (mut b, mut used, mut count) = (vec![0u16; 4096], 0, 0);
                    // 1: en XML.
                    if !EvtRender(0, e, 1, 8192, b.as_mut_ptr().cast(), &mut used, &mut count).is_some_and(|r| r.as_bool()) && used > 8192 {
                        b = vec![0; used as usize / 2 + 1];
                        EvtRender(0, e, 1, used, b.as_mut_ptr().cast(), &mut used, &mut count);
                    }
                    out.extend(event(&shell::text_of(&b)));
                    EvtClose(e);
                }
                if out.len() >= 500 {
                    break;
                }
            }
            EvtClose(set);
        }
        Some(out)
    }

    /// Uno por disco del PC.
    fn disks() -> Vec<Part> {
        let told = events("disk", &[7, 11, 51, 52, 153], DAYS);
        let mut out: Vec<Part> = (0..16).filter_map(|i| {
            let path = wide(&format!(r"\\.\PhysicalDrive{i}"));
            // Sin pedir leer ni escribir: preguntar no necesita ser administrador.
            let h = unsafe { CreateFileW(PCWSTR(path.as_ptr()), 0, FILE_SHARE_READ | FILE_SHARE_WRITE, None, OPEN_EXISTING, FILE_FLAGS_AND_ATTRIBUTES(0), None) }.ok()?;
            let one = disk(h, i);
            let _ = unsafe { CloseHandle(h) };
            Some(one)
        }).collect();
        // Windows anota el error con el número del disco solo dentro del texto: con uno solo, es suyo.
        if let (Some(all), [one]) = (&told, &mut out[..]) && !all.is_empty() {
            one.more.insert(0, say!("Windows anotó fallas al usarlo: {}", "Windows logged faults using it: {}", times(all)));
            one.state = if one.state == State::Bad { State::Bad } else { State::Watch };
        } else if let Some(all) = told.filter(|a| !a.is_empty()) {
            out.push(part("\u{e7ba}", tr("Fallas de disco", "Disk faults"), State::Watch, tr("Windows anotó fallas al usar alguno de los discos", "Windows logged faults using one of the drives"), vec![times(&all)]));
        }
        out
    }

    fn disk(h: HANDLE, i: usize) -> Part {
        // Lo que se pregunta y lo que contesta comparten el espacio, como pide Windows para los NVMe.
        let ask = |prop: STORAGE_PROPERTY_ID, extra: Option<STORAGE_PROTOCOL_SPECIFIC_DATA>| {
            let (mut raw, mut n) = (vec![0u64; 160], 0u32);
            let size = raw.len() as u32 * 8;
            unsafe {
                let q = raw.as_mut_ptr().cast::<u8>();
                q.cast::<STORAGE_PROPERTY_QUERY>().write(STORAGE_PROPERTY_QUERY { PropertyId: prop, QueryType: PropertyStandardQuery, ..Default::default() });
                if let Some(e) = extra {
                    q.add(8).cast::<STORAGE_PROTOCOL_SPECIFIC_DATA>().write(e);
                }
                DeviceIoControl(h, IOCTL_STORAGE_QUERY_PROPERTY, Some(q.cast()), size, Some(q.cast()), size, Some(&mut n), None).ok()?;
            }
            let mut b: Vec<u8> = raw.iter().flat_map(|v| v.to_ne_bytes()).collect();
            b.truncate(n as usize);
            Some(b)
        };
        let word = |b: &[u8], at: usize| b.get(at..at + 4).map_or(0, |v| u32::from_ne_bytes(v.try_into().unwrap()));
        let about = ask(StorageDeviceProperty, None).unwrap_or_default();
        let text = |at: u32| about.get(at as usize..).filter(|_| at > 0).map(|b| String::from_utf8_lossy(b.split(|c| *c == 0).next().unwrap_or_default()).trim().to_string()).unwrap_or_default();
        // Dónde empiezan la marca y el modelo.
        let name = [text(word(&about, 12)), text(word(&about, 16))].into_iter().filter(|t| !t.is_empty() && t != "NVMe").collect::<Vec<_>>().join(" ");
        let name = if name.is_empty() { say!("Disco {i}", "Disk {i}") } else { name };
        let glyph = "\u{eda2}";
        let data = STORAGE_PROTOCOL_SPECIFIC_DATA { ProtocolType: ProtocolTypeNvme, DataType: NVMeDataTypeLogPage.0 as u32, ProtocolDataRequestValue: 2, ProtocolDataOffset: size_of::<STORAGE_PROTOCOL_SPECIFIC_DATA>() as u32, ProtocolDataLength: 512, ..Default::default() };
        // La respuesta son dos números, esa misma ficha y, donde ella diga, la hoja.
        let sheet = ask(StorageDeviceProtocolSpecificProperty, Some(data)).and_then(|b| nvme(b.get(8 + word(&b, 8 + 16) as usize..)?));
        if let Some((state, main, more)) = sheet {
            return part(glyph, name, state, main, more);
        }
        // Los SATA: si el propio disco avisa que va a fallar (SMART), y lo que opina Windows.
        let (mut smart, mut n) = (STORAGE_PREDICT_FAILURE::default(), 0);
        let told = unsafe { DeviceIoControl(h, IOCTL_STORAGE_PREDICT_FAILURE, None, 0, Some((&raw mut smart).cast()), size_of_val(&smart) as u32, Some(&mut n), None) }.is_ok();
        let opinion = ask(StorageDeviceManagementStatus, None).map_or(0, |b| word(&b, 8) as i32);
        let wear = vec![tr("Desgaste y horas: Windows no los informa", "Wear and hours: Windows does not report them").to_string()];
        match (told, smart.PredictFailure, opinion) {
            (true, 1.., _) | (_, _, 1) => part(glyph, name, State::Bad, tr("El disco avisa que puede fallar: copia tus archivos ya", "The drive warns it may fail: back up your files now"), wear),
            (_, _, 2) => part(glyph, name, State::Watch, tr("Windows lo marca con advertencias", "Windows marks it with warnings"), wear),
            (true, ..) => part(glyph, name, State::Good, tr("El disco no avisa de ninguna falla (SMART)", "The drive reports no failure (SMART)"), wear),
            (_, _, 3) => part(glyph, name, State::Good, tr("Windows lo da por sano", "Windows considers it healthy"), wear),
            _ => part(glyph, name, State::Unknown, untold(), vec![]),
        }
    }

    /// Los que Windows marca con un triángulo en el Administrador de dispositivos.
    fn devices() -> Part {
        let (glyph, name) = ("\u{e772}", tr("Dispositivos y controladores", "Devices and drivers"));
        let mut bad = vec![];
        unsafe {
            let Ok(all) = SetupDiGetClassDevsW(None, None, None, DIGCF_ALLCLASSES | DIGCF_PRESENT) else { return part(glyph, name, State::Unknown, untold(), vec![]) };
            let mut d = SP_DEVINFO_DATA { cbSize: size_of::<SP_DEVINFO_DATA>() as u32, ..Default::default() };
            let mut i = 0;
            while SetupDiEnumDeviceInfo(all, i, &mut d).is_ok() {
                i += 1;
                let (mut status, mut why) = (CM_DEVNODE_STATUS_FLAGS(0), CM_PROB(0));
                // Los que apagó el usuario no están dañados.
                if CM_Get_DevNode_Status(&mut status, &mut why, d.DevInst, 0) != CR_SUCCESS || status.0 & DN_HAS_PROBLEM.0 == 0 || why == CM_PROB_DISABLED {
                    continue;
                }
                let text = |what| {
                    let mut b = [0u8; 512];
                    SetupDiGetDeviceRegistryPropertyW(all, &d, what, None, Some(&mut b), None).ok()?;
                    let w: Vec<u16> = b.chunks_exact(2).map(|c| u16::from_ne_bytes([c[0], c[1]])).collect();
                    Some(shell::text_of(&w)).filter(|t| !t.is_empty())
                };
                let called = text(SPDRP_FRIENDLYNAME).or_else(|| text(SPDRP_DEVICEDESC)).unwrap_or_else(|| tr("Dispositivo sin nombre", "Unnamed device").into());
                bad.push(say!("{called} (código {})", "{called} (code {})", why.0));
            }
            let _ = SetupDiDestroyDeviceInfoList(all);
            if i == 0 {
                return part(glyph, name, State::Unknown, untold(), vec![]);
            }
        }
        match bad.len() {
            0 => part(glyph, name, State::Good, tr("Todos funcionan", "All of them work"), vec![]),
            1 => part(glyph, name, State::Watch, tr("1 tiene problemas", "1 has problems"), bad),
            n => part(glyph, name, State::Watch, say!("{n} tienen problemas", "{n} have problems"), bad),
        }
    }

    fn graphics() -> Vec<Part> {
        let resets = events("Display", &[4101], DAYS);
        let told = || match &resets {
            None => None,
            Some(r) if r.is_empty() => Some((State::Good, say!("Su controlador no se ha caído en {DAYS} días", "Its driver has not crashed in {DAYS} days"))),
            Some(r) => Some((State::Watch, say!("Su controlador se cayó y volvió: {}", "Its driver crashed and recovered: {}", times(r)))),
        };
        specs::cards_heat().into_iter().map(|(name, now, warn)| {
            let mut more = vec![];
            let heat = (now > 0).then(|| {
                // Sin límite informado, la temperatura sola no dice si está bien.
                more.push(if warn > 0 { say!("{now} °C; avisa a los {warn} °C", "{now} °C; it warns at {warn} °C") } else { format!("{now} °C") });
                warn > 0 && now >= warn
            });
            if heat.is_none() {
                more.push(tr("Temperatura: Windows no la informa", "Temperature: Windows does not report it").into());
            }
            let (state, main) = match (heat, told()) {
                (Some(true), _) => (State::Watch, tr("Está demasiado caliente y baja su velocidad", "It is too hot and slows itself down").into()),
                (_, Some(t)) => t,
                _ => (State::Unknown, untold()),
            };
            part("\u{e7f4}", name, state, main, more)
        }).collect()
    }

    /// Todo, en el orden en que se muestra. Tarda un poco: va en su propio hilo.
    pub fn all() -> Vec<Part> {
        let _ = unsafe { windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED) };
        let whea = |ids: &[u32]| events("Microsoft-Windows-WHEA-Logger", ids, DAYS);
        let cpu = pc::text(w!(r"HARDWARE\DESCRIPTION\System\CentralProcessor\0"), w!("ProcessorNameString"));
        let mut more = vec![tr("Temperatura y voltaje: Windows no los informa", "Temperature and voltage: Windows does not report them").to_string()];
        // Anota uno por hilo del procesador: se cuentan los momentos.
        if let Some(mut slow) = events("Microsoft-Windows-Kernel-Processor-Power", &[37], DAYS).filter(|s| !s.is_empty()) {
            slow.dedup_by(|a, b| a.when == b.when);
            more.insert(0, say!("El equipo le bajó la velocidad, por calor o por corriente: {}", "The computer slowed it down, for heat or power: {}", times(&slow)));
        }
        let mut out = vec![faults("\u{e950}", if cpu.trim().is_empty() { tr("Procesador", "Processor") } else { cpu.trim() }, whea(&[18, 19, 20]), &[18, 20], more)];

        let (state, main) = tested(events("Microsoft-Windows-MemoryDiagnostics-Results", &[], 365).and_then(|e| e.first().cloned()).as_ref());
        let mut ram = faults("\u{e964}", tr("Memoria RAM", "RAM"), whea(&[46, 47]), &[46], vec![]);
        // Una prueba pesa más que no haber visto errores; sin prueba, eso es lo que hay.
        if state != State::Unknown && ram.state != State::Bad {
            ram.more.insert(0, std::mem::replace(&mut ram.main, main));
            ram.state = if state == State::Bad { State::Bad } else { ram.state };
        } else {
            ram.more.insert(0, main);
        }
        out.push(ram);
        // En Wine, donde corren las pruebas, preguntarlo lo tumba.
        if !cfg!(test) {
            out.extend(graphics());
        }
        out.extend(disks());

        let power = || -> Result<(i64, i64)> {
            let r = Battery::AggregateBattery()?.GetReport()?;
            Ok((r.DesignCapacityInMilliwattHours()?.Value()? as i64, r.FullChargeCapacityInMilliwattHours()?.Value()? as i64))
        };
        if shell::battery().is_some() {
            let (glyph, name) = ("\u{e83f}", tr("Batería", "Battery"));
            out.push(power().ok().and_then(|(new, now)| battery(new, now)).map_or_else(|| part(glyph, name, State::Unknown, untold(), vec![]), |(s, m, more)| part(glyph, name, s, m, more)));
        }
        out.push(faults("\u{e964}", tr("Placa y conexiones internas", "Motherboard and internal links"), whea(&[1, 17]), &[], vec![]));
        out.push(devices());
        out.push(match (events("Microsoft-Windows-Kernel-Power", &[41], DAYS), events("Microsoft-Windows-WER-SystemErrorReporting", &[1001], DAYS)) {
            (Some(off), Some(blue)) => {
                let (glyph, name) = ("\u{e7e8}", tr("Estabilidad", "Stability"));
                let count = |e: &[Event], a: &str| if e.is_empty() { None } else { Some(format!("{a}: {}", times(e))) };
                let more: Vec<String> = [count(&blue, tr("Pantallazos azules", "Blue screens")), count(&off, tr("Se apagó sin avisar", "Turned off without warning"))].into_iter().flatten().collect();
                if more.is_empty() { part(glyph, name, State::Good, say!("Sin pantallazos ni apagones en {DAYS} días", "No crashes or sudden shutdowns in {DAYS} days"), vec![]) } else { part(glyph, name, State::Watch, tr("Se ha caído hace poco", "It went down recently"), more) }
            }
            _ => part("\u{e7e8}", tr("Estabilidad", "Stability"), State::Unknown, untold(), vec![]),
        });
        out.push(part("\u{e9ca}", tr("Ventiladores y fuente de poder", "Fans and power supply"), State::Unknown, untold(), vec![tr("Habría que instalar un controlador con permisos totales, y Dockito no lo hace.", "It would need a driver with full permissions, and Dockito does not install one.").into()]));
        out
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        /// Lo que no se sabe tiene que decirlo, y nada se cae.
        #[test]
        fn it_never_makes_things_up() {
            let all = all();
            assert!(all.len() >= 6 && all.iter().all(|p| !p.main.is_empty() && !p.name.is_empty()), "{all:#?}");
            assert!(all.iter().filter(|p| p.main == untold()).all(|p| p.state == State::Unknown), "{all:#?}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sheet(set: &[(usize, u8)]) -> Vec<u8> {
        let mut log = vec![0u8; 512];
        [(1, 0x37), (2, 0x01), (3, 100), (4, 10), (5, 7), (48, 200), (128, 50)].iter().chain(set).for_each(|(i, v)| log[*i] = *v);
        log
    }

    #[test]
    fn a_disk_is_judged_by_what_it_says() {
        let state = |set: &[(usize, u8)]| nvme(&sheet(set)).map(|n| n.0);
        assert_eq!((state(&[]), state(&[(5, 95)]), state(&[(160, 3)]), state(&[(0, 2)])), (Some(State::Good), Some(State::Watch), Some(State::Watch), Some(State::Watch)));
        assert_eq!((state(&[(0, 4)]), state(&[(3, 5)])), (Some(State::Bad), Some(State::Bad)));
        // Una hoja vacía o cortada no es un disco sano.
        assert_eq!((nvme(&[0; 512]), nvme(&sheet(&[])[..100])), (None, None));
        let good = nvme(&sheet(&[])).unwrap();
        assert!(good.1.contains('7') && good.2.iter().any(|l| l.contains("38 °C")), "{good:?}");
    }

    #[test]
    fn a_battery_wears() {
        assert_eq!([(50000, 52000), (50000, 30000), (50000, 20000)].map(|(a, b)| battery(a, b).unwrap().0), [State::Good, State::Watch, State::Bad]);
        assert_eq!((battery(0, 100), battery(100, 0)), (None, None));
    }

    #[test]
    fn an_event_is_read() {
        let xml = "<Event xmlns='x'><System><Provider Name='Microsoft-Windows-Kernel-Power' Guid='{1}'/><EventID Qualifiers='0'>41</EventID><Version>8</Version><Level>1</Level><TimeCreated SystemTime='2027-01-02T20:40:11.1234567Z'/></System></Event>";
        let e = event(xml).unwrap();
        assert_eq!(e, Event { id: 41, level: 1, when: "2027-01-02T20:40".into() });
        assert_eq!((event("<Event/>"), faults("", "x", None, &[], vec![]).state, faults("", "x", Some(vec![]), &[], vec![]).state, faults("", "x", Some(vec![e.clone()]), &[41], vec![]).state), (None, State::Unknown, State::Good, State::Bad));
        assert_eq!((tested(None).0, tested(Some(&Event { id: 1201, ..e.clone() })).0, tested(Some(&Event { id: 1202, ..e })).0), (State::Unknown, State::Good, State::Bad));
    }
}
