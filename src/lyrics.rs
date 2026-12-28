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
    Instrumental,
    Nothing,
    /// Pas de réponse : à redemander après ce moment.
    Later(Instant),
}
impl Found {
    pub fn readable(&self) -> bool {
        matches!(self, Self::Synced(_) | Self::Plain(_))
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
    match ask("/api/get", &[("track_name", &t.name), ("artist_name", artist), ("album_name", &t.album.name), ("duration", &secs_text)]) {
        Err(l) => return l,
        Ok(Some(v)) => match read(&v) {
            f @ (Found::Synced(_) | Found::Instrumental) => return f,
            _ => {}
        },
        Ok(None) => {}
    }
    std::thread::sleep(Duration::from_millis(300));
    match ask("/api/search", &[("track_name", short(&t.name)), ("artist_name", artist)]) {
        Err(l) => l,
        Ok(v) => best(v.as_ref().and_then(Value::as_array).map_or(&[], Vec::as_slice), &t.name, artist, secs),
    }
}
/// « Titre - Remastered 2011 » et « Titre (feat. X) » : la base connaît surtout « Titre ».
fn short(name: &str) -> &str {
    let cut = [" - ", " (", " ["].iter().filter_map(|s| name.find(s)).filter(|i| *i > 0).min().unwrap_or(name.len());
    name[..cut].trim()
}
fn plain(t: &str) -> String {
    deunicode::deunicode(t).to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect()
}
/// Remix, version ralentie ou accélérée : les paroles de l'original n'y tombent pas juste.
fn remade(name: &str) -> bool {
    const WORDS: [&str; 11] = ["remix", "rmx", "mashup", "bootleg", "slowed", "sped", "spedup", "reverb", "reverbed", "nightcore", "daycore"];
    deunicode::deunicode(name).to_lowercase().split(|c: char| !c.is_alphanumeric()).any(|w| WORDS.contains(&w))
}
/// La version du même titre dont la durée est la plus proche : d'une autre, les paroles seraient décalées.
fn best(list: &[Value], name: &str, artist: &str, secs: u64) -> Found {
    let other = remade(name);
    let (name, artist) = (plain(short(name)), plain(artist));
    let same = |v: &&Value| {
        let (n, a) = (plain(short(v["trackName"].as_str().unwrap_or_default())), plain(v["artistName"].as_str().unwrap_or_default()));
        n == name && remade(v["trackName"].as_str().unwrap_or_default()) == other && !a.is_empty() && (a.contains(&artist) || artist.contains(&a))
    };
    let gap = |v: &Value| (v["duration"].as_f64().unwrap_or(0.0) - secs as f64).abs();
    let mut ok: Vec<&Value> = list.iter().filter(same).collect();
    ok.sort_by(|a, b| gap(a).total_cmp(&gap(b)));
    let all = || ok.iter().map(|v| (gap(v), read(v)));
    all().find(|(g, f)| *g <= 3.0 && matches!(f, Found::Synced(_) | Found::Instrumental)).or_else(|| all().find(|(_, f)| matches!(f, Found::Plain(_)))).map_or(Found::Nothing, |x| x.1)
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
        let Found::Synced(l) = best(&[live.clone(), other.clone(), good], "Sirène", "Lune Basse", 200) else { panic!() };
        assert_eq!(l[0].text, "bon");
        assert_eq!(best(&[live, other.clone()], "Sirène", "Lune Basse", 200), Found::Nothing, "une version live serait décalée");
        assert_eq!(best(&[v("Sirène", "Lune Basse", 230.0, None, "un\ndeux")], "Sirène", "Lune Basse", 200), Found::Plain(vec!["un".into(), "deux".into()]));
        assert_eq!(best(&[other], "Sirène", "Lune Basse", 200), Found::Nothing);
        assert_eq!(read(&json!({"instrumental": true})), Found::Instrumental);
    }
    #[test]
    fn un_remix_ne_prend_pas_les_paroles_de_l_original() {
        let v = |n: &str| json!({"trackName": n, "artistName": "Lune Basse", "duration": 200.0, "instrumental": false, "syncedLyrics": "[00:01.00]a", "plainLyrics": "a"});
        for name in ["Sirène (Slowed + Reverb)", "Sirène - Sped Up", "Sirène - Nord Vif Remix", "Sirène (Nightcore)"] {
            assert_eq!(best(&[v("Sirène")], name, "Lune Basse", 200), Found::Nothing, "{name}");
            assert!(matches!(best(&[v("Sirène"), v(name)], name, "Lune Basse", 200), Found::Synced(_)), "{name} a ses propres paroles");
            assert_eq!(best(&[v(name)], "Sirène", "Lune Basse", 200), Found::Nothing, "ni l'inverse : {name}");
        }
        assert!(!remade("Slow Dancing in the Dark") && !remade("Sirène - Remastered 2011"));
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
