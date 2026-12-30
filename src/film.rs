//! Lo que se le hace a un video (recortar, callar, girar) y un cuadro suelto como foto.
//! Lo escribe Windows, siempre en un archivo nuevo: el original no se toca.

use crate::shell;
use std::{fs, path::{Path, PathBuf}, sync::{Arc, Mutex, atomic::{AtomicBool, Ordering::Relaxed}}, thread::JoinHandle, time::Duration};
use windows::{
    Foundation::{Size, TimeSpan},
    Media::{Editing::*, Effects::VideoTransformEffectDefinition, MediaProperties::MediaRotation, Transcoding::TranscodeFailureReason},
    Storage::{CreationCollisionOption, StorageFile, StorageFolder, Streams::DataReader},
    Win32::{Foundation::{E_ABORT, E_FAIL, E_INVALIDARG}, System::Com::{CoInitializeEx, COINIT_MULTITHREADED}},
    core::*,
};
use windows_future::{AsyncOperationProgressHandler, AsyncStatus};

#[derive(Clone, Copy, Default, PartialEq)]
pub struct Edit {
    /// Segundos del original.
    pub from: f64,
    pub to: f64,
    pub mute: bool,
    /// Cuartos de vuelta a la derecha.
    pub turn: usize,
}

/// El menor trozo que se puede dejar.
pub const LEAST: f64 = 0.5;

impl Edit {
    /// Lleva una de las puntas a `t`, sin pasarse de la otra ni del video.
    pub fn pull(&mut self, first: bool, t: f64, all: f64) {
        if first {
            self.from = t.clamp(0.0, (self.to - LEAST).max(0.0));
        } else {
            self.to = t.clamp((self.from + LEAST).min(all), all);
        }
    }

    pub fn same(&self, all: f64) -> bool {
        !self.mute && self.turn == 0 && self.from < 0.01 && self.to > all - 0.01
    }
}

#[derive(Clone)]
pub enum Now {
    /// De 0 a 100.
    Working(f64),
    Done(String),
    Failed,
}

/// Al soltarlo se cancela, y no queda un video a medias.
pub struct Job {
    now: Arc<Mutex<Now>>,
    stop: Arc<AtomicBool>,
    hand: Option<JoinHandle<()>>,
}

impl Drop for Job {
    fn drop(&mut self) {
        self.stop.store(true, Relaxed);
        let _ = self.hand.take().map(|h| h.join());
    }
}

impl Job {
    fn new(work: impl FnOnce(&Mutex<Now>, &AtomicBool) -> Result<String> + Send + 'static) -> Self {
        let (now, stop) = (Arc::new(Mutex::new(Now::Working(0.0))), Arc::new(AtomicBool::new(false)));
        let (n, s) = (now.clone(), stop.clone());
        let hand = std::thread::spawn(move || {
            let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
            let end = work(&n, &s).map_or_else(|e| { let _ = fs::write(shell::dir().join("error-video.txt"), e.to_string()); Now::Failed }, Now::Done);
            *n.lock().unwrap() = end;
        });
        Self { now, stop, hand: Some(hand) }
    }

    pub fn save(path: String, e: Edit) -> Self {
        Self::new(move |now, stop| render(&path, e, now, stop))
    }

    /// El cuadro del segundo `t`, como foto.
    pub fn picture(path: String, t: f64, size: (i32, i32)) -> Self {
        Self::new(move |_, _| still(&path, t, size))
    }

    pub fn now(&self) -> Now {
        self.now.lock().unwrap().clone()
    }
}

fn span(s: f64) -> TimeSpan {
    TimeSpan { Duration: (s * 1e7) as i64 }
}

fn load(path: &str) -> Result<(PathBuf, MediaClip, MediaComposition)> {
    // Windows aquí solo entiende la ruta completa.
    let path = std::path::absolute(path).map_err(|_| Error::from(E_INVALIDARG))?;
    let file = StorageFile::GetFileFromPathAsync(&HSTRING::from(path.as_os_str()))?.join()?;
    let clip = MediaClip::CreateFromFileAsync(&file)?.join()?;
    let film = MediaComposition::new()?;
    film.Clips()?.Append(&clip)?;
    Ok((path, clip, film))
}

fn render(path: &str, e: Edit, now: &Mutex<Now>, stop: &AtomicBool) -> Result<String> {
    let (path, clip, film) = load(path)?;
    let all = clip.OriginalDuration()?.Duration as f64 / 1e7;
    clip.SetTrimTimeFromStart(span(e.from))?;
    clip.SetTrimTimeFromEnd(span((all - e.to).max(0.0)))?;
    // Uno que ya es mudo no tiene qué callar, y pedirlo es un error.
    if e.mute && clip.EmbeddedAudioTracks()?.Size()? > 0 {
        clip.SetVolume(0.0)?;
    }
    let profile = film.CreateDefaultEncodingProfile()?;
    let via = std::env::var("VIA").unwrap_or_default();
    if e.turn > 0 && via == "marca" {
        let id = GUID::from_u128(0xc380465d_2271_428c_9b83_ecea3b4a85c1);
        profile.Video()?.Properties()?.Insert(id, &windows::Foundation::PropertyValue::CreateUInt32(e.turn as u32 * 90)?)?;
    } else if e.turn > 0 {
        let v = profile.Video()?;
        let (w, h) = (v.Width()?, v.Height()?);
        let (w, h) = if e.turn % 2 == 1 && via != "igual" { (h, w) } else { (w, h) };
        v.SetWidth(w)?;
        v.SetHeight(h)?;
        let turn = VideoTransformEffectDefinition::new()?;
        turn.SetRotation(MediaRotation(e.turn as i32))?;
        if via != "sin" { turn.SetOutputSize(Size { Width: w as f32, Height: h as f32 })?; }
        clip.VideoEffectDefinitions()?.Append(&turn)?;
    }
    let dir = StorageFolder::GetFolderFromPathAsync(&HSTRING::from(path.parent().unwrap_or(&path).as_os_str()))?.join()?;
    let name = format!("{} ({}).mp4", path.file_stem().unwrap_or_default().to_string_lossy(), crate::lang::tr("editado", "edited"));
    let out = dir.CreateFileAsync(&HSTRING::from(name), CreationCollisionOption::GenerateUniqueName)?.join()?;
    let to = out.Path()?.to_string();
    let write = || {
        let op = film.RenderToFileWithProfileAsync(&out, MediaTrimmingPreference::Precise, &profile)?;
        let share = Arc::new(Mutex::new(0.0));
        let seen = share.clone();
        op.SetProgress(&AsyncOperationProgressHandler::new(move |_, p| { *seen.lock().unwrap() = *p; Ok(()) }))?;
        while op.Status()? == AsyncStatus::Started {
            if stop.load(Relaxed) {
                op.Cancel()?;
                break;
            }
            *now.lock().unwrap() = Now::Working(*share.lock().unwrap());
            std::thread::sleep(Duration::from_millis(60));
        }
        if stop.load(Relaxed) {
            return Err(E_ABORT.into());
        }
        if op.GetResults()? == TranscodeFailureReason::None { Ok(()) } else { Err(E_FAIL.into()) }
    };
    write().map(|_| to.clone()).inspect_err(|_| {
        // Windows tarda un momento en soltarlo.
        let _ = (0..20).any(|_| fs::remove_file(&to).is_ok() || { std::thread::sleep(Duration::from_millis(100)); false });
    })
}

fn still(path: &str, t: f64, (w, h): (i32, i32)) -> Result<String> {
    let (path, clip, film) = load(path)?;
    // Justo al final ya no hay cuadro.
    let t = t.min(clip.OriginalDuration()?.Duration as f64 / 1e7 - 0.1).max(0.0);
    let img = film.GetThumbnailAsync(span(t), w, h, VideoFramePrecision::NearestFrame)?.join()?;
    let n = img.Size()? as u32;
    let r = DataReader::CreateDataReader(&img.GetInputStreamAt(0)?)?;
    r.LoadAsync(n)?.join()?;
    let mut b = vec![0; n as usize];
    r.ReadBytes(&mut b)?;
    let ext = match &b[..] { [0xff, 0xd8, ..] => "jpg", [0x89, b'P', ..] => "png", _ => "bmp" };
    let to = free(&path, ext);
    fs::write(&to, b).map_err(|_| Error::from(E_FAIL))?;
    Ok(to.to_string_lossy().into_owned())
}

/// Un nombre que nadie usa, al lado del video.
fn free(path: &Path, ext: &str) -> PathBuf {
    let stem = path.file_stem().unwrap_or_default().to_string_lossy();
    (1..).map(|i| path.with_file_name(format!("{stem} ({} {i}).{ext}", crate::lang::tr("cuadro", "frame")))).find(|p| !p.exists()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `VIDEO=archivo cargo test every_edit -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn every_edit() {
        let v = std::env::var("VIDEO").unwrap();
        let all = Edit { to: 5.0, ..Default::default() };
        let part = Edit { from: 1.3, to: 2.6, ..all };
        for (n, via, e) in [("igual", "", all), ("corte", "", part), ("mudo", "", Edit { mute: true, ..all }), ("180", "", Edit { turn: 2, ..all }), ("90", "", Edit { turn: 1, ..all }), ("90 sin", "sin", Edit { turn: 1, ..all }), ("90 igual", "igual", Edit { turn: 1, ..all }), ("90 marca", "marca", Edit { turn: 1, ..all }), ("todo marca", "marca", Edit { turn: 3, mute: true, ..part })] {
            unsafe { std::env::set_var("VIA", via) };
            let j = Job::save(v.clone(), e);
            let end = loop { match j.now() { Now::Working(_) => std::thread::sleep(Duration::from_millis(50)), x => break x } };
            match end { Now::Done(p) => { let q = Path::new(&v).with_file_name(format!("m {n}.mp4")); fs::rename(p, &q).unwrap(); println!("MATRIZ {n}: bien") } _ => println!("MATRIZ {n}: {}", fs::read_to_string(shell::dir().join("error-video.txt")).unwrap_or_default()) }
        }
    }

    #[test]
    fn ends_never_cross() {
        let mut e = Edit { to: 10.0, ..Default::default() };
        assert!(e.same(10.0));
        e.pull(true, 12.0, 10.0);
        assert_eq!(e.from, 9.5);
        e.pull(false, 3.0, 10.0);
        assert_eq!((e.from, e.to), (9.5, 10.0));
        e.pull(true, -4.0, 10.0);
        e.pull(false, 3.0, 10.0);
        assert_eq!((e.from, e.to), (0.0, 3.0));
        // Uno más corto que el mínimo no se rompe.
        let mut e = Edit { to: 0.3, ..Default::default() };
        e.pull(false, 0.1, 0.3);
        e.pull(true, 0.2, 0.3);
        assert_eq!((e.from, e.to), (0.0, 0.3));
    }
}
