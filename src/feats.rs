//! Succès : les gestes faits dans Waves, et deux rangs qui montent par étapes avec l'écoute.
//!
//! Tout est compté et gardé sur ce PC, dans un seul fichier que l'utilisateur peut effacer. Seule
//! l'écoute réelle compte : ni pause, ni son coupé, ni PC laissé seul, ni titre en boucle. Le nom des
//! titres n'est jamais gardé.
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, VecDeque};
use std::path::PathBuf;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Tier {
    Bronze,
    Silver,
    Gold,
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Feat {
    pub id: &'static str,
    pub name: &'static str,
    /// Comment l'avoir.
    pub how: &'static str,
    pub tier: Tier,
    /// Caché tant qu'il n'est pas obtenu.
    pub secret: bool,
}
const fn f(id: &'static str, name: &'static str, how: &'static str, tier: Tier) -> Feat {
    Feat { id, name, how, tier, secret: false }
}
const fn s(id: &'static str, name: &'static str, how: &'static str, tier: Tier) -> Feat {
    Feat { id, name, how, tier, secret: true }
}
use Tier::{Bronze as B, Gold as G, Silver as A};
pub const ALL: [Feat; 25] = [
    f("vague", "Première vague", "Ouvrir Waves", B),
    f("coeur", "Coup de cœur", "Liker un titre depuis Waves", B),
    f("range", "Bien rangé", "Ajouter un titre à une playlist", B),
    f("grand", "Grand écran", "Ouvrir la lecture en plein écran", B),
    f("mini", "Toujours là", "Passer Waves en capsule", B),
    f("reprise", "Où en étais-je ?", "Reprendre la musique de la dernière fois", B),
    f("journal", "Bien informé", "Lire l'update log", B),
    f("lien", "Merci du partage", "Ouvrir un lien Spotify collé", B),
    f("mesure", "Sur mesure", "Changer la couleur de la capsule", A),
    f("ordre", "Tout est à sa place", "Ranger ses playlists à la souris", A),
    f("creer", "Compilateur", "Créer une playlist depuis Waves", A),
    f("jeu", "Prêt à jouer", "Associer une playlist à un jeu", A),
    f("karaoke", "Karaoké", "Cliquer sur une ligne de paroles", A),
    f("discord", "En direct", "Montrer sa musique sur Discord", A),
    f("jour", "À la page", "Installer une mise à jour", A),
    f("cameleon", "Caméléon", "Essayer cinq thèmes différents", A),
    f("curieux", "Curieux", "Visiter toutes les pages des Paramètres", A),
    f("artiste", "Artiste", "Créer son propre thème", G),
    f("detective", "Détective", "Retrouver et ranger la musique d'une vidéo", G),
    f("veille", "Ne pas déranger", "Laisser l'écran de veille s'ouvrir tout seul", G),
    s("nuit", "Noctambule", "Écouter de la musique entre 3 h et 5 h du matin", A),
    s("indecis", "Indécis", "Passer dix titres en vingt secondes", B),
    s("minuit", "Minuit pile", "Écouter de la musique à minuit", G),
    s("noel", "Joyeux Noël", "Écouter de la musique le 24 ou le 25 décembre", G),
    s("silence", "Le son du silence", "Laisser jouer une minute avec le son coupé", B),
];

pub const RANKS: [&str; 6] = ["Bronze", "Argent", "Or", "Platine", "Diamant", "Légende"];
pub const STAGES: usize = 3;
const N: usize = RANKS.len() * STAGES;
/// Heures d'écoute, puis titres écoutés, pour chaque étape.
const HOURS: [u32; N] = [1, 3, 6, 10, 18, 30, 45, 65, 90, 120, 160, 210, 270, 340, 420, 500, 600, 720];
const TRACKS: [u32; N] = [10, 25, 50, 100, 175, 250, 400, 600, 800, 1000, 1400, 1800, 2300, 2900, 3500, 4200, 5000, 6000];

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Ladder {
    Time,
    Tracks,
}
impl Ladder {
    pub fn name(self) -> &'static str {
        if self == Self::Time { "Temps d'écoute" } else { "Titres écoutés" }
    }
    fn goal(self, i: usize) -> f64 {
        if self == Self::Time { f64::from(HOURS[i]) * 3600.0 } else { f64::from(TRACKS[i]) }
    }
    pub fn goal_text(self, i: usize) -> String {
        self.show(self.goal(i))
    }
    /// Étapes franchies, de 0 à 18.
    pub fn step(self, v: f64) -> usize {
        (0..N).take_while(|i| v >= self.goal(*i)).count()
    }
    /// Prochaine étape et chemin fait depuis la précédente, de 0 à 1. `None` : tout est franchi.
    pub fn next(self, v: f64) -> Option<(f64, f32)> {
        let n = self.step(v);
        let to = (n < N).then(|| self.goal(n))?;
        let from = if n == 0 { 0.0 } else { self.goal(n - 1) };
        Some((to, ((v - from) / (to - from)) as f32))
    }
    pub fn show(self, v: f64) -> String {
        if self == Self::Tracks {
            return format!("{v:.0}");
        }
        let m = (v / 60.0) as u64;
        if m < 60 { format!("{m} min") } else if m % 60 == 0 { format!("{} h", m / 60) } else { format!("{} h {:02}", m / 60, m % 60) }
    }
}
/// « Argent II », et la place du rang dans `RANKS`. `None` avant la première étape.
pub fn rank(step: usize) -> Option<(String, usize)> {
    let i = step.checked_sub(1)?;
    let r = (i / STAGES).min(RANKS.len() - 1);
    Some((format!("{} {}", RANKS[r], ["I", "II", "III"][i % STAGES]), r))
}

/// Ce qui vient d'être gagné, à annoncer.
#[derive(Clone, PartialEq, Debug)]
pub enum Won {
    Feat(Feat),
    Rank(Ladder, usize),
}

#[derive(Serialize, Deserialize, Default, Clone)]
#[serde(default)]
struct Saved {
    secs: f64,
    tracks: u32,
    /// Étapes déjà annoncées.
    time_step: usize,
    track_step: usize,
    /// Succès obtenus, et leur date.
    done: BTreeMap<String, String>,
    /// Pour « Caméléon » et « Curieux ».
    themes: Vec<String>,
    pages: u16,
}
pub struct Feats {
    saved: Saved,
    pub queue: VecDeque<Won>,
    dirty: bool,
    written: Instant,
    last: Instant,
    /// Titre en cours, temps vraiment écouté, et s'il a déjà compté.
    current: (String, f64, bool),
    /// Derniers titres comptés, en mémoire seulement : une boucle ne compte qu'une fois.
    recent: VecDeque<String>,
    skips: VecDeque<Instant>,
    muted: f64,
}
/// Ce qui se passe en ce moment.
pub struct Heard<'a> {
    pub uri: &'a str,
    pub duration_ms: u64,
    pub playing: bool,
    pub volume: u8,
    /// Quelqu'un est là : un geste récent, ou une app en plein écran.
    pub present: bool,
}
#[derive(Clone, Copy)]
pub struct When {
    pub day: u16,
    pub month: u16,
    pub year: u16,
    pub hour: u16,
    pub minute: u16,
}
impl When {
    fn date(self) -> String {
        const M: [&str; 12] = ["janvier", "février", "mars", "avril", "mai", "juin", "juillet", "août", "septembre", "octobre", "novembre", "décembre"];
        format!("{} {} {}", if self.day == 1 { "1er".into() } else { self.day.to_string() }, M[(self.month as usize).clamp(1, 12) - 1], self.year)
    }
}
#[cfg(windows)]
pub fn now() -> When {
    // SAFETY : la structure est faite d'entiers, et Windows la remplit.
    let t = unsafe {
        let mut t = std::mem::zeroed();
        windows_sys::Win32::System::SystemInformation::GetLocalTime(&mut t);
        t
    };
    When { day: t.wDay, month: t.wMonth, year: t.wYear, hour: t.wHour, minute: t.wMinute }
}
#[cfg(not(windows))]
pub fn now() -> When {
    When { day: 1, month: 1, year: 2026, hour: 12, minute: 0 }
}
fn path() -> PathBuf {
    crate::config::data_dir().join("succes.json")
}

impl Feats {
    pub fn load() -> Self {
        Self::with(std::fs::read_to_string(path()).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default())
    }
    fn with(saved: Saved) -> Self {
        Self { saved, queue: VecDeque::new(), dirty: false, written: Instant::now(), last: Instant::now(), current: Default::default(), recent: VecDeque::new(), skips: VecDeque::new(), muted: 0.0 }
    }
    pub fn save(&mut self) {
        if std::mem::take(&mut self.dirty) {
            self.written = Instant::now();
            if let Ok(t) = serde_json::to_string(&self.saved) {
                let _ = crate::config::write_atomic(&path(), &t);
            }
        }
    }
    pub fn reset(&mut self) {
        *self = Self::with(Saved::default());
        let _ = std::fs::remove_file(path());
    }
    pub fn date(&self, id: &str) -> Option<&str> {
        self.saved.done.get(id).map(String::as_str)
    }
    pub fn count(&self) -> usize {
        ALL.iter().filter(|f| self.saved.done.contains_key(f.id)).count()
    }
    pub fn value(&self, l: Ladder) -> f64 {
        if l == Ladder::Time { self.saved.secs } else { f64::from(self.saved.tracks) }
    }
    pub fn win(&mut self, id: &str) {
        self.win_at(id, now());
    }
    fn win_at(&mut self, id: &str, when: When) {
        let Some(f) = ALL.iter().find(|f| f.id == id).filter(|_| !self.saved.done.contains_key(id)) else { return };
        self.saved.done.insert(id.into(), when.date());
        self.queue.push_back(Won::Feat(*f));
        self.dirty = true;
    }
    pub fn theme(&mut self, name: &str) {
        if self.saved.themes.len() < 5 && !self.saved.themes.iter().any(|t| t == name) {
            self.saved.themes.push(name.into());
            self.dirty = true;
            if self.saved.themes.len() == 5 {
                self.win("cameleon");
            }
        }
    }
    pub fn page(&mut self, i: usize, all: usize) {
        let new = self.saved.pages | 1 << i;
        if new != self.saved.pages {
            (self.saved.pages, self.dirty) = (new, true);
        }
        if new.count_ones() as usize >= all {
            self.win("curieux");
        }
    }
    /// Un « suivant » de plus.
    pub fn skipped(&mut self) {
        self.skips.push_back(Instant::now());
        while self.skips.front().is_some_and(|t| t.elapsed() > Duration::from_secs(20)) {
            self.skips.pop_front();
        }
        if self.skips.len() >= 10 {
            self.win("indecis");
        }
    }
    /// À appeler régulièrement. `count` : l'utilisateur accepte que l'écoute soit comptée.
    pub fn tick(&mut self, h: &Heard, count: bool) {
        // Après une mise en veille du PC, le temps passé ne compte pas.
        let dt = self.last.elapsed().as_secs_f64();
        self.last = Instant::now();
        self.listen(h, if dt > 8.0 { 0.0 } else { dt }, now(), count);
        if self.written.elapsed() > Duration::from_secs(30) || !self.queue.is_empty() {
            self.save();
        }
    }
    fn listen(&mut self, h: &Heard, dt: f64, when: When, count: bool) {
        if self.current.0 != h.uri {
            self.current = (h.uri.into(), 0.0, false);
        }
        if !h.playing || h.uri.is_empty() {
            self.muted = 0.0;
            return;
        }
        if h.volume == 0 {
            self.muted += dt;
            if self.muted >= 60.0 {
                self.win_at("silence", when);
            }
            return;
        }
        self.muted = 0.0;
        if !h.present || dt == 0.0 {
            return;
        }
        if (3..5).contains(&when.hour) {
            self.win_at("nuit", when);
        }
        if (when.hour, when.minute) == (0, 0) {
            self.win_at("minuit", when);
        }
        if when.month == 12 && (24..=25).contains(&when.day) {
            self.win_at("noel", when);
        }
        if !count {
            return;
        }
        self.saved.secs += dt;
        self.dirty = true;
        self.current.1 += dt;
        // Trente secondes, ou la moitié d'un titre très court.
        if !self.current.2 && self.current.1 >= (h.duration_ms as f64 / 2000.0).clamp(5.0, 30.0) {
            self.current.2 = true;
            if !self.recent.iter().any(|u| u == h.uri) {
                self.saved.tracks += 1;
                self.recent.push_back(h.uri.into());
                if self.recent.len() > 12 {
                    self.recent.pop_front();
                }
            }
        }
        for l in [Ladder::Time, Ladder::Tracks] {
            let step = l.step(self.value(l));
            let known = if l == Ladder::Time { &mut self.saved.time_step } else { &mut self.saved.track_step };
            if step > *known {
                *known = step;
                self.queue.push_back(Won::Rank(l, step));
            }
        }
    }
    #[cfg(feature = "capture")]
    pub fn pretend(&mut self, hours: f64, tracks: u32) {
        (self.saved.secs, self.saved.tracks) = (hours * 3600.0, tracks);
        (self.saved.time_step, self.saved.track_step) = (Ladder::Time.step(hours * 3600.0), Ladder::Tracks.step(f64::from(tracks)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const NOON: When = When { day: 3, month: 5, year: 2027, hour: 12, minute: 30 };
    fn heard(uri: &str) -> Heard<'_> {
        Heard { uri, duration_ms: 200_000, playing: true, volume: 50, present: true }
    }
    fn play(f: &mut Feats, h: &Heard, secs: u32) {
        for _ in 0..secs {
            f.listen(h, 1.0, NOON, true);
        }
    }
    #[test]
    fn les_rangs_montent_par_etapes() {
        assert!(HOURS.windows(2).chain(TRACKS.windows(2)).all(|w| w[0] < w[1]));
        assert_eq!((rank(0), rank(1).unwrap(), rank(5).unwrap(), rank(18).unwrap()), (None, ("Bronze I".into(), 0), ("Argent II".into(), 1), ("Légende III".into(), 5)));
        let t = Ladder::Time;
        assert_eq!((t.step(3599.0), t.step(3600.0), t.step(1e9)), (0, 1, 18));
        let (to, k) = t.next(2.0 * 3600.0).unwrap();
        assert!(to == 3.0 * 3600.0 && (k - 0.5).abs() < 1e-6 && t.next(1e9).is_none());
        assert_eq!((t.show(59.0 * 60.0), t.show(3600.0), t.show(45_300.0), Ladder::Tracks.show(175.0)), ("59 min".into(), "1 h".into(), "12 h 35".into(), "175".into()));
    }
    #[test]
    fn seule_l_ecoute_reelle_compte() {
        let mut f = Feats::with(Saved::default());
        play(&mut f, &heard("a"), 29);
        assert_eq!((f.saved.tracks, f.saved.secs), (0, 29.0));
        play(&mut f, &heard("a"), 100);
        assert_eq!(f.saved.tracks, 1, "un titre ne compte qu'une fois");
        for off in [Heard { playing: false, ..heard("b") }, Heard { volume: 0, ..heard("b") }, Heard { present: false, ..heard("b") }, heard("")] {
            play(&mut f, &off, 50);
        }
        assert_eq!((f.saved.tracks, f.saved.secs), (1, 129.0));
        // En boucle ou en alternance, il ne compte pas davantage.
        for u in ["b", "a", "b", "a"] {
            play(&mut f, &heard(u), 40);
        }
        assert_eq!(f.saved.tracks, 2);
        f.listen(&heard("z"), 1.0, NOON, false);
        assert_eq!(f.saved.secs, 129.0 + 160.0, "réglage coupé : rien n'est compté");
        assert!(!serde_json::to_string(&f.saved).unwrap().contains("\"a\""), "aucun titre n'est gardé");
    }
    #[test]
    fn chaque_etape_est_annoncee_une_fois() {
        let mut f = Feats::with(Saved { secs: 3590.0, ..Default::default() });
        play(&mut f, &heard("a"), 20);
        assert_eq!(f.queue, [Won::Rank(Ladder::Time, 1)]);
        f.win_at("vague", NOON);
        f.win_at("vague", NOON);
        f.win_at("inconnu", NOON);
        assert_eq!((f.queue.len(), f.count(), f.date("vague")), (2, 1, Some("3 mai 2027")));
        let mut g = Feats::with(serde_json::from_str(&serde_json::to_string(&f.saved).unwrap()).unwrap());
        play(&mut g, &heard("a"), 20);
        assert!(g.queue.is_empty(), "rien n'est annoncé deux fois après un redémarrage");
    }
    #[test]
    fn succes_secrets() {
        let mut f = Feats::with(Saved::default());
        let h = heard("a");
        f.listen(&h, 1.0, When { day: 24, month: 12, hour: 3, ..NOON }, false);
        f.listen(&h, 1.0, When { hour: 0, minute: 0, ..NOON }, false);
        for _ in 0..61 {
            f.listen(&Heard { volume: 0, ..heard("a") }, 1.0, NOON, false);
        }
        for _ in 0..10 {
            f.skipped();
        }
        for id in ["nuit", "noel", "minuit", "silence", "indecis"] {
            assert!(f.date(id).is_some(), "{id}");
        }
        for i in 0..11 {
            f.page(i, 11);
        }
        for t in ["a", "b", "b", "c", "d", "e"] {
            f.theme(t);
        }
        assert!(f.date("curieux").is_some() && f.date("cameleon").is_some());
        let mut ids: Vec<_> = ALL.iter().map(|f| f.id).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), ALL.len());
    }
}
