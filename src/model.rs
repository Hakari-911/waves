//! Objets musicaux, lus depuis les réponses JSON de l'API Web.
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Cover {
    pub small: Option<String>,
    pub large: Option<String>,
    /// La plus nette, pour le plein écran.
    pub full: Option<String>,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Named {
    pub name: String,
    pub id: String,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Track {
    pub uri: String,
    pub id: String,
    pub name: String,
    pub artists: Vec<Named>,
    pub album: Named,
    pub cover: Cover,
    pub duration_ms: u64,
    pub explicit: bool,
    pub playable: bool,
    pub added_at: String,
}
#[derive(Clone, Debug, Default)]
pub struct Playlist {
    pub id: String,
    pub uri: String,
    pub name: String,
    pub description: String,
    pub owner: Named,
    pub cover: Cover,
    pub total: u32,
    pub collaborative: bool,
}
#[derive(Clone, Debug, Default)]
pub struct Album {
    pub id: String,
    pub uri: String,
    pub name: String,
    pub artists: Vec<Named>,
    pub cover: Cover,
    pub year: String,
    pub kind: String,
}
#[derive(Clone, Debug, Default)]
pub struct Artist {
    pub id: String,
    pub uri: String,
    pub name: String,
    pub cover: Cover,
}
#[derive(Clone, Debug, Default)]
pub struct Device {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub active: bool,
}

pub fn s(v: &Value, key: &str) -> String {
    v[key].as_str().unwrap_or_default().to_owned()
}

impl Cover {
    pub fn parse(images: &Value) -> Self {
        let mut list: Vec<(u64, String)> = images
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|i| Some((i["width"].as_u64().unwrap_or(300), i["url"].as_str()?.to_owned())))
            .collect();
        list.sort_by_key(|x| x.0);
        let pick = |min: u64| list.iter().find(|x| x.0 >= min).or(list.last()).map(|x| x.1.clone());
        Self { small: pick(64), large: pick(300), full: pick(640) }
    }
}

fn named(v: &Value) -> Named {
    Named { name: s(v, "name"), id: s(v, "id") }
}
fn named_list(v: &Value) -> Vec<Named> {
    v.as_array().into_iter().flatten().map(named).collect()
}

impl Track {
    pub fn parse(v: &Value) -> Option<Self> {
        let uri = v["uri"].as_str()?.to_owned();
        let episode = v["type"] == "episode";
        let parent = if episode { &v["show"] } else { &v["album"] };
        let cover = if episode && v["images"].is_array() { &v["images"] } else { &parent["images"] };
        Some(Self {
            id: s(v, "id"),
            name: s(v, "name"),
            artists: if episode { vec![Named { name: s(parent, "name"), id: String::new() }] } else { named_list(&v["artists"]) },
            album: if episode { Named { name: s(parent, "name"), id: String::new() } } else { named(parent) },
            cover: Cover::parse(cover),
            duration_ms: v["duration_ms"].as_u64().unwrap_or(0),
            explicit: v["explicit"].as_bool().unwrap_or(false),
            playable: v["is_playable"].as_bool().unwrap_or(true) && !uri.starts_with("spotify:local"),
            added_at: String::new(),
            uri,
        })
    }
    /// Une ligne de playlist : le morceau est dans `item`, ou `track` dans l'ancien format.
    pub fn parse_entry(v: &Value) -> Option<Self> {
        let inner = if v["item"].is_object() { &v["item"] } else { &v["track"] };
        let mut t = Self::parse(inner)?;
        t.added_at = v["added_at"].as_str().unwrap_or("").chars().take(10).collect();
        Some(t)
    }
    pub fn artist_line(&self) -> String {
        self.artists.iter().map(|a| a.name.as_str()).collect::<Vec<_>>().join(", ")
    }
    pub fn web_url(&self) -> Option<String> {
        web_url(&self.uri)
    }
}

/// `spotify:track:abc` devient `https://open.spotify.com/track/abc`.
pub fn web_url(uri: &str) -> Option<String> {
    let mut p = uri.strip_prefix("spotify:")?.split(':');
    let (kind, id) = (p.next()?, p.next()?);
    let ok = matches!(kind, "track" | "album" | "artist" | "playlist" | "episode" | "show")
        && !id.is_empty()
        && id.chars().all(|c| c.is_ascii_alphanumeric());
    ok.then(|| format!("https://open.spotify.com/{kind}/{id}"))
}

/// Ce que désigne un lien Spotify collé, même au milieu d'un message : (« track », identifiant).
pub fn link(text: &str) -> Option<(&str, &str)> {
    text.split_whitespace().find_map(|w| {
        let w = w.trim_matches(|c: char| !c.is_ascii_alphanumeric());
        let rest = match w.strip_prefix("spotify:") {
            Some(r) => r,
            None => {
                let (host, path) = w.split_once("://").map_or(w, |x| x.1).split_once('/')?;
                if host != "open.spotify.com" && host != "play.spotify.com" {
                    return None;
                }
                // « intl-fr/ » dépend de la langue de celui qui partage.
                path.split_once('/').filter(|(a, _)| a.starts_with("intl-")).map_or(path, |x| x.1)
            }
        };
        let (kind, id) = rest.split_once([':', '/'])?;
        let id = &id[..id.find(|c: char| !c.is_ascii_alphanumeric()).unwrap_or(id.len())];
        (matches!(kind, "track" | "album" | "artist" | "playlist" | "episode" | "show") && id.len() == 22).then_some((kind, id))
    })
}

impl Playlist {
    pub fn parse(v: &Value) -> Option<Self> {
        let count = if v["items"].is_object() { &v["items"] } else { &v["tracks"] };
        Some(Self {
            id: v["id"].as_str()?.to_owned(),
            uri: s(v, "uri"),
            name: s(v, "name"),
            description: unescape(&s(v, "description")),
            owner: Named { name: s(&v["owner"], "display_name"), id: s(&v["owner"], "id") },
            cover: Cover::parse(&v["images"]),
            total: count["total"].as_u64().unwrap_or(0) as u32,
            collaborative: v["collaborative"].as_bool().unwrap_or(false),
        })
    }
}
fn unescape(t: &str) -> String {
    t.replace("&#x27;", "'").replace("&#39;", "'").replace("&quot;", "\"").replace("&#x2F;", "/").replace("&lt;", "<").replace("&gt;", ">").replace("&amp;", "&")
}
impl Album {
    pub fn parse(v: &Value) -> Option<Self> {
        Some(Self {
            id: v["id"].as_str()?.to_owned(),
            uri: s(v, "uri"),
            name: s(v, "name"),
            artists: named_list(&v["artists"]),
            cover: Cover::parse(&v["images"]),
            year: s(v, "release_date").chars().take(4).collect(),
            kind: match v["album_type"].as_str() {
                Some("single") => "Single",
                Some("compilation") => "Compilation",
                _ => "Album",
            }
            .into(),
        })
    }
}
impl Artist {
    pub fn parse(v: &Value) -> Option<Self> {
        Some(Self { id: v["id"].as_str()?.to_owned(), uri: s(v, "uri"), name: s(v, "name"), cover: Cover::parse(&v["images"]) })
    }
}

pub fn clock(ms: u64) -> String {
    let t = ms / 1000;
    if t >= 3600 { format!("{}:{:02}:{:02}", t / 3600, t / 60 % 60, t % 60) } else { format!("{}:{:02}", t / 60, t % 60) }
}
pub fn long_duration(ms: u64) -> String {
    let m = ms / 60_000;
    if m >= 60 { format!("{} h {:02} min", m / 60, m % 60) } else { format!("{m} min") }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn lit_les_deux_formats_de_playlist() {
        let t = json!({"uri":"spotify:track:a1","id":"a1","name":"N","duration_ms":61000,"artists":[{"name":"X","id":"x"}],"album":{"name":"A","id":"a","images":[{"url":"https://i/640","width":640},{"url":"https://i/64","width":64},{"url":"https://i/300","width":300}]}});
        let new = Track::parse_entry(&json!({"added_at":"2026-02-03T10:00:00Z","item":t})).unwrap();
        let old = Track::parse_entry(&json!({"track":t})).unwrap();
        assert_eq!(new.uri, old.uri);
        assert_eq!(new.added_at, "2026-02-03");
        assert_eq!(new.cover.small.as_deref(), Some("https://i/64"));
        assert_eq!(new.cover.large.as_deref(), Some("https://i/300"));
        assert!(new.cover.full.is_some(), "à défaut de 640, la plus grande");
        assert!(Track::parse_entry(&json!({"item":null})).is_none());
    }
    #[test]
    fn liens_et_durees() {
        assert_eq!(web_url("spotify:album:Ab1").as_deref(), Some("https://open.spotify.com/album/Ab1"));
        assert!(web_url("spotify:local:x").is_none());
        assert!(web_url("spotify:track:../x").is_none());
    }
    #[test]
    fn reconnait_un_lien_colle() {
        let id = "4cOdK2wGLETKBW3PvgPWqT";
        for t in [format!("https://open.spotify.com/track/{id}?si=abc"), format!("https://open.spotify.com/intl-fr/track/{id}"), format!("spotify:track:{id}"), format!("écoute ça <https://open.spotify.com/track/{id}> !!"), format!("open.spotify.com/track/{id}")] {
            assert_eq!(link(&t), Some(("track", id)), "{t}");
        }
        assert_eq!(link(&format!("https://open.spotify.com/playlist/{id}")), Some(("playlist", id)));
        for t in ["marée de minuit", "https://open.spotify.com/", "https://open.spotify.com/track/court", "https://exemple.fr/track/4cOdK2wGLETKBW3PvgPWqT", "spotify:user:quelqun"] {
            assert_eq!(link(t), None, "{t}");
        }
        assert_eq!(clock(61_000), "1:01");
        assert_eq!(clock(3_661_000), "1:01:01");
    }
}
