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
    f("curieux", "Curieux", "Ouvrir tous les réglages des Paramètres", A),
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

/// Niveaux d'un prestige, et prestiges possibles.
pub const LEVELS: u32 = 50;
pub const MAX_PRESTIGE: u32 = 6;
const STEADY: u32 = 100;
/// Expérience pour quitter ce niveau. Chaque prestige demande un peu plus que le précédent.
/// À partir du niveau 100, qui n'existe qu'au dernier prestige, le prix ne monte plus : moins de trois heures.
fn cost(level: u32, prestige: u32) -> f64 {
    (100.0 + 14.0 * f64::from(level.min(STEADY))) * (1.0 + 0.15 * f64::from(prestige))
}
/// Tout ce qu'il faut pour aller du niveau 1 au niveau 50.
fn climb(prestige: u32) -> f64 {
    (1..LEVELS).map(|l| cost(l, prestige)).sum()
}
/// Où en est l'utilisateur dans son prestige.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Level {
    pub level: u32,
    /// Expérience gagnée dans ce niveau, et ce qu'il demande.
    pub have: f64,
    pub need: f64,
}
/// Ce qui vient d'être gagné, à annoncer.
#[derive(Clone, PartialEq, Debug)]
pub enum Won {
    Feat(Feat),
    Rank(Ladder, usize),
    Level(u32),
    /// Le niveau 50 est atteint : le prestige suivant est possible.
    Ready(u32),
    /// Tant de jours d'affilée.
    Flame(u32),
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
    /// Les endroits ouverts dans les nouveaux Paramètres.
    zones: u32,
    prestige: u32,
    /// Expérience ajoutée par la flamme, en plus de celle de l'écoute.
    bonus: f64,
    /// Expérience dépensée dans les prestiges passés.
    spent: f64,
    /// Dernier niveau annoncé. `None` : jamais, donc rien à fêter d'un coup.
    level_told: Option<u32>,
    /// Jours d'affilée jusqu'au dernier de `lit`, le record, et les derniers jours allumés.
    streak: u32,
    best_streak: u32,
    lit: Vec<i32>,
    /// Aujourd'hui, et son écoute.
    today: i32,
    today_secs: f64,
    /// Les jours d'avant la flamme ont déjà été repris du bilan.
    adopted: bool,
}
/// Écoute d'un jour qui garde la flamme allumée, en secondes.
pub const DAILY: f64 = 300.0;
/// La série de jours, vue d'aujourd'hui.
#[derive(Clone, PartialEq, Debug)]
pub struct Flame {
    pub days: u32,
    pub best: u32,
    /// Secondes d'écoute à faire aujourd'hui. Zéro : c'est fait.
    pub left: f64,
    /// Les sept derniers jours, aujourd'hui à la fin.
    pub week: [bool; 7],
}
/// Ce que la flamme ajoute aux points de l'écoute : à partir de tant de jours, tant de pour cent.
pub const BOOSTS: [(u32, u32); 5] = [(3, 110), (7, 125), (14, 150), (30, 175), (50, 200)];
/// Le multiplicateur de cette série, en pour cent.
pub fn boost(days: u32) -> u32 {
    BOOSTS.iter().rev().find(|b| days >= b.0).map_or(100, |b| b.1)
}
/// Le palier suivant. `None` : c'est le maximum.
pub fn next_boost(days: u32) -> Option<(u32, u32)> {
    BOOSTS.into_iter().find(|b| b.0 > days)
}
/// « ×1,25 » ou « ×2 ».
pub fn boost_text(percent: u32) -> String {
    let t = format!("{}", f64::from(percent) / 100.0);
    format!("×{}", t.replace('.', ","))
}
/// Un jour où la série se fête : chaque palier, puis chaque centaine et l'année.
fn festive(days: u32) -> bool {
    BOOSTS.iter().any(|b| b.0 == days) || days == 365 || days > 0 && days % 100 == 0
}
pub struct Feats {
    saved: Saved,
    pub queue: VecDeque<Won>,
    dirty: bool,
    /// En démo, rien n'est écrit sur le disque.
    invented: bool,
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
        Self { saved, queue: VecDeque::new(), dirty: false, invented: false, written: Instant::now(), last: Instant::now(), current: Default::default(), recent: VecDeque::new(), skips: VecDeque::new(), muted: 0.0 }
    }
    pub fn save(&mut self) {
        if std::mem::take(&mut self.dirty) && !self.invented {
            self.written = Instant::now();
            if let Ok(t) = serde_json::to_string(&self.saved) {
                let _ = crate::config::write_atomic(&path(), &t);
            }
        }
    }
    pub fn reset(&mut self) {
        // La flamme aussi repart de zéro : elle ne se rallume pas avec les jours du bilan.
        *self = Self::with(Saved { adopted: true, ..Default::default() });
        self.dirty = true;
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
    /// Le plus haut rang atteint, de 0 à 5, par l'une ou l'autre échelle.
    pub fn best_rank(&self) -> Option<usize> {
        [Ladder::Time, Ladder::Tracks].iter().filter_map(|l| rank(l.step(self.value(*l)))).map(|r| r.1).max()
    }
    /// Toute l'expérience gagnée : dix points par minute, vingt-cinq par titre, une prime par succès, et ce qu'ajoute la flamme.
    fn xp(&self) -> f64 {
        let prize: f64 = ALL.iter().filter(|f| self.saved.done.contains_key(f.id)).map(|f| match f.tier { Tier::Bronze => 100.0, Tier::Silver => 250.0, Tier::Gold => 500.0 }).sum();
        self.saved.secs / 6.0 + f64::from(self.saved.tracks) * 25.0 + prize + self.saved.bonus
    }
    /// Reprend une seule fois les jours connus du bilan, sans rien annoncer.
    pub fn adopt(&mut self, days: &[i32]) {
        if !std::mem::replace(&mut self.saved.adopted, true) && self.saved.lit.is_empty() {
            for d in days {
                self.light(*d);
            }
            self.dirty = true;
        }
    }
    /// Ce jour a eu son écoute. Rend la série si elle vient de grandir.
    fn light(&mut self, day: i32) -> Option<u32> {
        let s = &mut self.saved;
        let last = s.lit.last().copied();
        // Déjà compté, ou l'horloge du PC a reculé.
        if last.is_some_and(|l| l >= day) {
            return None;
        }
        s.streak = if last == Some(day - 1) { s.streak + 1 } else { 1 };
        s.best_streak = s.best_streak.max(s.streak);
        s.lit.push(day);
        if s.lit.len() > 7 {
            s.lit.remove(0);
        }
        Some(s.streak)
    }
    pub fn flame(&self) -> Flame {
        let w = now();
        self.flame_at(crate::stats::day_number(i32::from(w.year), u32::from(w.month), u32::from(w.day)))
    }
    fn flame_at(&self, today: i32) -> Flame {
        let s = &self.saved;
        let last = s.lit.last().copied().unwrap_or(i32::MIN);
        let left = if last >= today { 0.0 } else if s.today == today { (DAILY - s.today_secs).max(1.0) } else { DAILY };
        Flame { days: if last >= today - 1 { s.streak } else { 0 }, best: s.best_streak, left, week: std::array::from_fn(|i| s.lit.contains(&(today - 6 + i as i32))) }
    }
    pub fn prestige(&self) -> u32 {
        self.saved.prestige
    }
    pub fn level(&self) -> Level {
        let mut have = (self.xp() - self.saved.spent).max(0.0);
        // Au dernier prestige, plus rien n'arrête les niveaux.
        let free = self.saved.prestige >= MAX_PRESTIGE;
        for level in 1..if free { STEADY } else { LEVELS } {
            let need = cost(level, self.saved.prestige);
            if have < need {
                return Level { level, have, need };
            }
            have -= need;
        }
        if !free {
            return Level { level: LEVELS, have: 1.0, need: 1.0 };
        }
        let need = cost(STEADY, self.saved.prestige);
        let more = (have / need).floor().min(1e6);
        Level { level: STEADY + more as u32, have: (have - more * need).min(need), need }
    }
    pub fn can_prestige(&self) -> bool {
        self.saved.prestige < MAX_PRESTIGE && self.level().level == LEVELS
    }
    /// Repart du niveau 1 ; l'expérience en trop est gardée. Rend le nouveau prestige.
    pub fn go_prestige(&mut self) -> Option<u32> {
        if !self.can_prestige() {
            return None;
        }
        self.saved.spent += climb(self.saved.prestige);
        self.saved.prestige += 1;
        self.saved.level_told = Some(self.level().level);
        self.queue.retain(|w| !matches!(w, Won::Level(_) | Won::Ready(_)));
        self.dirty = true;
        Some(self.saved.prestige)
    }
    /// Ce fond est-il gagné ? Un niveau atteint avant un prestige l'est pour toujours.
    pub fn passes(&self, g: crate::ui::backs::Gate) -> bool {
        use crate::ui::backs::Gate;
        match g {
            Gate::Free => true,
            Gate::Rank(r) => self.best_rank().is_some_and(|b| b >= r),
            Gate::Level(n) => self.saved.prestige > 0 || self.level().level >= n,
            Gate::Prestige(p) => self.saved.prestige >= p,
        }
    }
    /// Annonce les niveaux passés depuis la dernière fois ; un seul message, même pour plusieurs.
    fn tell_level(&mut self) {
        let now = self.level().level;
        match self.saved.level_told {
            Some(old) if now > old => self.queue.push_back(if now == LEVELS && self.saved.prestige < MAX_PRESTIGE { Won::Ready(self.saved.prestige + 1) } else { Won::Level(now) }),
            Some(old) if now == old => return,
            _ => {}
        }
        (self.saved.level_told, self.dirty) = (Some(now), true);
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
        let new = self.saved.zones | 1 << i;
        if new != self.saved.zones {
            (self.saved.zones, self.dirty) = (new, true);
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
        self.tell_level();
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
        let day = crate::stats::day_number(i32::from(when.year), u32::from(when.month), u32::from(when.day));
        if self.saved.today != day {
            (self.saved.today, self.saved.today_secs) = (day, 0.0);
        }
        self.saved.today_secs += dt;
        if self.saved.today_secs >= DAILY {
            if let Some(n) = self.light(day).filter(|n| festive(*n)) {
                self.queue.push_back(Won::Flame(n));
            }
        }
        // La flamme ne multiplie que l'écoute : ni les succès, ni ce qui était déjà gagné.
        let more = f64::from(boost(self.flame_at(day).days) - 100) / 100.0;
        self.saved.bonus += dt / 6.0 * more;
        // Trente secondes, ou la moitié d'un titre très court.
        if !self.current.2 && self.current.1 >= (h.duration_ms as f64 / 2000.0).clamp(5.0, 30.0) {
            self.current.2 = true;
            if !self.recent.iter().any(|u| u == h.uri) {
                self.saved.tracks += 1;
                self.saved.bonus += 25.0 * more;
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
    /// Une flamme inventée pour la démo. Rien n'est écrit.
    pub fn pretend_flame(&mut self, n: u32) {
        self.save();
        self.invented = true;
        let w = now();
        let today = crate::stats::day_number(i32::from(w.year), u32::from(w.month), u32::from(w.day));
        (self.saved.streak, self.saved.best_streak, self.saved.lit) = (n, n.max(19), (0..n.min(6) as i32).rev().map(|i| today - 1 - i).collect());
        (self.saved.today, self.saved.today_secs) = (today, 130.0);
    }
    #[cfg(feature = "capture")]
    pub fn pretend_prestige(&mut self, p: u32) {
        self.saved.prestige = p;
        self.saved.spent = 0.0;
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
        let mut f = Feats::with(Saved::default());
        assert_eq!(f.best_rank(), None);
        (f.saved.secs, f.saved.tracks) = (3600.0, 420);
        assert_eq!(f.best_rank(), Some(2), "l'échelle la plus avancée compte");
        assert_eq!((t.show(59.0 * 60.0), t.show(3600.0), t.show(45_300.0), Ladder::Tracks.show(175.0)), ("59 min".into(), "1 h".into(), "12 h 35".into(), "175".into()));
    }
    #[test]
    fn niveaux_et_prestiges() {
        use crate::ui::backs::Gate;
        let mut f = Feats::with(Saved::default());
        assert_eq!(f.level(), Level { level: 1, have: 0.0, need: 114.0 });
        f.tell_level();
        assert!(f.queue.is_empty(), "le premier niveau ne se fête pas");
        f.saved.secs = 1200.0;
        f.tell_level();
        assert_eq!((f.level().level, f.queue.pop_front()), (2, Some(Won::Level(2))));
        assert!(!f.passes(Gate::Level(5)) && f.passes(Gate::Free) && !f.can_prestige() && f.go_prestige().is_none());
        // Environ vingt heures de musique pour un premier prestige.
        let hours = climb(0) / (600.0 + 17.0 * 25.0);
        assert!((18.0..26.0).contains(&hours), "{hours}");
        f.saved.secs = (climb(0) + 200.0) * 6.0;
        f.tell_level();
        assert_eq!((f.level().level, f.queue.pop_front(), f.can_prestige()), (50, Some(Won::Ready(1)), true));
        assert_eq!((f.go_prestige(), f.level().level), (Some(1), 2), "l'expérience en trop n'est pas perdue");
        assert!(f.passes(Gate::Prestige(1)) && !f.passes(Gate::Prestige(2)) && f.passes(Gate::Level(30)), "un fond gagné le reste");
        for p in 2..=MAX_PRESTIGE {
            f.saved.secs += climb(p - 1) * 6.0;
            assert_eq!(f.go_prestige(), Some(p));
        }
        // Au-delà du dernier prestige, les niveaux continuent sans fin, un par un.
        let mut last = f.level().level;
        for _ in 0..4000 {
            f.saved.secs += 3600.0;
            let l = f.level();
            assert!(l.level >= last && l.level - last <= 6 && l.have >= 0.0 && l.have < l.need, "{l:?}");
            last = l.level;
        }
        assert!(last > 800 && !f.can_prestige() && f.go_prestige().is_none(), "{last}");
        f.saved.level_told = Some(last);
        f.saved.secs += 5.0 * 3600.0;
        f.queue.clear();
        f.tell_level();
        assert!(matches!(f.queue.pop_front(), Some(Won::Level(n)) if n > last));
        // Ceux qui écoutaient déjà gardent ce temps, sans pluie d'annonces.
        let mut old = Feats::with(Saved { secs: 36_000.0, tracks: 200, ..Default::default() });
        old.tell_level();
        assert!(old.queue.is_empty() && old.level().level > 20);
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
    fn la_flamme_grandit_et_s_eteint() {
        let mut f = Feats::with(Saved::default());
        let day = |d: u16| crate::stats::day_number(2027, 5, u32::from(d));
        let listen = |f: &mut Feats, d: u16, secs: u32| for _ in 0..secs { f.listen(&heard("a"), 1.0, When { day: d, ..NOON }, true) };
        listen(&mut f, 1, 299);
        assert_eq!((f.flame_at(day(1)).days, f.flame_at(day(1)).left), (0, 1.0));
        listen(&mut f, 1, 200);
        assert_eq!((f.flame_at(day(1)).days, f.flame_at(day(1)).left), (1, 0.0));
        listen(&mut f, 2, 400);
        listen(&mut f, 3, 400);
        assert_eq!(f.queue, [Won::Flame(3)], "trois jours, une seule annonce");
        let next = f.flame_at(day(4));
        assert_eq!((next.days, next.left, next.week), (3, DAILY, [false, false, false, true, true, true, false]), "elle tient jusqu'à ce soir");
        assert_eq!(f.flame_at(day(5)).days, 0, "un jour manqué l'éteint");
        listen(&mut f, 5, 300);
        assert_eq!((f.flame_at(day(5)).days, f.flame_at(day(5)).best), (1, 3));
        // Une horloge reculée ne casse rien.
        listen(&mut f, 4, 400);
        assert_eq!(f.flame_at(day(5)).days, 1);
        // Les jours du bilan sont repris une seule fois, en silence.
        let mut g = Feats::with(Saved::default());
        g.adopt(&[day(1), day(3), day(4), day(5), day(6)]);
        g.adopt(&[day(7)]);
        assert_eq!((g.flame_at(day(7)).days, g.flame_at(day(7)).best, g.queue.len()), (4, 4, 0));
    }
    #[test]
    fn la_flamme_multiplie_les_points() {
        assert_eq!([0, 2, 3, 6, 7, 14, 29, 30, 49, 50, 900].map(boost), [100, 100, 110, 110, 125, 150, 150, 175, 175, 200, 200]);
        assert!(BOOSTS.windows(2).all(|w| w[0].0 < w[1].0 && w[0].1 < w[1].1) && BOOSTS[4].1 == 200, "jamais plus de deux fois");
        assert_eq!((next_boost(0), next_boost(14), next_boost(50)), (Some((3, 110)), Some((30, 175)), None));
        assert_eq!((boost_text(110), boost_text(175), boost_text(200)), ("×1,1".into(), "×1,75".into(), "×2".into()));
        let day = |d: u16| crate::stats::day_number(2027, 5, u32::from(d));
        let gain = |days: u16| {
            let mut f = Feats::with(Saved::default());
            (0..days).for_each(|d| _ = f.light(day(2) - i32::from(days - d - 1)));
            play(&mut f, &heard("a"), 60);
            f.xp()
        };
        // Une minute et un titre : 35 points, la veille comptant encore.
        assert!((gain(0) - 35.0).abs() < 1e-6 && (gain(7) - 43.75).abs() < 1e-6 && (gain(60) - 70.0).abs() < 1e-6, "{} {}", gain(7), gain(60));
        // Un jour manqué : retour à la normale, sans rien perdre.
        let mut f = Feats::with(Saved { bonus: 500.0, streak: 60, best_streak: 60, lit: vec![day(1)], ..Default::default() });
        play(&mut f, &heard("a"), 60);
        assert!((f.xp() - 535.0).abs() < 1e-6, "{}", f.xp());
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
