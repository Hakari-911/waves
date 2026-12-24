//! Réglages enregistrés dans `%APPDATA%\Waves`. Aucun jeton ni clé ici.
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug)]
pub enum Precision {
    Rapide,
    Normale,
    Fine,
}

/// Lecteur qui joue la musique sur ce PC.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug)]
pub enum Player {
    Soloist,
    App,
}

#[derive(Serialize, Deserialize, Clone)]
#[serde(default)]
pub struct Config {
    pub client_id: String,
    pub theme: String,
    /// "ce-pc" pour le lecteur choisi, sinon l'identifiant d'un autre appareil.
    pub output: String,
    pub soloist_path: Option<PathBuf>,
    pub soloist_key_set: bool,
    pub ytdlp_path: Option<PathBuf>,
    pub volume: u8,
    pub library_width: f32,
    pub video_precision: Precision,
    pub video_auto_create: bool,
    pub zoom: f32,
    /// Ordre choisi à la souris. Vide : celui de Spotify.
    pub playlist_order: Vec<String>,
    /// Fermer la fenêtre range Waves près de l'horloge au lieu de quitter.
    pub close_hides: bool,
    /// Centre de l'îlot, en pixels réels. `None` : en haut, au milieu.
    pub island_at: Option<[f32; 2]>,
    /// Le mini-lecteur s'ouvre seul quand la fenêtre est réduite.
    pub mini_auto: bool,
    /// Baisse la musique quand quelqu'un parle sur Discord, à ce volume en %.
    pub duck: bool,
    pub duck_to: u8,
    /// Lance la playlist d'un jeu quand il s'ouvre.
    pub play_games: bool,
    pub games: Vec<crate::games::Game>,
    /// Derniers programmes vus en plein écran, à proposer.
    pub seen_games: Vec<crate::games::Game>,
    /// Dernières playlists où un titre a été ajouté, la plus récente d'abord.
    pub recent_lists: Vec<String>,
    /// Écran de veille : minutes sans geste (0 : jamais) et écran, le principal étant le premier.
    pub veille: u8,
    pub veille_screen: u8,
    /// Démarre avec Windows, en capsule. `None` : pas encore inscrit.
    pub startup: Option<bool>,
    /// Enfonce la capsule dans le bord quand une app est en plein écran.
    pub tuck: bool,
    /// Cherche les nouvelles versions.
    pub updates: bool,
    /// Paroles en plein écran, dans la version qui les a.
    pub lyrics: bool,
    /// Montre le titre en cours sur Discord.
    pub discord: bool,
    /// Numéro public de l'app créée chez Discord.
    pub discord_id: String,
    /// `None` : pas encore choisi.
    pub player: Option<Player>,
    /// Dernière mémoire mesurée sur ce PC, en Mo.
    pub soloist_mb: Option<f32>,
    pub app_mb: Option<f32>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            client_id: String::new(),
            theme: crate::theme::DEFAULT.into(),
            output: "ce-pc".into(),
            soloist_path: None,
            soloist_key_set: false,
            ytdlp_path: None,
            volume: 60,
            library_width: 250.0,
            video_precision: Precision::Normale,
            video_auto_create: false,
            zoom: 1.0,
            playlist_order: vec![],
            close_hides: false,
            island_at: None,
            mini_auto: true,
            duck: true,
            duck_to: 35,
            play_games: true,
            games: vec![],
            seen_games: vec![],
            recent_lists: vec![],
            veille: 5,
            veille_screen: 1,
            startup: None,
            tuck: true,
            updates: true,
            lyrics: false,
            discord: false,
            discord_id: String::new(),
            player: None,
            soloist_mb: None,
            app_mb: None,
        }
    }
}

/// L'app s'appelait Ondine : on reprend son dossier (réglages, thèmes, lecteur) sous le nouveau nom.
/// S'il est occupé, on continue de l'utiliser tel quel et on réessaiera au prochain lancement.
fn adopt(new: PathBuf, old: PathBuf) -> PathBuf {
    if !new.exists() && old.is_dir() && std::fs::rename(&old, &new).is_err() { old } else { new }
}

/// `WAVES_DATA` sert aux essais, pour ne pas toucher aux vrais réglages.
pub fn data_dir() -> PathBuf {
    static DIR: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    DIR.get_or_init(|| {
        let dir = std::env::var_os("WAVES_DATA").map(PathBuf::from).unwrap_or_else(|| {
            let base = std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
            adopt(base.join("Waves"), base.join("Ondine"))
        });
        let _ = std::fs::create_dir_all(&dir);
        dir
    })
    .clone()
}

/// Écrit à côté puis renomme : une coupure ne laisse pas un fichier à moitié écrit.
pub fn write_atomic(path: &std::path::Path, data: &str) -> std::io::Result<()> {
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, data)?;
    std::fs::rename(&tmp, path)
}

impl Config {
    pub fn load() -> Self {
        let path = data_dir().join("config.json");
        let Ok(text) = std::fs::read_to_string(&path) else { return Self::default() };
        serde_json::from_str(&text).unwrap_or_else(|_| {
            // Fichier abîmé : on le garde de côté au lieu de l'écraser.
            let _ = std::fs::rename(&path, path.with_extension("abime.json"));
            Self::default()
        })
    }
    pub fn save(&self) {
        if let Ok(text) = serde_json::to_string_pretty(self) {
            let _ = write_atomic(&data_dir().join("config.json"), &text);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reprend_l_ancien_dossier_une_seule_fois() {
        let base = std::env::temp_dir().join(format!("waves-test-{:016x}", rand::random::<u64>()));
        let (new, old) = (base.join("Waves"), base.join("Ondine"));
        std::fs::create_dir_all(&old).unwrap();
        std::fs::write(old.join("config.json"), "{}").unwrap();
        assert_eq!(adopt(new.clone(), old.clone()), new);
        assert!(new.join("config.json").is_file() && !old.exists());
        // Un dossier déjà en place n'est jamais remplacé.
        std::fs::create_dir_all(&old).unwrap();
        assert_eq!(adopt(new.clone(), old.clone()), new);
        assert!(new.join("config.json").is_file() && old.exists());
        std::fs::remove_dir_all(&base).unwrap();
    }
}
