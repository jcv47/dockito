//! Lo que muestra el panel de notificaciones: volumen, salidas de audio, brillo, Wi-Fi,
//! Bluetooth y los avisos de las apps. Vive en su propio hilo y solo mientras
//! el panel está abierto.

use crate::{draw::Img, find::call, shell, wifi::Wifi, wlan::Wlan};
use std::{collections::HashMap, sync::{Arc, Mutex, MutexGuard, mpsc::{Receiver, RecvTimeoutError, Sender, channel}}, thread, time::Duration};
use windows::{
    Devices::Radios::{Radio, RadioKind, RadioState},
    Networking::Connectivity::NetworkInformation,
    UI::Notifications::{KnownNotificationBindings, NotificationKinds, UserNotification, Management::{UserNotificationListener as Listener, UserNotificationListenerAccessStatus as Access}},
    Win32::{
        Foundation::*,
        Media::Audio::{DEVICE_STATE_ACTIVE, ERole, Endpoints::IAudioEndpointVolume, IMMDevice, IMMDeviceEnumerator, MMDeviceEnumerator, eCommunications, eConsole, eMultimedia, eRender},
        System::Com::*,
        UI::WindowsAndMessaging::PostMessageW,
    },
    core::*,
};

#[derive(Clone, PartialEq)]
pub enum Cmd {
    /// Enciende o apaga: 0 Wi-Fi, 1 Bluetooth.
    Radio(usize, bool),
    Volume(f32),
    Mute(bool),
    /// Por dónde suena: el id de la salida.
    Output(String),
    Light(f32),
    /// Entra en una red, con su contraseña si no es conocida.
    Join(String, Option<String>),
    Leave,
    Dismiss(u32),
    Clear,
}

/// Una salida de audio.
pub struct Output {
    pub id: String,
    pub name: String,
    pub glyph: &'static str,
    /// Es la que suena.
    pub on: bool,
}

pub struct Note {
    pub id: u32,
    pub app: String,
    pub title: String,
    pub body: String,
    /// Cómo abrir la app, si se sabe.
    pub path: String,
    /// En las unidades de `shell::now`.
    pub when: i64,
    pub icon: Option<Arc<Img>>,
}

#[derive(Default)]
pub struct State {
    /// Nada si el PC no lo tiene.
    pub radios: [Option<bool>; 2],
    pub network: String,
    pub wifi: Wifi,
    pub volume: Option<(f32, bool)>,
    /// Nada mientras no se sabe.
    pub outputs: Option<Vec<Output>>,
    pub light: Option<f32>,
    pub notes: Vec<Note>,
    /// Si Windows deja leer los avisos; nada mientras no se sabe.
    pub allowed: Option<bool>,
}

pub struct Quick {
    tx: Sender<Cmd>,
    state: Arc<Mutex<State>>,
}

impl Quick {
    /// `n`: tamaño de los iconos, o cero sin los avisos; sin él, solo interesa el sonido.
    /// `wifi`: también las redes. Con cada cambio envía `msg` a `hwnd`.
    pub fn new(hwnd: HWND, msg: u32, n: Option<i32>, wifi: bool) -> Self {
        let (tx, rx) = channel();
        let state = Arc::new(Mutex::new(State::default()));
        let (out, hwnd) = (state.clone(), hwnd.0 as isize);
        thread::spawn(move || {
            let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
            work(&rx, &out, n, wifi, || {
                let _ = unsafe { PostMessageW(Some(HWND(hwnd as *mut _)), msg, WPARAM(0), LPARAM(0)) };
            });
        });
        Self { tx, state }
    }

    pub fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Pasa a sonar por la salida número `i`.
    pub fn pick(&self, i: usize) {
        let id = self.state().outputs.as_ref().and_then(|o| Some(o.get(i)?.id.clone()));
        id.into_iter().for_each(|id| self.send(Cmd::Output(id)));
    }

    /// Lo que se pide se da por hecho; si Windows no lo acepta, se corrige solo.
    pub fn send(&self, cmd: Cmd) {
        let mut s = self.state();
        match cmd {
            Cmd::Radio(i, on) => s.radios[i] = Some(on),
            Cmd::Volume(v) => s.volume = Some((v, false)),
            Cmd::Mute(on) => s.volume = s.volume.map(|v| (v.0, on)),
            Cmd::Output(ref id) => s.outputs.iter_mut().flatten().for_each(|o| o.on = o.id == *id),
            Cmd::Light(v) => s.light = Some(v),
            Cmd::Join(ref name, _) => (s.wifi.trying, s.wifi.failed) = (Some(name.clone()), None),
            Cmd::Leave => s.wifi.nets.iter_mut().for_each(|n| n.on = false),
            Cmd::Dismiss(id) => s.notes.retain(|n| n.id != id),
            Cmd::Clear => s.notes.clear(),
        }
        let _ = self.tx.send(cmd);
    }
}

static RAD: Mutex<[Option<bool>; 2]> = Mutex::new([Some(true), Some(false)]);
static LIT: Mutex<Option<f32>> = Mutex::new(Some(0.7));
static NOW: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
static VOL: Mutex<(f32, bool)> = Mutex::new((0.4, false));
fn dir() -> std::path::PathBuf { std::path::PathBuf::from(std::env::var("APPDATA").unwrap()).join("Dockito") }
fn note(t: String) { use std::io::Write; if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(dir().join("depura.txt")) { let _ = writeln!(f, "{t}"); } }
fn fake() -> Option<usize> { std::fs::read_to_string(dir().join("simula.txt")).ok()?.trim().parse().ok() }

fn work(rx: &Receiver<Cmd>, out: &Mutex<State>, n: Option<i32>, wifi: bool, tell: impl Fn()) {
    let devices: Option<IMMDeviceEnumerator> = unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) }.ok();
    // El brillo solo se puede cambiar en la pantalla de un portátil.
    let screen = shell::battery().filter(|_| n.is_some() && !wifi).and_then(|_| wmi("WmiMonitorBrightnessMethods"));
    let radios = n.and_then(|_| radios().ok()).unwrap_or_default();
    let listener = n.filter(|n| *n > 0).and_then(|_| Listener::Current().ok());
    let access = |l: &Listener| -> Result<bool> {
        let mut a = l.GetAccessStatus()?;
        if a == Access::Unspecified {
            a = l.RequestAccessAsync()?.join()?;
        }
        Ok(a == Access::Allowed)
    };
    let mut icons: HashMap<String, Option<Arc<Img>>> = HashMap::new();
    let mut first = true;
    let mut wlan = None;
    loop {
        // Cada vez: la salida pudo cambiar, o desconectarse.
        let sound = devices.as_ref().and_then(|d| sound(d).ok());
        let outputs = devices.as_ref().and_then(|d| outputs(d).ok()).unwrap_or_default();
        let real = outputs.len();
        let outputs = match fake() { None => outputs, Some(n) => (0..n).map(|i| Output { id: format!("{i}"), name: ["Altavoces (Realtek(R) Audio)", "Audífonos (AirPods Pro de prueba, nombre muy largo)", "LG ULTRAGEAR (NVIDIA High Definition Audio)", "Headset (USB)"][i % 4].into(), glyph: ["\u{e7f5}", "\u{e7f6}", "\u{e7f4}", "\u{e95b}"][i % 4], on: i == NOW.load(std::sync::atomic::Ordering::Relaxed) }).collect() };
        let _ = real;
        let volume = sound.as_ref().and_then(|s| unsafe { Some((s.GetMasterVolumeLevelScalar().ok()?, s.GetMute().ok()?.as_bool())) });
        let lit = screen.as_ref().and_then(|_| wmi("WmiMonitorBrightness")).and_then(|o| unsafe { call(&o, w!("CurrentBrightness"), vec![]) }.ok()).and_then(|v| i32::try_from(&v).ok());
        let on = [0, 1].map(|i| radios[i].as_ref().and_then(|r| Some(r.State().ok()? == RadioState::On)));
        let network = NetworkInformation::GetInternetConnectionProfile().and_then(|p| p.ProfileName()).unwrap_or_default().to_string();
        if wifi {
            wlan = wlan.or_else(Wlan::open);
        }
        let nets = wlan.as_mut().map_or(Wifi { ready: true, ..Default::default() }, Wlan::look);
        let volume = if fake().is_some_and(|n| n > 0) { Some(*VOL.lock().unwrap()) } else { volume };
        let (on, lit, network) = if fake().is_some_and(|n| n > 0) { (*RAD.lock().unwrap(), LIT.lock().unwrap().map(|v| (v * 100.0) as i32), "Casa 5G".to_string()) } else { (on, lit, network) };
        if let Ok(mut s) = out.lock() {
            s.wifi = nets;
            (s.volume, s.radios, s.network, s.outputs) = (volume, on, network, Some(outputs));
            s.light = lit.map(|v| v as f32 / 100.0);
        }
        if std::mem::take(&mut first) {
            tell(); // Los avisos pueden tardar un poco más.
        }
        let allowed = listener.as_ref().is_some_and(|l| access(l).unwrap_or(false));
        let notes = listener.as_ref().filter(|_| allowed).zip(n).and_then(|(l, n)| notes(l, n, &mut icons).ok()).unwrap_or_default();
        if let Ok(mut s) = out.lock() {
            (s.allowed, s.notes) = (Some(allowed), notes);
        }
        tell();
        let mut next = match rx.recv_timeout(Duration::from_millis(if busy(&wlan) { 300 } else { 1500 })) {
            Ok(c) => Some(c),
            Err(RecvTimeoutError::Timeout) => None,
            // Aunque se cierre la tarjeta, una contraseña mala no debe quedar guardada.
            Err(RecvTimeoutError::Disconnected) if busy(&wlan) => {
                thread::sleep(Duration::from_millis(300));
                None
            }
            Err(RecvTimeoutError::Disconnected) => return,
        };
        while let Some(mut c) = next.take() {
            // Al arrastrar llegan muchos seguidos: solo importa el último.
            while let Ok(b) = rx.try_recv() {
                if !matches!((&b, &c), (Cmd::Volume(_), Cmd::Volume(_)) | (Cmd::Light(_), Cmd::Light(_))) {
                    next = Some(b);
                    break;
                }
                c = b;
            }
            match (&c, wlan.as_mut()) {
                (Cmd::Join(name, key), Some(w)) => w.join(name, key.as_deref()),
                (Cmd::Leave, Some(w)) => w.leave(),
                _ => {}
            }
            obey(&c, sound.as_ref(), screen.as_ref(), &radios, listener.as_ref());
            next = next.or_else(|| rx.recv_timeout(Duration::from_millis(250)).ok());
        }
    }
}

fn busy(w: &Option<Wlan>) -> bool {
    w.as_ref().is_some_and(Wlan::busy)
}

fn obey(c: &Cmd, a: Option<&IAudioEndpointVolume>, b: Option<&IDispatch>, d: &[Option<Radio>; 2], e: Option<&Listener>) {
    match c {
        Cmd::Volume(v) => *VOL.lock().unwrap() = (*v, false),
        Cmd::Radio(i, on) => { RAD.lock().unwrap()[*i] = Some(*on); note(format!("radio {i} {on}")); }
        Cmd::Light(v) => *LIT.lock().unwrap() = Some(*v),
        Cmd::Mute(m) => VOL.lock().unwrap().1 = *m,
        Cmd::Output(id) => { NOW.store(id.parse().unwrap_or(0), std::sync::atomic::Ordering::Relaxed); note(format!("salida {id}: Windows responde {:?}", sound_through(id))); }
        _ => {}
    }
    if matches!(c, Cmd::Volume(_) | Cmd::Mute(_)) { note(format!("volumen {:?}", *VOL.lock().unwrap())); }
    obey2(c, a, b, d, e)
}

fn obey2(c: &Cmd, sound: Option<&IAudioEndpointVolume>, screen: Option<&IDispatch>, radios: &[Option<Radio>; 2], listener: Option<&Listener>) {
    unsafe {
        match *c {
            Cmd::Volume(v) => {
                if let Some(s) = sound {
                    let _ = s.SetMasterVolumeLevelScalar(v, std::ptr::null());
                    let _ = s.SetMute(false, std::ptr::null());
                }
            }
            Cmd::Mute(on) => _ = sound.map(|s| s.SetMute(on, std::ptr::null())),
            Cmd::Output(ref id) => _ = sound_through(id),
            Cmd::Light(v) => _ = screen.map(|s| call(s, w!("WmiSetBrightness"), vec![1i32.into(), ((v * 100.0).round() as i32).into()])),
            Cmd::Radio(i, on) => _ = radios[i].as_ref().map(|r| r.SetStateAsync(if on { RadioState::On } else { RadioState::Off }).and_then(|r| r.join())),
            Cmd::Join(..) | Cmd::Leave => {}
            Cmd::Dismiss(id) => _ = listener.map(|l| l.RemoveNotification(id)),
            Cmd::Clear => _ = listener.map(|l| l.ClearNotifications()),
        }
    }
}

fn sound(all: &IMMDeviceEnumerator) -> Result<IAudioEndpointVolume> {
    unsafe { all.GetDefaultAudioEndpoint(eRender, eMultimedia)?.Activate(CLSCTX_ALL, None) }
}

fn outputs(all: &IMMDeviceEnumerator) -> Result<Vec<Output>> {
    const NAME: PROPERTYKEY = PROPERTYKEY { fmtid: GUID::from_u128(0xa45c254e_df1c_4efd_8020_67d146a850e0), pid: 14 };
    const FORM: PROPERTYKEY = PROPERTYKEY { fmtid: GUID::from_u128(0x1da5d803_d492_4edd_8c23_e0c0ffee7f0e), pid: 0 };
    unsafe {
        let id = |d: &IMMDevice| -> Result<String> {
            let p = d.GetId()?;
            let s = p.to_string().unwrap_or_default();
            CoTaskMemFree(Some(p.0 as *const _));
            Ok(s)
        };
        let now = all.GetDefaultAudioEndpoint(eRender, eMultimedia).and_then(|d| id(&d)).unwrap_or_default();
        let list = all.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)?;
        let read = |i| -> Result<Output> {
            let d = list.Item(i)?;
            let (id, about) = (id(&d)?, d.OpenPropertyStore(STGM_READ)?);
            let glyph = match about.GetValue(&FORM).ok().and_then(|v| u32::try_from(&v).ok()) {
                Some(3) => "\u{e7f6}",     // Audífonos
                Some(5) => "\u{e95b}",     // Con micrófono
                Some(8 | 9) => "\u{e7f4}", // Un monitor o un televisor
                _ => "\u{e7f5}",
            };
            Ok(Output { name: about.GetValue(&NAME)?.to_string(), glyph, on: id == now, id })
        };
        Ok((0..list.GetCount()?).filter_map(|i| read(i).ok()).collect())
    }
}

/// Windows no documenta cómo cambiar de salida. Esta interfaz es la que usa su
/// propio panel, igual desde Windows 7; solo hace falta un método, el resto
/// guarda su sitio. Si algún día falta, no pasa nada al elegir.
#[interface("f8679f50-850a-41cf-9c72-430f290290c8")]
unsafe trait IPolicyConfig: IUnknown {
    unsafe fn mix_format(&self) -> HRESULT;
    unsafe fn format(&self) -> HRESULT;
    unsafe fn reset_format(&self) -> HRESULT;
    unsafe fn set_format(&self) -> HRESULT;
    unsafe fn period(&self) -> HRESULT;
    unsafe fn set_period(&self) -> HRESULT;
    unsafe fn share_mode(&self) -> HRESULT;
    unsafe fn set_share_mode(&self) -> HRESULT;
    unsafe fn property(&self) -> HRESULT;
    unsafe fn set_property(&self) -> HRESULT;
    unsafe fn set_default(&self, id: PCWSTR, role: ERole) -> HRESULT;
}

/// Todo pasa a sonar por esa salida, también las llamadas.
fn sound_through(id: &str) -> Result<()> {
    let id = HSTRING::from(id);
    unsafe {
        let policy: IPolicyConfig = CoCreateInstance(&GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bc9), None, CLSCTX_ALL)?;
        [eConsole, eMultimedia, eCommunications].into_iter().try_for_each(|r| policy.set_default(PCWSTR(id.as_ptr()), r).ok())
    }
}

fn radios() -> Result<[Option<Radio>; 2]> {
    let _ = Radio::RequestAccessAsync()?.join();
    let all: Vec<Radio> = Radio::GetRadiosAsync()?.join()?.into_iter().collect();
    Ok([RadioKind::WiFi, RadioKind::Bluetooth].map(|k| all.iter().find(|r| r.Kind().is_ok_and(|x| x == k)).cloned()))
}

/// Primer objeto de esa clase entre los que describen los monitores.
fn wmi(class: &str) -> Option<IDispatch> {
    unsafe {
        let root: IDispatch = CoGetObject(w!("winmgmts:{impersonationLevel=impersonate}!root/wmi"), None).ok()?;
        let all = call(&root, w!("ExecQuery"), vec![format!("SELECT * FROM {class}").as_str().into()]).ok()?;
        let one = call(&IDispatch::try_from(&all).ok()?, w!("ItemIndex"), vec![0i32.into()]).ok()?;
        IDispatch::try_from(&one).ok()
    }
}

fn notes(l: &Listener, n: i32, icons: &mut HashMap<String, Option<Arc<Img>>>) -> Result<Vec<Note>> {
    let mut out: Vec<Note> = l.GetNotificationsAsync(NotificationKinds::Toast)?.join()?.into_iter().filter_map(|u| read(&u).ok()).collect();
    out.sort_by_key(|n| std::cmp::Reverse(n.when));
    for note in &mut out {
        note.icon = icons.entry(note.path.clone()).or_insert_with(|| shell::icon(&note.path, n, false).map(Arc::new)).clone();
    }
    Ok(out)
}

fn read(u: &UserNotification) -> Result<Note> {
    let texts = u.Notification()?.Visual()?.GetBinding(&KnownNotificationBindings::ToastGeneric()?)?.GetTextElements()?;
    let mut texts = texts.into_iter().filter_map(|t| Some(t.Text().ok()?.to_string().replace(['\r', '\n'], " ")));
    // Hay apps de escritorio de las que Windows no dice el nombre.
    let app = u.AppInfo();
    Ok(Note {
        id: u.Id()?,
        app: app.as_ref().ok().and_then(|a| a.DisplayInfo().ok()?.DisplayName().ok()).unwrap_or_default().to_string(),
        path: app.as_ref().ok().and_then(|a| a.AppUserModelId().ok()).map_or(String::new(), |id| format!(r"shell:AppsFolder\{id}")),
        title: texts.next().unwrap_or_default(),
        body: texts.collect::<Vec<_>>().join(" "),
        when: u.CreationTime()?.UniversalTime,
        icon: None,
    })
}
