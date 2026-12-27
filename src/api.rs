//! Client de l'API Web de Spotify, au format en vigueur en décembre 2026.
use crate::auth::{self, RefreshError, Tokens};
use crate::model::*;
use reqwest::{Method, blocking::Client};
use serde_json::{Value, json};
use std::sync::Mutex;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, PartialEq)]
pub enum ApiError {
    LoggedOut,
    Premium,
    NoDevice,
    Quota,
    Slow(u64),
    Net,
    Other(u16, String),
}
impl std::fmt::Display for ApiError {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            Self::LoggedOut => write!(f, "Ta connexion Spotify a expiré. Reconnecte-toi."),
            Self::Premium => write!(f, "Spotify réserve cette action aux comptes Premium."),
            Self::NoDevice => write!(f, "Aucun appareil de lecture. Choisis-en un avec le bouton en bas à droite."),
            Self::Quota => write!(f, "Le quota de ton identifiant Spotify est atteint. Réessaie plus tard."),
            Self::Slow(s) => write!(f, "Spotify demande d'attendre {s} s avant de réessayer."),
            Self::Net => write!(f, "Spotify est injoignable. Vérifie ta connexion Internet."),
            Self::Other(403, m) => write!(f, "Spotify a refusé cette action. {m}"),
            Self::Other(404, _) => write!(f, "Spotify ne trouve pas ce contenu, ou ne le partage pas avec les apps."),
            Self::Other(c, m) => write!(f, "Erreur Spotify {c}. {m}"),
        }
    }
}
pub type Res<T> = Result<T, ApiError>;

pub struct Api {
    pub http: Client,
    base: String,
    client_id: Mutex<String>,
    tokens: Mutex<Option<Tokens>>,
    /// Pause imposée par Spotify, commune à toutes les requêtes.
    wait_until: Mutex<Option<Instant>>,
}

#[derive(Default)]
pub struct SearchResult {
    pub tracks: Vec<Track>,
    pub albums: Vec<Album>,
    pub artists: Vec<Artist>,
    pub playlists: Vec<Playlist>,
}
/// État de lecture vu par l'API, pour un appareil autre que ce PC.
pub struct Remote {
    pub track: Option<Track>,
    pub playing: bool,
    pub position_ms: u64,
    pub volume: Option<u8>,
    pub shuffle: bool,
    pub repeat: String,
    pub context: Option<String>,
    pub device: Device,
}

fn list<T>(v: &Value, f: impl Fn(&Value) -> Option<T>) -> Vec<T> {
    v.as_array().into_iter().flatten().filter_map(f).collect()
}

impl Api {
    pub fn new() -> Self {
        let http = Client::builder().timeout(Duration::from_secs(20)).connect_timeout(Duration::from_secs(8)).user_agent("Waves/0.1").build().expect("client HTTP");
        Self { http, base: "https://api.spotify.com/v1".into(), client_id: Mutex::new(String::new()), tokens: Mutex::new(None), wait_until: Mutex::new(None) }
    }
    /// Client relié à un faux serveur, avec un jeton encore valable.
    #[cfg(test)]
    pub fn for_test(base: String) -> Self {
        let mut api = Self::new();
        api.base = base;
        api.set_session("id", Some(Tokens { access: "jeton".into(), refresh: "r".into(), expires: Instant::now() + Duration::from_secs(600) }));
        api
    }
    pub fn set_session(&self, client_id: &str, tokens: Option<Tokens>) {
        *self.client_id.lock().unwrap() = client_id.into();
        *self.tokens.lock().unwrap() = tokens;
    }

    fn token(&self) -> Res<String> {
        // Le verrou reste pris pendant le renouvellement : un seul à la fois.
        let mut guard = self.tokens.lock().unwrap();
        let t = guard.as_ref().ok_or(ApiError::LoggedOut)?;
        if Instant::now() < t.expires {
            return Ok(t.access.clone());
        }
        let id = self.client_id.lock().unwrap().clone();
        match auth::refresh(&self.http, &id, &t.refresh) {
            Ok(new) => {
                if new.refresh != t.refresh {
                    let _ = auth::save_refresh(&new.refresh);
                }
                let access = new.access.clone();
                *guard = Some(new);
                Ok(access)
            }
            Err(RefreshError::Revoked) => {
                *guard = None;
                auth::forget();
                Err(ApiError::LoggedOut)
            }
            Err(RefreshError::Temporary(m)) => Err(ApiError::Other(0, m)),
        }
    }

    fn call(&self, method: Method, path: &str, query: &[(&str, &str)], body: Option<Value>) -> Res<Value> {
        let mut renewed = false;
        for attempt in 0..3 {
            let pause = self.wait_until.lock().unwrap().and_then(|t| t.checked_duration_since(Instant::now()));
            if let Some(p) = pause {
                if p > Duration::from_secs(6) {
                    return Err(ApiError::Slow(p.as_secs() + 1));
                }
                std::thread::sleep(p);
            }
            let mut r = self.http.request(method.clone(), format!("{}{path}", self.base)).bearer_auth(self.token()?).query(query);
            r = match &body {
                Some(b) => r.json(b),
                // Spotify exige une longueur, même sans contenu.
                None if method != Method::GET => r.header("Content-Length", "0").body(""),
                None => r,
            };
            let r = match r.send() {
                Ok(r) => r,
                // Seule une lecture peut être refaite sans risque de doubler une action.
                Err(_) if method == Method::GET && attempt == 0 => continue,
                Err(_) => return Err(ApiError::Net),
            };
            let code = r.status().as_u16();
            let retry = r.headers().get("retry-after").and_then(|h| h.to_str().ok()).and_then(|h| h.parse::<u64>().ok()).unwrap_or(2);
            let text = r.text().unwrap_or_default();
            let v: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
            match code {
                200..=299 => return Ok(v),
                401 if !renewed => {
                    renewed = true;
                    if let Some(t) = self.tokens.lock().unwrap().as_mut() {
                        t.expires = Instant::now();
                    }
                }
                401 => return Err(ApiError::LoggedOut),
                429 if v["error"]["reason"] == "QUOTA_EXCEEDED" => return Err(ApiError::Quota),
                429 => *self.wait_until.lock().unwrap() = Some(Instant::now() + Duration::from_secs(retry)),
                500..=599 if method == Method::GET && attempt < 2 => std::thread::sleep(Duration::from_millis(400)),
                _ => {
                    return Err(match v["error"]["reason"].as_str() {
                        Some("PREMIUM_REQUIRED") => ApiError::Premium,
                        Some("NO_ACTIVE_DEVICE") => ApiError::NoDevice,
                        // « Device not found », sans autre précision : c'est le lecteur qui manque, pas la musique.
                        _ if code == 404 && path.starts_with("/me/player") => ApiError::NoDevice,
                        _ => ApiError::Other(code, s(&v["error"], "message")),
                    });
                }
            }
        }
        Err(ApiError::Slow(5))
    }
    fn get(&self, path: &str, query: &[(&str, &str)]) -> Res<Value> {
        self.call(Method::GET, path, query, None)
    }

    pub fn me(&self) -> Res<Named> {
        let v = self.get("/me", &[])?;
        let id = s(&v, "id");
        Ok(Named { name: v["display_name"].as_str().unwrap_or(&id).into(), id })
    }
    pub fn playlists(&self) -> Res<Vec<Playlist>> {
        let mut out = vec![];
        for page in 0..20 {
            let v = self.get("/me/playlists", &[("limit", "50"), ("offset", &(page * 50).to_string())])?;
            out.extend(list(&v["items"], Playlist::parse));
            if v["next"].is_null() {
                break;
            }
        }
        Ok(out)
    }
    pub fn playlist(&self, id: &str) -> Res<Playlist> {
        Playlist::parse(&self.get(&format!("/playlists/{id}"), &[])?).ok_or(ApiError::Other(0, "Réponse illisible.".into()))
    }
    /// Donne chaque page dès qu'elle arrive ; `page` renvoie `false` pour arrêter.
    pub fn paged_tracks(&self, path: &str, limit: usize, mut page: impl FnMut(Vec<Track>, bool) -> bool) -> Res<()> {
        let (mut offset, limit_s) = (0, limit.to_string());
        loop {
            let v = self.get(path, &[("limit", &limit_s), ("offset", &offset.to_string())])?;
            let last = v["next"].is_null() || v["items"].as_array().is_none_or(|a| a.is_empty());
            if !page(list(&v["items"], Track::parse_entry), last) || last {
                return Ok(());
            }
            offset += limit;
        }
    }
    pub fn album(&self, id: &str) -> Res<(Album, Vec<Track>)> {
        let v = self.get(&format!("/albums/{id}"), &[])?;
        let album = Album::parse(&v).ok_or(ApiError::Other(0, "Réponse illisible.".into()))?;
        let fix = |v: &Value| {
            let mut t = Track::parse(v)?;
            t.album = Named { name: album.name.clone(), id: album.id.clone() };
            t.cover = album.cover.clone();
            Some(t)
        };
        let mut tracks = list(&v["tracks"]["items"], fix);
        let mut more = !v["tracks"]["next"].is_null();
        while more {
            let p = self.get(&format!("/albums/{id}/tracks"), &[("limit", "50"), ("offset", &tracks.len().to_string())])?;
            let items = list(&p["items"], fix);
            more = !p["next"].is_null() && !items.is_empty();
            tracks.extend(items);
        }
        Ok((album, tracks))
    }
    pub fn artist(&self, id: &str) -> Res<(Artist, Vec<Track>, Vec<Album>)> {
        let a = Artist::parse(&self.get(&format!("/artists/{id}"), &[])?).ok_or(ApiError::Other(0, "Réponse illisible.".into()))?;
        // « Top titres » n'existe plus dans l'API : on passe par la recherche.
        let q = format!("artist:\"{}\"", a.name.replace('"', ""));
        let tracks = self.search_tracks(&q, 10).unwrap_or_default().into_iter().filter(|t| t.artists.iter().any(|x| x.id == a.id)).collect();
        let v = self.get(&format!("/artists/{id}/albums"), &[("include_groups", "album,single"), ("limit", "10")])?;
        Ok((a, tracks, list(&v["items"], Album::parse)))
    }
    pub fn track(&self, id: &str) -> Res<Track> {
        Track::parse(&self.get(&format!("/tracks/{id}"), &[])?).ok_or(ApiError::Other(0, "Réponse illisible.".into()))
    }
    pub fn recent(&self) -> Res<Vec<Track>> {
        let v = self.get("/me/player/recently-played", &[("limit", "50")])?;
        let mut seen = std::collections::HashSet::new();
        Ok(list(&v["items"], Track::parse_entry).into_iter().filter(|t| seen.insert(t.uri.clone())).collect())
    }
    /// `range` : « short_term » (quatre semaines), « medium_term » (six mois) ou « long_term » (un an).
    pub fn top_tracks(&self, range: &str) -> Res<Vec<Track>> {
        Ok(list(&self.get("/me/top/tracks", &[("limit", "50"), ("time_range", range)])?["items"], Track::parse))
    }
    pub fn top_artists(&self, range: &str) -> Res<Vec<Artist>> {
        Ok(list(&self.get("/me/top/artists", &[("limit", "20"), ("time_range", range)])?["items"], Artist::parse))
    }
    pub fn saved_albums(&self) -> Res<Vec<Album>> {
        Ok(list(&self.get("/me/albums", &[("limit", "50")])?["items"], |v| Album::parse(&v["album"])))
    }
    pub fn search(&self, q: &str) -> Res<SearchResult> {
        // 10 résultats par type : c'est le maximum autorisé depuis février 2026.
        let v = self.get("/search", &[("q", q), ("type", "track,artist,album,playlist"), ("limit", "10")])?;
        let mut tracks = list(&v["tracks"]["items"], Track::parse);
        if tracks.len() == 10 {
            if let Ok(p) = self.get("/search", &[("q", q), ("type", "track"), ("limit", "10"), ("offset", "10")]) {
                tracks.extend(list(&p["tracks"]["items"], Track::parse));
            }
        }
        Ok(SearchResult { tracks, albums: list(&v["albums"]["items"], Album::parse), artists: list(&v["artists"]["items"], Artist::parse), playlists: list(&v["playlists"]["items"], Playlist::parse) })
    }
    pub fn search_tracks(&self, q: &str, limit: usize) -> Res<Vec<Track>> {
        let q: String = q.chars().take(240).collect();
        Ok(list(&self.get("/search", &[("q", &q), ("type", "track"), ("limit", &limit.to_string())])?["tracks"]["items"], Track::parse))
    }

    pub fn search_playlists(&self, q: &str) -> Res<Vec<Playlist>> {
        Ok(list(&self.get("/search", &[("q", q), ("type", "playlist"), ("limit", "10")])?["playlists"]["items"], Playlist::parse))
    }

    /// Au plus 40 titres à la fois (limite de Spotify).
    pub fn are_saved(&self, uris: &[&str]) -> Res<Vec<bool>> {
        let v = self.get("/me/library/contains", &[("uris", &uris[..uris.len().min(40)].join(","))])?;
        Ok(v.as_array().into_iter().flatten().map(|b| b.as_bool().unwrap_or(false)).collect())
    }
    pub fn is_saved(&self, uri: &str) -> Res<bool> {
        Ok(self.get("/me/library/contains", &[("uris", uri)])?[0].as_bool().unwrap_or(false))
    }
    pub fn set_saved(&self, uri: &str, saved: bool) -> Res<()> {
        self.call(if saved { Method::PUT } else { Method::DELETE }, "/me/library", &[("uris", uri)], None).map(drop)
    }
    pub fn create_playlist(&self, name: &str, description: &str) -> Res<Playlist> {
        let name: String = name.chars().take(100).collect();
        let description: String = description.replace('\n', " ").chars().take(300).collect();
        let v = self.call(Method::POST, "/me/playlists", &[], Some(json!({"name": name, "description": description, "public": false})))?;
        Playlist::parse(&v).ok_or(ApiError::Other(0, "Réponse illisible.".into()))
    }
    pub fn add_to_playlist(&self, id: &str, uris: &[String]) -> Res<()> {
        for part in uris.chunks(100) {
            self.call(Method::POST, &format!("/playlists/{id}/items"), &[], Some(json!({"uris": part})))?;
        }
        Ok(())
    }
    pub fn remove_from_playlist(&self, id: &str, uri: &str) -> Res<()> {
        self.call(Method::DELETE, &format!("/playlists/{id}/items"), &[], Some(json!({"items": [{"uri": uri}]}))).map(drop)
    }

    /// Adresses des éléments d'une playlist à partir de `offset`. `None` : un élément que Waves n'affiche pas.
    fn places(&self, id: &str, offset: usize, limit: usize) -> Res<(Vec<Option<String>>, bool)> {
        let v = self.get(&format!("/playlists/{id}/items"), &[("limit", &limit.to_string()), ("offset", &offset.to_string())])?;
        Ok((v["items"].as_array().into_iter().flatten().map(|v| Track::parse_entry(v).map(|t| t.uri)).collect(), !v["next"].is_null()))
    }
    /// Déplace un titre dans une playlist. `from` et `to` : places à l'écran, avec le titre qui s'y trouve.
    /// Faux : la playlist n'est plus celle qu'on affiche, et rien n'a été touché.
    pub fn move_item(&self, id: &str, from: (usize, &str), to: (usize, &str)) -> Res<bool> {
        let there = |(n, uri): (usize, &str)| Ok(self.places(id, n, 1)?.0.first() == Some(&Some(uri.to_owned())));
        let (mut a, mut b) = (from.0, to.0);
        if !(there(from)? && there(to)?) {
            // Des éléments invisibles décalent peut-être les places : on relit toute la liste pour les retrouver.
            let (mut all, mut more) = (vec![], true);
            while more {
                let (part, next) = self.places(id, all.len(), 100)?;
                more = next && !part.is_empty();
                all.extend(part);
            }
            let seen: Vec<(usize, &String)> = all.iter().enumerate().filter_map(|(k, u)| Some((k, u.as_ref()?))).collect();
            let find = |(n, uri): (usize, &str)| seen.get(n).filter(|x| x.1 == uri).map(|x| x.0);
            let (Some(x), Some(y)) = (find(from), find(to)) else { return Ok(false) };
            (a, b) = (x, y);
        }
        // Jamais de « uris » ici : cette même adresse remplacerait alors toute la playlist.
        let body = json!({"range_start": a, "insert_before": if b > a { b + 1 } else { b }, "range_length": 1});
        self.call(Method::PUT, &format!("/playlists/{id}/items"), &[], Some(body)).map(|_| true)
    }

    pub fn devices(&self) -> Res<Vec<Device>> {
        Ok(list(&self.get("/me/player/devices", &[])?["devices"], |d| {
            Some(Device { id: d["id"].as_str()?.into(), name: s(d, "name"), kind: s(d, "type"), active: d["is_active"].as_bool().unwrap_or(false) })
        }))
    }
    pub fn playback(&self) -> Res<Option<Remote>> {
        let v = self.get("/me/player", &[("additional_types", "track,episode")])?;
        if !v.is_object() {
            return Ok(None);
        }
        let d = &v["device"];
        Ok(Some(Remote {
            track: Track::parse(&v["item"]),
            playing: v["is_playing"].as_bool().unwrap_or(false),
            position_ms: v["progress_ms"].as_u64().unwrap_or(0),
            volume: d["volume_percent"].as_u64().map(|x| x as u8),
            shuffle: v["shuffle_state"].as_bool().unwrap_or(false),
            repeat: s(&v, "repeat_state"),
            context: v["context"]["uri"].as_str().map(Into::into),
            device: Device { id: s(d, "id"), name: s(d, "name"), kind: s(d, "type"), active: true },
        }))
    }
    /// Titre en cours selon Spotify au moment de la réponse, puis la suite.
    pub fn queue(&self) -> Res<(Option<String>, Vec<Track>)> {
        let v = self.get("/me/player/queue", &[])?;
        Ok((v["currently_playing"]["uri"].as_str().map(Into::into), list(&v["queue"], Track::parse)))
    }
    pub fn play(&self, device: &str, body: Option<Value>) -> Res<()> {
        self.call(Method::PUT, "/me/player/play", &[("device_id", device)], body).map(drop)
    }
    pub fn transfer(&self, device: &str, play: bool) -> Res<()> {
        self.call(Method::PUT, "/me/player", &[], Some(json!({"device_ids": [device], "play": play}))).map(drop)
    }
    /// Commandes simples : `pause`, `next`, `seek?position_ms=…`, etc.
    pub fn player(&self, method: Method, command: &str, query: &[(&str, &str)]) -> Res<()> {
        self.call(method, &format!("/me/player/{command}"), query, None).map(drop)
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use std::io::{Read, Write};

    /// Faux serveur : donne les réponses dans l'ordre et note les requêtes reçues.
    pub fn server(answers: Vec<(&'static str, &'static str, &'static str)>) -> (Api, std::thread::JoinHandle<Vec<String>>) {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let api = Api::for_test(format!("http://{}", l.local_addr().unwrap()));
        let h = std::thread::spawn(move || {
            answers.into_iter().map(|(status, headers, body)| {
                let mut s = l.accept().unwrap().0;
                let (mut buf, mut b) = (vec![], [0u8; 4096]);
                loop {
                    let n = s.read(&mut b).unwrap();
                    buf.extend_from_slice(&b[..n]);
                    let t = String::from_utf8_lossy(&buf).to_lowercase();
                    if let Some(i) = t.find("\r\n\r\n") {
                        let len = t.split("content-length: ").nth(1).and_then(|x| x.split("\r\n").next()).map_or(0, |x| x.parse().unwrap());
                        if buf.len() >= i + 4 + len { break }
                    }
                }
                write!(s, "HTTP/1.1 {status}\r\n{headers}Content-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).unwrap();
                String::from_utf8(buf).unwrap()
            }).collect()
        });
        (api, h)
    }

    #[test]
    fn attend_puis_reessaie_apres_429() {
        let (api, h) = server(vec![("429 Too Many Requests", "Retry-After: 1\r\n", "{}"), ("200 OK", "", "[true]")]);
        let start = Instant::now();
        assert_eq!(api.is_saved("spotify:track:a"), Ok(true));
        assert!(start.elapsed() >= Duration::from_millis(900));
        let r = h.join().unwrap();
        assert!(r[1].starts_with("GET /me/library/contains?uris=spotify%3Atrack%3Aa "), "{}", r[1]);
        assert!(r[1].to_lowercase().contains("authorization: bearer jeton"));
    }
    #[test]
    fn quota_et_appareil_absent() {
        let (api, _h) = server(vec![("429 Too Many Requests", "", r#"{"error":{"status":429,"reason":"QUOTA_EXCEEDED"}}"#)]);
        assert_eq!(api.me().err(), Some(ApiError::Quota));
        let (api, _h) = server(vec![("404 Not Found", "", r#"{"error":{"status":404,"reason":"NO_ACTIVE_DEVICE"}}"#)]);
        assert_eq!(api.player(Method::PUT, "pause", &[]), Err(ApiError::NoDevice));
        let absent = r#"{"error":{"status":404,"message":"Device not found"}}"#;
        let (api, _h) = server(vec![("404 Not Found", "", absent), ("404 Not Found", "", absent)]);
        assert_eq!(api.play("x", None), Err(ApiError::NoDevice));
        assert!(matches!(api.track("x"), Err(ApiError::Other(404, _))));
    }
    #[test]
    fn rien_en_lecture() {
        let (api, _h) = server(vec![("204 No Content", "", "")]);
        assert!(matches!(api.playback(), Ok(None)));
    }
    #[test]
    fn ajoute_par_paquets_de_cent() {
        let (api, h) = server(vec![("201 Created", "", "{}"), ("201 Created", "", "{}")]);
        let uris: Vec<String> = (0..130).map(|i| format!("spotify:track:{i}")).collect();
        api.add_to_playlist("p", &uris).unwrap();
        let r = h.join().unwrap();
        assert!(r[0].starts_with("POST /playlists/p/items "));
        assert_eq!(r.iter().map(|r| r.matches("spotify:track:").count()).collect::<Vec<_>>(), [100, 30]);
    }
    #[test]
    fn deplace_un_titre() {
        const A: &str = r#"{"next":null,"items":[{"item":{"uri":"spotify:track:a","name":"A"}}]}"#;
        const D: &str = r#"{"next":null,"items":[{"item":{"uri":"spotify:track:d","name":"D"}}]}"#;
        // La playlist cache un élément disparu (null) avant « d ».
        const ALL: &str = r#"{"next":null,"items":[{"item":{"uri":"spotify:track:a","name":"A"}},{"item":null},{"item":{"uri":"spotify:track:c","name":"C"}},{"item":{"uri":"spotify:track:d","name":"D"}}]}"#;
        let body = |r: &str| serde_json::from_str::<Value>(r.split("\r\n\r\n").nth(1).unwrap()).unwrap();
        let (a, d) = ("spotify:track:a", "spotify:track:d");
        let (api, h) = server(vec![("200 OK", "", A), ("200 OK", "", D), ("200 OK", "", "{}")]);
        assert_eq!(api.move_item("p", (0, a), (3, d)), Ok(true));
        let r = h.join().unwrap();
        assert!(r[2].starts_with("PUT /playlists/p/items "));
        assert_eq!(body(&r[2]), json!({"range_start": 0, "insert_before": 4, "range_length": 1}));
        let (api, h) = server(vec![("200 OK", "", D), ("200 OK", "", A), ("200 OK", "", "{}")]);
        assert_eq!(api.move_item("p", (3, d), (0, a)), Ok(true));
        assert_eq!(body(&h.join().unwrap()[2])["insert_before"], 0);
        // À l'écran, « d » est troisième ; chez Spotify, quatrième.
        let (api, h) = server(vec![("200 OK", "", A), ("200 OK", "", ALL), ("200 OK", "", "{}")]);
        assert_eq!(api.move_item("p", (2, d), (0, a)), Ok(true));
        assert_eq!(body(&h.join().unwrap()[2]), json!({"range_start": 3, "insert_before": 0, "range_length": 1}));
        // Modifiée ailleurs entre-temps : on ne touche à rien.
        let (api, h) = server(vec![("200 OK", "", A), ("200 OK", "", ALL)]);
        assert_eq!(api.move_item("p", (1, d), (0, a)), Ok(false));
        assert!(h.join().unwrap().iter().all(|r| r.starts_with("GET ")));
    }
    #[test]
    fn enchaine_les_pages() {
        let page = r#"{"next":"x","items":[{"item":{"uri":"spotify:track:1","name":"A"}}]}"#;
        let (api, h) = server(vec![("200 OK", "", page), ("200 OK", "", r#"{"next":null,"items":[{"item":null},{"item":{"uri":"spotify:track:2","name":"B"}}]}"#)]);
        let mut got = vec![];
        api.paged_tracks("/playlists/p/items", 100, |t, last| { got.push((t.len(), last)); true }).unwrap();
        assert_eq!(got, [(1, false), (1, true)]);
        assert!(h.join().unwrap()[1].contains("offset=100"));
    }
}
