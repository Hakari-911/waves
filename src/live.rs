//! Fond animé de l'utilisateur : une vidéo, un GIF ou une image, lus en boucle et sans son.
//!
//! Le fichier choisi est copié dans `%APPDATA%\Waves\fonds` et n'en sort pas. Les vidéos sont décodées par
//! Windows. Rien n'est lu quand le fond n'est pas à l'écran.
use eframe::egui::{self, ColorImage, TextureHandle, TextureOptions, Vec2, vec2};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

/// Côté le plus long d'une image gardée : au-delà, le fond coûterait plus qu'il ne montre.
const MAX: u32 = 1280;
const HEAVY: u64 = 400 * 1024 * 1024;
const MOVIES: [&str; 6] = ["mp4", "mov", "m4v", "mkv", "webm", "avi"];
const STILLS: [&str; 5] = ["gif", "webp", "png", "jpg", "jpeg"];
pub fn kinds() -> Vec<&'static str> {
    MOVIES.iter().chain(&STILLS).copied().collect()
}
pub fn folder() -> PathBuf {
    crate::config::data_dir().join("fonds")
}
fn ext(p: &Path) -> String {
    p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default()
}
/// Les fonds déjà ajoutés, par nom.
pub fn list() -> Vec<String> {
    let mut l: Vec<String> = std::fs::read_dir(folder()).into_iter().flatten().flatten().filter(|e| e.path().is_file() && kinds().contains(&ext(&e.path()).as_str())).map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    l.sort_by_key(|n| n.to_lowercase());
    l
}
/// Copie ce fichier parmi les fonds. Rend son nom, une fois sûr qu'il se lit.
pub fn add(from: &Path) -> Result<String, String> {
    if !kinds().contains(&ext(from).as_str()) {
        return Err("Ce type de fichier ne peut pas servir de fond.".into());
    }
    let size = std::fs::metadata(from).map_err(|e| e.to_string())?.len();
    if size > HEAVY {
        return Err("Ce fichier dépasse 400 Mo : choisis-en un plus court.".into());
    }
    // Lu une fois avant d'être copié : un fichier illisible n'encombre pas la liste.
    let (tx, rx) = mpsc::sync_channel(1);
    let (path, stop) = (from.to_owned(), Arc::new(AtomicBool::new(false)));
    let s = stop.clone();
    std::thread::spawn(move || read(&path, &tx, &s));
    let first = rx.recv_timeout(Duration::from_secs(12));
    stop.store(true, Relaxed);
    match first {
        Ok(Ok(_)) => {}
        Ok(Err(e)) => return Err(e),
        Err(_) => return Err("Ce fichier ne se lit pas : Windows n'a peut-être pas ce format.".into()),
    }
    let _ = std::fs::create_dir_all(folder());
    let stem: String = from.file_stem().map(|s| s.to_string_lossy().chars().filter(|c| c.is_alphanumeric() || " -_".contains(*c)).take(50).collect()).unwrap_or_default();
    let stem = if stem.trim().is_empty() { "fond".to_owned() } else { stem.trim().to_owned() };
    let name = (1..).map(|i| if i == 1 { format!("{stem}.{}", ext(from)) } else { format!("{stem} {i}.{}", ext(from)) }).find(|n| !folder().join(n).exists()).unwrap();
    std::fs::copy(from, folder().join(&name)).map_err(|e| format!("Le fond n'a pas pu être copié : {e}"))?;
    Ok(name)
}
/// Retire la copie de Waves. Le fichier d'origine n'est pas touché.
pub fn remove(name: &str) {
    // Un nom seul, jamais un chemin : rien ne peut être effacé ailleurs.
    if Path::new(name).file_name().is_some_and(|n| n == name) {
        let _ = std::fs::remove_file(folder().join(name));
    }
}

struct Shot {
    image: ColorImage,
    /// Temps à l'écran ; nul pour une image fixe.
    long: Duration,
}
type Sent = Result<Shot, String>;
/// Un fond qui joue.
pub struct Live {
    pub name: String,
    rx: mpsc::Receiver<Sent>,
    stop: Arc<AtomicBool>,
    tex: Option<TextureHandle>,
    due: Instant,
    pub error: Option<String>,
    /// Dernière fois qu'il a été demandé.
    pub seen: Instant,
    still: bool,
}
impl Live {
    pub fn open(name: &str) -> Self {
        let ((tx, rx), stop) = (mpsc::sync_channel(3), Arc::new(AtomicBool::new(false)));
        let (path, s) = (folder().join(name), stop.clone());
        let _ = std::thread::Builder::new().name("fond".into()).spawn(move || read(&path, &tx, &s));
        Self { name: name.into(), rx, stop, tex: None, due: Instant::now(), error: None, seen: Instant::now(), still: false }
    }
    /// L'image du moment, et sa taille. Demande à redessiner quand la suivante sera due.
    pub fn frame(&mut self, ctx: &egui::Context) -> Option<(egui::TextureId, Vec2)> {
        self.seen = Instant::now();
        let now = Instant::now();
        if now >= self.due && !self.still {
            match self.rx.try_recv() {
                Ok(Ok(s)) => {
                    match &mut self.tex {
                        Some(t) => t.set(s.image, TextureOptions::LINEAR),
                        None => self.tex = Some(ctx.load_texture("fond-a-soi", s.image, TextureOptions::LINEAR)),
                    }
                    self.still = s.long.is_zero();
                    // Après un arrêt, on repart d'ici au lieu de rattraper le retard.
                    self.due = if now - self.due > Duration::from_millis(250) { now } else { self.due } + s.long;
                }
                Ok(Err(e)) => (self.error, self.still) = (Some(e), true),
                Err(_) => {}
            }
        }
        if !self.still {
            ctx.request_repaint_after(self.due.saturating_duration_since(now).max(Duration::from_millis(4)));
        }
        self.tex.as_ref().map(|t| (t.id(), t.resolution_vec2()))
    }
}
impl Live {
    /// Une image fixe, connue une fois lue.
    pub fn fixed(&self) -> bool {
        self.still
    }
    /// La première image, dès qu'elle est là.
    pub fn poster(&self) -> Option<TextureHandle> {
        self.tex.clone()
    }
}
impl Drop for Live {
    fn drop(&mut self) {
        self.stop.store(true, Relaxed);
    }
}
/// Partie d'une image à montrer pour remplir ce cadre sans la déformer.
pub fn cover_uv(image: Vec2, frame: Vec2) -> egui::Rect {
    let (a, b) = (image.x / image.y.max(1.0), frame.x / frame.y.max(1.0));
    let size = if a > b { vec2(b / a, 1.0) } else { vec2(1.0, a / b) };
    egui::Rect::from_center_size(egui::pos2(0.5, 0.5), size)
}

fn read(path: &Path, tx: &mpsc::SyncSender<Sent>, stop: &AtomicBool) {
    let r = if MOVIES.contains(&ext(path).as_str()) { movie(path, tx, stop) } else { picture(path, tx, stop) };
    if let Err(e) = r {
        let _ = tx.send(Err(e));
    }
}
fn shrink(img: image::RgbaImage) -> ColorImage {
    let k = f64::from(MAX) / f64::from(img.width().max(img.height()));
    let img = if k < 1.0 { image::imageops::resize(&img, ((f64::from(img.width()) * k) as u32).max(1), ((f64::from(img.height()) * k) as u32).max(1), image::imageops::FilterType::Triangle) } else { img };
    ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], &img)
}
fn picture(path: &Path, tx: &mpsc::SyncSender<Sent>, stop: &AtomicBool) -> Result<(), String> {
    use image::{AnimationDecoder, codecs::{gif::GifDecoder, webp::WebPDecoder}};
    let bad = |_| "Cette image ne se lit pas.".to_owned();
    let open = || std::fs::File::open(path).map(std::io::BufReader::new).map_err(|_| "Ce fond a disparu.".to_owned());
    loop {
        let frames = match ext(path).as_str() {
            "gif" => Some(GifDecoder::new(open()?).map_err(bad)?.into_frames()),
            "webp" => { let d = WebPDecoder::new(open()?).map_err(bad)?; d.has_animation().then(|| d.into_frames()) }
            _ => None,
        };
        let Some(frames) = frames else { break };
        let mut n = 0;
        for f in frames {
            let f = f.map_err(bad)?;
            let (a, b) = f.delay().numer_denom_ms();
            // Un délai nul veut dire « normal » dans les vieux GIF.
            let ms = if a == 0 || a / b.max(1) < 11 { 100 } else { a / b.max(1) };
            n += 1;
            if stop.load(Relaxed) || tx.send(Ok(Shot { image: shrink(f.into_buffer()), long: Duration::from_millis(ms.into()) })).is_err() {
                return Ok(());
            }
        }
        if n < 2 {
            break;
        }
    }
    let img = image::ImageReader::open(path).map_err(|_| "Ce fond a disparu.".to_owned())?.with_guessed_format().map_err(|e| e.to_string())?.decode().map_err(bad)?;
    let _ = tx.send(Ok(Shot { image: shrink(img.to_rgba8()), long: Duration::ZERO }));
    Ok(())
}

#[cfg(not(windows))]
fn movie(_: &Path, _: &mpsc::SyncSender<Sent>, _: &AtomicBool) -> Result<(), String> {
    Err("Les vidéos ne sont lues que sous Windows.".into())
}
/// La carte graphique, prête à être partagée avec le décodeur.
#[cfg(windows)]
fn card() -> Option<windows::Win32::Media::MediaFoundation::IMFDXGIDeviceManager> {
    use windows::Win32::Graphics::{Direct3D::D3D_DRIVER_TYPE_HARDWARE, Direct3D11::*};
    use windows::Win32::Media::MediaFoundation::MFCreateDXGIDeviceManager;
    use windows::core::Interface;
    // SAFETY : les interfaces sont créées ici et comptées par `windows`.
    unsafe {
        let mut d = None;
        D3D11CreateDevice(None, D3D_DRIVER_TYPE_HARDWARE, Default::default(), D3D11_CREATE_DEVICE_VIDEO_SUPPORT | D3D11_CREATE_DEVICE_BGRA_SUPPORT, None, D3D11_SDK_VERSION, Some(&mut d), None, None).ok()?;
        let d = d?;
        // Le décodeur s'en sert depuis ses propres fils.
        let _ = d.cast::<ID3D11Multithread>().ok()?.SetMultithreadProtected(true);
        let (mut token, mut m) = (0, None);
        MFCreateDXGIDeviceManager(&mut token, &mut m).ok()?;
        let m = m?;
        m.ResetDevice(&d, token).ok()?;
        Some(m)
    }
}
/// Décode par Windows, à la taille voulue, et recommence à la fin.
#[cfg(windows)]
fn movie(path: &Path, tx: &mpsc::SyncSender<Sent>, stop: &AtomicBool) -> Result<(), String> {
    use windows::Win32::Media::MediaFoundation::*;
    use windows::Win32::System::Com::*;
    use windows::core::HSTRING;
    let fail = |e: windows::core::Error| match e.code().0 as u32 {
        0xC00D36C4 | 0xC00D5212 => "Windows ne sait pas lire cette vidéo. Essaie un fichier MP4 (H.264).".to_owned(),
        _ => format!("La vidéo ne se lit pas : {}", e.message()),
    };
    // SAFETY : COM et Media Foundation sont ouverts et refermés dans ce seul fil ; chaque tampon verrouillé est rendu.
    unsafe {
        CoInitializeEx(None, COINIT_MULTITHREADED).ok().map_err(fail)?;
        let r = (|| -> windows::core::Result<()> {
            MFStartup(MF_VERSION, MFSTARTUP_LITE)?;
            let r = (|| {
                const VIDEO: u32 = MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32;
                // La carte graphique décode et réduit l'image ; sans elle, c'est le processeur, bien plus cher.
                let gpu = card();
                let open = |gpu: Option<&IMFDXGIDeviceManager>| -> windows::core::Result<IMFSourceReader> {
                    let mut opts = None;
                    MFCreateAttributes(&mut opts, 3)?;
                    let opts = opts.ok_or_else(windows::core::Error::empty)?;
                    opts.SetUINT32(&MF_SOURCE_READER_ENABLE_ADVANCED_VIDEO_PROCESSING, 1)?;
                    if let Some(g) = gpu {
                        opts.SetUnknown(&MF_SOURCE_READER_D3D_MANAGER, g)?;
                        opts.SetUINT32(&MF_READWRITE_ENABLE_HARDWARE_TRANSFORMS, 1)?;
                    }
                    MFCreateSourceReaderFromURL(&HSTRING::from(path.as_os_str()), &opts)
                };
                let reader = open(gpu.as_ref()).or_else(|_| open(None))?;
                reader.SetStreamSelection(MF_SOURCE_READER_ALL_STREAMS.0 as u32, false)?;
                reader.SetStreamSelection(VIDEO, true)?;
                let native = reader.GetNativeMediaType(VIDEO, 0)?;
                let pack = native.GetUINT64(&MF_MT_FRAME_SIZE)?;
                let (w, h) = ((pack >> 32) as u32, pack as u32);
                let k = (f64::from(MAX) / f64::from(w.max(h).max(1))).min(1.0);
                // Des tailles paires : certains décodeurs refusent les autres.
                let even = |v: u32| ((f64::from(v) * k) as u32 / 2 * 2).max(2);
                let want = MFCreateMediaType()?;
                want.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
                want.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_RGB32)?;
                want.SetUINT64(&MF_MT_FRAME_SIZE, u64::from(even(w)) << 32 | u64::from(even(h)))?;
                reader.SetCurrentMediaType(VIDEO, None, &want)?;
                let got = reader.GetCurrentMediaType(VIDEO)?;
                let pack = got.GetUINT64(&MF_MT_FRAME_SIZE)?;
                let (w, h) = ((pack >> 32) as usize, pack as u32 as usize);
                let rate = got.GetUINT64(&MF_MT_FRAME_RATE).or_else(|_| native.GetUINT64(&MF_MT_FRAME_RATE)).unwrap_or(30 << 32 | 1);
                let usual = (rate as u32 as f64 / ((rate >> 32) as f64).max(1.0)).clamp(0.008, 0.2);
                let (mut last, mut shown) = (None::<i64>, 0u64);
                while !stop.load(Relaxed) {
                    let (mut flags, mut at, mut sample) = (0u32, 0i64, None);
                    reader.ReadSample(VIDEO, 0, None, Some(&mut flags), Some(&mut at), Some(&mut sample))?;
                    if flags & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32 != 0 {
                        if shown == 0 {
                            return Err(windows::core::Error::empty());
                        }
                        // Retour au début.
                        reader.SetCurrentPosition(&windows::core::GUID::zeroed(), &windows::Win32::System::Com::StructuredStorage::PROPVARIANT::from(0i64))?;
                        last = None;
                        continue;
                    }
                    let Some(sample) = sample else { continue };
                    let gap = last.map_or(usual, |l| (at - l) as f64 / 1e7).clamp(0.008, 0.5);
                    last = Some(at);
                    let buf = sample.ConvertToContiguousBuffer()?;
                    let (mut p, mut n) = (std::ptr::null_mut(), 0);
                    buf.Lock(&mut p, None, Some(&mut n))?;
                    let image = (n as usize >= w * h * 4).then(|| {
                        let raw = std::slice::from_raw_parts(p, w * h * 4);
                        ColorImage::new([w, h], raw.chunks_exact(4).map(|c| egui::Color32::from_rgb(c[2], c[1], c[0])).collect())
                    });
                    buf.Unlock()?;
                    if let Some(image) = image {
                        shown += 1;
                        if tx.send(Ok(Shot { image, long: Duration::from_secs_f64(gap) })).is_err() {
                            break;
                        }
                    }
                }
                Ok(())
            })();
            let _ = MFShutdown();
            r
        })();
        CoUninitialize();
        r.map_err(fail)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("waves-fond-{:08x}", rand::random::<u32>()));
        std::fs::create_dir_all(&d).unwrap();
        d.join(name)
    }
    fn shots(p: &Path, n: usize) -> Vec<Sent> {
        let ((tx, rx), stop) = (mpsc::sync_channel(3), Arc::new(AtomicBool::new(false)));
        let (path, s) = (p.to_owned(), stop.clone());
        std::thread::spawn(move || read(&path, &tx, &s));
        let out = (0..n).map_while(|_| rx.recv_timeout(Duration::from_secs(10)).ok()).collect();
        stop.store(true, Relaxed);
        out
    }
    #[test]
    fn gif_en_boucle_et_image_fixe() {
        let gif = temp("a.gif");
        {
            let mut e = image::codecs::gif::GifEncoder::new(std::fs::File::create(&gif).unwrap());
            for c in [[255u8, 0, 0, 255], [0, 0, 255, 255]] {
                e.encode_frame(image::Frame::from_parts(image::RgbaImage::from_pixel(8, 6, image::Rgba(c)), 0, 0, image::Delay::from_numer_denom_ms(50, 1))).unwrap();
            }
        }
        let s: Vec<Shot> = shots(&gif, 5).into_iter().map(Result::unwrap).collect();
        assert_eq!((s.len(), s[0].long, s[0].image.resolution()), (5, Duration::from_millis(50), [8, 6]));
        assert!(s[0].image.pixels()[0].r() > 200 && s[1].image.pixels()[0].b() > 200 && s[2].image.pixels()[0].r() > 200, "il recommence");
        let png = temp("b.png");
        image::RgbaImage::from_pixel(2600, 1300, image::Rgba([9, 9, 9, 255])).save(&png).unwrap();
        let s: Vec<Shot> = shots(&png, 3).into_iter().map(Result::unwrap).collect();
        assert_eq!((s.len(), s[0].long, s[0].image.resolution()), (1, Duration::ZERO, [1280, 640]), "réduite, et une seule fois");
        assert!(shots(&temp("absent.png"), 1)[0].is_err());
        let bad = temp("faux.mp4");
        std::fs::write(&bad, b"ceci n'est pas une video").unwrap();
        assert!(shots(&bad, 1)[0].is_err());
    }
    #[test]
    fn remplit_sans_deformer() {
        let r = cover_uv(vec2(1600.0, 900.0), vec2(800.0, 800.0));
        assert!((r.width() - 900.0 / 1600.0).abs() < 1e-4 && r.height() == 1.0 && r.center() == egui::pos2(0.5, 0.5));
        assert_eq!(cover_uv(vec2(100.0, 100.0), vec2(200.0, 100.0)).height(), 0.5);
    }
    /// Une vraie vidéo, donnée par `WAVES_VIDEO_ESSAI`.
    #[test]
    #[ignore = "demande une vidéo"]
    fn vraie_video() {
        let p = PathBuf::from(std::env::var("WAVES_VIDEO_ESSAI").expect("chemin"));
        let start = Instant::now();
        let s: Vec<Shot> = shots(&p, 400).into_iter().map(|s| s.unwrap_or_else(|e| panic!("{e}"))).collect();
        let long: f64 = s.iter().map(|s| s.long.as_secs_f64()).sum();
        println!("{} images de {:?}, {long:.1} s de film decodees en {:.1} s", s.len(), s[0].image.resolution(), start.elapsed().as_secs_f32());
        assert!(s.len() == 400 && s[0].image.pixels().iter().any(|c| *c != s[0].image.pixels()[0]));
    }
}
