//! Qué está gastando el PC y cada app: procesador, memoria, disco, internet y gráfica. Lo usan el Administrador de
//! tareas, cada segundo, y el historial, cada minuto. Todo se saca restando dos lecturas, sin permisos de administrador.

use std::collections::HashMap;

/// Lo que lleva gastado la gráfica cada proceso en cada motor, tal como lo cuenta Windows: «pid_12_luid_…_eng_0_…».
/// Devuelve el proceso y el motor.
fn engine(name: &str) -> Option<(u32, &str)> {
    let rest = name.strip_prefix("pid_")?;
    let (pid, rest) = rest.split_once('_')?;
    Some((pid.parse().ok()?, &rest[..rest.find("_engtype").unwrap_or(rest.len())]))
}

/// Del uso de cada proceso en cada motor, el de toda la gráfica: el motor más ocupado, como en Windows.
fn busiest(all: &[(u32, String, f32)], pids: Option<&[u32]>) -> f32 {
    let mut sum: HashMap<&str, f32> = HashMap::new();
    for (_, engine, used) in all.iter().filter(|a| pids.is_none_or(|p| p.contains(&a.0))) {
        *sum.entry(engine).or_default() += used;
    }
    sum.into_values().fold(0.0, f32::max).clamp(0.0, 100.0)
}

/// El PC entero, en este rato.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pc {
    /// De 0 a 100.
    pub cpu: f32,
    /// En bytes.
    pub mem: u64,
    pub all_mem: u64,
    /// Qué tan ocupado estuvo el disco más ocupado, de 0 a 100, y lo leído y escrito por segundo entre todos.
    pub disk: f32,
    pub read: f32,
    pub write: f32,
    /// Bytes por segundo.
    pub down: f32,
    pub up: f32,
    /// Sin dato si Windows no lo cuenta.
    pub gpu: Option<f32>,
}

/// Una app, con todos sus procesos.
#[derive(Clone, Debug)]
pub struct App {
    pub path: String,
    pub pids: Vec<u32>,
    pub shown: bool,
    pub system: bool,
    pub cpu: f32,
    pub mem: u64,
    /// Leído y escrito por segundo.
    pub disk: f32,
    pub gpu: f32,
    /// Conexiones a internet abiertas. Cuánto baja cada app solo se lo dice Windows a un administrador.
    pub links: u32,
}

use crate::lang::tr;

/// Cómo se llama lo que no deja ver su .exe o no dice su nombre.
fn plain(file: &str) -> Option<&'static str> {
    Some(match file {
        "svchost.exe" => tr("Servicios de Windows", "Windows services"),
        "system" => tr("Sistema de Windows", "Windows system"),
        "memory compression" => tr("Memoria comprimida", "Compressed memory"),
        "registry" => tr("Registro de Windows", "Windows registry"),
        "explorer.exe" => tr("Explorador de Windows", "Windows Explorer"),
        "dwm.exe" => tr("Ventanas de Windows", "Windows window manager"),
        "msmpeng.exe" => "Microsoft Defender",
        "csrss.exe" | "wininit.exe" | "winlogon.exe" | "services.exe" | "lsass.exe" | "smss.exe" => tr("Núcleo de Windows", "Windows core"),
        _ => return None,
    })
}

pub fn file(path: &str) -> &str {
    path.rsplit('\\').next().unwrap_or(path)
}

/// El nombre que se le muestra a la gente.
#[cfg(windows)]
pub fn called(path: &str) -> String {
    let named = || path.contains('\\').then(|| crate::shell::name(path)).filter(|n| !n.trim().is_empty());
    plain(file(path)).map(String::from).or_else(named).unwrap_or_else(|| file(path).trim_end_matches(".exe").into())
}

#[cfg(windows)]
pub use live::Meter;

#[cfg(windows)]
mod live {
    use super::*;
    use crate::{back, lean, pc, pdh::{Pdh, Raw}, shell::{self, wide}};
    use std::time::Instant;
    use windows::{
        Win32::{
            Foundation::*,
            NetworkManagement::{IpHelper::*, Ndis::IfOperStatusUp},
            Storage::FileSystem::*,
            System::{IO::DeviceIoControl, Ioctl::*, Threading::*},
        },
        core::*,
    };

    crate::from_dll! { "iphlpapi.dll",
        fn GetIfTable2(table: *mut *mut MIB_IF_TABLE2) -> WIN32_ERROR;
        fn FreeMibTable(table: *const std::ffi::c_void) -> ();
        fn GetExtendedTcpTable(table: *mut std::ffi::c_void, size: *mut u32, sorted: BOOL, family: u32, kind: TCP_TABLE_CLASS, reserved: u32) -> u32;
    }

    /// Una lectura: lo que llevan acumulado el PC y cada proceso.
    struct Snap {
        at: Instant,
        idle: u64,
        busy: u64,
        /// Por disco: leído, escrito, quieto y su reloj.
        disks: Vec<[i64; 4]>,
        net: (u64, u64),
        procs: HashMap<(u32, u64), (u64, u64)>,
        gpu: HashMap<String, Raw>,
    }

    pub struct Meter {
        last: Option<Snap>,
        /// La ruta de cada proceso que se pudo ver: no cambia mientras vive.
        paths: HashMap<(u32, u64), String>,
        gpu: Option<Pdh>,
        /// Si los contadores de la gráfica se quedan abiertos entre lecturas.
        keep: bool,
        pub skip_gpu: bool,
    }

    const ENGINES: PCWSTR = w!(r"\GPU Engine(*)\Utilization Percentage");

    impl Meter {
        /// Con `keep`, para leer cada segundo; sin él suelta todo entre lecturas, para leer de vez en cuando.
        pub fn new(keep: bool) -> Self {
            Self { last: None, paths: HashMap::new(), gpu: None, keep, skip_gpu: false }
        }

        /// Lo gastado desde la lectura anterior. La primera no tiene con qué comparar. `links`: contar también las conexiones.
        pub fn look(&mut self, links: bool) -> Option<(Pc, Vec<App>)> {
            let procs = lean::procs();
            if self.gpu.is_none() && !self.skip_gpu {
                self.gpu = Some(Pdh::new(&[ENGINES]));
            }
            let gpu: HashMap<String, Raw> = self.gpu.as_ref().filter(|g| !self.skip_gpu && g.collect()).map(|g| g.raw(0).into_iter().collect()).unwrap_or_default();
            let (idle, busy) = clock();
            let now = Snap { at: Instant::now(), idle, busy, disks: disks(), net: net(), procs: procs.iter().map(|p| ((p.pid, p.born), (p.cpu, p.disk))).collect(), gpu };
            self.paths.retain(|k, _| now.procs.contains_key(k));
            let was = self.last.replace(now);
            let now = self.last.as_ref()?;
            let out = was.map(|was| {
                let secs = now.at.duration_since(was.at).as_secs_f32().max(0.05);
                let used: Vec<(u32, String, f32)> = self.gpu.iter().flat_map(|g| now.gpu.iter().filter_map(|(name, raw)| {
                    let (pid, eng) = engine(name)?;
                    Some((pid, eng.to_string(), g.between(0, raw, was.gpu.get(name)?)?))
                })).collect();
                let all = (now.idle + now.busy).saturating_sub(was.idle + was.busy).max(1);
                let (left, total) = pc::memory().unwrap_or((0, 1));
                let mut pc = Pc {
                    cpu: (now.busy.saturating_sub(was.busy) as f32 / all as f32 * 100.0).min(100.0),
                    mem: total - left, all_mem: total,
                    down: now.net.0.saturating_sub(was.net.0) as f32 / secs, up: now.net.1.saturating_sub(was.net.1) as f32 / secs,
                    gpu: (!now.gpu.is_empty()).then(|| busiest(&used, None)),
                    ..Default::default()
                };
                // Si se conectó o quitó un disco, no hay con qué comparar esta vez.
                if now.disks.len() == was.disks.len() {
                    for (n, w) in now.disks.iter().zip(&was.disks) {
                        let time = (n[3] - w[3]).max(1) as f32;
                        pc.read += (n[0] - w[0]).max(0) as f32 / secs;
                        pc.write += (n[1] - w[1]).max(0) as f32 / secs;
                        pc.disk = pc.disk.max((100.0 - (n[2] - w[2]) as f32 / time * 100.0).clamp(0.0, 100.0));
                    }
                }
                let (cpu, disk): (HashMap<u32, u64>, HashMap<u32, u64>) = procs.iter().map(|p| {
                    // El que nació entre las dos lecturas cuenta entero.
                    let old = was.procs.get(&(p.pid, p.born)).copied().unwrap_or_default();
                    ((p.pid, p.cpu.saturating_sub(old.0)), (p.pid, p.disk.saturating_sub(old.1)))
                }).unzip();
                let links = if links { connections() } else { HashMap::new() };
                let shown = shell::with_window();
                let list = procs.iter().filter(|p| p.pid != 0).map(|p| {
                    let path = self.paths.entry((p.pid, p.born)).or_insert_with(|| shell::exe_of_pid(p.pid).unwrap_or_else(|| p.exe.clone())).clone();
                    back::Proc { pid: p.pid, parent: p.parent, path, born: p.born, mem: p.mem, shown: shown.contains(&p.pid) }
                }).collect();
                let sum = |m: &HashMap<u32, u64>, pids: &[u32]| pids.iter().filter_map(|p| m.get(p)).sum::<u64>() as f32;
                let apps = back::families(list, &std::env::var("WINDIR").unwrap_or(r"C:\Windows".into())).into_iter().map(|g| App {
                    cpu: (sum(&cpu, &g.pids) / all as f32 * 100.0).min(100.0),
                    disk: sum(&disk, &g.pids) / secs,
                    gpu: if used.is_empty() { 0.0 } else { busiest(&used, Some(&g.pids)) },
                    links: g.pids.iter().filter_map(|p| links.get(p)).sum(),
                    path: g.path, pids: g.pids, shown: g.shown, system: g.system, mem: g.mem,
                }).collect();
                (pc, apps)
            });
            if !self.keep {
                self.gpu = None;
            }
            out
        }
    }

    /// El tiempo quieto y el ocupado de todos los núcleos, en unidades de 100 ns.
    fn clock() -> (u64, u64) {
        let [mut idle, mut kernel, mut user] = [FILETIME::default(); 3];
        let _ = unsafe { GetSystemTimes(Some(&mut idle), Some(&mut kernel), Some(&mut user)) };
        let n = |t: FILETIME| (t.dwHighDateTime as u64) << 32 | t.dwLowDateTime as u64;
        // El de Windows incluye el quieto.
        (n(idle), (n(kernel) + n(user)).saturating_sub(n(idle)))
    }

    fn disks() -> Vec<[i64; 4]> {
        (0..16).filter_map(|i| unsafe {
            // Sin pedir leer ni escribir, y sin dejarlo abierto: un USB se tiene que poder expulsar.
            let path = wide(&format!(r"\\.\PhysicalDrive{i}"));
            let h = CreateFileW(PCWSTR(path.as_ptr()), 0, FILE_SHARE_READ | FILE_SHARE_WRITE, None, OPEN_EXISTING, FILE_FLAGS_AND_ATTRIBUTES(0), None).ok()?;
            let (mut d, mut n) = (DISK_PERFORMANCE::default(), 0);
            let ok = DeviceIoControl(h, IOCTL_DISK_PERFORMANCE, None, 0, Some((&raw mut d).cast()), size_of_val(&d) as u32, Some(&mut n), None).is_ok();
            let _ = CloseHandle(h);
            ok.then_some([d.BytesRead, d.BytesWritten, d.IdleTime, d.QueryTime])
        }).collect()
    }

    /// Lo bajado y subido por las tarjetas de red de verdad: una VPN o una máquina virtual pasa por ellas.
    fn net() -> (u64, u64) {
        let mut t = std::ptr::null_mut();
        unsafe {
            if GetIfTable2(&mut t) != Some(NO_ERROR) || t.is_null() {
                return (0, 0);
            }
            let rows = std::slice::from_raw_parts((*t).Table.as_ptr(), (*t).NumEntries as usize);
            let out = rows.iter().filter(|r| r.InterfaceAndOperStatusFlags._bitfield & 1 == 1 && r.OperStatus == IfOperStatusUp).fold((0, 0), |s, r| (s.0 + r.InOctets, s.1 + r.OutOctets));
            FreeMibTable(t.cast());
            out
        }
    }

    /// Cuántas conexiones abiertas con el exterior tiene cada proceso.
    fn connections() -> HashMap<u32, u32> {
        let mut out = HashMap::new();
        for (family, row, state, remote, pid) in [(2u32, 24usize, 0usize, 12usize..16usize, 20usize), (23, 56, 48, 24..40, 52)] {
            let (mut b, mut n) = (vec![0u32; 4096], 4096 * 4);
            while unsafe { GetExtendedTcpTable(b.as_mut_ptr().cast(), &mut n, BOOL(0), family, TCP_TABLE_OWNER_PID_ALL, 0) } == Some(ERROR_INSUFFICIENT_BUFFER.0) && b.len() < 1 << 20 {
                b = vec![0; n as usize / 4 + 256];
                n = b.len() as u32 * 4;
            }
            let raw = unsafe { std::slice::from_raw_parts(b.as_ptr().cast::<u8>(), b.len() * 4) };
            for r in raw[4..].chunks_exact(row).take(b[0] as usize) {
                let num = |at: usize| u32::from_ne_bytes(r[at..at + 4].try_into().unwrap());
                let far = &r[remote.clone()];
                // Las que una app tiene consigo misma no cuentan.
                let home = if family == 2 { far[0] == 127 } else { far[..15].iter().all(|b| *b == 0) };
                if num(state) == MIB_TCP_STATE_ESTAB.0 as u32 && !home {
                    *out.entry(num(pid)).or_insert(0) += 1;
                }
            }
        }
        out
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn it_sees_itself_work() {
            let mut m = Meter::new(true);
            assert!(m.look(false).is_none());
            let (until, mut n) = (Instant::now() + std::time::Duration::from_millis(600), 0u64);
            while Instant::now() < until {
                n = n.wrapping_mul(31).wrapping_add(7);
            }
            let (pc, apps) = m.look(true).unwrap();
            let me = apps.iter().find(|a| a.pids.contains(&std::process::id())).unwrap();
            assert!(me.cpu > 1.0 && pc.cpu > 1.0 && pc.all_mem > pc.mem && n != 1, "{pc:?} {me:?}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_busiest_engine_counts() {
        assert_eq!(engine("pid_1234_luid_0x0_0xD1B4_phys_0_eng_3_engtype_VideoDecode"), Some((1234, "luid_0x0_0xD1B4_phys_0_eng_3")));
        assert_eq!((engine("_Total"), engine("pid_x_luid")), (None, None));
        let e = |pid, name: &str, v| (pid, name.to_string(), v);
        let all = [e(1, "a", 30.0), e(2, "a", 25.0), e(1, "b", 40.0)];
        assert_eq!((busiest(&all, None), busiest(&all, Some(&[1])), busiest(&all, Some(&[9]))), (55.0, 40.0, 0.0));
    }
}
