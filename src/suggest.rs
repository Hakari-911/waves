//! Titres qui pourraient plaire, d'après les dernières écoutes.
//!
//! Spotify ne propose plus de recommandations aux apps personnelles. On cherche donc des playlists
//! publiques autour des artistes écoutés récemment : un titre qui revient à côté d'eux a des chances de plaire.
use crate::api::{Api, ApiError, Res};
use crate::model::*;
use rand::seq::SliceRandom;
use std::collections::{HashMap, HashSet};
use std::sync::Mutex;

pub const COUNT: usize = 25;
const ARTISTS: usize = 4;
const LISTS_PER_ARTIST: usize = 2;
const PER_ARTIST: usize = 2;

#[derive(Default, Clone)]
pub struct Suggestions {
    pub tracks: Vec<Track>,
    /// Artistes de départ, montrés à l'utilisateur.
    pub from: Vec<String>,
}
/// Contenu des playlists de l'utilisateur, pour ne pas lui proposer ce qu'il a déjà.
/// Gardé en mémoire tant que leur nombre de titres ne change pas.
#[derive(Default)]
pub struct Owned(Mutex<HashMap<String, (u32, Vec<Track>)>>);

impl Owned {
    /// Vrai seulement si on a déjà lu cette playlist et qu'elle n'a pas changé de taille depuis.
    pub fn contains(&self, p: &Playlist, uri: &str) -> bool {
        self.0.lock().unwrap().get(&p.id).is_some_and(|(n, t)| *n == p.total && t.iter().any(|t| t.uri == uri))
    }
}

/// Même titre sous un autre identifiant : single et album, par exemple.
fn same(t: &Track) -> String {
    crate::video::key(t.artists.first().map_or("", |a| &a.name), &t.name)
}

/// Artistes les plus présents dans les dernières écoutes ; les plus récentes comptent davantage.
fn seeds(recent: &[Track]) -> Vec<(Named, f32)> {
    let mut score: HashMap<&str, (f32, &Named)> = HashMap::new();
    for (i, t) in recent.iter().enumerate() {
        let w = 1.0 / (1.0 + i as f32 * 0.12);
        for (k, a) in t.artists.iter().enumerate().filter(|(_, a)| !a.id.is_empty()) {
            score.entry(&a.id).or_insert((0.0, a)).0 += if k == 0 { w } else { w * 0.5 };
        }
    }
    let mut v: Vec<_> = score.into_values().map(|(s, a)| (a.clone(), s)).collect();
    v.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.id.cmp(&b.0.id)));
    v
}

/// Classe les titres trouvés. Une playlist compte d'autant plus qu'elle ressemble aux écoutes.
fn rank(lists: &[Vec<Track>], seeds: &[(Named, f32)], known: &HashSet<String>) -> Vec<Track> {
    let taste: HashMap<&str, f32> = seeds.iter().map(|(a, w)| (a.id.as_str(), *w)).collect();
    let mut score: HashMap<String, (f32, &Track)> = HashMap::new();
    for l in lists.iter().filter(|l| !l.is_empty()) {
        let near: f32 = l.iter().map(|t| t.artists.iter().filter_map(|a| taste.get(a.id.as_str())).copied().fold(0.0, f32::max)).sum();
        let weight = 0.05 + near / (l.len() as f32).sqrt();
        let mut here = HashSet::new();
        for t in l.iter().filter(|t| t.playable && t.uri.starts_with("spotify:track:")) {
            let k = same(t);
            if known.contains(&k) || known.contains(&t.uri) || !here.insert(k.clone()) {
                continue;
            }
            score.entry(k).or_insert((0.0, t)).0 += weight;
        }
    }
    let mut v: Vec<_> = score.into_values().collect();
    v.sort_by(|a, b| b.0.total_cmp(&a.0).then_with(|| a.1.uri.cmp(&b.1.uri)));
    // Pas plus de deux titres par artiste, pour que la liste reste variée.
    let mut per: HashMap<&str, usize> = HashMap::new();
    v.into_iter()
        .filter(|(_, t)| {
            let n = per.entry(t.artists.first().map_or("", |a| &a.id)).or_default();
            *n += 1;
            *n <= PER_ARTIST
        })
        .map(|(_, t)| t.clone())
        .collect()
}

/// Une panne générale arrête tout ; un contenu refusé ou absent est seulement ignoré.
fn skip<T: Default>(r: Res<T>) -> Res<T> {
    match r {
        Err(ApiError::Other(..)) => Ok(T::default()),
        r => r,
    }
}
fn first_page(api: &Api, playlist: &str) -> Res<Vec<Track>> {
    let mut out = vec![];
    api.paged_tracks(&format!("/playlists/{playlist}/items"), 100, |t, _| {
        out = t;
        false
    })?;
    Ok(out)
}

pub fn make(api: &Api, mine: &[Playlist], me: &str, owned: &Owned) -> Res<Suggestions> {
    let recent = api.recent()?;
    let seeds = seeds(&recent);
    if seeds.is_empty() {
        return Ok(Suggestions::default());
    }
    let mut known: HashSet<String> = recent.iter().flat_map(|t| [t.uri.clone(), same(t)]).collect();
    // Au plus 1 500 titres relus, pour ménager le quota.
    let mut budget: u32 = 1500;
    for p in mine.iter().filter(|p| p.owner.id == me) {
        let cached = owned.0.lock().unwrap().get(&p.id).filter(|(n, _)| *n == p.total).map(|(_, t)| t.clone());
        let tracks = match cached {
            Some(t) => t,
            None if budget == 0 => continue,
            None => {
                let mut t = vec![];
                skip(api.paged_tracks(&format!("/playlists/{}/items", p.id), 100, |page, _| {
                    t.extend(page);
                    budget = budget.saturating_sub(100);
                    budget > 0
                }))?;
                owned.0.lock().unwrap().insert(p.id.clone(), (p.total, t.clone()));
                t
            }
        };
        known.extend(tracks.iter().flat_map(|t| [t.uri.clone(), same(t)]));
    }

    let top = &seeds[..seeds.len().min(ARTISTS)];
    let mut lists = vec![];
    let mut seen: HashSet<String> = mine.iter().map(|p| p.id.clone()).collect();
    for (a, _) in top {
        let mut found: Vec<Playlist> = skip(api.search_playlists(&a.name))?
            .into_iter()
            .filter(|p| p.owner.id != "spotify" && p.total != 0 && p.total <= 1000 && !seen.contains(&p.id))
            .collect();
        // Un tirage différent à chaque heure, pour que la liste change vraiment.
        found.shuffle(&mut rand::rng());
        for p in found.into_iter().take(LISTS_PER_ARTIST) {
            seen.insert(p.id.clone());
            lists.push(skip(first_page(api, &p.id))?);
        }
        // Les titres de l'artiste lui-même complètent la liste.
        let own = skip(api.search_tracks(&format!("artist:\"{}\"", a.name.replace('"', "")), 10))?;
        lists.push(own.into_iter().filter(|t| t.artists.iter().any(|x| x.id == a.id)).collect());
    }

    let mut tracks = rank(&lists, &seeds, &known);
    tracks.truncate(40);
    // Dernier tri : on retire ce qui est déjà dans les titres likés.
    let uris: Vec<&str> = tracks.iter().map(|t| t.uri.as_str()).collect();
    let saved = if uris.is_empty() { vec![] } else { skip(api.are_saved(&uris))? };
    let mut i = 0;
    tracks.retain(|_| {
        i += 1;
        !saved.get(i - 1).copied().unwrap_or(false)
    });
    tracks.truncate(COUNT);
    Ok(Suggestions { tracks, from: top.iter().map(|(a, _)| a.name.clone()).collect() })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(n: &str, artist: &str) -> Track {
        Track { uri: format!("spotify:track:{n}"), id: n.into(), name: n.into(), artists: vec![Named { name: artist.into(), id: artist.into() }], playable: true, ..Default::default() }
    }
    #[test]
    fn les_ecoutes_recentes_comptent_plus() {
        let mut r = vec![t("1", "neuf"), t("2", "neuf")];
        r.extend((0..2).map(|_| t("x", "vieux")));
        assert_eq!(seeds(&r)[0].0.id, "neuf");
        // Écouter souvent finit quand même par compter plus que « juste avant ».
        r.extend((0..3).map(|_| t("x", "vieux")));
        assert_eq!(seeds(&r)[0].0.id, "vieux");
        assert!(seeds(&[]).is_empty());
    }
    #[test]
    fn classement() {
        let s = vec![(Named { name: "A".into(), id: "A".into() }, 1.0)];
        let near = vec![t("a1", "A"), t("bon", "B"), t("deja", "C"), t("b2", "B"), t("b3", "B")];
        let far = vec![t("loin", "D"), t("bon", "B")];
        let known = HashSet::from([same(&t("deja", "C"))]);
        let r = rank(&[near, far], &s, &known);
        let names: Vec<_> = r.iter().map(|t| t.name.as_str()).collect();
        assert_eq!(names[0], "bon", "présent dans deux playlists");
        assert!(!names.contains(&"deja"));
        assert_eq!(*names.last().unwrap(), "loin", "playlist sans rapport en dernier");
        assert_eq!(r.iter().filter(|t| t.artists[0].id == "B").count(), PER_ARTIST);
    }

    /// Parcours complet contre un faux Spotify, avec une playlist refusée et un titre déjà liké.
    #[test]
    fn parcours_complet() {
        use std::io::{Read, Write};
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let api = Api::for_test(format!("http://{}", l.local_addr().unwrap()));
        let calls = std::sync::Arc::new(Mutex::new(vec![]));
        let log = calls.clone();
        std::thread::spawn(move || {
            let track = |n: &str, a: &str| format!(r#"{{"uri":"spotify:track:{n}","id":"{n}","name":"{n}","type":"track","artists":[{{"name":"{a}","id":"{a}"}}]}}"#);
            let page = |v: Vec<String>| format!(r#"{{"next":null,"items":[{}]}}"#, v.iter().map(|t| format!(r#"{{"item":{t}}}"#)).collect::<Vec<_>>().join(","));
            for s in l.incoming() {
                let mut s = s.unwrap();
                let mut b = [0u8; 8192];
                let n = s.read(&mut b).unwrap();
                let line = String::from_utf8_lossy(&b[..n]).lines().next().unwrap().to_owned();
                let (code, body) = if line.contains("recently-played") {
                    ("200 OK", page(vec![track("ecoute", "Lune")]))
                } else if line.contains("/playlists/moi/items") {
                    ("200 OK", page(vec![track("possede", "Nord")]))
                } else if line.contains("/playlists/refusee/items") {
                    ("403 Forbidden", r#"{"error":{"status":403,"message":"non"}}"#.into())
                } else if line.contains("/playlists/ok/items") {
                    ("200 OK", page(vec![track("ecoute", "Lune"), track("possede", "Nord"), track("like", "Est"), track("nouveau", "Sud")]))
                } else if line.contains("type=playlist") {
                    ("200 OK", r#"{"playlists":{"items":[null,{"id":"ok","owner":{"id":"x"},"items":{"total":4}},{"id":"refusee","owner":{"id":"y"},"items":{"total":9}}]}}"#.into())
                } else if line.contains("type=track") {
                    ("200 OK", format!(r#"{{"tracks":{{"items":[{}]}}}}"#, track("autre", "Lune")))
                } else if line.contains("contains") {
                    let uris = line.split("uris=").nth(1).unwrap().split(' ').next().unwrap().to_owned();
                    ("200 OK", format!("[{}]", uris.split("%2C").map(|u| u.ends_with("like").to_string()).collect::<Vec<_>>().join(",")))
                } else {
                    ("500 Oups", String::new())
                };
                log.lock().unwrap().push(line);
                write!(s, "HTTP/1.1 {code}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).unwrap();
            }
        });
        let mine = [Playlist { id: "moi".into(), owner: Named { name: "Moi".into(), id: "me".into() }, total: 1, ..Default::default() }];
        let owned = Owned::default();
        let r = make(&api, &mine, "me", &owned).unwrap();
        let mut names: Vec<_> = r.tracks.iter().map(|t| t.name.as_str()).collect();
        names.sort();
        assert_eq!(names, ["autre", "nouveau"]);
        assert_eq!(r.from, ["Lune"]);
        // L'heure suivante, la playlist inchangée n'est pas relue.
        make(&api, &mine, "me", &owned).unwrap();
        assert_eq!(calls.lock().unwrap().iter().filter(|c| c.contains("/playlists/moi/")).count(), 1);
    }
}
