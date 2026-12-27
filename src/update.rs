//! Mises à jour depuis un dépôt Git privé.
//!
//! Waves passe par Git, déjà installé et déjà connecté : il ne voit, ne garde et ne demande aucune clé.
//! Chaque version est une étiquette « v1.2.3 » qui contient seulement le programme et ses nouveautés.
use crate::install::{EXE, number};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

pub const NOTES: &str = "NOUVEAUTES.txt";

/// Adresse du dépôt, écrite dans `.cargo/config.toml`. Sans elle, Waves ne cherche rien.
pub fn repo() -> Option<String> {
    #[cfg(any(test, feature = "capture"))]
    if let Ok(r) = std::env::var("WAVES_DEPOT_ESSAI") {
        return Some(r);
    }
    option_env!("WAVES_DEPOT").filter(|r| !r.is_empty()).map(Into::into)
}

#[derive(Clone, PartialEq, Debug)]
pub enum State {
    Unknown,
    Checking,
    /// Rien de plus récent.
    Fresh,
    Ready(String),
    Getting(String),
    Failed(String),
}

fn git(args: &[&str]) -> Result<String, String> {
    let mut c = Command::new("git");
    // Git ne doit jamais ouvrir de fenêtre ni attendre une réponse : c'est une vérification discrète.
    c.args(["-c", "http.lowSpeedLimit=1000", "-c", "http.lowSpeedTime=20", "-c", "advice.detachedHead=false"]).args(args);
    c.env("GIT_TERMINAL_PROMPT", "0").env("GCM_INTERACTIVE", "never").env("LC_ALL", "C").env_remove("GIT_DIR").env_remove("GIT_WORK_TREE");
    let out = crate::soloist::hidden(&mut c).stdin(Stdio::null()).output().map_err(|_| "Git n'est pas installé sur ce PC.".to_owned())?;
    if out.status.success() { Ok(String::from_utf8_lossy(&out.stdout).into_owned()) } else { Err(reason(&String::from_utf8_lossy(&out.stderr))) }
}
fn reason(e: &str) -> String {
    let e = e.to_lowercase();
    if ["could not resolve", "failed to connect", "timed out", "too slow", "unable to access"].iter().any(|t| e.contains(t)) && !e.contains("403") {
        "GitHub ne répond pas. Vérifie ta connexion Internet."
    } else if ["authentication", "could not read username", "403", "not found", "denied"].iter().any(|t| e.contains(t)) {
        "GitHub refuse l'accès au dépôt. Reconnecte Git à ton compte."
    } else {
        "Git n'a pas pu lire le dépôt."
    }
    .into()
}
/// Signal donné par `publier.ps1` : une version vient de sortir, inutile d'attendre la prochaine recherche.
pub const NEWS_EVENT: &str = if cfg!(feature = "capture") { "Local\\WavesEssaiNouvelleVersion" } else { "Local\\WavesNouvelleVersion" };
/// Attente avant la recherche suivante. Rien ne presse pendant un jeu, ni quand le dépôt ne répond pas.
pub fn pause(failed: bool, playing_game: bool) -> std::time::Duration {
    #[cfg(feature = "capture")]
    if let Some(n) = std::env::var("WAVES_RYTHME").ok().and_then(|n| n.parse().ok()) {
        return std::time::Duration::from_secs(n);
    }
    std::time::Duration::from_secs(if failed { 30 * 60 } else if playing_game { 15 * 60 } else { 2 * 60 })
}
/// La plus haute des étiquettes de version.
fn newest(refs: &str) -> Option<String> {
    refs.lines().filter_map(|l| l.split_once("refs/tags/")).filter_map(|(_, t)| Some((number(t)?, t.trim()))).max().map(|(_, t)| t.to_owned())
}
/// L'étiquette d'une version plus récente que `current`, s'il y en a une.
pub fn check(repo: &str, current: &str) -> Result<Option<String>, String> {
    let refs = git(&["ls-remote", "--tags", "--refs", "--", repo, "v*"])?;
    Ok(newest(&refs).filter(|t| number(t) > number(current)))
}
/// Un dossier par Waves ouvert : effacer les restes des autres ne touche jamais au téléchargement en cours.
fn dir() -> PathBuf {
    crate::config::data_dir().join(format!("maj-{}", std::process::id()))
}
/// Efface les restes des mises à jour déjà posées.
pub fn clean() {
    let own = dir();
    for f in std::fs::read_dir(crate::config::data_dir()).into_iter().flatten().flatten() {
        if f.path() != own && f.file_name().to_string_lossy().starts_with("maj-") {
            wipe(&f.path());
        }
    }
}
fn wipe(d: &Path) {
    // Git met ses fichiers en lecture seule, ce que Windows refuse d'effacer.
    fn open_up(d: &Path) {
        for f in std::fs::read_dir(d).into_iter().flatten().flatten() {
            let (p, Ok(m)) = (f.path(), f.metadata()) else { continue };
            if m.is_dir() {
                open_up(&p);
            } else if m.permissions().readonly() {
                let mut r = m.permissions();
                #[allow(clippy::permissions_set_readonly_false)]
                r.set_readonly(false);
                let _ = std::fs::set_permissions(&p, r);
            }
        }
    }
    open_up(d);
    let _ = std::fs::remove_dir_all(d);
}
/// Télécharge cette version. Rend le programme, prêt à être ouvert : c'est lui qui se mettra en place.
pub fn get(repo: &str, tag: &str) -> Result<PathBuf, String> {
    let d = dir();
    wipe(&d);
    git(&["clone", "--quiet", "--depth", "1", "--single-branch", "--branch", tag, "--", repo, &d.to_string_lossy()])?;
    let exe = d.join(EXE);
    let good = std::fs::read(&exe).is_ok_and(|b| b.len() > 1_000_000 && b.starts_with(b"MZ"));
    if good { Ok(exe) } else { Err("Le fichier reçu n'est pas un Waves complet.".into()) }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn trouve_la_plus_recente() {
        let refs = "aa\trefs/tags/v1.2.0\nbb\trefs/tags/v1.10.0\ncc\trefs/tags/v1.9.3\ndd\trefs/tags/essai\nee\trefs/tags/v2-beta\n";
        assert_eq!(newest(refs).as_deref(), Some("v1.10.0"));
        assert!(newest("").is_none());
    }
    /// Demande Internet et le dépôt réglé dans `.cargo/config.toml`. À lancer avec `WAVES_DATA` vers un dossier d'essai.
    #[test]
    #[ignore = "demande Internet et l'accès au dépôt"]
    fn vrai_depot() {
        assert!(std::env::var_os("WAVES_DATA").is_some());
        let repo = repo().unwrap();
        let tag = check(&repo, "0.0.1").unwrap().expect("une version publiée");
        assert_eq!(check(&repo, &tag), Ok(None));
        let exe = get(&repo, &tag).unwrap();
        assert!(exe.with_file_name(NOTES).is_file());
        println!("{tag} : {} octets", std::fs::metadata(&exe).unwrap().len());
        wipe(&dir());
        assert!(!exe.exists());
        assert!(check("https://github.com/Hakari-911/n-existe-pas-81723.git", "0.0.1").unwrap_err().contains("accès"));
    }
    #[test]
    fn explique_les_refus() {
        assert!(reason("fatal: unable to access 'https://x': Could not resolve host: github.com").contains("Internet"));
        assert!(reason("remote: Repository not found.").contains("accès"));
        assert!(reason("fatal: unable to access 'https://x/': The requested URL returned error: 403").contains("accès"));
        assert!(reason("fatal: could not read Username for 'https://github.com': terminal prompts disabled").contains("accès"));
    }
}
