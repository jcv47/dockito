//! El servicio de Wi-Fi de Windows. Se busca al usarlo y no al arrancar: hay
//! Windows que no lo traen, y ahí Dockito ni siquiera abriría.

use crate::{shell::{self, text_of}, wifi::{Fail, Lock, Net, Wifi, profile, tidy}};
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
            *ENDED.lock().unwrap_or_else(|e| e.into_inner()) = Some((text_of(&(*d).strProfileName), (*d).wlanReasonCode));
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
    pub fn open() -> Option<Self> {
        let real = wlan_real::Wlan::open();
        let m = mode();
        note(format!("wlan de verdad: {}, modo {m}", real.is_some()));
        if m.is_empty() { return real.map(|r| Self { real: Some(r), trying: None, failed: None }); }
        let mut on = ON.lock().unwrap(); if on.is_empty() { *on = "Casa 5G".into(); }
        Some(Self { real: None, trying: None, failed: None })
    }
    pub fn busy(&self) -> bool { self.trying.is_some() || self.real.as_ref().is_some_and(|r| r.busy()) }
    pub fn look(&mut self) -> Wifi {
        if let Some(r) = &mut self.real { return r.look(); }
        if mode() == "bloqueado" { return Wifi { blocked: true, ready: true, ..Default::default() }; }
        if let Some((n, ok, at)) = self.trying.clone() && at.elapsed() > Duration::from_millis(1500) {
            note(format!("fin {n}: {ok}"));
            if ok { *ON.lock().unwrap() = n; } else { self.failed = Some((n, Fail::Key)); }
            self.trying = None;
        }
        let on = ON.lock().unwrap().clone();
        let all = [("Casa 5G", "Casa 5G", 4, 7), ("Red del vecino con un nombre larguísimo de verdad", "", 4, 7), ("Oficina", "Oficina", 2, 9), ("Café Central", "", 3, 1), ("ANDROID-22", "", 1, 7), ("Universidad", "", 2, 6), ("Piso 3", "", 3, 9), ("Piso 4", "", 1, 4), ("Impresora", "", 1, 7), ("Taller", "", 1, 7)];
        let nets = tidy(all.iter().map(|&(n, p, b, a)| Net { name: n.into(), ssid: n.into(), profile: p.into(), bars: b, on: on == n, lock: Lock::new(a != 1, a, 4) }).collect());
        Wifi { nets, trying: self.trying.as_ref().map(|t| t.0.clone()), failed: self.failed.clone(), blocked: false, ready: true }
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
                    profile: text_of(&n.strProfileName),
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
        if let Some(r) = &mut self.real { return r.join(name, key); }
        note(format!("entrar {name}: {key:?}")); self.failed = None;
        self.trying = Some((name.into(), key != Some("clave-mala"), Instant::now()));
    }
}

impl Drop for Wlan {
    fn drop(&mut self) {
        unsafe { WlanCloseHandle(self.h, null()) };
    }
}
