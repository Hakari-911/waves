//! Bilan d'écoute : ce que l'utilisateur a écouté dans Waves, par jour.
//!
//! Un fichier par mois dans `%APPDATA%\Waves\ecoutes`, qui ne quitte jamais ce PC. Les règles de Spotify
//! interdisent aux apps de mesurer l'écoute : l'utilisateur l'a voulu en le sachant, pour lui seul, et
//! peut l'arrêter ou tout effacer.
use crate::feats::{Heard, When};
use crate::model::{Cover, Named, Track};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::PathBuf;
use std::time::{Duration, Instant};

#[derive(Serialize, Deserialize, Clone, Default, Debug, PartialEq)]
#[serde(default)]
pub struct Song {
    pub name: String,
    pub artists: Vec<Named>,
    pub album: Named,
    pub cover: Cover,
    pub ms: u64,
}
#[derive(Serialize, Deserialize, Clone, Copy, Default, Debug, PartialEq)]
#[serde(default)]
pub struct Play {
    pub n: u32,
    pub secs: f64,
}
#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(default)]
struct Month {
    songs: BTreeMap<String, Song>,
    /// Jour du mois, puis titre.
    days: BTreeMap<u8, BTreeMap<String, Play>>,
}
/// Un mois, compté depuis l'an zéro : le suivant est toujours le nombre suivant.
type Index = i32;
fn index(y: i32, m: u32) -> Index {
    y * 12 + m as i32 - 1
}
fn month_of(i: Index) -> (i32, u32) {
    (i.div_euclid(12), i.rem_euclid(12) as u32 + 1)
}

/// Jours depuis le 1er janvier 1970, dans le calendrier grégorien.
pub fn day_number(y: i32, m: u32, d: u32) -> i32 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (m as i32 + if m > 2 { -3 } else { 9 }) + 2) / 5 + d as i32 - 1;
    era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719_468
}
pub fn date_of(n: i32) -> (i32, u32, u32) {
    let z = n + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (yoe + era * 400 + i32::from(m <= 2), m, (doy - (153 * mp + 2) / 5 + 1) as u32)
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Span {
    Week,
    Month,
    Year,
    All,
}
const MONTHS: [&str; 12] = ["janvier", "février", "mars", "avril", "mai", "juin", "juillet", "août", "septembre", "octobre", "novembre", "décembre"];
const SHORT: [&str; 12] = ["janv.", "févr.", "mars", "avr.", "mai", "juin", "juil.", "août", "sept.", "oct.", "nov.", "déc."];
fn first(d: u32) -> String {
    if d == 1 { "1er".into() } else { d.to_string() }
}

/// Ce que montre la page.
#[derive(Clone, Default, Debug)]
pub struct Recap {
    pub title: String,
    pub secs: f64,
    /// La même durée, juste avant. `None` : rien à comparer.
    pub before: Option<f64>,
    pub plays: u32,
    pub distinct: usize,
    pub days: usize,
    /// Du plus écouté au moins écouté.
    pub songs: Vec<(String, Song, Play)>,
    /// Nom, pochette de son titre le plus écouté, écoute. Du plus long au plus court.
    pub artists: Vec<(Named, Cover, Play)>,
    /// Une barre par jour, par mois ou par année : nom court, nom long, secondes.
    pub bars: Vec<(String, String, f64)>,
    /// Places de la période d'avant, par adresse de titre et par nom d'artiste. `None` : rien à comparer.
    pub was: Option<(HashMap<String, usize>, HashMap<String, usize>)>,
}
/// Un titre beaucoup écouté autrefois, et plus depuis `days` jours.
#[derive(Clone, Debug)]
pub struct Lost {
    pub uri: String,
    pub song: Song,
    pub play: Play,
    pub days: i32,
}
/// Il faut l'avoir vraiment aimé, puis laissé un mois.
const LOVED: u32 = 4;
const AWAY: i32 = 30;
/// Le même titre a parfois plusieurs adresses chez Spotify.
pub fn song_key(name: &str, artists: &[Named]) -> String {
    format!("{}\n{}", name.to_lowercase(), artists.first().map_or(String::new(), |a| a.name.to_lowercase()))
}

pub struct Stats {
    dir: PathBuf,
    months: BTreeMap<Index, Month>,
    dirty: Vec<Index>,
    written: Instant,
    last: Instant,
    /// Titre en cours, temps écouté depuis qu'il est là, et combien de fois il a compté.
    current: (String, f64, u32),
    /// Change à chaque écoute comptée : la page sait quand refaire ses calculs.
    pub version: u64,
}
impl Stats {
    pub fn load() -> Self {
        Self::at(crate::config::data_dir().join("ecoutes"))
    }
    fn at(dir: PathBuf) -> Self {
        let mut months = BTreeMap::new();
        for e in std::fs::read_dir(&dir).ok().filter(|_| !dir.as_os_str().is_empty()).into_iter().flatten().flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            let Some((y, m)) = name.strip_suffix(".json").and_then(|n| n.split_once('-')).and_then(|(y, m)| Some((y.parse().ok()?, m.parse::<u32>().ok().filter(|m| (1..=12).contains(m))?))) else { continue };
            match std::fs::read_to_string(e.path()).ok().map(|t| serde_json::from_str(&t)) {
                Some(Ok(v)) => { months.insert(index(y, m), v); }
                // Abîmé : mis de côté, jamais écrasé.
                Some(Err(_)) => { let _ = std::fs::rename(e.path(), e.path().with_extension("abime")); }
                None => {}
            }
        }
        Self { dir, months, dirty: vec![], written: Instant::now(), last: Instant::now(), current: Default::default(), version: 0 }
    }
    pub fn save(&mut self) {
        self.written = Instant::now();
        if self.dir.as_os_str().is_empty() {
            return;
        }
        for i in std::mem::take(&mut self.dirty) {
            let (y, m) = month_of(i);
            if let (Some(v), Ok(())) = (self.months.get(&i), std::fs::create_dir_all(&self.dir)) {
                if let Ok(t) = serde_json::to_string(v) {
                    let _ = crate::config::write_atomic(&self.dir.join(format!("{y:04}-{m:02}.json")), &t);
                }
            }
        }
    }
    /// Efface tout, en mémoire et sur le disque.
    pub fn erase(&mut self) {
        let real = !self.dir.as_os_str().is_empty();
        for i in self.months.keys().filter(|_| real) {
            let (y, m) = month_of(*i);
            let _ = std::fs::remove_file(self.dir.join(format!("{y:04}-{m:02}.json")));
        }
        if real {
            let _ = std::fs::remove_dir(&self.dir);
        }
        (self.months, self.dirty) = (BTreeMap::new(), vec![]);
        self.version += 1;
    }
    pub fn is_empty(&self) -> bool {
        self.months.is_empty()
    }
    /// À appeler souvent. `on` : l'utilisateur veut un bilan.
    pub fn tick(&mut self, h: &Heard, t: Option<&Track>, on: bool) {
        // Après une mise en veille du PC, le temps passé ne compte pas.
        let dt = self.last.elapsed().as_secs_f64();
        self.last = Instant::now();
        if let Some(t) = t.filter(|_| on) {
            self.hear(h, t, if dt > 8.0 { 0.0 } else { dt }, crate::feats::now());
        }
        if self.written.elapsed() > Duration::from_secs(60) {
            self.save();
        }
    }
    fn hear(&mut self, h: &Heard, t: &Track, dt: f64, when: When) {
        if self.current.0 != h.uri {
            self.current = (h.uri.into(), 0.0, 0);
        }
        if !h.playing || h.volume == 0 || !h.present || dt <= 0.0 || !h.uri.starts_with("spotify:track:") || t.name.is_empty() {
            return;
        }
        self.current.1 += dt;
        // Trente secondes, ou la moitié d'un titre très court ; en boucle, une fois par tour.
        let (long, least) = ((h.duration_ms as f64 / 1000.0).max(10.0), (h.duration_ms as f64 / 2000.0).clamp(5.0, 30.0));
        let times = if self.current.1 < least { 0 } else { ((self.current.1 - least) / long) as u32 + 1 };
        let more = times.saturating_sub(self.current.2);
        self.current.2 = times;
        let i = index(i32::from(when.year), u32::from(when.month));
        let m = self.months.entry(i).or_default();
        let known = m.songs.entry(h.uri.into()).or_default();
        // Les détails d'un titre arrivent parfois après lui.
        if known.name.is_empty() || known.cover.small.is_none() && t.cover.small.is_some() || known.artists.iter().any(|a| a.id.is_empty()) {
            *known = Song { name: t.name.clone(), artists: t.artists.clone(), album: t.album.clone(), cover: t.cover.clone(), ms: t.duration_ms };
        }
        let p = m.days.entry(when.day as u8).or_default().entry(h.uri.into()).or_default();
        p.secs += dt;
        p.n += more;
        if !self.dirty.contains(&i) {
            self.dirty.push(i);
        }
        if more > 0 {
            self.version += 1;
        }
    }
    /// Premier et dernier jour d'une période. `back` : combien de périodes en arrière.
    fn range(&self, span: Span, back: i32, today: i32) -> (i32, i32) {
        let (y, m, _) = date_of(today);
        match span {
            // Le 1er janvier 1970 était un jeudi : la semaine commence le lundi.
            Span::Week => { let a = today - (today + 3).rem_euclid(7) - 7 * back; (a, a + 6) }
            Span::Month => {
                let (a, b) = (month_of(index(y, m) - back), month_of(index(y, m) - back + 1));
                (day_number(a.0, a.1, 1), day_number(b.0, b.1, 1) - 1)
            }
            Span::Year => (day_number(y - back, 1, 1), day_number(y - back, 12, 31)),
            Span::All => (self.oldest().unwrap_or(today), today),
        }
    }
    fn oldest(&self) -> Option<i32> {
        self.months.iter().find_map(|(i, m)| m.days.keys().next().map(|d| { let (y, mo) = month_of(*i); day_number(y, mo, u32::from(*d)) }))
    }
    fn within(&self, (a, b): (i32, i32)) -> impl Iterator<Item = (i32, &Month, &BTreeMap<String, Play>)> {
        let of = |n: i32| { let (y, m, _) = date_of(n); index(y, m) };
        self.months.range(of(a)..=of(b).max(of(a))).flat_map(move |(i, m)| {
            let (y, mo) = month_of(*i);
            m.days.iter().map(move |(d, p)| (day_number(y, mo, u32::from(*d)), m, p)).filter(move |x| (a..=b).contains(&x.0))
        })
    }
    /// Y a-t-il quelque chose avant cette période ?
    pub fn earlier(&self, span: Span, back: i32) -> bool {
        span != Span::All && self.oldest().is_some_and(|o| o < self.range(span, back, today()).0)
    }
    pub fn recap(&self, span: Span, back: i32) -> Recap {
        self.recap_at(span, back, today())
    }
    /// Les titres d'une période, du plus écouté au moins écouté, et le temps de chaque jour.
    fn tally(&self, r: (i32, i32)) -> (Vec<(String, Song, Play)>, BTreeMap<i32, f64>) {
        let mut songs: HashMap<&str, (&Song, Play)> = HashMap::new();
        let mut per_day: BTreeMap<i32, f64> = BTreeMap::new();
        for (day, month, plays) in self.within(r) {
            for (uri, p) in plays {
                *per_day.entry(day).or_default() += p.secs;
                if let Some(s) = month.songs.get(uri) {
                    let e = songs.entry(uri).or_insert((s, Play::default()));
                    (e.1.n, e.1.secs) = (e.1.n + p.n, e.1.secs + p.secs);
                }
            }
        }
        let rank = |x: &Play, y: &Play| (y.n, y.secs).partial_cmp(&(x.n, x.secs)).unwrap();
        // Un titre à peine entamé n'est pas un titre écouté.
        let mut list: Vec<_> = songs.into_iter().filter(|(_, (_, p))| p.n > 0).map(|(u, (s, p))| (u.to_owned(), s.clone(), p)).collect();
        list.sort_by(|x, y| rank(&x.2, &y.2).then_with(|| x.0.cmp(&y.0)));
        (list, per_day)
    }
    /// Leurs artistes, par temps, comme sur leur page : le premier est le même partout.
    fn credits(list: &[(String, Song, Play)]) -> Vec<(Named, Cover, Play)> {
        let mut artists: Vec<(Named, Cover, Play)> = vec![];
        let mut place: HashMap<String, usize> = HashMap::new();
        for (_, s, p) in list {
            for (k, w) in s.artists.iter().enumerate() {
                let low = w.name.to_lowercase();
                // Crédité deux fois sur le même titre, il ne l'a écouté qu'une.
                if s.artists[..k].iter().any(|o| o.name.to_lowercase() == low) {
                    continue;
                }
                let i = *place.entry(low).or_insert_with(|| { artists.push((w.clone(), s.cover.clone(), Play::default())); artists.len() - 1 });
                let e = &mut artists[i].2;
                (e.n, e.secs) = (e.n + p.n, e.secs + p.secs);
            }
        }
        artists.sort_by(|x, y| y.2.secs.total_cmp(&x.2.secs).then_with(|| x.0.name.cmp(&y.0.name)));
        artists
    }
    /// Jours où l'écoute a duré au moins `secs`, dans l'ordre.
    pub fn days(&self, secs: f64) -> Vec<i32> {
        self.within((self.oldest().unwrap_or(0), today())).filter(|x| x.2.values().map(|p| p.secs).sum::<f64>() >= secs).map(|x| x.0).collect()
    }
    /// Les titres aimés puis laissés, et tous ceux écoutés ces trente derniers jours.
    pub fn lost(&self) -> (Vec<Lost>, HashSet<String>) {
        self.lost_at(today())
    }
    fn lost_at(&self, today: i32) -> (Vec<Lost>, HashSet<String>) {
        let mut all: HashMap<String, Lost> = HashMap::new();
        for (day, month, plays) in self.within((self.oldest().unwrap_or(today), today)) {
            for (uri, p) in plays.iter().filter(|x| x.1.n > 0) {
                let Some(s) = month.songs.get(uri) else { continue };
                let e = all.entry(song_key(&s.name, &s.artists)).or_insert_with(|| Lost { uri: uri.clone(), song: s.clone(), play: Play::default(), days: 0 });
                (e.play.n, e.play.secs, e.days) = (e.play.n + p.n, e.play.secs + p.secs, today - day);
            }
        }
        let recent = all.iter().filter(|x| x.1.days < AWAY).map(|x| x.0.clone()).collect();
        let mut out: Vec<Lost> = all.into_values().filter(|l| l.days >= AWAY && l.play.n >= LOVED).collect();
        out.sort_by(|a, b| b.play.n.cmp(&a.play.n).then_with(|| b.play.secs.total_cmp(&a.play.secs)).then_with(|| a.uri.cmp(&b.uri)));
        (out, recent)
    }
    fn recap_at(&self, span: Span, back: i32, today: i32) -> Recap {
        let (a, b) = self.range(span, back, today);
        let (list, per_day) = self.tally((a, b));
        let artists = Self::credits(&list);
        let name = |n: i32| { let (_, m, d) = date_of(n); format!("{} {}", first(d), MONTHS[m as usize - 1]) };
        let sum = |a: i32, b: i32| per_day.range(a..=b.max(a)).map(|x| x.1).sum::<f64>();
        let (ya, ma, _) = date_of(a);
        let bars: Vec<(String, String, f64)> = match span {
            Span::Week => (a..=b).map(|n| { const D: [&str; 7] = ["Lun", "Mar", "Mer", "Jeu", "Ven", "Sam", "Dim"]; (D[(n - a) as usize].to_owned(), name(n), sum(n, n)) }).collect(),
            Span::Month => (a..=b).map(|n| { let d = date_of(n).2; (if d == 1 || d % 5 == 0 { d.to_string() } else { String::new() }, name(n), sum(n, n)) }).collect(),
            Span::Year => (1..=12u32).map(|m| { let (y2, m2) = month_of(index(ya, m) + 1); (SHORT[m as usize - 1].to_owned(), format!("{} {ya}", MONTHS[m as usize - 1]), sum(day_number(ya, m, 1), day_number(y2, m2, 1) - 1)) }).collect(),
            Span::All => {
                let (yb, mb, _) = date_of(b);
                if index(yb, mb) - index(ya, ma) < 24 {
                    (index(ya, ma)..=index(yb, mb)).map(|i| { let ((y, m), (y2, m2)) = (month_of(i), month_of(i + 1)); (SHORT[m as usize - 1].to_owned(), format!("{} {y}", MONTHS[m as usize - 1]), sum(day_number(y, m, 1), day_number(y2, m2, 1) - 1)) }).collect()
                } else {
                    (ya..=yb).map(|y| (y.to_string(), y.to_string(), sum(day_number(y, 1, 1), day_number(y, 12, 31)))).collect()
                }
            }
        };
        let title = match (span, back) {
            (Span::Week, 0) => "Cette semaine".into(),
            (Span::Week, 1) => "La semaine dernière".into(),
            (Span::Week, _) => format!("Du {} au {}", name(a), name(b)),
            (Span::Month, _) => format!("{} {ya}", { let m = MONTHS[ma as usize - 1]; m[..1].to_uppercase() + &m[1..] }),
            (Span::Year, _) => ya.to_string(),
            (Span::All, _) => format!("Depuis le {} {ya}", name(a)),
        };
        let past = (span != Span::All).then(|| self.range(span, back + 1, today)).filter(|r| self.oldest().is_some_and(|o| o <= r.1)).map(|r| self.tally(r));
        let before = past.as_ref().map(|p| p.1.values().sum());
        let was = past.filter(|p| !p.0.is_empty()).map(|(l, _)| {
            let who = Self::credits(&l).into_iter().enumerate().map(|(i, a)| (a.0.name.to_lowercase(), i)).collect();
            (l.into_iter().enumerate().map(|(i, s)| (s.0, i)).collect(), who)
        });
        Recap { title, secs: per_day.values().sum(), before, plays: list.iter().map(|x| x.2.n).sum(), distinct: list.len(), days: per_day.len(), songs: list, artists, bars, was }
    }
    /// Un passé inventé, pour la démo. Il n'a pas de dossier : rien n'est lu, écrit ni effacé.
    pub fn invented() -> Self {
        let mut s = Self::at(PathBuf::new());
        s.pretend();
        s
    }
    fn pretend(&mut self) {
        let songs = crate::demo::tracks(3, 60);
        let now = today();
        for ago in (0..200).rev() {
            let mix = |k: i32| (ago * 7919 + k * 104_729).rem_euclid(1009) as usize;
            let (y, m, d) = date_of(now - ago);
            let month = self.months.entry(index(y, m)).or_default();
            for k in 0..(4 + mix(1) % 26) as i32 {
                let one = mix(k + 5) % (12 + mix(k) % 48);
                // Quelques titres abandonnés depuis un moment, pour « Les oubliés ».
                if one % 6 == 4 && ago < 34 + one as i32 {
                    continue;
                }
                let t = &songs[one];
                month.songs.entry(t.uri.clone()).or_insert_with(|| Song { name: t.name.clone(), artists: t.artists.clone(), album: t.album.clone(), cover: t.cover.clone(), ms: t.duration_ms });
                let p = month.days.entry(d as u8).or_default().entry(t.uri.clone()).or_default();
                (p.n, p.secs) = (p.n + 1, p.secs + t.duration_ms as f64 / 1000.0);
            }
        }
        self.version += 1;
    }
}
fn today() -> i32 {
    let w = crate::feats::now();
    day_number(i32::from(w.year), u32::from(w.month), u32::from(w.day))
}
/// « 3 h 05 » ou « 42 min ».
pub fn long(secs: f64) -> String {
    let m = (secs / 60.0).round() as u64;
    if m < 60 { format!("{m} min") } else { format!("{} h {:02}", m / 60, m % 60) }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn track(n: &str, artist: &str) -> Track {
        Track { uri: format!("spotify:track:{n}"), name: n.into(), artists: vec![Named { name: artist.into(), id: artist.into() }], cover: Cover { small: Some("x".into()), ..Default::default() }, duration_ms: 200_000, ..Default::default() }
    }
    fn play(s: &mut Stats, t: &Track, secs: u32, (y, m, d): (u16, u16, u16)) {
        let h = Heard { uri: &t.uri, duration_ms: t.duration_ms, playing: true, volume: 50, present: true };
        for _ in 0..secs {
            s.hear(&h, t, 1.0, When { day: d, month: m, year: y, hour: 12, minute: 0 });
        }
    }
    fn temp() -> PathBuf {
        std::env::temp_dir().join(format!("waves-bilan-{:016x}", rand::random::<u64>()))
    }
    #[test]
    fn calendrier() {
        assert_eq!((day_number(1970, 1, 1), day_number(2026, 12, 27)), (0, 20_814));
        for n in (-1000..60_000).step_by(13) {
            let (y, m, d) = date_of(n);
            assert_eq!(day_number(y, m, d), n);
        }
        assert_eq!((date_of(day_number(2028, 2, 29)), date_of(day_number(2028, 3, 1) - 1)), ((2028, 2, 29), (2028, 2, 29)));
        assert_eq!((month_of(index(2026, 12) + 1), month_of(index(2026, 1) - 1)), ((2027, 1), (2025, 12)));
    }
    #[test]
    fn compte_et_classe() {
        let mut s = Stats::at(temp());
        let (a, b, c) = (track("a", "Un"), track("b", "Deux"), track("c", "Un"));
        // 27 décembre 2026 : un dimanche. La semaine va du 21 au 27.
        play(&mut s, &a, 29, (2026, 12, 20));
        play(&mut s, &b, 200, (2026, 12, 21));
        play(&mut s, &a, 460, (2026, 12, 27));
        play(&mut s, &c, 40, (2026, 12, 27));
        play(&mut s, &b, 40, (2026, 11, 3));
        let day = day_number(2026, 12, 27);
        let w = s.recap_at(Span::Week, 0, day);
        assert_eq!((w.title.as_str(), w.secs, w.before, w.plays, w.days, w.bars.len()), ("Cette semaine", 700.0, Some(29.0), 5, 2, 7));
        let order: Vec<_> = w.songs.iter().map(|x| (x.1.name.as_str(), x.2.n)).collect();
        assert_eq!(order, [("a", 3), ("b", 1), ("c", 1)], "en boucle, une fois par tour");
        assert_eq!((w.artists[0].0.name.as_str(), w.artists[0].2.n), ("Un", 4));
        assert_eq!((w.bars[0].2, w.bars[6].2, w.bars[6].1.as_str()), (200.0, 500.0, "27 décembre"));
        let m = s.recap_at(Span::Month, 1, day);
        assert_eq!((m.title.as_str(), m.secs, m.bars.len(), m.before), ("Novembre 2026", 40.0, 30, None));
        let y = s.recap_at(Span::Year, 0, day);
        assert_eq!((y.secs, y.bars[10].2, y.bars[11].2), (769.0, 40.0, 729.0));
        let all = s.recap_at(Span::All, 0, day);
        assert_eq!((all.title.as_str(), all.bars.len(), all.secs), ("Depuis le 3 novembre 2026", 2, 769.0));
        assert_eq!(s.recap_at(Span::Week, 40, day).plays, 0);
    }
    #[test]
    fn compare_a_la_periode_d_avant() {
        let mut s = Stats::at(PathBuf::new());
        let (a, b, c) = (track("a", "Un"), track("b", "Deux"), track("c", "Trois"));
        for (t, secs, d) in [(&a, 400, 15), (&b, 200, 16), (&b, 600, 22), (&a, 200, 23), (&c, 40, 24)] {
            play(&mut s, t, secs, (2026, 12, d));
        }
        let day = day_number(2026, 12, 27);
        let (songs, who) = s.recap_at(Span::Week, 0, day).was.unwrap();
        assert_eq!((songs["spotify:track:a"], songs["spotify:track:b"], songs.get("spotify:track:c")), (0, 1, None));
        assert_eq!((who["un"], who["deux"], who.get("trois")), (0, 1, None));
        assert!(s.recap_at(Span::All, 0, day).was.is_none() && s.recap_at(Span::Week, 1, day).was.is_none(), "rien avant, rien à comparer");
    }
    #[test]
    fn retrouve_les_oublies() {
        let mut s = Stats::at(PathBuf::new());
        let day = day_number(2026, 12, 27);
        // « a » est aimé puis laissé ; « b » l'était aussi, mais revient sous une autre adresse ; « c » n'a jamais compté.
        play(&mut s, &track("a", "Un"), 1000, (2026, 10, 1));
        play(&mut s, &track("b", "Un"), 1000, (2026, 10, 1));
        play(&mut s, &track("c", "Un"), 200, (2026, 10, 1));
        play(&mut s, &Track { uri: "spotify:track:b2".into(), ..track("b", "Un") }, 200, (2026, 12, 20));
        let (l, recent) = s.lost_at(day);
        assert_eq!(l.iter().map(|x| (x.song.name.as_str(), x.play.n, x.days)).collect::<Vec<_>>(), [("a", 5, 87)]);
        assert!(recent.contains(&song_key("B", &track("b", "un").artists)) && recent.len() == 1);
    }
    #[test]
    fn garde_relit_et_efface() {
        let dir = temp();
        let mut s = Stats::at(dir.clone());
        play(&mut s, &track("a", "Un"), 40, (2026, 12, 31));
        play(&mut s, &track("a", "Un"), 40, (2027, 1, 1));
        s.save();
        std::fs::write(dir.join("2025-05.json"), "{abîmé").unwrap();
        let mut t = Stats::at(dir.clone());
        assert_eq!((t.months.len(), t.recap_at(Span::Year, 0, day_number(2027, 1, 1)).secs), (2, 40.0));
        assert!(dir.join("2025-05.abime").is_file());
        std::fs::remove_file(dir.join("2025-05.abime")).unwrap();
        t.erase();
        assert!(t.is_empty() && !dir.exists());
    }
    #[test]
    fn rien_en_pause_ni_sans_son() {
        let mut s = Stats::at(temp());
        let t = track("a", "Un");
        for (playing, volume, present) in [(false, 50, true), (true, 0, true), (true, 50, false)] {
            s.hear(&Heard { uri: &t.uri, duration_ms: 200_000, playing, volume, present }, &t, 60.0, When { day: 1, month: 1, year: 2027, hour: 1, minute: 1 });
        }
        assert!(s.is_empty());
        assert_eq!((long(59.0 * 60.0), long(3600.0 * 3.0 + 300.0)), ("59 min".into(), "3 h 05".into()));
    }
}
