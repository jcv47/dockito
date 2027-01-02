//! La isla: el notch como una píldora negra que flota, crece con rebote al abrirse
//! y se parte en dos burbujas cuando hay dos cosas a la vez. Sin Win32: solo medidas
//! y movimiento, en píxeles sin la escala de pantalla, y cómo leer a las apps que usan
//! la cámara o el micrófono.

/// Separación con el borde de arriba.
pub const GAP: f32 = 3.0;
/// Lo que la píldora sobra a cada lado de lo que lleva, para que sus puntas redondas no lo corten.
pub const PAD: f32 = 4.0;
/// Entre la píldora y su burbuja.
pub const SPLIT: f32 = 6.0;
/// Redondeo de la tarjeta abierta.
const CARD: f32 = 28.0;
/// Ancho de lo que lleva la píldora en reposo, sin música ni nada en curso: con sus puntas queda de 80 × 22,
/// tan chica como la del iPhone. Al llegar algo crece hasta lo que eso necesite, con el resorte que rebota.
pub const IDLE: f32 = 72.0;
/// Opacidad de la franja invisible que queda sobre la isla: lo transparente deja pasar el mouse,
/// y esto no, así que llevarlo al borde de arriba la sigue abriendo.
pub const HIT: f32 = 0.005;

/// Resortes: (rigidez, freno). El del notch casi no se pasa; el de la isla, al abrirse, un 5 %.
pub const NOTCH: (f32, f32) = (260.0, 27.0);
pub const BOUNCE: (f32, f32) = (300.0, 23.5);

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shape {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub r: f32,
}

/// La isla que ocupa lo mismo que el notch de ancho `w` y alto `h` que empieza en `x`.
/// `e`: 0 recogida, 1 abierta; con el rebote puede pasarse un poco. `bar`: el alto recogido.
pub fn shape(x: f32, w: f32, h: f32, e: f32, bar: f32) -> Shape {
    let shut = (1.0 - e).clamp(0.0, 1.0);
    let pad = PAD * shut;
    let pill = bar / 2.0 - GAP;
    let h = (h - GAP * (1.0 + shut)).max(2.0 * pill);
    let r = (pill + (CARD - pill) * e.clamp(0.0, 1.0)).min(h / 2.0);
    Shape { x: x - pad, y: GAP, w: w + 2.0 * pad, h, r }
}

/// Dos cosas a la vez: la píldora se corre a la izquierda y la otra sale en su burbuja, a la derecha.
/// `w`: el ancho del notch; `k`: 0 juntas, 1 separadas; `extra`: lo que la burbuja lleva además de su icono.
/// Devuelve cuánto se corre el centro y la burbuja, que mide 0 mientras no sale.
pub fn split(w: f32, k: f32, bar: f32, extra: f32) -> (f32, Shape) {
    let k = k.clamp(0.0, 1.0);
    let d = bar - 2.0 * GAP;
    let full = d + extra;
    let shift = k * (SPLIT + full) / 2.0;
    // Nace del borde de la píldora y crece hacia afuera.
    let grow = k * k * (3.0 - 2.0 * k);
    let x = w / 2.0 + PAD + SPLIT * k;
    let h = d * grow;
    (shift, Shape { x, y: bar / 2.0 - h / 2.0, w: (full * grow).max(h), h, r: h / 2.0 })
}

/// Un paso del resorte que abre y cierra: devuelve la posición y la velocidad nuevas.
pub fn spring(mut at: f32, mut speed: f32, goal: f32, dt: f32, (k, d): (f32, f32)) -> (f32, f32) {
    // En pasitos: si el mouse entra y sale a mitad de camino, no hay tirones.
    for _ in 0..4 {
        let dt = dt / 4.0;
        speed += ((goal - at) * k - speed * d) * dt;
        at += speed * dt;
    }
    (at, speed)
}

/// El latido con la música: cada golpe se mide contra lo que venía sonando y contra cuánto suele subir y bajar esa
/// canción. Así late igual bajita que a todo volumen, y una muy pareja también late.
#[derive(Clone, Copy, Debug, Default)]
pub struct Pulse {
    /// Cuánto brilla ahora, de 0 a 1.
    pub glow: f32,
    /// El promedio de lo que suena, y cuánto se aleja de él.
    avg: f32,
    swing: f32,
}

/// Por debajo de esto (−66 dB) no suena nada que se oiga.
const HUSH: f32 = 0.0005;

impl Pulse {
    /// `peak` es lo que suena ahora, de 0 a 1. Sube al momento y se apaga en un tercio de segundo.
    pub fn step(&mut self, peak: f32, dt: f32) {
        let near = |secs: f32| 1.0 - (-dt / secs).exp();
        self.avg += (peak - self.avg) * near(0.6);
        self.swing += ((peak - self.avg).abs() - self.swing) * near(1.5);
        // Un sonido parejo apenas tiembla: eso no son golpes.
        let usual = (2.0 * self.swing).max(self.avg * 0.05);
        let hit = if peak > HUSH { ((peak - self.avg) / usual).clamp(0.0, 1.0) } else { 0.0 };
        self.glow = hit.max(self.glow - dt * 3.0).max(0.0);
    }
}

/// Verde de la cámara y naranja del micrófono, como en el iPhone.
pub const CAMERA: u32 = 0x30d158;
pub const MIC: u32 = 0xff9f0a;

/// Windows anota a cada app que usa la cámara o el micrófono con una clave: las de la Store como
/// `Editor.Nombre_firma`, y las demás con su ruta, con # en vez de \. De ahí, un nombre para leer.
pub fn app_name(key: &str) -> String {
    if let Some(call) = caller(key) {
        return call.into();
    }
    let name = match key.rsplit_once('#') {
        Some((_, exe)) => exe.rsplit_once('.').map_or(exe, |(n, _)| n),
        None => {
            let family = key.split('_').next().unwrap_or(key);
            family.rsplit('.').next().unwrap_or(family)
        }
    };
    let name = name.strip_suffix("Desktop").filter(|n| !n.is_empty()).unwrap_or(name);
    let name = name.strip_prefix("Windows").filter(|n| !n.is_empty()).unwrap_or(name);
    let mut c = name.chars();
    c.next().map_or_else(String::new, |f| f.to_uppercase().chain(c).collect())
}

/// Las apps de llamadas que se reconocen.
pub fn caller(key: &str) -> Option<&'static str> {
    let k = key.to_lowercase();
    let exe = k.rsplit('#').next().unwrap_or(&k);
    if exe.contains("discord") {
        Some("Discord")
    } else if exe.starts_with("msteams") || exe == "ms-teams.exe" || exe == "teams.exe" {
        Some("Teams")
    } else if exe.contains("whatsapp") {
        Some("WhatsApp")
    } else {
        None
    }
}

/// Si ese .exe es el de la app de esa clave.
pub fn owns(key: &str, exe: &str) -> bool {
    let exe = exe.to_lowercase();
    if key.contains('#') {
        return key.replace('#', "\\").to_lowercase() == exe;
    }
    // Las de la Store viven en WindowsApps\Editor.Nombre_versión_…__firma.
    let (family, sign) = key.split_once('_').unwrap_or((key, ""));
    exe.contains(&format!("\\{}_", family.to_lowercase())) && exe.contains(&sign.to_lowercase())
}

/// Segundos entre dos horas de Windows (en décimas de microsegundo).
pub fn secs(from: i64, to: i64) -> u64 {
    (to - from).max(0) as u64 / 10_000_000
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Hasta dónde llega y cuándo se queda quieto, a 60 cuadros.
    fn run(from: f32, goal: f32, s: (f32, f32)) -> (f32, f32, f32) {
        let (mut at, mut speed, mut top, mut low, mut still) = (from, 0.0, from, from, 0.0);
        for i in 0..240 {
            (at, speed) = spring(at, speed, goal, 1.0 / 60.0, s);
            (top, low) = (top.max(at), low.min(at));
            if (at - goal).abs() > 0.001 || speed.abs() > 0.01 {
                still = (i + 1) as f32 / 60.0;
            }
        }
        (top, low, still)
    }

    #[test]
    fn it_bounces_softly() {
        let (top, _, still) = run(0.0, 1.0, BOUNCE);
        assert!((1.03..1.08).contains(&top), "se pasa {top}");
        assert!(still < 0.8, "tarda {still} s");
        // El notch de siempre no cambia: casi no se pasa, ni al abrir ni al cerrar.
        assert!(run(0.0, 1.0, NOTCH).0 < 1.01);
        assert!(run(1.0, 0.0, NOTCH).1 > -0.01);
        // El mismo rebote sirve para el ancho: de la píldora en reposo a la de la música se pasa unos píxeles y vuelve.
        let top = run(IDLE, 250.0, BOUNCE).0;
        assert!((255.0..265.0).contains(&top), "se pasa a {top}");
    }

    #[test]
    fn pill_becomes_card() {
        let bar = 28.0;
        let pill = shape(100.0, 150.0, bar, 0.0, bar);
        // Flota, con las puntas redondas, y lo de dentro no toca sus curvas.
        assert_eq!(pill, Shape { x: 96.0, y: GAP, w: 158.0, h: 22.0, r: 11.0 });
        assert!(pill.x + pill.r <= 100.0 + 8.0, "la carátula cae en lo recto");
        assert_eq!(pill.y + pill.h / 2.0, bar / 2.0, "centrada donde va el texto");
        let card = shape(30.0, 400.0, 244.0, 1.0, bar);
        assert_eq!(card, Shape { x: 30.0, y: GAP, w: 400.0, h: 241.0, r: CARD });
        // Con el rebote se pasa un poco, sin romperse.
        let over = shape(25.0, 410.0, 256.0, 1.05, bar);
        assert!(over.w > card.w && over.r == CARD && over.h > card.h);
        // En reposo, chica y con la proporción de la del iPhone.
        let idle = shape(100.0, IDLE, bar, 0.0, bar);
        assert!((3.4..3.8).contains(&(idle.w / idle.h)) && idle.r == idle.h / 2.0, "{idle:?}");
        // Cerrando, si se pasa hacia dentro, no queda más fina que la píldora.
        assert!(shape(100.0, 148.0, 27.0, -0.01, bar).h >= 22.0);
    }

    #[test]
    fn two_bubbles() {
        let (shift, b) = split(150.0, 0.0, 28.0, 0.0);
        assert_eq!((shift, b.w, b.h), (0.0, 0.0, 0.0), "juntas no hay burbuja");
        let (shift, b) = split(150.0, 1.0, 28.0, 30.0);
        // Centrado el grupo: lo que se corre la píldora es la mitad de lo que se suma.
        assert_eq!(shift, (SPLIT + 22.0 + 30.0) / 2.0);
        assert_eq!(b, Shape { x: 75.0 + PAD + SPLIT, y: 3.0, w: 52.0, h: 22.0, r: 11.0 });
        let (left, right) = (-75.0 - PAD - shift, b.x + b.w - shift);
        assert!((left + right).abs() < 0.01, "el par queda centrado");
        // A medio salir es redonda, nunca más angosta que alta.
        let (_, b) = split(150.0, 0.3, 28.0, 30.0);
        assert!(b.w >= b.h && b.h > 0.0 && b.h < 22.0);
    }

    #[test]
    fn beats() {
        let dt = 1.0 / 30.0;
        let play = |mut p: Pulse, peak: f32, secs: f32| {
            (0..(secs / dt).round() as usize).for_each(|_| p.step(peak, dt));
            p
        };
        let steady = play(Pulse::default(), 0.5, 6.0);
        assert!(steady.glow < 0.15, "un sonido parejo casi no brilla: {steady:?}");
        let hit = play(steady, 0.9, dt);
        assert!(hit.glow > 0.9, "un golpe brilla entero: {hit:?}");
        assert!(play(hit, 0.5, 0.35).glow < 0.2, "y se apaga rápido");
        assert_eq!(play(hit, 0.0, 1.0).glow, 0.0, "en silencio, nada");

        // Una canción de las de ahora, a 96 golpes por minuto: muy comprimida, apenas sube en cada golpe. `dips` es
        // cuánto baja entre golpe y golpe.
        for (volume, dips) in [(1.0, 0.4), (1.0, 0.15), (0.3, 0.15), (0.03, 0.15), (0.005, 0.4)] {
            let (mut p, mut high, mut low) = (Pulse::default(), vec![], vec![]);
            for beat in 0..32 {
                let (mut top, mut floor) = (0.0f32, 1.0f32);
                for i in 0..19 {
                    let noise = ((beat * 19 + i) as f32 * 12.9898).sin() * 0.02;
                    p.step(volume * (1.0 - dips * (1.0 - (-(i as f32) * dt / 0.1).exp()) + noise - 0.02), dt);
                    (top, floor) = (top.max(p.glow), floor.min(p.glow));
                }
                if beat >= 8 {
                    (high.push(top), low.push(floor));
                }
            }
            let (weakest, darkest) = (high.iter().copied().fold(1.0, f32::min), low.iter().copied().fold(0.0, f32::max));
            assert!(weakest > 0.7 && darkest < 0.3, "volumen {volume}, baja {dips}: cada golpe se ve y se apaga: {weakest} {darkest}");
        }
    }

    #[test]
    fn who_uses_it() {
        let discord = r"C:#Users#ana#AppData#Local#Discord#app-1.0.9#Discord.exe";
        assert_eq!((app_name(discord), caller(discord)), ("Discord".into(), Some("Discord")));
        assert_eq!(app_name("Microsoft.WindowsCamera_8wekyb3d8bbwe"), "Camera");
        assert_eq!(app_name("5319275A.WhatsAppDesktop_cv1g1gvanyjgm"), "WhatsApp");
        assert_eq!(app_name("MSTeams_8wekyb3d8bbwe"), "Teams");
        assert_eq!(app_name(r"C:#Program Files#obs-studio#bin#64bit#obs64.exe"), "Obs64");
        assert_eq!(app_name(r"C:#Program Files#Google#Chrome#Application#chrome.exe"), "Chrome");
        assert_eq!(caller(r"C:#Program Files#Google#Chrome#Application#chrome.exe"), None);
        assert!(owns(discord, r"c:\users\ana\appdata\local\discord\app-1.0.9\discord.exe"));
        assert!(!owns(discord, r"C:\Windows\explorer.exe"));
        let store = r"C:\Program Files\WindowsApps\5319275A.WhatsAppDesktop_2.2450.6.0_x64__cv1g1gvanyjgm\WhatsApp.exe";
        assert!(owns("5319275A.WhatsAppDesktop_cv1g1gvanyjgm", store));
        assert!(!owns("MSTeams_8wekyb3d8bbwe", store));
        assert_eq!(secs(0, 754_000_000), 75);
        assert_eq!(secs(10, 0), 0, "un reloj que se atrasa no da negativo");
    }
}
