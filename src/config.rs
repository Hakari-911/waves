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

/// Où se trouvent les boutons de la fenêtre.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug)]
pub enum BarPlace {
    /// Une barre à part, tout en haut.
    Above,
    /// Pas de barre : les boutons sont à côté de la recherche.
    Merged,
    /// Rien, sauf quand la souris touche le haut de la fenêtre.
    Hidden,
}
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug)]
pub enum BarButtons {
    Dots,
    DotsLeft,
    Windows,
}
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug)]
#[serde(default)]
pub struct Bar {
    pub place: BarPlace,
    pub buttons: BarButtons,
    /// Aux couleurs du thème ; sinon presque noire.
    pub themed: bool,
}
impl Default for Bar {
    fn default() -> Self {
        Self { place: BarPlace::Above, buttons: BarButtons::Dots, themed: false }
    }
}
/// D'où vient la couleur de la capsule.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug)]
pub enum Look {
    Black,
    Theme,
    /// Un ton sombre de la pochette, qui change avec le titre.
    Cover,
    Own,
}
/// La capsule telle que l'utilisateur la veut.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Capsule {
    pub look: Look,
    pub color: crate::theme::Hex,
    /// En %. Ouverte, elle reste assez pleine pour se lire.
    pub opacity: u8,
    pub scale: u8,
    /// Largeur au repos, avant l'échelle.
    pub width: u16,
    pub cover: bool,
    pub title: bool,
    pub bars: bool,
    /// Annonce chaque nouveau titre en s'élargissant.
    pub news: bool,
    /// Fait défiler les titres trop longs.
    pub roll: bool,
}
impl Default for Capsule {
    fn default() -> Self {
        Self { look: Look::Black, color: crate::theme::Hex(eframe::egui::Color32::from_rgb(0x2a, 0x1f, 0x5c)), opacity: 100, scale: 100, width: 216, cover: true, title: true, bars: true, news: true, roll: true }
    }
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
    pub library_hidden: bool,
    pub bar: Bar,
    pub layout: crate::layout::Layout,
    pub video_precision: Precision,
    pub video_auto_create: bool,
    pub zoom: f32,
    /// Ordre choisi à la souris. Vide : celui de Spotify.
    pub playlist_order: Vec<String>,
    /// Fermer la fenêtre range Waves près de l'horloge au lieu de quitter.
    pub close_hides: bool,
    /// Centre de l'îlot, en pixels réels. `None` : en haut, au milieu.
    pub island_at: Option<[f32; 2]>,
    pub capsule: Capsule,
    /// Le mini-lecteur s'ouvre seul quand la fenêtre est réduite.
    pub mini_auto: bool,
    /// Éteinte, la capsule ne s'ouvre plus d'aucune façon.
    pub capsule_on: bool,
    /// Baisse la musique quand quelqu'un parle sur Discord, à ce volume en %.
    pub duck: bool,
    pub duck_to: u8,
    pub eq: crate::eq::Setting,
    pub pad: crate::pad::Setting,
    pub back: crate::ui::backs::Setting,
    /// Montre le niveau en haut de la fenêtre.
    pub level_badge: bool,
    /// Et la série de jours, à côté.
    pub flame_badge: bool,
    /// Le logo se dessine quand la fenêtre s'ouvre.
    pub opening: bool,
    /// Lance la playlist d'un jeu quand il s'ouvre.
    pub play_games: bool,
    pub games: Vec<crate::games::Game>,
    /// Derniers programmes vus en plein écran, à proposer.
    pub seen_games: Vec<crate::games::Game>,
    /// Dernières playlists où un titre a été ajouté, la plus récente d'abord.
    pub recent_lists: Vec<String>,
    /// Écran de veille : minutes sans geste (0 : jamais) et écrans : 0 pour tous, 1 pour le principal, 2 pour le deuxième.
    pub veille: u8,
    pub veille_on: u8,
    /// Démarre avec Windows, en capsule. `None` : pas encore inscrit.
    pub startup: Option<bool>,
    /// Relancer la musique toute seule quand on ouvre Waves.
    pub auto_play: bool,
    /// Enfonce la capsule dans le bord quand une app est en plein écran.
    pub tuck: bool,
    /// Cherche les nouvelles versions.
    pub updates: bool,
    /// Paroles en plein écran, dans la version qui les a.
    pub lyrics: bool,
    /// Traduction sous chaque ligne, et dans quelle langue.
    pub translate: bool,
    pub translate_to: String,
    /// Les vagues suivent le son. Contraire aux règles de Spotify : coupé au départ.
    pub beat: bool,
    /// Un vinyle qui tourne à côté de la pochette, en plein écran.
    pub vinyl: bool,
    /// Lequel, parmi ceux qui sont gagnés.
    pub press: crate::ui::vinyls::Press,
    /// Le dessin de la barre d'avancement.
    pub progress: crate::ui::bars::Style,
    /// Compte les écoutes pour le bilan.
    pub stats: bool,
    /// Annonce les succès ; compte l'écoute pour les rangs.
    pub feats: bool,
    pub feats_listen: bool,
    /// Montre le titre en cours sur Discord.
    pub discord: bool,
    /// Avec le niveau et le prestige.
    pub discord_level: bool,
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
            library_hidden: false,
            bar: Bar::default(),
            layout: Default::default(),
            library_width: 250.0,
            video_precision: Precision::Normale,
            video_auto_create: false,
            zoom: 1.0,
            playlist_order: vec![],
            close_hides: false,
            island_at: None,
            capsule: Capsule::default(),
            mini_auto: true,
            capsule_on: true,
            duck: true,
            duck_to: 35,
            eq: Default::default(),
            pad: Default::default(),
            back: Default::default(),
            level_badge: true,
            flame_badge: true,
            opening: true,
            play_games: true,
            games: vec![],
            seen_games: vec![],
            recent_lists: vec![],
            veille: 5,
            veille_on: 0,
            startup: None,
            auto_play: false,
            tuck: true,
            updates: true,
            lyrics: false,
            translate: false,
            translate_to: "fr".into(),
            beat: false,
            vinyl: true,
            press: Default::default(),
            progress: Default::default(),
            stats: true,
            feats: true,
            feats_listen: true,
            discord: false,
            discord_level: true,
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
        let mut c: Self = serde_json::from_str(&text).unwrap_or_else(|_| {
            // Fichier abîmé : on le garde de côté au lieu de l'écraser.
            let _ = std::fs::rename(&path, path.with_extension("abime.json"));
            Self::default()
        });
        c.layout.sanitize();
        c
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
