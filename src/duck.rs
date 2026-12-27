//! Baisse la musique quand quelqu'un parle sur Discord.
//!
//! Windows donne le niveau sonore de chaque programme, sans donner le son : Waves ne lit que ce nombre.
//! Il baisse ensuite le volume du lecteur dans le mélangeur de Windows, sans toucher à celui de Spotify,
//! et le rend exactement comme il était.
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering::Relaxed};
use std::time::Duration;

/// En dessous, c'est le bruit de fond d'un salon ouvert.
const VOICE: f32 = 0.012;
/// Une voix dure ; un simple clic, non.
const SURE: f32 = 0.14;
/// Silence avant de remonter : une phrase a des pauses.
const CALM: f32 = 1.4;

/// Décide quand baisser, et à quelle vitesse.
#[derive(Default)]
struct Voice {
    voiced: f32,
    quiet: f32,
    on: bool,
    k: f32,
}
impl Voice {
    /// Rend le volume à donner, de `low` à 1.
    fn step(&mut self, peak: f32, dt: f32, low: f32) -> f32 {
        if peak > VOICE {
            self.voiced = (self.voiced + dt).min(SURE * 2.0);
            self.quiet = 0.0;
        } else {
            self.voiced = (self.voiced - dt * 0.5).max(0.0);
            self.quiet += dt;
        }
        self.on = if self.on { self.quiet < CALM } else { self.voiced >= SURE };
        self.k = if self.on { (self.k + dt / 0.25).min(1.0) } else { (self.k - dt / 0.9).max(0.0) };
        1.0 - self.k * self.k * (3.0 - 2.0 * self.k) * (1.0 - low)
    }
}
/// Le volume d'un lecteur, tel que l'utilisateur l'a réglé, et celui que Waves a posé.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Level {
    base: f32,
    set: f32,
}
impl Level {
    /// Quelqu'un d'autre a bougé le volume depuis : c'est lui qui a raison.
    fn seen(&mut self, now: f32) {
        if (now - self.set).abs() > 0.015 {
            (self.base, self.set) = (now, now);
        }
    }
}
/// Gardé tant que la musique est baissée : après un arrêt brutal, le volume est rendu au lancement suivant.
#[derive(Serialize, Deserialize)]
struct Trace {
    base: f32,
}
fn trace() -> PathBuf {
    crate::config::data_dir().join("volume-baisse.json")
}

pub struct Duck {
    active: Arc<AtomicBool>,
    low: Arc<AtomicU8>,
    stop: Arc<AtomicBool>,
    thread: Option<std::thread::JoinHandle<()>>,
}
impl Duck {
    pub fn start() -> Self {
        let (active, low, stop) = (Arc::new(AtomicBool::new(false)), Arc::new(AtomicU8::new(35)), Arc::new(AtomicBool::new(false)));
        let (a, l, s) = (active.clone(), low.clone(), stop.clone());
        Self { active, low, stop, thread: std::thread::Builder::new().name("voix".into()).spawn(move || run(&a, &l, &s)).ok() }
    }
    /// `active` : la musique joue sur ce PC. `low` : volume gardé pendant une voix, en %.
    pub fn set(&self, active: bool, low: u8) {
        self.active.store(active, Relaxed);
        self.low.store(low, Relaxed);
    }
}
impl Drop for Duck {
    /// Rend le volume avant de partir.
    fn drop(&mut self) {
        self.stop.store(true, Relaxed);
        if let Some(t) = self.thread.take() {
            t.thread().unpark();
            let _ = t.join();
        }
    }
}

fn names(essay: &str, real: &[&str]) -> Vec<String> {
    #[cfg(feature = "capture")]
    if let Ok(v) = std::env::var(essay) {
        return vec![v.to_lowercase()];
    }
    let _ = essay;
    real.iter().map(|s| s.to_string()).collect()
}

const VOICES: [&str; 3] = ["discord.exe", "discordptb.exe", "discordcanary.exe"];
const PLAYERS: [&str; 2] = ["soloist.exe", "spotify.exe"];

/// Un autre programme fait-il du son en ce moment ? Ni la musique, ni Discord, ni les sons de Windows.
#[cfg(windows)]
pub fn others_play() -> bool {
    use windows::Win32::Media::Audio::{Endpoints::IAudioMeterInformation, *};
    use windows::Win32::System::Com::*;
    use windows::core::Interface;
    let only = std::env::var("WAVES_AUTRE").ok().filter(|_| cfg!(feature = "capture"));
    let look = move || -> Option<bool> {
        // SAFETY : les interfaces de Windows sont créées, utilisées et rendues dans ce seul fil.
        unsafe {
            CoInitializeEx(None, COINIT_MULTITHREADED).ok().ok()?;
            let found = (|| {
                let devices: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()?;
                let all = devices.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE).ok()?;
                let mut meters: Vec<IAudioMeterInformation> = vec![];
                for d in (0..all.GetCount().ok()?).filter_map(|i| all.Item(i).ok()) {
                    let Ok(list) = d.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None).and_then(|m| m.GetSessionEnumerator()) else { continue };
                    for s in (0..list.GetCount().unwrap_or(0)).filter_map(|i| list.GetSession(i).ok()) {
                        let pid = s.cast::<IAudioSessionControl2>().and_then(|c| c.GetProcessId()).unwrap_or(0);
                        let name = crate::player_app::exe_of(pid);
                        let counts = match &only {
                            Some(o) => name == *o,
                            None => pid != 0 && pid != std::process::id() && !name.is_empty() && !VOICES.contains(&name.as_str()) && !PLAYERS.contains(&name.as_str()),
                        };
                        if counts {
                            meters.extend(s.cast().ok());
                        }
                    }
                }
                // Quelques regards : une voix de film a des silences.
                Some((0..5).any(|_| {
                    std::thread::sleep(Duration::from_millis(40));
                    meters.iter().any(|m| m.GetPeakValue().is_ok_and(|v| v > 0.0005))
                }))
            })();
            CoUninitialize();
            found
        }
    };
    std::thread::spawn(look).join().ok().flatten().unwrap_or(false)
}
#[cfg(not(windows))]
pub fn others_play() -> bool {
    false
}

/// Le processus dont sort la musique, s'il a un canal de son ouvert. COM doit être ouvert dans ce fil.
#[cfg(windows)]
pub fn player_pid() -> Option<u32> {
    use windows::Win32::Media::Audio::*;
    use windows::Win32::System::Com::*;
    use windows::core::Interface;
    let players = names("WAVES_LECTEUR", &PLAYERS);
    let mut found: Option<(bool, u32)> = None;
    // SAFETY : les interfaces de Windows sont créées, utilisées et rendues dans ce seul fil.
    unsafe {
        let devices: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()?;
        let all = devices.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE).ok()?;
        for d in (0..all.GetCount().ok()?).filter_map(|i| all.Item(i).ok()) {
            let Ok(list) = d.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None).and_then(|m| m.GetSessionEnumerator()) else { continue };
            for s in (0..list.GetCount().unwrap_or(0)).filter_map(|i| list.GetSession(i).ok()) {
                let pid = s.cast::<IAudioSessionControl2>().and_then(|c| c.GetProcessId()).unwrap_or(0);
                let live = s.GetState().is_ok_and(|s| s == AudioSessionStateActive);
                // Celui qui joue passe avant celui qui attend.
                if pid != 0 && found.is_none_or(|f| live && !f.0) && players.contains(&crate::player_app::exe_of(pid)) {
                    found = Some((live, pid));
                }
            }
        }
    }
    found.map(|f| f.1)
}

#[cfg(windows)]
fn run(active: &AtomicBool, low: &AtomicU8, stop: &AtomicBool) {
    use std::collections::HashMap;
    use std::time::Instant;
    use windows::Win32::Media::Audio::{Endpoints::IAudioMeterInformation, *};
    use windows::Win32::System::Com::*;
    use windows::core::Interface;
    let (voices, players) = (names("WAVES_VOIX", &VOICES), names("WAVES_LECTEUR", &PLAYERS));
    // SAFETY : les interfaces de Windows sont créées, utilisées et rendues dans ce seul fil.
    unsafe {
        if CoInitializeEx(None, COINIT_MULTITHREADED).is_err() {
            return;
        }
        let Ok(devices) = CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL) else { return CoUninitialize() };
        // Les deux listes : niveaux des voix, volumes des lecteurs avec leur processus.
        let find = || -> (Vec<IAudioMeterInformation>, Vec<(u32, ISimpleAudioVolume)>) {
            let (mut v, mut p) = (vec![], vec![]);
            let Ok(all) = devices.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE) else { return (v, p) };
            for d in (0..all.GetCount().unwrap_or(0)).filter_map(|i| all.Item(i).ok()) {
                let Ok(list) = d.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None).and_then(|m| m.GetSessionEnumerator()) else { continue };
                for s in (0..list.GetCount().unwrap_or(0)).filter_map(|i| list.GetSession(i).ok()) {
                    let pid = s.cast::<IAudioSessionControl2>().and_then(|c| c.GetProcessId()).unwrap_or(0);
                    let name = crate::player_app::exe_of(pid);
                    if voices.contains(&name) {
                        v.extend(s.cast().ok());
                    } else if players.contains(&name) {
                        p.extend(s.cast().ok().map(|x| (pid, x)));
                    }
                }
            }
            (v, p)
        };
        let mut left: Option<Trace> = std::fs::read_to_string(trace()).ok().and_then(|t| serde_json::from_str(&t).ok());
        let (mut voice, mut levels, mut looked) = (Voice::default(), HashMap::<u32, Level>::new(), None::<Instant>);
        let (mut ears, mut knobs) = (vec![], vec![]);
        let (mut last, mut marked) = (Instant::now(), left.is_some());
        let mut was_held = false;
        loop {
            let leaving = stop.load(Relaxed);
            // L'égaliseur joue à la place du lecteur : c'est lui qui baisse le son, du même coup de pouce.
            let held = crate::eq::HELD.load(Relaxed);
            if std::mem::replace(&mut was_held, held) && !held {
                levels.clear();
                looked = None;
            }
            let on = active.load(Relaxed) && !leaving;
            // Rien à faire : on dort, sauf s'il reste un volume à rendre.
            if !on && voice.k == 0.0 && left.is_none() {
                if leaving {
                    break;
                }
                std::thread::park_timeout(Duration::from_millis(500));
                (last, looked) = (Instant::now(), None);
                continue;
            }
            if looked.is_none_or(|t| t.elapsed() > Duration::from_secs(2)) {
                (ears, knobs) = find();
                looked = Some(Instant::now());
                for (pid, k) in &knobs {
                    let now = k.GetMasterVolume().unwrap_or(1.0);
                    if let Some(t) = left.take() {
                        // Baissé par un Waves qui n'a pas pu finir.
                        if now < t.base {
                            let _ = k.SetMasterVolume(t.base, std::ptr::null());
                        }
                        let _ = std::fs::remove_file(trace());
                        marked = false;
                    }
                    levels.entry(*pid).or_insert_with(|| { let v = k.GetMasterVolume().unwrap_or(1.0); Level { base: v, set: v } });
                }
                levels.retain(|pid, _| knobs.iter().any(|(p, _)| p == pid));
            }
            let dt = last.elapsed().as_secs_f32().min(0.2);
            last = Instant::now();
            let peak = if on { ears.iter().filter_map(|m| m.GetPeakValue().ok()).fold(0.0, f32::max) } else { 0.0 };
            if leaving {
                voice = Voice::default();
            } else if !on {
                voice.on = false;
                voice.quiet = CALM;
            }
            let gain = if leaving { 1.0 } else { voice.step(peak, dt, f32::from(low.load(Relaxed)) / 100.0) };
            crate::eq::duck(gain);
            for (pid, k) in &knobs {
                let (Some(l), Ok(now)) = (levels.get_mut(pid), k.GetMasterVolume()) else { continue };
                if held {
                    // Ce qui était baissé est rendu une fois, puis on n'y touche plus.
                    if l.set != l.base && (now - l.set).abs() <= 0.015 {
                        let _ = k.SetMasterVolume(l.base, std::ptr::null());
                    }
                    l.set = l.base;
                    continue;
                }
                l.seen(now);
                if gain < 1.0 && !marked {
                    let _ = crate::config::write_atomic(&trace(), &serde_json::to_string(&Trace { base: l.base }).unwrap_or_default());
                    marked = true;
                }
                let to = (l.base * gain).clamp(0.0, 1.0);
                if (to - now).abs() > 0.002 || (gain == 1.0 && to != now) {
                    if k.SetMasterVolume(to, std::ptr::null()).is_ok() {
                        l.set = to;
                    }
                }
            }
            crate::eq::LOWERED.store(levels.values().any(|l| l.set != l.base), Relaxed);
            if (gain == 1.0 || held) && marked && left.is_none() {
                let _ = std::fs::remove_file(trace());
                marked = false;
            }
            if leaving {
                break;
            }
            // Un salon silencieux se surveille sans hâte.
            std::thread::park_timeout(Duration::from_millis(if ears.is_empty() { 400 } else if voice.k > 0.0 && voice.k < 1.0 { 20 } else { 50 }));
        }
        crate::eq::duck(1.0);
        crate::eq::LOWERED.store(false, Relaxed);
        (ears, knobs) = (vec![], vec![]);
        drop((ears, knobs, devices));
        CoUninitialize();
    }
}
#[cfg(not(windows))]
fn run(_: &AtomicBool, _: &AtomicU8, _: &AtomicBool) {}

#[cfg(test)]
mod tests {
    use super::*;
    fn play(v: &mut Voice, peak: f32, secs: f32) -> f32 {
        let mut g = 1.0;
        for _ in 0..(secs / 0.05).round() as u32 {
            g = v.step(peak, 0.05, 0.35);
        }
        g
    }
    #[test]
    fn baisse_pour_une_voix_et_remonte_apres() {
        let mut v = Voice::default();
        assert_eq!(play(&mut v, 0.004, 5.0), 1.0, "le souffle d'un micro ne compte pas");
        assert_eq!(play(&mut v, 0.3, 0.1), 1.0, "un clic non plus");
        play(&mut v, 0.0, 1.0);
        assert!((play(&mut v, 0.2, 0.6) - 0.35).abs() < 1e-4);
        assert!((play(&mut v, 0.0, 1.0) - 0.35).abs() < 1e-4, "une pause dans la phrase ne fait pas remonter");
        play(&mut v, 0.2, 0.2);
        let half = play(&mut v, 0.0, 1.8);
        assert!(half > 0.4 && half < 1.0, "elle remonte en douceur : {half}");
        assert_eq!(play(&mut v, 0.0, 1.5), 1.0);
    }
    #[test]
    fn respecte_un_volume_change_a_la_main() {
        let mut l = Level { base: 0.8, set: 0.28 };
        l.seen(0.285);
        assert_eq!(l, Level { base: 0.8, set: 0.28 });
        l.seen(0.5);
        assert_eq!(l, Level { base: 0.5, set: 0.5 });
    }
}
