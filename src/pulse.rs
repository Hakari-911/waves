//! Le rythme de la musique, pour les vagues du plein écran.
//!
//! Windows prête à Waves le son du lecteur seul, pas celui des autres programmes ni du micro. Il est
//! réduit sur-le-champ à trois nombres (graves, médiums, aigus) : rien n'est gardé ni envoyé.
//! Les règles de Spotify interdisent d'analyser sa musique : c'est donc coupé tant que l'utilisateur
//! ne l'allume pas.
use std::f32::consts::TAU;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};

const RATE: f32 = 48_000.0;
/// Une mesure toutes les dix millisecondes.
const BLOCK: usize = 480;
/// En dessous, c'est du silence.
const FLOOR: f32 = 2e-4;

/// Filtre du deuxième ordre.
#[derive(Clone, Copy, Default)]
struct Cut {
    k: [f32; 5],
    z: [f32; 2],
}
impl Cut {
    fn new(freq: f32, high: bool) -> Self {
        let w = TAU * freq / RATE;
        let (sin, cos) = w.sin_cos();
        let alpha = sin / std::f32::consts::SQRT_2;
        let b1 = if high { -(1.0 + cos) } else { 1.0 - cos };
        let b0 = b1.abs() / 2.0;
        let a0 = 1.0 + alpha;
        Self { k: [b0 / a0, b1 / a0, b0 / a0, -2.0 * cos / a0, (1.0 - alpha) / a0], z: [0.0; 2] }
    }
    fn run(&mut self, x: f32) -> f32 {
        let y = self.k[0] * x + self.z[0];
        self.z = [self.k[1] * x - self.k[3] * y + self.z[1], self.k[2] * x - self.k[4] * y];
        y
    }
}
/// Une bande : son niveau est jugé par rapport à ce qu'elle a donné récemment, pour qu'un titre
/// calme ou un volume bas bouge autant qu'un titre fort.
#[derive(Clone, Copy, Default)]
struct Band {
    sum: f32,
    top: f32,
    mean: f32,
    out: f32,
}
impl Band {
    fn close(&mut self, n: usize) -> f32 {
        let v = (std::mem::take(&mut self.sum) / n as f32).sqrt();
        let dt = n as f32 / RATE;
        self.top = v.max(self.top * (-dt / 6.0).exp());
        self.mean += (v - self.mean) * (dt / 0.9).min(1.0);
        // Ce qui dépasse le niveau habituel : le coup, et non le bourdonnement continu.
        let base = 0.75 * self.mean;
        let hit = if self.top < FLOOR { 0.0 } else { ((v - base) / (self.top - base).max(self.top * 0.15)).clamp(0.0, 1.0) };
        // Monte d'un coup, retombe en un quart de seconde.
        self.out = if hit > self.out { self.out + (hit - self.out) * 0.6 } else { self.out + (hit - self.out) * (dt / 0.11).min(1.0) };
        self.out
    }
}
/// Écoute des échantillons mono et en tire graves, médiums et aigus, de 0 à 1.
pub struct Ear {
    cuts: [Cut; 4],
    bands: [Band; 3],
    n: usize,
}
impl Ear {
    pub fn new() -> Self {
        Self { cuts: [Cut::new(140.0, false), Cut::new(300.0, true), Cut::new(2200.0, false), Cut::new(4500.0, true)], bands: Default::default(), n: 0 }
    }
    pub fn push(&mut self, x: f32) -> Option<[f32; 3]> {
        let [low, a, b, high] = &mut self.cuts;
        let v = [low.run(x), b.run(a.run(x)), high.run(x)];
        for (band, v) in self.bands.iter_mut().zip(v) {
            band.sum += v * v;
        }
        self.n += 1;
        if self.n < BLOCK {
            return None;
        }
        self.n = 0;
        Some(self.bands.each_mut().map(|b| b.close(BLOCK)))
    }
}

/// Trois nombres, lus par le dessin.
#[derive(Default)]
pub struct Levels([AtomicU32; 3]);
impl Levels {
    pub fn get(&self) -> [f32; 3] {
        std::array::from_fn(|i| f32::from_bits(self.0[i].load(Relaxed)))
    }
    pub fn set(&self, v: [f32; 3]) {
        for (a, v) in self.0.iter().zip(v) {
            a.store(v.to_bits(), Relaxed);
        }
    }
}
/// L'écoute, tant qu'elle existe.
pub struct Pulse {
    stop: Arc<AtomicBool>,
    thread: Option<std::thread::JoinHandle<()>>,
}
impl Pulse {
    pub fn start(levels: Arc<Levels>) -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let (l, s) = (levels, stop.clone());
        let thread = std::thread::Builder::new().name("rythme".into()).spawn(move || {
            run(&l, &s);
            l.set([0.0; 3]);
        });
        Self { stop, thread: thread.ok() }
    }
}
impl Drop for Pulse {
    fn drop(&mut self) {
        // Le fil finit seul, en un instant : l'attendre ferait sauter une image.
        self.stop.store(true, Relaxed);
        if let Some(t) = self.thread.take() {
            t.thread().unpark();
        }
    }
}

#[cfg(not(windows))]
fn run(_: &Levels, _: &AtomicBool) {}
#[cfg(windows)]
fn run(levels: &Levels, stop: &AtomicBool) {
    use std::time::Duration;
    use windows::Win32::System::Com::*;
    // Essais : une musique inventée, sans lecteur ni son.
    #[cfg(feature = "capture")]
    if std::env::var_os("WAVES_RYTHME_FAUX").is_some() {
        let (t, mut ear) = (std::time::Instant::now(), Ear::new());
        let mut n = 0u64;
        while !stop.load(Relaxed) {
            while (n as f32) < t.elapsed().as_secs_f32() * RATE {
                let s = n as f32 / RATE;
                let (kick, snare) = ((s * 2.0).fract(), (s * 2.0 + 0.5).fract());
                let x = (TAU * 55.0 * s).sin() * (-kick * 9.0).exp() * 0.6 + (TAU * 800.0 * s).sin() * (-snare * 12.0).exp() * 0.2 + (TAU * 7000.0 * s).sin() * (-(s * 8.0).fract() * 14.0).exp() * 0.08;
                if let Some(v) = ear.push(x) {
                    levels.set(v);
                }
                n += 1;
            }
            std::thread::sleep(Duration::from_millis(8));
        }
        return;
    }
    // SAFETY : COM est ouvert et refermé dans ce seul fil.
    unsafe {
        if CoInitializeEx(None, COINIT_MULTITHREADED).is_err() {
            return;
        }
        while !stop.load(Relaxed) {
            if let Some(pid) = crate::duck::player_pid() {
                let _ = win::listen(pid, levels, stop);
                levels.set([0.0; 3]);
            }
            // Pas de lecteur, ou la sortie du son a changé : on revient voir.
            if !stop.load(Relaxed) {
                std::thread::park_timeout(Duration::from_millis(1200));
            }
        }
        CoUninitialize();
    }
}

#[cfg(windows)]
pub mod win {
    use super::*;
    use std::mem::ManuallyDrop;
    use std::sync::mpsc;
    use std::time::{Duration, Instant};
    use windows::Win32::Media::Audio::*;
    use windows::Win32::System::Com::{BLOB, StructuredStorage::*};
    use windows::Win32::System::Variant::VT_BLOB;
    use windows::core::{Interface, Ref, Result, implement};

    #[implement(IActivateAudioInterfaceCompletionHandler)]
    struct Done(mpsc::Sender<()>);
    impl IActivateAudioInterfaceCompletionHandler_Impl for Done_Impl {
        fn ActivateCompleted(&self, _: Ref<IActivateAudioInterfaceAsyncOperation>) -> Result<()> {
            let _ = self.0.send(());
            Ok(())
        }
    }
    /// Le son d'un seul programme, tel qu'il sort.
    pub fn client(pid: u32) -> Result<IAudioClient> {
        let mut want = AUDIOCLIENT_ACTIVATION_PARAMS {
            ActivationType: AUDIOCLIENT_ACTIVATION_TYPE_PROCESS_LOOPBACK,
            Anonymous: AUDIOCLIENT_ACTIVATION_PARAMS_0 { ProcessLoopbackParams: AUDIOCLIENT_PROCESS_LOOPBACK_PARAMS { TargetProcessId: pid, ProcessLoopbackMode: PROCESS_LOOPBACK_MODE_INCLUDE_TARGET_PROCESS_TREE } },
        };
        let blob = BLOB { cbSize: size_of_val(&want) as u32, pBlobData: (&raw mut want).cast() };
        // Jamais libéré par Windows : la mémoire est la nôtre.
        let v = ManuallyDrop::new(PROPVARIANT { Anonymous: PROPVARIANT_0 { Anonymous: ManuallyDrop::new(PROPVARIANT_0_0 { vt: VT_BLOB, wReserved1: 0, wReserved2: 0, wReserved3: 0, Anonymous: PROPVARIANT_0_0_0 { blob } }) } });
        let (tx, rx) = mpsc::channel();
        let done: IActivateAudioInterfaceCompletionHandler = Done(tx).into();
        // SAFETY : `want` et `v` vivent jusqu'à la réponse, attendue juste après.
        unsafe {
            let op = ActivateAudioInterfaceAsync(VIRTUAL_AUDIO_DEVICE_PROCESS_LOOPBACK, &IAudioClient::IID, Some(&raw const *v), &done)?;
            // Sans limite : partir avant la réponse laisserait Windows lire une mémoire rendue.
            let _ = rx.recv();
            let (mut hr, mut got) = (windows::core::HRESULT(0), None);
            op.GetActivateResult(&mut hr, &mut got)?;
            hr.ok()?;
            got.ok_or_else(windows::core::Error::empty)?.cast()
        }
    }
    /// Écoute jusqu'à l'arrêt, ou jusqu'à ce que ce lecteur disparaisse.
    pub fn listen(pid: u32, levels: &Levels, stop: &AtomicBool) -> Result<()> {
        let format = WAVEFORMATEX { wFormatTag: 3, nChannels: 2, nSamplesPerSec: RATE as u32, nAvgBytesPerSec: RATE as u32 * 8, nBlockAlign: 8, wBitsPerSample: 32, cbSize: 0 };
        let audio = client(pid)?;
        // SAFETY : le format décrit deux canaux de `f32` ; chaque tampon est rendu avant d'en demander un autre.
        unsafe {
            audio.Initialize(AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_LOOPBACK | AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY, 2_000_000, 0, &format, None)?;
            let sound: IAudioCaptureClient = audio.GetService()?;
            audio.Start()?;
            let (mut ear, mut heard, mut checked) = (Ear::new(), Instant::now(), Instant::now());
            let r = (|| {
                while !stop.load(Relaxed) {
                    while sound.GetNextPacketSize()? > 0 {
                        let (mut data, mut n, mut flags) = (std::ptr::null_mut(), 0, 0);
                        sound.GetBuffer(&mut data, &mut n, &mut flags, None, None)?;
                        let quiet = flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0 || data.is_null();
                        // Avec l'égaliseur, le lecteur joue tout bas : on lui rend sa force.
                        let up = crate::eq::regain();
                        for i in 0..n as usize {
                            let x = if quiet { 0.0 } else { let f = data.cast::<f32>().add(i * 2); (f.read_unaligned() + f.add(1).read_unaligned()) * 0.5 * up };
                            if let Some(v) = ear.push(if x.is_finite() { x.clamp(-1.5, 1.5) } else { 0.0 }) {
                                levels.set(v);
                            }
                        }
                        sound.ReleaseBuffer(n)?;
                        heard = Instant::now();
                    }
                    if heard.elapsed() > Duration::from_millis(400) {
                        levels.set([0.0; 3]);
                    }
                    // Le lecteur a pu être relancé : son numéro aurait changé.
                    if checked.elapsed() > Duration::from_secs(4) {
                        checked = Instant::now();
                        if heard.elapsed() > Duration::from_secs(3) && crate::duck::player_pid().is_some_and(|p| p != pid) {
                            break;
                        }
                    }
                    std::thread::park_timeout(Duration::from_millis(8));
                }
                Ok(())
            })();
            let _ = audio.Stop();
            r
        }
    }
    #[cfg(test)]
    mod tests {
        use super::*;
        /// Ce programme ne joue rien : l'écoute doit s'ouvrir, puis rester muette.
        #[test]
        fn windows_prete_le_son_d_un_programme() {
            use windows::Win32::System::Com::*;
            let (levels, stop) = (Levels::default(), AtomicBool::new(false));
            std::thread::scope(|s| {
                let t = s.spawn(|| unsafe {
                    CoInitializeEx(None, COINIT_MULTITHREADED).ok().unwrap();
                    let r = listen(std::process::id(), &levels, &stop);
                    CoUninitialize();
                    r
                });
                std::thread::sleep(Duration::from_millis(500));
                assert!(!t.is_finished(), "l'écoute n'a pas pu s'ouvrir : {:?}", t.join());
                stop.store(true, Relaxed);
                t.join().unwrap().unwrap();
            });
            assert_eq!(levels.get(), [0.0; 3]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Un son de `freq`, joué par coups de 80 ms toutes les demi-secondes. Rend le plus haut et le plus bas de chaque bande.
    fn hits(freq: f32, loud: f32) -> ([f32; 3], [f32; 3]) {
        let (mut e, mut hi, mut lo) = (Ear::new(), [0.0f32; 3], [1.0f32; 3]);
        for n in 0..(RATE as usize * 6) {
            let t = n as f32 / RATE;
            let on = (t % 0.5) < 0.08;
            if let Some(v) = e.push(if on { (TAU * freq * t).sin() * loud } else { 0.0 }) {
                if t > 2.0 {
                    for i in 0..3 {
                        (hi[i], lo[i]) = (hi[i].max(v[i]), lo[i].min(v[i]));
                    }
                }
            }
        }
        (hi, lo)
    }
    #[test]
    fn chaque_bande_suit_ses_coups() {
        for (freq, band) in [(60.0, 0), (900.0, 1), (8000.0, 2)] {
            for loud in [0.8, 0.02] {
                let (hi, lo) = hits(freq, loud);
                assert!(hi[band] > 0.7 && lo[band] < 0.15, "{freq} Hz à {loud} : {hi:?} {lo:?}");
            }
        }
    }
    /// Un autre programme joue des coups graves, à peine audibles : l'écoute doit les suivre.
    #[test]
    #[ignore = "joue un son très faible"]
    #[cfg(all(windows, feature = "capture"))]
    fn suit_le_son_d_un_autre_programme() {
        let path = std::env::temp_dir().join(format!("waves-coups-{:08x}.wav", rand::random::<u32>()));
        let (rate, secs) = (48_000u32, 6u32);
        let mut wav: Vec<u8> = vec![];
        let n = rate * secs * 2;
        for part in [&b"RIFF"[..], &(36 + n).to_le_bytes(), b"WAVEfmt ", &16u32.to_le_bytes(), &1u16.to_le_bytes(), &1u16.to_le_bytes(), &rate.to_le_bytes(), &(rate * 2).to_le_bytes(), &2u16.to_le_bytes(), &16u16.to_le_bytes(), b"data", &n.to_le_bytes()] {
            wav.extend_from_slice(part);
        }
        for i in 0..rate * secs {
            let t = i as f32 / rate as f32;
            let v = if t % 0.5 < 0.1 { (TAU * 70.0 * t).sin() * 260.0 } else { 0.0 };
            wav.extend_from_slice(&(v as i16).to_le_bytes());
        }
        std::fs::write(&path, wav).unwrap();
        let mut child = std::process::Command::new("powershell").args(["-NoProfile", "-Command", &format!("(New-Object Media.SoundPlayer '{}').PlaySync()", path.display())]).spawn().unwrap();
        // SAFETY : aucun autre fil de cet essai ne lit l'environnement en même temps.
        unsafe { std::env::set_var("WAVES_LECTEUR", "powershell.exe") };
        let levels = Arc::new(Levels::default());
        let pulse = Pulse::start(levels.clone());
        let (mut hi, mut lo) = (0.0f32, 1.0f32);
        let start = std::time::Instant::now();
        while start.elapsed().as_secs() < 6 {
            std::thread::sleep(std::time::Duration::from_millis(5));
            let v = levels.get()[0];
            hi = hi.max(v);
            if hi > 0.5 {
                lo = lo.min(v);
            }
        }
        drop(pulse);
        let _ = child.wait();
        let _ = std::fs::remove_file(&path);
        println!("graves de {lo} à {hi}");
        assert!(hi > 0.6 && lo < 0.2);
    }
    #[test]
    fn silence_et_bourdonnement_ne_bougent_pas() {
        let mut e = Ear::new();
        assert!((0..RATE as usize).filter_map(|_| e.push(0.0)).all(|v| v == [0.0; 3]));
        // Un son continu s'installe : il ne fait plus sauter les vagues.
        let last = (0..RATE as usize * 5).filter_map(|n| e.push((TAU * 60.0 * n as f32 / RATE).sin() * 0.5)).skip(300).collect::<Vec<_>>();
        let (hi, lo) = last.iter().fold((0.0f32, 1.0f32), |(h, l), v| (h.max(v[0]), l.min(v[0])));
        assert!(hi - lo < 0.45, "{lo} à {hi}");
    }
}
