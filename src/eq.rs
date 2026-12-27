//! Égaliseur : dix bandes, appliquées au son du lecteur seul.
//!
//! Le lecteur de Spotify n'a pas d'égaliseur. Waves le baisse donc à un dix-millième dans le mélangeur de
//! Windows, reprend ce son à peine audible, lui rend sa force, le règle et le joue lui-même. Windows calcule
//! en nombres à virgule : rien n'est perdu. Rien n'est gardé ni envoyé. Le volume du lecteur est
//! toujours rendu, même après un arrêt brutal.
use serde::{Deserialize, Serialize};
use std::f32::consts::TAU;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::sync::{Arc, Mutex};

pub const BANDS: [f32; 10] = [31.0, 62.0, 125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0, 16000.0];
/// Gain le plus fort, en décibels, dans les deux sens.
pub const MAX: f32 = 12.0;
pub const PRESETS: [(&str, [f32; 10]); 10] = [
    ("Plat", [0.0; 10]),
    ("Basses", [6.0, 5.5, 4.5, 2.5, 0.5, 0.0, 0.0, 0.0, 0.0, 0.0]),
    ("Basses fortes", [9.0, 8.5, 6.5, 3.0, 0.0, -1.0, -0.5, 0.0, 1.0, 1.5]),
    ("Aigus", [0.0, 0.0, 0.0, 0.0, 0.0, 0.5, 1.5, 3.5, 5.0, 5.5]),
    ("Voix", [-3.0, -2.5, -1.0, 1.0, 3.0, 4.0, 3.5, 2.0, 0.5, -0.5]),
    ("Rock", [4.5, 3.5, 2.0, -0.5, -1.5, -0.5, 1.5, 3.0, 4.0, 4.0]),
    ("Électro", [5.5, 5.0, 2.0, 0.0, -2.0, 0.5, 1.0, 2.5, 4.5, 5.0]),
    ("Rap", [6.0, 5.0, 2.5, 1.5, -1.0, -0.5, 1.5, 1.0, 2.0, 2.5]),
    ("Acoustique", [2.5, 2.5, 2.0, 0.5, 1.0, 1.0, 2.0, 2.5, 2.5, 1.5]),
    ("Nuit", [-6.0, -5.0, -3.0, -0.5, 1.0, 1.5, 1.5, 0.5, -1.0, -2.5]),
];

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
#[serde(default)]
pub struct Setting {
    pub on: bool,
    pub gains: [f32; 10],
    /// Dernier réglage fait à la main, pour y revenir après un préréglage.
    pub own: Option<[f32; 10]>,
}
impl Setting {
    /// Un fichier retouché à la main ne doit pas crier dans les oreilles.
    pub fn safe(&self) -> [f32; 10] {
        self.gains.map(|g| if g.is_finite() { g.clamp(-MAX, MAX) } else { 0.0 })
    }
    pub fn flat(&self) -> bool {
        self.safe().iter().all(|g| g.abs() < 0.05)
    }
}

/// Coefficients d'une cloche, à une octave de large environ.
fn bell(freq: f32, gain: f32, rate: f32) -> [f32; 5] {
    // Au-delà de ce que la sortie peut jouer, la bande ne fait rien.
    if freq > rate * 0.45 || gain.abs() < 0.01 {
        return [1.0, 0.0, 0.0, 0.0, 0.0];
    }
    let a = 10f32.powf(gain / 40.0);
    let (sin, cos) = (TAU * freq / rate).sin_cos();
    let alpha = sin / (2.0 * 1.2);
    let a0 = 1.0 + alpha / a;
    [(1.0 + alpha * a) / a0, -2.0 * cos / a0, (1.0 - alpha * a) / a0, -2.0 * cos / a0, (1.0 - alpha / a) / a0]
}
/// Ce que devient une fréquence, en décibels, toutes bandes réunies.
pub fn response(gains: &[f32; 10], freq: f32, rate: f32) -> f32 {
    let w = TAU * freq / rate;
    let (c1, s1, c2, s2) = (w.cos(), w.sin(), (2.0 * w).cos(), (2.0 * w).sin());
    BANDS
        .iter()
        .zip(gains)
        .map(|(f, g)| {
            let k = bell(*f, *g, rate);
            let up = (k[0] + k[1] * c1 + k[2] * c2).powi(2) + (k[1] * s1 + k[2] * s2).powi(2);
            let down = (1.0 + k[3] * c1 + k[4] * c2).powi(2) + (k[3] * s1 + k[4] * s2).powi(2);
            10.0 * (up / down).log10()
        })
        .sum()
}

/// Le traitement lui-même : les bandes, un peu de marge, et un garde-fou contre la saturation.
pub struct Chain {
    rate: f32,
    now: [f32; 10],
    k: [[f32; 5]; 10],
    z: Vec<[[f32; 2]; 10]>,
    room: f32,
    hold: f32,
}
impl Chain {
    pub fn new(rate: f32, channels: usize) -> Self {
        Self { rate, now: [0.0; 10], k: [[1.0, 0.0, 0.0, 0.0, 0.0]; 10], z: vec![[[0.0; 2]; 10]; channels.max(1)], room: 1.0, hold: 1.0 }
    }
    /// Traite un petit bloc de sons entrelacés. Les gains glissent vers `want` : pas de craquement.
    pub fn run(&mut self, x: &mut [f32], want: &[f32; 10]) {
        let n = self.z.len();
        let dt = (x.len() / n) as f32 / self.rate;
        if self.now != *want {
            let k = 1.0 - (-dt / 0.04).exp();
            for (a, b) in self.now.iter_mut().zip(want) {
                *a = if (*b - *a).abs() < 0.02 { *b } else { *a + (*b - *a) * k };
            }
            self.k = std::array::from_fn(|i| bell(BANDS[i], self.now[i], self.rate));
            // La moitié de la bosse la plus haute est rendue d'avance ; le garde-fou s'occupe du reste.
            let top = (0..60).map(|i| response(&self.now, 25.0 * 2f32.powf(i as f32 / 6.2), self.rate)).fold(0.0, f32::max);
            self.room = 10f32.powf(-top * 0.5 / 20.0);
        }
        let back = (-1.0 / (0.12 * self.rate)).exp();
        for frame in x.chunks_exact_mut(n) {
            let mut top = 0.0f32;
            for (v, z) in frame.iter_mut().zip(&mut self.z) {
                let mut y = *v * self.room;
                for (k, z) in self.k.iter().zip(z.iter_mut()) {
                    let out = k[0] * y + z[0];
                    *z = [k[1] * y - k[3] * out + z[1], k[2] * y - k[4] * out];
                    y = out;
                }
                if !y.is_finite() {
                    (y, *z) = (0.0, [[0.0; 2]; 10]);
                }
                *v = y;
                top = top.max(y.abs());
            }
            // Baisse à l'instant même, remonte en un dixième de seconde.
            self.hold = (1.0 - (1.0 - self.hold) * back).min(if top > 0.97 { 0.97 / top } else { 1.0 });
            frame.iter_mut().for_each(|v| *v *= self.hold);
        }
        // Un reste infime ralentirait le processeur.
        for z in self.z.iter_mut().flatten().flatten().filter(|z| z.abs() < 1e-18) {
            *z = 0.0;
        }
    }
}

/// L'égaliseur tient le volume du lecteur : `duck` ne doit plus y toucher, et donne sa part ici.
pub static HELD: AtomicBool = AtomicBool::new(false);
/// `duck` a baissé le lecteur lui-même et ne l'a pas encore rendu.
pub static LOWERED: AtomicBool = AtomicBool::new(false);
/// Part du volume laissée par `duck` pendant une voix, de 0 à 1.
static DUCKED: AtomicU32 = AtomicU32::new(0x3f80_0000);
pub fn duck(k: f32) {
    DUCKED.store(k.clamp(0.0, 1.0).to_bits(), Relaxed);
}
/// Volume du lecteur pendant que Waves joue à sa place : quatre-vingts décibels plus bas, inaudible.
const TINY: f32 = 1e-4;
/// Ce qu'il faut multiplier au son du lecteur pour retrouver sa force.
pub fn regain() -> f32 {
    if HELD.load(Relaxed) { 1.0 / TINY } else { 1.0 }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum State {
    /// Pas de musique sur ce PC en ce moment.
    Waiting,
    On,
    /// Windows a refusé : le son passe sans égaliseur.
    Refused,
}
pub struct Eq {
    want: Arc<Mutex<[f32; 10]>>,
    state: Arc<Mutex<State>>,
    stop: Arc<AtomicBool>,
    thread: Option<std::thread::JoinHandle<()>>,
}
impl Eq {
    pub fn start(gains: [f32; 10]) -> Self {
        let (want, state, stop) = (Arc::new(Mutex::new(gains)), Arc::new(Mutex::new(State::Waiting)), Arc::new(AtomicBool::new(false)));
        let (w, s, q) = (want.clone(), state.clone(), stop.clone());
        let thread = std::thread::Builder::new().name("egaliseur".into()).spawn(move || run(&w, &s, &q));
        Self { want, state, stop, thread: thread.ok() }
    }
    pub fn set(&self, gains: [f32; 10]) {
        *self.want.lock().unwrap() = gains;
    }
    pub fn state(&self) -> State {
        *self.state.lock().unwrap()
    }
}
impl Drop for Eq {
    /// Rend le volume avant de partir.
    fn drop(&mut self) {
        self.stop.store(true, Relaxed);
        if let Some(t) = self.thread.take() {
            t.thread().unpark();
            let _ = t.join();
        }
    }
}

#[cfg(windows)]
pub use win::{guard, mend};
#[cfg(windows)]
use win::run;
#[cfg(not(windows))]
fn run(_: &Mutex<[f32; 10]>, _: &Mutex<State>, _: &AtomicBool) {}
#[cfg(not(windows))]
pub fn mend() {}
#[cfg(not(windows))]
pub fn guard(_: u32) {}

#[cfg(windows)]
mod win {
    use super::*;
    use std::collections::VecDeque;
    use std::path::PathBuf;
    use std::time::{Duration, Instant};
    use windows::Win32::Media::Audio::*;
    use windows::Win32::System::Com::*;
    use windows::core::{Interface, Result};

    /// Le vrai volume du lecteur, écrit tant que Waves joue à sa place.
    #[derive(Serialize, Deserialize)]
    struct Trace {
        base: f32,
    }
    fn trace() -> PathBuf {
        crate::config::data_dir().join("volume-egaliseur.json")
    }
    fn left() -> Option<f32> {
        let t: Trace = serde_json::from_str(&std::fs::read_to_string(trace()).ok()?).ok()?;
        Some(t.base.clamp(0.0, 1.0))
    }
    /// La sortie et les réglages de volume de ce processus.
    fn knobs(pid: u32) -> Option<(IMMDevice, Vec<ISimpleAudioVolume>)> {
        // SAFETY : les interfaces sont créées et rendues dans le fil qui appelle.
        unsafe {
            let devices: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()?;
            let all = devices.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE).ok()?;
            let mut best: Option<(bool, IMMDevice, Vec<ISimpleAudioVolume>)> = None;
            for d in (0..all.GetCount().ok()?).filter_map(|i| all.Item(i).ok()) {
                let Ok(list) = d.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None).and_then(|m| m.GetSessionEnumerator()) else { continue };
                let (mut live, mut k) = (false, vec![]);
                for s in (0..list.GetCount().unwrap_or(0)).filter_map(|i| list.GetSession(i).ok()) {
                    if s.cast::<IAudioSessionControl2>().and_then(|c| c.GetProcessId()).unwrap_or(0) == pid {
                        live |= s.GetState().is_ok_and(|s| s == AudioSessionStateActive);
                        k.extend(s.cast::<ISimpleAudioVolume>().ok());
                    }
                }
                if !k.is_empty() && best.as_ref().is_none_or(|b| live && !b.0) {
                    best = Some((live, d, k));
                }
            }
            best.map(|b| (b.1, b.2))
        }
    }
    fn turn(k: &[ISimpleAudioVolume], v: f32) -> bool {
        // SAFETY : appel sans pointeur gardé.
        k.iter().fold(true, |ok, k| unsafe { k.SetMasterVolume(v, std::ptr::null()) }.is_ok() && ok)
    }
    /// Rend le volume laissé par un Waves qui n'a pas pu finir. Attend que le lecteur ouvre sa sortie.
    fn repair(patience: Duration) {
        let end = Instant::now() + patience;
        // SAFETY : COM est ouvert et refermé dans ce fil.
        unsafe {
            if CoInitializeEx(None, COINIT_MULTITHREADED).is_err() {
                return;
            }
            while let Some(base) = left().filter(|_| Instant::now() < end) {
                // Un égaliseur en marche s'en charge.
                if !HELD.load(Relaxed) {
                    if let Some((_, k)) = crate::duck::player_pid().and_then(knobs) {
                        if k[0].GetMasterVolume().is_ok_and(|v| v <= TINY * 2.0) {
                            turn(&k, base);
                        }
                        if !HELD.load(Relaxed) {
                            let _ = std::fs::remove_file(trace());
                        }
                    }
                }
                std::thread::sleep(Duration::from_millis(400));
            }
            CoUninitialize();
        }
    }
    #[cfg(all(test, feature = "capture"))]
    pub fn set_for_test(pid: u32, v: f32) {
        turn(&knobs(pid).unwrap().1, v);
    }
    #[cfg(all(test, feature = "capture"))]
    pub fn break_for_test(pid: u32, base: f32) {
        turn(&knobs(pid).unwrap().1, TINY);
        std::fs::write(trace(), serde_json::to_string(&Trace { base }).unwrap()).unwrap();
    }
    pub fn mend() {
        if left().is_some() {
            std::thread::spawn(|| repair(Duration::from_secs(12 * 3600)));
        }
    }
    /// Second Waves, invisible : attend la fin du premier, et répare s'il s'est arrêté brutalement.
    pub fn guard(parent: u32) {
        use windows_sys::Win32::{Foundation::CloseHandle, System::Threading::*};
        // SAFETY : la poignée est vérifiée puis rendue.
        unsafe {
            let h = OpenProcess(PROCESS_SYNCHRONIZE, 0, parent);
            if !h.is_null() {
                WaitForSingleObject(h, INFINITE);
                CloseHandle(h);
            }
        }
        repair(Duration::from_secs(20));
    }

    pub fn run(want: &Mutex<[f32; 10]>, state: &Mutex<State>, stop: &AtomicBool) {
        // SAFETY : COM est ouvert et refermé dans ce seul fil.
        unsafe {
            if CoInitializeEx(None, COINIT_MULTITHREADED).is_err() {
                *state.lock().unwrap() = State::Refused;
                return;
            }
            // La priorité que Windows garde pour le son : un gros jeu ne doit pas le faire hoqueter.
            let mut task = 0;
            let first = windows::Win32::System::Threading::AvSetMmThreadCharacteristicsW(windows::core::w!("Pro Audio"), &mut task).ok();
            while !stop.load(Relaxed) {
                if let Some(pid) = crate::duck::player_pid() {
                    let r = play(pid, want, state, stop);
                    *state.lock().unwrap() = if r.is_err() { State::Refused } else { State::Waiting };
                }
                if !stop.load(Relaxed) {
                    std::thread::park_timeout(Duration::from_millis(700));
                }
            }
            if let Some(h) = first {
                let _ = windows::Win32::System::Threading::AvRevertMmThreadCharacteristics(h);
            }
            CoUninitialize();
        }
    }
    /// Tient le volume du lecteur, et le rend quoi qu'il arrive.
    struct Hold {
        k: Vec<ISimpleAudioVolume>,
        base: f32,
    }
    impl Hold {
        fn take(pid: u32, k: Vec<ISimpleAudioVolume>) -> Option<Self> {
            HELD.store(true, Relaxed);
            // `duck` rend d'abord ce qu'il avait baissé.
            for _ in 0..60 {
                if !LOWERED.load(Relaxed) {
                    break;
                }
                std::thread::sleep(Duration::from_millis(20));
            }
            // SAFETY : lecture simple.
            let now = unsafe { k[0].GetMasterVolume() }.unwrap_or(1.0);
            let base = if now <= TINY * 2.0 { left().unwrap_or(1.0) } else { now };
            let me = Self { k, base };
            // Sans trace écrite, un arrêt brutal laisserait la musique muette : on n'y touche pas.
            crate::config::write_atomic(&trace(), &serde_json::to_string(&Trace { base }).ok()?).ok()?;
            if crate::player_app::exe_of(pid) == "spotify.exe" {
                if let Ok(exe) = std::env::current_exe() {
                    let _ = crate::soloist::hidden(std::process::Command::new(exe).args(["--rends-le-son", &std::process::id().to_string()])).spawn();
                }
            }
            turn(&me.k, TINY).then_some(me)
        }
    }
    impl Drop for Hold {
        fn drop(&mut self) {
            if turn(&self.k, self.base) {
                let _ = std::fs::remove_file(trace());
            }
            HELD.store(false, Relaxed);
        }
    }
    struct Mem(*mut WAVEFORMATEX);
    impl Drop for Mem {
        fn drop(&mut self) {
            // SAFETY : donné par `GetMixFormat`, rendu une fois.
            unsafe { CoTaskMemFree(Some(self.0.cast())) };
        }
    }

    fn play(pid: u32, want: &Mutex<[f32; 10]>, state: &Mutex<State>, stop: &AtomicBool) -> Result<()> {
        let empty = windows::core::Error::empty;
        let (device, k) = knobs(pid).ok_or_else(empty)?;
        // SAFETY : les deux flux ont le même format, celui de la sortie ; chaque tampon est rendu avant le suivant.
        unsafe {
            let out: IAudioClient = device.Activate(CLSCTX_ALL, None)?;
            let format = Mem(out.GetMixFormat()?);
            let (rate, n, bits, size) = { let f = format.0; ((*f).nSamplesPerSec, (*f).nChannels as usize, (*f).wBitsPerSample, (*f).nBlockAlign as usize) };
            // Le mélangeur de Windows travaille toujours en `f32` ; sinon, on laisse le son tranquille.
            if bits != 32 || size != n * 4 || n == 0 {
                return Err(empty());
            }
            let flags = AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY;
            let ear = crate::pulse::win::client(pid)?;
            ear.Initialize(AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_LOOPBACK | flags, 2_000_000, 0, format.0, None)?;
            let sound: IAudioCaptureClient = ear.GetService()?;
            out.Initialize(AUDCLNT_SHAREMODE_SHARED, flags, 1_000_000, 0, format.0, None)?;
            let mouth: IAudioRenderClient = out.GetService()?;
            let room = out.GetBufferSize()?;
            let ms = |v: usize| rate as usize * n * v / 1000;
            ear.Start()?;
            let Some(mut hold) = Hold::take(pid, k) else { return Err(empty()) };
            out.Start()?;
            *state.lock().unwrap() = State::On;

            let mut chain = Chain::new(rate as f32, n);
            let mut ring: VecDeque<f32> = VecDeque::with_capacity(ms(300));
            let (mut block, mut fade, mut flowing) = (vec![], 0.0f32, false);
            // Windows met un instant à baisser le lecteur : ce qui arrive d'ici là serait dix mille fois trop fort.
            let (mut deaf, mut looked, mut heard) = (Instant::now() + Duration::from_millis(150), Instant::now(), Instant::now());
            // Réserve de son, en millisecondes : elle grandit si le PC n'a pas suivi une fois.
            let mut spare = 25usize;
            let mut ending: Option<Instant> = None;
            let r = loop {
                if ending.is_none() && stop.load(Relaxed) {
                    ending = Some(Instant::now());
                }
                if ending.is_some_and(|t| t.elapsed() > Duration::from_millis(70)) {
                    break Ok(());
                }
                let step = (|| -> Result<()> {
                    while sound.GetNextPacketSize()? > 0 {
                        let (mut data, mut frames, mut f) = (std::ptr::null_mut(), 0, 0);
                        sound.GetBuffer(&mut data, &mut frames, &mut f, None, None)?;
                        block.clear();
                        if f & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0 || data.is_null() {
                            block.resize(frames as usize * n, 0.0f32);
                        } else {
                            block.extend((0..frames as usize * n).map(|i| data.cast::<f32>().add(i).read_unaligned()));
                        }
                        sound.ReleaseBuffer(frames)?;
                        let top = block.iter().fold(0.0f32, |t, v| t.max(v.abs()));
                        if top > 0.0 {
                            heard = Instant::now();
                        }
                        // Le lecteur ne peut pas dépasser ce volume : s'il le fait, quelqu'un vient de le remonter.
                        if !(top <= TINY * 1.5) {
                            deaf = Instant::now() + Duration::from_millis(150);
                            looked = Instant::now() - Duration::from_secs(1);
                        }
                        if Instant::now() < deaf {
                            block.fill(0.0);
                            fade = 0.0;
                        }
                        let gains = *want.lock().unwrap();
                        let to = hold.base * f32::from_bits(DUCKED.load(Relaxed));
                        for part in block.chunks_mut(ms(10).max(n)) {
                            part.iter_mut().for_each(|v| *v /= TINY);
                            chain.run(part, &gains);
                            let (from, end) = (fade, if ending.is_some() { 0.0 } else { (fade + part.len() as f32 / ms(120) as f32).min(1.0) });
                            let len = part.len() as f32;
                            for (i, v) in part.iter_mut().enumerate() {
                                *v *= to * (from + (end - from) * i as f32 / len);
                            }
                            fade = end;
                        }
                        ring.extend(&block);
                    }
                    // Trop d'avance : les deux horloges ont glissé, ou le PC a hoqueté.
                    if ring.len() > ms(150) {
                        ring.drain(..ring.len() - ms(spare));
                    }
                    let waiting = out.GetCurrentPadding()?;
                    if flowing && waiting == 0 && ring.is_empty() {
                        flowing = false;
                        if heard.elapsed() < Duration::from_millis(200) {
                            spare = (spare + 15).min(85);
                        }
                    }
                    flowing |= ring.len() >= ms(spare);
                    let free = room - waiting;
                    // Le moins d'avance possible : le son suit les commandes.
                    let ahead = (rate * (spare as u32 + 15) / 1000).saturating_sub(waiting);
                    let go = (ring.len() / n).min(free.min(ahead) as usize);
                    if flowing && go > 0 {
                        let to = mouth.GetBuffer(go as u32)?.cast::<f32>();
                        for (i, v) in ring.drain(..go * n).enumerate() {
                            to.add(i).write_unaligned(v);
                        }
                        mouth.ReleaseBuffer(go as u32, 0)?;
                    }
                    Ok(())
                })();
                if step.is_err() {
                    // Sortie débranchée ou changée : on rend le volume et on recommence avec la nouvelle.
                    break Ok(());
                }
                if looked.elapsed() > Duration::from_millis(300) {
                    looked = Instant::now();
                    match hold.k[0].GetMasterVolume() {
                        Err(_) => break Ok(()),
                        Ok(v) if v > TINY * 2.0 => {
                            // Le mélangeur de Windows a été touché : c'est le nouveau volume voulu.
                            hold.base = v;
                            let _ = crate::config::write_atomic(&trace(), &serde_json::to_string(&Trace { base: v }).unwrap_or_default());
                            deaf = Instant::now() + Duration::from_millis(150);
                            turn(&hold.k, TINY);
                        }
                        Ok(_) => {}
                    }
                }
                // Le lecteur a pu être relancé, ou jouer maintenant sur une autre sortie.
                if heard.elapsed() > Duration::from_secs(3) {
                    heard = Instant::now();
                    if crate::duck::player_pid() != Some(pid) {
                        break Ok(());
                    }
                }
                std::thread::sleep(Duration::from_millis(4));
            };
            // Le lecteur reprend sa place avant que Waves se taise tout à fait.
            drop(hold);
            let _ = (ear.Stop(), out.Stop());
            r
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Force d'une note après l'égaliseur, par rapport à avant, en décibels.
    fn through(gains: &[f32; 10], freq: f32, loud: f32) -> f32 {
        let rate = 48_000.0;
        let mut c = Chain::new(rate, 2);
        let (mut a, mut b) = (0.0f64, 0.0f64);
        for s in 0..150 {
            let clean: Vec<f32> = (0..480).flat_map(|i| { let v = (TAU * freq * (s * 480 + i) as f32 / rate).sin() * loud; [v, -v] }).collect();
            let mut x = clean.clone();
            c.run(&mut x, gains);
            assert!(x.iter().all(|v| v.is_finite() && v.abs() <= 1.0));
            if s > 80 {
                a += clean.iter().map(|v| f64::from(v * v)).sum::<f64>();
                b += x.iter().map(|v| f64::from(v * v)).sum::<f64>();
            }
        }
        (10.0 * (b / a).log10()) as f32
    }
    #[test]
    fn chaque_bande_fait_ce_qu_elle_dit() {
        for (i, f) in BANDS.iter().enumerate() {
            let mut g = [0.0; 10];
            g[i] = -9.0;
            assert!((response(&g, *f, 48_000.0) + 9.0).abs() < 0.1, "{f}");
            assert!((through(&g, *f, 0.3) + 9.0).abs() < 0.3, "{f} : {}", through(&g, *f, 0.3));
            // Deux octaves plus loin, presque rien ne change.
            let far = if i < 5 { f * 5.0 } else { f / 5.0 };
            assert!(response(&g, far, 48_000.0).abs() < 1.0);
        }
        assert!(through(&[0.0; 10], 440.0, 0.9).abs() < 0.01, "à plat, le son est intact");
    }
    #[test]
    fn ne_sature_jamais() {
        for (_, g) in PRESETS.iter().chain(&[("fort", [MAX; 10])]) {
            for f in [40.0, 100.0, 1000.0, 9000.0] {
                through(g, f, 1.0);
            }
        }
        // La marge et le garde-fou n'écrasent pas une musique à volume normal.
        let g = PRESETS[1].1;
        assert!(through(&g, 62.0, 0.2) > 2.5 && through(&g, 4000.0, 0.2) > -4.5);
    }
    #[test]
    fn reglages_surs() {
        let s = Setting { gains: [f32::NAN, 99.0, -99.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0], ..Default::default() };
        assert_eq!(&s.safe()[..4], &[0.0, 12.0, -12.0, 1.0]);
        assert!(!s.flat() && Setting::default().flat());
        assert!(PRESETS.iter().all(|p| p.1.iter().all(|g| g.abs() <= MAX)) && PRESETS[0].1 == [0.0; 10]);
    }
    /// Un vrai programme joue une note à peine audible : Waves doit la reprendre, la régler et tout rendre.
    #[test]
    #[ignore = "joue un son très faible"]
    #[cfg(all(windows, feature = "capture"))]
    fn regle_le_son_d_un_autre_programme() {
        use std::time::{Duration, Instant};
        use windows::Win32::{Media::Audio::*, System::Com::*};
        let dir = std::env::temp_dir().join(format!("waves-eq-{:08x}", rand::random::<u32>()));
        std::fs::create_dir_all(&dir).unwrap();
        let wav = dir.join("note.wav");
        let (rate, secs) = (48_000u32, 20u32);
        let n = rate * secs * 2;
        let mut b: Vec<u8> = vec![];
        for part in [&b"RIFF"[..], &(36 + n).to_le_bytes(), b"WAVEfmt ", &16u32.to_le_bytes(), &1u16.to_le_bytes(), &1u16.to_le_bytes(), &rate.to_le_bytes(), &(rate * 2).to_le_bytes(), &2u16.to_le_bytes(), &16u16.to_le_bytes(), b"data", &n.to_le_bytes()] {
            b.extend_from_slice(part);
        }
        for i in 0..rate * secs {
            b.extend_from_slice(&(((TAU * 250.0 * i as f32 / rate as f32).sin() * 160.0) as i16).to_le_bytes());
        }
        std::fs::write(&wav, b).unwrap();
        // SAFETY : cet essai est lancé seul.
        unsafe {
            std::env::set_var("WAVES_LECTEUR", "powershell.exe");
            std::env::set_var("WAVES_DATA", &dir);
            CoInitializeEx(None, COINIT_MULTITHREADED).ok().unwrap();
        }
        let mut child = std::process::Command::new("powershell").args(["-NoProfile", "-Command", &format!("(New-Object Media.SoundPlayer '{}').PlaySync()", wav.display())]).spawn().unwrap();
        let pid = (0..60).find_map(|_| { std::thread::sleep(Duration::from_millis(100)); crate::duck::player_pid() }).expect("lecteur");
        // Force du son d'un programme, et plus grand silence entre deux paquets sonores.
        let hear = |pid: u32, ms: u64| -> (f32, usize) {
            unsafe {
                let f = WAVEFORMATEX { wFormatTag: 3, nChannels: 2, nSamplesPerSec: 48000, nAvgBytesPerSec: 48000 * 8, nBlockAlign: 8, wBitsPerSample: 32, cbSize: 0 };
                let a = crate::pulse::win::client(pid).unwrap();
                a.Initialize(AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_LOOPBACK | AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY, 2_000_000, 0, &f, None).unwrap();
                let c: IAudioCaptureClient = a.GetService().unwrap();
                a.Start().unwrap();
                let (start, mut all) = (Instant::now(), vec![]);
                while start.elapsed() < Duration::from_millis(ms) {
                    while c.GetNextPacketSize().unwrap() > 0 {
                        let (mut p, mut n, mut fl) = (std::ptr::null_mut(), 0, 0);
                        c.GetBuffer(&mut p, &mut n, &mut fl, None, None).unwrap();
                        all.extend((0..n as usize).map(|i| if fl & 2 != 0 { 0.0 } else { p.cast::<f32>().add(i * 2).read() }));
                        c.ReleaseBuffer(n).unwrap();
                    }
                    std::thread::sleep(Duration::from_millis(5));
                }
                let all = &all[all.len().min(9600)..];
                let rms = (all.iter().map(|v| v * v).sum::<f32>() / all.len().max(1) as f32).sqrt();
                let (mut hole, mut worst) = (0, 0);
                for v in all { hole = if v.abs() < rms * 0.05 { hole + 1 } else { 0 }; worst = worst.max(hole); }
                (rms, worst)
            }
        };
        // Windows retient le volume de chaque programme : l'essai part de 100 % et y revient.
        win::set_for_test(pid, 1.0);
        let before = hear(pid, 1200).0;
        let mut g = [0.0; 10];
        g[3] = -9.0;
        let start = Instant::now();
        let e = Eq::start(g);
        while e.state() != State::On && start.elapsed() < Duration::from_secs(3) { std::thread::sleep(Duration::from_millis(5)); }
        println!("en marche apres {} ms", start.elapsed().as_millis());
        std::thread::sleep(Duration::from_millis(500));
        let (low, (after, hole)) = (hear(pid, 700).0, hear(std::process::id(), 2500));
        println!("avant {before:e}, lecteur {low:e}, apres {after:e} : {:.2} dB, trou {hole}", 20.0 * (after / before).log10());
        assert!(dir.join("volume-egaliseur.json").is_file());
        e.set([0.0; 10]);
        std::thread::sleep(Duration::from_millis(400));
        let (flat, h2) = hear(std::process::id(), 1500);
        println!("a plat : {:.2} dB, trou {h2}", 20.0 * (flat / before).log10());
        // Une voix sur Discord : c'est l'égaliseur qui baisse, `duck` ne touche plus au lecteur.
        let d = crate::duck::Duck::start();
        d.set(true, 35);
        std::thread::sleep(Duration::from_millis(900));
        let still = hear(pid, 600).0 / before;
        drop(d);
        duck(0.35);
        std::thread::sleep(Duration::from_millis(200));
        let voice = hear(std::process::id(), 700).0 / before;
        duck(1.0);
        println!("voix : lecteur {still:e}, entendu {voice:.3}");
        let t = Instant::now();
        drop(e);
        println!("rendu en {} ms", t.elapsed().as_millis());
        let back = hear(pid, 900).0;
        println!("rendu : {:.2} dB", 20.0 * (back / before).log10());
        // Arrêt brutal : le lecteur est resté presque muet, avec la trace de son vrai volume.
        win::break_for_test(pid, 0.8);
        let broken = hear(pid, 500).0 / before;
        mend();
        std::thread::sleep(Duration::from_millis(900));
        let fixed = hear(pid, 600).0 / before;
        println!("apres un arret brutal : {fixed:.3}");
        win::set_for_test(pid, 1.0);
        std::thread::sleep(Duration::from_millis(200));
        let _ = child.kill();
        let _ = child.wait();
        let clean = !dir.join("volume-egaliseur.json").exists() && !HELD.load(Relaxed);
        let _ = std::fs::remove_dir_all(&dir);
        assert!((still - TINY).abs() < TINY * 0.1 && (voice - 0.35).abs() < 0.02);
        assert!(broken < TINY * 2.0 && (fixed - 0.8).abs() < 0.03);
        assert!(clean && (low / before - TINY).abs() < TINY * 0.1);
        assert!((20.0 * (after / before).log10() + 9.0).abs() < 0.5 && (20.0 * (flat / before).log10()).abs() < 0.3 && (back / before - 1.0).abs() < 0.03);
        assert!(hole < 100 && h2 < 100, "coupures : {hole} {h2}");
    }
}
