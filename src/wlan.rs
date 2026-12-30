//! El servicio de Wi-Fi de Windows. Se busca al usarlo y no al arrancar: hay
//! Windows que no lo traen, y ahí Dockito ni siquiera abriría.

use crate::{shell, wifi::{Fail, Lock, Net, Wifi, profile, tidy}};
use std::{ffi::c_void, ptr::{null, null_mut}, sync::Mutex, time::{Duration, Instant}};
use windows::{Win32::{Foundation::*, NetworkManagement::WiFi::*}, core::*};

macro_rules! wlan {
    ($($name:ident($($a:ident: $t:ty),*);)*) => {$(
        #[allow(non_snake_case)]
        unsafe fn $name($($a: $t),*) -> u32 {
            let Some(f) = shell::function(w!("wlanapi.dll"), PCSTR(concat!(stringify!($name), "\0").as_ptr())) else { return ERROR_PROC_NOT_FOUND.0 };
            unsafe { std::mem::transmute::<_, unsafe extern "system" fn($($t),*) -> u32>(f)($($a),*) }
        }
    )*};
}

wlan! {
    WlanOpenHandle(version: u32, no: *const c_void, got: *mut u32, h: *mut HANDLE);
    WlanCloseHandle(h: HANDLE, no: *const c_void);
    WlanFreeMemory(p: *const c_void);
    WlanEnumInterfaces(h: HANDLE, no: *const c_void, out: *mut *mut WLAN_INTERFACE_INFO_LIST);
    WlanGetAvailableNetworkList(h: HANDLE, id: *const GUID, flags: u32, no: *const c_void, out: *mut *mut WLAN_AVAILABLE_NETWORK_LIST);
    WlanScan(h: HANDLE, id: *const GUID, ssid: *const c_void, data: *const c_void, no: *const c_void);
    WlanSetProfile(h: HANDLE, id: *const GUID, flags: u32, xml: PCWSTR, safety: PCWSTR, replace: BOOL, no: *const c_void, why: *mut u32);
    WlanDeleteProfile(h: HANDLE, id: *const GUID, name: PCWSTR, no: *const c_void);
    WlanConnect(h: HANDLE, id: *const GUID, how: *const WLAN_CONNECTION_PARAMETERS, no: *const c_void);
    WlanDisconnect(h: HANDLE, id: *const GUID, no: *const c_void);
    WlanRegisterNotification(h: HANDLE, from: u32, once: BOOL, call: WLAN_NOTIFICATION_CALLBACK, with: *const c_void, no: *const c_void, before: *mut u32);
}

/// El perfil del último intento que terminó, y por qué (cero: bien).
static ENDED: Mutex<Option<(String, u32)>> = Mutex::new(None);

unsafe extern "system" fn told(what: *mut L2_NOTIFICATION_DATA, _: *mut c_void) {
    unsafe {
        let Some(w) = what.as_ref() else { return };
        let end = [wlan_notification_acm_connection_complete.0, wlan_notification_acm_connection_attempt_fail.0].contains(&(w.NotificationCode as i32));
        if w.NotificationSource == WLAN_NOTIFICATION_SOURCE_ACM && end && !w.pData.is_null() && w.dwDataSize as usize >= std::mem::offset_of!(WLAN_CONNECTION_NOTIFICATION_DATA, strProfileXml) {
            let d = w.pData.cast::<WLAN_CONNECTION_NOTIFICATION_DATA>();
            *ENDED.lock().unwrap_or_else(|e| e.into_inner()) = Some((text(&(*d).strProfileName), (*d).wlanReasonCode));
        }
    }
}

struct Try {
    net: String,
    profile: String,
    at: Instant,
    /// El perfil se acaba de crear: si no sirve, no se deja guardado.
    fresh: bool,
}

pub struct Wlan {
    h: HANDLE,
    id: GUID,
    scan: Option<Instant>,
    trying: Option<Try>,
    seen: Wifi,
}

impl Wlan {
    /// El primer adaptador, si hay.
    pub fn open() -> Option<Self> {
        unsafe {
            let (mut h, mut v) = (HANDLE::default(), 0);
            if WlanOpenHandle(2, null(), &mut v, &mut h) != 0 {
                return None;
            }
            let mut me = Self { h, id: GUID::zeroed(), scan: None, trying: None, seen: Wifi::default() };
            let mut list = null_mut();
            if WlanEnumInterfaces(h, null(), &mut list) != 0 {
                return None;
            }
            // ponytail: con dos adaptadores solo se usa el primero.
            let id = ((*list).dwNumberOfItems > 0).then(|| (&raw const (*list).InterfaceInfo[0].InterfaceGuid).read_unaligned());
            WlanFreeMemory(list.cast());
            me.id = id?;
            WlanRegisterNotification(h, WLAN_NOTIFICATION_SOURCE_ACM.0, true.into(), Some(told), null(), null(), null_mut());
            Some(me)
        }
    }

    pub fn busy(&self) -> bool {
        self.trying.is_some()
    }

    /// Lo que hay ahora. Cada poco pide buscar otra vez.
    pub fn look(&mut self) -> Wifi {
        // Buscar mientras se conecta puede estropear el intento.
        if self.trying.is_none() && self.scan.is_none_or(|t| t.elapsed() > Duration::from_secs(12)) {
            unsafe { WlanScan(self.h, &self.id, null(), null(), null()) };
            self.scan = Some(Instant::now());
        }
        match self.list() {
            Ok(nets) => (self.seen.nets, self.seen.blocked) = (nets, false),
            Err(e) => {
                self.seen.nets.clear();
                self.seen.blocked = e == ERROR_ACCESS_DENIED.0;
            }
        }
        self.seen.ready = true;
        self.judge();
        self.seen.trying = self.trying.as_ref().map(|t| t.net.clone());
        self.seen.clone()
    }

    /// Si el intento ya terminó, y cómo.
    fn judge(&mut self) {
        let Some(t) = &self.trying else { return };
        let end = ENDED.lock().unwrap_or_else(|e| e.into_inner()).take_if(|e| e.0 == t.profile).map(|e| e.1);
        let fail = match end {
            Some(0) => None,
            Some(why) if (WLAN_REASON_CODE_MSMSEC_MIN..=WLAN_REASON_CODE_MSMSEC_MAX).contains(&why) || why == WLAN_REASON_CODE_KEY_MISMATCH => Some(Fail::Key),
            Some(_) => Some(Fail::Other),
            None if t.at.elapsed() > Duration::from_secs(30) => Some(Fail::Other),
            None => return,
        };
        let Some(t) = self.trying.take() else { return };
        if fail.is_some() && t.fresh {
            unsafe { WlanDeleteProfile(self.h, &self.id, PCWSTR(HSTRING::from(&t.profile).as_ptr()), null()) };
        }
        self.seen.failed = fail.map(|f| (t.net, f));
        self.scan = None;
    }

    fn list(&self) -> std::result::Result<Vec<Net>, u32> {
        unsafe {
            let mut list = null_mut();
            match WlanGetAvailableNetworkList(self.h, &self.id, 0, null(), &mut list) {
                0 => {}
                e => return Err(e),
            }
            let all = std::slice::from_raw_parts((&raw const (*list).Network).cast::<WLAN_AVAILABLE_NETWORK>(), (*list).dwNumberOfItems as usize);
            let nets = all.iter().filter(|n| n.dot11BssType == dot11_BSS_type_infrastructure).map(|n| {
                let ssid = n.dot11Ssid.ucSSID[..(n.dot11Ssid.uSSIDLength as usize).min(32)].to_vec();
                Net {
                    name: String::from_utf8_lossy(&ssid).into(),
                    ssid,
                    profile: text(&n.strProfileName),
                    bars: n.wlanSignalQuality.div_ceil(25).clamp(1, 4) as u8,
                    on: n.dwFlags & WLAN_AVAILABLE_NETWORK_CONNECTED != 0,
                    lock: Lock::new(n.bSecurityEnabled.as_bool(), n.dot11DefaultAuthAlgorithm.0, n.dot11DefaultCipherAlgorithm.0),
                }
            });
            let nets = tidy(nets.collect());
            WlanFreeMemory(list.cast());
            Ok(nets)
        }
    }

    /// Entra en esa red: con la contraseña dada o con la que ya guardó Windows.
    pub fn join(&mut self, name: &str, key: Option<&str>) {
        let Some(net) = self.seen.nets.iter().find(|n| n.name == name).cloned() else { return };
        (self.seen.failed, self.trying) = (None, None);
        *ENDED.lock().unwrap_or_else(|e| e.into_inner()) = None;
        let known = !net.profile.is_empty();
        let profile_name = if known { net.profile.clone() } else { net.name.clone() };
        let called = HSTRING::from(&profile_name);
        let ok = unsafe {
            let mut ok = true;
            if key.is_some() || !known {
                let xml = HSTRING::from(profile(&net, &profile_name, key.unwrap_or_default()));
                let mut why = 0;
                // Para todos los usuarios, como lo hace Windows; si no deja, solo para este.
                ok = [0, WLAN_PROFILE_USER].into_iter().any(|to| WlanSetProfile(self.h, &self.id, to, PCWSTR(xml.as_ptr()), PCWSTR::null(), true.into(), null(), &mut why) == 0);
            }
            let how = WLAN_CONNECTION_PARAMETERS { wlanConnectionMode: wlan_connection_mode_profile, strProfile: PCWSTR(called.as_ptr()), dot11BssType: dot11_BSS_type_infrastructure, ..Default::default() };
            ok && WlanConnect(self.h, &self.id, &how, null()) == 0
        };
        if ok {
            self.trying = Some(Try { net: net.name, profile: profile_name, at: Instant::now(), fresh: !known });
        } else {
            self.seen.failed = Some((net.name, Fail::Other));
        }
    }

    pub fn leave(&mut self) {
        unsafe { WlanDisconnect(self.h, &self.id, null()) };
    }
}

impl Drop for Wlan {
    fn drop(&mut self) {
        unsafe { WlanCloseHandle(self.h, null()) };
    }
}

fn text(s: &[u16]) -> String {
    String::from_utf16_lossy(&s[..s.iter().position(|c| *c == 0).unwrap_or(s.len())])
}
