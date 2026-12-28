//! Statut « Écoute Waves » sur Discord.
//!
//! Waves parle à l'app Discord ouverte sur ce PC, par le canal qu'elle prévoit pour cela. Il n'y a ni
//! compte ni mot de passe : seulement le numéro, public, d'une app créée chez Discord, qui donne le nom affiché.
use crate::model::Track;
use serde_json::{Value, json};
use std::collections::VecDeque;
use std::io::{self, Read, Write};
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

/// Numéro de l'app « Waves » chez Discord. S'il est rempli ici, plus personne n'a à en créer une.
pub const APP_ID: &str = "";
pub const PAGE: &str = "https://discord.com/developers/applications";

/// Discord accepte cinq changements toutes les vingt secondes.
const QUOTA: (usize, Duration) = (5, Duration::from_secs(20));
/// Laisse finir une rafale de sauts avant d'annoncer un titre.
const CALM: Duration = Duration::from_millis(700);
const RETRY: Duration = Duration::from_secs(15);

pub fn is_id(t: &str) -> bool {
    (17..=20).contains(&t.len()) && t.bytes().all(|c| c.is_ascii_digit())
}

/// Ce que Discord doit montrer.
#[derive(Clone, PartialEq, Debug)]
pub struct Card {
    track: Track,
    /// Début du titre, en secondes depuis 1970.
    start: i64,
    /// Niveau et prestige, après le nom de l'artiste.
    badge: Option<String>,
}
impl Card {
    pub fn new(track: &Track, position_ms: u64) -> Self {
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_millis() as i64;
        Self { track: track.clone(), start: (now - position_ms as i64) / 1000, badge: None }
    }
    pub fn with(self, badge: Option<String>) -> Self {
        Self { badge, ..self }
    }
    /// Un petit écart de position ne vaut pas un nouvel envoi.
    pub fn same(&self, o: &Self) -> bool {
        self.track == o.track && self.badge == o.badge && (self.start - o.start).abs() <= 2
    }
    fn json(&self) -> Value {
        let t = &self.track;
        // Discord refuse un texte d'un seul caractère, ou de plus de 128.
        let text = |s: &str| {
            let mut s: String = s.trim().chars().take(120).collect();
            while s.chars().count() < 2 {
                s.push('\u{200b}');
            }
            s
        };
        let state = match &self.badge {
            // Une longue liste d'artistes laisse sa place au niveau.
            Some(b) => { let who: String = t.artist_line().chars().take(118 - b.chars().count().min(60)).collect(); format!("{} · {b}", who.trim()) }
            None => t.artist_line(),
        };
        let mut a = json!({
            "name": "Waves", "type": 2, "status_display_type": 0, "instance": false,
            "details": text(&t.name), "state": text(&state),
            "timestamps": {"start": self.start, "end": self.start + (t.duration_ms / 1000) as i64},
        });
        if let Some(c) = t.cover.large.as_deref().filter(|c| c.starts_with("https://") && c.len() <= 256) {
            a["assets"] = json!({"large_image": c, "large_text": text(&t.album.name)});
        }
        if t.uri.starts_with("spotify:track:") && !t.id.is_empty() {
            let url = format!("https://open.spotify.com/track/{}", t.id);
            a["details_url"] = json!(url);
            a["buttons"] = json!([{"label": "Écouter sur Spotify", "url": url}]);
        }
        a
    }
}

#[derive(Clone, PartialEq, Debug)]
pub enum State {
    /// Discord n'est pas ouvert, ou pas encore trouvé.
    Absent,
    Ready,
    /// Discord ne veut pas de ce numéro.
    Refused(String),
}
pub struct Discord {
    pub id: String,
    tx: mpsc::Sender<Option<Card>>,
    state: Arc<Mutex<State>>,
    shown: Option<Card>,
}
impl Discord {
    pub fn start(id: &str, wake: impl Fn() + Send + 'static) -> Self {
        let (tx, rx) = mpsc::channel();
        let state = Arc::new(Mutex::new(State::Absent));
        let (s, name) = (state.clone(), id.to_owned());
        std::thread::spawn(move || {
            run(&rx, || connect(&name), |new| {
                let mut old = s.lock().unwrap();
                if *old != new {
                    *old = new;
                    wake();
                }
            })
        });
        Self { id: id.to_owned(), tx, state, shown: None }
    }
    pub fn state(&self) -> State {
        self.state.lock().unwrap().clone()
    }
    /// `None` : rien à montrer. N'envoie que les vrais changements.
    pub fn show(&mut self, card: Option<Card>) {
        let same = match (&self.shown, &card) { (Some(a), Some(b)) => a.same(b), (None, None) => true, _ => false };
        if !same {
            let _ = self.tx.send(card.clone());
            self.shown = card;
        }
    }
}

enum Fail {
    /// Pas de Discord, ou lien coupé : on réessaiera.
    Lost,
    Refused(String),
}
impl From<io::Error> for Fail {
    fn from(_: io::Error) -> Self {
        Self::Lost
    }
}
/// Le travail en arrière-plan : se relie, envoie le dernier état voulu, et recommence si Discord redémarre.
/// S'arrête quand Waves n'en veut plus ; le lien fermé, Discord efface le statut de lui-même.
fn run<L: Read + Write>(rx: &mpsc::Receiver<Option<Card>>, connect: impl Fn() -> Result<L, Fail>, tell: impl Fn(State)) {
    let (mut want, mut changed): (Option<Card>, _) = (None, Instant::now());
    let mut link: Option<L> = None;
    // Ce que Discord montre : rien, juste après la connexion.
    let mut sent: Option<Card> = None;
    let mut times: VecDeque<Instant> = VecDeque::new();
    let mut next_try = Instant::now();
    loop {
        let now = Instant::now();
        if link.is_none() && now >= next_try {
            match connect() {
                Ok(l) => {
                    (link, sent) = (Some(l), None);
                    tell(State::Ready);
                }
                Err(Fail::Refused(e)) => return tell(State::Refused(e)),
                Err(Fail::Lost) => {
                    tell(State::Absent);
                    next_try = Instant::now() + RETRY;
                }
            }
        }
        let free = if times.len() < QUOTA.0 { now } else { times[0] + QUOTA.1 };
        let ready = free.max(changed + CALM);
        if let Some(l) = link.as_mut().filter(|_| sent != want && now >= ready) {
            times.push_back(now);
            times.drain(..times.len().saturating_sub(QUOTA.0));
            match set(l, want.as_ref()) {
                Ok(()) => sent = want.clone(),
                Err(_) => {
                    link = None;
                    tell(State::Absent);
                    next_try = Instant::now() + Duration::from_secs(3);
                }
            }
            continue;
        }
        let until = if link.is_none() { next_try } else if sent != want { ready } else { now + Duration::from_secs(3600) };
        match rx.recv_timeout(until.saturating_duration_since(Instant::now()).max(Duration::from_millis(5))) {
            Ok(c) => {
                want = rx.try_iter().last().unwrap_or(c);
                changed = Instant::now();
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => return,
        }
    }
}

fn write(l: &mut impl Write, op: u32, v: &Value) -> io::Result<()> {
    let body = v.to_string();
    let mut all = Vec::with_capacity(body.len() + 8);
    all.extend(op.to_le_bytes());
    all.extend((body.len() as u32).to_le_bytes());
    all.extend(body.as_bytes());
    // Un seul envoi : Discord lit message par message.
    l.write_all(&all)?;
    l.flush()
}
/// Le prochain vrai message ; répond en chemin aux « es-tu là ? ».
fn read(l: &mut (impl Read + Write)) -> Result<Value, Fail> {
    loop {
        let mut head = [0u8; 8];
        l.read_exact(&mut head)?;
        let (op, len) = (u32::from_le_bytes(head[..4].try_into().unwrap()), u32::from_le_bytes(head[4..].try_into().unwrap()));
        if len > 1_000_000 {
            return Err(Fail::Lost);
        }
        let mut body = vec![0; len as usize];
        l.read_exact(&mut body)?;
        let v: Value = serde_json::from_slice(&body).unwrap_or_default();
        match op {
            1 => return Ok(v),
            2 => return Err(match v["code"].as_i64() { Some(4000) => Fail::Refused("Discord ne connaît pas ce numéro.".into()), _ => Fail::Lost }),
            3 => write(l, 4, &v)?,
            _ => {}
        }
    }
}
fn hello<L: Read + Write>(mut l: L, id: &str) -> Result<L, Fail> {
    write(&mut l, 0, &json!({"v": 1, "client_id": id}))?;
    while read(&mut l)?["evt"] != "READY" {}
    Ok(l)
}
fn set(l: &mut (impl Read + Write), c: Option<&Card>) -> Result<(), Fail> {
    let mut activity = c.map_or(Value::Null, Card::json);
    // Un Discord plus ancien refuse les champs récents : on recommence avec les seuls champs d'origine.
    for more in [true, false] {
        if let (false, Some(a)) = (more, activity.as_object_mut()) {
            for k in ["name", "status_display_type", "details_url", "buttons"] {
                a.remove(k);
            }
        }
        let nonce = format!("{:032x}", rand::random::<u128>());
        write(l, 1, &json!({"cmd": "SET_ACTIVITY", "nonce": nonce, "args": {"pid": std::process::id(), "activity": activity}}))?;
        let answer = loop {
            let v = read(l)?;
            if v["nonce"] == nonce.as_str() {
                break v;
            }
        };
        if answer["evt"] != "ERROR" {
            break;
        }
    }
    Ok(())
}
#[cfg(windows)]
fn connect(id: &str) -> Result<std::fs::File, Fail> {
    #[cfg(feature = "capture")]
    let base = std::env::var("WAVES_DISCORD").unwrap_or("discord-ipc-".into());
    #[cfg(not(feature = "capture"))]
    let base = "discord-ipc-";
    // Discord, sa version de test et ses copies prennent chacun un numéro.
    for n in 0..10 {
        if let Ok(f) = std::fs::OpenOptions::new().read(true).write(true).open(format!(r"\\.\pipe\{base}{n}")) {
            match hello(f, id) {
                Err(Fail::Lost) => {}
                r => return r,
            }
        }
    }
    Err(Fail::Lost)
}
#[cfg(not(windows))]
fn connect(_: &str) -> Result<std::net::TcpStream, Fail> {
    Err(Fail::Lost)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Cover, Named};
    use std::net::{TcpListener, TcpStream};

    fn track(n: &str) -> Track {
        Track { uri: format!("spotify:track:{n}"), id: n.into(), name: n.into(), artists: vec![Named { name: "Les Marées".into(), ..Default::default() }], duration_ms: 200_000, cover: Cover { large: Some("https://i.scdn.co/image/x".into()), ..Default::default() }, ..Default::default() }
    }
    fn next(l: &mut TcpStream) -> (u32, Value) {
        let mut h = [0u8; 8];
        l.read_exact(&mut h).unwrap();
        let mut b = vec![0; u32::from_le_bytes(h[4..].try_into().unwrap()) as usize];
        l.read_exact(&mut b).unwrap();
        (u32::from_le_bytes(h[..4].try_into().unwrap()), serde_json::from_slice(&b).unwrap())
    }
    #[test]
    fn la_carte_respecte_les_regles_de_discord() {
        assert!(is_id("1124359026038296676") && !is_id("0123456789abcdef0123456789abcdef") && !is_id("123456"));
        let c = Card::new(&track("É"), 50_000);
        let j = c.json();
        assert_eq!((j["type"].as_i64(), j["name"].as_str()), (Some(2), Some("Waves")));
        assert_eq!(j["details"].as_str().unwrap().chars().count(), 2, "un titre d'une lettre est allongé");
        assert_eq!(j["timestamps"]["end"].as_i64().unwrap() - j["timestamps"]["start"].as_i64().unwrap(), 200);
        assert!(Card::new(&track(&"long ".repeat(60)), 0).json()["details"].as_str().unwrap().chars().count() <= 128);
        assert!(c.same(&Card { start: c.start + 2, ..c.clone() }) && !c.same(&Card { start: c.start + 9, ..c.clone() }));
        let l = c.clone().with(Some("Niveau 12 · Prestige 1".into()));
        assert!(l.json()["state"] == "Les Marées · Niveau 12 · Prestige 1" && !l.same(&c), "un niveau de plus se voit tout de suite");
        let mut crowd = track("y");
        crowd.artists[0].name = "nom ".repeat(60);
        let s = Card::new(&crowd, 0).with(l.badge).json()["state"].as_str().unwrap().to_owned();
        assert!(s.ends_with("· Niveau 12 · Prestige 1") && s.chars().count() <= 128, "{s}");
        let mut local = track("x");
        local.uri = "spotify:local:x".into();
        assert!(Card::new(&local, 0).json().get("buttons").is_none(), "un fichier local n'a pas de page");
    }
    /// Un faux Discord : refuse d'abord les champs récents, demande si on est là, puis coupe et revient.
    #[test]
    fn parle_a_discord_et_revient_apres_une_coupure() {
        let server = TcpListener::bind("127.0.0.1:0").unwrap();
        let at = server.local_addr().unwrap();
        let (tx, rx) = mpsc::channel();
        let (say, said) = mpsc::channel();
        std::thread::spawn(move || run(&rx, || hello(TcpStream::connect(at)?, "1124359026038296676"), |s| say.send(s).unwrap_or_default()));
        let greet = || {
            let mut l = server.accept().unwrap().0;
            let (op, v) = next(&mut l);
            assert_eq!((op, v["client_id"].as_str()), (0, Some("1124359026038296676")));
            write(&mut l, 1, &json!({"cmd": "DISPATCH", "evt": "READY"})).unwrap();
            l
        };
        let mut l = greet();
        assert_eq!(said.recv().unwrap(), State::Ready);
        for n in ["aa", "bb", "cc"] {
            tx.send(Some(Card::new(&track(n), 0))).unwrap();
        }
        let (op, v) = next(&mut l);
        assert_eq!((op, v["args"]["activity"]["details"].as_str()), (1, Some("cc")), "seul le dernier d'une rafale part");
        assert_eq!(v["args"]["pid"].as_u64(), Some(std::process::id() as u64));
        write(&mut l, 3, &json!({"es-tu": "là"})).unwrap();
        write(&mut l, 1, &json!({"evt": "ERROR", "nonce": v["nonce"]})).unwrap();
        assert_eq!(next(&mut l), (4, json!({"es-tu": "là"})));
        let v = next(&mut l).1;
        assert!(v["args"]["activity"].get("name").is_none() && v["args"]["activity"]["details"] == "cc");
        write(&mut l, 1, &json!({"evt": null, "nonce": v["nonce"]})).unwrap();
        // Pause : le statut s'efface.
        tx.send(None).unwrap();
        let v = next(&mut l).1;
        assert!(v["args"]["activity"].is_null());
        drop(l);
        assert_eq!(said.recv().unwrap(), State::Absent);
        tx.send(Some(Card::new(&track("dd"), 0))).unwrap();
        let mut l = greet();
        assert_eq!(next(&mut l).1["args"]["activity"]["details"], "dd", "le titre est redonné après la coupure");
        assert_eq!(said.recv().unwrap(), State::Ready);
        // Waves n'en veut plus : le lien se ferme.
        drop(l);
        drop(tx);
    }
    #[test]
    fn numero_inconnu() {
        let server = TcpListener::bind("127.0.0.1:0").unwrap();
        let at = server.local_addr().unwrap();
        let (_tx, rx) = mpsc::channel();
        let (say, said) = mpsc::channel();
        std::thread::spawn(move || run(&rx, || hello(TcpStream::connect(at)?, "1"), |s| say.send(s).unwrap_or_default()));
        let mut l = server.accept().unwrap().0;
        next(&mut l);
        write(&mut l, 2, &json!({"code": 4000, "message": "Invalid Client ID"})).unwrap();
        assert!(matches!(said.recv().unwrap(), State::Refused(_)));
    }
    /// À lancer avec Discord ouvert : un numéro inventé est refusé, aucun statut n'est changé.
    #[cfg(windows)]
    #[test]
    #[ignore = "demande que Discord soit ouvert"]
    fn vrai_discord() {
        assert!(matches!(connect("100000000000000000"), Err(Fail::Refused(_))));
    }
}
