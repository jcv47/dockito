//! Las redes Wi-Fi, sin nada de Windows: cómo se ordenan y con qué perfil se entra.

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Net {
    pub name: String,
    pub ssid: Vec<u8>,
    /// Con qué nombre la guardó Windows; vacío si nunca se ha usado.
    pub profile: String,
    /// De 1 a 4.
    pub bars: u8,
    pub on: bool,
    pub lock: Lock,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Lock {
    /// Sin contraseña.
    #[default]
    Open,
    /// Con contraseña; el nombre del tipo de seguridad en los perfiles y su cifrado.
    Key(&'static str, &'static str),
    /// Con usuario, certificado o muy antigua: solo sabe Windows.
    Other,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Fail {
    /// Casi siempre, la contraseña.
    Key,
    Other,
}

#[derive(Clone, Debug, Default)]
pub struct Wifi {
    pub nets: Vec<Net>,
    /// A la que se está entrando.
    pub trying: Option<String>,
    pub failed: Option<(String, Fail)>,
    /// Windows no deja ver las redes sin el permiso de ubicación.
    pub blocked: bool,
    /// Ya se miró al menos una vez.
    pub ready: bool,
}

impl Lock {
    /// De los números de Windows: `DOT11_AUTH_ALGORITHM` y `DOT11_CIPHER_ALGORITHM`.
    pub fn new(secure: bool, auth: i32, cipher: i32) -> Self {
        let cipher = if cipher == 2 { "TKIP" } else { "AES" };
        match auth {
            1 if !secure => Lock::Open,
            10 => Lock::Key("OWE", "AES"),
            4 => Lock::Key("WPAPSK", cipher),
            7 => Lock::Key("WPA2PSK", cipher),
            9 => Lock::Key("WPA3SAE", "AES"),
            _ => Lock::Other,
        }
    }

    /// Hay que escribir una contraseña.
    pub fn key(self) -> bool {
        matches!(self, Lock::Key(kind, _) if kind != "OWE")
    }
}

/// Windows repite la misma red (guardada y sin guardar): se queda una. Primero
/// la conectada, luego las conocidas y después las de mejor señal.
pub fn tidy(all: Vec<Net>) -> Vec<Net> {
    let mut out: Vec<Net> = vec![];
    for n in all.into_iter().filter(|n| !n.name.trim().is_empty()) {
        match out.iter_mut().find(|o| o.ssid == n.ssid) {
            Some(o) => {
                (o.on, o.bars) = (o.on | n.on, o.bars.max(n.bars));
                if o.profile.is_empty() {
                    (o.profile, o.lock) = (n.profile, n.lock);
                }
            }
            None => out.push(n),
        }
    }
    out.sort_by_key(|n| (!n.on, n.profile.is_empty(), 4 - n.bars.min(4), n.name.to_lowercase()));
    out
}

/// La contraseña tiene la forma que pide Windows.
pub fn valid(key: &str) -> bool {
    let n = key.chars().count();
    key.chars().all(|c| (' '..='~').contains(&c)) && (8..=63).contains(&n) || raw(key)
}

/// La clave ya calculada, en vez de la contraseña.
fn raw(key: &str) -> bool {
    key.len() == 64 && key.bytes().all(|b| b.is_ascii_hexdigit())
}

/// El perfil con el que Windows recuerda la red y entra en ella.
pub fn profile(n: &Net, name: &str, key: &str) -> String {
    let safe = |s: &str| s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    let hex: String = n.ssid.iter().map(|b| format!("{b:02X}")).collect();
    let (auth, cipher) = match n.lock {
        Lock::Key(a, c) => (a, c),
        _ => ("open", "none"),
    };
    let secret = if n.lock.key() {
        let kind = if raw(key) { "networkKey" } else { "passPhrase" };
        format!("<sharedKey><keyType>{kind}</keyType><protected>false</protected><keyMaterial>{}</keyMaterial></sharedKey>", safe(key))
    } else {
        String::new()
    };
    format!(
        "<?xml version=\"1.0\"?><WLANProfile xmlns=\"http://www.microsoft.com/networking/WLAN/profile/v1\"><name>{}</name>\
         <SSIDConfig><SSID><hex>{hex}</hex></SSID></SSIDConfig><connectionType>ESS</connectionType><connectionMode>auto</connectionMode>\
         <MSM><security><authEncryption><authentication>{auth}</authentication><encryption>{cipher}</encryption><useOneX>false</useOneX></authEncryption>{secret}</security></MSM></WLANProfile>",
        safe(name)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn networks() {
        let net = |name: &str, profile: &str, bars, on| Net { name: name.into(), ssid: name.into(), profile: profile.into(), bars, on, lock: Lock::new(true, 7, 4) };
        let all = tidy(vec![net("Vecino", "", 4, false), net("Casa", "", 3, true), net("Café", "Café", 1, false), net("Casa", "Casa", 2, true), net("", "", 4, false)]);
        assert_eq!(all.iter().map(|n| &*n.name).collect::<Vec<_>>(), ["Casa", "Café", "Vecino"]);
        assert_eq!((all[0].bars, &*all[0].profile), (3, "Casa"));

        assert!(valid("12345678") && !valid("1234567") && valid(&"a1".repeat(32)) && !valid(&"z".repeat(64)) && !valid("contraseñas"));
        assert!(!Lock::new(false, 1, 0).key() && Lock::new(true, 9, 4).key() && !Lock::new(true, 10, 4).key());
        assert_eq!((Lock::new(true, 6, 4), Lock::new(true, 1, 257)), (Lock::Other, Lock::Other));

        let x = profile(&net("Tú & yo", "", 4, false), "Tú & yo", "a<b>c&d12");
        assert!(x.contains("<name>Tú &amp; yo</name>") && x.contains("<hex>54C3BA202620796F</hex>") && x.contains("<authentication>WPA2PSK</authentication><encryption>AES<"));
        assert!(x.contains("<keyMaterial>a&lt;b&gt;c&amp;d12</keyMaterial>"));
        let open = profile(&Net { lock: Lock::Open, ..net("Libre", "", 1, false) }, "Libre", "");
        assert!(open.contains("<authentication>open</authentication><encryption>none<") && !open.contains("sharedKey"));
    }
}
