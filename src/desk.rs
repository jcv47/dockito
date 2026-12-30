//! Los iconos del escritorio. Cuando cambia el espacio libre (el dock, la barra
//! de Windows, un juego que cambia la resolución) Windows no mueve solo los que
//! sobran: los riega todos. Aquí se sabe dónde quiere el usuario cada uno, y
//! después de cualquier cambio se devuelven a su lugar.
//!
//! La regla: solo se aprende con la pantalla quieta. Lo que se mueva junto con
//! un cambio de pantalla lo movió Windows, no el usuario.

use std::collections::{HashMap, HashSet};

/// Columna y fila en la pantalla principal, o un punto en otra.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
enum Spot {
    Cell(i32, i32),
    Px(i32, i32),
}
use Spot::*;

type Spots = HashMap<String, Spot>;

/// Lugar para cada icono: el suyo si cabe; si no, el prestado de la última vez (`seats`)
/// o el hueco más cercano. Los nuevos se quedan donde están. `free`: sin cuadrícula,
/// cada píxel es una celda. `on` dice si un punto cae en alguna pantalla.
fn arrange(icons: &[(String, Spot)], home: &Spots, seats: &Spots, (cols, rows): (i32, i32), free: bool, on: impl Fn(i32, i32) -> bool) -> Spots {
    let mut icons: Vec<_> = icons.iter().map(|(n, now)| (n, home.get(n).copied(), *now)).collect();
    icons.sort_by_key(|i| (i.1.unwrap_or(i.2), i.0));
    let (mut taken, mut out) = (HashSet::new(), Spots::new());
    let mut put = |name: &String, s: Option<Spot>| {
        let fits = match s {
            Some(Cell(c, r)) => (0..cols).contains(&c) && (0..rows).contains(&r),
            Some(Px(x, y)) => on(x, y),
            None => false,
        };
        if let Some(s) = s.filter(|_| fits)
            && !out.contains_key(name)
            && taken.insert(s)
        {
            out.insert(name.clone(), s);
        }
    };
    icons.iter().for_each(|i| put(i.0, i.1));
    icons.iter().for_each(|i| put(i.0, seats.get(i.0).copied()));
    icons.iter().filter(|i| !matches!(i.1, Some(Cell(..)))).for_each(|i| put(i.0, Some(i.2)));
    let left: Vec<_> = icons.iter().filter(|i| !out.contains_key(i.0)).collect();
    for (name, home, now) in left {
        let Cell(c, r) = home.filter(|h| matches!(h, Cell(..))).unwrap_or(*now) else { continue };
        let near = if free {
            Some(Cell(c.clamp(0, (cols - 1).max(0)), r.clamp(0, (rows - 1).max(0))))
        } else {
            let holes = (0..cols).flat_map(|c| (0..rows).map(move |r| (c, r))).filter(|h| !taken.contains(&Cell(h.0, h.1)));
            holes.min_by_key(|h| ((h.0 - c).pow(2) + (h.1 - r).pow(2), h.0, h.1)).map(|h| Cell(h.0, h.1))
        };
        let Some(s) = near else { break };
        taken.insert(s);
        out.insert(name.to_string(), s);
    }
    out
}

/// Lo que ya no está donde se dejó (`shown`) lo movió el usuario: ese es ahora su
/// lugar, y deja de ser el de otro. Uno que acaba de aparecer y ya tenía lugar (al
/// encender, o un archivo que se vuelve a guardar) no lo pierde. Devuelve si cambió algo.
fn learn(home: &mut Spots, shown: &Spots, now: &Spots) -> bool {
    let moved: Vec<_> = now.iter().filter(|(n, s)| shown.get(*n).map_or(!home.contains_key(*n), |was| was != *s) && home.get(*n) != Some(s)).collect();
    for (_, s) in &moved {
        home.retain(|_, h| h != *s);
    }
    home.extend(moved.iter().map(|(n, s)| ((*n).clone(), **s)));
    let new: Vec<_> = now.iter().filter(|(n, _)| !home.contains_key(*n)).collect();
    let changed = !moved.is_empty() || !new.is_empty();
    home.extend(new.into_iter().map(|(n, s)| (n.clone(), *s)));
    changed
}

/// Cómo estaba todo al cerrarse, para saber si alguien movió algo mientras tanto.
type Left = (u32, [i32; 9]);

/// Lo que se guarda en el disco.
#[derive(Clone, Default, PartialEq, Debug)]
struct Notes {
    /// El lugar que el usuario le dio a cada icono.
    home: Spots,
    /// Dónde se sientan, en cada tamaño de cuadrícula, los que no caben en el suyo.
    seats: HashMap<(i32, i32), Spots>,
    /// Sin "Alinear a la cuadrícula", los lugares van en píxeles.
    free: bool,
}

impl Notes {
    /// Anota a los que están fuera de su lugar. Devuelve si cambió algo.
    fn sit(&mut self, grid: (i32, i32), now: &Spots) -> bool {
        let away: Spots = if self.free { Spots::new() } else { now.iter().filter(|(n, s)| self.home.get(*n) != Some(s)).map(|(n, s)| (n.clone(), *s)).collect() };
        if self.seats.get(&grid).unwrap_or(&Spots::new()) == &away {
            return false;
        }
        self.seats.insert(grid, away);
        true
    }

    fn dump(&self, left: Option<Left>) -> String {
        let mut out = String::from(if self.free { "v2 libre\n" } else { "v2\n" });
        if let Some((pid, geo)) = left {
            out += &format!("cerrado {pid}{}\n", geo.iter().map(|n| format!(" {n}")).collect::<String>());
        }
        let mut put = |spots: &Spots| {
            for (name, s) in spots {
                out += &match s {
                    Cell(c, r) => format!("c {c} {r} {name}\n"),
                    Px(x, y) => format!("p {x} {y} {name}\n"),
                };
            }
        };
        put(&self.home);
        for ((c, r), spots) in &self.seats {
            put(&Spots::from([(String::new(), Cell(*c, *r))]));
            put(spots);
        }
        out
    }
}

fn parse(text: &str) -> (Notes, Option<Left>) {
    if !text.starts_with("v2") {
        return (Notes { home: old(text), ..Default::default() }, None);
    }
    let (mut notes, mut left, mut grid) = (Notes { free: text.starts_with("v2 libre"), ..Default::default() }, None, None);
    for line in text.lines().skip(1) {
        if let Some(l) = line.strip_prefix("cerrado ") {
            let n: Vec<i64> = l.split(' ').filter_map(|n| n.parse().ok()).collect();
            let geo: Vec<i32> = n.iter().skip(1).map(|n| *n as i32).collect();
            left = n.first().map(|n| *n as u32).zip(geo.try_into().ok());
            continue;
        }
        let p: Vec<_> = line.splitn(4, ' ').collect();
        let [kind, a, b, name] = p[..] else { continue };
        let (Ok(a), Ok(b)) = (a.parse(), b.parse()) else { continue };
        // Sin nombre: desde aquí van los prestados de esa cuadrícula.
        if name.is_empty() {
            grid = Some((a, b));
        }
        let to = grid.map_or(&mut notes.home, |g| notes.seats.entry(g).or_default());
        if !name.is_empty() {
            to.insert(name.into(), if kind == "p" { Px(a, b) } else { Cell(a, b) });
        }
    }
    (notes, left)
}

/// Las notas de antes de la 0.16: una lista por cada tamaño de cuadrícula. Vale la
/// última que se usó, y de las más altas los que en ella no cabían.
fn old(text: &str) -> Spots {
    let (mut all, mut last): (Vec<((i32, i32), Spots)>, _) = (vec![], None);
    for line in text.lines() {
        let p: Vec<_> = line.strip_prefix("ultima ").unwrap_or(line).splitn(3, ' ').collect();
        let n = |i: usize| p.get(i).and_then(|n| n.parse::<i32>().ok());
        let (Some(c), Some(r)) = (n(0), n(1)) else { continue };
        match p.get(2) {
            _ if line.starts_with("ultima ") => last = Some((c, r)),
            None => all.push(((c, r), Spots::new())),
            Some(name) => _ = all.last_mut().map(|a| a.1.insert((*name).into(), Cell(c, r))),
        }
    }
    let Some(last) = last else { return Spots::new() };
    let mut home = all.iter().find(|a| a.0 == last).map(|a| a.1.clone()).unwrap_or_default();
    for (_, icons) in all.iter().filter(|a| a.0.0 == last.0 && a.0.1 > last.1) {
        for (name, s) in icons {
            if matches!(s, Cell(_, r) if *r >= last.1) && !home.values().any(|h| h == s) && let Some(h) = home.get_mut(name) {
                *h = *s;
            }
        }
    }
    home
}

#[cfg(windows)]
pub use win::{hold, keep, leave, look, put_back, saved, shake};

#[cfg(windows)]
mod win {
    use super::*;
    use crate::shell;
    use std::{fs, path::PathBuf, sync::{OnceLock, atomic::{AtomicBool, AtomicU32, Ordering::SeqCst}, mpsc::{Receiver, RecvTimeoutError, Sender, channel}}, thread, time::{Duration, Instant}};
    use windows::{
        Win32::{
            Foundation::*,
            Graphics::Gdi::*,
            System::{Com::*, Variant::VARIANT},
            UI::{Shell::{Common::ITEMIDLIST, *}, WindowsAndMessaging::*},
        },
        core::*,
    };

    enum Say {
        /// Va a cambiar el espacio libre.
        Hold(Sender<()>),
        /// Ya cambió, y no fuimos nosotros.
        Shake,
        /// Buen momento para mirar si el usuario movió algo.
        Look,
        /// Guardar el orden de ahora, o volver al guardado.
        Keep,
        Back,
        /// El dock se cierra: dejarlo todo en su sitio.
        Leave(Sender<()>),
    }

    static TX: OnceLock<Sender<Say>> = OnceLock::new();
    /// Cuántas veces ha cambiado la pantalla. Se cuenta en cuanto Windows avisa,
    /// antes de que nadie pueda leer los iconos ya regados.
    static SHAKES: AtomicU32 = AtomicU32::new(0);
    /// Ya hay una mirada pedida.
    static LOOKING: AtomicBool = AtomicBool::new(false);

    fn say(s: Say) {
        let tx = TX.get_or_init(|| {
            let (tx, rx) = channel();
            thread::spawn(move || {
                let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) };
                Keeper::new(rx).work();
            });
            tx
        });
        let _ = tx.send(s);
    }

    /// Avisa que va a cambiar el espacio libre de la pantalla. Vuelve cuando ya
    /// está anotado dónde va cada icono; se acomodan después, en otro hilo.
    pub fn hold() {
        // Si Windows ya avisó de un cambio y el mensaje está en camino, que se cuente.
        let _ = unsafe { PeekMessageW(&mut MSG::default(), None, 0, 0, PM_NOREMOVE) };
        let (ack, done) = channel();
        say(Say::Hold(ack));
        // Si Explorer no responde, no se espera por él.
        let _ = done.recv_timeout(Duration::from_millis(600));
    }

    /// Cambió la resolución o el espacio libre.
    pub fn shake() {
        SHAKES.fetch_add(1, SeqCst);
        say(Say::Shake);
    }

    /// El usuario soltó algo en el escritorio, o salió de él.
    pub fn look() {
        if !LOOKING.swap(true, SeqCst) {
            say(Say::Look);
        }
    }

    pub fn keep() {
        say(Say::Keep);
    }

    pub fn put_back() {
        say(Say::Back);
    }

    /// Con el dock ya quitado: espera a que los iconos queden en su lugar.
    pub fn leave() {
        let (ack, done) = channel();
        say(Say::Leave(ack));
        let _ = done.recv_timeout(Duration::from_secs(5));
    }

    fn notes() -> PathBuf {
        shell::dir().join("iconos.txt")
    }

    fn kept() -> PathBuf {
        shell::dir().join("iconos-guardados.txt")
    }

    /// Si hay un orden guardado.
    pub fn saved() -> bool {
        kept().exists()
    }

    fn explorer() -> u32 {
        let mut pid = 0;
        unsafe { GetWindowThreadProcessId(GetShellWindow(), Some(&mut pid)) };
        pid
    }

    struct Keeper {
        rx: Receiver<Say>,
        notes: Notes,
        /// Dónde quedaron la última vez, y con qué pantalla.
        shown: Spots,
        geo: Option<[i32; 9]>,
        seen: u32,
        left: Option<Left>,
    }

    impl Keeper {
        fn new(rx: Receiver<Say>) -> Self {
            let (notes, left) = parse(&fs::read_to_string(notes()).unwrap_or_default());
            Self { rx, notes, shown: Spots::new(), geo: None, seen: SHAKES.load(SeqCst), left }
        }

        fn save(&self, left: Option<Left>) {
            let _ = fs::write(notes(), self.notes.dump(left));
        }

        fn calm(&self) -> bool {
            SHAKES.load(SeqCst) == self.seen
        }

        /// Los iconos, si la pantalla es la misma en la que se dejaron.
        fn still(&mut self) -> Option<Desk> {
            let d = self.read()?;
            if self.geo.is_none() {
                let same = self.left.take().is_some_and(|l| l == (explorer(), d.geo));
                if self.notes.home.is_empty() {
                    self.geo = Some(d.geo);
                } else if same {
                    // El dock los dejó en su sitio al cerrarse: lo que cambió desde
                    // entonces lo movió el usuario.
                    (self.geo, self.shown) = (Some(d.geo), d.goal(&self.notes));
                }
            }
            (self.calm() && self.geo == Some(d.geo)).then_some(d)
        }

        fn read(&mut self) -> Option<Desk> {
            match Desk::read() {
                Ok(d) => {
                    // Con y sin cuadrícula se mide distinto.
                    if self.notes.free != d.free {
                        self.notes = Notes { free: d.free, ..Default::default() };
                        self.shown.clear();
                        self.geo = None;
                    }
                    Some(d)
                }
                Err(e) => {
                    // "Organizar automáticamente": los ordena Windows, y lo hace bien.
                    if e.code() == E_ABORT {
                        self.notes = Notes::default();
                        self.geo = None;
                    }
                    None
                }
            }
        }

        /// Si apareció alguno que ya tenía su lugar y está en otro.
        fn astray(&self, d: &Desk) -> bool {
            d.icons.iter().any(|i| !self.shown.contains_key(&i.name) && self.notes.home.get(&i.name).is_some_and(|h| *h != i.spot))
        }

        fn learn(&mut self, d: &Desk) {
            let now = d.spots();
            if learn(&mut self.notes.home, &self.shown, &now) | self.notes.sit(d.grid, &now) {
                self.save(None);
            }
            self.shown = now;
        }

        fn work(mut self) {
            loop {
                match self.rx.recv_timeout(Duration::from_secs(60)) {
                    Ok(Say::Hold(ack)) => {
                        let before = self.still();
                        if let Some(d) = &before {
                            self.learn(d);
                        }
                        let _ = ack.send(());
                        self.settle(3000);
                    }
                    Ok(Say::Leave(ack)) => {
                        self.settle(900);
                        if let Some(g) = self.geo.filter(|_| self.calm()) {
                            self.save(Some((explorer(), g)));
                        }
                        let _ = ack.send(());
                    }
                    Ok(Say::Keep) => {
                        self.glance();
                        let _ = fs::write(kept(), self.notes.dump(None));
                    }
                    Ok(Say::Back) => {
                        let (kept, _) = parse(&fs::read_to_string(kept()).unwrap_or_default());
                        if !kept.home.is_empty() && kept.free == self.notes.free {
                            self.notes = kept;
                            self.save(None);
                            self.settle(1000);
                        }
                    }
                    Ok(Say::Shake) if self.calm() => {}
                    Ok(Say::Look) => {
                        LOOKING.store(false, SeqCst);
                        // Al soltar el mouse, el icono tarda un momento en llegar.
                        thread::sleep(Duration::from_millis(250));
                        self.glance();
                    }
                    Ok(Say::Shake) | Err(RecvTimeoutError::Timeout) => self.glance(),
                    Err(RecvTimeoutError::Disconnected) => return,
                }
            }
        }

        /// Aprende lo que haya movido el usuario, o arregla lo que haya regado Windows.
        fn glance(&mut self) {
            if let Some(d) = self.still() {
                if d.spots() == self.shown {
                    return;
                }
                // Un momento más, por si el aviso de un cambio de pantalla viene en camino.
                thread::sleep(Duration::from_millis(150));
                if let Some(d) = self.still() {
                    let astray = self.astray(&d);
                    self.learn(&d);
                    return if astray { self.settle(1000) };
                }
            }
            if !self.calm() || self.geo.is_some() {
                self.settle(3000);
            }
        }

        /// Pone cada icono en su lugar y vigila hasta que Windows los deje quietos.
        fn settle(&mut self, quiet: u64) {
            let quiet = Duration::from_millis(quiet);
            // Al encender el PC el dock puede llegar antes que el escritorio: se le espera.
            let mut late = true;
            let mut end = Instant::now() + Duration::from_secs(if quiet.as_secs() > 1 { 60 } else { 3 });
            let mut limit = end + Duration::from_secs(10);
            let (mut acks, mut last, mut tries) = (vec![], Spots::new(), 0);
            loop {
                let seen = SHAKES.load(SeqCst);
                if seen != self.seen {
                    self.seen = seen;
                    if !late {
                        end = Instant::now() + quiet;
                        limit = limit.max(end + Duration::from_secs(7));
                    }
                }
                if let Some(d) = self.read() {
                    if std::mem::take(&mut late) {
                        end = Instant::now() + quiet;
                        limit = end + Duration::from_secs(7);
                    }
                    // Si Windows no acepta un lugar, no se insiste para siempre.
                    let now = d.spots();
                    tries = if last == now { tries + 1 } else { 0 };
                    last = now;
                    if d.place(&d.goal(&self.notes)) && tries < 8 {
                        // En un PC cargado Windows puede tardar en regarlos.
                        end = end.max(Instant::now() + quiet).min(limit);
                    } else if Instant::now() >= end && SHAKES.load(SeqCst) == self.seen {
                        (self.shown, self.geo) = (d.spots(), Some(d.geo));
                        let now = self.shown.clone();
                        if learn(&mut self.notes.home, &self.shown, &now) | self.notes.sit(d.grid, &now) {
                            self.save(None);
                        }
                        break;
                    }
                }
                if Instant::now() >= limit {
                    // No se dejan: mejor no anotar nada que anotar un desorden.
                    self.geo = None;
                    break;
                }
                match self.rx.recv_timeout(Duration::from_millis(if late { 500 } else { 80 })) {
                    // Otro cambio seguido: lo anotado antes del primero sigue valiendo.
                    Ok(Say::Hold(ack)) => {
                        let _ = ack.send(());
                        end = end.max(Instant::now() + quiet);
                        limit = limit.max(end + Duration::from_secs(7));
                    }
                    Ok(Say::Leave(ack)) => {
                        acks.push(ack);
                        end = end.min(Instant::now() + Duration::from_millis(900));
                    }
                    Ok(Say::Look) => LOOKING.store(false, SeqCst),
                    Ok(_) | Err(RecvTimeoutError::Timeout) => {}
                    Err(RecvTimeoutError::Disconnected) => return,
                }
            }
            if !acks.is_empty() {
                if let Some(g) = self.geo {
                    self.save(Some((explorer(), g)));
                }
                acks.into_iter().for_each(|a| _ = a.send(()));
            }
        }
    }

    struct Icon {
        name: String,
        id: *mut ITEMIDLIST,
        spot: Spot,
    }

    impl Drop for Icon {
        fn drop(&mut self) {
            unsafe { CoTaskMemFree(Some(self.id as *const _)) };
        }
    }

    struct Desk {
        view: IFolderView2,
        window: HWND,
        /// Esquina del espacio libre en la vista, tamaño de cada celda y cuántas caben.
        origin: POINT,
        step: POINT,
        grid: (i32, i32),
        /// Sin "Alinear a la cuadrícula".
        free: bool,
        /// Pantalla, espacio libre, celda y modo: si nada de esto cambia, nadie los regó.
        geo: [i32; 9],
        icons: Vec<Icon>,
    }

    impl Desk {
        /// `E_ABORT` si los ordena Windows.
        fn read() -> Result<Self> {
            unsafe {
                let all: IShellWindows = CoCreateInstance(&ShellWindows, None, CLSCTX_ALL)?;
                let mut h = 0;
                let desk = all.FindWindowSW(&VARIANT::from(0i32), &VARIANT::default(), SWC_DESKTOP, &mut h, SWFO_NEEDDISPATCH)?;
                let browser: IShellBrowser = desk.cast::<IServiceProvider>()?.QueryService(&SID_STopLevelBrowser)?;
                let shown = browser.QueryActiveShellView()?;
                let view: IFolderView2 = shown.cast()?;
                let flags = view.GetCurrentFolderFlags()? as i32;
                if flags & FWF_AUTOARRANGE.0 != 0 {
                    return Err(E_ABORT.into());
                }
                let free = flags & FWF_SNAPTOGRID.0 == 0;
                let (mut area, mut step) = (RECT::default(), POINT::default());
                SystemParametersInfoW(SPI_GETWORKAREA, 0, Some(&raw mut area as *mut _), Default::default())?;
                view.GetSpacing(&mut step)?;
                if step.x <= 0 || step.y <= 0 {
                    return Err(E_FAIL.into());
                }
                let window = shown.GetWindow()?;
                let (sw, sh) = (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN));
                let geo = [sw, sh, area.left, area.top, area.right, area.bottom, step.x, step.y, free as i32];
                let mut origin = POINT { x: area.left, y: area.top };
                let _ = ScreenToClient(window, &mut origin);
                let (aw, ah) = (area.right - area.left, area.bottom - area.top);
                let grid = if free { (aw - step.x + 1, ah - step.y + 1) } else { (aw / step.x, ah / step.y) };
                if free {
                    step = POINT { x: 1, y: 1 };
                }
                let mut icons = vec![];
                for i in 0..view.ItemCount(SVGIO_ALLVIEW)? {
                    let mut icon = Icon { name: String::new(), id: view.Item(i)?, spot: Cell(0, 0) };
                    let at = view.GetItemPosition(icon.id)?;
                    let mut p = at;
                    let _ = ClientToScreen(window, &mut p);
                    // La principal empieza siempre en (0, 0).
                    icon.spot = if (-8..sw - 8).contains(&p.x) && (-8..sh - 8).contains(&p.y) {
                        Cell((at.x - origin.x).div_euclid(step.x), (at.y - origin.y).div_euclid(step.y))
                    } else {
                        Px(p.x, p.y)
                    };
                    let name = SHGetNameFromIDList(icon.id, SIGDN_DESKTOPABSOLUTEPARSING)?;
                    icon.name = name.to_string().unwrap_or_default();
                    CoTaskMemFree(Some(name.0 as *const _));
                    icons.push(icon);
                }
                Ok(Self { view, window, origin, step, grid, free, geo, icons })
            }
        }

        fn spots(&self) -> Spots {
            self.icons.iter().map(|i| (i.name.clone(), i.spot)).collect()
        }

        /// Dónde va cada uno.
        fn goal(&self, notes: &Notes) -> Spots {
            let icons: Vec<_> = self.icons.iter().map(|i| (i.name.clone(), i.spot)).collect();
            arrange(&icons, &notes.home, notes.seats.get(&self.grid).unwrap_or(&Spots::new()), self.grid, self.free, |x, y| unsafe { !MonitorFromPoint(POINT { x: x + 8, y: y + 8 }, MONITOR_DEFAULTTONULL).is_invalid() })
        }

        /// Devuelve si hubo que mover alguno.
        fn place(&self, goal: &Spots) -> bool {
            let away = self.icons.iter().filter_map(|i| Some((i, *goal.get(&i.name)?))).filter(|(i, s)| i.spot != *s);
            let mid = if self.free { 0 } else { 2 };
            let (ids, at): (Vec<_>, Vec<_>) = away
                .map(|(i, s)| {
                    let at = match s {
                        Cell(c, r) => POINT { x: self.origin.x + c * self.step.x + mid, y: self.origin.y + r * self.step.y + mid },
                        Px(x, y) => {
                            let mut p = POINT { x, y };
                            let _ = unsafe { ScreenToClient(self.window, &mut p) };
                            p
                        }
                    };
                    (i.id as *const ITEMIDLIST, at)
                })
                .unzip();
            if !ids.is_empty() {
                let flags = SVSI_POSITIONITEM.0 as u32 | 0x8000_0000; // SVSI_NOSTATECHANGE: sin tocar lo seleccionado.
                let _ = unsafe { self.view.SelectAndPositionItems(ids.len() as u32, ids.as_ptr(), Some(at.as_ptr()), flags) };
            }
            !ids.is_empty()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spots(l: &[(&str, (i32, i32))]) -> Spots {
        l.iter().map(|(n, c)| (n.to_string(), Cell(c.0, c.1))).collect()
    }

    fn list(s: &Spots) -> Vec<(String, Spot)> {
        s.iter().map(|(n, s)| (n.clone(), *s)).collect()
    }

    fn put(now: &Spots, home: &Spots, grid: (i32, i32)) -> Spots {
        arrange(&list(now), home, &Spots::new(), grid, false, |x, _| x < 0)
    }

    #[test]
    fn icons_keep_their_place() {
        // Tres columnas de diez, una suelta a la derecha y otra en la pantalla de la izquierda.
        let mut home: Spots = (0..30).map(|i| (format!("icono {i}"), Cell(i / 10, i % 10))).collect();
        home.insert("lejos".into(), Cell(24, 0));
        home.insert("otra".into(), Px(-300, 40));
        // Ahora caben nueve filas: solo se mueven los tres que sobran.
        let nine = put(&home, &home, (25, 9));
        assert_eq!(nine.len(), 32);
        assert!(home.iter().filter(|h| !matches!(h.1, Cell(_, 9))).all(|(n, s)| nine[n] == *s));
        assert_eq!([nine["icono 9"], nine["icono 19"], nine["icono 29"]], [Cell(3, 8), Cell(3, 7), Cell(4, 8)]);
        // Lo prestado se recuerda, aunque ahora haya un hueco más cerca.
        let seat = spots(&[("icono 9", (7, 7))]);
        assert_eq!(arrange(&list(&home), &home, &seat, (25, 9), false, |x, _| x < 0)["icono 9"], Cell(7, 7));
        // Un juego los riega en una pantalla pequeña; de vuelta, todos a su lugar, y uno nuevo no se lo quita a nadie.
        let mut now: Spots = nine.keys().enumerate().map(|(i, n)| (n.clone(), Cell(i as i32 % 13, i as i32 / 13))).collect();
        now.insert("nuevo".into(), Cell(0, 8));
        let back = put(&now, &home, (25, 10));
        assert!(home.iter().all(|(n, s)| back[n] == *s));
        assert_eq!(back["nuevo"], Cell(3, 8));
        // Más iconos que celdas: sobra alguno, pero no se cuelga.
        assert_eq!(put(&home, &Spots::new(), (2, 5)).len(), 11);
        // Sin la otra pantalla, ese icono se queda donde lo puso Windows.
        now.insert("otra".into(), Cell(9, 5));
        assert_eq!(arrange(&list(&now), &home, &Spots::new(), (25, 10), false, |_, _| false)["otra"], Cell(9, 5));
        // Sin cuadrícula no hay huecos: se arriman al borde.
        assert_eq!(arrange(&list(&spots(&[("a", (500, 990))])), &Spots::new(), &Spots::new(), (1000, 900), true, |_, _| true)["a"], Cell(500, 899));
    }

    #[test]
    fn only_the_user_changes_a_place() {
        // `c` no cabe en nueve filas y se ve en otra parte.
        let mut home = spots(&[("a", (0, 0)), ("b", (0, 1)), ("c", (0, 9))]);
        let shown = put(&home, &home, (25, 9));
        assert!(!learn(&mut home, &shown, &shown));
        assert_eq!(home["c"], Cell(0, 9));
        // El usuario mueve `a` y crea `d`; `c` sigue teniendo su lugar.
        let mut now = shown.clone();
        now.extend(spots(&[("a", (15, 3)), ("d", (0, 0))]));
        assert!(learn(&mut home, &shown, &now));
        assert_eq!(home, spots(&[("a", (15, 3)), ("b", (0, 1)), ("c", (0, 9)), ("d", (0, 0))]));
        // Ocupa el lugar de alguien que no se veía ahí: ese se queda donde está ahora.
        let shown = now.clone();
        now.extend(spots(&[("b", (0, 9))]));
        learn(&mut home, &shown, &now);
        assert_eq!([home["b"], home["c"]], [Cell(0, 9), now["c"]]);
        // Uno que aparece tarde en cualquier parte no pierde su lugar.
        let mut late = spots(&[("a", (4, 4))]);
        assert!(!learn(&mut late, &Spots::new(), &spots(&[("a", (0, 0))])));
        assert_eq!(late["a"], Cell(4, 4));
        // Dos que cambian de sitio entre ellos.
        let mut home = spots(&[("a", (0, 0)), ("b", (0, 1))]);
        let shown = home.clone();
        learn(&mut home, &shown, &spots(&[("a", (0, 1)), ("b", (0, 0))]));
        assert_eq!(home, spots(&[("a", (0, 1)), ("b", (0, 0))]));
    }

    #[test]
    fn notes() {
        let mut home = spots(&[(r"C:\Mis cosas\a b.txt", (3, 4))]);
        home.insert("otra".into(), Px(-300, 40));
        let left = Some((70000, [1920, 1080, 0, 28, 1920, 1007, 76, 98, 0]));
        let mut notes = Notes { home, ..Default::default() };
        assert!(notes.sit((25, 9), &spots(&[(r"C:\Mis cosas\a b.txt", (1, 1))])));
        assert!(!notes.sit((25, 9), &notes.seats[&(25, 9)].clone()));
        assert_eq!(parse(&notes.dump(left)), (notes.clone(), left));
        notes.free = true;
        assert_eq!(parse(&notes.dump(None)), (notes, None));
        assert!(parse("basura\n1\n\n3 4 suelto").0.home.is_empty());
        // Las de versiones viejas: vale la última cuadrícula, y `c` tenía su lugar en la más alta.
        let was = "ultima 25 9\n25 10\n0 0 a\n0 9 c d\n25 9\n5 5 a\n3 0 c d\n17 9\n1 1 a\n";
        assert_eq!(parse(was).0.home, spots(&[("a", (5, 5)), ("c d", (0, 9))]));
    }
}
