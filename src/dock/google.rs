//! Los calendarios de una cuenta de Google. Se entra en el navegador del usuario: Dockito nunca ve
//! la clave, solo recibe un permiso para leer el calendario, que guarda cifrado con su sesión de
//! Windows. Lo leído se guarda como iCal, y desde ahí es un calendario de internet más.

use super::{*, gadget::encode};
use crate::{agenda, config::{Feed, color}, query::date};
use std::{result::Result, io::{Read, Write}, net::{TcpListener, TcpStream}, os::windows::process::CommandExt, process::{Command, Stdio}, sync::{Mutex, atomic::{AtomicU32, Ordering::Relaxed}}};
use windows::{Data::Json::{JsonArray, JsonObject}, Win32::{Security::Cryptography::*, System::Threading::CREATE_NO_WINDOW}, core::HSTRING};

/// Con qué se presenta Dockito ante Google. GitHub Actions los pone al compilar; sin ellos, el botón
/// no aparece. El segundo, en una app de escritorio, no es una clave: Google cuenta con que viaja en ella.
const ID: Option<&str> = option_env!("DOCKITO_GOOGLE_ID");
const SECRET: Option<&str> = option_env!("DOCKITO_GOOGLE_SECRET");
const AUTH: &str = "https://accounts.google.com/o/oauth2/v2/auth";
const TOKEN: &str = "https://oauth2.googleapis.com/token";
const REVOKE: &str = "https://oauth2.googleapis.com/revoke";
const API: &str = "https://www.googleapis.com/calendar/v3";
/// Solo leer.
const SCOPE: &str = "https://www.googleapis.com/auth/calendar.readonly";
/// Lo que se le espera a quien está entrando.
const PATIENCE: Duration = Duration::from_secs(300);

/// El intento en curso: uno nuevo cancela el anterior. 0 = ninguno.
static TURN: AtomicU32 = AtomicU32::new(0);
static LAST: AtomicU32 = AtomicU32::new(0);
static FOUND: Mutex<Option<Result<Vec<Feed>, String>>> = Mutex::new(None);
/// Permisos cortos ya pedidos, que duran una hora.
static PASSES: Mutex<Vec<(String, String, Instant)>> = Mutex::new(vec![]);

pub fn ready() -> bool {
    ID.is_some_and(|i| !i.is_empty()) && SECRET.is_some_and(|s| !s.is_empty())
}

pub fn waiting() -> bool {
    TURN.load(Relaxed) != 0
}

/// Los calendarios de la cuenta recién conectada, una sola vez.
pub fn found() -> Option<Result<Vec<Feed>, String>> {
    FOUND.lock().ok()?.take()
}

/// `google:cuenta/calendario` -> cuenta y calendario.
pub fn parts(url: &str) -> Option<(&str, &str)> {
    url.strip_prefix("google:")?.split_once('/')
}

fn lost() -> String {
    tr("no se pudo conectar con Google", "could not connect to Google").into()
}

/// Abre el navegador para entrar, y al terminar envía `WM_NEWS`.
pub fn sign_in(hwnd: HWND) {
    let turn = LAST.fetch_add(1, Relaxed) + 1;
    TURN.store(turn, Relaxed);
    let to = hwnd.0 as isize;
    std::thread::spawn(move || {
        let out = enter(turn);
        // Otro intento más nuevo ya manda.
        if TURN.compare_exchange(turn, 0, Relaxed, Relaxed).is_err() {
            return;
        }
        if let Ok(mut f) = FOUND.lock() {
            *f = Some(out);
        }
        let _ = unsafe { PostMessageW(Some(HWND(to as *mut _)), WM_NEWS, WPARAM(0), LPARAM(0)) };
    });
}

fn enter(turn: u32) -> Result<Vec<Feed>, String> {
    // Solo este PC puede llegar a esa puerta.
    let door = TcpListener::bind("127.0.0.1:0").map_err(|e| e.to_string())?;
    door.set_nonblocking(true).map_err(|e| e.to_string())?;
    let back = format!("http://127.0.0.1:{}", door.local_addr().map_err(|e| e.to_string())?.port());
    // El que robe la respuesta no puede usarla sin `proof`; `state` dice que es la nuestra.
    let (proof, state) = (random()?, random()?);
    let mut hash = [0u8; 32];
    unsafe { BCryptHash(BCRYPT_SHA256_ALG_HANDLE, None, proof.as_bytes(), &mut hash) }.ok().map_err(|e| e.message())?;
    let url = format!("{AUTH}?response_type=code&access_type=offline&prompt=consent&code_challenge_method=S256&client_id={}&redirect_uri={}&scope={}&state={state}&code_challenge={}", encode(ID.unwrap_or("")), encode(&back), encode(SCOPE), base64(&hash));
    shell::open(&url, "");
    let end = Instant::now() + PATIENCE;
    while Instant::now() < end && TURN.load(Relaxed) == turn {
        let Ok((mut c, _)) = door.accept() else {
            std::thread::sleep(Duration::from_millis(150));
            continue;
        };
        // El navegador también pide el icono de la página, u otra app puede tocar la puerta.
        let Some(asked) = asked(&mut c) else { continue };
        let Some(answer) = answer(&asked, &state) else {
            let _ = c.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
            continue;
        };
        let out = answer.and_then(|code| connect(&code, &back, &proof));
        page(&mut c, out.as_ref().err());
        return out;
    }
    Err(tr("no terminaste de entrar", "you did not finish signing in").into())
}

/// La primera línea de lo que pide el navegador: `GET /?code=… HTTP/1.1`.
fn asked(c: &mut TcpStream) -> Option<String> {
    c.set_nonblocking(false).ok()?;
    c.set_read_timeout(Some(Duration::from_secs(3))).ok()?;
    let (mut buf, mut n) = ([0u8; 8192], 0);
    while n < buf.len() && !buf[..n].windows(4).any(|w| w == b"\r\n\r\n") {
        match c.read(&mut buf[n..]) { Ok(k) if k > 0 => n += k, _ => break }
    }
    Some(String::from_utf8_lossy(&buf[..n]).lines().next()?.to_string())
}

/// El código que manda Google, o por qué no. Nada, si no es la respuesta que se espera.
fn answer(line: &str, state: &str) -> Option<Result<String, String>> {
    let query = line.strip_prefix("GET /?")?.split(' ').next()?;
    let get = |k: &str| query.split('&').find_map(|p| p.split_once('=').filter(|p| p.0 == k)).map(|p| decode(p.1));
    if get("state")? != state {
        return None;
    }
    Some(get("code").filter(|c| !c.is_empty()).ok_or_else(|| tr("no diste el permiso", "you did not give permission").into()))
}

fn decode(t: &str) -> String {
    let (b, mut out, mut i) = (t.as_bytes(), vec![], 0);
    while i < b.len() {
        let hex = (b[i] == b'%').then(|| t.get(i + 1..i + 3)).flatten().and_then(|h| u8::from_str_radix(h, 16).ok());
        out.push(hex.unwrap_or(if b[i] == b'+' { b' ' } else { b[i] }));
        i += if hex.is_some() { 3 } else { 1 };
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn page(c: &mut TcpStream, error: Option<&String>) {
    let (title, text) = match error {
        None => (tr("Listo, ya está conectado", "All set, you're connected"), tr("Puedes cerrar esta pestaña y volver a Dockito.", "You can close this tab and go back to Dockito.").to_string()),
        Some(e) => (tr("No se pudo conectar", "Could not connect"), say!("Vuelve a intentarlo desde Dockito: {}.", "Try again from Dockito: {}.", e.replace(['<', '>', '&'], ""))),
    };
    let html = format!("<!doctype html><meta charset=utf-8><meta name=viewport content='width=device-width'><title>Dockito</title><style>body{{font:16px system-ui;display:grid;place-content:center;height:90vh;text-align:center;color-scheme:light dark}}</style><h1>{title}</h1><p>{text}</p>");
    // Sin rastro del código en el historial de otra página.
    let _ = write!(c, "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nReferrer-Policy: no-referrer\r\nCache-Control: no-store\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{html}", html.len());
    let _ = c.flush();
}

fn connect(code: &str, back: &str, proof: &str) -> Result<Vec<Feed>, String> {
    let got = token(&format!("grant_type=authorization_code&code={}&redirect_uri={}&code_verifier={proof}", encode(code), encode(back)))?;
    let pass = text(&got, "access_token").ok_or_else(lost)?;
    let keep = text(&got, "refresh_token").ok_or_else(lost)?;
    let list = call(&format!("{API}/users/me/calendarList?minAccessRole=reader&maxResults=250&fields=items(id,summary,summaryOverride,backgroundColor,primary,selected)"), Some(&pass), None)?;
    let list = items(&list);
    // El principal se llama como la cuenta.
    let who = list.iter().find(|c| yes(c, "primary")).and_then(|c| text(c, "id")).ok_or_else(lost)?;
    seal(&who, &keep)?;
    if let Ok(mut p) = PASSES.lock() {
        p.retain(|p| p.0 != who);
        p.push((who.clone(), pass, Instant::now()));
    }
    // Los mismos que tiene a la vista en Google.
    Ok(list.iter().filter(|c| yes(c, "primary") || yes(c, "selected")).filter_map(|c| {
        let id = text(c, "id")?;
        let name = text(c, "summaryOverride").or_else(|| text(c, "summary")).unwrap_or_else(|| id.clone());
        let rgb = text(c, "backgroundColor").and_then(|c| color(&c)).unwrap_or(0x32ade6);
        Some(Feed { rgb, name: name.replace(['|', '\n', '\r'], " "), url: format!("google:{who}/{id}") })
    }).collect())
}

/// Los eventos de ese calendario, en iCal.
/// ponytail: medio año atrás y poco más de uno adelante; con más, pedir el mes que se mira.
pub fn read(account: &str, calendar: &str) -> Result<String, String> {
    let pass = pass(account)?;
    let today = shell::minute().div_euclid(agenda::DAY);
    let day = |d: i64| { let (y, m, d) = date(d); format!("{y:04}-{m:02}-{d:02}T00%3A00%3A00Z") };
    let base = format!("{API}/calendars/{}/events?singleEvents=true&maxResults=2500&timeMin={}&timeMax={}&fields=nextPageToken,items(status,summary,location,description,hangoutLink,start,end,attendees(self,responseStatus))", encode(calendar), day(today - 180), day(today + 400));
    let (mut out, mut next) = (String::from("BEGIN:VCALENDAR\n"), None::<String>);
    for _ in 0..8 {
        let got = call(&format!("{base}{}", next.map_or(String::new(), |n| format!("&pageToken={}", encode(&n)))), Some(&pass), None)?;
        for e in items(&got) {
            let no = e.GetNamedArray(&"attendees".into()).is_ok_and(|a| list(&a).iter().any(|p| yes(p, "self") && text(p, "responseStatus").as_deref() == Some("declined")));
            let when = |k: &str| { let t = e.GetNamedObject(&k.into()).ok()?; text(&t, "dateTime").or_else(|| text(&t, "date")) };
            if let (false, Some(a), Some(b)) = (no || text(&e, "status").as_deref() == Some("cancelled"), when("start"), when("end")) {
                let get = |k: &str| text(&e, k).unwrap_or_default();
                let title = Some(get("summary")).filter(|t| !t.is_empty()).unwrap_or_else(|| tr("Ocupado", "Busy").into());
                out += &agenda::ics_event(&a, &b, &title, &get("location"), &format!("{} {}", get("hangoutLink"), get("description"))).unwrap_or_default();
            }
        }
        next = text(&got, "nextPageToken");
        if next.is_none() {
            break;
        }
    }
    Ok(out + "END:VCALENDAR\n")
}

/// Ya no queda ninguno de esa cuenta: se devuelve el permiso y se borra lo guardado.
pub fn forget(account: &str) {
    let account = account.to_string();
    std::thread::spawn(move || {
        if let Some(keep) = unseal(&account) {
            let _ = call(REVOKE, None, Some(&format!("token={}", encode(&keep))));
        }
        let _ = fs::remove_file(file(&account));
        if let Ok(mut p) = PASSES.lock() {
            p.retain(|p| p.0 != account);
        }
    });
}

fn pass(account: &str) -> Result<String, String> {
    let kept = || PASSES.lock().ok()?.iter().find(|p| p.0 == account && p.2.elapsed() < Duration::from_secs(3000)).map(|p| p.1.clone());
    if let Some(p) = kept() {
        return Ok(p);
    }
    let keep = unseal(account).ok_or_else(lost)?;
    let new = text(&token(&format!("grant_type=refresh_token&refresh_token={}", encode(&keep)))?, "access_token").ok_or_else(lost)?;
    if let Ok(mut p) = PASSES.lock() {
        p.retain(|p| p.0 != account);
        p.push((account.into(), new.clone(), Instant::now()));
    }
    Ok(new)
}

// ---------------------------------------------------------------- red y JSON

fn token(what: &str) -> Result<JsonObject, String> {
    call(TOKEN, None, Some(&format!("client_id={}&client_secret={}&{what}", encode(ID.unwrap_or("")), encode(SECRET.unwrap_or("")))))
}

/// Pide con el `curl` de Windows. Los permisos le llegan por la entrada, no por la línea de
/// comandos, que cualquier programa puede ver.
fn call(url: &str, pass: Option<&str>, body: Option<&str>) -> Result<JsonObject, String> {
    let safe = |t: &str| t.bytes().all(|b| b.is_ascii_graphic() && !b"\"\\".contains(&b));
    if ![Some(url), pass, body].into_iter().flatten().all(safe) {
        return Err(lost());
    }
    let mut set = format!("url = \"{url}\"\n");
    pass.iter().for_each(|p| set += &format!("header = \"Authorization: Bearer {p}\"\n"));
    body.iter().for_each(|b| set += &format!("data = \"{b}\"\n"));
    let curl = std::path::Path::new(&std::env::var_os("WINDIR").unwrap_or("C:\\Windows".into())).join(r"System32\curl.exe");
    let mut c = Command::new(curl)
        .args(["-gfsS", "--proto", "=https", "--max-filesize", "30000000", "--connect-timeout", "15", "--max-time", "60", "-K", "-"])
        .creation_flags(CREATE_NO_WINDOW.0).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().map_err(|_| lost())?;
    // Al soltarla, curl sabe que ya no hay más.
    c.stdin.take().ok_or_else(lost)?.write_all(set.as_bytes()).map_err(|_| lost())?;
    let out = c.wait_with_output().map_err(|_| lost())?;
    if !out.status.success() {
        return Err(lost());
    }
    // `revoke` responde sin nada.
    JsonObject::Parse(&HSTRING::from(&*String::from_utf8_lossy(&out.stdout))).map_err(|_| lost())
}

fn text(o: &JsonObject, key: &str) -> Option<String> {
    o.GetNamedString(&key.into()).ok().map(|s| s.to_string())
}

fn yes(o: &JsonObject, key: &str) -> bool {
    o.GetNamedBoolean(&key.into()).unwrap_or(false)
}

fn list(a: &JsonArray) -> Vec<JsonObject> {
    (0..a.Size().unwrap_or(0)).filter_map(|i| a.GetObjectAt(i).ok()).collect()
}

fn items(o: &JsonObject) -> Vec<JsonObject> {
    o.GetNamedArray(&"items".into()).map(|a| list(&a)).unwrap_or_default()
}

// ---------------------------------------------------------------- lo guardado

fn file(account: &str) -> PathBuf {
    let n = account.bytes().fold(0xcbf29ce484222325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100000001b3));
    shell::dir().join(format!("google-{n:016x}.dat"))
}

/// Cifra o descifra con la sesión de Windows: en otra cuenta u otro PC no sirve.
fn locked(data: &[u8], lock: bool) -> Option<Vec<u8>> {
    let from = CRYPT_INTEGER_BLOB { cbData: data.len() as u32, pbData: data.as_ptr() as *mut _ };
    let mut to = CRYPT_INTEGER_BLOB::default();
    unsafe {
        if lock { CryptProtectData(&from, None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut to) } else { CryptUnprotectData(&from, None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut to) }.ok()?;
        let out = std::slice::from_raw_parts(to.pbData, to.cbData as usize).to_vec();
        let _ = LocalFree(Some(HLOCAL(to.pbData.cast())));
        Some(out)
    }
}

fn seal(account: &str, keep: &str) -> Result<(), String> {
    let _ = fs::create_dir_all(shell::dir());
    fs::write(file(account), locked(keep.as_bytes(), true).ok_or_else(lost)?).map_err(|e| e.to_string())
}

fn unseal(account: &str) -> Option<String> {
    String::from_utf8(locked(&fs::read(file(account)).ok()?, false)?).ok()
}

pub fn random() -> Result<String, String> {
    let mut b = [0u8; 32];
    unsafe { BCryptGenRandom(None, &mut b, BCRYPT_USE_SYSTEM_PREFERRED_RNG) }.ok().map_err(|e| e.message())?;
    Ok(base64(&b))
}

/// El de las direcciones: sin `+`, `/` ni relleno.
fn base64(b: &[u8]) -> String {
    let set = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    b.chunks(3).flat_map(|c| {
        let n = c.iter().fold(0u32, |n, b| n << 8 | *b as u32) << (8 * (3 - c.len()));
        (0..=c.len()).map(move |i| set[(n >> (18 - 6 * i) & 63) as usize] as char)
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn answers_and_codes() {
        // El ejemplo de la norma (RFC 7636).
        let mut h = [0u8; 32];
        unsafe { BCryptHash(BCRYPT_SHA256_ALG_HANDLE, None, b"dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk", &mut h) }.ok().unwrap();
        assert_eq!(base64(&h), "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM");
        assert_eq!([base64(b"a"), base64(b"ab"), base64(b"abc")], ["YQ", "YWI", "YWJj"]);
        assert_ne!(random(), random());
        let ok = |l: &str| answer(l, "s1");
        assert_eq!(ok("GET /?state=s1&code=4%2F0Ab-c&scope=x HTTP/1.1"), Some(Ok("4/0Ab-c".into())));
        assert!(matches!(ok("GET /?error=access_denied&state=s1 HTTP/1.1"), Some(Err(_))));
        assert_eq!([ok("GET /?state=otro&code=1 HTTP/1.1"), ok("GET /favicon.ico HTTP/1.1"), ok("")], [None, None, None]);
        assert_eq!(decode("a%20ñ+%2B%2"), "a ñ +%2");
        assert_eq!(parts("google:a@b.c/x/y"), Some(("a@b.c", "x/y")));
    }

    #[test]
    fn what_is_kept_is_sealed() {
        let a = locked(b"secreto", true).unwrap();
        assert!(!a.windows(7).any(|w| w == b"secreto"));
        assert_eq!(locked(&a, false).as_deref(), Some(&b"secreto"[..]));
        assert_eq!(locked(b"basura", false), None);
    }
}
