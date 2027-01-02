//! Lo que está sonando, según Windows (el mismo dato que usan las teclas
//! multimedia): Spotify, navegadores, reproductores… Un hilo duerme hasta que
//! Windows avisa de un cambio, lo lee y lo deja en `state`.

use crate::{draw::{Img, Shot, palette}, shell};
use std::{sync::{Arc, Mutex, mpsc::{Receiver, Sender, channel}}, thread, time::{Duration, Instant}};
use windows::{
    Data::Pdf::{PdfDocument, PdfPageRenderOptions},
    Foundation::TypedEventHandler,
    Graphics::Imaging::*,
    Media::Control::{GlobalSystemMediaTransportControlsSession as Session, GlobalSystemMediaTransportControlsSessionManager as Manager, GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status},
    Storage::Streams::{IRandomAccessStream, IRandomAccessStreamReference, RandomAccessStreamReference, InMemoryRandomAccessStream},
    Win32::{Foundation::*, System::{Com::*, WinRT::{BSOS_DEFAULT, CreateRandomAccessStreamOnFile, CreateRandomAccessStreamOverStream}}, UI::{Shell::SHCreateMemStream, WindowsAndMessaging::PostMessageW}},
    core::*,
};

#[derive(Clone, Copy, PartialEq)]
pub enum Cmd {
    Refresh,
    Toggle,
    Next,
    Previous,
    /// Ir a este punto, de 0 a 1.
    Seek(f32),
    Quit,
}

pub struct Art {
    pub big: Img,
    pub small: Img,
    /// Sus colores, para el fondo y los detalles.
    pub blur: Img,
    pub tint: u32,
}

pub struct Song {
    pub title: String,
    pub artist: String,
    pub playing: bool,
    pub art: Option<Art>,
    /// Segundos. `length` = 0 si la app no lo dice (una radio, un directo).
    pub length: f32,
    position: f32,
    at: Instant,
}

impl Song {
    #[cfg(test)]
    pub fn fake(title: &str, length: f32, at: f32, playing: bool) -> Self {
        Self { title: title.into(), artist: "Nadie".into(), playing, art: None, length, position: at, at: Instant::now() }
    }

    pub fn position(&self) -> f32 {
        let run = if self.playing { self.at.elapsed().as_secs_f32() } else { 0.0 };
        (self.position + run).clamp(0.0, self.length)
    }
}

pub struct Media {
    tx: Sender<Cmd>,
    state: Arc<Mutex<Option<Arc<Song>>>>,
}

impl Media {
    /// `n`: tamaño de la carátula. Con cada cambio envía `msg` a `hwnd`.
    pub fn new(hwnd: HWND, msg: u32, n: u32) -> Self {
        let (tx, rx) = channel();
        let state = Arc::new(Mutex::new(None));
        let (out, send, hwnd) = (state.clone(), tx.clone(), hwnd.0 as isize);
        thread::spawn(move || {
            let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
            let publish = |song: Option<Song>| {
                if let Ok(mut s) = out.lock() {
                    *s = song.map(Arc::new);
                }
                let _ = unsafe { PostMessageW(Some(HWND(hwnd as *mut _)), msg, WPARAM(0), LPARAM(0)) };
            };
            // Si Windows no lo ofrece, simplemente no hay música que mostrar.
            let _ = listen(&send, &rx, n, publish);
        });
        Self { tx, state }
    }

    pub fn song(&self) -> Option<Arc<Song>> {
        self.state.lock().ok()?.clone()
    }

    pub fn send(&self, cmd: Cmd) {
        let _ = self.tx.send(cmd);
    }
}

impl Drop for Media {
    fn drop(&mut self) {
        self.send(Cmd::Quit);
    }
}

fn listen(tx: &Sender<Cmd>, rx: &Receiver<Cmd>, n: u32, publish: impl Fn(Option<Song>)) -> Result<()> {
    fn ping<A: RuntimeType + 'static, B: RuntimeType + 'static>(tx: &Sender<Cmd>) -> TypedEventHandler<A, B> {
        let tx = tx.clone();
        TypedEventHandler::new(move |_, _| {
            let _ = tx.send(Cmd::Refresh);
            Ok(())
        })
    }
    let manager = Manager::RequestAsync()?.join()?;
    manager.SessionsChanged(&ping(tx))?;
    manager.CurrentSessionChanged(&ping(tx))?;
    // Sesiones a las que ya se está atento, con sus avisos.
    let mut known: Vec<(Session, [i64; 3])> = vec![];
    let mut cmd = Cmd::Refresh;
    loop {
        let live: Vec<Session> = manager.GetSessions().map(|v| v.into_iter().collect()).unwrap_or_default();
        known.retain(|(s, t)| {
            let keep = live.contains(s);
            if !keep {
                let _ = s.RemoveMediaPropertiesChanged(t[0]);
                let _ = s.RemovePlaybackInfoChanged(t[1]);
                let _ = s.RemoveTimelinePropertiesChanged(t[2]);
            }
            keep
        });
        for s in &live {
            if !known.iter().any(|k| k.0 == *s) {
                // Si la app se cerró justo ahora, estos fallan: ya habrá otro aviso.
                let on = |r: Result<i64>| r.unwrap_or_default();
                let tokens = [on(s.MediaPropertiesChanged(&ping(tx))), on(s.PlaybackInfoChanged(&ping(tx))), on(s.TimelinePropertiesChanged(&ping(tx)))];
                known.push((s.clone(), tokens));
            }
        }
        let playing = |s: &Session| s.GetPlaybackInfo().and_then(|i| i.PlaybackStatus()).is_ok_and(|s| s == Status::Playing);
        // Manda lo que suena; si nada suena, lo último que eligió Windows.
        let session = live.iter().find(|s| playing(s)).cloned().or_else(|| manager.GetCurrentSession().ok());
        if let Some(s) = &session {
            let _ = match cmd {
                Cmd::Toggle => s.TryTogglePlayPauseAsync().map(drop),
                Cmd::Next => s.TrySkipNextAsync().map(drop),
                Cmd::Previous => s.TrySkipPreviousAsync().map(drop),
                Cmd::Seek(k) => s.GetTimelineProperties().and_then(|t| s.TryChangePlaybackPositionAsync((t.EndTime()?.Duration as f32 * k) as i64)).map(drop),
                _ => Ok(()),
            };
        }
        publish(session.and_then(|s| read(&s, playing(&s), n).ok()));
        cmd = match rx.recv() {
            Ok(Cmd::Quit) | Err(_) => return Ok(()),
            Ok(c) => c,
        };
        // Al cambiar de canción llegan varios avisos juntos: basta con leer una vez.
        if cmd == Cmd::Refresh {
            thread::sleep(Duration::from_millis(60));
            while let Ok(c) = rx.try_recv() {
                match c {
                    Cmd::Quit => return Ok(()),
                    Cmd::Refresh => {}
                    c => {
                        cmd = c;
                        break;
                    }
                }
            }
        }
    }
}

fn read(s: &Session, playing: bool, n: u32) -> Result<Song> {
    let p = s.TryGetMediaPropertiesAsync()?.join()?;
    let secs = |t: Result<windows::Foundation::TimeSpan>| t.map_or(0.0, |t| t.Duration as f64 / 1e7);
    let (mut length, mut position) = (0.0, 0.0);
    if let Ok(t) = s.GetTimelineProperties() {
        length = secs(t.EndTime());
        position = secs(t.Position());
        // La posición es de cuando la app la informó, que pudo ser hace rato.
        let since = t.LastUpdatedTime().map_or(0.0, |u| (shell::now() - u.UniversalTime) as f64 / 1e7);
        if playing && (0.0..86400.0).contains(&since) {
            position += since;
        }
    }
    let title = p.Title()?.to_string();
    Ok(Song {
        title: if title.is_empty() { crate::lang::tr("Sin título", "Untitled").into() } else { title },
        artist: p.Artist().unwrap_or_default().to_string(),
        playing,
        art: p.Thumbnail().and_then(|t| art(&t, n)).ok(),
        length: length as f32,
        position: position as f32,
        at: Instant::now(),
    })
}

/// Una imagen del disco, derecha y reducida hasta caber en `max`, o hasta
/// cubrirlo si `cover`.
pub fn picture(path: &str, max: (u32, u32), cover: bool) -> Result<Shot> {
    // En un hilo aparte: en uno con ventanas, Windows 10 se queda esperando para siempre.
    let read = || {
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        let file: IRandomAccessStream = unsafe { CreateRandomAccessStreamOnFile(&HSTRING::from(path), 0) }?;
        decode(&file, max, cover)
    };
    std::thread::scope(|s| s.spawn(read).join()).unwrap_or(Err(E_FAIL.into()))
}

/// Su tamaño real, ya derecha.
pub fn size(path: &str) -> Option<(i32, i32)> {
    let file: IRandomAccessStream = unsafe { CreateRandomAccessStreamOnFile(&HSTRING::from(path), 0) }.ok()?;
    let d = BitmapDecoder::CreateAsync(&file).ok()?.join().ok()?;
    Some((d.OrientedPixelWidth().ok()? as i32, d.OrientedPixelHeight().ok()? as i32))
}

/// Una página de un PDF, y cuántas tiene.
pub fn page(path: &str, i: u32, max: (u32, u32)) -> Result<(Shot, u32)> {
    let file: IRandomAccessStream = unsafe { CreateRandomAccessStreamOnFile(&HSTRING::from(path), 0) }?;
    let doc = PdfDocument::LoadFromStreamAsync(&file)?.join()?;
    let all = doc.PageCount()?;
    let page = doc.GetPage(i.min(all.saturating_sub(1)))?;
    let size = page.Size()?;
    let k = (max.0 as f32 / size.Width).min(max.1 as f32 / size.Height);
    let how = PdfPageRenderOptions::new()?;
    how.SetDestinationWidth((size.Width * k) as u32)?;
    how.SetDestinationHeight((size.Height * k) as u32)?;
    let out = InMemoryRandomAccessStream::new()?;
    page.RenderWithOptionsToStreamAsync(&out, &how)?.join()?;
    Ok((decode(&out.cast()?, max, false)?, all))
}

/// Una foto que da Windows, reducida hasta caber en `max`, y lo que mide de verdad.
pub fn thumb(from: &RandomAccessStreamReference, max: (u32, u32)) -> Result<(Shot, (i32, i32))> {
    small(max, || from.OpenReadAsync()?.join()?.cast())
}

/// Lo mismo, de una foto como va en el portapapeles.
pub fn dib(b: &[u8], max: (u32, u32)) -> Result<(Shot, (i32, i32))> {
    let whole = bmp(b).ok_or(E_INVALIDARG)?;
    small(max, || unsafe { CreateRandomAccessStreamOverStream(&SHCreateMemStream(Some(&whole)).ok_or(E_OUTOFMEMORY)?, BSOS_DEFAULT) })
}

fn small(max: (u32, u32), open: impl FnOnce() -> Result<IRandomAccessStream> + Send) -> Result<(Shot, (i32, i32))> {
    // En un hilo aparte, por lo mismo que `picture`.
    let read = || {
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        let from = open()?;
        let d = BitmapDecoder::CreateAsync(&from)?.join()?;
        let size = (d.OrientedPixelWidth()? as i32, d.OrientedPixelHeight()? as i32);
        Ok((decode(&from, max, false)?, size))
    };
    std::thread::scope(|s| s.spawn(read).join()).unwrap_or(Err(E_FAIL.into()))
}

/// Le pone delante lo que la hace un archivo BMP: el portapapeles la da sin eso.
fn bmp(dib: &[u8]) -> Option<Vec<u8>> {
    let long = |at: usize| Some(u32::from_le_bytes(dib.get(at..at + 4)?.try_into().ok()?));
    let (head, bits, kind, colors) = (long(0)?, long(12)? >> 16, long(16)?, long(32)?);
    // Detrás del encabezado más viejo van las máscaras de color, si las usa; en los otros ya van dentro.
    let masks = match (head, kind) { (40, 3) => 12, (40, 6) => 16, _ => 0 };
    let palette = if bits <= 8 && colors == 0 { 1 << bits } else { colors.min(256) };
    let from = 14 + head.checked_add(masks + palette * 4)?;
    if head < 40 || from as usize - 14 >= dib.len() {
        return None;
    }
    let mut out = Vec::with_capacity(dib.len() + 14);
    out.extend(b"BM");
    out.extend((dib.len() as u32 + 14).to_le_bytes());
    out.extend([0; 4]);
    out.extend(from.to_le_bytes());
    out.extend(dib);
    Some(out)
}

fn decode(from: &IRandomAccessStream, max: (u32, u32), cover: bool) -> Result<Shot> {
    let d = BitmapDecoder::CreateAsync(from)?.join()?;
    let (w, h) = (d.PixelWidth()?.max(1), d.PixelHeight()?.max(1));
    // Las fotos del celular pueden venir acostadas.
    let turned = d.OrientedPixelWidth()? != w;
    let (mw, mh) = if turned { (max.1, max.0) } else { max };
    let (a, b) = (mw as f64 / w as f64, mh as f64 / h as f64);
    let k = if cover { a.max(b) } else { a.min(b) }.min(1.0);
    let (sw, sh) = (((w as f64 * k) as u32).max(1), ((h as f64 * k) as u32).max(1));
    let t = BitmapTransform::new()?;
    t.SetScaledWidth(sw)?;
    t.SetScaledHeight(sh)?;
    t.SetInterpolationMode(BitmapInterpolationMode::Fant)?;
    let px = d
        .GetPixelDataTransformedAsync(BitmapPixelFormat::Bgra8, BitmapAlphaMode::Premultiplied, &t, ExifOrientationMode::RespectExifOrientation, ColorManagementMode::ColorManageToSRgb)?
        .join()?
        .DetachPixelData()?;
    let px: Vec<u32> = px.as_chunks::<4>().0.iter().map(|b| u32::from_le_bytes(*b)).collect();
    let (w, h) = if turned { (sh as i32, sw as i32) } else { (sw as i32, sh as i32) };
    if px.len() != (w * h) as usize {
        return Err(E_FAIL.into());
    }
    Ok(Shot { w, h, px })
}

/// Carátula recortada en cuadrado, con las esquinas redondeadas.
fn art(source: &IRandomAccessStreamReference, n: u32) -> Result<Art> {
    let d = BitmapDecoder::CreateAsync(&source.OpenReadAsync()?.join()?)?.join()?;
    let (w, h) = (d.PixelWidth()?.max(1), d.PixelHeight()?.max(1));
    let k = n as f64 / w.min(h) as f64;
    let (sw, sh) = (((w as f64 * k).round() as u32).max(n), ((h as f64 * k).round() as u32).max(n));
    let t = BitmapTransform::new()?;
    t.SetScaledWidth(sw)?;
    t.SetScaledHeight(sh)?;
    t.SetInterpolationMode(BitmapInterpolationMode::Fant)?;
    t.SetBounds(BitmapBounds { X: (sw - n) / 2, Y: (sh - n) / 2, Width: n, Height: n })?;
    let px = d
        .GetPixelDataTransformedAsync(BitmapPixelFormat::Bgra8, BitmapAlphaMode::Premultiplied, &t, ExifOrientationMode::IgnoreExifOrientation, ColorManagementMode::DoNotColorManage)?
        .join()?
        .DetachPixelData()?;
    let px: Vec<u32> = px.as_chunks::<4>().0.iter().map(|b| u32::from_le_bytes(*b)).collect();
    if px.len() != (n * n) as usize {
        return Err(E_FAIL.into());
    }
    let (blur, tint) = palette(&px, n as usize);
    let mut big = Shot { w: n as i32, h: n as i32, px };
    let mut small = big.half().half();
    big.round(n as f32 * 0.16);
    small.round(small.w as f32 * 0.22);
    Ok(Art { big: Img { n: big.w, px: big.px }, small: Img { n: small.w, px: small.px }, blur, tint })
}
