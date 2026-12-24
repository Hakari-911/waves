//! Trouve les musiques d'une vidéo : d'abord les infos de la page, puis l'écoute du son.
use crate::api::Api;
use crate::config::Precision;
use crate::model::*;
use serde_json::Value;
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, mpsc};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Source {
    Audio,
    Infos,
    Description,
}
#[derive(Clone, Debug)]
pub struct Found {
    pub artist: String,
    pub title: String,
    pub at: Option<f64>,
    pub source: Source,
    pub isrc: Option<String>,
}
#[derive(Clone, Debug)]
pub struct Row {
    pub found: Found,
    pub hits: u32,
    pub matches: Vec<Track>,
    pub chosen: usize,
    pub score: f32,
    pub keep: bool,
}
pub enum Event {
    Info { title: String, author: String, seconds: f64 },
    Progress(f32, String),
    Row(Row),
    Hit(String),
    Done(Result<(), String>),
}
pub struct Job {
    pub input: String,
    pub ytdlp: Option<PathBuf>,
    pub precision: Precision,
    pub cancel: Arc<AtomicBool>,
    pub api: Arc<Api>,
}

pub fn key(artist: &str, title: &str) -> String {
    format!("{}|{}", norm(artist), norm(title))
}
/// Enlève accents, ponctuation et mentions comme « (Official Video) » ou « feat. … ».
pub fn norm(t: &str) -> String {
    let t = deunicode::deunicode(t).to_lowercase();
    let mut out = String::new();
    let mut depth = 0;
    for c in t.chars() {
        match c {
            '(' | '[' => depth += 1,
            ')' | ']' => depth = (depth - 1i32).max(0),
            _ if depth > 0 => {}
            c if c.is_alphanumeric() => out.push(c),
            '\'' | '.' => {}
            _ => out.push(' '),
        }
    }
    let mut words = vec![];
    for w in out.split_whitespace() {
        if matches!(w, "feat" | "ft" | "featuring" | "remastered" | "remaster") {
            break;
        }
        words.push(w);
    }
    // Un titre entièrement entre parenthèses ne doit pas devenir vide.
    if words.is_empty() { t.chars().filter(|c| c.is_alphanumeric() || *c == ' ').collect::<String>().trim().into() } else { words.join(" ") }
}
fn similar(a: &str, b: &str) -> f32 {
    let (a, b) = (norm(a), norm(b));
    if a.is_empty() || b.is_empty() {
        return 0.0;
    }
    let lev = strsim::normalized_levenshtein(&a, &b) as f32;
    let (short, long) = if a.len() < b.len() { (&a, &b) } else { (&b, &a) };
    let words: Vec<&str> = long.split(' ').collect();
    let inside = short.split(' ').filter(|w| words.contains(w)).count() as f32 / short.split(' ').count() as f32;
    let ratio = short.len() as f32 / long.len() as f32;
    lev.max(inside * (0.55 + 0.45 * ratio))
}
pub fn score(f: &Found, t: &Track) -> f32 {
    let title = similar(&f.title, &t.name);
    if f.artist.is_empty() {
        return title * 0.6;
    }
    let artist = t.artists.iter().map(|a| similar(&f.artist, &a.name)).fold(similar(&f.artist, &t.artist_line()), f32::max);
    title * 0.6 + artist * 0.4
}

fn split_title(t: &str) -> Option<(String, String)> {
    for sep in [" - ", " – ", " — ", " | "] {
        if let Some((a, b)) = t.split_once(sep) {
            let (a, b) = (a.trim(), b.trim());
            if !a.is_empty() && !b.is_empty() && a.chars().count() < 90 && b.chars().count() < 120 {
                return Some((a.into(), b.into()));
            }
        }
    }
    None
}
fn timestamp(w: &str) -> Option<f64> {
    let w = w.trim_matches(|c: char| !c.is_ascii_digit());
    let p: Vec<f64> = w.split(':').map(|x| x.parse().ok()).collect::<Option<_>>()?;
    match p[..] {
        [m, s] if s < 60.0 => Some(m * 60.0 + s),
        [h, m, s] if m < 60.0 && s < 60.0 => Some(h * 3600.0 + m * 60.0 + s),
        _ => None,
    }
}
/// Pistes annoncées par la page : champs musicaux, chapitres, liste horodatée, titre.
pub fn from_page(v: &Value) -> Vec<Found> {
    let mut out: Vec<Found> = vec![];
    let add = |out: &mut Vec<Found>, artist: String, title: String, at: Option<f64>, source: Source| {
        if !title.is_empty() && !out.iter().any(|f| key(&f.artist, &f.title) == key(&artist, &title)) {
            out.push(Found { artist, title, at, source, isrc: None });
        }
    };
    if let Some(t) = v["track"].as_str() {
        let artist = v["artists"][0].as_str().or(v["artist"].as_str()).unwrap_or("");
        add(&mut out, artist.split(',').next().unwrap_or("").trim().into(), t.into(), None, Source::Infos);
    }
    for c in v["chapters"].as_array().into_iter().flatten() {
        if let Some((a, t)) = split_title(c["title"].as_str().unwrap_or("")) {
            add(&mut out, a, t, c["start_time"].as_f64(), Source::Infos);
        }
    }
    for line in v["description"].as_str().unwrap_or("").lines().take(400) {
        let line = line.trim();
        let Some(at) = line.split_whitespace().find_map(timestamp) else { continue };
        let rest: Vec<&str> = line.split_whitespace().filter(|w| timestamp(w).is_none()).collect();
        let rest = rest.join(" ");
        if let Some((a, t)) = split_title(rest.trim_start_matches(|c: char| !c.is_alphanumeric())) {
            add(&mut out, a, t, Some(at), Source::Description);
        }
    }
    let any = !out.is_empty();
    let music = v["categories"].as_array().is_some_and(|c| c.iter().any(|x| x == "Music"));
    if music && !any {
        if let Some((a, t)) = split_title(v["title"].as_str().unwrap_or("")) {
            add(&mut out, a, t, None, Source::Infos);
        }
    }
    out
}

pub fn find_ytdlp(configured: Option<&PathBuf>) -> Option<PathBuf> {
    let mut c: Vec<PathBuf> = configured.cloned().into_iter().collect();
    c.extend(std::env::var_os("PATH").iter().flat_map(std::env::split_paths).map(|d| d.join("yt-dlp.exe")));
    if let Some(l) = std::env::var_os("LOCALAPPDATA").map(PathBuf::from) {
        c.push(l.join("Microsoft\\WinGet\\Links\\yt-dlp.exe"));
        for e in std::fs::read_dir(l.join("Microsoft\\WinGet\\Packages")).into_iter().flatten().flatten() {
            if e.file_name().to_string_lossy().starts_with("yt-dlp.yt-dlp") {
                c.push(e.path().join("yt-dlp.exe"));
            }
        }
    }
    c.into_iter().find(|p| p.is_file())
}
pub fn is_link(t: &str) -> bool {
    reqwest::Url::parse(t.trim()).is_ok_and(|u| matches!(u.scheme(), "http" | "https") && u.host_str().is_some_and(|h| h.contains('.')))
}

struct TempDir(PathBuf);
impl TempDir {
    fn new() -> std::io::Result<Self> {
        let d = std::env::temp_dir().join(format!("waves-{:016x}", rand::random::<u64>()));
        std::fs::create_dir(&d)?;
        Ok(Self(d))
    }
}
impl Drop for TempDir {
    // Le son téléchargé ne sert qu'à l'analyse : il est effacé dans tous les cas.
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn ytdlp_command(exe: &Path) -> Command {
    let mut c = Command::new(exe);
    crate::soloist::hidden(&mut c).args(["--ignore-config", "--no-playlist", "--no-warnings", "--encoding", "utf-8"]).env("PYTHONUTF8", "1").env("PYTHONIOENCODING", "utf-8").stdin(Stdio::null());
    c
}
fn ytdlp_error(text: &str) -> String {
    let line = text.lines().rev().find(|l| l.contains("ERROR")).unwrap_or("").trim_start_matches("ERROR:").trim();
    let low = line.to_lowercase();
    if low.contains("unsupported url") {
        "Ce site n'est pas pris en charge.".into()
    } else if low.contains("private") || low.contains("sign in") || low.contains("login") {
        "Cette vidéo est privée ou demande un compte.".into()
    } else if low.contains("getaddrinfo") || low.contains("timed out") {
        "Le site de la vidéo est injoignable.".into()
    } else if line.is_empty() {
        "La vidéo n'a pas pu être lue.".into()
    } else {
        format!("La vidéo n'a pas pu être lue : {}", line.chars().take(220).collect::<String>())
    }
}
/// Lance yt-dlp, donne chaque ligne à `line`, et l'arrête si l'utilisateur annule.
fn run_ytdlp(mut cmd: Command, cancel: &AtomicBool, mut line: impl FnMut(&str)) -> Result<(), String> {
    let mut child = cmd.stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|e| format!("Impossible de lancer yt-dlp : {e}"))?;
    let (out, mut err) = (child.stdout.take().unwrap(), child.stderr.take().unwrap());
    let errors = std::thread::spawn(move || {
        let mut b = vec![];
        let _ = err.read_to_end(&mut b);
        String::from_utf8_lossy(&b).into_owned()
    });
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let mut r = BufReader::new(out);
        let mut b = vec![];
        while r.read_until(b'\n', &mut b).is_ok_and(|n| n > 0) {
            if tx.send(String::from_utf8_lossy(&b).trim_end().to_owned()).is_err() {
                return;
            }
            b.clear();
        }
    });
    loop {
        if cancel.load(Ordering::Relaxed) {
            let _ = child.kill();
            let _ = child.wait();
            return Err("Recherche arrêtée.".into());
        }
        match rx.recv_timeout(std::time::Duration::from_millis(150)) {
            Ok(l) => line(&l),
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
        }
    }
    let status = child.wait().map_err(|e| e.to_string())?;
    if status.success() { Ok(()) } else { Err(ytdlp_error(&errors.join().unwrap_or_default())) }
}

pub fn run(job: Job, emit: impl Fn(Event) + Send + Sync) {
    let r = work(&job, &emit);
    emit(Event::Done(r));
}

/// Ce qui a déjà été montré : par nom, et par morceau Spotify (deux noms peuvent désigner le même).
#[derive(Default)]
struct Seen {
    keys: HashMap<String, String>,
    uris: HashMap<String, String>,
}

fn work(job: &Job, emit: &(impl Fn(Event) + Send + Sync)) -> Result<(), String> {
    let seen = Mutex::new(Seen::default());
    let input = job.input.trim();
    let tmp = TempDir::new().map_err(|e| e.to_string())?;
    let audio;
    if is_link(input) {
        let exe = job.ytdlp.as_deref().ok_or("yt-dlp n'est pas installé.")?;
        emit(Event::Progress(0.02, "Lecture de la page…".into()));
        let mut text = String::new();
        let mut c = ytdlp_command(exe);
        c.args(["-J", "--", input]);
        run_ytdlp(c, &job.cancel, |l| text.push_str(l))?;
        let v: Value = serde_json::from_str(&text).map_err(|_| "La page de la vidéo est illisible.".to_string())?;
        if v["_type"] == "playlist" {
            return Err("Ce lien mène à plusieurs vidéos. Colle le lien d'une seule.".into());
        }
        if v["is_live"] == true {
            return Err("Les directs ne peuvent pas être analysés.".into());
        }
        emit(Event::Info { title: s(&v, "title"), author: s(&v, "uploader"), seconds: v["duration"].as_f64().unwrap_or(0.0) });
        for f in from_page(&v) {
            if job.cancel.load(Ordering::Relaxed) {
                return Err("Recherche arrêtée.".into());
            }
            report(job, f, &seen, emit);
        }
        let info = tmp.0.join("info.json");
        std::fs::write(&info, &text).map_err(|e| e.to_string())?;
        let fetch = |saved: bool| {
            let mut c = ytdlp_command(exe);
            c.args(["-f", "ba[ext=m4a]/ba[acodec^=mp4a]/b[ext=mp4][acodec^=mp4a]/ba[ext=mp3]/b[ext=mp4]", "--max-filesize", "600M", "--newline", "--progress", "-o"]).arg(tmp.0.join("son.%(ext)s"));
            if saved { c.arg("--load-info-json").arg(&info) } else { c.args(["--", input]) };
            run_ytdlp(c, &job.cancel, |l| {
                if let Some(p) = l.strip_prefix("[download]").and_then(|l| l.trim().split('%').next()).and_then(|p| p.trim().parse::<f32>().ok()) {
                    emit(Event::Progress(0.05 + p / 100.0 * 0.25, "Récupération du son…".into()));
                }
            })
        };
        emit(Event::Progress(0.05, "Récupération du son…".into()));
        if let Err(e) = fetch(true) {
            if job.cancel.load(Ordering::Relaxed) {
                return Err(e);
            }
            fetch(false)?;
        }
        audio = std::fs::read_dir(&tmp.0).map_err(|e| e.to_string())?.flatten().map(|e| e.path()).find(|p| p.file_stem().is_some_and(|n| n == "son")).ok_or("Cette vidéo n'a pas de son utilisable.")?;
    } else {
        audio = PathBuf::from(input.trim_matches('"'));
        if !audio.is_file() {
            return Err("Colle un lien complet (https://…) ou choisis un fichier.".into());
        }
        emit(Event::Info { title: audio.file_stem().unwrap_or_default().to_string_lossy().into(), author: "Fichier local".into(), seconds: 0.0 });
    }
    listen(job, &audio, &seen, emit)
}

fn report(job: &Job, f: Found, seen: &Mutex<Seen>, emit: &impl Fn(Event)) {
    let k = key(&f.artist, &f.title);
    {
        let mut s = seen.lock().unwrap();
        if let Some(main) = s.keys.get(&k) {
            return emit(Event::Hit(main.clone()));
        }
        s.keys.insert(k.clone(), k.clone());
    }
    let mut matches = vec![];
    if let Some(i) = &f.isrc {
        matches = job.api.search_tracks(&format!("isrc:{i}"), 3).unwrap_or_default();
    }
    if matches.is_empty() {
        let clean = |t: &str| t.replace(['"', ':'], " ");
        matches = job.api.search_tracks(&format!("{} {}", clean(&f.artist), clean(&f.title)), 5).unwrap_or_default();
    }
    let exact = f.isrc.is_some() && matches.first().is_some_and(|t| score(&f, t) > 0.4);
    matches.sort_by(|a, b| score(&f, b).total_cmp(&score(&f, a)));
    let mut sc = matches.first().map_or(0.0, |t| score(&f, t));
    if exact {
        sc = sc.max(0.95);
    }
    // Un nom lu sur la page peut ne pas être une musique : on exige plus de ressemblance.
    let enough = if f.source == Source::Audio { 0.55 } else { 0.75 };
    if f.source != Source::Audio && sc < 0.5 && !matches.is_empty() {
        return;
    }
    if let Some(t) = matches.first().filter(|_| sc >= enough) {
        let mut s = seen.lock().unwrap();
        if let Some(main) = s.uris.get(&t.uri).cloned() {
            s.keys.insert(k, main.clone());
            return emit(Event::Hit(main));
        }
        s.uris.insert(t.uri.clone(), k);
    }
    emit(Event::Row(Row { keep: sc >= enough, found: f, hits: 1, matches, chosen: 0, score: sc }));
}

const RATE: usize = 16_000;
const WINDOW: usize = 12 * RATE;

pub fn step_seconds(total: f64, p: Precision) -> f64 {
    let base = if total < 90.0 { 8.0 } else { (total / 90.0).max(20.0) };
    base * match p { Precision::Rapide => 2.0, Precision::Normale => 1.0, Precision::Fine => 0.6 }
}

fn listen(job: &Job, file: &Path, seen: &Mutex<Seen>, emit: &(impl Fn(Event) + Send + Sync)) -> Result<(), String> {
    let (tx, rx) = mpsc::sync_channel::<(f64, Vec<i16>)>(4);
    let rx = Mutex::new(rx);
    let (failed, answered) = (Mutex::new(None::<String>), AtomicBool::new(false));
    std::thread::scope(|sc| {
        for _ in 0..3 {
            sc.spawn(|| loop {
                let next = rx.lock().unwrap().recv();
                let Ok((at, samples)) = next else { return };
                if job.cancel.load(Ordering::Relaxed) {
                    continue;
                }
                match recognize(&samples) {
                    Ok(f) => {
                        answered.store(true, Ordering::Relaxed);
                        if let Some(mut f) = f {
                            f.at = Some(at);
                            report(job, f, seen, emit);
                        }
                    }
                    Err(e) => *failed.lock().unwrap() = Some(e),
                }
            });
        }
        let r = decode(file, job.precision, &job.cancel, |at, w, total| {
            let _ = tx.send((at, w));
            emit(Event::Progress(0.3 + 0.7 * (at / total.max(1.0)) as f32, format!("Écoute à {}", clock((at * 1000.0) as u64))));
        });
        drop(tx);
        r
    })?;
    if job.cancel.load(Ordering::Relaxed) {
        return Err("Recherche arrêtée.".into());
    }
    match failed.into_inner().unwrap() {
        Some(e) if !answered.load(Ordering::Relaxed) => Err(format!("Le service de reconnaissance ne répond pas : {e}")),
        _ => Ok(()),
    }
}

fn recognize(samples: &[i16]) -> Result<Option<Found>, String> {
    let config = songrec::Config { quiet_mode: true, ..Default::default() };
    let sig = songrec::SignatureGenerator::make_signature_from_buffer(samples);
    let v = songrec::fingerprinting::communication::recognize_song_from_signature_with_config(&sig, &config).map_err(|e| e.to_string())?;
    let t = &v["track"];
    Ok(t["title"].as_str().map(|title| Found { artist: s(t, "subtitle"), title: title.into(), at: None, source: Source::Audio, isrc: t["isrc"].as_str().map(Into::into) }))
}

/// Passe de la fréquence du fichier à 16 kHz mono, avec un filtre contre le repliement.
struct Resampler {
    ratio: f64,
    half: usize,
    table: Vec<Vec<f32>>,
    buf: Vec<f32>,
    base: u64,
    out: u64,
}
impl Resampler {
    const PHASES: usize = 128;
    fn new(rate: u32) -> Self {
        let ratio = rate as f64 / RATE as f64;
        let cut = (1.0 / ratio).min(1.0) * 0.92;
        let half = (12.0 * ratio.max(1.0)).ceil() as usize;
        let table = (0..Self::PHASES)
            .map(|p| {
                let frac = p as f64 / Self::PHASES as f64;
                let mut h: Vec<f64> = (0..2 * half)
                    .map(|i| {
                        let x = i as f64 - (half as f64 - 1.0) - frac;
                        let sinc = if x.abs() < 1e-9 { 1.0 } else { (std::f64::consts::PI * x * cut).sin() / (std::f64::consts::PI * x * cut) };
                        let w = (std::f64::consts::PI * x / (2.0 * half as f64)).cos().max(0.0).powi(2);
                        sinc * w
                    })
                    .collect();
                let sum: f64 = h.iter().sum();
                h.iter_mut().for_each(|x| *x /= sum);
                h.into_iter().map(|x| x as f32).collect()
            })
            .collect();
        // Le début est complété par du silence, pour centrer le filtre sur le premier échantillon.
        Self { ratio, half, table, buf: vec![0.0; half], base: 0, out: 0 }
    }
    /// `want(n)` évite le calcul pour les moments qui ne seront pas écoutés.
    fn push(&mut self, input: &[f32], want: impl Fn(u64) -> bool, mut sink: impl FnMut(u64, i16)) {
        self.buf.extend_from_slice(input);
        loop {
            let pos = self.out as f64 * self.ratio;
            // `buf[i]` contient l'échantillon d'entrée `base + i - half`.
            let start = (pos as u64 + 1 - self.base) as usize;
            if start + 2 * self.half > self.buf.len() {
                break;
            }
            if want(self.out) {
                let h = &self.table[(pos.fract() * Self::PHASES as f64) as usize];
                let y: f32 = h.iter().zip(&self.buf[start..]).map(|(a, b)| a * b).sum();
                sink(self.out, (y.clamp(-1.0, 1.0) * 32767.0) as i16);
            }
            self.out += 1;
        }
        let used = ((self.out as f64 * self.ratio) as u64).saturating_sub(self.base) as usize;
        if used > 1 << 16 {
            let used = used.min(self.buf.len());
            self.buf.drain(..used);
            self.base += used as u64;
        }
    }
}

pub fn decode(file: &Path, precision: Precision, cancel: &AtomicBool, mut window: impl FnMut(f64, Vec<i16>, f64)) -> Result<(), String> {
    use symphonia::core::{audio::SampleBuffer, codecs::CODEC_TYPE_NULL, errors::Error, io::MediaSourceStream, probe::Hint};
    let src = std::fs::File::open(file).map_err(|e| e.to_string())?;
    let mut hint = Hint::new();
    if let Some(e) = file.extension().and_then(|e| e.to_str()) {
        hint.with_extension(e);
    }
    let bad = |_| "Ce format de son n'est pas pris en charge.".to_string();
    let mut format = symphonia::default::get_probe().format(&hint, MediaSourceStream::new(Box::new(src), Default::default()), &Default::default(), &Default::default()).map_err(bad)?.format;
    let (id, params) = format.tracks().iter().find(|t| t.codec_params.codec != CODEC_TYPE_NULL && t.codec_params.sample_rate.is_some()).map(|t| (t.id, t.codec_params.clone())).ok_or("Ce fichier n'a pas de son utilisable.")?;
    let mut dec = symphonia::default::get_codecs().make(&params, &Default::default()).map_err(bad)?;
    let total = params.n_frames.zip(params.sample_rate).map_or(600.0, |(n, r)| n as f64 / r as f64);
    let step = (step_seconds(total, precision) * RATE as f64) as u64;

    let mut rs: Option<(u32, Resampler)> = None;
    // Plusieurs extraits peuvent se chevaucher quand le pas est court.
    let mut open: std::collections::BTreeMap<u64, Vec<i16>> = Default::default();
    let (mut errors, mut sent) = (0, 0);
    loop {
        if cancel.load(Ordering::Relaxed) {
            return Ok(());
        }
        let p = match format.next_packet() {
            Ok(p) => p,
            Err(Error::ResetRequired) => return Err("Ce fichier est abîmé.".into()),
            Err(_) => break,
        };
        if p.track_id() != id {
            continue;
        }
        let b = match dec.decode(&p) {
            Ok(b) => b,
            Err(Error::DecodeError(_)) if errors < 200 => {
                errors += 1;
                continue;
            }
            Err(e) => return Err(format!("Son illisible : {e}")),
        };
        let spec = *b.spec();
        let ch = spec.channels.count().max(1);
        let mut sb = SampleBuffer::<f32>::new(b.capacity() as u64, spec);
        sb.copy_interleaved_ref(b);
        let mono: Vec<f32> = sb.samples().chunks_exact(ch).map(|f| f.iter().sum::<f32>() / ch as f32).collect();
        // La vraie fréquence n'est parfois connue qu'après le premier paquet.
        let (_, r) = rs.get_or_insert_with(|| (spec.rate, Resampler::new(spec.rate)));
        r.push(&mono, |n| n % step < WINDOW as u64, |n, x| {
            let last = n / step;
            for i in (0..=last).rev().take_while(|i| n - i * step < WINDOW as u64) {
                open.entry(i).or_default().push(x);
            }
        });
        while let Some(e) = open.first_entry().filter(|e| e.get().len() >= WINDOW) {
            let (i, w) = e.remove_entry();
            window((i * step) as f64 / RATE as f64, w, total);
            sent += 1;
        }
    }
    for (i, w) in open {
        // La fin n'est utile que si elle est assez longue, ou si c'est tout ce qu'on a.
        if w.len() >= 6 * RATE || (sent == 0 && w.len() >= 3 * RATE) {
            window((i * step) as f64 / RATE as f64, w, total);
            sent += 1;
        }
    }
    if sent == 0 { Err("Le son est trop court pour être reconnu.".into()) } else { Ok(()) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn noms_nettoyes() {
        assert_eq!(norm("Été Indien (Official Video) [4K]"), "ete indien");
        assert_eq!(norm("Song feat. Someone"), "song");
        assert_eq!(norm("Don't Stop"), "dont stop");
        assert_eq!(norm("(Intro)"), "intro");
    }
    #[test]
    fn pistes_de_la_page() {
        let v = json!({"title":"Mix du soir","categories":["Music"],
            "description":"Ma chaîne : https://x.y\n0:00 Lune Basse - Marée\n12:34 – Nord Vif – Aurore (Live)\n1:02:03 Bla sans separateur\nRendez-vous à 18:30",
            "chapters":[{"title":"Lune Basse - Marée","start_time":0.0},{"title":"Pause","start_time":90.0}]});
        let f = from_page(&v);
        assert_eq!(f.len(), 2, "{f:?}");
        assert_eq!((f[1].artist.as_str(), f[1].title.as_str(), f[1].at), ("Nord Vif", "Aurore (Live)", Some(754.0)));
        let seul = from_page(&json!({"title":"Nord Vif - Aurore","categories":["Music"]}));
        assert_eq!(seul.len(), 1);
        assert!(from_page(&json!({"title":"Mon vlog - jour 3","categories":["People"]})).is_empty());
    }
    #[test]
    fn score_distingue_les_titres() {
        let f = Found { artist: "Nord Vif".into(), title: "Aurore".into(), at: None, source: Source::Audio, isrc: None };
        let t = |n: &str, a: &str| Track { name: n.into(), artists: vec![Named { name: a.into(), id: "".into() }], ..Default::default() };
        assert!(score(&f, &t("Aurore - Remastered 2011", "Nord Vif")) > 0.9);
        assert!(score(&f, &t("Tempête", "Autre Groupe")) < 0.5);
    }
    #[test]
    fn liens_acceptes() {
        assert!(is_link(" https://exemple.fr/v?x=1 "));
        assert!(!is_link("--exec=calc") && !is_link("file:///c:/x") && !is_link("C:\\a.mp4"));
    }

    /// Interroge le vrai service : `cargo test -- --ignored`.
    #[test]
    #[ignore = "utilise Internet"]
    fn service_de_reconnaissance_repond() {
        let noise: Vec<i16> = (0..WINDOW).map(|i| ((i as f64 * 0.31).sin() * 9000.0 + (i as f64 * i as f64 * 1e-6).sin() * 9000.0) as i16).collect();
        let r = recognize(&noise);
        assert!(matches!(r, Ok(None)), "{r:?}");
    }

    fn wav(rate: u32, secs: f64, freq: f64) -> tempwav::File {
        let n = (rate as f64 * secs) as u32;
        let mut b = vec![];
        b.extend(b"RIFF");
        b.extend((36 + n * 4).to_le_bytes());
        b.extend(b"WAVEfmt ");
        b.extend(16u32.to_le_bytes());
        b.extend(1u16.to_le_bytes());
        b.extend(2u16.to_le_bytes());
        b.extend(rate.to_le_bytes());
        b.extend((rate * 4).to_le_bytes());
        b.extend(4u16.to_le_bytes());
        b.extend(16u16.to_le_bytes());
        b.extend(b"data");
        b.extend((n * 4).to_le_bytes());
        for i in 0..n {
            let x = ((i as f64 / rate as f64 * freq * std::f64::consts::TAU).sin() * 16000.0) as i16;
            b.extend(x.to_le_bytes());
            b.extend(x.to_le_bytes());
        }
        tempwav::File::new(b)
    }
    mod tempwav {
        pub struct File(pub std::path::PathBuf);
        impl File {
            pub fn new(b: Vec<u8>) -> Self {
                let p = std::env::temp_dir().join(format!("waves-test-{:016x}.wav", rand::random::<u64>()));
                std::fs::write(&p, b).unwrap();
                Self(p)
            }
        }
        impl Drop for File {
            fn drop(&mut self) {
                let _ = std::fs::remove_file(&self.0);
            }
        }
    }
    fn rms(w: &[i16]) -> f64 {
        (w.iter().map(|x| (*x as f64).powi(2)).sum::<f64>() / w.len() as f64).sqrt()
    }
    #[test]
    fn decoupe_et_garde_la_note() {
        let f = wav(44_100, 40.0, 1000.0);
        let mut got = vec![];
        decode(&f.0, Precision::Normale, &AtomicBool::new(false), |at, w, total| got.push((at, w, total))).unwrap();
        assert_eq!(got.iter().map(|g| g.0).collect::<Vec<_>>(), [0.0, 8.0, 16.0, 24.0, 32.0]);
        assert_eq!(got[0].1.len(), WINDOW);
        // Compte les passages par zéro : 1000 Hz pendant 12 s.
        let w = &got[1].1;
        let z = w.windows(2).filter(|p| p[0] < 0 && p[1] >= 0).count() as f64 / 12.0;
        assert!((z - 1000.0).abs() < 2.0, "{z}");
        assert!((rms(w) - 11314.0).abs() < 300.0, "{}", rms(w));
    }
    #[test]
    fn coupe_les_aigus_au_lieu_de_les_replier() {
        let f = wav(48_000, 13.0, 11_000.0);
        let mut worst = 0f64;
        decode(&f.0, Precision::Normale, &AtomicBool::new(false), |_, w, _| worst = worst.max(rms(&w))).unwrap();
        assert!(worst < 120.0, "{worst}");
    }
    #[test]
    fn trop_court() {
        let f = wav(16_000, 1.0, 440.0);
        assert!(decode(&f.0, Precision::Fine, &AtomicBool::new(false), |_, _, _| {}).is_err());
    }
}
