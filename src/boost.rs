//! Lo que el potenciador le hace al sonido: volumen extra, graves, claridad y un
//! limitador para que nada se rompa por más que se suba. Estéreo, a 48 kHz.

use crate::{config::Config, draw::Img, shell};
use std::{collections::{HashMap, VecDeque}, fs, io::Read, path::PathBuf, process::{Child, Command, Stdio}, sync::{Arc, atomic::{AtomicBool, Ordering::Relaxed}, mpsc}, time::{Duration, Instant}};
use windows::{
    Win32::{
        Foundation::*,
        Media::Audio::*,
        System::{Com::{StructuredStorage::{PROPVARIANT, PROPVARIANT_0, PROPVARIANT_0_0, PROPVARIANT_0_0_0}, *}, Diagnostics::ToolHelp::*, Threading::*, Variant::VT_BLOB},
        UI::WindowsAndMessaging::{GetShellWindow, GetWindowThreadProcessId},
    },
    core::*,
};

pub const RATE: f32 = 48000.0;

/// En decibelios.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Taste {
    pub gain: f32,
    pub bass: f32,
    pub clear: f32,
}

/// Filtro de segundo orden (los de Robert Bristow-Johnson).
#[derive(Clone, Copy)]
struct Shelf {
    k: [f32; 5],
    z: [[f32; 2]; 2],
}

impl Shelf {
    fn new(hz: f32, db: f32, high: bool) -> Self {
        let a = 10f32.powf(db / 40.0);
        let (sin, cos) = (std::f32::consts::TAU * hz / RATE).sin_cos();
        // Los graves altos son los de arriba con el coseno al revés.
        let c = if high { -cos } else { cos };
        let (b, s) = (a.sqrt() * sin * std::f32::consts::SQRT_2, if high { -1.0 } else { 1.0 });
        let a0 = (a + 1.0) + (a - 1.0) * c + b;
        let k = [
            a * ((a + 1.0) - (a - 1.0) * c + b),
            s * 2.0 * a * ((a - 1.0) - (a + 1.0) * c),
            a * ((a + 1.0) - (a - 1.0) * c - b),
            s * -2.0 * ((a - 1.0) + (a + 1.0) * c),
            (a + 1.0) + (a - 1.0) * c - b,
        ];
        Self { k: k.map(|v| v / a0), z: [[0.0; 2]; 2] }
    }

    fn run(&mut self, side: usize, x: f32) -> f32 {
        let (k, z) = (&self.k, &mut self.z[side]);
        let y = k[0] * x + z[0];
        *z = [k[1] * x - k[3] * y + z[1], k[2] * x - k[4] * y];
        y
    }
}

/// Lo que el limitador ve venir: 4 ms.
const AHEAD: usize = 192;
const TOP: f32 = 0.97;

pub struct Chain {
    taste: Taste,
    gain: f32,
    bass: Shelf,
    clear: Shelf,
    late: Vec<[f32; 2]>,
    at: usize,
    hold: usize,
    low: f32,
    now: f32,
}

impl Chain {
    pub fn new(taste: Taste) -> Self {
        let gain = 10f32.powf(taste.gain / 20.0);
        Self { taste, gain, bass: Shelf::new(110.0, taste.bass, false), clear: Shelf::new(4500.0, taste.clear, true), late: vec![[0.0; 2]; AHEAD], at: 0, hold: 0, low: 1.0, now: 1.0 }
    }

    /// Cambia los gustos sin que se oiga un salto.
    pub fn set(&mut self, taste: Taste) {
        if taste != self.taste {
            let n = Self::new(taste);
            (self.taste, self.gain) = (taste, n.gain);
            (self.bass.k, self.clear.k) = (n.bass.k, n.clear.k);
        }
    }

    pub fn run(&mut self, sound: &mut [[f32; 2]]) {
        for s in sound {
            for (i, v) in s.iter_mut().enumerate() {
                *v = self.clear.run(i, self.bass.run(i, *v)) * self.gain;
                if !v.is_finite() {
                    (*v, self.bass.z[i], self.clear.z[i]) = (0.0, [0.0; 2], [0.0; 2]);
                }
            }
            // Un pico baja el volumen un poco antes de llegar, lo aguanta y lo suelta despacio.
            let need = (TOP / s[0].abs().max(s[1].abs()).max(TOP)).min(1.0);
            if need <= self.low {
                (self.low, self.hold) = (need, AHEAD * 2);
            } else if self.hold > 0 {
                self.hold -= 1;
            } else {
                self.low += (need - self.low) * 0.0002;
            }
            self.now += (self.low - self.now) * if self.low < self.now { 0.03 } else { 0.002 };
            let out = std::mem::replace(&mut self.late[self.at], *s);
            self.at = (self.at + 1) % AHEAD;
            *s = out.map(|v| (v * self.now).clamp(-1.0, 1.0));
        }
    }
}

// ---------- el motor ----------
//
// Sin controlador: a cada app que suena se le toma su sonido, se le baja el volumen a casi
// nada y se toca la versión mejorada. En unos PC Windows lo entrega antes de aplicarle ese
// volumen y en otros después: a cero llegaría silencio, así que se deja un 1 % y se compensa.
// Lo que valía cada volumen queda anotado en disco antes de tocarlo: si esto se cierra
// a la fuerza, `mend` lo devuelve.

/// Windows no deja tomar el sonido de las apps.
pub const UNABLE: i32 = 7;
/// La primera compilación en la que Microsoft dice que se puede.
const FIRST: u32 = 20348;
/// 20 ms.
const CHUNK: usize = 960;
const SILENT: f32 = 0.0005;
/// Lo que se le deja a una app mientras se toca la suya: 40 dB menos, no se oye.
const QUIET: f32 = 0.01;

/// Si ese volumen es el que se le dejó, o menos.
fn low(now: f32, was: f32) -> bool {
    now <= was * QUIET * 1.2
}

/// Para saber si a lo que llega ya le aplicaron el volumen de la app.
#[derive(Default)]
struct Scale {
    /// `Some(true)`: llega ya bajado y hay que subirlo.
    after: Option<bool>,
    seen: u32,
    hot: u32,
}

impl Scale {
    /// Por cuánto multiplicar un paquete con ese pico, si la app está en `now` y su volumen de
    /// verdad es `was`. `None` mientras no se sabe: se calla un instante antes que dar un golpe.
    fn factor(&mut self, peak: f32, now: f32, was: f32) -> Option<f32> {
        // Con el volumen aplicado no puede llegar algo mucho más fuerte que ese volumen.
        let raw = peak > now * 4.0;
        self.hot = if raw { self.hot + 1 } else { 0 };
        self.seen += (peak > 0.0) as u32;
        if self.after.is_none() && self.seen >= 8 {
            self.after = Some(true);
        }
        if self.hot >= 3 {
            self.after = Some(false);
        }
        self.after.map(|after| if after && !raw { (was / now.max(was * QUIET)).max(1.0) } else { was })
    }
}

pub fn taste(c: &Config) -> Taste {
    Taste { gain: c.boost_gain as f32, bass: c.boost_bass as f32, clear: c.boost_clear as f32 }
}

fn format() -> WAVEFORMATEX {
    WAVEFORMATEX { wFormatTag: 3, nChannels: 2, nSamplesPerSec: 48000, nAvgBytesPerSec: 48000 * 8, nBlockAlign: 8, wBitsPerSample: 32, cbSize: 0 }
}

#[implement(IActivateAudioInterfaceCompletionHandler)]
struct Ready(mpsc::Sender<()>);

impl IActivateAudioInterfaceCompletionHandler_Impl for Ready_Impl {
    fn ActivateCompleted(&self, _: Ref<IActivateAudioInterfaceAsyncOperation>) -> Result<()> {
        let _ = self.0.send(());
        Ok(())
    }
}

/// Lo que suena en un programa y en los que él abrió.
fn listen(pid: u32) -> Result<(IAudioClient, IAudioCaptureClient)> {
    unsafe {
        let mut want = AUDIOCLIENT_ACTIVATION_PARAMS {
            ActivationType: AUDIOCLIENT_ACTIVATION_TYPE_PROCESS_LOOPBACK,
            Anonymous: AUDIOCLIENT_ACTIVATION_PARAMS_0 { ProcessLoopbackParams: AUDIOCLIENT_PROCESS_LOOPBACK_PARAMS { TargetProcessId: pid, ProcessLoopbackMode: PROCESS_LOOPBACK_MODE_INCLUDE_TARGET_PROCESS_TREE } },
        };
        // Apunta a la pila: que nadie intente liberarlo.
        let v = std::mem::ManuallyDrop::new(PROPVARIANT {
            Anonymous: PROPVARIANT_0 {
                Anonymous: std::mem::ManuallyDrop::new(PROPVARIANT_0_0 { vt: VT_BLOB, Anonymous: PROPVARIANT_0_0_0 { blob: BLOB { cbSize: size_of_val(&want) as u32, pBlobData: (&raw mut want).cast() } }, ..Default::default() }),
            },
        });
        let (tx, rx) = mpsc::channel();
        let done: IActivateAudioInterfaceCompletionHandler = Ready(tx).into();
        let op = ActivateAudioInterfaceAsync(VIRTUAL_AUDIO_DEVICE_PROCESS_LOOPBACK, &IAudioClient::IID, Some(&*v), &done)?;
        rx.recv_timeout(Duration::from_secs(3)).map_err(|_| Error::from(E_ABORT))?;
        let (mut hr, mut got) = (S_OK, None);
        op.GetActivateResult(&mut hr, &mut got)?;
        hr.ok()?;
        let client: IAudioClient = got.ok_or(E_FAIL)?.cast()?;
        client.Initialize(AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_LOOPBACK | AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY, 2_000_000, 0, &format(), None)?;
        let take = client.GetService()?;
        client.Start()?;
        Ok((client, take))
    }
}

/// Volúmenes que se tocaron: sesión y cuánto valía.
#[derive(Default)]
struct Book(HashMap<String, f32>);

impl Book {
    fn file() -> PathBuf {
        shell::dir().join("volumenes.txt")
    }

    fn load() -> Self {
        Self(read(&fs::read_to_string(Self::file()).unwrap_or_default()))
    }

    fn save(&self) -> bool {
        if self.0.is_empty() {
            let _ = fs::remove_file(Self::file());
            return true;
        }
        let text: String = self.0.iter().map(|(id, v)| format!("{v} {id}\n")).collect();
        let tmp = Self::file().with_extension("tmp");
        fs::write(&tmp, text).and_then(|_| fs::rename(tmp, Self::file())).is_ok()
    }
}

fn read(text: &str) -> HashMap<String, f32> {
    text.lines().filter_map(|l| l.split_once(' ')).filter_map(|(v, id)| Some((id.to_string(), v.parse().ok().filter(|v| (0.0..=1.0).contains(v))?))).collect()
}

struct Session {
    id: String,
    pid: u32,
    active: bool,
    volume: ISimpleAudioVolume,
}

impl Session {
    fn level(&self) -> f32 {
        unsafe { self.volume.GetMasterVolume() }.unwrap_or(1.0)
    }

    fn set(&self, v: f32) -> bool {
        unsafe { self.volume.SetMasterVolume(v, std::ptr::null()) }.is_ok()
    }
}

fn sessions(m: &IAudioSessionManager2) -> Result<Vec<Session>> {
    unsafe {
        let list = m.GetSessionEnumerator()?;
        Ok((0..list.GetCount()?).filter_map(|i| {
            let s: IAudioSessionControl2 = list.GetSession(i).ok()?.cast().ok()?;
            if s.IsSystemSoundsSession() == S_OK {
                return None;
            }
            let p = s.GetSessionIdentifier().ok()?;
            let id = p.to_string().ok()?.replace(['\r', '\n'], " ");
            CoTaskMemFree(Some(p.0 as _));
            Some(Session { id, pid: s.GetProcessId().ok().filter(|p| *p != 0)?, active: s.GetState().ok()? == AudioSessionStateActive, volume: s.cast().ok()? })
        }).collect())
    }
}

/// Una app en el mezclador: todas sus sesiones van juntas.
#[derive(Clone)]
pub struct Voice {
    pub exe: String,
    pub name: String,
    pub icon: Option<Arc<Img>>,
    pub level: f32,
    pub mute: bool,
}

/// El volumen que se ve: si el potenciador la tiene bajada, el suyo de verdad.
fn shown(level: f32, was: Option<f32>) -> f32 {
    was.filter(|w| low(level, *w)).unwrap_or(level)
}

/// Las apps que están abiertas en la salida de ahora, por nombre. `icons` se conserva entre llamadas.
pub fn voices(icons: &mut HashMap<String, (String, Option<Arc<Img>>)>, n: i32) -> Vec<Voice> {
    let Ok(all) = output().and_then(|d| manager(&d)).and_then(|m| sessions(&m)) else { return vec![] };
    let (book, me) = (Book::load(), std::env::current_exe().unwrap_or_default().to_string_lossy().to_lowercase());
    let mut out: Vec<Voice> = vec![];
    for s in all {
        let Some(exe) = shell::exe_of_pid(s.pid).filter(|e| e.to_lowercase() != me) else { continue };
        let level = shown(s.level(), book.0.get(&s.id).copied());
        let mute = unsafe { s.volume.GetMute() }.is_ok_and(|m| m.as_bool());
        match out.iter_mut().find(|v| v.exe == exe) {
            Some(v) => (v.level, v.mute) = (v.level.max(level), v.mute && mute),
            None => {
                let (name, icon) = icons.entry(exe.clone()).or_insert_with(|| (shell::name(&exe), shell::icon(&exe, n, false).map(Arc::new))).clone();
                out.push(Voice { exe, name, icon, level, mute });
            }
        }
    }
    out.sort_by_key(|v| v.name.to_lowercase());
    out
}

/// Cambia el volumen de una app, o la calla. Casi en cero también se calla: el potenciador
/// tomaría un cero por uno de los suyos.
pub fn speak(exe: &str, level: Option<f32>, mute: bool) {
    let Ok(all) = output().and_then(|d| manager(&d)).and_then(|m| sessions(&m)) else { return };
    for s in all.iter().filter(|s| shell::exe_of_pid(s.pid).is_some_and(|e| e == exe)) {
        let quiet = mute || level.is_some_and(|v| v < 0.02);
        if let Some(v) = level.filter(|_| !quiet) {
            s.set(v.min(1.0));
        }
        let _ = unsafe { s.volume.SetMute(quiet, std::ptr::null()) };
    }
}

/// Devuelve los volúmenes anotados de las apps que están abiertas. Dice si no queda ninguno.
fn mend(all: &[Session], book: &mut Book) -> bool {
    let before = book.0.len();
    for s in all {
        if let Some(&was) = book.0.get(&s.id) && (!low(s.level(), was) || s.set(was)) {
            book.0.remove(&s.id);
        }
    }
    if book.0.len() != before {
        book.save();
    }
    book.0.is_empty()
}

/// Este Windows no puede: se dice en Ajustes.
pub static UNFIT: AtomicBool = AtomicBool::new(false);

/// El proceso que mejora el sonido, visto desde el dock.
#[derive(Default)]
pub struct Booster {
    child: Option<Child>,
    since: Option<Instant>,
    falls: u32,
    healed: bool,
}

impl Booster {
    /// Lo abre o lo cierra. En los juegos descansa.
    pub fn keep(&mut self, want: bool) {
        if !want {
            // Al cerrarle la entrada devuelve los volúmenes y se va solo.
            if self.child.take().is_some() || !self.healed {
                heal();
            }
            UNFIT.store(false, Relaxed);
            (self.falls, self.healed) = (0, true);
            return;
        }
        if let Some(Ok(Some(end))) = self.child.as_mut().map(|c| c.try_wait()) {
            self.child = None;
            UNFIT.store(end.code() == Some(UNABLE), Relaxed);
            self.falls = if self.since.is_some_and(|s| s.elapsed().as_secs() < 30) { self.falls + 1 } else { 1 };
            heal();
        }
        if self.child.is_some() || self.falls > 3 || UNFIT.load(Relaxed) {
            return;
        }
        let Ok(exe) = std::env::current_exe() else { return };
        self.child = Command::new(exe).arg("--sonido").stdin(Stdio::piped()).spawn().ok();
        (self.since, self.healed) = (Some(Instant::now()), true);
    }
}

/// Solo uno a la vez toca los volúmenes: el motor o `heal`.
struct Turn(HANDLE);

impl Turn {
    fn take(ms: u32) -> Option<Self> {
        unsafe {
            let h = CreateMutexW(None, false, w!("Local\\DockitoSonido")).ok()?;
            let got = WaitForSingleObject(h, ms);
            if got == WAIT_OBJECT_0 || got == WAIT_ABANDONED {
                return Some(Self(h));
            }
            let _ = CloseHandle(h);
            None
        }
    }
}

impl Drop for Turn {
    fn drop(&mut self) {
        unsafe {
            let _ = ReleaseMutex(self.0);
            let _ = CloseHandle(self.0);
        }
    }
}

/// Las de todas las salidas: la app pudo sonar por otra.
fn everywhere() -> Result<Vec<Session>> {
    unsafe {
        let all = CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL)?.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)?;
        Ok((0..all.GetCount()?).filter_map(|i| sessions(&manager(&all.Item(i).ok()?).ok()?).ok()).flatten().collect())
    }
}

/// Al desinstalar: una sola pasada, y sin dejar a nadie callado.
pub fn settle() {
    let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
    // Con el turno también espera a que el motor se vaya: mientras viva, el .exe está en uso.
    if let Some(_turn) = Turn::take(8000) && Book::file().exists() && let Ok(all) = everywhere() {
        mend(&all, &mut Book::load());
    }
}

/// Las apps que se cerraron calladas vuelven a abrir calladas (Windows recuerda su
/// volumen), y también quedan así si el motor se cierra a la fuerza: espera a que
/// aparezcan y se lo devuelve. Si el motor está andando, no hace nada: ya lo hace él.
pub fn heal() {
    static ON: AtomicBool = AtomicBool::new(false);
    if ON.swap(true, Relaxed) {
        return;
    }
    std::thread::spawn(|| {
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        // Al recién apagado se le da tiempo de irse.
        let mut wait = 5000;
        while let Some(turn) = Turn::take(wait) {
            wait = 0;
            let mut book = Book::load();
            if book.0.is_empty() || everywhere().is_ok_and(|all| mend(&all, &mut book)) {
                break;
            }
            drop(turn);
            std::thread::sleep(Duration::from_secs(5));
        }
        ON.store(false, Relaxed);
    });
}

/// Quién abrió cada programa.
fn family() -> HashMap<u32, u32> {
    let mut out = HashMap::new();
    unsafe {
        let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return out };
        let mut e = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut more = Process32FirstW(snap, &mut e).is_ok();
        while more {
            out.insert(e.th32ProcessID, e.th32ParentProcessID);
            more = Process32NextW(snap, &mut e).is_ok();
        }
        let _ = CloseHandle(snap);
    }
    out
}

fn output() -> Result<IMMDevice> {
    unsafe { CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL)?.GetDefaultAudioEndpoint(eRender, eConsole) }
}

fn manager(d: &IMMDevice) -> Result<IAudioSessionManager2> {
    unsafe { d.Activate(CLSCTX_ALL, None) }
}

fn name_of(d: &IMMDevice) -> String {
    unsafe {
        let Ok(p) = d.GetId() else { return String::new() };
        let s = p.to_string().unwrap_or_default();
        CoTaskMemFree(Some(p.0 as _));
        s
    }
}

/// De quién tomar el sonido de un programa: al tomarlo de uno viene también el de los
/// que él abrió, así que si suenan los dos basta con el de más arriba.
/// ponytail: van todos con el volumen del último que sonó; capturas aparte si molesta.
fn root(pid: u32, live: &[u32], up: &HashMap<u32, u32>) -> u32 {
    let (mut at, mut top) = (pid, pid);
    for _ in 0..16 {
        let Some(&p) = up.get(&at).filter(|p| **p != at) else { break };
        at = p;
        if live.contains(&at) {
            top = at;
        }
    }
    top
}

/// Lo que se le toma a una app.
struct Tap {
    client: IAudioClient,
    take: IAudioCaptureClient,
    queue: VecDeque<[f32; 2]>,
    /// Ya junta lo suficiente para tocar sin cortes.
    primed: bool,
    heard: Option<Instant>,
    hushed: Option<Instant>,
    /// La persona la silenció en el mezclador.
    mute: bool,
    scale: Scale,
    /// Lo más fuerte que sonó hace poco, antes de bajarla.
    loud: f32,
    fails: u32,
    /// Las sesiones que se callaron. Se guardan para poder devolverles el volumen aunque
    /// la app se cierre: si no, Windows recordaría el cero para la próxima vez.
    kept: HashMap<String, (ISimpleAudioVolume, f32)>,
    /// Al callarla dejó de llegar sonido: se le devolvió para ver si era por eso.
    trial: Option<Instant>,
    /// No hubo forma con esta app: suena como siempre.
    no: bool,
    idle: Option<Instant>,
}

impl Tap {
    fn new(pid: u32) -> Result<Self> {
        let (client, take) = listen(pid)?;
        Ok(Self { client, take, queue: VecDeque::new(), primed: false, heard: None, hushed: None, mute: false, scale: Scale::default(), loud: 0.0, fails: 0, kept: HashMap::new(), trial: None, no: false, idle: None })
    }

    fn pull(&mut self) -> Result<()> {
        // El volumen que tiene ahora la que más suena, y el suyo de verdad.
        let level = |k: &(ISimpleAudioVolume, f32)| (unsafe { k.0.GetMasterVolume() }.unwrap_or(k.1), k.1);
        let (now, was) = self.kept.values().map(level).max_by(|a, b| (a.0 * b.1).total_cmp(&(b.0 * a.1))).unwrap_or((1.0, 1.0));
        // El cambio de volumen tarda en notarse en lo que llega.
        let settled = self.hushed.is_none_or(|h| h.elapsed() > Duration::from_millis(60));
        unsafe {
            while self.take.GetNextPacketSize()? > 0 {
                let (mut data, mut n, mut flags) = (std::ptr::null_mut(), 0, 0);
                self.take.GetBuffer(&mut data, &mut n, &mut flags, None, None)?;
                let empty = flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0 || data.is_null();
                let s = if empty { &[] } else { std::slice::from_raw_parts(data as *const [f32; 2], n as usize) };
                let peak = s.iter().fold(0f32, |m, v| m.max(v[0].abs()).max(v[1].abs()));
                let k = if self.hushed.is_none() {
                    self.loud = peak.max(self.loud * 0.98);
                    Some(1.0)
                } else if settled {
                    self.scale.factor(peak, now, was)
                } else {
                    None
                };
                if peak * k.unwrap_or(1.0 / QUIET) > SILENT {
                    self.heard = Some(Instant::now());
                }
                match k {
                    Some(_) if empty => self.queue.extend(std::iter::repeat_n([0.0; 2], n as usize)),
                    Some(k) => self.queue.extend(s.iter().map(|v| v.map(|v| v * k))),
                    None => {}
                }
                self.take.ReleaseBuffer(n)?;
            }
        }
        // Si se atrasa, se pone al día.
        if self.queue.len() > CHUNK * 6 {
            self.queue.drain(..self.queue.len() - CHUNK * 2);
        }
        Ok(())
    }

    fn mix(&mut self, out: &mut [[f32; 2]]) {
        if self.queue.len() >= CHUNK {
            self.primed = true;
        }
        if self.hushed.is_none() {
            // Mientras suene por su cuenta, solo se guarda lo último.
            let extra = self.queue.len().saturating_sub(CHUNK * 2);
            self.queue.drain(..extra);
            return;
        }
        if !self.primed {
            return;
        }
        for o in out {
            let Some(s) = self.queue.pop_front() else {
                self.primed = false;
                return;
            };
            if !self.mute {
                (o[0], o[1]) = (o[0] + s[0], o[1] + s[1]);
            }
        }
    }
}

impl Tap {
    /// Le devuelve su volumen. `open`: si la app sigue abierta; si no, queda anotado
    /// hasta comprobar, la próxima vez que abra, que Windows sí lo recordó.
    fn give(&mut self, book: &mut Book, open: bool) {
        for (id, (volume, _)) in self.kept.drain() {
            let Some(&was) = book.0.get(&id) else { continue };
            if unsafe { volume.SetMasterVolume(was, std::ptr::null()) }.is_ok() && open {
                book.0.remove(&id);
            }
        }
        book.save();
        self.hushed = None;
    }
}

impl Drop for Tap {
    fn drop(&mut self) {
        let _ = unsafe { self.client.Stop() };
    }
}

struct Speaker {
    device: IMMDevice,
    name: String,
    sessions: IAudioSessionManager2,
    client: IAudioClient,
    put: IAudioRenderClient,
    wake: HANDLE,
    size: u32,
    on: bool,
}

impl Speaker {
    fn new() -> Result<Self> {
        unsafe {
            let device = output()?;
            let client: IAudioClient = device.Activate(CLSCTX_ALL, None)?;
            client.Initialize(AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_EVENTCALLBACK | AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY, 300_000, 0, &format(), None)?;
            let wake = CreateEventW(None, false, false, None)?;
            client.SetEventHandle(wake)?;
            Ok(Self { name: name_of(&device), sessions: manager(&device)?, put: client.GetService()?, size: client.GetBufferSize()?, wake, client, device, on: false })
        }
    }
}

impl Drop for Speaker {
    fn drop(&mut self) {
        unsafe {
            let _ = self.client.Stop();
            let _ = CloseHandle(self.wake);
        }
    }
}

/// Lo último que pasó, para entender un PC donde no suene bien.
fn note(t: &str) {
    use std::io::Write;
    let _ = fs::OpenOptions::new().append(true).open(shell::dir().join("sonido.txt")).and_then(|mut f| writeln!(f, "{t}"));
}

/// `--sonido`: hasta que se cierre la entrada (el dock la cierra al apagarlo o al irse).
pub fn run() -> i32 {
    let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
    let stop = Arc::new(AtomicBool::new(false));
    let s = stop.clone();
    std::thread::spawn(move || {
        let _ = std::io::stdin().read(&mut [0]);
        s.store(true, Relaxed);
    });
    // El anterior puede estar terminando de devolver los volúmenes.
    let Some(_turn) = Turn::take(8000) else { return 0 };
    let _ = fs::write(shell::dir().join("sonido.txt"), "");
    let _ = unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_TIME_CRITICAL) };
    let mut unable = false;
    while !stop.load(Relaxed) && !unable {
        // Al cambiar de salida o desconectarla se empieza de nuevo.
        unable = play(&stop).unwrap_or(false);
        std::thread::sleep(Duration::from_millis(300));
    }
    if unable { UNABLE } else { 0 }
}

fn play(stop: &AtomicBool) -> Result<bool> {
    let mut out = Speaker::new()?;
    let mut book = Book::load();
    let mut taps: HashMap<u32, Tap> = HashMap::new();
    let r = work(stop, &mut out, &mut book, &mut taps);
    // Pase lo que pase, cada app recupera su volumen: también las que se acaban de cerrar.
    taps.values_mut().for_each(|t| t.give(&mut book, false));
    drop(taps);
    if let Ok(all) = everywhere() {
        mend(&all, &mut book);
    }
    r
}

fn work(stop: &AtomicBool, out: &mut Speaker, book: &mut Book, taps: &mut HashMap<u32, Tap>) -> Result<bool> {
    let me = std::process::id();
    // El explorador abre casi todo: lo suyo sería lo de todos.
    let mut desk = 0;
    unsafe { GetWindowThreadProcessId(GetShellWindow(), Some(&mut desk)) };
    let mut chain = Chain::new(taste(&shell::config()));
    let (mut stamp, mut looked) = (None, None::<Instant>);
    // A quiénes no se les pudo tomar el sonido, y si a alguno sí.
    let (mut deaf, mut worked) = (HashMap::<u32, Instant>::new(), false);
    let (mut procs, mut known) = (HashMap::new(), vec![]);
    while !stop.load(Relaxed) {
        if looked.is_none_or(|t: Instant| t.elapsed() > Duration::from_millis(if taps.is_empty() { 0 } else { 150 })) {
            looked = Some(Instant::now());
            let now = fs::metadata(shell::dir().join("config.ini")).and_then(|m| m.modified()).ok();
            if now != stamp {
                stamp = now;
                chain.set(taste(&shell::config()));
            }
            if name_of(&output()?) != out.name {
                return Ok(false);
            }
            let all = sessions(&out.sessions)?;
            let mut live: Vec<u32> = all.iter().filter(|s| s.active && s.pid != me && s.pid != desk).map(|s| s.pid).collect();
            live.sort();
            if live != known {
                known = live.clone();
                procs = family();
            }
            // Quien abrió a este programa lo incluye: sería oírse a sí mismo.
            let mut up = me;
            for _ in 0..16 {
                let Some(&p) = procs.get(&up) else { break };
                up = p;
                live.retain(|l| *l != up);
            }
            let roots: HashMap<u32, u32> = live.iter().map(|p| (*p, root(*p, &live, &procs))).collect();
            for r in roots.values() {
                if taps.contains_key(r) || deaf.get(r).is_some_and(|t| t.elapsed() < Duration::from_secs(5)) {
                    continue;
                }
                match Tap::new(*r) {
                    Ok(t) => {
                        worked = true;
                        taps.insert(*r, t);
                    }
                    Err(_) if !worked && shell::build() < FIRST => return Ok(true),
                    Err(_) => _ = deaf.insert(*r, Instant::now()),
                }
            }
            taps.retain(|pid, t| {
                let mine: Vec<&Session> = all.iter().filter(|s| root_of(s.pid, *pid, &roots, &procs)).collect();
                if roots.get(pid).is_some_and(|r| r != pid) {
                    // Ya viene en lo de quien lo abrió.
                    return false;
                }
                if !roots.values().any(|r| r == pid) {
                    // Un rato de gracia: entre canción y canción no conviene ir y venir.
                    if t.idle.get_or_insert_with(Instant::now).elapsed() > Duration::from_secs(8) || mine.is_empty() {
                        t.give(book, !mine.is_empty());
                        return false;
                    }
                    return true;
                }
                t.idle = None;
                if t.no {
                    return true;
                }
                let sounding = t.heard.is_some_and(|h| h.elapsed() < Duration::from_millis(400));
                if let Some(at) = t.trial {
                    // Volvió el sonido justo al devolverle el volumen. Pudo ser casualidad: hasta tres veces.
                    if t.heard.is_some_and(|h| h > at) && at.elapsed() < Duration::from_millis(700) {
                        (t.fails, t.trial) = (t.fails + 1, None);
                        t.no = t.fails >= 3;
                        note(&format!("{pid} sin sonido al bajarla, {} de 3", t.fails));
                    } else if at.elapsed() >= Duration::from_millis(700) {
                        t.trial = None;
                    }
                    return true;
                }
                if t.hushed.is_some_and(|h| h.elapsed() < Duration::from_millis(1500)) && !sounding {
                    t.give(book, true);
                    t.trial = Some(Instant::now());
                    return true;
                }
                for s in mine {
                    let v = s.level();
                    match book.0.get(&s.id).copied().filter(|was| low(v, *was)) {
                        Some(was) => {
                            // La dejó callada uno que se cerró a la fuerza.
                            if !t.kept.contains_key(&s.id) && s.set(was * QUIET) {
                                t.kept.insert(s.id.clone(), (s.volume.clone(), was));
                            }
                        }
                        // La persona la tiene en cero.
                        None if v < SILENT => continue,
                        None => {
                            // Es la primera vez, o la persona movió su volumen. Para empezar tiene que
                            // sonar algo: con un susurro no se sabría cómo llega.
                            if t.hushed.is_none() && !(sounding && t.queue.len() >= CHUNK && t.loud > 0.06 * v) {
                                continue;
                            }
                            book.0.insert(s.id.clone(), v);
                            // Sin poder anotarlo, no se toca.
                            if !book.save() || !s.set(v * QUIET) {
                                book.0.remove(&s.id);
                                continue;
                            }
                            t.kept.insert(s.id.clone(), (s.volume.clone(), v));
                        }
                    }
                    if s.active {
                        t.mute = unsafe { s.volume.GetMute() }.is_ok_and(|m| m.as_bool());
                    }
                    if t.hushed.is_none() {
                        (t.hushed, t.primed) = (Some(Instant::now()), false);
                        t.queue.clear();
                    }
                }
                true
            });
        }
        for (pid, t) in taps.iter_mut() {
            let before = t.scale.after;
            t.pull()?;
            if t.scale.after != before {
                note(&format!("{pid} llega {} de su volumen, sonaba a {:.2}", if t.scale.after == Some(true) { "después" } else { "antes" }, t.loud));
            }
        }
        if taps.values().all(|t| t.hushed.is_none()) {
            // Sin nada que tocar, casi no gasta.
            if out.on {
                unsafe { out.client.Stop()? };
                out.on = false;
            }
            taps.values_mut().for_each(|t| t.mix(&mut []));
            std::thread::sleep(Duration::from_millis(if taps.is_empty() { 250 } else { 10 }));
            continue;
        }
        unsafe {
            if !out.on {
                out.client.Start()?;
                out.on = true;
            }
            if WaitForSingleObject(out.wake, 500) != WAIT_OBJECT_0 {
                out.device.GetState()?;
            }
            let room = out.size - out.client.GetCurrentPadding()?;
            if room > 0 {
                let p = out.put.GetBuffer(room)? as *mut [f32; 2];
                let s = std::slice::from_raw_parts_mut(p, room as usize);
                s.fill([0.0; 2]);
                taps.values_mut().for_each(|t| t.mix(s));
                chain.run(s);
                out.put.ReleaseBuffer(room, 0)?;
            }
        }
    }
    Ok(false)
}

/// Si esa sesión es de la app de `pid`, aunque ya no suene.
fn root_of(p: u32, pid: u32, roots: &HashMap<u32, u32>, procs: &HashMap<u32, u32>) -> bool {
    p == pid || roots.get(&p) == Some(&pid) || root(p, &[pid], procs) == pid
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Lo fuerte que sale un tono, después de que todo se asienta.
    fn tone(t: Taste, hz: f32, amp: f32) -> f32 {
        let mut c = Chain::new(t);
        let mut s: Vec<_> = (0..48000).map(|i| [amp * (std::f32::consts::TAU * hz * i as f32 / RATE).sin(); 2]).collect();
        c.run(&mut s);
        s[24000..].iter().fold(0f32, |m, v| m.max(v[0].abs()))
    }

    fn db(a: f32, b: f32) -> f32 {
        20.0 * (a / b).log10()
    }

    #[test]
    fn each_knob_does_its_part() {
        assert!((tone(Taste::default(), 1000.0, 0.1) - 0.1).abs() < 0.001, "sin nada, suena igual");
        assert!((db(tone(Taste { gain: 6.0, ..Default::default() }, 1000.0, 0.1), 0.1) - 6.0).abs() < 0.1);
        let bass = Taste { bass: 9.0, ..Default::default() };
        assert!((db(tone(bass, 30.0, 0.05), 0.05) - 9.0).abs() < 0.7 && db(tone(bass, 2000.0, 0.05), 0.05).abs() < 0.3);
        let clear = Taste { clear: 6.0, ..Default::default() };
        assert!((db(tone(clear, 14000.0, 0.05), 0.05) - 6.0).abs() < 0.7 && db(tone(clear, 200.0, 0.05), 0.05).abs() < 0.3);
    }

    #[test]
    fn it_never_breaks() {
        // Todo a tope con un golpe seco: baja el volumen, no recorta.
        let mut c = Chain::new(Taste { gain: 15.0, bass: 12.0, clear: 9.0 });
        let mut s: Vec<_> = (0..48000).map(|i| [if i < 9600 { 0.01 } else { 0.9 } * (std::f32::consts::TAU * 220.0 * i as f32 / RATE).sin(); 2]).collect();
        c.run(&mut s);
        let cut = s.iter().filter(|v| v[0].abs() >= 0.999).count();
        assert!(cut < 40, "{cut} muestras recortadas");
        assert!(s[30000..].iter().any(|v| v[0].abs() > 0.8), "sigue sonando fuerte");
        let mut bad = [[f32::NAN, f32::INFINITY]; 4];
        c.run(&mut bad);
        let mut ok = vec![[0.1; 2]; 48000];
        c.run(&mut ok);
        assert!(ok.iter().all(|v| v[0].is_finite()) && ok[47999][0] > 0.01);
    }

    #[test]
    fn both_kinds_of_windows() {
        // Una canción que sube y baja, a 60 % de volumen, en un PC que lo aplica antes y en otro después.
        let song = |i: u32| 0.05 + 0.4 * (i as f32 * 0.7).sin().abs();
        for after in [true, false] {
            let mut s = Scale::default();
            let mut out = vec![];
            for i in 0..300 {
                // A mitad de camino la persona lo pone en 30 %, y un momento después se vuelve a bajar.
                let (now, was) = match i { 0..150 => (0.006, 0.6), 150..165 => (0.3, 0.6), _ => (0.003, 0.3) };
                let peak = song(i) * if after { now } else { 1.0 };
                // Un paquete de esos llega con el volumen todavía sin leer.
                let read = if i == 150 { 0.006 } else { now };
                if let Some(k) = s.factor(peak, read, was) {
                    out.push((i, peak * k / song(i)));
                }
            }
            assert_eq!(s.after, Some(after));
            assert!(out.len() > 280 && out.iter().all(|(_, v)| *v <= 0.61), "nunca más fuerte de lo que estaba");
            assert!(out.iter().filter(|o| o.0 < 150).all(|(_, v)| (v - 0.6).abs() < 0.01) && out.iter().filter(|o| o.0 > 165).all(|(_, v)| (v - 0.3).abs() < 0.01));
        }
        assert!(low(0.0, 0.8) && low(0.008, 0.8) && !low(0.02, 0.8));
        assert_eq!((shown(0.008, Some(0.8)), shown(0.5, Some(0.8)), shown(0.3, None)), (0.8, 0.5, 0.3));
    }

    #[test]
    fn volumes_survive_a_crash() {
        let kept = read("0.8 {0.0.0}|app.exe%b{1}\nroto\n7 malo\n");
        assert_eq!(kept, HashMap::from([("{0.0.0}|app.exe%b{1}".to_string(), 0.8)]));
    }

    #[test]
    fn a_family_is_heard_once() {
        // 1 explorador, 10 navegador con sus hijos 11 y 12, 20 abierto por el navegador.
        let up = HashMap::from([(1, 0), (10, 1), (11, 10), (12, 11), (20, 10)]);
        assert_eq!(root(12, &[11, 12], &up), 11);
        assert_eq!(root(20, &[10, 20], &up), 10);
        assert_eq!(root(12, &[12, 20], &up), 12);
    }
}
