//! Paroles, cherchées dans la base ouverte LRCLIB.
//!
//! Les règles de Spotify interdisent aux apps de mêler sa musique aux paroles d'un autre service. Ce
//! module n'existe donc que dans les versions compilées avec `--features paroles`, reste coupé tant que
//! l'utilisateur ne l'allume pas, et ne garde rien sur le disque.
use crate::model::Track;
use serde_json::Value;
use std::collections::HashMap;
use std::sync::mpsc;
use std::time::{Duration, Instant};

/// Vrai dans la version qui sait afficher les paroles.
pub const BUILT: bool = cfg!(feature = "paroles");
const MAX: usize = 60;

#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub at: u64,
    /// Vide : la musique seule.
    pub text: String,
}
#[derive(Clone, Debug, PartialEq)]
pub enum Found {
    Synced(Vec<Line>),
    /// Sans les moments : à faire défiler soi-même.
    Plain(Vec<String>),
    /// Celles de l'original, dont voici la durée en secondes. `auto` : seule la vitesse change, on sait les étirer.
    Other { lines: Vec<Line>, secs: f64, auto: bool },
    Instrumental,
    Nothing,
    /// Pas de réponse : à redemander après ce moment.
    Later(Instant),
}
impl Found {
    pub fn readable(&self) -> bool {
        matches!(self, Self::Synced(_) | Self::Plain(_) | Self::Other { .. })
    }
}

pub struct Store {
    map: HashMap<String, (u64, Option<Found>)>,
    turn: u64,
    tx: mpsc::Sender<Track>,
    rx: mpsc::Receiver<(String, Found)>,
}
impl Store {
    pub fn new(wake: impl Fn() + Send + 'static) -> Self {
        let ((tx, ask), (say, rx)) = (mpsc::channel::<Track>(), mpsc::channel());
        std::thread::spawn(move || {
            let http = reqwest::blocking::Client::builder().user_agent("DesktopMusicPlayer/1.0").timeout(Duration::from_secs(12)).build().expect("client HTTP");
            while let Ok(mut t) = ask.recv() {
                // Après plusieurs sauts, seul le dernier titre compte ; les autres seront redemandés s'ils reviennent.
                for newer in ask.try_iter() {
                    let _ = say.send((std::mem::replace(&mut t, newer).uri, Found::Later(Instant::now())));
                }
                let found = if t.uri.starts_with("spotify:track:demo") { crate::demo::lyrics(&t) } else { fetch(&http, &t) };
                if say.send((t.uri, found)).is_err() {
                    return;
                }
                wake();
                // Le service est gratuit : on espace les demandes.
                std::thread::sleep(Duration::from_millis(300));
            }
        });
        Self { map: HashMap::new(), turn: 0, tx, rx }
    }
    /// Demande les paroles du titre à l'écran, une seule fois. `None` : pas encore là.
    pub fn want(&mut self, t: &Track) -> Option<&Found> {
        for (uri, f) in self.rx.try_iter() {
            self.map.insert(uri, (self.turn, Some(f)));
        }
        self.turn += 1;
        let known = self.map.get(&t.uri).is_some_and(|(_, f)| !matches!(f, Some(Found::Later(at)) if Instant::now() >= *at));
        // Les détails du titre arrivent parfois après lui.
        if !known && t.uri.starts_with("spotify:track:") && !t.name.is_empty() && !t.artists.is_empty() && t.duration_ms > 0 {
            self.map.insert(t.uri.clone(), (self.turn, None));
            let _ = self.tx.send(t.clone());
            if self.map.len() > MAX {
                if let Some(old) = self.map.iter().filter(|(_, v)| v.1.is_some()).min_by_key(|(_, v)| v.0).map(|(k, _)| k.clone()) {
                    self.map.remove(&old);
                }
            }
        }
        let e = self.map.get_mut(&t.uri)?;
        e.0 = self.turn;
        e.1.as_ref()
    }
    /// Sans rien demander.
    pub fn get(&self, uri: &str) -> Option<&Found> {
        self.map.get(uri)?.1.as_ref()
    }
}

fn fetch(http: &reqwest::blocking::Client, t: &Track) -> Found {
    let (artist, secs) = (t.artists.first().map_or("", |a| a.name.as_str()), t.duration_ms.div_ceil(1000));
    let ask = |path: &str, q: &[(&str, &str)]| -> Result<Option<Value>, Found> {
        let later = |s: u64| Found::Later(Instant::now() + Duration::from_secs(s));
        let r = http.get(format!("https://lrclib.net{path}")).query(q).send().map_err(|_| later(20))?;
        match r.status().as_u16() {
            200 => r.json().map(Some).map_err(|_| later(60)),
            404 | 400 => Ok(None),
            // Le service dit combien de temps patienter ; on ajoute un peu de marge.
            _ => Err(later(r.headers().get("retry-after").and_then(|v| v.to_str().ok()?.parse::<u64>().ok()).unwrap_or(60).clamp(1, 3600) * 13 / 10 + 1)),
        }
    };
    let secs_text = secs.to_string();
    let mut exact = None;
    match ask("/api/get", &[("track_name", &t.name), ("artist_name", artist), ("album_name", &t.album.name), ("duration", &secs_text)]) {
        Err(l) => return l,
        Ok(Some(v)) => match read(&v) {
            // Sous le nom d'une version ralentie, on trouve parfois les moments de l'original : à comparer.
            Found::Synced(_) if pace(&t.name).1.is_some() => exact = Some(v),
            f @ Found::Synced(_) if ends_within(&f, secs) => return f,
            f @ Found::Instrumental => return f,
            _ => {}
        },
        Ok(None) => {}
    }
    // « Titre (super slowed + reverb) » : on cherche l'original, chez chacun des artistes crédités.
    let (name, pace) = pace(&t.name);
    let mut tries: Vec<(String, String)> = t.artists.iter().take(if pace.is_some() { 3 } else { 1 }).map(|a| (short(&name).to_owned(), a.name.clone())).collect();
    if let Some((a, b)) = name.split_once(" - ").filter(|_| pace.is_some()) {
        // Mis en ligne par quelqu'un d'autre, le titre commence souvent par l'artiste.
        tries.extend([(b.trim().to_owned(), a.trim().to_owned()), (a.trim().to_owned(), b.trim().to_owned())]);
    }
    let mut spare = Found::Nothing;
    for (name, artist) in tries {
        std::thread::sleep(Duration::from_millis(300));
        let v = match ask("/api/search", &[("track_name", &name), ("artist_name", &artist)]) {
            Err(l) => return l,
            Ok(v) => v,
        };
        let mut list = v.as_ref().and_then(Value::as_array).cloned().unwrap_or_default();
        list.extend(exact.clone());
        match best(&list, &name, &artist, secs, pace.as_ref()) {
            Found::Nothing => {}
            f @ Found::Plain(_) => if spare == Found::Nothing { spare = f },
            f => return f,
        }
    }
    spare
}
/// Des paroles qui continuent après la fin du titre sont celles d'une autre version.
fn ends_within(f: &Found, secs: u64) -> bool {
    !matches!(f, Found::Synced(l) if l.last().is_some_and(|l| l.at > secs * 1000 + 2000))
}
/// Ce que le titre annonce de sa vitesse, par rapport à l'original.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Pace {
    Slow,
    Fast,
    /// « Reverb » seul : même vitesse, ou plus lent sans le dire.
    Echo,
}
impl Pace {
    /// Allongement possible. Au-delà, le titre a été coupé ou prolongé : la durée ne dit plus la vitesse.
    fn allows(self, k: f64) -> bool {
        match self {
            Self::Slow => (1.02..=1.95).contains(&k),
            Self::Fast => (0.5..=0.98).contains(&k),
            Self::Echo => (0.98..=1.8).contains(&k),
        }
    }
}
/// Le titre de l'original, et la vitesse annoncée s'il y en a une.
pub fn pace(name: &str) -> (String, Option<Pace>) {
    const TAGS: [&str; 16] = ["slowed", "slow", "slower", "daycore", "reverb", "reverbed", "reverberated", "sped", "speed", "spedup", "speedup", "nightcore", "fast", "faster", "slowedreverb", "rvb"];
    // Ne disent rien à eux seuls, mais accompagnent les autres.
    const WITH: [&str; 21] = ["super", "extra", "ultra", "very", "perfectly", "to", "perfection", "down", "up", "and", "n", "x", "w", "with", "version", "ver", "edit", "remix", "mix", "bass", "boosted"];
    let words = |t: &str| -> Vec<String> { deunicode::deunicode(t).to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(Into::into).collect() };
    let tag = |w: &String| TAGS.contains(&w.as_str());
    let filler = |w: &String| WITH.contains(&w.as_str()) || w.chars().all(|c| c.is_ascii_digit());
    // « Slow Dancing » ou « Fast Car » sont de vrais titres : un mot seul ne compte qu'entouré de ses pareils.
    let is_tag = |t: &str| { let w = words(t); w.iter().any(tag) && w.iter().all(|w| tag(w) || filler(w)) };
    let mut found: Vec<String> = vec![];
    let mut left = String::new();
    let mut rest = name;
    // Entre parenthèses ou crochets.
    while let Some(i) = rest.find(['(', '[']) {
        let Some(j) = rest[i..].find([')', ']']).map(|j| i + j) else { break };
        left.push_str(&rest[..i]);
        if is_tag(&rest[i + 1..j]) || words(&rest[i + 1..j]).iter().any(|w| ["slowed", "sped", "reverb", "nightcore", "daycore"].contains(&w.as_str())) {
            found.extend(words(&rest[i + 1..j]));
        } else {
            left.push_str(&rest[i..=j]);
        }
        rest = &rest[j + 1..];
    }
    left.push_str(rest);
    // Après un tiret, puis à la toute fin sans rien autour.
    let mut parts: Vec<&str> = left.split(" - ").collect();
    while parts.len() > 1 && is_tag(parts[parts.len() - 1]) {
        found.extend(words(parts.pop().unwrap_or_default()));
    }
    let left = parts.join(" - ");
    let mut tail: Vec<&str> = left.split_whitespace().collect();
    let mut cut = tail.len();
    while cut > 1 && (words(tail[cut - 1]).iter().all(|w| tag(w) || filler(w))) {
        cut -= 1;
    }
    let end: Vec<String> = tail[cut..].iter().flat_map(|w| words(w)).collect();
    // Sans parenthèses, il faut un mot sans équivoque.
    if end.iter().any(|w| ["slowed", "sped", "reverb", "reverbed", "nightcore", "daycore"].contains(&w.as_str())) {
        found.extend(end);
        tail.truncate(cut);
    }
    let has = |l: &[&str]| found.iter().any(|w| l.contains(&w.as_str()));
    let pace = if has(&["sped", "speed", "spedup", "speedup", "nightcore", "fast", "faster"]) {
        Some(Pace::Fast)
    } else if has(&["slowed", "slow", "slower", "daycore", "slowedreverb"]) {
        Some(Pace::Slow)
    } else {
        has(&["reverb", "reverbed", "reverberated", "rvb"]).then_some(Pace::Echo)
    };
    let clean = tail.join(" ").trim_matches(|c: char| c.is_whitespace() || "-+|".contains(c)).to_owned();
    if pace.is_some() && !clean.is_empty() { (clean, pace) } else { (name.to_owned(), None) }
}
/// « Titre - Remastered 2011 » et « Titre (feat. X) » : la base connaît surtout « Titre ».
fn short(name: &str) -> &str {
    let cut = [" - ", " (", " ["].iter().filter_map(|s| name.find(s)).filter(|i| *i > 0).min().unwrap_or(name.len());
    name[..cut].trim()
}
fn plain(t: &str) -> String {
    deunicode::deunicode(t).to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect()
}
/// La version du même titre dont la durée est la plus proche : d'une autre, les paroles seraient décalées.
/// À défaut, l'original, à étirer ou à caler.
fn best(list: &[Value], name: &str, artist: &str, secs: u64, speed: Option<&Pace>) -> Found {
    let (name, artist) = (plain(short(name)), plain(artist));
    let same = |v: &&Value| {
        let (n, a) = (plain(short(&pace(v["trackName"].as_str().unwrap_or_default()).0)), plain(v["artistName"].as_str().unwrap_or_default()));
        n == name && !a.is_empty() && (a.contains(&artist) || artist.contains(&a))
    };
    let gap = |v: &Value| (v["duration"].as_f64().unwrap_or(0.0) - secs as f64).abs();
    let mut ok: Vec<&Value> = list.iter().filter(same).collect();
    ok.sort_by(|a, b| gap(a).total_cmp(&gap(b)));
    let all = || ok.iter().map(|v| (gap(v), read(v)));
    // Les paroles de l'original : une autre version ralentie ne peut pas servir de modèle.
    let long = |v: &Value| v["duration"].as_f64().unwrap_or(0.0);
    let model: Vec<&&Value> = ok.iter().filter(|v| pace(v["trackName"].as_str().unwrap_or_default()).1.is_none() && long(v) > 20.0 && matches!(read(v), Found::Synced(_))).collect();
    // La durée la plus souvent donnée est celle du vrai titre ; les autres sont des directs ou des versions courtes.
    let votes = |v: &Value| model.iter().filter(|o| (long(o) - long(v)).abs() <= 2.0).count();
    let fits = |v: &Value| speed.is_some_and(|p| p.allows(secs as f64 / long(v)));
    let model = model.iter().max_by_key(|v| (fits(v), votes(v)));
    let last = |f: &Found| if let Found::Synced(l) = f { l.last().map(|l| l.at as f64) } else { None };
    // Une fiche à la bonne durée l'emporte, sauf si ses moments sont ceux de l'original recopiés tels quels.
    let copied = |f: &Found| speed.is_some() && model.and_then(|m| Some((last(f)? / last(&read(m))?, secs as f64 / long(m)))).is_some_and(|(r, k)| (r - 1.0).abs() < (r - k).abs());
    if let Some((_, f)) = all().find(|(g, f)| *g <= 3.0 && matches!(f, Found::Synced(_) | Found::Instrumental) && ends_within(f, secs) && !copied(f)) {
        return f;
    }
    if let Some(v) = model {
        if let Found::Synced(lines) = read(v) {
            return Found::Other { lines, secs: long(v), auto: fits(v) };
        }
    }
    all().find(|(_, f)| matches!(f, Found::Plain(_))).map_or(Found::Nothing, |x| x.1)
}
/// Moments montrés par l'utilisateur : dans les paroles, puis dans la musique, en millisecondes.
pub type Marks = Vec<(u64, u64)>;
/// Passe des moments des paroles à ceux de la musique : `moment * k + shift`.
pub fn fit(k: f64, auto: bool, marks: &[(u64, u64)]) -> (f64, f64) {
    let m: Vec<(f64, f64)> = marks.iter().map(|(a, b)| (*a as f64, *b as f64)).collect();
    if let [.., a, b] = m[..] {
        let slope = (b.1 - a.1) / (b.0 - a.0);
        if (b.0 - a.0).abs() >= 8000.0 && (0.4..=2.5).contains(&slope) {
            return (slope, b.1 - slope * b.0);
        }
    }
    let Some((a, b)) = m.last().copied() else { return (k, 0.0) };
    // Ralenti d'un bout à l'autre, le début reste au début : une phrase assez loin donne la vitesse exacte.
    if auto && a >= 15_000.0 && (0.88..=1.12).contains(&(b / a / k)) {
        return (b / a, 0.0);
    }
    (k, b - k * a)
}
/// Ajoute un repère. Deux suffisent : un nouveau remplace celui qui est tout près, sinon le plus ancien.
pub fn mark(marks: &mut Marks, new: (u64, u64)) {
    marks.retain(|m| m.0.abs_diff(new.0) >= 8000);
    marks.push(new);
    if marks.len() > 2 {
        marks.remove(0);
    }
}
impl Found {
    /// Les lignes aux moments de la musique, et s'ils sont connus. `ms` : durée du titre.
    pub fn at(&self, ms: u64, marks: &[(u64, u64)]) -> (Vec<Line>, bool) {
        let (lines, k, auto) = match self {
            Self::Synced(l) => (l, 1.0, false),
            Self::Other { lines, secs, auto: true } => (lines, ms as f64 / 1000.0 / secs, true),
            Self::Other { lines, .. } => (lines, 1.0, false),
            Self::Plain(l) => return (l.iter().map(|t| Line { at: 0, text: t.clone() }).collect(), false),
            _ => return (vec![], false),
        };
        let (k, shift) = fit(k, auto, marks);
        let known = !marks.is_empty() || !matches!(self, Self::Other { auto: false, .. });
        (lines.iter().map(|l| Line { at: (l.at as f64 * k + shift).max(0.0) as u64, text: l.text.clone() }).collect(), known)
    }
    /// Moment d'origine d'une ligne, pour poser un repère. `None` : ces paroles n'en ont pas.
    pub fn origin(&self, i: usize) -> Option<u64> {
        match self {
            Self::Synced(l) | Self::Other { lines: l, .. } => l.get(i).map(|l| l.at),
            _ => None,
        }
    }
}
/// Repères de chaque titre, gardés d'une fois sur l'autre. Ni paroles ni nom de titre.
#[derive(Default)]
pub struct Fits {
    map: HashMap<String, Marks>,
    keep: bool,
}
impl Fits {
    fn path() -> std::path::PathBuf {
        crate::config::data_dir().join("calages.json")
    }
    pub fn load() -> Self {
        Self { map: std::fs::read_to_string(Self::path()).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default(), keep: true }
    }
    pub fn get(&self, uri: &str) -> &[(u64, u64)] {
        self.map.get(uri).map_or(&[], Vec::as_slice)
    }
    pub fn add(&mut self, uri: &str, new: (u64, u64)) {
        mark(self.map.entry(uri.into()).or_default(), new);
        self.save();
    }
    pub fn forget(&mut self, uri: &str) {
        self.map.remove(uri);
        self.save();
    }
    fn save(&self) {
        if let Some(t) = serde_json::to_string(&self.map).ok().filter(|_| self.keep) {
            let _ = crate::config::write_atomic(&Self::path(), &t);
        }
    }
}
fn read(v: &Value) -> Found {
    if v["instrumental"] == true {
        return Found::Instrumental;
    }
    let lines = parse(v["syncedLyrics"].as_str().unwrap_or_default());
    if lines.iter().any(|l| !l.text.is_empty()) {
        return Found::Synced(lines);
    }
    let text: Vec<String> = v["plainLyrics"].as_str().unwrap_or_default().lines().map(|l| l.trim().to_owned()).collect();
    if text.iter().any(|l| !l.is_empty()) { Found::Plain(text) } else { Found::Nothing }
}
/// « 01:23.45 » en millisecondes.
fn moment(t: &str) -> Option<i64> {
    let (m, s) = t.split_once(':')?;
    let s: f64 = s.replace(':', ".").parse().ok()?;
    Some(m.trim().parse::<i64>().ok()? * 60_000 + (s * 1000.0).round() as i64)
}
/// Format LRC : un ou plusieurs moments devant chaque ligne. Les moments de chaque mot sont ignorés.
pub fn parse(lrc: &str) -> Vec<Line> {
    let (mut out, mut offset) = (vec![], 0);
    for raw in lrc.lines() {
        let (mut rest, mut times) = (raw.trim(), vec![]);
        while let Some((tag, after)) = rest.strip_prefix('[').and_then(|r| r.split_once(']')) {
            if let Some(t) = moment(tag) {
                times.push(t);
            } else if let Some(o) = tag.strip_prefix("offset:") {
                offset = o.trim().parse().unwrap_or(0);
            } else if times.is_empty() && !tag.contains(':') {
                break;
            }
            rest = after.trim_start();
        }
        let mut text = String::new();
        let mut left = rest;
        while let Some((before, tail)) = left.split_once('<') {
            text.push_str(before);
            match tail.split_once('>') {
                Some((t, after)) if moment(t).is_some() => left = after,
                _ => {
                    text.push('<');
                    left = tail;
                }
            }
        }
        text.push_str(left);
        let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
        let text = if text.chars().all(|c| !c.is_alphanumeric()) { String::new() } else { text };
        out.extend(times.into_iter().map(|t| (t, text.clone())));
    }
    out.sort_by_key(|l| l.0);
    let all: Vec<Line> = out.into_iter().map(|(t, text)| Line { at: (t - offset).max(0) as u64, text }).collect();
    // Un silence court n'a pas besoin de sa ligne, un long début en mérite une.
    let mut lines = vec![];
    if all.first().is_some_and(|l| l.at > 4000 && !l.text.is_empty()) {
        lines.push(Line { at: 0, text: String::new() });
    }
    for (i, l) in all.iter().enumerate() {
        let long = all.get(i + 1).is_none_or(|n| n.at.saturating_sub(l.at) > 3500);
        if !l.text.is_empty() || (long && lines.last().is_none_or(|p: &Line| !p.text.is_empty())) {
            lines.push(l.clone());
        }
    }
    lines
}
/// La ligne chantée à ce moment.
pub fn current(lines: &[Line], ms: u64) -> Option<usize> {
    lines.partition_point(|l| l.at <= ms).checked_sub(1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Named;
    use serde_json::json;
    fn track(name: &str, artist: &str, album: &str, secs: u64) -> Track {
        Track { uri: format!("spotify:track:{name}"), name: name.into(), artists: vec![Named { name: artist.into(), ..Default::default() }], album: Named { name: album.into(), ..Default::default() }, duration_ms: secs * 1000, ..Default::default() }
    }

    #[test]
    fn lit_le_format_lrc() {
        let l = parse("[ar:Essai]\n[offset:+500]\n[00:10.50]Première <00:11.00>ligne\n[00:20.00][01:05.5] Refrain  \n[00:30.000]\n[00:31.00]après un court silence\n[00:40.00]♪\n[00:55:20]fin (x2) <3\n");
        let got: Vec<_> = l.iter().map(|l| (l.at, l.text.as_str())).collect();
        assert_eq!(got, [(0, ""), (10_000, "Première ligne"), (19_500, "Refrain"), (30_500, "après un court silence"), (39_500, ""), (54_700, "fin (x2) <3"), (65_000, "Refrain")]);
        assert_eq!((current(&l, 9_999), current(&l, 10_000), current(&l, 999_999), current(&l[1..], 5)), (Some(0), Some(1), Some(6), None));
        assert!(parse("").is_empty() && parse("[Refrain]\nsans moment").is_empty());
    }
    #[test]
    fn choisit_la_bonne_version() {
        assert_eq!((short("Sirène - Remastered 2011"), short("Sirène (feat. Z)"), short("(Intro)")), ("Sirène", "Sirène", "(Intro)"));
        let v = |n: &str, a: &str, d: f64, s: Option<&str>, p: &str| json!({"trackName": n, "artistName": a, "duration": d, "instrumental": false, "syncedLyrics": s, "plainLyrics": p});
        let live = v("Sirene", "Lune Basse", 260.0, Some("[00:01.00]live"), "live");
        let good = v("Sirène (Remaster)", "Lune Basse, Nord Vif", 201.0, Some("[00:01.00]bon"), "bon");
        let other = v("Sirène", "Quelqu'un", 200.0, Some("[00:01.00]autre"), "autre");
        let Found::Synced(l) = best(&[live.clone(), other.clone(), good], "Sirène", "Lune Basse", 200, None) else { panic!() };
        assert_eq!(l[0].text, "bon");
        assert!(matches!(best(&[live, other.clone()], "Sirène", "Lune Basse", 200, None), Found::Other { auto: false, secs: 260.0, .. }), "une version live serait décalée : à caler soi-même");
        assert_eq!(best(&[v("Sirène", "Lune Basse", 230.0, None, "un\ndeux")], "Sirène", "Lune Basse", 200, None), Found::Plain(vec!["un".into(), "deux".into()]));
        assert_eq!(best(&[other], "Sirène", "Lune Basse", 200, None), Found::Nothing);
        assert_eq!(read(&json!({"instrumental": true})), Found::Instrumental);
    }
    #[test]
    fn reconnait_les_versions_ralenties() {
        use Pace::*;
        for (name, clean, p) in [
            ("Sirène (Slowed)", "Sirène", Some(Slow)),
            ("Sirène - Super Slowed", "Sirène", Some(Slow)),
            ("Sirène (Extra Slowed + Reverb)", "Sirène", Some(Slow)),
            ("Sirène - Slowed & Reverbed", "Sirène", Some(Slow)),
            ("Sirène (ultra slowed n reverb) [bass boosted]", "Sirène [bass boosted]", Some(Slow)),
            ("sirène slowed + reverb", "sirène", Some(Slow)),
            ("Sirène (Slowed + Reverb Version)", "Sirène", Some(Slow)),
            ("Sirène (feat. Z) - Slowed Down", "Sirène (feat. Z)", Some(Slow)),
            ("Lune Basse - Sirène (super slowed)", "Lune Basse - Sirène", Some(Slow)),
            ("Sirène - Sped Up", "Sirène", Some(Fast)),
            ("Sirène (Nightcore)", "Sirène", Some(Fast)),
            ("Sirène (Reverb)", "Sirène", Some(Echo)),
            // De vrais titres, à ne pas toucher.
            ("Slow Dancing in the Dark", "Slow Dancing in the Dark", None),
            ("Fast Car", "Fast Car", None),
            ("Slow", "Slow", None),
            ("Slow Down", "Slow Down", None),
            ("Turn Up the Speed", "Turn Up the Speed", None),
            ("Sirène - Remastered 2011", "Sirène - Remastered 2011", None),
        ] {
            assert_eq!(pace(name), (clean.to_owned(), p), "{name}");
        }
    }
    #[test]
    fn etire_les_paroles_de_l_original() {
        let v = |n: &str, d: f64| json!({"trackName": n, "artistName": "Lune Basse", "duration": d, "instrumental": false, "syncedLyrics": format!("[00:10.00]{d}\n[01:40.00]fin"), "plainLyrics": ""});
        let list = [v("Sirène", 200.0), v("Sirène", 201.0), v("Sirène (Live)", 190.0), { let mut x = v("Sirène (Slowed)", 300.0); x["syncedLyrics"] = "[00:15.00]a\n[02:30.00]fin".into(); x }];
        let f = best(&list, "Sirène", "Lune Basse", 250, Some(&Pace::Slow));
        let Found::Other { secs, auto: true, .. } = &f else { panic!("{f:?}") };
        assert!((200.0..=201.0).contains(secs), "la durée la plus fréquente : {secs}");
        let (l, timed) = f.at(250_000, &[]);
        assert!(timed && l[2].at.abs_diff(100_000 * 250 / 200) < 700, "{l:?}");
        // Exactement cette version ralentie : ses propres paroles d'abord.
        assert!(matches!(best(&list, "Sirène", "Lune Basse", 300, Some(&Pace::Slow)), Found::Synced(_)));
        // Une fiche « slowed » à la bonne durée, mais aux moments de l'original : elle ne compte pas.
        let mut fake = v("Sirène (Slowed)", 250.0);
        fake["syncedLyrics"] = list[0]["syncedLyrics"].clone();
        let with = [list.as_slice(), &[fake]].concat();
        assert!(matches!(best(&with, "Sirène", "Lune Basse", 250, Some(&Pace::Slow)), Found::Other { auto: true, .. }));
        // Raccourcie, ou remixée : la durée ne dit rien, il faut la caler.
        let f = best(&list, "Sirène", "Lune Basse", 95, Some(&Pace::Slow));
        assert!(matches!(f, Found::Other { auto: false, .. }) && !f.at(95_000, &[]).1 && f.at(95_000, &[(10_000, 4000)]).1);
    }
    #[test]
    fn un_clic_recale() {
        // Vraie vitesse 1,25 ; la durée, allongée par un écho, disait 1,28.
        let (k, s) = fit(1.28, true, &[(100_000, 125_000)]);
        assert!((k - 1.25).abs() < 1e-9 && s == 0.0);
        // Trop près du début pour donner la vitesse : on décale seulement.
        let (k, s) = fit(1.28, true, &[(5000, 7400)]);
        assert!(k == 1.28 && (s - 1000.0).abs() < 1e-6);
        // Remix : un repère décale, deux donnent aussi la vitesse.
        assert_eq!(fit(1.0, false, &[(20_000, 50_000)]), (1.0, 30_000.0));
        let (k, s) = fit(1.0, false, &[(20_000, 50_000), (60_000, 98_000)]);
        assert!((k - 1.2).abs() < 1e-9 && (s - 26_000.0).abs() < 1e-6);
        let mut m = vec![];
        for x in [(20_000, 50_000), (22_000, 51_000), (60_000, 98_000), (90_000, 130_000)] {
            mark(&mut m, x);
        }
        assert_eq!(m, [(60_000, 98_000), (90_000, 130_000)]);
    }
    #[test]
    fn ne_demande_qu_une_fois() {
        let mut s = Store::new(|| {});
        let t = Track { uri: "spotify:track:demo0x0".into(), ..track("Cap au large", "Nord Vif", "", 200) };
        assert!(s.want(&t).is_none());
        let until = Instant::now() + Duration::from_secs(5);
        while s.want(&t).is_none() && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(s.get(&t.uri).is_some());
        let nameless = Track { uri: "spotify:track:x".into(), ..Default::default() };
        assert!(s.want(&nameless).is_none() && !s.map.contains_key(&nameless.uri), "on attend de connaître le titre");
        assert!(s.want(&Track { uri: "spotify:episode:x".into(), ..track("a", "b", "", 9) }).is_none());
    }
    #[test]
    #[ignore = "demande Internet"]
    fn vraies_versions_ralenties() {
        let http = reqwest::blocking::Client::builder().user_agent("DesktopMusicPlayer/1.0").timeout(Duration::from_secs(12)).build().unwrap();
        // Durées inventées : l'original (240 s environ) ralenti ou accéléré d'environ 20 %.
        for (name, artist, secs) in [("Sweater Weather (Slowed + Reverb)", "The Neighbourhood", 300), ("After Dark - Super Slowed", "Mr.Kitty", 330), ("Another Love - extra slowed", "Tom Odell", 305), ("Sweater Weather - Sped Up", "The Neighbourhood", 196), ("After Dark (Nightcore)", "Mr.Kitty", 205), ("Another Love (sped up version)", "Tom Odell", 200)] {
            let t = track(name, artist, "", secs);
            let f = fetch(&http, &t);
            let (l, timed) = f.at(t.duration_ms, &[]);
            let kind = match &f { Found::Other { secs, auto, .. } => format!("original de {secs} s, auto {auto}"), Found::Synced(_) => "version exacte".into(), o => format!("{o:?}").chars().take(20).collect() };
            println!("{name} : {kind}, {} lignes, la derniere a {} s sur {secs}", l.len(), l.last().map_or(0, |l| l.at / 1000));
            assert!(timed && l.len() > 8 && l.last().unwrap().at < t.duration_ms);
        }
    }
    /// Demande Internet. Vérifie la forme des réponses, sans montrer les paroles.
    #[test]
    #[ignore = "demande Internet"]
    fn vraie_base() {
        let http = reqwest::blocking::Client::builder().user_agent("DesktopMusicPlayer/1.0").timeout(Duration::from_secs(12)).build().unwrap();
        for (t, synced) in [(track("I Want to Live", "Borislav Slavov", "Baldur's Gate 3 (Original Game Soundtrack)", 233), true), (track("Bohemian Rhapsody - Remastered 2011", "Queen", "A Night At The Opera (2011 Remaster)", 354), true), (track("Zzqx introuvable 81723", "Personne 5512", "", 200), false)] {
            let f = fetch(&http, &t);
            match (&f, synced) {
                (Found::Synced(l), true) => {
                    assert!(l.len() > 10 && l.windows(2).all(|w| w[0].at <= w[1].at) && l.last().unwrap().at < t.duration_ms, "{}", t.name);
                    println!("{} : {} lignes, de {} à {} ms", t.name, l.len(), l[0].at, l.last().unwrap().at);
                }
                (Found::Nothing, false) => println!("{} : rien, comme prévu", t.name),
                _ => panic!("{} : réponse inattendue", t.name),
            }
        }
    }
}
