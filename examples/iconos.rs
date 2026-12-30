#[cfg(windows)]
fn main() {
    use std::collections::BTreeMap;
    use windows::{Win32::{Foundation::*, System::{Com::*, Variant::VARIANT}, UI::{Shell::*, WindowsAndMessaging::*}}, core::*};
    let args: Vec<String> = std::env::args().skip(1).collect();
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let all: IShellWindows = CoCreateInstance(&ShellWindows, None, CLSCTX_ALL).unwrap();
        let mut h = 0;
        let d = all.FindWindowSW(&VARIANT::from(0i32), &VARIANT::default(), SWC_DESKTOP, &mut h, SWFO_NEEDDISPATCH).unwrap();
        let b: IShellBrowser = d.cast::<IServiceProvider>().unwrap().QueryService(&SID_STopLevelBrowser).unwrap();
        let v: IFolderView2 = b.QueryActiveShellView().unwrap().cast().unwrap();
        if args.first().map(|a| a.as_str()) == Some("modo") {
            let (snap, auto) = (FWF_SNAPTOGRID.0 as u32, FWF_AUTOARRANGE.0 as u32);
            let on = match args[1].as_str() { "libre" => 0, "auto" => snap | auto, _ => snap };
            println!("modo {} {:?}", args[1], v.SetCurrentFolderFlags(snap | auto, on));
            return;
        }
        let (mut r, mut sp) = (RECT::default(), POINT::default());
        SystemParametersInfoW(SPI_GETWORKAREA, 0, Some(&raw mut r as *mut _), Default::default()).unwrap();
        v.GetSpacing(&mut sp).unwrap();
        let mut now: BTreeMap<String, (i32, i32)> = BTreeMap::new();
        for i in 0..v.ItemCount(SVGIO_ALLVIEW).unwrap() {
            let id = v.Item(i).unwrap();
            let at = v.GetItemPosition(id).unwrap();
            let n = SHGetNameFromIDList(id, SIGDN_NORMALDISPLAY).unwrap().to_string().unwrap().replace(' ', "_");
            if args.first().map(|a| a.as_str()) == Some("mover") && n.starts_with(&args[1]) {
                let c = |i: usize| args[i].parse::<i32>().unwrap();
                let p = POINT { x: r.left + c(2) * sp.x + 2, y: r.top + c(3) * sp.y + 2 };
                println!("mover {n} {:?}", v.SelectAndPositionItems(1, &(id as *const _), Some(&p), 0x80));
                return;
            }
            if args.first().map(|a| a.as_str()) == Some("donde") {
                if n.starts_with(&args[1]) {
                    println!("{} {} {} {} {} {}", at.x + sp.x / 2, at.y + 24, sp.x, sp.y, r.left, r.top);
                    return;
                }
                continue;
            }
            if args.first().map(|a| a.as_str()) == Some("poner") {
                let f = std::fs::read_to_string(&args[1]).unwrap();
                if let Some(l) = f.lines().find(|l| l.split(' ').next() == Some(n.as_str())) {
                    let c: Vec<i32> = l.split(' ').skip(1).map(|x| x.parse().unwrap()).collect();
                    let p = POINT { x: r.left + c[0] * sp.x + 2, y: r.top + c[1] * sp.y + 2 };
                    let _ = v.SelectAndPositionItems(1, &(id as *const _), Some(&p), 0x80);
                }
                continue;
            }
            now.insert(n, ((at.x - r.left).div_euclid(sp.x), (at.y - r.top).div_euclid(sp.y)));
        }
        if args.first().map(|a| a.as_str()) == Some("ref") {
            std::fs::write(&args[1], now.iter().map(|(n, c)| format!("{n} {} {}\n", c.0, c.1)).collect::<String>()).unwrap();
        }
        let old = std::fs::read_to_string(&args[1]).unwrap_or_default();
        let diff: Vec<_> = old.lines().filter_map(|l| {
            let p: Vec<_> = l.split(' ').collect();
            let was = (p[1].parse().unwrap(), p[2].parse().unwrap());
            now.get(p[0]).filter(|c| **c != was).map(|c| format!("{}:{},{}->{},{}", p[0], was.0, was.1, c.0, c.1))
        }).collect();
        println!("area {}..{} celdas {}x{} iconos {} cambiados {}: {}", r.top, r.bottom, (r.right - r.left) / sp.x, (r.bottom - r.top) / sp.y, now.len(), diff.len(), diff.join(" "));
    }
}
#[cfg(not(windows))]
fn main() {}
