//! Commandes à la manette, même pendant un jeu. Les boutons sont lus, jamais retenus au jeu.
//!
//! Xbox et compatibles par XInput ; PlayStation 4 et 5 en lisant leurs messages directement.
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU32, Ordering::Relaxed};

/// Un bouton, par sa place : les deux marques les ont aux mêmes endroits, sous d'autres noms.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum Button {
    South,
    East,
    West,
    North,
    L1,
    R1,
    L2,
    R2,
    L3,
    R3,
    View,
    Menu,
    Up,
    Down,
    Left,
    Right,
}
use Button::*;
pub const BUTTONS: [Button; 16] = [L2, R2, L1, R1, Up, Left, Down, Right, North, West, South, East, L3, R3, View, Menu];
impl Button {
    pub fn bit(self) -> u32 {
        1 << self as u32
    }
    pub fn name(self, look: Look) -> &'static str {
        let (ps, xbox) = match self {
            South => ("Croix", "A"),
            East => ("Rond", "B"),
            West => ("Carré", "X"),
            North => ("Triangle", "Y"),
            L1 => ("L1", "LB"),
            R1 => ("R1", "RB"),
            L2 => ("L2", "LT"),
            R2 => ("R2", "RT"),
            L3 => ("L3", "LS"),
            R3 => ("R3", "RS"),
            View => ("Create", "View"),
            Menu => ("Options", "Menu"),
            Up => ("Haut", "Haut"),
            Down => ("Bas", "Bas"),
            Left => ("Gauche", "Gauche"),
            Right => ("Droite", "Droite"),
        };
        if look == Look::Ps { ps } else { xbox }
    }
}
/// Dessin et noms des boutons.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug)]
pub enum Look {
    Ps,
    Xbox,
}
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Do {
    Toggle,
    Next,
    Previous,
    Louder,
    Quieter,
    Mute,
    Like,
    Shuffle,
    Capsule,
    Full,
}
pub const ALL: [(Do, &str); 10] = [
    (Do::Toggle, "Lecture et pause"),
    (Do::Next, "Titre suivant"),
    (Do::Previous, "Titre précédent"),
    (Do::Louder, "Monter le volume"),
    (Do::Quieter, "Baisser le volume"),
    (Do::Mute, "Couper ou remettre le son"),
    (Do::Like, "Aimer le titre"),
    (Do::Shuffle, "Lecture aléatoire"),
    (Do::Capsule, "Ouvrir ou fermer la capsule"),
    (Do::Full, "Plein écran"),
];
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Setting {
    pub on: bool,
    pub look: Look,
    /// Rien n'est imposé : vide au départ. Un ou plusieurs boutons par action.
    pub binds: Vec<(Do, u32)>,
}
impl Default for Setting {
    fn default() -> Self {
        Self { on: true, look: Look::Ps, binds: vec![] }
    }
}
impl Setting {
    pub fn get(&self, d: Do) -> u32 {
        self.binds.iter().find(|b| b.0 == d).map_or(0, |b| b.1)
    }
    /// Associe ces boutons à l'action. Rend celle qui les avait déjà, et qui les perd.
    pub fn set(&mut self, d: Do, mask: u32) -> Option<Do> {
        let old = self.binds.iter().find(|b| b.1 == mask && b.0 != d).map(|b| b.0).filter(|_| mask != 0);
        self.binds.retain(|b| b.0 != d && Some(b.0) != old);
        if mask != 0 {
            self.binds.push((d, mask));
        }
        old
    }
}

/// Reconnaît les combinaisons dans la suite des boutons tenus.
#[derive(Default)]
pub struct Matcher {
    held: u32,
    /// Reconnue, mais une plus longue commence pareil : on attend de voir.
    waiting: Option<(Do, u32)>,
    /// Volume tenu : l'action, ses boutons, et le temps avant la prochaine fois.
    again: Option<(Do, u32, f32)>,
}
impl Matcher {
    pub fn step(&mut self, now: u32, dt: f32, binds: &[(Do, u32)]) -> Vec<Do> {
        let mut out = vec![];
        let pressed = now & !self.held;
        self.held = now;
        if pressed != 0 {
            // D'autres boutons peuvent être tenus pour le jeu : seule compte la combinaison qui vient d'être complétée.
            let best = binds.iter().filter(|(_, b)| *b != 0 && b & pressed != 0 && b & now == *b).max_by_key(|(_, b)| b.count_ones()).copied();
            if let Some((d, b)) = best {
                self.waiting = None;
                if binds.iter().any(|(_, o)| *o != b && o & b == b) {
                    self.waiting = Some((d, b));
                } else {
                    out.push(d);
                    self.again = matches!(d, Do::Louder | Do::Quieter).then_some((d, b, 0.35));
                }
            }
        }
        if let Some((d, _)) = self.waiting.filter(|(_, b)| now & b != *b) {
            // Relâchée sans avoir grandi : c'était bien la courte.
            self.waiting = None;
            out.push(d);
        }
        if let Some((d, b, left)) = &mut self.again {
            if now & *b != *b {
                self.again = None;
            } else {
                *left -= dt;
                if *left <= 0.0 {
                    *left = 0.11;
                    out.push(*d);
                }
            }
        }
        out
    }
}

/// Boutons tenus d'après un message de manette PlayStation. Sa forme change avec le modèle et le branchement.
fn sony(edge: bool, m: &[u8]) -> Option<u32> {
    // Où commencent les trois octets de boutons, et ceux des gâchettes.
    let at = match (m.first()?, m.len()) {
        (0x31, 12..) if edge => 9,
        (0x01, 20..) if edge => 8,
        (0x11, 12..) if !edge => 7,
        (0x01, 8..) => 5,
        _ => return None,
    };
    let (a, b) = (*m.get(at)?, *m.get(at + 1)?);
    let mut v = 0;
    for (on, k) in [(a & 0x10, West), (a & 0x20, South), (a & 0x40, East), (a & 0x80, North), (b & 0x01, L1), (b & 0x02, R1), (b & 0x04, L2), (b & 0x08, R2), (b & 0x10, View), (b & 0x20, Menu), (b & 0x40, L3), (b & 0x80, R3)] {
        if on != 0 {
            v |= k.bit();
        }
    }
    // La croix est une direction, de 0 (haut) à 7 dans le sens des aiguilles ; 8 : rien.
    let d = a & 0x0f;
    for (on, k) in [(matches!(d, 7 | 0 | 1), Up), (matches!(d, 1..=3), Right), (matches!(d, 3..=5), Down), (matches!(d, 5..=7), Left)] {
        if on {
            v |= k.bit();
        }
    }
    Some(v)
}
/// Boutons tenus d'après XInput.
fn xbox(b: u16, lt: u8, rt: u8) -> u32 {
    let mut v = 0;
    for (m, k) in [(0x1, Up), (0x2, Down), (0x4, Left), (0x8, Right), (0x10, Menu), (0x20, View), (0x40, L3), (0x80, R3), (0x100, L1), (0x200, R1), (0x1000, South), (0x2000, East), (0x4000, West), (0x8000, North)] {
        if b & m != 0 {
            v |= k.bit();
        }
    }
    v | if lt > 90 { L2.bit() } else { 0 } | if rt > 90 { R2.bit() } else { 0 }
}

/// Ce que la manette dit en ce moment, pour la page de réglages.
#[derive(Default)]
pub struct Live {
    pub held: AtomicU32,
    /// 0 : aucune ; 1 : Xbox ; 2 : PlayStation ; 3 : les deux.
    pub kind: AtomicU8,
    /// Les réglages écoutent : les actions attendent.
    pub quiet: AtomicBool,
}
pub struct Pad {
    pub live: Arc<Live>,
    binds: Arc<std::sync::Mutex<Vec<(Do, u32)>>>,
    stop: Arc<AtomicBool>,
}
impl Pad {
    pub fn start(run: impl Fn(Do) + Send + 'static) -> Self {
        let p = Self { live: Default::default(), binds: Default::default(), stop: Default::default() };
        let (l, b, s) = (p.live.clone(), p.binds.clone(), p.stop.clone());
        let _ = std::thread::Builder::new().name("manette".into()).spawn(move || watch(&l, &b, &s, run));
        p
    }
    pub fn set(&self, binds: &[(Do, u32)]) {
        let mut b = self.binds.lock().unwrap();
        if *b != binds {
            *b = binds.to_vec();
        }
    }
}
impl Drop for Pad {
    fn drop(&mut self) {
        self.stop.store(true, Relaxed);
    }
}

#[cfg(not(windows))]
fn watch(_: &Live, _: &std::sync::Mutex<Vec<(Do, u32)>>, _: &AtomicBool, _: impl Fn(Do)) {}
#[cfg(windows)]
fn watch(live: &Live, binds: &std::sync::Mutex<Vec<(Do, u32)>>, stop: &AtomicBool, run: impl Fn(Do)) {
    use std::time::{Duration, Instant};
    use windows_sys::Win32::UI::Input::XboxController::*;
    let mut m = Matcher::default();
    let mut api = None;
    let mut sonys: Vec<(bool, hidapi::HidDevice, u32)> = vec![];
    let mut pads = [false; 4];
    let (mut looked, mut last) = (None::<Instant>, Instant::now());
    while !stop.load(Relaxed) {
        // Chercher une manette coûte cher à Windows : seulement toutes les deux secondes.
        let look = looked.is_none_or(|t| t.elapsed() > Duration::from_secs(2));
        if look {
            looked = Some(Instant::now());
            if sonys.is_empty() {
                if api.is_none() {
                    api = hidapi::HidApi::new().ok();
                }
                if let Some(a) = &mut api {
                    let _ = a.reset_devices().and_then(|_| a.add_devices(0x054c, 0));
                    for d in a.device_list() {
                        let edge = match d.product_id() { 0x05c4 | 0x09cc | 0x0ba0 => false, 0x0ce6 | 0x0df2 => true, _ => continue };
                        // L'interface de jeu, pas celle du son.
                        if (d.usage_page(), d.usage()) == (1, 5) {
                            if let Ok(h) = d.open_device(a) {
                                sonys.push((edge, h, 0));
                            }
                        }
                    }
                }
            }
        }
        let mut now = 0;
        for i in 0..4 {
            if !pads[i] && !look {
                continue;
            }
            // SAFETY : la structure est faite d'entiers, et Windows la remplit.
            unsafe {
                let mut s: XINPUT_STATE = std::mem::zeroed();
                pads[i] = XInputGetState(i as u32, &mut s) == 0;
                if pads[i] {
                    now |= xbox(s.Gamepad.wButtons, s.Gamepad.bLeftTrigger, s.Gamepad.bRightTrigger);
                }
            }
        }
        sonys.retain_mut(|(edge, h, held)| {
            let mut buf = [0u8; 96];
            loop {
                match h.read_timeout(&mut buf, 0) {
                    Ok(0) => return true,
                    Ok(n) => if let Some(v) = sony(*edge, &buf[..n]) { *held = v },
                    Err(_) => return false,
                }
            }
        });
        now |= sonys.iter().fold(0, |a, s| a | s.2);
        live.held.store(now, Relaxed);
        live.kind.store(u8::from(pads.contains(&true)) | u8::from(!sonys.is_empty()) << 1, Relaxed);
        let dt = last.elapsed().as_secs_f32().min(0.1);
        last = Instant::now();
        let quiet = live.quiet.load(Relaxed);
        for d in m.step(now, dt, &binds.lock().unwrap()) {
            if !quiet {
                run(d);
            }
        }
        std::thread::sleep(Duration::from_millis(if live.kind.load(Relaxed) == 0 { 250 } else { 8 }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn feed(m: &mut Matcher, b: &[(Do, u32)], steps: &[u32]) -> Vec<Do> {
        steps.iter().flat_map(|s| m.step(*s, 0.01, b)).collect()
    }
    #[test]
    fn combinaisons_libres() {
        let (a, l, r, v) = (South.bit(), L1.bit(), R1.bit(), View.bit());
        assert!(Setting::default().binds.is_empty(), "rien n'est imposé");
        let b = [(Do::Toggle, v | a), (Do::Next, v | r), (Do::Like, l)];
        let mut m = Matcher::default();
        assert_eq!(feed(&mut m, &b, &[v, v | a, v | a, v, v | r, v, 0]), [Do::Toggle, Do::Next]);
        assert_eq!(feed(&mut m, &b, &[a, a | v, 0]), [Do::Toggle], "dans n'importe quel ordre");
        assert_eq!(feed(&mut m, &b, &[R2.bit(), R2.bit() | v, R2.bit() | v | r, 0]), [Do::Next], "même en tenant une gâchette du jeu");
        assert_eq!(feed(&mut m, &b, &[l, l, 0]), [Do::Like], "un seul bouton suffit");
        assert!(feed(&mut m, &b, &[v, 0, a, 0, r, 0]).is_empty());
    }
    #[test]
    fn la_plus_longue_gagne() {
        let (l, a) = (L1.bit(), South.bit());
        let b = [(Do::Like, l), (Do::Next, l | a)];
        let mut m = Matcher::default();
        assert_eq!(feed(&mut m, &b, &[l, l | a, l, 0]), [Do::Next], "L1 seul attend de voir si A suit");
        assert_eq!(feed(&mut m, &b, &[l, l, 0]), [Do::Like], "relâché sans suite");
    }
    #[test]
    fn le_volume_se_repete() {
        let b = [(Do::Louder, Up.bit()), (Do::Next, Right.bit())];
        let mut m = Matcher::default();
        let n = (0..100).flat_map(|_| m.step(Up.bit(), 0.01, &b)).count();
        assert!((6..=8).contains(&n), "{n} en une seconde");
        m.step(0, 0.01, &b);
        assert_eq!((0..100).flat_map(|_| m.step(Right.bit(), 0.01, &b)).count(), 1);
    }
    #[test]
    fn une_combinaison_n_a_qu_une_action() {
        let mut s = Setting::default();
        assert_eq!(s.set(Do::Next, 3), None);
        assert_eq!(s.set(Do::Like, 3), Some(Do::Next));
        assert_eq!((s.get(Do::Next), s.get(Do::Like)), (0, 3));
        s.set(Do::Like, 0);
        assert!(s.binds.is_empty());
    }
    #[test]
    fn messages_des_manettes() {
        assert_eq!(xbox(0x1000 | 0x20 | 0x1, 0, 200), South.bit() | View.bit() | Up.bit() | R2.bit());
        // Les mêmes boutons (Croix, L1, bas-droite) sous les quatre formes.
        for (edge, len, id, at) in [(false, 64, 0x01, 5), (false, 78, 0x11, 7), (false, 10, 0x01, 5), (true, 64, 0x01, 8), (true, 78, 0x31, 9), (true, 10, 0x01, 5)] {
            let mut m = vec![0x80u8; len];
            m[0] = id;
            (m[at], m[at + 1]) = (0x20 | 3, 0x01);
            assert_eq!(sony(edge, &m), Some(South.bit() | L1.bit() | Down.bit() | Right.bit()), "{edge} {len}");
            m[at] = 8;
            m[at + 1] = 0;
            assert_eq!(sony(edge, &m), Some(0));
        }
        assert!(sony(true, &[]).is_none() && sony(false, &[5, 1, 2]).is_none());
    }
    /// Branche une manette virtuelle (pilote ViGEm) et appuie dessus.
    #[test]
    #[ignore = "demande le pilote ViGEm, et branche une manette virtuelle un instant"]
    #[cfg(windows)]
    fn vraie_combinaison_sur_une_manette_virtuelle() {
        use std::time::Duration;
        use vigem_client::{Client, TargetId, XButtons, XGamepad, Xbox360Wired};
        let Ok(client) = Client::connect() else { panic!("pilote absent") };
        let mut t = Xbox360Wired::new(client, TargetId::XBOX360_WIRED);
        t.plugin().unwrap();
        t.wait_ready().unwrap();
        let (tx, rx) = std::sync::mpsc::channel();
        let p = Pad::start(move |d| tx.send(d).unwrap());
        p.set(&[(Do::Next, View.bit() | R1.bit()), (Do::Like, L3.bit())]);
        let mut press = |b: u16, lt: u8| { t.update(&XGamepad { buttons: XButtons { raw: b }, left_trigger: lt, ..Default::default() }).unwrap(); std::thread::sleep(Duration::from_millis(120)); };
        for _ in 0..40 {
            press(0, 0);
            if p.live.kind.load(Relaxed) == 1 { break; }
        }
        assert_eq!(p.live.kind.load(Relaxed), 1, "manette vue");
        press(0x20, 0);
        press(0x20 | 0x200, 0);
        assert_eq!(p.live.held.load(Relaxed), View.bit() | R1.bit());
        press(0, 0);
        press(0x40, 255);
        press(0, 0);
        p.live.quiet.store(true, Relaxed);
        press(0x40, 0);
        press(0, 0);
        assert_eq!(rx.try_iter().collect::<Vec<_>>(), [Do::Next, Do::Like], "et rien pendant les réglages");
    }
}
