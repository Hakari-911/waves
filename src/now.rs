//! Ce qui joue, quel que soit l'appareil. Un changement de titre s'affiche dès le clic, d'après la file
//! d'attente déjà connue ; Spotify confirme ensuite, ou corrige.
use crate::model::Track;
use std::time::{Duration, Instant};

/// Temps laissé à Spotify pour confirmer. Passé ce délai, son dernier mot l'emporte.
const PATIENCE: Duration = Duration::from_millis(3000);
/// Au-delà, « précédent » reprend le titre du début au lieu de reculer.
const RESTART_MS: u64 = 3000;
/// Calme attendu quand le bon titre arrive avant la fin des sauts.
const SETTLE: Duration = Duration::from_millis(900);
const REMEMBER: usize = 50;
/// Titres gardés prêts de chaque côté.
pub const AROUND: usize = 10;

pub struct Now {
    pub track: Option<Track>,
    pub playing: bool,
    pub ms: f64,
    pub at: Instant,
    pub speed: f64,
    pub volume: u8,
    pub shuffle: bool,
    pub repeat: String,
    pub context: Option<String>,
    pub quality: String,
    pub device: String,
    pub saved: Option<bool>,
    pub queue: Vec<Track>,
    /// Déjà joués, le plus récent d'abord.
    pub previous: Vec<Track>,
    guess: Option<Guess>,
    /// Sauts faits au-delà des titres connus (négatif : en arrière), et leur date.
    owed: (i32, Instant),
    /// Sauts dont le lecteur n'a pas encore donné le résultat.
    pending: u32,
}
struct Guess {
    uri: String,
    until: Instant,
    /// Dernier titre annoncé par le lecteur.
    real: Option<Track>,
}
#[derive(Debug, PartialEq)]
pub enum Heard {
    /// Rien de nouveau.
    Same,
    /// Le lecteur parle encore d'un titre déjà passé.
    Wait,
    /// Le titre affiché est bien celui qui joue.
    Confirmed,
    Changed,
}
fn put(list: &mut Vec<Track>, t: Track) {
    list.insert(0, t);
    list.truncate(REMEMBER);
}

impl Now {
    pub fn new(volume: u8) -> Self {
        Self { track: None, playing: false, ms: 0.0, at: Instant::now(), speed: 1.0, volume, shuffle: false, repeat: "off".into(), context: None, quality: String::new(), device: String::new(), saved: None, queue: vec![], previous: vec![], guess: None, owed: (0, Instant::now()), pending: 0 }
    }
    pub fn position(&self) -> u64 {
        let run = if self.playing { self.at.elapsed().as_secs_f64() * 1000.0 * self.speed } else { 0.0 };
        let max = self.track.as_ref().map_or(0, |t| t.duration_ms) as f64;
        (self.ms + run).clamp(0.0, max.max(0.0)) as u64
    }
    pub fn anchor(&mut self, ms: f64) {
        (self.ms, self.at) = (ms, Instant::now());
    }
    /// Un titre est affiché sans que le lecteur l'ait encore confirmé.
    pub fn guessing(&self) -> bool {
        self.guess.is_some()
    }
    /// Un titre choisi exprès : l'ancienne file ne dit plus rien de la suite.
    pub fn chosen(&mut self, t: Track) {
        if let Some(old) = self.track.replace(t) {
            put(&mut self.previous, old);
        }
        self.saved = None;
        self.guess = None;
        (self.owed.0, self.pending) = (0, 0);
        self.queue.clear();
    }
    /// Montre tout de suite le titre voisin. `restarts` : « précédent » peut reprendre du début.
    pub fn skip(&mut self, next: bool, restarts: bool) {
        if !next && restarts && self.position() > RESTART_MS {
            return self.anchor(0.0);
        }
        if self.guess.is_none() && self.owed.0 == 0 {
            self.pending = 0;
        }
        self.pending += 1;
        let way = if next { 1 } else { -1 };
        // À la fin d'une liste, il n'y a pas de suite : on n'attend pas toujours.
        if self.owed.1.elapsed() > PATIENCE {
            self.owed.0 = 0;
        }
        if self.owed.0 != 0 || !self.step(next) {
            self.owed = (self.owed.0 + way, Instant::now());
        }
    }
    /// Passe au voisin s'il est connu.
    fn step(&mut self, next: bool) -> bool {
        let (from, to) = if next { (&mut self.queue, &mut self.previous) } else { (&mut self.previous, &mut self.queue) };
        // Suite inconnue ou sans nom : on attend la réponse de Spotify.
        if from.first().is_none_or(|t| t.name.is_empty()) {
            return false;
        }
        let t = from.remove(0);
        let uri = t.uri.clone();
        let old = self.track.replace(t);
        if let Some(o) = &old {
            put(to, o.clone());
        }
        let real = self.guess.take().map_or(old, |g| g.real);
        self.guess = Some(Guess { uri, until: Instant::now() + PATIENCE, real });
        self.saved = None;
        self.anchor(0.0);
        true
    }
    /// La suite est arrivée : rattrape les sauts restés en attente.
    fn catch_up(&mut self) {
        while self.owed.0 != 0 && self.owed.1.elapsed() <= PATIENCE && self.step(self.owed.0 > 0) {
            self.owed.0 -= self.owed.0.signum();
        }
    }
    /// Le lecteur annonce un titre.
    pub fn heard(&mut self, mut t: Track) -> Heard {
        if let Some(g) = &mut self.guess {
            if g.real.as_ref().is_none_or(|r| r.uri != t.uri) {
                self.pending = self.pending.saturating_sub(1);
                // Le lecteur avance vers le titre affiché : on lui laisse le temps d'arriver.
                g.until = Instant::now() + PATIENCE;
            }
            let arrived = g.uri == t.uri;
            if arrived && self.pending > 0 {
                // Bon titre, mais d'autres sauts suivent peut-être : un aller-retour repasse au même endroit.
                g.until = g.until.min(Instant::now() + SETTLE);
            }
            if (!arrived || self.pending > 0) && Instant::now() < g.until {
                g.real = Some(t);
                return Heard::Wait;
            }
            (self.guess, self.pending) = (None, 0);
            if arrived {
                self.keep_cover(&mut t);
                self.track = Some(t);
                return Heard::Confirmed;
            }
        }
        if self.track.as_ref().is_some_and(|x| x.uri == t.uri) {
            return Heard::Same;
        }
        if self.queue.first().is_some_and(|q| q.uri == t.uri) {
            self.queue.remove(0);
        }
        if let Some(old) = self.track.replace(t) {
            put(&mut self.previous, old);
        }
        self.saved = None;
        // C'est un des sauts en attente qui vient d'aboutir.
        self.owed.0 -= self.owed.0.signum();
        self.pending = self.pending.saturating_sub(1);
        Heard::Changed
    }
    /// Sans confirmation à temps, le dernier titre annoncé l'emporte. Rend celui-ci s'il remplace celui à l'écran.
    pub fn expired(&mut self) -> Option<Option<Track>> {
        self.guess.as_ref().filter(|g| Instant::now() >= g.until)?;
        (self.owed.0, self.pending) = (0, 0);
        let real = self.guess.take()?.real?;
        if self.track.as_ref().is_some_and(|t| t.uri == real.uri) {
            return Some(None);
        }
        self.track = Some(real.clone());
        self.saved = None;
        Some(Some(real))
    }
    /// Détails arrivés plus tard, pour tous les endroits où ce titre est affiché.
    pub fn fill(&mut self, full: &Track) {
        if self.track.as_ref().is_some_and(|t| t.uri == full.uri) {
            // La même image sous une autre adresse serait rechargée sous les yeux de l'utilisateur.
            let mut new = full.clone();
            self.keep_cover(&mut new);
            self.track = Some(new);
        }
        for t in self.queue.iter_mut().chain(&mut self.previous).filter(|t| t.uri == full.uri && t.cover.large.is_none()) {
            *t = full.clone();
        }
    }
    fn keep_cover(&self, t: &mut Track) {
        if let Some(old) = self.track.as_ref().filter(|o| o.uri == t.uri && o.cover.large.is_some()) {
            let full = old.cover.full.clone().or(t.cover.full.take());
            t.cover = old.cover.clone();
            t.cover.full = full;
        }
    }
    /// Un ordre vient de partir : le délai compte à partir de là.
    pub fn sent(&mut self) {
        if let Some(g) = &mut self.guess {
            g.until = Instant::now() + PATIENCE;
        }
    }
    /// Adopte une file, à condition qu'elle parle du titre affiché. `current` : le titre en cours quand
    /// elle a été faite, s'il est connu. Faux : elle est en retard et n'a pas servi.
    pub fn follow(&mut self, current: Option<&str>, next: Vec<Track>, previous: Option<Vec<Track>>) -> bool {
        let Some(shown) = self.track.as_ref().map(|t| t.uri.clone()) else {
            self.queue = next;
            return true;
        };
        if current == Some(shown.as_str()) || (current.is_none() && self.guess.is_none() && next.first().is_none_or(|t| t.uri != shown)) {
            self.queue = next;
            if let Some(p) = previous {
                self.previous = p;
            }
            self.catch_up();
            return true;
        }
        // Faite avant nos derniers sauts : la suite commence après le titre affiché.
        let Some(at) = next.iter().position(|t| t.uri == shown) else { return false };
        self.queue = next.into_iter().skip(at + 1).collect();
        self.catch_up();
        true
    }
    /// L'ancien titre est-il maintenant devant nous (on a reculé) ou derrière ? `None` si on ne sait pas.
    pub fn went_back(&self, old: &str) -> Option<bool> {
        let at = |l: &[Track]| l.iter().position(|t| t.uri == old);
        match (at(&self.queue), at(&self.previous)) {
            (Some(q), Some(p)) if q != p => Some(q < p),
            (Some(_), None) => Some(true),
            (None, Some(_)) => Some(false),
            _ => None,
        }
    }
    /// Titres qu'un clic peut amener à l'écran, du plus proche au plus lointain.
    pub fn neighbours(&self) -> impl DoubleEndedIterator<Item = &Track> {
        (0..AROUND).flat_map(|i| [self.queue.get(i), self.previous.get(i)]).flatten()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Cover;
    fn t(n: &str) -> Track {
        let c = |s: &str| Some(format!("https://c/{n}/{s}"));
        Track { uri: format!("spotify:track:{n}"), id: n.into(), name: n.into(), duration_ms: 200_000, cover: Cover { small: c("s"), large: c("l"), full: c("f") }, ..Default::default() }
    }
    fn now() -> Now {
        let mut n = Now::new(50);
        (n.track, n.queue, n.previous) = (Some(t("a")), vec![t("b"), t("c"), t("d")], vec![t("z")]);
        n
    }
    fn shown(n: &Now) -> &str {
        n.track.as_ref().map_or("", |t| &t.id)
    }
    #[test]
    fn sait_dans_quel_sens_on_va() {
        let mut n = now();
        for next in [true, true, false, true, false, false] {
            let old = n.track.clone().unwrap().uri;
            n.skip(next, false);
            assert_eq!(n.went_back(&old), Some(!next));
        }
        // Fin naturelle d'un titre : le lecteur annonce le suivant.
        let old = n.track.clone().unwrap().uri;
        let t = n.queue[0].clone();
        n.guess = None;
        assert!(matches!(n.heard(t), Heard::Changed));
        assert_eq!(n.went_back(&old), Some(false));
        assert_eq!(n.went_back("inconnu"), None);
    }
    #[test]
    fn suivant_visible_avant_la_reponse() {
        let mut n = now();
        n.skip(true, true);
        assert_eq!((shown(&n), n.queue.len(), n.previous[0].id.as_str(), n.guessing()), ("b", 2, "a", true));
        assert_eq!(n.heard(t("b")), Heard::Confirmed);
        assert_eq!((n.heard(t("b")), n.guessing()), (Heard::Same, false));
    }
    #[test]
    fn clics_rapides_sans_retour_en_arriere() {
        let mut n = now();
        for _ in 0..3 {
            n.skip(true, true);
        }
        assert_eq!(shown(&n), "d");
        for late in ["a", "b", "c"] {
            assert_eq!((n.heard(t(late)), shown(&n)), (Heard::Wait, "d"), "un message en retard ne change pas l'écran");
        }
        assert_eq!(n.heard(t("d")), Heard::Confirmed);
    }
    /// Un lecteur lent, qui traite les sauts un par un pendant que l'utilisateur continue de cliquer.
    #[test]
    fn longue_serie_de_sauts() {
        let all: Vec<Track> = (0..60).map(|i| t(&format!("m{i}"))).collect();
        // Comme le vrai lecteur : dix titres d'avance seulement.
        let view = |i: usize| (all[i + 1..(i + 11).min(60)].to_vec(), all[..i].iter().rev().cloned().collect::<Vec<_>>());
        let mut seed = 7u32;
        let mut dice = |n: u32| { seed = seed.wrapping_mul(1103515245).wrapping_add(12345); (seed >> 16) % n };
        for _ in 0..300 {
            let mut n = Now::new(50);
            let (mut real, mut wanted, mut orders) = (20usize, 20usize, std::collections::VecDeque::new());
            n.track = Some(all[20].clone());
            (n.queue, n.previous) = view(20);
            for _ in 0..80 {
                if dice(2) == 0 && orders.len() < 25 {
                    let next = dice(4) != 0;
                    let to = if next { wanted + 1 } else { wanted.wrapping_sub(1) };
                    if to < 45 {
                        n.skip(next, false);
                        orders.push_back(next);
                        wanted = to;
                    }
                } else if let Some(next) = orders.pop_front() {
                    real = if next { real + 1 } else { real - 1 };
                    n.heard(all[real].clone());
                    let (next, previous) = view(real);
                    n.follow(None, next, Some(previous));
                }
                if orders.is_empty() {
                    assert_eq!(shown(&n), all[real].id, "une fois tout transmis, l'écran montre ce qui joue");
                }
                let x = n.track.as_ref().unwrap();
                assert_eq!(x.cover, t(&x.id).cover, "la pochette doit toujours être celle du titre");
                let at = |t: &Track| t.id[1..].parse::<usize>().unwrap();
                if let Some(q) = n.queue.first() {
                    assert_eq!(at(q), at(x) + 1, "la suite doit suivre le titre affiché");
                }
                if let Some(p) = n.previous.first() {
                    assert_eq!(at(p) + 1, at(x), "le précédent doit précéder le titre affiché");
                }
            }
            while let Some(next) = orders.pop_front() {
                real = if next { real + 1 } else { real - 1 };
                n.heard(all[real].clone());
                let (next, previous) = view(real);
                n.follow(None, next, Some(previous));
            }
            assert_eq!((shown(&n), real), (all[real].id.as_str(), wanted), "à la fin, l'écran montre ce qui joue");
        }
    }
    #[test]
    fn une_file_en_retard_est_recalee_ou_ignoree() {
        let mut n = now();
        n.skip(true, true);
        n.skip(true, true);
        assert!(n.follow(Some("spotify:track:a"), vec![t("b"), t("c"), t("d"), t("e")], None));
        assert_eq!(n.queue.iter().map(|t| t.id.as_str()).collect::<String>(), "de");
        assert!(!n.follow(Some("spotify:track:x"), vec![t("y")], None));
        assert_eq!(n.queue.len(), 2);
    }
    #[test]
    fn dix_voisins_de_chaque_cote() {
        let mut n = now();
        n.queue = (0..30).map(|i| t(&format!("s{i}"))).collect();
        n.previous = (0..30).map(|i| t(&format!("p{i}"))).collect();
        let l: Vec<_> = n.neighbours().map(|t| t.id.as_str()).collect();
        assert_eq!((l.len(), l[0], l[1], l[19]), (20, "s0", "p0", "p9"));
    }
    #[test]
    fn precedent_recule_ou_reprend() {
        let mut n = now();
        n.anchor(60_000.0);
        n.skip(false, true);
        assert_eq!((shown(&n), n.position(), n.guessing()), ("a", 0, false));
        n.skip(false, true);
        assert_eq!((shown(&n), n.queue[0].id.as_str()), ("z", "a"));
        let mut n = now();
        n.anchor(60_000.0);
        n.skip(false, false);
        assert_eq!(shown(&n), "z", "sur un autre appareil, Spotify recule toujours");
    }
    #[test]
    fn spotify_a_le_dernier_mot() {
        let mut n = now();
        n.skip(true, true);
        assert_eq!(n.heard(t("x")), Heard::Wait);
        assert_eq!(n.expired(), None, "pas avant le délai");
        n.guess.as_mut().unwrap().until = Instant::now();
        assert_eq!(n.expired(), Some(Some(t("x"))));
        assert_eq!((shown(&n), n.guessing()), ("x", false));
        // Un aller-retour repasse par le titre visé : on ne conclut qu'une fois tous les sauts connus.
        let mut n = now();
        for next in [true, true, false] {
            n.skip(next, false);
        }
        assert_eq!((n.heard(t("b")), n.heard(t("b")), n.heard(t("c"))), (Heard::Wait, Heard::Wait, Heard::Wait));
        assert_eq!((n.heard(t("b")), shown(&n)), (Heard::Confirmed, "b"));
        // Aucune réponse : le changement n'a pas eu lieu, l'ancien titre revient.
        let mut n = now();
        n.skip(true, true);
        n.guess.as_mut().unwrap().until = Instant::now();
        assert_eq!((n.expired(), shown(&n)), (Some(Some(t("a"))), "a"));
    }
    #[test]
    fn suite_inconnue_ou_incomplete() {
        let mut n = now();
        n.queue = vec![Track { name: String::new(), ..t("b") }];
        n.skip(true, true);
        assert_eq!((shown(&n), n.guessing()), ("a", false));
        assert_eq!((n.heard(t("b")), shown(&n), n.queue.len()), (Heard::Changed, "b", 0));
    }
    #[test]
    fn les_details_ne_rechargent_pas_la_pochette() {
        let mut n = now();
        n.queue[0].cover = Cover::default();
        let mut other = t("a");
        other.cover.large = Some("https://autre".into());
        n.fill(&other);
        assert_eq!(n.track.as_ref().unwrap().cover, t("a").cover);
        n.fill(&t("b"));
        assert_eq!(n.queue[0].cover, t("b").cover);
    }
}
