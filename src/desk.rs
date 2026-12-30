//! Los iconos del escritorio. Al reservar espacio caben menos filas, y Windows
//! no mueve solo los que sobran: los riega todos. Aquí se anota dónde estaba
//! cada uno antes del cambio y se devuelve a su lugar después.

use std::collections::{HashMap, HashSet};

/// Columna y fila.
type Cell = (i32, i32);
/// Dónde va cada icono en cada tamaño de cuadrícula (columnas y filas).
type Known = HashMap<Cell, HashMap<String, Cell>>;

/// Lugar para cada icono en una cuadrícula de `cols` x `rows`: el que ya tuvo
/// en ella, si no el de ahora, y los que no caben van a los primeros huecos.
fn arrange(icons: &[(String, Cell)], known: Option<&HashMap<String, Cell>>, (cols, rows): Cell) -> HashMap<String, Cell> {
    let mut icons: Vec<_> = icons.iter().collect();
    icons.sort_by_key(|i| i.1);
    let (mut taken, mut out) = (HashSet::new(), HashMap::new());
    let mut put = |name: &String, c: Cell| {
        let fits = (0..cols).contains(&c.0) && (0..rows).contains(&c.1);
        if fits && !out.contains_key(name) && taken.insert(c) {
            out.insert(name.clone(), c);
        }
    };
    for (name, _) in &icons {
        if let Some(c) = known.and_then(|k| k.get(name)) {
            put(name, *c);
        }
    }
    icons.iter().for_each(|(name, c)| put(name, *c));
    let mut free = (0..cols).flat_map(|c| (0..rows).map(move |r| (c, r))).filter(|c| !taken.contains(c)).collect::<Vec<_>>().into_iter();
    for (name, _) in &icons {
        if !out.contains_key(name) && let Some(c) = free.next() {
            out.insert(name.clone(), c);
        }
    }
    out
}

/// Anota dónde está cada icono. Lo que el usuario movió desde la última vez vale
/// también en las demás cuadrículas: si no, al cambiar el espacio libre
/// volvería a su sitio viejo.
fn learn(known: &mut Known, grid: Cell, now: HashMap<String, Cell>) {
    let old = known.insert(grid, now.clone()).unwrap_or_default();
    let moved: Vec<_> = now.iter().filter(|(name, c)| old.get(*name).is_some_and(|o| o != *c)).collect();
    for (size, icons) in known.iter_mut().filter(|k| *k.0 != grid) {
        moved.iter().for_each(|m| _ = icons.remove(m.0));
        for &(name, c) in &moved {
            if (0..size.0).contains(&c.0) && (0..size.1).contains(&c.1) {
                icons.retain(|_, o| o != c);
                icons.insert(name.clone(), *c);
            }
        }
    }
}

/// Las versiones viejas no pasaban lo movido de una cuadrícula a otra, así que
/// la del escritorio sin dock puede estar atrasada: se queda la que más se le parece.
fn adopt(known: &mut Known, full: Cell) -> Option<Cell> {
    let best = known.keys().filter(|k| **k != full).min_by_key(|k| ((k.0 - full.0).abs(), (k.1 - full.1).abs())).copied()?;
    known.retain(|k, _| *k == best);
    Some(best)
}

fn dump(known: &Known, last: Option<Cell>) -> String {
    let mut out = last.map_or(String::new(), |(c, r)| format!("ultima {c} {r}\n"));
    for ((c, r), icons) in known {
        out += &format!("{c} {r}\n");
        icons.iter().for_each(|(name, (c, r))| out += &format!("{c} {r} {name}\n"));
    }
    out
}

/// Lo anotado, y la cuadrícula en la que quedó todo.
fn parse(text: &str) -> (Known, Option<Cell>) {
    let (mut known, mut key, mut last) = (Known::new(), None, None);
    for line in text.lines() {
        if let Some((c, r)) = line.strip_prefix("ultima ").and_then(|l| l.split_once(' ')) {
            last = c.parse().ok().zip(r.parse().ok());
            continue;
        }
        let mut p = line.splitn(3, ' ');
        let mut n = || p.next()?.parse::<i32>().ok();
        let (Some(c), Some(r)) = (n(), n()) else { continue };
        match (p.next(), key) {
            (None, _) => {
                key = Some((c, r));
                known.entry((c, r)).or_default();
            }
            (Some(name), Some(k)) => _ = known.entry(k).or_default().insert(name.into(), (c, r)),
            _ => {}
        }
    }
    (known, last)
}

#[cfg(windows)]
pub use win::hold;

#[cfg(windows)]
mod win {
    use super::*;
    use crate::shell;
    use std::{fs, sync::{OnceLock, mpsc::{Receiver, RecvTimeoutError, Sender, channel}}, thread, time::{Duration, Instant}};
    use windows::{
        Win32::{
            Foundation::*,
            Graphics::Gdi::ScreenToClient,
            System::{Com::*, Variant::VARIANT},
            UI::{Shell::{Common::ITEMIDLIST, *}, WindowsAndMessaging::*},
        },
        core::*,
    };

    /// Avisa que va a cambiar el espacio libre de la pantalla. Vuelve cuando ya
    /// está anotado dónde va cada icono; los acomoda después, en otro hilo.
    pub fn hold() {
        static TX: OnceLock<Sender<Sender<()>>> = OnceLock::new();
        let tx = TX.get_or_init(|| {
            let (tx, rx) = channel();
            thread::spawn(move || {
                let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) };
                work(&rx);
            });
            tx
        });
        let (ack, done) = channel();
        let _ = tx.send(ack);
        // Si Explorer no responde, no se espera por él.
        let _ = done.recv_timeout(Duration::from_millis(500));
    }

    fn work(rx: &Receiver<Sender<()>>) {
        let file = shell::dir().join("iconos.txt");
        // `last`: la cuadrícula en la que quedó todo la última vez.
        let (mut known, mut last) = parse(&fs::read_to_string(&file).unwrap_or_default());
        let save = |known: &Known, last| _ = fs::write(&file, dump(known, last));
        let mut starting = true;
        while let Ok(ack) = rx.recv() {
            let before = Desk::read().ok();
            if let Some(d) = before.as_ref().filter(|_| last.is_none()) {
                last = adopt(&mut known, d.grid);
            }
            let same = before.as_ref().is_some_and(|d| last.is_none_or(|l| l == d.grid));
            if let Some(d) = before.as_ref().filter(|_| same) {
                learn(&mut known, d.grid, d.cells());
                last = Some(d.grid);
                save(&known, last);
            }
            // Al cerrarse el dock, Windows pudo regarlos: al volver vale lo
            // anotado, no lo que haya en pantalla.
            let kept = last.filter(|_| std::mem::take(&mut starting) && !same).and_then(|l| known.get(&l)).cloned().unwrap_or_default();
            // Si cambió por otra razón (la resolución, por ejemplo), Windows ya
            // se encarga, salvo que se sepa dónde iba cada uno.
            let ours = same || !kept.is_empty() || before.is_none();
            let _ = ack.send(());
            // Al encender el PC el dock puede llegar antes que el escritorio: se
            // le espera, y cada icono va a donde quedó la última vez.
            // ponytail: si se va la luz, vale lo anotado en el último cambio.
            let mut late = before.is_none();
            let mut end = Instant::now() + Duration::from_millis(if late { 60_000 } else { 3000 });
            let mut limit = end.max(Instant::now() + Duration::from_secs(10));
            while Instant::now() < end {
                match rx.recv_timeout(Duration::from_millis(if late { 500 } else { 80 })) {
                    // Otro cambio seguido: lo anotado antes del primero sigue valiendo.
                    Ok(ack) => {
                        let _ = ack.send(());
                        end = end.max(Instant::now() + Duration::from_millis(3000));
                        limit = limit.max(end + Duration::from_secs(7));
                    }
                    Err(RecvTimeoutError::Disconnected) => return,
                    Err(RecvTimeoutError::Timeout) => {}
                }
                if let Some(now) = Desk::read().ok().filter(|d| ours || known.contains_key(&d.grid)) {
                    if late {
                        late = false;
                        end = Instant::now() + Duration::from_millis(3000);
                        limit = end + Duration::from_secs(7);
                    }
                    let icons: Vec<_> = before.as_ref().unwrap_or(&now).icons.iter().map(|i| (i.name.clone(), *kept.get(&i.name).unwrap_or(&i.cell))).collect();
                    if now.place(&arrange(&icons, known.get(&now.grid), now.grid)) {
                        // En un PC cargado Windows puede tardar: se vigila hasta que se queden quietos.
                        end = end.max(Instant::now() + Duration::from_millis(2500)).min(limit);
                    }
                }
            }
            if let Ok(d) = Desk::read() {
                last = Some(d.grid);
                known.insert(d.grid, d.cells());
                save(&known, last);
            }
        }
    }

    struct Icon {
        name: String,
        id: *mut ITEMIDLIST,
        cell: Cell,
    }

    impl Drop for Icon {
        fn drop(&mut self) {
            unsafe { CoTaskMemFree(Some(self.id as *const _)) };
        }
    }

    struct Desk {
        view: IFolderView2,
        /// Esquina del espacio libre y tamaño de cada celda, en píxeles de la vista.
        origin: POINT,
        step: POINT,
        grid: Cell,
        icons: Vec<Icon>,
    }

    impl Desk {
        fn read() -> Result<Self> {
            unsafe {
                let all: IShellWindows = CoCreateInstance(&ShellWindows, None, CLSCTX_ALL)?;
                let mut h = 0;
                let desk = all.FindWindowSW(&VARIANT::from(0i32), &VARIANT::default(), SWC_DESKTOP, &mut h, SWFO_NEEDDISPATCH)?;
                let browser: IShellBrowser = desk.cast::<IServiceProvider>()?.QueryService(&SID_STopLevelBrowser)?;
                let shown = browser.QueryActiveShellView()?;
                let view: IFolderView2 = shown.cast()?;
                // Con "Organizar automáticamente" Windows los ordena bien, y sin
                // "Alinear a la cuadrícula" no hay celdas.
                let flags = view.GetCurrentFolderFlags()? as i32;
                if flags & FWF_AUTOARRANGE.0 != 0 || flags & FWF_SNAPTOGRID.0 == 0 {
                    return Err(E_ABORT.into());
                }
                let (mut free, mut step) = (RECT::default(), POINT::default());
                SystemParametersInfoW(SPI_GETWORKAREA, 0, Some(&raw mut free as *mut _), Default::default())?;
                view.GetSpacing(&mut step)?;
                if step.x <= 0 || step.y <= 0 {
                    return Err(E_ABORT.into());
                }
                let mut origin = POINT { x: free.left, y: free.top };
                let _ = ScreenToClient(shown.GetWindow()?, &mut origin);
                let grid = ((free.right - free.left) / step.x, (free.bottom - free.top) / step.y);
                let mut icons = vec![];
                for i in 0..view.ItemCount(SVGIO_ALLVIEW)? {
                    let mut icon = Icon { name: String::new(), id: view.Item(i)?, cell: (0, 0) };
                    let at = view.GetItemPosition(icon.id)?;
                    icon.cell = ((at.x - origin.x).div_euclid(step.x), (at.y - origin.y).div_euclid(step.y));
                    let name = SHGetNameFromIDList(icon.id, SIGDN_DESKTOPABSOLUTEPARSING)?;
                    icon.name = name.to_string().unwrap_or_default();
                    CoTaskMemFree(Some(name.0 as *const _));
                    // ponytail: solo la pantalla principal; en las demás no se reserva nada.
                    if (0..grid.0).contains(&icon.cell.0) {
                        icons.push(icon);
                    }
                }
                Ok(Self { view, origin, step, grid, icons })
            }
        }

        fn cells(&self) -> HashMap<String, Cell> {
            self.icons.iter().map(|i| (i.name.clone(), i.cell)).collect()
        }

        /// Devuelve si hubo que mover alguno.
        fn place(&self, goal: &HashMap<String, Cell>) -> bool {
            let away = self.icons.iter().filter_map(|i| Some((i, *goal.get(&i.name)?))).filter(|(i, c)| i.cell != *c);
            let (ids, at): (Vec<_>, Vec<_>) = away
                .map(|(i, c)| {
                    let mid = |o: i32, c: i32, step: i32| o + c * step + 2;
                    (i.id as *const ITEMIDLIST, POINT { x: mid(self.origin.x, c.0, self.step.x), y: mid(self.origin.y, c.1, self.step.y) })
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

    #[test]
    fn icons_keep_their_place() {
        // Tres columnas de diez y una suelta a la derecha; ahora caben nueve filas.
        let mut icons: Vec<(String, Cell)> = (0..30).map(|i| (format!("icono {i}"), (i / 10, i % 10))).collect();
        icons.push(("lejos".into(), (24, 0)));
        let out = arrange(&icons, None, (25, 9));
        assert_eq!(out.len(), 31);
        assert!(icons.iter().filter(|i| i.1.1 < 9).all(|(n, c)| out[n] == *c));
        assert_eq!([&out["icono 9"], &out["icono 19"], &out["icono 29"]], [&(3, 0), &(3, 1), &(3, 2)]);
        // De vuelta a diez filas, cada uno a donde estaba; uno nuevo no le quita el sitio a nadie.
        let mut now: Vec<_> = out.into_iter().collect();
        now.push(("nuevo".into(), (0, 8)));
        let before: HashMap<_, _> = icons.iter().cloned().collect();
        let back = arrange(&now, Some(&before), (25, 10));
        assert!(icons.iter().all(|(n, c)| back[n] == *c));
        assert_eq!(back["nuevo"], (3, 0));
        // Más iconos que celdas: sobra alguno, pero no se cuelga.
        assert_eq!(arrange(&icons, None, (2, 5)).len(), 10);
    }

    #[test]
    fn notes() {
        let known = Known::from([((25, 9), HashMap::from([(r"C:\Mis cosas\a b.txt".to_string(), (3, 4))])), ((25, 10), HashMap::new())]);
        assert_eq!(parse(&dump(&known, Some((25, 9)))), (known.clone(), Some((25, 9))));
        assert_eq!(parse(&dump(&known, None)), (known, None));
        assert!(parse("basura\n1\n\n3 4 sin cuadrícula").0.is_empty());
    }

    #[test]
    fn moves_carry_over() {
        let cells = |l: &[(&str, Cell)]| l.iter().map(|(n, c)| (n.to_string(), *c)).collect::<HashMap<_, _>>();
        // `c` no cabía en nueve filas y pasó a (3, 0).
        let mut known = Known::from([((25, 10), cells(&[("a", (0, 0)), ("b", (0, 1)), ("c", (0, 9))])), ((25, 9), cells(&[("a", (0, 0)), ("b", (0, 1)), ("c", (3, 0))]))]);
        // Con el dock a la vista, el usuario mueve `a`: con diez filas también cambia; `c` vuelve a la suya.
        learn(&mut known, (25, 9), cells(&[("a", (15, 3)), ("b", (0, 1)), ("c", (3, 0))]));
        assert_eq!(known[&(25, 10)], cells(&[("a", (15, 3)), ("b", (0, 1)), ("c", (0, 9))]));
        // Y al revés, a un sitio que en la otra ocupaba alguien, o que allí no existe.
        learn(&mut known, (25, 10), cells(&[("a", (3, 0)), ("b", (5, 9)), ("c", (0, 9))]));
        assert_eq!(known[&(25, 9)], cells(&[("a", (3, 0))]));
        // Dos que cambian de sitio entre ellos.
        let mut known = Known::from([((25, 10), cells(&[("a", (0, 0)), ("b", (0, 1))])), ((25, 9), cells(&[("a", (0, 0)), ("b", (0, 1))]))]);
        learn(&mut known, (25, 9), cells(&[("a", (0, 1)), ("b", (0, 0))]));
        assert_eq!(known[&(25, 10)], cells(&[("a", (0, 1)), ("b", (0, 0))]));
    }

    #[test]
    fn old_notes_do_not_come_back() {
        let mut known = Known::from([((25, 10), HashMap::new()), ((25, 9), HashMap::new()), ((14, 7), HashMap::new())]);
        assert_eq!(adopt(&mut known, (25, 10)), Some((25, 9)));
        assert_eq!(known.len(), 1);
        assert_eq!(adopt(&mut Known::new(), (25, 10)), None);
    }
}
