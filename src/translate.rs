//! Traduction des paroles, ligne par ligne.
//!
//! Elle passe par la page publique de Google Traduction, sans compte ni clé : ce n'est pas un accès
//! officiel, il peut cesser de marcher. Seul le texte des paroles lui est envoyé, et rien n'est gardé sur le disque.
use crate::lyrics::Found;
use serde_json::Value;
use std::collections::HashMap;
use std::sync::mpsc;
use std::time::{Duration, Instant};

pub const LANGS: [(&str, &str); 6] = [("fr", "Français"), ("en", "Anglais"), ("es", "Espagnol"), ("de", "Allemand"), ("it", "Italien"), ("pt", "Portugais")];
const MAX: usize = 60;

#[derive(Clone, Debug, PartialEq)]
pub enum Told {
    /// Une traduction par ligne ; vide là où il n'y a rien à montrer.
    Lines(Vec<String>),
    /// Déjà dans la langue demandée.
    Same,
    Later(Instant),
}
struct Ask {
    key: String,
    to: &'static str,
    lines: Vec<String>,
}
pub struct Store {
    map: HashMap<String, (u64, Option<Told>)>,
    turn: u64,
    tx: mpsc::Sender<Ask>,
    rx: mpsc::Receiver<(String, Told)>,
}
/// La langue du réglage, si Waves la connaît.
pub fn lang(code: &str) -> &'static str {
    LANGS.iter().find(|l| l.0 == code).map_or("fr", |l| l.0)
}
impl Store {
    pub fn new(wake: impl Fn() + Send + 'static) -> Self {
        let ((tx, ask), (say, rx)) = (mpsc::channel::<Ask>(), mpsc::channel());
        std::thread::spawn(move || {
            let http = reqwest::blocking::Client::builder().user_agent("Mozilla/5.0").timeout(Duration::from_secs(12)).build().expect("client HTTP");
            while let Ok(mut a) = ask.recv() {
                for newer in ask.try_iter() {
                    let _ = say.send((std::mem::replace(&mut a, newer).key, Told::Later(Instant::now())));
                }
                let told = if a.key.contains(":demo") { crate::demo::translate(&a.lines) } else { tell(&a.lines, |l| fetch(&http, a.to, l), a.to) };
                if say.send((a.key, told)).is_err() {
                    return;
                }
                wake();
                std::thread::sleep(Duration::from_millis(300));
            }
        });
        Self { map: HashMap::new(), turn: 0, tx, rx }
    }
    pub fn want(&mut self, uri: &str, to: &str, found: &Found) {
        for (k, t) in self.rx.try_iter() {
            self.map.insert(k, (self.turn, Some(t)));
        }
        self.turn += 1;
        let (key, to) = (format!("{to} {uri}"), lang(to));
        if let Some(e) = self.map.get_mut(&key) {
            e.0 = self.turn;
            if !matches!(&e.1, Some(Told::Later(at)) if Instant::now() >= *at) {
                return;
            }
        }
        let lines: Vec<String> = match found {
            Found::Synced(l) | Found::Other { lines: l, .. } => l.iter().map(|l| l.text.clone()).collect(),
            Found::Plain(l) => l.clone(),
            _ => return,
        };
        self.map.insert(key.clone(), (self.turn, None));
        let _ = self.tx.send(Ask { key, to, lines });
        if self.map.len() > MAX {
            if let Some(old) = self.map.iter().filter(|(_, v)| v.1.is_some()).min_by_key(|(_, v)| v.0).map(|(k, _)| k.clone()) {
                self.map.remove(&old);
            }
        }
    }
    pub fn get(&self, uri: &str, to: &str) -> Option<&Told> {
        self.map.get(&format!("{to} {uri}"))?.1.as_ref()
    }
}

/// Langue reconnue et traduction, dans l'ordre et une par ligne demandée.
type Reply = Result<(String, Vec<String>), u64>;
fn fetch(http: &reqwest::blocking::Client, to: &str, lines: &[String]) -> Reply {
    let r = http
        .post("https://translate.googleapis.com/translate_a/single")
        .query(&[("client", "gtx"), ("sl", "auto"), ("tl", to), ("dt", "t")])
        .form(&[("q", lines.join("\n"))])
        .send()
        .map_err(|_| 20u64)?;
    if !r.status().is_success() {
        // Trop de demandes, ou service fermé : on n'insiste pas.
        return Err(600);
    }
    Ok(read(&r.json().map_err(|_| 120u64)?))
}
fn read(v: &Value) -> (String, Vec<String>) {
    let text: String = v[0].as_array().into_iter().flatten().filter_map(|s| s[0].as_str()).collect();
    (v[2].as_str().unwrap_or_default().to_owned(), text.split('\n').map(|l| l.trim().to_owned()).collect())
}
/// Un refrain n'est demandé qu'une fois. Si le compte des lignes n'y est pas, on redemande par moitiés.
fn tell(lines: &[String], mut ask: impl FnMut(&[String]) -> Reply, to: &str) -> Told {
    let mut once: Vec<String> = vec![];
    for l in lines.iter().filter(|l| l.chars().any(char::is_alphabetic)) {
        if !once.contains(l) {
            once.push(l.clone());
        }
    }
    if once.is_empty() {
        return Told::Same;
    }
    let mut known: HashMap<String, String> = HashMap::new();
    let (mut todo, mut calls, mut foreign) = (vec![once], 0, false);
    while let Some(part) = todo.pop() {
        calls += 1;
        if calls > 14 {
            break;
        }
        match ask(&part) {
            Err(s) => return Told::Later(Instant::now() + Duration::from_secs(s)),
            Ok((from, _)) if from.split('-').next() == Some(to) => {}
            Ok((_, out)) if out.len() == part.len() => {
                foreign = true;
                known.extend(part.into_iter().zip(out));
            }
            Ok(_) if part.len() > 1 => {
                let (a, b) = part.split_at(part.len() / 2);
                todo.extend([b.to_vec(), a.to_vec()]);
            }
            Ok((_, out)) => {
                foreign = true;
                known.insert(part[0].clone(), out.join(" "));
            }
        }
    }
    if !foreign {
        return Told::Same;
    }
    // Une ligne inchangée (« la la la », un nom) n'a pas besoin d'être répétée.
    let plain = |t: &str| t.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect::<String>();
    Told::Lines(lines.iter().map(|l| known.get(l).filter(|t| plain(t) != plain(l)).cloned().unwrap_or_default()).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    fn l(t: &[&str]) -> Vec<String> {
        t.iter().map(|s| s.to_string()).collect()
    }
    #[test]
    fn chaque_ligne_garde_sa_traduction() {
        let v = json!([[["un\n", "one\n", null], ["deux\ntrois", "two\nthree", null]], null, "en"]);
        assert_eq!(read(&v), ("en".into(), l(&["un", "deux", "trois"])));
        let mut asked = vec![];
        let song = l(&["one", "", "two", "one", "la la", "♪"]);
        let t = tell(&song, |p| { asked.push(p.len()); Ok(("en".into(), p.iter().map(|x| match x.as_str() { "one" => "un", "two" => "deux", o => o }.to_string()).collect())) }, "fr");
        assert_eq!((t, asked), (Told::Lines(l(&["un", "", "deux", "un", "", ""])), vec![3]));
    }
    #[test]
    fn lignes_melangees_redemandees_par_moities() {
        // Le service colle les lignes dès qu'il y en a plus de deux.
        let ask = |p: &[String]| Ok(("en".into(), if p.len() > 2 { vec!["mélange".into()] } else { p.iter().map(|x| format!("{x}!t")).collect() }));
        assert_eq!(tell(&l(&["a", "b", "c", "d", "e"]), ask, "fr"), Told::Lines(l(&["a!t", "b!t", "c!t", "d!t", "e!t"])));
        assert_eq!(tell(&l(&["salut"]), |_| Ok(("fr".into(), l(&["salut"]))), "fr"), Told::Same);
        assert!(matches!(tell(&l(&["a"]), |_| Err(5), "fr"), Told::Later(_)));
        assert_eq!(tell(&l(&["", "♪"]), |_| panic!("rien à demander"), "fr"), Told::Same);
        assert_eq!((lang("es"), lang("xx")), ("es", "fr"));
    }
    #[test]
    #[ignore = "demande Internet"]
    fn vrai_service() {
        let http = reqwest::blocking::Client::builder().user_agent("Mozilla/5.0").timeout(Duration::from_secs(12)).build().unwrap();
        let song = l(&["The sea is calm tonight", "", "I walk along the shore", "Nobody knows my name", "The sea is calm tonight", "What if we never leave?"]);
        let Told::Lines(t) = tell(&song, |p| fetch(&http, "fr", p), "fr") else { panic!("pas de traduction") };
        println!("{t:?}");
        assert!(t.len() == 6 && t[0].to_lowercase().contains("mer") && t[0] == t[4] && t[1].is_empty());
        assert_eq!(tell(&l(&["Je marche le long du quai", "La nuit est claire"]), |p| fetch(&http, "fr", p), "fr"), Told::Same);
    }
}
