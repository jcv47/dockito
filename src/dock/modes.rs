//! Modos: con un clic cambian el dock, el fondo, los avisos y lo que corre detrás. Lo que recuerda
//! cada uno lo lleva `Config::enter`.

use super::{settings::*, *};
use crate::config::MODES;
use windows::Win32::UI::WindowsAndMessaging::*;

/// Cuántas apps por cerrar caben a la vez.
pub const SEEN: usize = 4;

/// Dibujo, color, nombre y para qué viene listo.
const LOOKS: [(&str, u32, [&str; 2], [&str; 2]); 5] = [
    ("\u{e77b}", 0x8e8e93, ["Normal", "Normal"], ["Tu escritorio de siempre.", "Your everyday desktop."]),
    ("\u{e7be}", 0xff9f0a, ["Estudio", "Study"], ["Sin avisos que distraigan.", "No distracting notifications."]),
    ("\u{e821}", 0x0a84ff, ["Trabajo", "Work"], ["Con sus propias apps y fondo.", "With its own apps and wallpaper."]),
    ("\u{e7fc}", 0x30b158, ["Juego", "Gaming"], ["Sin avisos y con el fondo quieto, para dejarle el PC al juego.", "No notifications and a still wallpaper, to leave the PC to the game."]),
    ("\u{e93e}", 0xbf5af2, ["Stream", "Stream"], ["Sin avisos que se cuelen en la transmisión.", "No notifications slipping into the broadcast."]),
];

fn index(mode: &str) -> usize {
    MODES.iter().position(|m| *m == mode).unwrap_or(0)
}

/// El dibujo y el color del modo de ahora.
pub fn look(c: &Config) -> (&'static str, Option<u32>) {
    let l = LOOKS[index(&c.mode)];
    (l.0, (c.mode != MODES[0]).then_some(l.1))
}

pub fn names(i: usize) -> [&'static str; 2] {
    LOOKS[i].2
}

pub fn name(i: usize) -> &'static str {
    LOOKS[i].2[crate::lang::en() as usize]
}

impl App {
    /// En este modo no salen avisos; quedan en el panel.
    pub fn calm(&self) -> bool {
        self.cfg.calm.contains(&self.cfg.mode)
    }

    /// Cambia de modo. Lo que vaya a cerrar se muestra antes; con Cancelar no cambia nada.
    pub fn enter_mode(&mut self, i: usize) {
        let mode = MODES[i];
        if self.cfg.mode == mode {
            return;
        }
        let shut: Vec<_> = self.cfg.shut.iter().filter(|s| s.0 == mode).map(|s| s.1.clone()).collect();
        // Solo las que siguen sin ventana: una abierta puede tener algo sin guardar.
        let close: Vec<String> = if shut.is_empty() { vec![] } else { shell::background().into_iter().map(|g| g.path).filter(|p| shut.contains(p)).collect() };
        if close.is_empty() {
            return self.go_mode(i, close);
        }
        let mut m = Menu { acts: vec![] };
        let root = m.new();
        let me = name(i);
        m.note(root, &say!("El modo {me} va a cerrar:", "{me} mode is about to close:"));
        close.iter().for_each(|p| m.note(root, &format!("•  {}", shell::name(p))));
        m.note(root, tr("Lo que no hayas guardado en ellas se pierde.", "Anything you have not saved in them is lost."));
        m.sep(root);
        m.add(root, tr("Cerrarlas y entrar", "Close Them and Start"), false, Act::Enter(i, close));
        m.add(root, tr("Entrar sin cerrar nada", "Start Without Closing"), false, Act::Enter(i, vec![]));
        m.add(root, tr("Cancelar", "Cancel"), false, Act::Enter(index(&self.cfg.mode), vec![]));
        // El menú de modos acaba de irse: que no salga en la foto de atrás del vidrio.
        super::top::vanish();
        let _ = unsafe { windows::Win32::Graphics::Dwm::DwmFlush().and_then(|_| windows::Win32::Graphics::Dwm::DwmFlush()) };
        self.choose(m, root, self.hwnd, None);
    }

    pub(super) fn go_mode(&mut self, i: usize, close: Vec<String>) {
        let mode = MODES[i];
        if self.cfg.mode == mode {
            return;
        }
        self.own_wall();
        // El de Windows, para poder volver a él.
        if self.cfg.wall.is_empty() {
            self.cfg.wall = super::wall::present();
        }
        let wall = self.cfg.enter(mode);
        self.save_config();
        self.apply();
        self.refresh();
        if wall {
            self.put_wall();
        }
        self.keep_live();
        if !close.is_empty() {
            std::thread::spawn(move || {
                let left: Vec<_> = close.iter().filter(|p| !shell::quit(p)).map(|p| shell::name(p)).collect();
                if !left.is_empty() {
                    let left = left.join(", ");
                    install::ask(&say!("Windows no dejó cerrar {left}.", "Windows did not let {left} be closed."), MB_ICONWARNING);
                }
            });
        }
    }

    /// Modos automáticos, cada dos segundos: lo que piden las apps con ventana, y la hora. Con un juego delante
    /// ni se miran las ventanas.
    pub fn auto_mode(&mut self) {
        if !self.cfg.auto_modes || self.auto.1.is_some_and(|t| t.elapsed() < std::time::Duration::from_millis(1900)) {
            return;
        }
        self.auto.1 = Some(std::time::Instant::now());
        let exes: Vec<String> = if self.game.is_some() { vec![] } else { shell::windows().into_iter().filter_map(shell::exe_of).map(|e| e.rsplit('\\').next().unwrap_or_default().to_lowercase()).collect() };
        let has = |e: &str| exes.iter().any(|x| x == e);
        let now: Vec<&'static str> = [(self.game.is_some() || has("steam.exe"), MODES[3]), (has("winword.exe"), MODES[1])].into_iter().filter(|w| w.0).map(|w| w.1).collect();
        let Some(mode) = self.auto.0.step(&self.cfg.mode.clone(), now, shell::minute().rem_euclid(1440)) else { return };
        let i = index(&mode);
        self.go_mode(i, vec![]);
        // Con la isla, lo cuenta con un saltito.
        self.isle_says(LOOKS[i].0, LOOKS[i].1, &say!("Modo {}", "{} mode", name(i)), tr("Cambió solo", "Switched by itself"), false);
    }

    /// El menú de modos de la barra superior.
    pub fn modes_menu(&mut self) {
        let mut m = Menu { acts: vec![] };
        let root = m.new();
        self.list_modes(&mut m, root);
        m.sep(root);
        m.add(root, tr("Ajustar modos…", "Customize Modes…"), false, Act::Modes);
        self.choose(m, root, self.hwnd, None);
    }

    pub(super) fn list_modes(&self, m: &mut Menu, root: HMENU) {
        for (i, mode) in MODES.iter().enumerate() {
            m.add(root, name(i), self.cfg.mode == *mode, Act::Mode(i));
        }
    }

    /// Botones de la página de modos.
    pub fn run_modes(&mut self, act: Do) {
        let mode = self.cfg.mode.clone();
        match act {
            Do::Mode(i) => return self.enter_mode(i),
            Do::Calm => match self.calm() {
                true => self.cfg.calm.retain(|m| *m != mode),
                false => self.cfg.calm.push(mode),
            },
            Do::Shut(path) => {
                // En la página de la memoria se eligen las que se cierran al jugar.
                let game = self.settings.as_ref().is_some_and(Settings::users);
                let it = (if game { "juego".into() } else { mode }, path);
                match self.cfg.shut.iter().position(|s| *s == it) {
                    Some(at) => _ = self.cfg.shut.remove(at),
                    None => self.cfg.shut.push(it),
                }
            }
            _ => {}
        }
        self.save_config();
        self.apply();
    }
}

impl Ui<'_> {
    pub fn modes(&mut self, first: usize, all: &[Back]) {
        self.title(tr("Modos", "Modes"));
        let (now, en) = (index(&self.cfg.mode), crate::lang::en() as usize);
        let (gap, h) = (10.0, 92.0);
        let w = (W - SIDE - 48.0 - 4.0 * gap) / 5.0;
        for (i, l) in LOOKS.iter().enumerate() {
            let (x, y, on) = (SIDE + 24.0 + i as f32 * (w + gap), self.y, i == now);
            let hot = self.zone(x, y, w, h, Do::Mode(i));
            self.fill(x, y, w, h, 16.0, if on { accent() } else { self.fg }, if on { 1.0 } else if hot { 0.16 } else { 0.08 });
            self.fill(x + w / 2.0 - 19.0, y + 14.0, 38.0, 38.0, 19.0, if on { 0xffffff } else { l.1 }, if on { 0.25 } else { 1.0 });
            self.text(l.0, x + w / 2.0, y + 33.0, 0.5, 17.0, 400, 0xffffff);
            self.text(l.2[en], x + w / 2.0, y + 72.0, 0.5, 13.5, 600, if on { 0xffffff } else { self.fg });
        }
        self.y += h + 16.0;
        self.card(2);
        self.flag(tr("Cambiar solo", "Switch by itself"), tr("Juego al abrir Steam o un juego, Estudio con Word, y Normal a las 10 p. m.", "Gaming with Steam or a game, Study with Word, and Normal at 10 p.m."), "modos_auto");
        let calm = self.cfg.calm.contains(&self.cfg.mode);
        self.switch(tr("Sin avisos", "No notifications"), tr("No salen ni suenan; quedan en el panel. Los recordatorios de Dockito sí salen.", "They don't pop up or make sounds; they wait in the panel. Dockito's still show."), calm, Do::Calm);
        self.y += 14.0;
        for t in [LOOKS[now].3[en], tr("Recuerda su dock y su fondo: cámbialos ahora y quedan en este modo.", "It remembers its dock and wallpaper: change them now and they stay in this mode.")] {
            self.text(t, SIDE + 24.0, self.y, 0.0, 11.5, 400, self.dim());
            self.y += 17.0;
        }
        self.y += 13.0;
        self.text(tr("Cerrar al entrar", "Close when it starts"), SIDE + 24.0, self.y, 0.0, 13.0, 600, self.fg);
        self.y += 18.0;
        if all.is_empty() {
            self.card(1);
            self.row(tr("No hay apps en segundo plano para elegir.", "There are no background apps to choose from."));
        } else {
            self.card(all.len().min(SEEN));
        }
        let top = self.y;
        for b in all.iter().skip(first).take(SEEN) {
            let cy = self.y + ROW / 2.0;
            let on = self.cfg.shut.iter().any(|s| s.0 == self.cfg.mode && s.1 == b.path);
            self.zone(SIDE + 24.0, self.y, W - SIDE - 48.0, ROW, Do::Shut(b.path.clone()));
            self.icon(b.icon.as_deref(), cy);
            self.fit(&b.name, SIDE + 80.0, cy, 0.0, 14.0, 400, self.fg, 300.0);
            self.toggle(W - 40.0 - 42.0, cy, on);
            self.y += ROW;
        }
        self.scrollbar(top, SEEN as f32 * ROW, first, all.len(), SEEN);
        self.text(tr("Solo apps sin ventana, y siempre te las muestra antes de cerrarlas.", "Only apps without a window, and it always shows them to you before closing."), SIDE + 24.0, H - 40.0, 0.0, 11.5, 400, self.dim());
    }
}
