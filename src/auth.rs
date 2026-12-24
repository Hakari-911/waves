//! Connexion au compte (OAuth avec PKCE). Le mot de passe n'est tapé que sur la page de Spotify.
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use rand::Rng;
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

pub const CREATE_PAGE: &str = "https://developer.spotify.com/dashboard/create";
pub const REDIRECT: &str = "http://127.0.0.1:8898/callback";
const SCOPES: &str = "user-read-private playlist-read-private playlist-read-collaborative playlist-modify-private \
playlist-modify-public user-library-read user-library-modify user-read-playback-state user-modify-playback-state \
user-read-currently-playing user-read-recently-played user-top-read user-follow-read user-follow-modify";

pub struct Tokens {
    pub access: String,
    pub refresh: String,
    pub expires: Instant,
}

pub enum RefreshError {
    /// L'accès a expiré ou a été retiré : il faut se reconnecter.
    Revoked,
    /// Panne passagère : on garde la connexion.
    Temporary(String),
}

fn random(n: usize) -> String {
    let mut b = vec![0u8; n];
    rand::rng().fill(&mut b[..]);
    URL_SAFE_NO_PAD.encode(b)
}
fn challenge(verifier: &str) -> String {
    URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()))
}

pub fn login(http: &reqwest::blocking::Client, client_id: &str, cancel: &AtomicBool) -> Result<Tokens, String> {
    // Avec PKCE, Spotify accepte un autre port si celui déclaré est pris.
    let listener = TcpListener::bind("127.0.0.1:8898")
        .or_else(|_| TcpListener::bind("127.0.0.1:0"))
        .map_err(|e| format!("Impossible d'attendre la réponse de Spotify : {e}"))?;
    listener.set_nonblocking(true).map_err(|e| e.to_string())?;
    let port = listener.local_addr().map_err(|e| e.to_string())?.port();
    let redirect = format!("http://127.0.0.1:{port}/callback");
    let (verifier, state) = (random(64), random(24));
    let url = reqwest::Url::parse_with_params(
        "https://accounts.spotify.com/authorize",
        &[
            ("client_id", client_id),
            ("response_type", "code"),
            ("redirect_uri", &redirect),
            ("scope", SCOPES),
            ("state", &state),
            ("code_challenge_method", "S256"),
            ("code_challenge", &challenge(&verifier)),
        ],
    )
    .map_err(|e| e.to_string())?;
    open::that_detached(url.as_str()).map_err(|e| format!("Impossible d'ouvrir le navigateur : {e}"))?;

    let end = Instant::now() + Duration::from_secs(300);
    let code = loop {
        if cancel.load(Ordering::Relaxed) {
            // Voulu par l'utilisateur : pas de message d'erreur.
            return Err(String::new());
        }
        if Instant::now() > end {
            return Err("Aucune réponse de Spotify après 5 minutes. Réessaie.".into());
        }
        match listener.accept() {
            Ok((stream, _)) => {
                if let Some(result) = handle(stream, &state) {
                    break result?;
                }
            }
            Err(_) => std::thread::sleep(Duration::from_millis(80)),
        }
    };
    let form = [("grant_type", "authorization_code"), ("code", &code), ("redirect_uri", &redirect), ("client_id", client_id), ("code_verifier", &verifier)];
    let r = http.post("https://accounts.spotify.com/api/token").form(&form).send().map_err(|_| "Spotify est injoignable. Vérifie ta connexion Internet.".to_string())?;
    if !r.status().is_success() {
        let v: serde_json::Value = r.json().unwrap_or_default();
        return Err(format!("Spotify a refusé la connexion ({}). Vérifie le Client ID et l'adresse de redirection.", v["error"].as_str().unwrap_or("erreur")));
    }
    let v: serde_json::Value = r.json().map_err(|e| e.to_string())?;
    parse_tokens(&v, "").ok_or_else(|| "Réponse de Spotify illisible.".into())
}

fn parse_tokens(v: &serde_json::Value, old_refresh: &str) -> Option<Tokens> {
    Some(Tokens {
        access: v["access_token"].as_str()?.into(),
        refresh: v["refresh_token"].as_str().unwrap_or(old_refresh).into(),
        // On renouvelle une minute avant la fin.
        expires: Instant::now() + Duration::from_secs(v["expires_in"].as_u64().unwrap_or(3600).saturating_sub(60)),
    })
}

/// `None` : requête sans rapport (favicon, autre page), on continue d'attendre.
fn handle(mut stream: TcpStream, state: &str) -> Option<Result<String, String>> {
    let _ = stream.set_nonblocking(false);
    let _ = stream.set_read_timeout(Some(Duration::from_secs(3)));
    let mut buf = [0u8; 8192];
    let mut n = 0;
    while n < buf.len() && !buf[..n].windows(2).any(|w| w == b"\r\n") {
        match stream.read(&mut buf[n..]) {
            Ok(0) | Err(_) => break,
            Ok(k) => n += k,
        }
    }
    let line = String::from_utf8_lossy(&buf[..n]).lines().next().unwrap_or("").to_owned();
    let result = parse_callback(&line, state);
    let (status, text) = match &result {
        Some(Ok(_)) => ("200 OK", "C'est bon, tu es connecté. Tu peux fermer cette page et revenir dans Waves."),
        Some(Err(_)) => ("400 Bad Request", "La connexion n'a pas abouti. Reviens dans Waves pour réessayer."),
        None => ("404 Not Found", "Rien ici."),
    };
    let body = format!("<!doctype html><html lang=fr><meta charset=utf-8><title>Waves</title><body style=\"margin:0;height:100vh;display:grid;place-items:center;background:#1b222b;color:#eef1fb;font:18px Segoe UI,sans-serif\"><p style=\"padding:32px 40px;border-radius:16px;background:#232c36;border:1px solid #434b66\">{text}</p>");
    let _ = write!(stream, "HTTP/1.1 {status}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\nCache-Control: no-store\r\n\r\n{body}", body.len());
    result
}

fn parse_callback(line: &str, state: &str) -> Option<Result<String, String>> {
    let path = line.strip_prefix("GET ")?.split(' ').next()?;
    let url = reqwest::Url::parse(&format!("http://127.0.0.1{path}")).ok()?;
    if url.path() != "/callback" {
        return None;
    }
    let get = |k: &str| url.query_pairs().find(|(a, _)| a == k).map(|(_, b)| b.into_owned());
    // Un `state` différent ne vient pas de notre demande : on l'ignore.
    if get("state").as_deref() != Some(state) {
        return None;
    }
    if let Some(e) = get("error") {
        return Some(Err(if e == "access_denied" { "Tu as refusé l'accès sur la page de Spotify.".into() } else { format!("Spotify a répondu : {e}") }));
    }
    get("code").map(Ok)
}

pub fn refresh(http: &reqwest::blocking::Client, client_id: &str, token: &str) -> Result<Tokens, RefreshError> {
    let r = http
        .post("https://accounts.spotify.com/api/token")
        .form(&[("grant_type", "refresh_token"), ("refresh_token", token), ("client_id", client_id)])
        .send()
        .map_err(|_| RefreshError::Temporary("Spotify est injoignable. Vérifie ta connexion Internet.".into()))?;
    let status = r.status();
    let v: serde_json::Value = r.json().unwrap_or_default();
    if status.is_success() {
        return parse_tokens(&v, token).ok_or(RefreshError::Temporary("Réponse de Spotify illisible.".into()));
    }
    match v["error"].as_str() {
        Some("invalid_grant") => Err(RefreshError::Revoked),
        Some(e) => Err(RefreshError::Temporary(format!("Spotify a refusé de renouveler la connexion ({e})."))),
        None => Err(RefreshError::Temporary(format!("Spotify a répondu {status}."))),
    }
}

/// Le jeton est gardé dans le Gestionnaire d'identification de Windows.
fn entry(app: &str) -> Option<keyring::Entry> {
    keyring::Entry::new(app, if std::env::var_os("WAVES_DATA").is_some() { "essai" } else { "spotify" }).ok()
}
const OLD_NAME: &str = "Ondine";
pub fn load_refresh() -> Option<String> {
    let read = |app: &str| entry(app)?.get_password().ok().filter(|t| !t.is_empty());
    read("Waves").or_else(|| {
        // Connexion faite sous l'ancien nom : on la déplace, puis on efface l'ancienne.
        let t = read(OLD_NAME)?;
        if save_refresh(&t).is_ok() {
            entry(OLD_NAME)?.delete_credential().ok();
        }
        Some(t)
    })
}
pub fn save_refresh(t: &str) -> Result<(), String> {
    entry("Waves").ok_or("Coffre Windows indisponible")?.set_password(t).map_err(|e| e.to_string())
}
pub fn forget() {
    for e in ["Waves", OLD_NAME].into_iter().filter_map(entry) {
        let _ = e.delete_credential();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pkce_exemple_de_la_norme() {
        // Exemple de la RFC 7636, annexe B.
        assert_eq!(challenge("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"), "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM");
        assert!((43..=128).contains(&random(64).len()));
    }
    /// Utilise l'entrée d'essai du coffre Windows, jamais la vraie : `WAVES_DATA=… cargo test -- --ignored`.
    #[test]
    #[ignore = "écrit dans le coffre Windows"]
    fn reprend_la_connexion_de_l_ancien_nom() {
        assert!(std::env::var_os("WAVES_DATA").is_some(), "sans WAVES_DATA, ce serait la vraie connexion");
        forget();
        entry(OLD_NAME).unwrap().set_password("jeton-essai").unwrap();
        assert_eq!(load_refresh().as_deref(), Some("jeton-essai"));
        assert_eq!(entry("Waves").unwrap().get_password().unwrap(), "jeton-essai");
        assert!(entry(OLD_NAME).unwrap().get_password().is_err(), "l'ancienne entrée doit disparaître");
        forget();
        assert_eq!(load_refresh(), None);
    }
    #[test]
    fn retour_du_navigateur() {
        assert_eq!(parse_callback("GET /callback?code=abc&state=s1 HTTP/1.1", "s1"), Some(Ok("abc".into())));
        assert_eq!(parse_callback("GET /callback?code=abc&state=autre HTTP/1.1", "s1"), None);
        assert_eq!(parse_callback("GET /favicon.ico HTTP/1.1", "s1"), None);
        assert!(matches!(parse_callback("GET /callback?error=access_denied&state=s1 HTTP/1.1", "s1"), Some(Err(_))));
    }
}
