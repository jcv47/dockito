#[cfg(windows)]
#[path = "../src/desk.rs"]
#[allow(dead_code)]
mod desk;
#[cfg(windows)]
fn main() {
    use windows::Win32::{Foundation::POINT, System::Com::*};
    let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
    let v = desk::view().expect("vista");
    let mut sp = POINT::default();
    unsafe {
        v.GetSpacing(&mut sp).unwrap();
        if std::env::args().nth(1).as_deref() == Some("suelto") {
            let r = v.SetCurrentFolderFlags(1 | 4, 4); // sin orden automático, alineado
            println!("banderas {r:?}");
        }
        let t = std::time::Instant::now();
        let l = desk::read(&v);
        println!("area {:?} espacio {:?} banderas {:#x} tarda {:?}", desk::area(), sp, v.GetCurrentFolderFlags().unwrap(), t.elapsed());
        match l {
            Ok(mut l) => {
                l.sort_by_key(|i| (i.1.x, i.1.y));
                println!("{}", l.iter().map(|(n, p)| format!("{}@{},{}", n.rsplit('\\').next().unwrap(), p.x, p.y)).collect::<Vec<_>>().join(" "));
            }
            Err(e) => println!("{e}"),
        }
    }
}
#[cfg(not(windows))]
fn main() {}
