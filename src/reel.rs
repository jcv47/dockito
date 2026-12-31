//! Lo que sale de una captura: la foto en PNG, el video en MP4 y el GIF, y la grabación en sí.
//! Todo lo comprimen los códecs de Windows. Vive en el proceso de la captura, salvo la pantalla en el celular.

use crate::{find::known_folder, lang::tr, shell};
use std::{collections::VecDeque, fs, path::{Path, PathBuf}, sync::atomic::{AtomicBool, Ordering::Relaxed}, time::{Duration, Instant}};
use windows::{
    Win32::{
        Foundation::{E_FAIL, GENERIC_WRITE, GlobalFree, HANDLE, HWND, RECT},
        Graphics::{Gdi::*, Imaging::*},
        Media::{Audio::*, MediaFoundation::*},
        System::{Com::{CLSCTX_ALL, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, STREAM_SEEK_END, STREAM_SEEK_SET, StructuredStorage::{InitPropVariantFromBuffer, PROPBAG2, PROPVARIANT}}, DataExchange::*, Memory::*, SystemInformation::GetLocalTime, Variant::VARIANT},
        UI::{Shell::{FOLDERID_Screenshots, FOLDERID_Videos, SHCreateMemStream}, WindowsAndMessaging::*},
    },
    core::*,
};

const HZ: usize = 48000;
/// Un GIF más grande o más largo pesaría demasiado para enviarlo.
const GIF_WIDE: i32 = 960;
pub const GIF_LONG: f64 = 60.0;
/// Lo más que entiende el compresor de video de Windows.
const FILM_MOST: (i32, i32) = (4096, 2304);

fn made() -> Result<IWICImagingFactory> {
    unsafe { CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER) }
}

fn picture(f: &IWICImagingFactory, px: &[u32], w: i32, h: i32) -> Result<IWICBitmap> {
    let bytes = unsafe { std::slice::from_raw_parts(px.as_ptr().cast::<u8>(), px.len() * 4) };
    unsafe { f.CreateBitmapFromMemory(w as u32, h as u32, &GUID_WICPixelFormat32bppBGR, w as u32 * 4, bytes) }
}

pub fn png(to: &Path, px: &[u32], w: i32, h: i32) -> Result<()> {
    unsafe {
        let f = made()?;
        let out = f.CreateStream()?;
        out.InitializeFromFilename(&HSTRING::from(to), GENERIC_WRITE.0)?;
        let e = f.CreateEncoder(&GUID_ContainerFormatPng, std::ptr::null())?;
        e.Initialize(&out, WICBitmapEncoderNoCache)?;
        let mut frame = None;
        e.CreateNewFrame(&mut frame, std::ptr::null_mut())?;
        let frame = frame.ok_or(E_FAIL)?;
        frame.Initialize(None)?;
        frame.SetSize(w as u32, h as u32)?;
        // Sin transparencia: así pesa menos y ninguna app la pinta negra.
        let mut kind = GUID_WICPixelFormat24bppBGR;
        frame.SetPixelFormat(&mut kind)?;
        frame.WriteSource(&WICConvertBitmapSource(&kind, &picture(&f, px, w, h)?)?, std::ptr::null())?;
        frame.Commit()?;
        e.Commit()
    }
}

/// En JPEG, para mandarla al celular.
pub fn jpeg(px: &[u32], w: i32, h: i32) -> Result<Vec<u8>> {
    unsafe {
        let f = made()?;
        let out = SHCreateMemStream(None).ok_or(E_FAIL)?;
        let e = f.CreateEncoder(&GUID_ContainerFormatJpeg, std::ptr::null())?;
        e.Initialize(&out, WICBitmapEncoderNoCache)?;
        let (mut frame, mut set) = (None, None);
        e.CreateNewFrame(&mut frame, &mut set)?;
        let (frame, set) = (frame.ok_or(E_FAIL)?, set.ok_or(E_FAIL)?);
        // Con menos, las letras se ven sucias.
        let name = PROPBAG2 { pstrName: PWSTR(w!("ImageQuality").as_ptr().cast_mut()), ..Default::default() };
        set.Write(1, &name, &VARIANT::from(0.72f32))?;
        frame.Initialize(&set)?;
        frame.SetSize(w as u32, h as u32)?;
        let mut kind = GUID_WICPixelFormat24bppBGR;
        frame.SetPixelFormat(&mut kind)?;
        frame.WriteSource(&WICConvertBitmapSource(&kind, &picture(&f, px, w, h)?)?, std::ptr::null())?;
        frame.Commit()?;
        e.Commit()?;
        let mut size = 0;
        out.Seek(0, STREAM_SEEK_END, Some(&mut size))?;
        out.Seek(0, STREAM_SEEK_SET, None)?;
        let mut b = vec![0; size as usize];
        out.Read(b.as_mut_ptr().cast(), size as u32, None).ok()?;
        Ok(b)
    }
}

/// La deja lista para pegar: como imagen de siempre y como PNG, que es lo que piden los navegadores.
pub fn copy(owner: HWND, px: &[u32], w: i32, h: i32) -> bool {
    let tmp = std::env::temp_dir().join(format!("dockito-{}.png", std::process::id()));
    let png = png(&tmp, px, w, h).ok().and_then(|_| fs::read(&tmp).ok());
    let _ = fs::remove_file(&tmp);
    // El BMP sin sus primeros 14 bytes, que solo son del archivo.
    let dib = crate::draw::Photo::new(px, w, h, (0.0, 0.0), 1).bmp();
    unsafe {
        if !(0..10).any(|i| { if i > 0 { std::thread::sleep(Duration::from_millis(20)); } OpenClipboard(Some(owner)).is_ok() }) {
            return false;
        }
        let _ = EmptyClipboard();
        let put = |kind: u32, b: &[u8]| -> bool {
            let Ok(g) = GlobalAlloc(GMEM_MOVEABLE, b.len()) else { return false };
            let p = GlobalLock(g).cast::<u8>();
            if !p.is_null() {
                std::ptr::copy_nonoverlapping(b.as_ptr(), p, b.len());
                let _ = GlobalUnlock(g);
                if SetClipboardData(kind, Some(HANDLE(g.0))).is_ok() {
                    return true; // Desde aquí la memoria es de Windows.
                }
            }
            let _ = GlobalFree(Some(g));
            false
        };
        let done = png.is_some_and(|b| put(RegisterClipboardFormatW(w!("PNG")), &b)) | put(8, &dib[14..]);
        let _ = CloseClipboard();
        done
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Photo,
    Film,
    Gif,
}

/// Dónde se guarda, con la fecha y la hora por nombre.
pub fn place(kind: Kind) -> PathBuf {
    let (id, ext) = match kind { Kind::Photo => (&FOLDERID_Screenshots, "png"), Kind::Gif => (&FOLDERID_Screenshots, "gif"), Kind::Film => (&FOLDERID_Videos, "mp4") };
    let mut dir = known_folder(id).or_else(|| known_folder(&windows::Win32::UI::Shell::FOLDERID_Pictures).map(|p| p.join("Screenshots"))).unwrap_or_else(|| shell::dir().to_path_buf());
    if kind == Kind::Film {
        dir = dir.join(tr("Grabaciones de pantalla", "Screen Recordings"));
    }
    let _ = fs::create_dir_all(&dir);
    let t = unsafe { GetLocalTime() };
    let name = if kind == Kind::Photo { tr("Captura", "Screenshot") } else { tr("Grabación", "Recording") };
    let stem = format!("{name} {}-{:02}-{:02} {:02}.{:02}.{:02}", t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond);
    (1..).map(|i| dir.join(if i == 1 { format!("{stem}.{ext}") } else { format!("{stem} ({i}).{ext}") })).find(|p| !p.exists()).unwrap_or_default()
}

/// El tamaño con que se guarda una zona: par, y dentro de lo que se puede.
pub fn fit(w: i32, h: i32, most: (i32, i32)) -> (i32, i32) {
    let k = (most.0 as f32 / w as f32).min(most.1 as f32 / h as f32).min(1.0);
    let even = |v: i32| ((v as f32 * k) as i32 / 2 * 2).max(2);
    (even(w), even(h))
}

struct Film {
    out: IMFSinkWriter,
    video: u32,
    audio: Option<u32>,
}

impl Film {
    fn new(to: &Path, (w, h): (i32, i32), sound: bool) -> Result<Self> {
        unsafe {
            MFStartup(MF_VERSION, MFSTARTUP_LITE)?;
            let pair = |a: u32, b: u32| (a as u64) << 32 | b as u64;
            let mut how = None;
            MFCreateAttributes(&mut how, 1)?;
            let how = how.ok_or(E_FAIL)?;
            // Si la tarjeta gráfica sabe comprimir, que lo haga ella.
            how.SetUINT32(&MF_READWRITE_ENABLE_HARDWARE_TRANSFORMS, 1)?;
            // Sin guardar cuadros para mirar adelante: cada uno son 8 MB en Full HD.
            how.SetUINT32(&MF_LOW_LATENCY, 1)?;
            let out = MFCreateSinkWriterFromURL(&HSTRING::from(to), None, &how)?;
            let kind = |sub: &GUID| -> Result<IMFMediaType> {
                let t = MFCreateMediaType()?;
                t.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
                t.SetGUID(&MF_MT_SUBTYPE, sub)?;
                t.SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32)?;
                t.SetUINT64(&MF_MT_FRAME_SIZE, pair(w as u32, h as u32))?;
                t.SetUINT64(&MF_MT_FRAME_RATE, pair(30, 1))?;
                t.SetUINT64(&MF_MT_PIXEL_ASPECT_RATIO, pair(1, 1))?;
                Ok(t)
            };
            let t = kind(&MFVideoFormat_H264)?;
            // Letras nítidas: 8 Mb/s en Full HD, y en proporción lo demás.
            t.SetUINT32(&MF_MT_AVG_BITRATE, (w as u32 * h as u32 * 4).clamp(1_500_000, 30_000_000))?;
            let video = out.AddStream(&t)?;
            let t = kind(&MFVideoFormat_RGB32)?;
            // De arriba hacia abajo.
            t.SetUINT32(&MF_MT_DEFAULT_STRIDE, w as u32 * 4)?;
            out.SetInputMediaType(video, &t, None)?;
            let audio = if sound {
                let kind = |sub: &GUID, rate: u32, block: u32| -> Result<IMFMediaType> {
                    let t = MFCreateMediaType()?;
                    t.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Audio)?;
                    t.SetGUID(&MF_MT_SUBTYPE, sub)?;
                    t.SetUINT32(&MF_MT_AUDIO_BITS_PER_SAMPLE, 16)?;
                    t.SetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND, HZ as u32)?;
                    t.SetUINT32(&MF_MT_AUDIO_NUM_CHANNELS, 2)?;
                    t.SetUINT32(&MF_MT_AUDIO_AVG_BYTES_PER_SECOND, rate)?;
                    t.SetUINT32(&MF_MT_AUDIO_BLOCK_ALIGNMENT, block)?;
                    Ok(t)
                };
                let i = out.AddStream(&kind(&MFAudioFormat_AAC, 20_000, 1)?)?;
                out.SetInputMediaType(i, &kind(&MFAudioFormat_PCM, HZ as u32 * 4, 4)?, None)?;
                Some(i)
            } else { None };
            out.BeginWriting()?;
            Ok(Self { out, video, audio })
        }
    }

    fn put(&self, stream: u32, b: &[u8], at: f64, long: f64) -> Result<()> {
        unsafe {
            let buf = MFCreateMemoryBuffer(b.len() as u32)?;
            let mut p = std::ptr::null_mut();
            buf.Lock(&mut p, None, None)?;
            std::ptr::copy_nonoverlapping(b.as_ptr(), p, b.len());
            buf.Unlock()?;
            buf.SetCurrentLength(b.len() as u32)?;
            let s = MFCreateSample()?;
            s.AddBuffer(&buf)?;
            s.SetSampleTime((at * 1e7) as i64)?;
            s.SetSampleDuration((long * 1e7) as i64)?;
            self.out.WriteSample(stream, &s)
        }
    }

    fn frame(&self, px: &[u32], at: f64) -> Result<()> {
        self.put(self.video, unsafe { std::slice::from_raw_parts(px.as_ptr().cast(), px.len() * 4) }, at, 1.0 / 30.0)
    }

    fn finish(self) -> Result<()> {
        unsafe { self.out.Finalize() }
    }
}

struct Gif {
    f: IWICImagingFactory,
    e: IWICBitmapEncoder,
    size: (i32, i32),
    last: Vec<u32>,
    /// Lo que cambió, desde cuándo se ve, y dónde va: se escribe al saber cuánto duró.
    next: Option<(Vec<u32>, [i32; 4], f64)>,
}

/// El menor recuadro (x, y, ancho, alto) con todo lo que cambió.
fn changed(a: &[u32], b: &[u32], w: i32) -> Option<[i32; 4]> {
    let w = w as usize;
    let rows: Vec<usize> = a.chunks(w).zip(b.chunks(w)).enumerate().filter(|(_, (a, b))| a != b).map(|(y, _)| y).collect();
    let (y0, y1) = (*rows.first()?, *rows.last()?);
    let differ = |x: &usize| rows.iter().any(|y| a[y * w + x] != b[y * w + x]);
    let (x0, x1) = ((0..w).find(differ)?, (0..w).rev().find(differ)?);
    Some([x0, y0, x1 - x0 + 1, y1 - y0 + 1].map(|v| v as i32))
}

impl Gif {
    fn new(to: &Path, size: (i32, i32)) -> Result<Self> {
        unsafe {
            let f = made()?;
            let out = f.CreateStream()?;
            out.InitializeFromFilename(&HSTRING::from(to), GENERIC_WRITE.0)?;
            let e = f.CreateEncoder(&GUID_ContainerFormatGif, std::ptr::null())?;
            e.Initialize(&out, WICBitmapEncoderNoCache)?;
            // Que se repita siempre.
            let m = e.GetMetadataQueryWriter()?;
            m.SetMetadataByName(w!("/appext/application"), &InitPropVariantFromBuffer(b"NETSCAPE2.0".as_ptr().cast(), 11)?)?;
            m.SetMetadataByName(w!("/appext/data"), &InitPropVariantFromBuffer([3u8, 1, 0, 0, 0].as_ptr().cast(), 5)?)?;
            Ok(Self { f, e, size, last: vec![], next: None })
        }
    }

    fn frame(&mut self, px: &[u32], at: f64) -> Result<()> {
        let (w, h) = self.size;
        let r = if self.last.is_empty() { Some([0, 0, w, h]) } else { changed(&self.last, px, w) };
        // Si nada cambió, el cuadro anterior dura más y no pesa.
        let Some(r) = r else { return Ok(()) };
        self.flush(at)?;
        let part = (r[1]..r[1] + r[3]).flat_map(|y| &px[(y * w + r[0]) as usize..(y * w + r[0] + r[2]) as usize]).copied().collect();
        self.next = Some((part, r, at));
        self.last.clear();
        self.last.extend_from_slice(px);
        Ok(())
    }

    fn flush(&mut self, now: f64) -> Result<()> {
        let Some((px, [x, y, w, h], from)) = self.next.take() else { return Ok(()) };
        unsafe {
            let img = picture(&self.f, &px, w, h)?;
            let colors = self.f.CreatePalette()?;
            colors.InitializeFromBitmap(&img, 256, false)?;
            let few = self.f.CreateFormatConverter()?;
            few.Initialize(&img, &GUID_WICPixelFormat8bppIndexed, WICBitmapDitherTypeErrorDiffusion, &colors, 0.0, WICBitmapPaletteTypeCustom)?;
            let mut frame = None;
            self.e.CreateNewFrame(&mut frame, std::ptr::null_mut())?;
            let frame = frame.ok_or(E_FAIL)?;
            frame.Initialize(None)?;
            frame.SetSize(w as u32, h as u32)?;
            let mut kind = GUID_WICPixelFormat8bppIndexed;
            frame.SetPixelFormat(&mut kind)?;
            frame.SetPalette(&colors)?;
            let m = frame.GetMetadataQueryWriter()?;
            // En centésimas, medidas desde el principio para que no se acumule el redondeo.
            let long = (now * 100.0).round() - (from * 100.0).round();
            m.SetMetadataByName(w!("/grctlext/Delay"), &PROPVARIANT::from(long.clamp(2.0, 60000.0) as u16))?;
            m.SetMetadataByName(w!("/grctlext/Disposal"), &PROPVARIANT::from(1u8))?;
            m.SetMetadataByName(w!("/imgdesc/Left"), &PROPVARIANT::from(x as u16))?;
            m.SetMetadataByName(w!("/imgdesc/Top"), &PROPVARIANT::from(y as u16))?;
            frame.WriteSource(&few, std::ptr::null())?;
            frame.Commit()
        }
    }

    fn finish(mut self, now: f64) -> Result<()> {
        self.flush(now)?;
        unsafe { self.e.Commit() }
    }
}

/// Lo que suena en el PC, o el micrófono.
struct Ear {
    client: IAudioClient,
    take: IAudioCaptureClient,
    heard: VecDeque<[i16; 2]>,
}

impl Drop for Ear {
    fn drop(&mut self) {
        let _ = unsafe { self.client.Stop() };
    }
}

impl Ear {
    fn new(mic: bool) -> Result<Self> {
        unsafe {
            let all: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
            let from = all.GetDefaultAudioEndpoint(if mic { eCapture } else { eRender }, eConsole)?;
            let client: IAudioClient = from.Activate(CLSCTX_ALL, None)?;
            let how = WAVEFORMATEX { wFormatTag: 1, nChannels: 2, nSamplesPerSec: HZ as u32, nAvgBytesPerSec: HZ as u32 * 4, nBlockAlign: 4, wBitsPerSample: 16, cbSize: 0 };
            let flags = AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY | if mic { 0 } else { AUDCLNT_STREAMFLAGS_LOOPBACK };
            client.Initialize(AUDCLNT_SHAREMODE_SHARED, flags, 5_000_000, 0, &how, None)?;
            let take = client.GetService()?;
            client.Start()?;
            Ok(Self { client, take, heard: VecDeque::new() })
        }
    }

    /// Recoge lo que haya. Si el aparato se desconectó, lo que sigue es silencio.
    fn listen(&mut self) {
        unsafe {
            while self.take.GetNextPacketSize().unwrap_or(0) > 0 {
                let (mut p, mut n, mut flags) = (std::ptr::null_mut(), 0, 0);
                if self.take.GetBuffer(&mut p, &mut n, &mut flags, None, None).is_err() {
                    break;
                }
                if flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0 || p.is_null() {
                    self.heard.extend(std::iter::repeat_n([0; 2], n as usize));
                } else {
                    self.heard.extend(std::slice::from_raw_parts(p.cast::<[i16; 2]>(), n as usize));
                }
                let _ = self.take.ReleaseBuffer(n);
            }
        }
    }
}

/// `n` momentos de sonido con todo sumado; donde falte, silencio. Lo que se atrase más de un
/// cuarto de segundo se salta, para que no se separe de la imagen.
fn mix<'a>(from: impl Iterator<Item = &'a mut VecDeque<[i16; 2]>>, n: usize) -> Vec<u8> {
    let mut sum = vec![[0i32; 2]; n];
    for q in from {
        let late = q.len().saturating_sub(n + HZ / 4);
        q.drain(..late);
        let some = n.min(q.len());
        for (to, s) in sum.iter_mut().zip(q.drain(..some)) {
            *to = [to[0] + s[0] as i32, to[1] + s[1] as i32];
        }
    }
    sum.iter().flatten().flat_map(|v| (*v).clamp(-32768, 32767).to_le_bytes()[..2].to_vec()).collect()
}

/// El puntero, donde esté.
pub fn pointer(dc: HDC, r: RECT, k: f32) {
    unsafe {
        let mut c = CURSORINFO { cbSize: size_of::<CURSORINFO>() as u32, ..Default::default() };
        let mut i = ICONINFO::default();
        if GetCursorInfo(&mut c).is_err() || c.flags != CURSOR_SHOWING || GetIconInfo(c.hCursor.into(), &mut i).is_err() {
            return;
        }
        let at = |v: i32, from: i32, hot: u32| ((v - from) as f32 * k) as i32 - hot as i32;
        let _ = DrawIconEx(dc, at(c.ptScreenPos.x, r.left, i.xHotspot), at(c.ptScreenPos.y, r.top, i.yHotspot), c.hCursor.into(), 0, 0, 0, None, DI_NORMAL);
        let _ = DeleteObject(i.hbmMask.into());
        let _ = DeleteObject(i.hbmColor.into());
    }
}

/// Graba esa parte de la pantalla hasta que se pida parar.
/// ponytail: BitBlt a 30 cuadros; Desktop Duplication si en 4K se queda corto.
pub fn record(to: &Path, r: RECT, kind: Kind, (sound, mic): (bool, bool), stop: &AtomicBool) -> Result<()> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let (rw, rh) = (r.right - r.left, r.bottom - r.top);
        let (w, h) = fit(rw, rh, if kind == Kind::Gif { (GIF_WIDE, GIF_WIDE) } else { FILM_MOST });
        // Sin parlantes o sin micrófono se graba igual, con lo que haya.
        let mut ears: Vec<Ear> = if kind == Kind::Film { [(sound, false), (mic, true)].into_iter().filter(|e| e.0).filter_map(|e| Ear::new(e.1).ok()).collect() } else { vec![] };
        let (mut film, mut gif) = match kind { Kind::Gif => (None, Some(Gif::new(to, (w, h))?)), _ => (Some(Film::new(to, (w, h), !ears.is_empty())?), None) };
        let (dc, bmp, px) = shell::dib(w, h).ok_or(E_FAIL)?;
        let px = std::slice::from_raw_parts(px, (w * h) as usize);
        SetStretchBltMode(dc, HALFTONE);
        let each = Duration::from_secs_f64(if kind == Kind::Gif { 0.08 } else { 1.0 / 30.0 });
        let start = Instant::now();
        ears.iter_mut().for_each(|e| { e.listen(); e.heard.clear() });
        let (mut next, mut played) = (start, 0usize);
        let mut work = || -> Result<()> {
            loop {
                let now = start.elapsed().as_secs_f64();
                let end = stop.load(Relaxed) || kind == Kind::Gif && now >= GIF_LONG;
                let screen = GetDC(None);
                let _ = if (w, h) == (rw / 2 * 2, rh / 2 * 2) { BitBlt(dc, 0, 0, w, h, Some(screen), r.left, r.top, SRCCOPY).is_ok() } else { StretchBlt(dc, 0, 0, w, h, Some(screen), r.left, r.top, rw, rh, SRCCOPY).as_bool() };
                ReleaseDC(None, screen);
                pointer(dc, r, w as f32 / rw as f32);
                let _ = GdiFlush();
                if let Some(g) = &mut gif {
                    g.frame(px, now)?;
                }
                if let Some(f) = &film {
                    f.frame(px, now)?;
                    if let Some(i) = f.audio {
                        ears.iter_mut().for_each(Ear::listen);
                        // Una décima por detrás: lo último que sonó puede no haber llegado.
                        let n = (((now - 0.1).max(0.0) * HZ as f64) as usize).saturating_sub(played);
                        if n > 0 {
                            f.put(i, &mix(ears.iter_mut().map(|e| &mut e.heard), n), played as f64 / HZ as f64, n as f64 / HZ as f64)?;
                            played += n;
                        }
                    }
                }
                if end {
                    return Ok(());
                }
                // Si el PC no da abasto se saltan cuadros, pero el tiempo no se estira.
                next = (next + each).max(Instant::now());
                std::thread::sleep(next.saturating_duration_since(Instant::now()));
            }
        };
        let worked = work();
        let end = start.elapsed().as_secs_f64();
        let closed = match (film.take(), gif.take()) { (Some(f), _) => f.finish(), (_, Some(g)) => g.finish(end), _ => Ok(()) };
        let _ = DeleteDC(dc);
        let _ = DeleteObject(bmp.into());
        // Disco lleno a la mitad: si aun así se pudo cerrar, lo grabado se conserva.
        closed.and(if end > 1.0 { Ok(()) } else { worked })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::{Graphics::Imaging::BitmapDecoder, Media::Editing::{MediaClip, MediaComposition, VideoFramePrecision}, Storage::StorageFile, Foundation::TimeSpan};

    fn sample(w: i32, h: i32, x: i32) -> Vec<u32> {
        // Arriba rojo, abajo azul, y un cuadro blanco que se mueve.
        (0..w * h).map(|i| if (i % w - x).abs() < 6 && (i / w - h / 2).abs() < 6 { 0xffff_ffff } else if i / w < h / 2 { 0xffff_0000 } else { 0xff00_00ff }).collect()
    }

    #[test]
    fn a_photo_comes_back_the_same() {
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        let to = std::env::temp_dir().join("dockito-prueba.png");
        let px = sample(64, 40, 20);
        png(&to, &px, 64, 40).unwrap();
        let back = crate::media::picture(to.to_str().unwrap(), (999, 999), false).unwrap();
        assert!((back.w, back.h) == (64, 40) && back.px == px);
        let _ = fs::remove_file(to);
    }

    #[test]
    fn a_gif_keeps_only_what_moves() {
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        assert_eq!(changed(&sample(64, 40, 20), &sample(64, 40, 21), 64), Some([15, 15, 12, 11]));
        let to = std::env::temp_dir().join("dockito-prueba.gif");
        let mut g = Gif::new(&to, (64, 40)).unwrap();
        for (i, x) in [20, 21, 21, 40].into_iter().enumerate() {
            g.frame(&sample(64, 40, x), i as f64 * 0.5).unwrap();
        }
        eprintln!("gif escrito"); g.finish(2.0).unwrap(); eprintln!("gif cerrado");
        let file: windows::Storage::Streams::IRandomAccessStream = unsafe { windows::Win32::System::WinRT::CreateRandomAccessStreamOnFile(&HSTRING::from(to.as_path()), 0) }.unwrap();
        let d = BitmapDecoder::CreateAsync(&file).unwrap(); eprintln!("gif pedido"); let d = d.join().unwrap(); eprintln!("gif leido");
        assert_eq!(d.FrameCount().unwrap(), 3, "el cuadro repetido no se guarda");
        drop((d, file));
        let b = fs::read(&to).unwrap();
        assert!(b.windows(11).any(|w| w == b"NETSCAPE2.0"));
        // El retardo de cada cuadro: 50, 100 y 50 centésimas.
        let waits: Vec<u8> = b.windows(8).filter(|w| w[..3] == [0x21, 0xf9, 4] && w[7] == 0).map(|w| w[4]).collect();
        assert_eq!(waits, [50, 100, 50]);
        let _ = fs::remove_file(to);
    }

    #[test]
    fn a_film_plays_the_right_way_up() {
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        let to = std::env::temp_dir().join("dockito-prueba.mp4");
        let f = Film::new(&to, (320, 200), true).unwrap();
        for i in 0..60 {
            f.frame(&sample(320, 200, i * 4), i as f64 / 30.0).unwrap();
            f.put(f.audio.unwrap(), &mix(std::iter::empty(), 1600), i as f64 / 30.0, 1.0 / 30.0).unwrap();
        }
        f.finish().unwrap();
        let clip = MediaClip::CreateFromFileAsync(&StorageFile::GetFileFromPathAsync(&HSTRING::from(to.as_path())).unwrap().join().unwrap()).unwrap().join().unwrap();
        let long = clip.OriginalDuration().unwrap().Duration as f64 / 1e7;
        assert!((long - 2.0).abs() < 0.15, "{long}");
        assert_eq!(clip.EmbeddedAudioTracks().unwrap().Size().unwrap(), 1);
        let film = MediaComposition::new().unwrap();
        film.Clips().unwrap().Append(&clip).unwrap();
        let img = film.GetThumbnailAsync(TimeSpan { Duration: 10_000_000 }, 320, 200, VideoFramePrecision::NearestFrame).unwrap().join().unwrap();
        let px = BitmapDecoder::CreateAsync(&img).unwrap().join().unwrap().GetPixelDataAsync().unwrap().join().unwrap().DetachPixelData().unwrap();
        let at = |x: usize, y: usize| &px[(y * 320 + x) * 4..][..3];
        assert!(at(300, 20)[2] > 180 && at(300, 20)[0] < 80, "arriba, rojo: {:?}", at(300, 20));
        assert!(at(300, 180)[0] > 180 && at(300, 180)[2] < 80, "abajo, azul: {:?}", at(300, 180));
    }

    #[test]
    fn sound_adds_up_and_never_falls_behind() {
        let mut a: VecDeque<_> = [[30000i16, 1]; 3].into();
        let mut b: VecDeque<_> = [[30000i16, 2]; 2].into();
        let out: Vec<i16> = mix([&mut a, &mut b].into_iter(), 4).as_chunks::<2>().0.iter().map(|b| i16::from_le_bytes(*b)).collect();
        assert_eq!(out, [32767, 3, 32767, 3, 30000, 1, 0, 0]);
        let mut slow: VecDeque<_> = std::iter::repeat_n([1i16; 2], HZ).collect();
        mix([&mut slow].into_iter(), 100);
        assert_eq!(slow.len(), HZ / 4);
        assert_eq!((fit(1919, 1081, FILM_MOST), fit(5120, 1440, FILM_MOST), fit(1920, 1080, (960, 960))), ((1918, 1080), (4096, 1152), (960, 540)));
    }
}
