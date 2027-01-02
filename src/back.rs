//! Qué procesos forman una misma app y cuáles siguen vivas sin ventana. Sin
//! Win32: se prueba en cualquier sistema.

pub struct Proc {
    pub pid: u32,
    pub parent: u32,
    pub path: String,
    pub born: u64,
    pub mem: u64,
    /// Si tiene una ventana abierta, aunque esté minimizada o en otro escritorio.
    pub shown: bool,
}

#[derive(Debug, PartialEq)]
pub struct Group {
    pub path: String,
    /// El proceso principal va primero.
    pub pids: Vec<u32>,
    pub mem: u64,
    /// Alguno tiene una ventana abierta.
    pub shown: bool,
    /// Es de Windows.
    pub system: bool,
}

const WEBVIEW: &str = r"\msedgewebview2.exe";

/// Carpeta de la app dentro de donde se instalan los programas.
fn home(path: &str) -> Option<&str> {
    let roots = [r"\windowsapps\", r"\program files\", r"\program files (x86)\", r"\appdata\local\programs\", r"\appdata\local\", r"\appdata\roaming\"];
    let at = roots.iter().find_map(|r| Some(path.find(r)? + r.len()))?;
    Some(&path[..at + path[at..].find('\\')?])
}

/// Si `child` es un ayudante de `parent` y no otra app que este abrió.
fn helper(child: &str, parent: &str) -> bool {
    let dir = parent.rfind('\\').map_or(parent, |i| &parent[..=i]);
    child.ends_with(WEBVIEW) || child.starts_with(dir) || home(child).is_some_and(|h| Some(h) == home(parent))
}

/// Lo que es de Windows aunque no viva en su carpeta: Defender, los widgets.
fn system(path: &str) -> bool {
    path.contains(r"\windows defender\") || path.contains(r"\windowsapps\microsoftwindows.")
}

/// Las apps abiertas, sin lo que es de Windows ni el propio Dockito.
pub fn groups(procs: Vec<Proc>, windir: &str, me: &str) -> Vec<Group> {
    let me = me.to_lowercase();
    families(procs, windir).into_iter().filter(|g| !g.system && !g.path.ends_with(WEBVIEW) && g.path != me).collect()
}

/// Todo lo que está abierto, junto por app. Lo que vive en `windir` es de Windows.
pub fn families(mut procs: Vec<Proc>, windir: &str) -> Vec<Group> {
    procs.iter_mut().for_each(|p| p.path = p.path.to_lowercase());
    let windir = format!(r"{}\", windir.to_lowercase().trim_end_matches('\\'));
    let spot: std::collections::HashMap<u32, usize> = procs.iter().enumerate().map(|(i, p)| (p.pid, i)).collect();
    let root = |mut i: usize| {
        // El número de un proceso muerto se reutiliza: un padre siempre es mayor que su hijo.
        while let Some(&p) = spot.get(&procs[i].parent).filter(|p| procs[**p].pid != procs[i].pid && procs[**p].born < procs[i].born) {
            let (child, parent) = (&procs[i].path, &procs[p].path);
            // Cada programa de Windows es una cosa distinta, aunque vivan en la misma carpeta.
            if !helper(child, parent) || parent.starts_with(&windir) && child != parent && !child.ends_with(WEBVIEW) {
                break;
            }
            i = p;
        }
        i
    };
    let mut out: Vec<Group> = vec![];
    for (i, p) in procs.iter().enumerate() {
        let r = root(i);
        let path = &procs[r].path;
        // Sin ruta, solo el nombre: de otro usuario, casi siempre Windows.
        let of_windows = path.starts_with(&windir) || system(path) || !path.contains('\\');
        let file = |p: &str| p.rsplit('\\').next().unwrap_or_default().to_string();
        let n = out.iter().position(|g| {
            // En una app de la Store, todo lo de su paquete es ella, lo haya abierto quien sea.
            g.path == *path || (path.contains(r"\windowsapps\") && home(path) == home(&g.path)) || of_windows && g.system && file(path) == file(&g.path)
        }).unwrap_or_else(|| {
            out.push(Group { path: path.clone(), pids: vec![], mem: 0, shown: false, system: of_windows });
            out.len() - 1
        });
        let g = &mut out[n];
        if path.len() > g.path.len() && g.system {
            g.path = path.clone();
        }
        g.pids.insert(if r == i { 0 } else { g.pids.len() }, p.pid);
        g.mem += p.mem;
        g.shown |= p.shown;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(pid: u32, parent: u32, path: &str, shown: bool) -> Proc {
        Proc { pid, parent, path: path.into(), born: pid as u64, mem: 10, shown }
    }

    fn list(procs: Vec<Proc>) -> Vec<(String, Vec<u32>)> {
        groups(procs, r"C:\Windows", r"C:\d\dockito.exe").into_iter().filter(|g| !g.shown).map(|g| (g.path.rsplit('\\').next().unwrap().into(), g.pids)).collect()
    }

    #[test]
    fn background() {
        let steam = r"C:\Program Files (x86)\Steam\steam.exe";
        let web = r"C:\Program Files (x86)\Steam\bin\cef\steamwebhelper.exe";
        // Windows, el propio dock y los ayudantes no salen por su cuenta.
        let all = |shown| vec![p(1, 0, r"C:\Windows\explorer.exe", true), p(3, 2, web, shown), p(2, 1, steam, false), p(4, 1, r"C:\d\Dockito.exe", false)];
        assert_eq!(list(all(false)), [("steam.exe".into(), vec![2, 3])]);
        // La ventana de Steam es de su ayudante: con ella abierta no está de fondo.
        assert_eq!(list(all(true)), []);
        // Lo que una app abre de otra carpeta es otra app.
        let node = r"C:\Program Files\nodejs\node.exe";
        assert_eq!(list(vec![p(1, 0, r"C:\Users\a\AppData\Local\Programs\Code\Code.exe", true), p(2, 1, node, false)]), [("node.exe".into(), vec![2])]);
        // Epic: el ayudante está en otra carpeta de la misma app.
        let epic = [r"C:\Program Files\Epic Games\Launcher\Portal\EpicGamesLauncher.exe", r"C:\Program Files\Epic Games\Launcher\Engine\EpicWebHelper.exe"];
        assert_eq!(list(vec![p(1, 0, epic[0], false), p(2, 1, epic[1], false)]), [("epicgameslauncher.exe".into(), vec![1, 2])]);
        // Un padre "más joven" es un número reutilizado; y sin ciclos.
        assert_eq!(list(vec![p(9, 0, steam, true), p(2, 9, web, false)]), [("steamwebhelper.exe".into(), vec![2])]);
        assert_eq!(list(vec![p(2, 2, steam, false)]).len(), 1);
        // La Terminal abierta: su consola la lanza Windows, pero cerrarla la tumbaría.
        let term = |exe: &str| format!(r"C:\Program Files\WindowsApps\Microsoft.WindowsTerminal_1\{exe}");
        assert_eq!(list(vec![p(2, 1, &term("OpenConsole.exe"), false), p(3, 1, &term("WindowsTerminal.exe"), true)]), []);
        assert_eq!(list(vec![p(2, 1, r"C:\ProgramData\Microsoft\Windows Defender\Platform\4\MpDefenderSession.exe", false)]), []);
        // Para el Administrador de tareas sí sale todo: cada programa de Windows aparte, y los servicios juntos.
        let all = families(vec![p(1, 0, r"C:\Windows\explorer.exe", true), p(2, 1, r"C:\Windows\System32\notepad.exe", true), p(3, 0, "svchost.exe", false), p(4, 0, r"C:\Windows\System32\svchost.exe", false), p(5, 1, steam, false)], r"C:\Windows");
        assert_eq!(all.iter().map(|g| (g.pids.len(), g.system)).collect::<Vec<_>>(), [(1, true), (1, true), (2, true), (1, false)]);
        // WebView2 va con quien lo abrió, y si es de Windows no se muestra.
        assert_eq!(list(vec![p(1, 0, r"C:\Windows\SystemApps\s\SearchHost.exe", false), p(2, 1, r"C:\Program Files (x86)\Microsoft\EdgeWebView\msedgewebview2.exe", false)]), []);
    }
}
