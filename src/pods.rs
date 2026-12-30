//! Los audífonos Bluetooth que se acaban de conectar: cómo se llaman y cuánta batería les queda.
//!
//! Windows avisa cuando cambia la salida de sonido; hasta entonces aquí no corre nada.

use crate::quick::FORM;
use std::{sync::Mutex, thread, time::Duration};
use windows::{
    Devices::{Bluetooth::Advertisement::*, Enumeration::{DeviceInformation, DeviceInformationKind}},
    Foundation::{IPropertyValue, TypedEventHandler},
    Storage::Streams::DataReader,
    Win32::{
        Foundation::{HWND, LPARAM, PROPERTYKEY, WPARAM},
        Media::Audio::*,
        System::Com::{CLSCTX_ALL, CoCreateInstance, CoInitializeEx, COINIT_MULTITHREADED, STGM_READ, StructuredStorage::PropVariantToGUID},
        UI::WindowsAndMessaging::PostMessageW,
    },
    core::{GUID, HSTRING, Interface, PCWSTR, Result, implement},
};

/// Lo que llega con el mensaje: cambió la salida, llegó una emisión de unos AirPods, o ya se sabe qué son.
pub const CHANGED: usize = 0;
pub const HEARD: usize = 1;
pub const KNOWN: usize = 2;

#[derive(Clone, Default, PartialEq)]
pub struct Buds {
    pub name: String,
    /// Un parlante, no audífonos.
    pub speaker: bool,
    pub charge: Option<u8>,
    /// Izquierdo, derecho y estuche: carga y si se está cargando. Solo unos AirPods lo cuentan.
    pub parts: [Part; 3],
}

pub type Part = Option<(u8, bool)>;

/// Lo último que se averiguó. `None`: la salida de ahora no es Bluetooth.
static FOUND: Mutex<Option<Buds>> = Mutex::new(None);

pub fn found() -> Option<Buds> {
    FOUND.lock().ok()?.clone()
}

fn tell(hwnd: isize, msg: u32, what: usize, more: isize) {
    let _ = unsafe { PostMessageW(Some(HWND(hwnd as *mut _)), msg, WPARAM(what), LPARAM(more)) };
}

#[implement(IMMNotificationClient)]
struct Ear(isize, u32);

impl IMMNotificationClient_Impl for Ear_Impl {
    fn OnDefaultDeviceChanged(&self, flow: EDataFlow, role: ERole, _: &PCWSTR) -> Result<()> {
        if flow == eRender && role == eMultimedia {
            tell(self.0, self.1, CHANGED, 0);
        }
        Ok(())
    }
    fn OnDeviceStateChanged(&self, _: &PCWSTR, _: DEVICE_STATE) -> Result<()> {
        Ok(())
    }
    fn OnDeviceAdded(&self, _: &PCWSTR) -> Result<()> {
        Ok(())
    }
    fn OnDeviceRemoved(&self, _: &PCWSTR) -> Result<()> {
        Ok(())
    }
    fn OnPropertyValueChanged(&self, _: &PCWSTR, _: &PROPERTYKEY) -> Result<()> {
        Ok(())
    }
}

/// Mientras viva, `msg` llega a la ventana con `CHANGED` cada vez que el sonido pasa a otra salida.
pub struct Listener(IMMDeviceEnumerator, IMMNotificationClient);

impl Listener {
    pub fn new(hwnd: HWND, msg: u32) -> Option<Self> {
        let all: IMMDeviceEnumerator = unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) }.ok()?;
        let ear: IMMNotificationClient = Ear(hwnd.0 as isize, msg).into();
        unsafe { all.RegisterEndpointNotificationCallback(&ear) }.ok()?;
        Some(Self(all, ear))
    }
}

impl Drop for Listener {
    fn drop(&mut self) {
        let _ = unsafe { self.0.UnregisterEndpointNotificationCallback(&self.1) };
    }
}

/// Mira en otro hilo qué salida es. La batería puede tardar unos segundos más: avisa otra vez.
pub fn look(hwnd: HWND, msg: u32) {
    let to = hwnd.0 as isize;
    thread::spawn(move || {
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        let seen = current().ok().flatten();
        let put = |b: Option<Buds>| {
            if let Ok(mut f) = FOUND.lock() {
                *f = b;
            }
            tell(to, msg, KNOWN, 0);
        };
        put(seen.as_ref().map(|s| s.0.clone()));
        let Some((mut buds, body)) = seen else { return };
        for _ in 0..5 {
            if let Some(n) = charge(&body) {
                buds.charge = Some(n);
                return put(Some(buds));
            }
            thread::sleep(Duration::from_secs(1));
        }
    });
}

const fn key(fmtid: u128, pid: u32) -> PROPERTYKEY {
    PROPERTYKEY { fmtid: GUID::from_u128(fmtid), pid }
}

/// La salida de ahora si es Bluetooth, y el aparato al que pertenece.
fn current() -> Result<Option<(Buds, GUID)>> {
    if let Ok(t) = std::fs::read_to_string(crate::shell::dir().join("audifonos.txt")) { let t: Vec<&str> = t.trim().split('|').collect(); if t[0].is_empty() { return Ok(None); } return Ok(Some((Buds { name: t[0].into(), speaker: t[1] == "1", ..Default::default() }, GUID::zeroed()))); }
    // Por dónde se conecta, el nombre del aparato y a cuál pertenece.
    const BUS: PROPERTYKEY = key(0xa45c254e_df1c_4efd_8020_67d146a850e0, 24);
    const NAME: PROPERTYKEY = key(0x026e516e_b814_414b_83cd_856d6fef4822, 2);
    const BODY: PROPERTYKEY = key(0x8c7ed206_3f8a_4827_b3ab_ae9e1faefc6c, 2);
    unsafe {
        let all: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let about = all.GetDefaultAudioEndpoint(eRender, eMultimedia)?.OpenPropertyStore(STGM_READ)?;
        if !about.GetValue(&BUS)?.to_string().to_uppercase().starts_with("BTH") {
            return Ok(None);
        }
        let form = u32::try_from(&about.GetValue(&FORM)?).unwrap_or(3);
        let buds = Buds { name: about.GetValue(&NAME)?.to_string(), speaker: form == 1, ..Default::default() };
        Ok(Some((buds, PropVariantToGUID(&about.GetValue(&BODY)?)?)))
    }
}

/// El porcentaje que muestra la Configuración de Windows, si el aparato lo dice.
fn charge(body: &GUID) -> Option<u8> {
    if let Ok(t) = std::fs::read_to_string(crate::shell::dir().join("audifonos.txt")) { std::thread::sleep(Duration::from_millis(800)); return t.trim().split('|').nth(2)?.parse().ok(); }
    let what = HSTRING::from("{104EA319-6EE2-4701-BD47-8DDBF425BBE5} 2");
    let which = HSTRING::from(format!("System.Devices.ContainerId:=\"{{{body:?}}}\""));
    let list: windows_collections::IIterable<HSTRING> = vec![what.clone()].into();
    let all = DeviceInformation::FindAllAsyncWithKindAqsFilterAndAdditionalProperties(&which, &list, DeviceInformationKind::Device).ok()?.join().ok()?;
    all.into_iter().find_map(|d| d.Properties().ok()?.Lookup(&what).ok()?.cast::<IPropertyValue>().ok()?.GetUInt8().ok()).filter(|n| *n <= 100)
}

/// Escucha lo que unos AirPods cuentan al aire. Solo mientras su tarjeta está a la vista.
pub struct Radar(BluetoothLEAdvertisementWatcher);

impl Radar {
    pub fn new(hwnd: HWND, msg: u32) -> Option<Self> {
        let to = hwnd.0 as isize;
        let w = BluetoothLEAdvertisementWatcher::new().ok()?;
        w.Received(&TypedEventHandler::new(move |_, e: windows::core::Ref<BluetoothLEAdvertisementReceivedEventArgs>| {
            let e = e.ok()?;
            // ponytail: los de al lado se descartan por lejanos; dos pares juntos se confundirían.
            if e.RawSignalStrengthInDBm()? < -60 {
                return Ok(());
            }
            for m in e.Advertisement()?.GetManufacturerDataByCompanyId(0x004c)? {
                let r = DataReader::FromBuffer(&m.Data()?)?;
                let mut b = vec![0; r.UnconsumedBufferLength()? as usize];
                r.ReadBytes(&mut b)?;
                if let Some(raw) = near(&b) {
                    tell(to, msg, HEARD, raw as isize);
                }
            }
            Ok(())
        })).ok()?;
        w.Start().ok()?;
        Some(Self(w))
    }
}

impl Drop for Radar {
    fn drop(&mut self) {
        let _ = self.0.Stop();
    }
}

/// De una emisión de Apple, los tres bytes de estado y batería si es de unos audífonos.
/// Sin documentar: el orden es el que usa AirPodsDesktop.
fn near(b: &[u8]) -> Option<u32> {
    (b.len() == 27 && b[..2] == [7, 25]).then(|| u32::from_le_bytes([b[5], b[6], b[7], 0]))
}

/// Izquierdo, derecho y estuche. Emite uno de los dos, y el suyo va primero.
pub fn parts(raw: u32) -> [Part; 3] {
    let nib = |at: u32| (raw >> at & 15) as u8;
    let one = |at: u32, bit: u32| Some(nib(at)).filter(|n| *n <= 10).map(|n| (n * 10, raw >> bit & 1 == 1));
    let (mine, other, case) = (one(8, 20), one(12, 21), one(16, 22));
    if raw >> 5 & 1 == 1 { [mine, other, case] } else { [other, mine, case] }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn airpods() {
        let mut b = [0u8; 27];
        (b[0], b[1], b[5], b[6], b[7]) = (7, 25, 0x20, 0x89, 0x1f);
        // Emite el izquierdo: 90 % cargando, el otro 80 %, y el estuche no contesta.
        let raw = near(&b).unwrap();
        assert_eq!(parts(raw), [Some((90, true)), Some((80, false)), None]);
        b[5] = 0;
        assert_eq!(parts(near(&b).unwrap()), [Some((80, false)), Some((90, true)), None]);
        b[1] = 24;
        assert!(near(&b).is_none() && near(&b[..5]).is_none());
    }
}
