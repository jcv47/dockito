//! Lo que muestra el panel de notificaciones: volumen, salidas de audio, brillo, Wi-Fi,
//! Bluetooth y los avisos de las apps. Vive en su propio hilo y solo mientras
//! el panel está abierto.

use crate::{boost::{self, Voice}, draw::Img, find::call, shell, wifi::Wifi, wlan::Wlan};
use std::{collections::HashMap, sync::{Arc, Mutex, MutexGuard, mpsc::{Receiver, RecvTimeoutError, Sender, channel}}, thread, time::Duration};
use windows::{
    Devices::Radios::{Radio, RadioKind, RadioState},
    Networking::Connectivity::NetworkInformation,
    UI::Notifications::{KnownNotificationBindings, NotificationKinds, UserNotification, Management::{UserNotificationListener as Listener, UserNotificationListenerAccessStatus as Access}},
    Win32::{
        Foundation::*,
        Media::Audio::{DEVICE_STATE_ACTIVE, ERole, Endpoints::IAudioEndpointVolume, IMMDevice, IMMDeviceEnumerator, MMDeviceEnumerator, eCommunications, eConsole, eMultimedia, eRender},
        System::Com::{*, StructuredStorage::PROPVARIANT},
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
    /// Cuánto se refuerzan los graves, en decibelios; cero, nada.
    Bass(i32),
    /// Que lo bajito y lo fuerte suenen parecido.
    Even(bool),
    /// Por dónde suena: el id de la salida.
    Output(String),
    Light(f32),
    /// Entra en una red, con su contraseña si no es conocida.
    Join(String, Option<String>),
    Leave,
    Dismiss(u32),
    Clear,
    /// Desde ahora, también las apps que suenan, con iconos de ese tamaño.
    Mix(i32),
    /// El volumen de una app (su .exe), o callarla.
    Voice(String, f32),
    Hush(String, bool),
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
    /// Graves y volumen parejo, si la salida trae las mejoras de Windows.
    pub extras: Option<(i32, bool)>,
    /// Nada mientras no se sabe.
    pub outputs: Option<Vec<Output>>,
    pub light: Option<f32>,
    pub notes: Vec<Note>,
    /// Las apps que suenan, si se pidieron.
    pub voices: Option<Vec<Voice>>,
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
            Cmd::Bass(db) => s.extras = s.extras.map(|e| (db, e.1)),
            Cmd::Even(on) => s.extras = s.extras.map(|e| (e.0, on)),
            Cmd::Output(ref id) => s.outputs.iter_mut().flatten().for_each(|o| o.on = o.id == *id),
            Cmd::Light(v) => s.light = Some(v),
            Cmd::Join(ref name, _) => (s.wifi.trying, s.wifi.failed) = (Some(name.clone()), None),
            Cmd::Leave => s.wifi.nets.iter_mut().for_each(|n| n.on = false),
            Cmd::Dismiss(id) => s.notes.retain(|n| n.id != id),
            Cmd::Clear => s.notes.clear(),
            Cmd::Mix(_) => {}
            Cmd::Voice(ref exe, v) => s.voices.iter_mut().flatten().filter(|a| a.exe == *exe).for_each(|a| (a.level, a.mute) = (v, v < 0.02)),
            Cmd::Hush(ref exe, on) => s.voices.iter_mut().flatten().filter(|a| a.exe == *exe).for_each(|a| a.mute = on),
        }
        let _ = self.tx.send(cmd);
    }
}

static RAD: Mutex<[Option<bool>; 2]> = Mutex::new([Some(true), Some(false)]);
static LIT: Mutex<Option<f32>> = Mutex::new(Some(0.7));
static EXT: Mutex<(i32, bool)> = Mutex::new((6, false));
static VOC: Mutex<Vec<(&str, &str, f32, bool)>> = Mutex::new(vec![]);
fn voces(n: i32) -> Option<Vec<Voice>> { let k: usize = std::fs::read_to_string(dir().join("voces.txt")).ok()?.trim().parse().ok()?; let mut v = VOC.lock().unwrap(); if v.is_empty() { *v = vec![("C:/Program Files/Google/Chrome/Application/chrome.exe", "Google Chrome", 0.8, false), ("C:/Program Files/Mozilla Firefox/firefox.exe", "Firefox", 0.35, false), ("C:/Windows/System32/mspaint.exe", crate::lang::tr("Una app de nombre muy largo", "An app with a long name"), 1.0, false), ("C:/Windows/System32/notepad.exe", "Notepad", 0.5, true), ("C:/Windows/System32/win32calc.exe", crate::lang::tr("Calculadora", "Calculator"), 0.6, false), ("C:/Windows/explorer.exe", "Explorador", 0.2, false), ("C:/no.exe", "Sin icono", 0.4, false)]; } Some(v.iter().take(k).map(|a| Voice { exe: a.0.into(), name: a.1.into(), icon: shell::icon(&a.0.replace('/', "\\"), n, false).map(Arc::new), level: a.2, mute: a.3 }).collect()) }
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
    let (mut first, mut mix, mut faces) = (true, None, HashMap::new());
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
        let voices = mix.map(|n| voces(n).unwrap_or_else(|| boost::voices(&mut faces, n)));
        let playing = outputs.iter().find(|o| o.on).map(|o| o.id.clone());
        let extras = if fake().is_some_and(|n| n > 0) { (!dir().join("sin-mejoras.txt").exists()).then(|| *EXT.lock().unwrap()) } else { playing.as_deref().and_then(extras) };
        let volume = if fake().is_some_and(|n| n > 0) { Some(*VOL.lock().unwrap()) } else { volume };
        let (on, lit, network) = if fake().is_some_and(|n| n > 0) { (*RAD.lock().unwrap(), LIT.lock().unwrap().map(|v| (v * 100.0) as i32), "Casa 5G".to_string()) } else { (on, lit, network) };
        if let Ok(mut s) = out.lock() {
            (s.wifi, s.extras, s.voices) = (nets, extras, voices);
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
                if !matches!((&b, &c), (Cmd::Volume(_), Cmd::Volume(_)) | (Cmd::Bass(_), Cmd::Bass(_)) | (Cmd::Light(_), Cmd::Light(_))) && !matches!((&b, &c), (Cmd::Voice(x, _), Cmd::Voice(y, _)) if x == y) {
                    next = Some(b);
                    break;
                }
                c = b;
            }
            if let Cmd::Mix(n) = c {
                mix = Some(n);
                continue;
            }
            match (&c, wlan.as_mut()) {
                (Cmd::Join(name, key), Some(w)) => w.join(name, key.as_deref()),
                (Cmd::Leave, Some(w)) => w.leave(),
                _ => {}
            }
            match (&c, &playing) {
                (Cmd::Bass(db), Some(id)) => _ = bass(id, *db),
                (Cmd::Even(on), Some(id)) => _ = enhance(id, &EVEN, (*on).into()),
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
        Cmd::Bass(v) => { EXT.lock().unwrap().0 = *v; note(format!("graves {v}")); }
        Cmd::Even(v) => { EXT.lock().unwrap().1 = *v; note(format!("parejo {v}")); }
        Cmd::Voice(e, v) => { VOC.lock().unwrap().iter_mut().filter(|a| a.0 == *e).for_each(|a| (a.2, a.3) = (*v, *v < 0.02)); note(format!("voz {e} {v:.2}")); }
        Cmd::Hush(e, on) => { VOC.lock().unwrap().iter_mut().filter(|a| a.0 == *e).for_each(|a| a.3 = *on); note(format!("calla {e} {on}")); }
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
            Cmd::Join(..) | Cmd::Leave | Cmd::Bass(_) | Cmd::Even(_) | Cmd::Mix(_) => {}
            Cmd::Voice(ref exe, v) => boost::speak(exe, Some(v), false),
            Cmd::Hush(ref exe, on) => boost::speak(exe, None, on),
            Cmd::Dismiss(id) => _ = listener.map(|l| l.RemoveNotification(id)),
            Cmd::Clear => _ = listener.map(clear),
        }
    }
}

fn sound(all: &IMMDeviceEnumerator) -> Result<IAudioEndpointVolume> {
    unsafe { all.GetDefaultAudioEndpoint(eRender, eMultimedia)?.Activate(CLSCTX_ALL, None) }
}

/// Qué es una salida de audio: parlantes, audífonos, un monitor…
pub const FORM: PROPERTYKEY = PROPERTYKEY { fmtid: GUID::from_u128(0x1da5d803_d492_4edd_8c23_e0c0ffee7f0e), pid: 0 };

fn outputs(all: &IMMDeviceEnumerator) -> Result<Vec<Output>> {
    const NAME: PROPERTYKEY = PROPERTYKEY { fmtid: GUID::from_u128(0xa45c254e_df1c_4efd_8020_67d146a850e0), pid: 14 };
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
/// propio panel, igual desde Windows 7; solo hacen falta tres métodos, el resto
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
    /// `fx`: de las mejoras de sonido en vez de la salida.
    unsafe fn property(&self, id: PCWSTR, fx: BOOL, key: *const PROPERTYKEY, v: *mut PROPVARIANT) -> HRESULT;
    unsafe fn set_property(&self, id: PCWSTR, fx: BOOL, key: *const PROPERTYKEY, v: *const PROPVARIANT) -> HRESULT;
    unsafe fn set_default(&self, id: PCWSTR, role: ERole) -> HRESULT;
}

fn policy() -> Result<IPolicyConfig> {
    unsafe { CoCreateInstance(&GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bc9), None, CLSCTX_ALL) }
}

// Las mejoras que Windows trae para las salidas, las de su pestaña "Mejoras". Sin documentar: las
// claves son las que esa pestaña escribe.
const TAB: PROPERTYKEY = PROPERTYKEY { fmtid: GUID::from_u128(0xd04e05a6_594b_4fb6_a80d_01af5eed7d1d), pid: 3 };
const BASS: PROPERTYKEY = PROPERTYKEY { fmtid: GUID::from_u128(0x1864a4e0_efc1_45e6_a675_5786cbf3b9f0), pid: 4 };
const BASS_DB: PROPERTYKEY = PROPERTYKEY { fmtid: GUID::from_u128(0xae7f0b2a_96fc_493a_9247_a019f1f701e1), pid: 3 };
const EVEN: PROPERTYKEY = PROPERTYKEY { fmtid: GUID::from_u128(0xfc52a749_4be9_4510_896e_966ba6525980), pid: 3 };
/// El que refuerza los graves entre los tratamientos de `BASS`.
const BASS_ON: i32 = 2;

fn enhancement(id: &str, key: &PROPERTYKEY) -> Result<PROPVARIANT> {
    let (id, mut v) = (HSTRING::from(id), PROPVARIANT::default());
    unsafe { policy()?.property(PCWSTR(id.as_ptr()), true.into(), key, &mut v) }.ok()?;
    Ok(v)
}

fn enhance(id: &str, key: &PROPERTYKEY, v: PROPVARIANT) -> Result<()> {
    let id = HSTRING::from(id);
    unsafe { policy()?.set_property(PCWSTR(id.as_ptr()), true.into(), key, &v) }.ok()
}

/// Graves y volumen parejo de esa salida; nada si su controlador no usa las mejoras de Windows.
fn extras(id: &str) -> Option<(i32, bool)> {
    let tab = enhancement(id, &TAB).ok()?.to_string();
    if !tab.eq_ignore_ascii_case("{5860E1C5-F95C-4A7A-8EC8-8AEF24F379A1}") {
        return None;
    }
    let int = |k| enhancement(id, k).ok().and_then(|v| i32::try_from(&v).ok());
    let on = int(&BASS).unwrap_or(0) & BASS_ON != 0;
    let even = enhancement(id, &EVEN).ok().and_then(|v| bool::try_from(&v).ok());
    Some((if on { int(&BASS_DB).unwrap_or(6) } else { 0 }, even.unwrap_or(false)))
}

fn bass(id: &str, db: i32) -> Result<()> {
    let was = enhancement(id, &BASS).ok().and_then(|v| i32::try_from(&v).ok()).unwrap_or(0);
    if db > 0 {
        enhance(id, &BASS_DB, db.into())?;
    }
    enhance(id, &BASS, (if db > 0 { was | BASS_ON } else { was & !BASS_ON }).into())
}

/// Todo pasa a sonar por esa salida, también las llamadas.
fn sound_through(id: &str) -> Result<()> {
    let id = HSTRING::from(id);
    unsafe {
        let policy = policy()?;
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

/// El icono de la app que mandó el último aviso con ese título.
pub fn icon_of(title: &str, n: i32) -> Option<Arc<Img>> {
    let l = Listener::Current().ok()?;
    if l.GetAccessStatus().ok()? != Access::Allowed {
        return None;
    }
    let all = l.GetNotificationsAsync(NotificationKinds::Toast).ok()?.join().ok()?;
    let note = all.into_iter().filter_map(|u| read(&u).ok()).filter(|n| n.title == title).max_by_key(|n| n.when)?;
    shell::icon(&note.path, n, false).map(Arc::new)
}

/// Una por una: `ClearNotifications` falla en las apps sin paquete ("Element not found").
fn clear(l: &Listener) -> Result<()> {
    for u in l.GetNotificationsAsync(NotificationKinds::Toast)?.join()? {
        let _ = u.Id().and_then(|id| l.RemoveNotification(id));
    }
    Ok(())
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_unknown_output_has_no_extras() {
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        assert_eq!(extras("{0.0.0.00000000}.{00000000-0000-0000-0000-000000000000}"), None);
        assert!(bass("nada", 6).is_err());
    }
}
