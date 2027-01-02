//! Los contadores de rendimiento de Windows. Su biblioteca se carga al usarlos y se suelta al terminar: el dock no se
//! queda con ella en memoria.

use windows::{
    Win32::{Foundation::*, System::{LibraryLoader::*, Performance::*}},
    core::*,
};

pub type Raw = PDH_RAW_COUNTER;

/// Con decimales y sin tope: a más de su velocidad base, un hilo pasa del 100 %.
const PLAIN: PDH_FMT = PDH_FMT(0x200 | 0x8000);

pub struct Pdh {
    dll: HMODULE,
    query: PDH_HQUERY,
    list: Vec<PDH_HCOUNTER>,
}

type Open = unsafe extern "system" fn(PCWSTR, usize, *mut PDH_HQUERY) -> u32;
type Add = unsafe extern "system" fn(PDH_HQUERY, PCWSTR, usize, *mut PDH_HCOUNTER) -> u32;
type One = unsafe extern "system" fn(PDH_HQUERY) -> u32;
type Read = unsafe extern "system" fn(PDH_HCOUNTER, PDH_FMT, *mut u32, *mut u32, *mut PDH_FMT_COUNTERVALUE_ITEM_W) -> u32;
type Bare = unsafe extern "system" fn(PDH_HCOUNTER, *mut u32, *mut u32, *mut PDH_RAW_COUNTER_ITEM_W) -> u32;
type Calc = unsafe extern "system" fn(PDH_HCOUNTER, PDH_FMT, *const Raw, *const Raw, *mut PDH_FMT_COUNTERVALUE) -> u32;

impl Pdh {
    /// Los nombres, en inglés: sirven en cualquier Windows.
    pub fn new(paths: &[PCWSTR]) -> Self {
        let dll = unsafe { LoadLibraryExW(w!("pdh.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32) }.unwrap_or_default();
        let mut p = Self { dll, query: Default::default(), list: vec![Default::default(); paths.len()] };
        if let (Some(open), Some(add)) = (p.api::<Open>(s!("PdhOpenQueryW")), p.api::<Add>(s!("PdhAddEnglishCounterW"))) && unsafe { open(PCWSTR::null(), 0, &mut p.query) } == 0 {
            for (path, c) in paths.iter().zip(&mut p.list) {
                unsafe { add(p.query, *path, 0, c) };
            }
        }
        p
    }

    fn api<T: Copy>(&self, name: PCSTR) -> Option<T> {
        if self.dll.is_invalid() {
            return None;
        }
        // `T` es siempre un puntero a función, del mismo tamaño.
        unsafe { GetProcAddress(self.dll, name).map(|f| std::mem::transmute_copy(&f)) }
    }

    pub fn collect(&self) -> bool {
        !self.query.is_invalid() && self.api::<One>(s!("PdhCollectQueryData")).is_some_and(|f| unsafe { f(self.query) } == 0)
    }

    /// Cada cosa que mide ese contador, con su nombre: el promedio desde la lectura anterior.
    pub fn read(&self, i: usize) -> Vec<(String, f32)> {
        let Some(read) = self.api::<Read>(s!("PdhGetFormattedCounterArrayW")) else { return vec![] };
        self.array(i, |c, size, n, to: *mut PDH_FMT_COUNTERVALUE_ITEM_W| unsafe { read(c, PLAIN, size, n, to) }, |v| unsafe { (v.szName, v.FmtValue.Anonymous.doubleValue as f32) })
    }

    /// Lo acumulado, para comparar más tarde con `between`.
    pub fn raw(&self, i: usize) -> Vec<(String, Raw)> {
        let Some(bare) = self.api::<Bare>(s!("PdhGetRawCounterArrayW")) else { return vec![] };
        self.array(i, |c, size, n, to: *mut PDH_RAW_COUNTER_ITEM_W| unsafe { bare(c, size, n, to) }, |v| (v.szName, v.RawValue))
    }

    fn array<I, T>(&self, i: usize, get: impl Fn(PDH_HCOUNTER, *mut u32, *mut u32, *mut I) -> u32, take: impl Fn(&I) -> (PWSTR, T)) -> Vec<(String, T)> {
        let c = self.list[i];
        if c.is_invalid() {
            return vec![];
        }
        let (mut size, mut n) = (0, 0);
        get(c, &mut size, &mut n, std::ptr::null_mut());
        let mut raw = vec![0u64; size as usize / 8 + 1];
        if size == 0 || get(c, &mut size, &mut n, raw.as_mut_ptr().cast()) != 0 {
            return vec![];
        }
        let all = unsafe { std::slice::from_raw_parts(raw.as_ptr().cast::<I>(), n as usize) };
        all.iter().filter_map(|v| {
            let (name, v) = take(v);
            Some((unsafe { name.to_string() }.ok()?, v))
        }).collect()
    }

    /// El promedio entre dos lecturas guardadas.
    pub fn between(&self, i: usize, new: &Raw, old: &Raw) -> Option<f32> {
        let mut v = PDH_FMT_COUNTERVALUE::default();
        let r = unsafe { self.api::<Calc>(s!("PdhCalculateCounterFromRawValue"))?(self.list[i], PLAIN, new, old, &mut v) };
        (r == 0).then(|| unsafe { v.Anonymous.doubleValue } as f32)
    }
}

impl Drop for Pdh {
    fn drop(&mut self) {
        if let Some(close) = self.api::<One>(s!("PdhCloseQuery")).filter(|_| !self.query.is_invalid()) {
            unsafe { close(self.query) };
        }
        if !self.dll.is_invalid() {
            let _ = unsafe { FreeLibrary(self.dll) };
        }
    }
}
