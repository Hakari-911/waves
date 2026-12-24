//! Pilote Spotify Soloist, le lecteur officiel sans interface, par son WebSocket local.
use crate::model::*;
use serde_json::{Value, json};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

pub const DEVICE_NAME: &str = "Waves";
pub const DOWNLOAD_PAGE: &str = "https://developer.spotify.com/documentation/soloist/reference/downloads-and-updates";
pub const KEY_PAGE: &str = "https://developer.spotify.com/dashboard/soloist";
const ZIP_NAME: &str = "soloist_release_windows_x86_64";

#[derive(Debug, Clone)]
pub enum Event {
    Connected,
    Auth { logged_in: bool, active: bool },
    Item(Track),
    Status(String),
    Position { ms: f64, at: Instant, speed: f64 },
    Volume(u8),
    Options { shuffle: bool, repeat: String },
    Context(Option<String>),
    Quality(String),
    /// `previous` : du plus récent au plus ancien.
    Queue { previous: Vec<Track>, next: Vec<Track> },
    Error(String),
    Stopped(String),
}

#[derive(Clone)]
pub struct Soloist {
    commands: Sender<Value>,
}
impl Soloist {
    pub fn send(&self, command: &str, mut extra: Value) {
        if !extra.is_object() {
            extra = json!({});
        }
        extra["type"] = "command".into();
        extra["command"] = command.into();
        let _ = self.commands.send(extra);
    }
    pub fn start(exe: PathBuf, emit: impl Fn(Event) + Send + 'static) -> Self {
        let (commands, rx) = channel();
        std::thread::spawn(move || {
            let reason = run(&exe, rx, &emit).err().unwrap_or_default();
            emit(Event::Stopped(reason));
        });
        Self { commands }
    }
}

pub fn dir() -> PathBuf {
    let d = crate::config::data_dir().join("soloist");
    let _ = std::fs::create_dir_all(&d);
    d
}
fn data() -> PathBuf {
    let d = dir().join("data");
    let _ = std::fs::create_dir_all(&d);
    d
}

#[cfg(windows)]
pub fn hidden(cmd: &mut Command) -> &mut Command {
    use std::os::windows::process::CommandExt;
    cmd.creation_flags(0x0800_0000) // CREATE_NO_WINDOW
}
#[cfg(not(windows))]
pub fn hidden(cmd: &mut Command) -> &mut Command {
    cmd
}

/// Ferme Soloist avec Waves, même si Waves s'arrête brutalement.
#[cfg(windows)]
fn tie_to_us(child: &Child) {
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::System::JobObjects::*;
    // SAFETY : la structure est entièrement initialisée et sa taille est exacte.
    // Le job reste volontairement ouvert jusqu'à la fin du processus.
    unsafe {
        let job = CreateJobObjectW(std::ptr::null(), std::ptr::null());
        if job.is_null() {
            return;
        }
        let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
        info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        SetInformationJobObject(job, JobObjectExtendedLimitInformation, (&raw const info).cast(), size_of_val(&info) as u32);
        AssignProcessToJobObject(job, child.as_raw_handle() as _);
    }
}
#[cfg(not(windows))]
fn tie_to_us(_: &Child) {}

struct Guard(Child);
impl Drop for Guard {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// Efface l'association et la clé gardées par Soloist, pas le programme.
pub fn forget() {
    let _ = std::fs::remove_dir_all(dir().join("data"));
    let _ = std::fs::remove_dir_all(dir().join("cache"));
}

fn exit_reason(code: Option<i32>) -> String {
    match code {
        Some(10) => EXPIRED.into(),
        Some(c) => format!("Soloist s'est arrêté (code {c}). Vérifie sa clé dans Paramètres."),
        None => "Soloist s'est arrêté.".into(),
    }
}

fn run(exe: &Path, rx: Receiver<Value>, emit: &impl Fn(Event)) -> Result<(), String> {
    let data = data();
    let port_file = data.join("ws.port");
    let _ = std::fs::remove_file(&port_file);
    let child = hidden(Command::new(exe).args(["-n", DEVICE_NAME, "--ws", "127.0.0.1:0", "-z", "1024", "-D"]).arg(&data).arg("-C").arg(dir().join("cache")))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("Impossible de lancer Soloist : {e}"))?;
    tie_to_us(&child);
    let mut child = Guard(child);

    let end = Instant::now() + Duration::from_secs(20);
    let port: u16 = loop {
        if let Ok(Some(st)) = child.0.try_wait() {
            return Err(exit_reason(st.code()));
        }
        if let Some(p) = std::fs::read_to_string(&port_file).ok().and_then(|t| t.trim().parse().ok()) {
            break p;
        }
        if Instant::now() > end {
            return Err("Soloist ne répond pas.".into());
        }
        std::thread::sleep(Duration::from_millis(100));
    };
    let stream = std::net::TcpStream::connect(("127.0.0.1", port)).map_err(|e| format!("Soloist est injoignable : {e}"))?;
    let (mut ws, _) = tungstenite::client(format!("ws://127.0.0.1:{port}/"), stream).map_err(|e| format!("Soloist a refusé la liaison : {e}"))?;
    ws.get_ref().set_read_timeout(Some(Duration::from_millis(40))).map_err(|e| e.to_string())?;
    link(&mut ws, &rx, emit).map_err(|_| {
        std::thread::sleep(Duration::from_millis(300));
        exit_reason(child.0.try_wait().ok().flatten().and_then(|s| s.code()))
    })
}

/// Échange avec Soloist, jusqu'à la coupure (`Err`) ou la demande d'arrêt (`Ok`).
fn link(ws: &mut tungstenite::WebSocket<std::net::TcpStream>, rx: &Receiver<Value>, emit: &impl Fn(Event)) -> Result<(), ()> {
    emit(Event::Connected);
    loop {
        loop {
            match rx.try_recv() {
                Ok(v) => ws.send(tungstenite::Message::text(v.to_string())).map_err(drop)?,
                Err(std::sync::mpsc::TryRecvError::Empty) => break,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => return Ok(()),
            }
        }
        match ws.read() {
            Ok(tungstenite::Message::Text(t)) => {
                if let Ok(v) = serde_json::from_str::<Value>(&t) {
                    parse(&v).into_iter().for_each(emit);
                }
            }
            Ok(_) => {}
            Err(tungstenite::Error::Io(e)) if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => {}
            Err(_) => return Err(()),
        }
    }
}

fn entity(v: &Value) -> Option<Track> {
    let uri = v["uri"].as_str().filter(|u| !u.is_empty())?.to_owned();
    let d = &v["decorations"];
    // L'album et les artistes sont rangés un cran plus bas, dans `entity`.
    let inner = |e: &'_ Value| if e["entity"].is_object() { e["entity"].clone() } else { e.clone() };
    let name = |e: &Value| e["decorations"]["identity"]["name"].as_str().or(e["name"].as_str()).unwrap_or_default().to_owned();
    let id_of = |e: &Value| e["uri"].as_str().and_then(|u| u.rsplit(':').next()).unwrap_or_default().to_owned();
    let field = |key: &str| if v[key].is_null() { &d[key] } else { &v[key] };
    let covers = d["visual_identity"]["cover"].as_array().cloned().unwrap_or_default();
    let cover = |wanted: &[&str]| {
        wanted.iter().find_map(|w| covers.iter().find(|c| c["size"] == *w)).or(covers.first()).and_then(|c| c["url"].as_str()).map(Into::into)
    };
    let (creators, parent) = (field("creators"), inner(field("parent")));
    Some(Track {
        id: uri.rsplit(':').next().unwrap_or_default().into(),
        name: name(v),
        artists: creators.as_array().into_iter().flatten().map(inner).map(|c| Named { name: name(&c), id: id_of(&c) }).collect(),
        album: Named { name: name(&parent), id: id_of(&parent) },
        cover: Cover { small: cover(&["small", "default"]), large: cover(&["default", "large", "xlarge"]), full: cover(&["xlarge", "large", "default"]) },
        explicit: d["playback"]["content_ratings"].as_array().is_some_and(|l| l.iter().any(|r| r == "explicit")),
        duration_ms: d["playback"]["duration_ms"].as_u64().unwrap_or(0),
        playable: true,
        uri,
        ..Default::default()
    })
}

fn position(v: &Value) -> Option<Event> {
    let ms = v["position_ms"].as_f64()?;
    let speed = v["speed"].as_f64().unwrap_or(1.0);
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis() as f64;
    // Même machine, donc même horloge ; on borne quand même un écart absurde.
    let late = v["timestamp_ms"].as_f64().map_or(0.0, |t| (now - t).clamp(0.0, 3_600_000.0));
    Some(Event::Position { ms: ms + late * speed, at: Instant::now(), speed })
}

pub fn parse(v: &Value) -> Vec<Event> {
    let mut out = vec![];
    let options = |o: &Value| Event::Options { shuffle: o["shuffle"].as_bool().unwrap_or(false), repeat: s(o, "repeat") };
    match v["type"].as_str().unwrap_or("") {
        "auth_state" => out.push(Event::Auth { logged_in: v["logged_in"].as_bool().unwrap_or(false), active: v["is_active"].as_bool().unwrap_or(false) }),
        "device_changed" => out.push(Event::Auth { logged_in: true, active: v["is_active"].as_bool().unwrap_or(false) }),
        "playback_state" => {
            out.push(Event::Auth { logged_in: true, active: v["is_active"].as_bool().unwrap_or(false) });
            out.extend(entity(&v["item"]).map(Event::Item));
            out.push(Event::Status(s(v, "status")));
            out.extend(position(&v["position"]));
            out.extend(v["volume"].as_f64().map(|x| Event::Volume(x.clamp(0.0, 100.0) as u8)));
            out.push(options(&v["options"]));
            out.push(Event::Context(v["context"]["uri"].as_str().map(Into::into)));
            let depth = v["audio_quality"]["source_bit_depth"].as_u64();
            out.push(Event::Quality(match (v["audio_quality"]["tier"].as_str(), depth) {
                (Some("lossless"), Some(b)) => format!("Sans perte {b} bits"),
                (Some("lossless"), _) => "Sans perte".into(),
                (Some("very_high"), _) => "Très haute".into(),
                (Some("high"), _) => "Haute".into(),
                (Some("normal"), _) => "Normale".into(),
                (Some("low"), _) => "Basse".into(),
                _ => String::new(),
            }));
        }
        "track_changed" => out.extend(entity(&v["item"]).map(Event::Item)),
        "playback_changed" => out.push(Event::Status(s(v, "status"))),
        "volume_changed" => out.extend(v["volume"].as_f64().map(|x| Event::Volume(x.clamp(0.0, 100.0) as u8))),
        "options_changed" => out.push(options(&v["options"])),
        "context_changed" => out.push(Event::Context(v["context"]["uri"].as_str().map(Into::into))),
        "position_sync" => out.extend(position(&v["position"])),
        "queue_changed" => {
            let list = |key: &str| v[key].as_array().into_iter().flatten().filter_map(|e| entity(&e["item"])).collect();
            out.push(Event::Queue { previous: list("previous"), next: list("upcoming") });
        }
        "error" => out.push(Event::Error(s(v, "message"))),
        _ => {}
    }
    out
}

/// Cherche une installation existante, sans rien télécharger.
pub fn find(configured: Option<&PathBuf>) -> Option<PathBuf> {
    let mut c: Vec<PathBuf> = configured.cloned().into_iter().collect();
    c.push(dir().join("bin").join("soloist.exe"));
    c.extend(std::env::var_os("PATH").iter().flat_map(std::env::split_paths).map(|d| d.join("soloist.exe")));
    c.into_iter().find(|p| p.is_file())
}
pub const EXPIRED: &str = "Cette version de Soloist a expiré (elles durent 90 jours). Il faut prendre la nouvelle.";
/// Durée de vie d'une version, comptée depuis sa fabrication.
pub const LIFE: u64 = 90 * 86400;
#[derive(Clone, Debug, PartialEq)]
pub struct Build {
    pub version: String,
    /// Secondes depuis 1970.
    pub made: u64,
}
impl Build {
    /// Lit « soloist 2.1.1.6 build 1797984082 (20261223) … ».
    fn parse(text: &str) -> Option<Self> {
        let w: Vec<&str> = text.split_whitespace().collect();
        let after = |k: &str| w.iter().position(|x| *x == k).and_then(|i| w.get(i + 1)).copied();
        Some(Self { version: after("soloist")?.into(), made: after("build")?.parse().ok()? })
    }
    /// Secondes avant l'expiration, négatif ensuite.
    pub fn left(&self, now: u64) -> i64 {
        (self.made + LIFE) as i64 - now as i64
    }
}
pub fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs()
}
/// Demande sa version à Soloist, sans le lancer comme lecteur.
pub fn build(exe: &Path) -> Option<Build> {
    use std::io::Read;
    let mut c = hidden(Command::new(exe).arg("--version").current_dir(dir())).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().ok()?;
    let end = Instant::now() + Duration::from_secs(5);
    while c.try_wait().ok()?.is_none() {
        if Instant::now() > end {
            let _ = c.kill();
            return None;
        }
        std::thread::sleep(Duration::from_millis(30));
    }
    let mut text = String::new();
    c.stdout.take()?.read_to_string(&mut text).ok()?;
    Build::parse(&text)
}
/// Le jour en clair, à l'heure de ce PC : « 23 mars 2027 ».
#[cfg(windows)]
pub fn local_day(unix: u64) -> Option<String> {
    use windows_sys::Win32::{Foundation::*, System::Time::*};
    const MONTHS: [&str; 12] = ["janvier", "février", "mars", "avril", "mai", "juin", "juillet", "août", "septembre", "octobre", "novembre", "décembre"];
    let t = (unix + 11_644_473_600) * 10_000_000;
    let f = FILETIME { dwLowDateTime: t as u32, dwHighDateTime: (t >> 32) as u32 };
    // SAFETY : structures d'entiers, à nous ; un fuseau nul veut dire celui du PC.
    unsafe {
        let (mut utc, mut here): (SYSTEMTIME, SYSTEMTIME) = std::mem::zeroed();
        if FileTimeToSystemTime(&f, &mut utc) == 0 || SystemTimeToTzSpecificLocalTime(std::ptr::null(), &utc, &mut here) == 0 {
            return None;
        }
        Some(format!("{}{} {} {}", here.wDay, if here.wDay == 1 { "er" } else { "" }, MONTHS[(here.wMonth as usize).clamp(1, 12) - 1], here.wYear))
    }
}
#[cfg(not(windows))]
pub fn local_day(_: u64) -> Option<String> {
    None
}

#[cfg(windows)]
fn downloads() -> Option<PathBuf> {
    use windows_sys::Win32::{System::Com::CoTaskMemFree, UI::Shell::*};
    // Le dossier peut avoir été déplacé : Windows sait où il est.
    // SAFETY : la chaîne rendue est terminée par zéro et libérée après sa copie.
    let known = unsafe {
        let mut p = std::ptr::null_mut();
        let ok = SHGetKnownFolderPath(&FOLDERID_Downloads, 0, std::ptr::null_mut(), &mut p) == 0 && !p.is_null();
        let path = ok.then(|| {
            let n = (0..).take_while(|i| *p.add(*i) != 0).count();
            PathBuf::from(String::from_utf16_lossy(std::slice::from_raw_parts(p, n)))
        });
        CoTaskMemFree(p.cast());
        path
    };
    known.or_else(|| Some(PathBuf::from(std::env::var_os("USERPROFILE")?).join("Downloads")))
}
#[cfg(not(windows))]
fn downloads() -> Option<PathBuf> {
    None
}
/// Les archives officielles présentes dans les téléchargements, la plus récente d'abord.
pub fn downloaded() -> Vec<(PathBuf, u64, SystemTime)> {
    let mut found: Vec<_> = downloads()
        .and_then(|d| std::fs::read_dir(d).ok())
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "zip") && p.file_name().is_some_and(|n| n.to_string_lossy().starts_with(ZIP_NAME)))
        .filter_map(|p| std::fs::metadata(&p).ok().and_then(|m| Some((p, m.len(), m.modified().ok()?))))
        // Certains navigateurs créent d'abord un fichier vide.
        .filter(|x| x.1 > 0)
        .collect();
    found.sort_by_key(|x| std::cmp::Reverse(x.2));
    found
}
/// Le fichier est-il signé par Spotify, sans avoir été modifié ? À vérifier avant de l'exécuter.
#[cfg(windows)]
fn signed_by_spotify(file: &Path) -> bool {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Security::{Cryptography::*, WinTrust::*};
    let name: Vec<u16> = file.as_os_str().encode_wide().chain([0]).collect();
    // SAFETY : les structures reçoivent leur taille exacte et vivent pendant tous les appels ; l'état
    // ouvert par la vérification est refermé avant de sortir.
    unsafe {
        let mut info: WINTRUST_FILE_INFO = std::mem::zeroed();
        info.cbStruct = size_of::<WINTRUST_FILE_INFO>() as u32;
        info.pcwszFilePath = name.as_ptr();
        let mut data: WINTRUST_DATA = std::mem::zeroed();
        data.cbStruct = size_of::<WINTRUST_DATA>() as u32;
        data.dwUIChoice = WTD_UI_NONE;
        data.fdwRevocationChecks = WTD_REVOKE_NONE;
        data.dwUnionChoice = WTD_CHOICE_FILE;
        data.Anonymous.pFile = &mut info;
        data.dwStateAction = WTD_STATEACTION_VERIFY;
        let mut action = WINTRUST_ACTION_GENERIC_VERIFY_V2;
        let valid = WinVerifyTrust(std::ptr::null_mut(), &mut action, (&raw mut data).cast()) == 0;
        let mut who = String::new();
        let state = WTHelperProvDataFromStateData(data.hWVTStateData);
        if valid && !state.is_null() {
            let signer = WTHelperGetProvSignerFromChain(state, 0, 0, 0);
            if !signer.is_null() && (*signer).csCertChain > 0 {
                let mut text = [0u16; 256];
                let n = CertGetNameStringW((*(*signer).pasCertChain).pCert, CERT_NAME_SIMPLE_DISPLAY_TYPE, 0, std::ptr::null(), text.as_mut_ptr(), text.len() as u32);
                who = String::from_utf16_lossy(&text[..n.saturating_sub(1) as usize]);
            }
        }
        data.dwStateAction = WTD_STATEACTION_CLOSE;
        WinVerifyTrust(std::ptr::null_mut(), &mut action, (&raw mut data).cast());
        valid && who == "Spotify AB"
    }
}
#[cfg(not(windows))]
fn signed_by_spotify(_: &Path) -> bool {
    true
}
const STAGED: &str = "soloist-nouveau.exe";
/// Extrait le programme à côté de celui en place et vérifie qu'il marche. L'ancien n'est pas touché.
pub fn stage(file: &Path, newer_than: Option<&Build>) -> Result<Build, String> {
    let bin = dir().join("bin");
    std::fs::create_dir_all(&bin).map_err(|e| e.to_string())?;
    let to = bin.join(STAGED);
    if file.extension().is_some_and(|e| e.eq_ignore_ascii_case("exe")) {
        std::fs::copy(file, &to).map_err(|e| format!("Impossible de copier le fichier : {e}"))?;
    } else {
        let mut zip = zip::ZipArchive::new(std::fs::File::open(file).map_err(|e| e.to_string())?).map_err(|_| "Ce fichier n'est pas une archive zip lisible.".to_string())?;
        let mut found = false;
        for i in 0..zip.len() {
            let mut e = zip.by_index(i).map_err(|e| e.to_string())?;
            // Écrit sous un nom choisi par Waves : rien ne peut sortir du dossier.
            if e.enclosed_name().and_then(|p| p.file_name().map(|n| n.eq_ignore_ascii_case("soloist.exe"))) == Some(true) {
                let mut out = std::fs::File::create(&to).map_err(|e| format!("Impossible d'écrire {} : {e}", to.display()))?;
                std::io::copy(&mut e, &mut out).map_err(|e| e.to_string())?;
                found = true;
            }
        }
        if !found {
            return Err("soloist.exe n'est pas dans cette archive.".into());
        }
    }
    let check = || {
        if !signed_by_spotify(&to) {
            return Err("Ce fichier n'est pas signé par Spotify : Waves ne l'installe pas.");
        }
        let b = build(&to).ok_or("Ce fichier n'est pas un Soloist qui marche sur ce PC.")?;
        if b.left(now()) <= 0 {
            return Err("Cette version a déjà expiré. Prends la nouvelle sur la page de Spotify.");
        }
        if newer_than.is_some_and(|old| b.made <= old.made) {
            return Err("Cette version n'est pas plus récente que la tienne. Prends la nouvelle sur la page de Spotify.");
        }
        Ok(b)
    };
    check().map_err(|e| {
        let _ = std::fs::remove_file(&to);
        e.to_string()
    })
}
/// Met en place le programme vérifié. Soloist doit être arrêté ; il lui faut parfois un instant.
pub fn commit() -> Result<PathBuf, String> {
    let bin = dir().join("bin");
    let (from, to) = (bin.join(STAGED), bin.join("soloist.exe"));
    let mut last = String::new();
    for _ in 0..25 {
        match std::fs::rename(&from, &to) {
            Ok(()) => return Ok(to),
            Err(e) => last = e.to_string(),
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    Err(format!("Impossible de remplacer Soloist : {last}"))
}
/// La clé passe par l'entrée standard : elle n'apparaît ni dans la liste des processus ni sur le disque de Waves.
pub fn set_key(exe: &Path, key: &str) -> Result<(), String> {
    let key = key.trim();
    if key.is_empty() || !key.chars().all(|c| c.is_ascii_graphic()) {
        return Err("Cette clé contient des espaces ou des caractères invalides.".into());
    }
    let mut c = hidden(Command::new(exe).arg("setup-api-key").arg("-D").arg(data()))
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| e.to_string())?;
    c.stdin.take().unwrap().write_all(format!("{key}\n").as_bytes()).map_err(|e| e.to_string())?;
    let end = Instant::now() + Duration::from_secs(15);
    loop {
        match c.try_wait() {
            Ok(Some(st)) if st.success() => return Ok(()),
            Ok(Some(st)) => return Err(exit_reason(st.code())),
            _ if Instant::now() > end => {
                let _ = c.kill();
                return Err("Soloist n'a pas accepté la clé.".into());
            }
            _ => std::thread::sleep(Duration::from_millis(80)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lit_un_etat_complet() {
        let v = json!({"type":"playback_state","status":"playing","audio_quality":{"tier":"lossless","source_bit_depth":24},
            "item":{"uri":"spotify:track:t1","decorations":{"identity":{"name":"Titre"},"playback":{"duration_ms":210000},"visual_identity":{"cover":[{"url":"https://c/s","size":"small"},{"url":"https://c/l","size":"large"}]}},
                "creators":[{"uri":"spotify:artist:a1","decorations":{"identity":{"name":"Artiste"}}}]},
            "context":{"uri":"spotify:playlist:p1"},"position":{"position_ms":45000,"timestamp_ms":0,"speed":0.0},"volume":65,"is_active":true,
            "options":{"shuffle":true,"repeat":"track"}});
        let e = parse(&v);
        let t = e.iter().find_map(|e| if let Event::Item(t) = e { Some(t) } else { None }).unwrap();
        assert_eq!((t.name.as_str(), t.artists[0].id.as_str(), t.duration_ms), ("Titre", "a1", 210000));
        assert_eq!(t.cover.large.as_deref(), Some("https://c/l"));
        assert!(e.iter().any(|e| matches!(e, Event::Position { ms, .. } if *ms == 45000.0)));
        assert!(e.iter().any(|e| matches!(e, Event::Quality(q) if q == "Sans perte 24 bits")));
        assert!(e.iter().any(|e| matches!(e, Event::Options { shuffle: true, repeat } if repeat == "track")));
    }
    /// Un faux Soloist répond sur un vrai WebSocket.
    #[test]
    fn dialogue_complet() {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = l.local_addr().unwrap().port();
        let fake = std::thread::spawn(move || {
            let mut ws = tungstenite::accept(l.accept().unwrap().0).unwrap();
            ws.send(tungstenite::Message::text(r#"{"type":"auth_state","logged_in":true,"is_active":true,"device_name":"Waves"}"#)).unwrap();
            let got: Value = serde_json::from_str(ws.read().unwrap().to_text().unwrap()).unwrap();
            ws.send(tungstenite::Message::text(r#"{"type":"playback_changed","status":"paused"}"#)).unwrap();
            got
        });
        let (tx, rx) = channel();
        let solo = Soloist { commands: tx };
        solo.send("seek", json!({"position_ms": 30000}));
        let s = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
        let (mut ws, _) = tungstenite::client(format!("ws://127.0.0.1:{port}/"), s).unwrap();
        ws.get_ref().set_read_timeout(Some(Duration::from_millis(40))).unwrap();
        let seen = std::sync::Mutex::new(vec![]);
        assert!(link(&mut ws, &rx, &|e| seen.lock().unwrap().push(format!("{e:?}"))).is_err(), "la coupure doit être signalée");
        assert_eq!(fake.join().unwrap(), json!({"type":"command","command":"seek","position_ms":30000}));
        assert_eq!(seen.into_inner().unwrap(), ["Connected", "Auth { logged_in: true, active: true }", "Status(\"paused\")"]);
    }
    #[test]
    fn date_de_fabrication_et_expiration() {
        let b = Build::parse("soloist 2.1.1.6 build 1797984082 (20261223) (gf827bc67b2) (windows/x86_64)\n").unwrap();
        assert_eq!((b.version.as_str(), b.made), ("2.1.1.6", 1_797_984_082));
        assert_eq!((b.left(b.made), b.left(b.made + LIFE), b.left(b.made + LIFE + 60)), (90 * 86400, 0, -60));
        assert!(Build::parse("autre chose").is_none() && Build::parse("soloist 1 build demain").is_none());
        #[cfg(windows)]
        assert_eq!(local_day(1_797_984_082 + 43_200 + LIFE).as_deref(), Some("23 mars 2027"));
    }
    #[test]
    fn un_mauvais_fichier_ne_remplace_rien() {
        let f = std::env::temp_dir().join(format!("waves-faux-{:016x}.zip", rand::random::<u64>()));
        std::fs::write(&f, "pas une archive").unwrap();
        assert!(stage(&f, None).unwrap_err().contains("archive"));
        std::fs::remove_file(&f).unwrap();
    }
    /// `WAVES_DATA=… cargo test -- --ignored vraie_archive`, avec l'archive dans les téléchargements.
    #[test]
    #[ignore = "utilise l'archive officielle téléchargée"]
    fn vraie_archive() {
        assert!(std::env::var_os("WAVES_DATA").is_some(), "ne pas toucher au vrai Soloist");
        let zip = &downloaded()[0].0;
        let b = stage(zip, None).unwrap();
        let exe = commit().unwrap();
        assert_eq!(build(&exe), Some(b.clone()));
        assert!(stage(zip, Some(&b)).unwrap_err().contains("plus récente"));
        // Un seul octet changé, et Waves refuse de l'exécuter.
        let mut bytes = std::fs::read(&exe).unwrap();
        let mid = bytes.len() / 2;
        bytes[mid] ^= 1;
        let fake = exe.with_file_name("modifie.exe");
        std::fs::write(&fake, bytes).unwrap();
        assert!(stage(&fake, None).unwrap_err().contains("signé"));
        assert!(stage(Path::new("C:/Windows/System32/whoami.exe"), None).unwrap_err().contains("signé"));
        assert!(exe.is_file() && !exe.with_file_name(STAGED).exists());
        // Le programme en marche ne peut pas être remplacé tout de suite : on patiente.
        stage(&exe, None).unwrap();
        commit().unwrap();
    }
    /// Forme relevée sur le vrai lecteur.
    #[test]
    fn album_et_artistes_sous_entity() {
        let named = |u: &str, n: &str| json!({"entity":{"uri":u,"decorations":{"identity":{"name":n}}}});
        let cover: Vec<Value> = [("small", "s"), ("default", "m"), ("large", "l"), ("xlarge", "l")].iter().map(|(k, u)| json!({"size":k,"url":u})).collect();
        let t = entity(&json!({"uri":"spotify:track:t","decorations":{"identity":{"name":"Titre"},"visual_identity":{"cover":cover},"parent":named("spotify:album:al","Album"),"creators":[named("spotify:artist:a1","Un"),named("spotify:artist:a2","Deux")],"playback":{"duration_ms":1}}})).unwrap();
        assert_eq!((t.artist_line().as_str(), t.artists[1].id.as_str(), t.album.name.as_str(), t.album.id.as_str()), ("Un, Deux", "a2", "Album", "al"));
        assert_eq!((t.cover.small.as_deref(), t.cover.large.as_deref(), t.cover.full.as_deref()), (Some("s"), Some("m"), Some("l")));
        assert!(entity(&json!({"uri":""})).is_none());
    }
    #[test]
    fn file_dans_les_deux_sens() {
        let e = parse(&json!({"type":"queue_changed","previous":[{"item":{"uri":"spotify:track:p"}}],"upcoming":[{"item":{"uri":"spotify:track:n","decorations":{"identity":{"name":"Suite"}}}}]}));
        assert!(matches!(&e[..], [Event::Queue { previous, next }] if previous[0].id == "p" && next[0].name == "Suite"));
    }
    #[test]
    fn message_inconnu_sans_effet() {
        assert!(parse(&json!({"type":"nouveau"})).is_empty());
        assert!(parse(&json!([1, 2])).is_empty());
    }
}
