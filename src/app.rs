//! État de l'app, messages venant des tâches de fond et actions de l'utilisateur.
use crate::api::{Api, ApiError, Remote, Res, SearchResult};
use crate::auth::{self, Tokens};
use crate::config::{Config, Player};
use crate::player_app;
use crate::images::Images;
use crate::model::*;
pub use crate::now::{Heard, Now};
use crate::soloist::{self, Build, Soloist};
use crate::suggest::{self, Suggestions};
use crate::theme::{self, Theme};
use crate::discord::Discord;
use crate::ui::{guide::Guide, island::Island, passage::Morph, scene::Scene};
use crate::ui::{self, Cx, fx, icon, tracks::ListState};
use crate::tray::{Click, Tray};
use crate::video;
use eframe::egui::{self, Color32, Key, Modifiers, Rect, Stroke, pos2, vec2};
use reqwest::Method;
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum View {
    Home,
    Search,
    Liked,
    Albums,
    Playlist(String),
    Album(String),
    Artist(String),
    Queue,
    Video,
    Recap,
    /// Tous les artistes du bilan, par temps d'écoute.
    RecapArtists,
    /// Tous les titres du bilan, par écoutes.
    RecapSongs,
    /// Ceux qu'on écoutait beaucoup, et plus maintenant.
    RecapLost,
    Themes,
    Settings,
}
pub enum Action {
    Go(View),
    Back,
    Forward,
    Reload,
    PlayContext { uri: String, start: Option<Track> },
    PlayTracks(Vec<Track>),
    Toggle,
    Next,
    Previous,
    Seek(u64),
    Volume(u8, bool),
    Shuffle,
    Repeat,
    Queue(Track),
    Like(Track, bool),
    AddTo { playlist: String, name: String, uris: Vec<String> },
    RemoveFrom { playlist: String, track: Track },
    /// Change un titre de place dans une playlist ; `to` est sa place d'arrivée.
    MoveTrack { playlist: String, from: usize, to: usize },
    Mute,
    /// Montre ou cache la colonne des playlists.
    Library,
    /// `before` l'emporte ; `after` sert quand il n'y a rien dessous.
    MovePlaylist { id: String, after: Option<String>, before: Option<String> },
    ResetOrder,
    NewPlaylist(Vec<String>),
    Output(String),
    /// Ouvre ou ferme la fenêtre qui compare les lecteurs.
    Choice(bool),
    Player(Player),
    OpenApp,
    /// Prépare la création du Client ID : copie l'adresse, ouvre la page et attend.
    Setup,
    Devices,
    Open(String),
    Copy(String),
    Toast(String),
    Problem(String),
    Login,
    CancelLogin,
    Logout,
    Demo,
    /// Ouvre l'assistant Soloist (vrai : mise à jour) ou le ferme.
    Guide(Option<bool>),
    GuidePage,
    /// Réponse à « c'est ta clé ? ».
    GuideKey(bool),
    ShowSpotify,
    SoloistInstall(PathBuf),
    SoloistPick,
    SoloistKey(String),
    SoloistRestart,
    Suggest,
    VideoStart,
    VideoStop,
    VideoPick,
    VideoSave,
    InstallYtdlp,
    SaveConfig,
    SetTheme(Theme),
    Mini,
    MiniClose,
    ShowWindow,
    /// Ouvre ou ferme la lecture en plein écran.
    Full(bool),
    /// Montre ou cache le titre en cours sur Discord.
    Discord(bool),
    /// Ouvre la page où créer l'app Discord, et attend son numéro.
    DiscordPage,
    /// Oublie le numéro, pour en donner un autre.
    DiscordForget,
    /// Cherche une nouvelle version, ou installe celle qui est trouvée.
    UpdateCheck,
    UpdateGet,
    /// Démarre, ou non, avec Windows.
    Startup(bool),
    /// Ouvre les Paramètres à cette page.
    Settings(SetPage),
    /// Choisit un programme à la main, pour lui associer une playlist.
    GamePick,
    /// Un succès est peut-être gagné.
    Feat(&'static str),
    FeatsReset,
    /// Passe au prestige suivant.
    Prestige,
    /// Choisit un fichier comme fond animé.
    BackAdd,
    /// Montre l'écran de veille tout de suite.
    Veille,
    Quit,
}
#[derive(Default)]
pub enum Head {
    #[default]
    None,
    Playlist(Playlist),
    Album(Album),
    Artist(Artist, Vec<Album>),
}
#[derive(Default)]
pub struct Page {
    pub head: Head,
    pub tracks: Vec<Track>,
    pub list: ListState,
    pub loading: bool,
    pub error: Option<String>,
    loaded: Option<Instant>,
    generation: u64,
}
#[derive(Default)]
pub struct HomeData {
    pub recent: Vec<Track>,
    pub top: Vec<Track>,
    pub artists: Vec<Artist>,
}
#[derive(Default)]
pub struct SearchState {
    pub text: String,
    pub focus: bool,
    pub loading: bool,
    pub error: Option<String>,
    pub result: Option<SearchResult>,
    sent: String,
    changed: Option<Instant>,
}
/// Suggestions de la page Recherche, refaites toutes les heures tant que l'app est ouverte.
#[derive(Default)]
pub struct SuggestState {
    pub list: Suggestions,
    pub made: Option<Instant>,
    pub loading: bool,
    pub error: Option<String>,
    next: Option<Instant>,
    generation: u64,
    owned: Arc<suggest::Owned>,
}
pub const SUGGEST_EVERY: Duration = Duration::from_secs(3600);
pub struct VideoState {
    pub input: String,
    pub running: Option<Arc<AtomicBool>>,
    pub info: Option<(String, String, f64)>,
    pub progress: f32,
    pub step: String,
    pub rows: Vec<video::Row>,
    pub error: Option<String>,
    pub finished: bool,
    pub name: String,
    /// Vide : nouvelle playlist. Sinon, playlist existante.
    pub target: String,
    pub saving: bool,
    pub saved: Option<(String, String)>,
    pub source: String,
    generation: u64,
}
#[derive(PartialEq, Clone)]
pub enum SoloState {
    Missing,
    NeedsKey,
    Starting,
    /// Lancé, mais pas encore associé depuis l'app Spotify.
    Pairing,
    Ready,
    Failed(String),
}
/// L'app Spotify, quand c'est elle qui joue sur ce PC.
#[derive(PartialEq, Clone)]
pub enum AppState {
    Closed,
    Installing,
    /// Tout juste installée : l'utilisateur doit s'y connecter.
    Login,
    Opening,
    Ready,
    Failed(String),
}
/// Où en était la musique avant un remplacement de Soloist.
struct Resume {
    body: Value,
    uri: String,
    ms: u64,
    since: Instant,
}
impl Resume {
    fn new(now: &Now) -> Option<Self> {
        let t = now.track.as_ref()?;
        let ms = now.position();
        // Une playlist ou un album reprend au bon titre ; ailleurs, on redonne la suite connue.
        let body = match now.context.as_deref().filter(|c| c.starts_with("spotify:playlist:") || c.starts_with("spotify:album:")) {
            Some(c) => json!({"context_uri": c, "offset": {"uri": t.uri}, "position_ms": ms}),
            None => json!({"uris": std::iter::once(t).chain(&now.queue).map(|t| t.uri.as_str()).collect::<Vec<_>>(), "position_ms": ms}),
        };
        Some(Self { body, uri: t.uri.clone(), ms, since: Instant::now() })
    }
}
/// Endroit où une reprise doit repartir, surveillé tant que le lecteur ne l'a pas atteint.
struct Aim {
    uri: String,
    name: String,
    ms: u64,
    until: Instant,
    again: Instant,
    tries: u8,
}
#[derive(PartialEq, Debug)]
enum Aimed {
    /// Au bon endroit, ou plus rien à surveiller.
    Done,
    /// Un autre titre : cela ne dit rien.
    Other,
    /// Pas encore : cette position ne compte pas.
    Wait,
    /// Reparti du début : il faut l'envoyer au bon endroit.
    Seek(u64),
}
impl Aim {
    fn new(uri: String, name: String, ms: u64) -> Self {
        let now = Instant::now();
        Self { uri, name, ms, until: now + Duration::from_secs(20), again: now, tries: 3 }
    }
    fn check(&mut self, track: &Track, ms: f64, playing: bool, now: Instant) -> Aimed {
        // Spotify remplace parfois un titre par sa copie d'un autre album : même nom, autre adresse.
        if track.uri != self.uri && track.name != self.name {
            return if now > self.until { Aimed::Done } else { Aimed::Other };
        }
        if now > self.until || ms + 3000.0 >= self.ms as f64 {
            return Aimed::Done;
        }
        if !playing || now < self.again {
            return Aimed::Wait;
        }
        if self.tries == 0 {
            return Aimed::Done;
        }
        self.tries -= 1;
        self.again = now + Duration::from_millis(1500);
        Aimed::Seek(self.ms)
    }
}
/// La musique en cours, gardée pour la prochaine ouverture.
#[derive(serde::Serialize, serde::Deserialize)]
struct Kept {
    track: Track,
    ms: u64,
    context: Option<String>,
    queue: Vec<Track>,
    previous: Vec<Track>,
}
impl Kept {
    fn path() -> PathBuf {
        crate::config::data_dir().join("reprise.json")
    }
    fn new(n: &Now) -> Option<Self> {
        let track = n.track.clone().filter(|t| t.uri.starts_with("spotify:track:") && !t.name.is_empty())?;
        let some = |l: &[Track], n: usize| l.iter().take(n).cloned().collect();
        Some(Self { track, ms: n.position(), context: n.context.clone(), queue: some(&n.queue, 50), previous: some(&n.previous, 10) })
    }
    fn load() -> Option<Self> {
        serde_json::from_str(&std::fs::read_to_string(Self::path()).ok()?).ok()
    }
    fn put_back(self, n: &mut Now) {
        // Arrêté sur les toutes dernières secondes : autant le reprendre du début.
        let ms = if self.ms + 5000 > self.track.duration_ms { 0 } else { self.ms };
        (n.track, n.queue, n.previous, n.context, n.playing) = (Some(self.track), self.queue, self.previous, self.context, false);
        n.anchor(ms as f64);
    }
}
/// Ce qu'on attend de l'app Spotify une fois prête.
enum Want {
    Nothing,
    Play(Value),
    /// Reprend là où la musique est ; sur ce PC si aucun appareil n'est actif.
    Resume,
    Transfer(bool),
}
pub enum Session {
    Out,
    Waiting(Arc<AtomicBool>),
    In,
}
pub struct ThemeEditor {
    pub all: Vec<Theme>,
    pub tab: usize,
    pub draft: Theme,
    pub unsaved: Option<(Theme, Instant)>,
    /// Couleur en cours de réglage.
    pub slot: usize,
    /// Demande d'annuler (faux) ou de refaire (vrai).
    pub wish: Option<bool>,
    undo: Vec<Theme>,
    redo: Vec<Theme>,
    /// Thème dont parle l'historique : en choisir un autre l'efface.
    pub undo_for: String,
    touched: Option<Instant>,
}
impl ThemeEditor {
    pub fn new(all: Vec<Theme>, draft: Theme) -> Self {
        Self { all, tab: 0, draft, unsaved: None, slot: 0, wish: None, undo: vec![], redo: vec![], undo_for: String::new(), touched: None }
    }
    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }
    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }
    pub fn settle(&mut self) {
        if self.undo_for != self.draft.name {
            (self.undo, self.redo) = (vec![], vec![]);
            self.undo_for = self.draft.name.clone();
        }
    }
    /// Retient l'état d'avant une retouche. Tout un glissé de souris ne compte que pour une.
    pub fn remember(&mut self, before: Theme) {
        if self.undo.is_empty() || self.touched.is_none_or(|t| t.elapsed() > Duration::from_millis(500)) {
            self.undo.push(before);
            if self.undo.len() > 60 {
                self.undo.remove(0);
            }
        }
        self.redo.clear();
        self.touched = Some(Instant::now());
    }
    /// Un pas en arrière ou en avant. Le nom reste celui du thème en cours.
    pub fn travel(&mut self, again: bool) -> Option<Theme> {
        let (from, to) = if again { (&mut self.redo, &mut self.undo) } else { (&mut self.undo, &mut self.redo) };
        let t = from.pop()?;
        to.push(self.draft.clone());
        self.touched = None;
        Some(Theme { name: self.draft.name.clone(), ..t })
    }
}
/// Pages des Paramètres.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum SetPage {
    Theme,
    Progress,
    Library,
    Layout,
    TopBar,
    Window,
    CapShow,
    CapLook,
    CapSize,
    CapDo,
    Vinyl,
    Lyrics,
    Sea,
    Veille,
    Sound,
    Eq,
    Resume,
    Duck,
    Games,
    Pad,
    Discord,
    Video,
    Feats,
    Account,
    Keys,
    Log,
    About,
}
struct Toast {
    text: String,
    bad: bool,
    since: Instant,
}
pub struct NewPlaylist {
    pub name: String,
    pub uris: Vec<String>,
}

/// Playlist, puis place et titre au départ et à l'arrivée.
type Moved = (String, (usize, String), (usize, String));
enum Msg {
    /// Un titre a changé de place chez Spotify, dans cette playlist.
    Moved(String),
    #[cfg(feature = "capture")]
    Touche(egui::Event),
    Login(u64, Result<Tokens, String>),
    Installed(&'static str, Result<(), String>),
    Me(Res<Named>),
    Playlists(Res<Vec<Playlist>>),
    Recent(Res<Vec<Track>>),
    Top(Res<Vec<Track>>),
    /// Préférés d'une période de Spotify, pour le bilan.
    Tops(usize, Res<(Vec<Track>, Vec<Artist>)>),
    TopArtists(Res<Vec<Artist>>),
    Albums(Res<Vec<Album>>),
    Head(View, u64, Head),
    Tracks(View, u64, Vec<Track>, bool),
    PageError(View, u64, ApiError),
    Search(String, Res<SearchResult>),
    Suggest(u64, Res<Suggestions>),
    Solo(u64, soloist::Event),
    SoloBuild(Option<Build>),
    Picked(PathBuf),
    /// Le fichier est bon : reste à le mettre en place. Faux dans l'erreur : ne pas la montrer.
    SoloStaged(Result<(), (String, bool)>),
    SoloInstalled(Result<PathBuf, String>),
    SoloKey(Result<(), String>),
    Remote(Res<Option<Remote>>),
    Devices(Res<Vec<Device>>),
    Queue(Option<String>, Vec<Track>),
    /// Un saut a été transmis à Spotify.
    Skipped,
    /// Commande restée sans effet : plus aucun appareil n'est actif.
    NoPlace(&'static str),
    /// La lecture n'a pas pu partir ; où elle devait commencer.
    Unplayed(ApiError, u64),
    /// L'app Spotify est prête (son identifiant), ou pourquoi elle ne l'est pas.
    App(Result<String, String>),
    Usage(player_app::Report),
    Saved(String, bool),
    FullTrack(Track),
    Video(u64, video::Event),
    VideoSaved(Result<(String, String, usize), ApiError>),
    Created(Playlist),
    AddFailed(String),
    Added(String, u32),
    Changed(String),
    Toast(String),
    Problem(String),
    /// Une combinaison de la manette.
    Pad(crate::pad::Do),
    /// Un fond vient d'être copié : son nom.
    Back(Result<String, String>),
    LoggedOut,
    Media(souvlaki::MediaControlEvent),
    Tray(Click),
    Snapshot(Arc<egui::ColorImage>),
    Relaunched,
    /// Une version plus récente arrive : elle attend que celle-ci se ferme.
    Leave,
    Update(crate::update::State),
    /// Résultat d'une recherche de mise à jour.
    Found(Result<Option<String>, String>),
    /// Une version vient d'être publiée depuis ce PC.
    News,
    #[cfg(feature = "capture")]
    Essai(Action),
    /// État de Soloist, mise à jour ou non, jours restants.
    #[cfg(feature = "capture")]
    Etat(SoloState, bool, u64),
    #[cfg(feature = "capture")]
    Copie,
    #[cfg(feature = "capture")]
    Sortir,
    #[cfg(feature = "capture")]
    EtatApp(AppState),
    #[cfg(feature = "capture")]
    Rangs,
    #[cfg(feature = "capture")]
    Ouverture,
    #[cfg(feature = "capture")]
    Galerie,
    #[cfg(feature = "capture")]
    Fonds(u32),
    #[cfg(feature = "capture")]
    Lien(String),
    #[cfg(feature = "capture")]
    Dit(Track),
}

#[derive(Clone)]
struct Mail {
    tx: mpsc::Sender<Msg>,
    ctx: egui::Context,
}
impl Mail {
    fn send(&self, m: Msg) {
        let _ = self.tx.send(m);
        self.ctx.request_repaint();
    }
    fn fail(&self, e: ApiError) {
        self.send(if e == ApiError::LoggedOut { Msg::LoggedOut } else { Msg::Problem(e.to_string()) });
    }
}

pub struct App {
    pub cfg: Config,
    pub th: Theme,
    theme_from: Theme,
    theme_to: Theme,
    theme_since: Option<Instant>,
    pub editor: ThemeEditor,
    pub demo: bool,
    pub session: Session,
    pub login_error: Option<String>,
    login_gen: u64,
    /// On attend que l'utilisateur copie son Client ID (compteur du presse-papiers).
    pub setup: Option<u32>,
    /// Le lien avec Discord, s'il est voulu.
    pub discord: Option<Discord>,
    pub update: crate::update::State,
    /// Demandée par un clic : un échec se dit alors tout haut.
    update_asked: bool,
    /// Une recherche est en route, et la date de la dernière.
    update_busy: bool,
    update_seen: Instant,
    /// Dernière version annoncée : on ne la répète pas.
    update_told: String,
    was_focused: bool,
    next_update: Instant,
    /// Attend une copie du numéro de l'app Discord.
    pub discord_wait: Option<u32>,
    pub installing_ytdlp: bool,
    /// Lien à analyser dès que yt-dlp sera là.
    then_video: bool,
    pub images: Images,
    pub now: Now,
    pub me: Named,
    pub playlists: Vec<Playlist>,
    pub playlists_loading: bool,
    pub library_filter: String,
    pub albums: Vec<Album>,
    pub home: HomeData,
    pub pages: HashMap<View, Page>,
    pub view: View,
    view_since: Instant,
    pub back: Vec<View>,
    pub forward: Vec<View>,
    pub search: SearchState,
    pub suggest: SuggestState,
    pub video: VideoState,
    pub ytdlp: Option<PathBuf>,
    pub devices: Vec<Device>,
    pub solo_state: SoloState,
    pub solo_key: String,
    pub solo_build: Option<Build>,
    pub guide: Option<Guide>,
    /// Musique à reprendre quand Soloist aura été remplacé.
    resume: Option<Resume>,
    /// Numéro du dernier départ demandé : les essais d'un départ plus ancien s'arrêtent.
    launches: Arc<AtomicU64>,
    /// Déplacements dans les playlists, envoyés un par un et dans l'ordre : chacun compte sur le précédent.
    moves: mpsc::Sender<Moved>,
    /// Bas de la page à l'écran, pour y poser les messages.
    floor: f32,
    /// Volume d'avant la coupure du son.
    loud: u8,
    aim: Option<Aim>,
    /// Relancer la musique à l'ouverture, une fois sûr que rien ne joue ailleurs.
    auto_play: Option<Instant>,
    kept_text: String,
    /// Le titre affiché vient de la dernière fois : rien ne joue encore, « lecture » le reprendra.
    held: bool,
    /// Dessins après lesquels cacher la fenêtre, au démarrage en capsule.
    hide_first: u8,
    kept: Instant,
    duck: Option<crate::duck::Duck>,
    pub eq: Option<crate::eq::Eq>,
    pub pad: Option<crate::pad::Pad>,
    /// Dernière fois que la page Manette était à l'écran : elle écoute, les actions attendent.
    pub pad_page: Option<Instant>,
    pub pick: ui::pads::Pick,
    pub opening: ui::opening::Opening,
    pub crown: Option<ui::crown::Crown>,
    pub live: Option<crate::live::Live>,
    pub posters: ui::backs::Posters,
    /// Démarré sans réseau : on réessaiera.
    retry: Option<Instant>,
    born: Instant,
    /// Dernier rappel d'expiration, pour ne pas insister.
    reminded: Option<Instant>,
    solo: Option<Soloist>,
    solo_gen: u64,
    solo_active: bool,
    pub new_playlist: Option<NewPlaylist>,
    toasts: Vec<Toast>,
    /// Ajouts tout récents, pour ne pas doubler un titre déposé deux fois de suite.
    just_added: HashMap<(String, String), Instant>,
    pub acts: Vec<Action>,
    api: Arc<Api>,
    mail: Mail,
    rx: mpsc::Receiver<Msg>,
    tray: Option<Tray>,
    /// Fenêtre principale rangée près de l'horloge.
    hidden: bool,
    quitting: bool,
    pub mini: bool,
    mini_opened: bool,
    /// La fenêtre principale est réduite dans la barre des tâches.
    minimized: bool,
    pub morph: Option<Morph>,
    /// On attend l'image de la fenêtre avant de la transformer.
    waiting_shot: Option<Instant>,
    shot: Option<(egui::TextureHandle, Instant)>,
    shot_asked: Instant,
    /// Place de la grande fenêtre, en pixels réels.
    big: Option<Rect>,
    pub hwnd: isize,
    quick_hide: Option<bool>,
    /// La fenêtre change de taille d'un coup : Windows peut l'animer.
    grow: Option<Instant>,
    /// La grande fenêtre revient sous cape, le temps d'être redessinée.
    covered: Option<(Instant, u8)>,
    /// La souris est sur « Réduire » : il faut une image de la fenêtre.
    pub leaving_soon: bool,
    pub mini_start: Option<egui::Pos2>,
    pub island: Island,
    /// Dernier saut demandé, et s'il allait en arrière.
    skipped: Option<(Instant, bool)>,
    way_uri: String,
    pub mini_ready: bool,
    pub mini_frames: u8,
    pub volume_seen: Option<Instant>,
    pub scene: Scene,
    pub veille: ui::veille::Veille,
    pub feats: crate::feats::Feats,
    /// Succès en cours d'annonce.
    pub fete: Option<(crate::feats::Won, Instant)>,
    next_feats: Instant,
    pub set_page: SetPage,
    watch: crate::games::Watch,
    next_game: Instant,
    /// Créées à la première demande : sans elles, rien n'est envoyé.
    pub lyrics: Option<crate::lyrics::Store>,
    pub translated: Option<crate::translate::Store>,
    /// Graves, médiums et aigus de la musique, tant que `pulse` écoute.
    pub levels: Arc<crate::pulse::Levels>,
    pulse: Option<crate::pulse::Pulse>,
    pub stats: crate::stats::Stats,
    pub recap: ui::recap::RecapState,
    /// Sauts envoyés un par un : en parallèle, Spotify en perd.
    skips: mpsc::Sender<(&'static str, Option<String>)>,
    pub app_state: AppState,
    pub app_device: Option<String>,
    /// Fenêtre de choix du lecteur ; le drapeau arrête les mesures.
    choosing: Option<Arc<AtomicBool>>,
    pub usage: player_app::Report,
    /// L'app Spotify n'est pas installée.
    pub no_app: bool,
    /// Soloist suit aussi la musique d'un autre appareil, en direct.
    mirror: bool,
    /// Fois de suite où l'API Web contredit Soloist.
    disputes: u8,
    /// Titres dont les détails manquants ont déjà été demandés.
    asked_details: HashSet<String>,
    media: Option<souvlaki::MediaControls>,
    media_shown: (String, bool),
    next_poll: Instant,
    /// Après une action, on ignore un instant l'état renvoyé par Spotify, encore ancien.
    hold: Instant,
    volume_sent: Instant,
    next_tool_check: Instant,
    next_download_check: Instant,
    counter: u64,
    #[cfg(feature = "capture")]
    typed: Vec<egui::Event>,
    #[cfg(feature = "capture")]
    capture: crate::app::capture::Capture,
}

fn window_handle(cc: &eframe::CreationContext) -> isize {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    match cc.window_handle().map(|h| h.as_raw()) {
        Ok(RawWindowHandle::Win32(h)) => h.hwnd.get(),
        _ => 0,
    }
}
/// Déplace une playlist juste avant `before`, ou à défaut juste après `after`.
fn move_list(list: &mut Vec<Playlist>, id: &str, after: Option<&str>, before: Option<&str>) {
    let find = |l: &[Playlist], id: &str| l.iter().position(|p| p.id == id);
    let Some(from) = find(list, id) else { return };
    let it = list.remove(from);
    let to = before.and_then(|b| find(list, b)).or_else(|| after.and_then(|a| find(list, a)).map(|i| i + 1)).unwrap_or(from);
    list.insert(to, it);
}
/// Applique l'ordre choisi. Une playlist encore inconnue arrive en haut, comme chez Spotify.
fn sort_lists(list: &mut [Playlist], order: &[String]) {
    if !order.is_empty() {
        list.sort_by_cached_key(|p| order.iter().position(|o| *o == p.id).map_or(0, |i| i + 1));
    }
}

#[macro_export]
macro_rules! cx {
    ($s:ident) => {
        $crate::ui::Cx { th: &$s.th, images: &mut $s.images, acts: &mut $s.acts, now: &$s.now, playlists: &$s.playlists, me: &$s.me }
    };
}

/// Fait jouer Soloist. Spotify met parfois un instant à connaître un lecteur qui vient de s'ouvrir, ou qui dormait :
/// on le réveille et on réessaie. `list` : les titres, si la playlist est refusée. `first` : le titre, en dernier recours.
fn launch(a: &Api, solo: &dyn Fn(&str, Value), mut body: Value, list: Vec<String>, first: Option<String>, pause: Duration, wanted: &dyn Fn() -> bool) -> Res<()> {
    let ms = body["position_ms"].as_u64().unwrap_or(0);
    let mut refused = 0;
    for attempt in 0..6 {
        if !wanted() {
            return Ok(());
        }
        if let Some(d) = a.devices()?.iter().find(|d| d.name == soloist::DEVICE_NAME) {
            match a.play(&d.id, Some(body.clone())) {
                Err(ApiError::NoDevice | ApiError::Other(502, _)) => refused += 1,
                r => return r,
            }
            if refused == 4 && !body["context_uri"].is_null() && !list.is_empty() {
                body = json!({"uris": list, "position_ms": ms});
            }
        }
        if attempt % 2 == 0 {
            solo("activate", Value::Null);
        }
        std::thread::sleep(pause);
    }
    if !wanted() {
        return Ok(());
    }
    solo("play", json!({"uri": first.ok_or(ApiError::NoDevice)?}));
    if ms > 3000 {
        std::thread::sleep(pause * 2);
        if wanted() {
            solo("seek", json!({"position_ms": ms}));
        }
    }
    Ok(())
}

impl App {
    pub fn new(cc: &eframe::CreationContext, demo: bool) -> Self {
        let ctx = &cc.egui_ctx;
        let cfg = Config::load();
        let all = theme::load_all();
        let th = all.iter().find(|t| t.name == cfg.theme).unwrap_or(&all[0]).clone();
        ctx.set_fonts(theme::fonts(&th.font));
        ctx.set_zoom_factor(cfg.zoom.clamp(0.7, 1.6));
        th.apply(ctx);
        let (tx, rx) = mpsc::channel();
        let mail = Mail { tx, ctx: ctx.clone() };
        let api = Arc::new(Api::new());
        let (skips, orders) = mpsc::channel::<(&'static str, Option<String>)>();
        let (a, m) = (api.clone(), mail.clone());
        std::thread::spawn(move || for (command, device) in orders {
            let query: Vec<_> = device.iter().map(|d| ("device_id", d.as_str())).collect();
            match a.player(Method::POST, command, &query) {
                Ok(()) => m.send(Msg::Skipped),
                Err(ApiError::NoDevice) if device.is_none() => m.send(Msg::NoPlace(command)),
                Err(e) => m.fail(e),
            }
        });
        let (moves, todo) = mpsc::channel::<Moved>();
        let (a, m) = (api.clone(), mail.clone());
        std::thread::spawn(move || for (id, from, to) in todo {
            match a.move_item(&id, (from.0, &from.1), (to.0, &to.1)) {
                Ok(true) => m.send(Msg::Moved(id)),
                r => {
                    match r {
                        Err(e) => m.fail(e),
                        _ => m.send(Msg::Problem("Cette playlist a changé ailleurs entre-temps. Waves l'a rechargée, réessaie.".into())),
                    }
                    m.send(Msg::Changed(id));
                }
            }
        });
        let mut app = Self {
            skips,
            app_state: AppState::Closed,
            app_device: None,
            choosing: None,
            usage: Default::default(),
            no_app: false,
            mirror: false,
            disputes: 0,
            now: Now::new(cfg.volume),
            ytdlp: video::find_ytdlp(cfg.ytdlp_path.as_ref()),
            solo_build: None,
            guide: None,
            reminded: None,
            resume: None,
            launches: Default::default(),
            moves,
            loud: 50,
            floor: 0.0,
            aim: None,
            auto_play: None,
            kept_text: String::new(),
            held: false,
            hide_first: 0,
            kept: Instant::now(),
            duck: None,
            eq: None,
            pad: None,
            pad_page: None,
            pick: Default::default(),
            opening: Default::default(),
            crown: None,
            live: None,
            posters: Default::default(),
            retry: None,
            born: Instant::now(),
            cfg,
            theme_from: th.clone(),
            theme_to: th.clone(),
            theme_since: None,
            editor: ThemeEditor::new(all, th.clone()),
            th,
            demo,
            session: Session::Out,
            login_error: None,
            login_gen: 0,
            setup: None,
            discord: None,
            update: crate::update::State::Unknown,
            update_asked: false,
            update_busy: false,
            update_seen: Instant::now(),
            update_told: String::new(),
            was_focused: true,
            next_update: Instant::now() + Duration::from_secs(8),
            discord_wait: None,
            installing_ytdlp: false,
            then_video: false,
            images: Images::new(ctx),
            me: Named::default(),
            playlists: vec![],
            playlists_loading: false,
            library_filter: String::new(),
            albums: vec![],
            home: HomeData::default(),
            pages: HashMap::new(),
            view: View::Home,
            view_since: Instant::now(),
            back: vec![],
            forward: vec![],
            search: SearchState::default(),
            suggest: SuggestState::default(),
            video: VideoState { input: String::new(), running: None, info: None, progress: 0.0, step: String::new(), rows: vec![], error: None, finished: false, name: String::new(), target: String::new(), saving: false, saved: None, source: String::new(), generation: 0 },
            devices: vec![],
            solo_state: SoloState::Missing,
            solo_key: String::new(),
            solo: None,
            solo_gen: 0,
            solo_active: false,
            new_playlist: None,
            toasts: vec![],
            just_added: HashMap::new(),
            acts: vec![],
            api,
            mail,
            rx,
            tray: None,
            hidden: false,
            quitting: false,
            mini: false,
            mini_opened: false,
            minimized: false,
            morph: None,
            waiting_shot: None,
            shot: None,
            shot_asked: Instant::now(),
            big: None,
            hwnd: window_handle(cc),
            quick_hide: None,
            grow: None,
            covered: None,
            leaving_soon: false,
            mini_start: None,
            island: Island::default(),
            skipped: None,
            way_uri: String::new(),
            mini_ready: false,
            mini_frames: 0,
            volume_seen: None,
            scene: Scene::new(),
            veille: Default::default(),
            feats: crate::feats::Feats::load(),
            fete: None,
            next_feats: Instant::now() + Duration::from_secs(3),
            set_page: SetPage::Theme,
            watch: Default::default(),
            next_game: Instant::now(),
            lyrics: None,
            translated: None,
            levels: Default::default(),
            pulse: None,
            stats: crate::stats::Stats::load(),
            recap: Default::default(),
            asked_details: HashSet::new(),
            media: None,
            media_shown: Default::default(),
            next_poll: Instant::now(),
            hold: Instant::now(),
            volume_sent: Instant::now(),
            next_tool_check: Instant::now(),
            next_download_check: Instant::now(),
            counter: 0,
            #[cfg(feature = "capture")]
            typed: vec![],
            #[cfg(feature = "capture")]
            capture: Default::default(),
        };
        app.feats.adopt(&app.stats.days(crate::feats::DAILY));
        app.th = app.dress(app.th.clone());
        app.theme_from = app.th.clone();
        app.theme_to = app.th.clone();
        app.th.apply(ctx);
        let mail = app.mail.clone();
        app.tray = Tray::new(move |c| mail.send(Msg::Tray(c)));
        #[cfg(feature = "capture")]
        if let Some(path) = std::env::var_os("WAVES_CMD") {
            // Essais : un mot écrit dans ce fichier agit comme l'icône près de l'horloge.
            let mail = app.mail.clone();
            std::thread::spawn(move || loop {
                std::thread::sleep(Duration::from_millis(100));
                let Ok(word) = std::fs::read_to_string(&path) else { continue };
                let _ = std::fs::remove_file(&path);
                match word.trim() {
                    "plein" => mail.send(Msg::Essai(Action::Full(true))),
                    "normal" => mail.send(Msg::Essai(Action::Full(false))),
                    "choix" => mail.send(Msg::Essai(Action::Choice(true))),
                    "config" => mail.send(Msg::Essai(Action::Setup)),
                    "sortir" => mail.send(Msg::Sortir),
                    "app-installe" => mail.send(Msg::EtatApp(AppState::Installing)),
                    "app-connexion" => mail.send(Msg::EtatApp(AppState::Login)),
                    "guide" => mail.send(Msg::Etat(SoloState::Missing, false, 0)),
                    "guide-cle" => mail.send(Msg::Etat(SoloState::NeedsKey, false, 78)),
                    "guide-associer" => mail.send(Msg::Etat(SoloState::Pairing, false, 78)),
                    "guide-pret" => mail.send(Msg::Etat(SoloState::Ready, false, 90)),
                    "cle" => mail.send(Msg::Copie),
                    "oui" => mail.send(Msg::Essai(Action::GuideKey(false))),
                    "maj-90" => mail.send(Msg::Etat(SoloState::Ready, true, 90)),
                    "rappel" => mail.send(Msg::Etat(SoloState::Ready, false, 5)),
                    "guide-maj" => mail.send(Msg::Etat(SoloState::Ready, true, 6)),
                    "parametres" => mail.send(Msg::Essai(Action::Go(View::Settings))),
                    "veille" => mail.send(Msg::Essai(Action::Veille)),
                    w if w.starts_with("gagne ") => mail.send(Msg::Essai(Action::Feat(crate::feats::ALL[w[6..].parse().unwrap_or(0)].id))),
                    "rangs" => mail.send(Msg::Rangs),
                    w if w.starts_with("lien ") => mail.send(Msg::Lien(w[5..].into())),
                    w if w.starts_with("page ") => mail.send(Msg::Essai(Action::Settings(ui::settings::ZONES[w[5..].parse().unwrap_or(0) % ui::settings::ZONES.len()].page))),
                    "ouverture" => mail.send(Msg::Ouverture),
                    "prestige" => mail.send(Msg::Essai(Action::Prestige)),
                    w if w.starts_with("fonds ") => mail.send(Msg::Fonds(w[6..].parse().unwrap_or(0))),
                    "galerie" => mail.send(Msg::Galerie),
                    "accueil" => mail.send(Msg::Essai(Action::Go(View::Home))),
                    "bilan" => mail.send(Msg::Essai(Action::Go(View::Recap))),
                    "themes" => mail.send(Msg::Essai(Action::Go(View::Themes))),
                    "liste" => mail.send(Msg::Essai(Action::Go(View::Playlist("demo0".into())))),
                    w if w.starts_with("touche ") => {
                        let mut m = Modifiers::NONE;
                        let mut key = None;
                        for p in w[7..].split('+') {
                            match p { "ctrl" => (m.ctrl, m.command) = (true, true), "alt" => m.alt = true, "maj" => m.shift = true, k => key = Key::from_name(k) }
                        }
                        for pressed in [true, false] {
                            mail.send(Msg::Touche(egui::Event::Key { key: key.expect("touche"), physical_key: None, pressed, repeat: false, modifiers: m }));
                        }
                    }
                    "discord" => mail.send(Msg::Essai(Action::DiscordPage)),
                    "chercher" => mail.send(Msg::Essai(Action::UpdateCheck)),
                    "mettre-a-jour" => mail.send(Msg::Essai(Action::UpdateGet)),
                    w if w.starts_with("va ") => mail.send(Msg::Essai(Action::Seek(w[3..].parse().unwrap_or(0)))),
                    "fin-guide" => mail.send(Msg::Essai(Action::Guide(None))),
                    "suivant" => mail.send(Msg::Tray(Click::Next)),
                    "precedent" => mail.send(Msg::Tray(Click::Previous)),
                    "mini" => mail.send(Msg::Tray(Click::Mini)),
                    "ouvrir" => mail.send(Msg::Tray(Click::Open)),
                    "lecture" => mail.send(Msg::Tray(Click::Toggle)),
                    "quitter" => mail.send(Msg::Tray(Click::Quit)),
                    _ => {}
                }
            });
        }
        if !demo || cfg!(feature = "capture") {
            let mail = app.mail.clone();
            crate::on_relaunch(crate::update::NEWS_EVENT, move || mail.send(Msg::News));
        }
        if !demo {
            let mail = app.mail.clone();
            crate::on_relaunch(crate::SHOW_EVENT, move || mail.send(Msg::Relaunched));
            let mail = app.mail.clone();
            crate::on_relaunch(crate::install::LEAVE_EVENT, move || mail.send(Msg::Leave));
            app.greet();
        }
        if demo {
            app.enter_demo();
        } else {
            app.setup_media();
            crate::eq::mend();
            app.resume();
        }
        if matches!(app.session, Session::In) && (!demo || std::env::var_os("WAVES_REPRISE").is_some()) {
            if let Some(k) = Kept::load() {
                k.put_back(&mut app.now);
                app.held = true;
                // Au démarrage de Windows, la musique ne part jamais toute seule.
                app.auto_play = (app.cfg.auto_play && !std::env::args().any(|a| a == "--capsule")).then(Instant::now);
            }
        }
        app.opening.wanted = app.cfg.opening && !std::env::args().any(|a| a == "--capsule") && std::env::var_os("WAVES_CAPTURE").is_none();
        if std::env::args().any(|a| a == "--capsule") {
            // Sans compte ou sans icône près de l'horloge, la capsule ne servirait à rien.
            app.hidden = matches!(app.session, Session::In) && app.tray.is_some();
            if !app.hidden {
                app.acts.push(Action::ShowWindow);
            } else if app.cfg.capsule_on {
                app.acts.push(Action::Mini);
            }
            if app.hidden {
                // La fenêtre se montre d'elle-même après son premier dessin : sous cape, on ne la voit pas,
                // puis elle est vraiment cachée. `show_window` ôtera la cape.
                ui::mini::cloak(app.hwnd, true);
                app.hide_first = 3;
            }
        }
        app
    }
    /// Reprend la connexion gardée par Windows, s'il y en a une.
    fn resume(&mut self) {
        if let Some(refresh) = auth::load_refresh().filter(|_| !self.cfg.client_id.is_empty()) {
            // Expiré d'office : le premier appel demandera un jeton neuf.
            self.api.set_session(&self.cfg.client_id, Some(Tokens { access: String::new(), refresh, expires: Instant::now() }));
            self.enter();
        }
    }

    fn setup_media(&mut self) {
        let hwnd = (self.hwnd != 0).then_some(self.hwnd as *mut std::ffi::c_void);
        if let Ok(mut m) = souvlaki::MediaControls::new(souvlaki::PlatformConfig { display_name: "Waves", dbus_name: "waves", hwnd }) {
            let mail = self.mail.clone();
            if m.attach(move |e| mail.send(Msg::Media(e))).is_ok() {
                self.media = Some(m);
            }
        }
    }

    fn task(&self, f: impl FnOnce(&Api, &Mail) + Send + 'static) {
        let (api, mail) = (self.api.clone(), self.mail.clone());
        std::thread::spawn(move || f(&api, &mail));
    }
    fn ask<T: Send + 'static>(&self, f: impl FnOnce(&Api) -> Res<T> + Send + 'static, wrap: impl FnOnce(Res<T>) -> Msg + Send + 'static) {
        if !self.demo {
            self.task(move |a, m| m.send(wrap(f(a))));
        }
    }
    /// Pour une commande : rien si ça marche, un message sinon.
    fn order(&self, f: impl FnOnce(&Api) -> Res<()> + Send + 'static) {
        if !self.demo {
            self.task(move |a, m| if let Err(e) = f(a) { m.fail(e) });
        }
    }

    fn enter(&mut self) {
        self.session = Session::In;
        self.login_error = None;
        self.ask(|a| a.me(), Msg::Me);
        self.load_playlists();
        self.load_home();
        if self.cfg.player.is_none() && self.cfg.soloist_key_set {
            // Installé avant que le choix existe.
            self.cfg.player = Some(Player::Soloist);
        }
        match self.cfg.player {
            // Inutile de l'ouvrir si la musique sort d'un autre appareil.
            Some(Player::App) => if self.on_this_pc() {
                self.with_app(Want::Nothing);
            },
            Some(Player::Soloist) => self.start_soloist(),
            None => {
                self.start_soloist();
                self.open_choice();
            }
        }
        self.next_poll = Instant::now();
    }
    fn load_home(&self) {
        self.ask(|a| a.recent(), Msg::Recent);
        self.ask(|a| a.top_tracks("short_term"), Msg::Top);
        self.ask(|a| a.top_artists("short_term"), Msg::TopArtists);
    }
    fn load_playlists(&mut self) {
        self.playlists_loading = !self.demo;
        self.ask(|a| a.playlists(), Msg::Playlists);
    }
    fn enter_demo(&mut self) {
        self.demo = true;
        self.session = Session::In;
        self.me = Named { name: "Toi".into(), id: "demo".into() };
        self.playlists = crate::demo::playlists();
        self.albums = crate::demo::albums(1);
        self.stats = crate::stats::Stats::invented();
        #[cfg(feature = "capture")]
        let days = std::env::var("WAVES_FLAMME").ok().and_then(|n| n.parse().ok()).unwrap_or(12);
        #[cfg(not(feature = "capture"))]
        let days = 12;
        self.feats.pretend_flame(days);
        self.home = HomeData { recent: crate::demo::tracks(1, 24), top: crate::demo::tracks(4, 20), artists: crate::demo::artists() };
        let mut list = crate::demo::tracks(0, 12);
        let t = list.remove(2);
        self.now.anchor(t.duration_ms as f64 * 0.37);
        self.now.track = Some(t);
        self.now.playing = true;
        self.now.queue = list;
        self.now.quality = "Sans perte 24 bits".into();
        self.now.device = "Ce PC".into();
        self.now.saved = Some(true);
        self.solo_state = SoloState::Ready;
        self.solo_build = Some(Build { version: "2.1.1.6".into(), made: soloist::now().saturating_sub(12 * 86400) });
        self.suggest = SuggestState { list: Suggestions { tracks: crate::demo::tracks(6, 20), from: vec!["Lune Basse".into(), "Nord Vif".into(), "Mina Corail".into()] }, made: Some(Instant::now()), ..Default::default() };
    }

    pub fn uses_app(&self) -> bool {
        self.cfg.player == Some(Player::App)
    }
    /// L'app Spotify joue la musique de ce PC : l'ouvre si besoin, attend qu'elle apparaisse, puis agit.
    fn with_app(&mut self, want: Want) {
        // Pendant l'installation ou la première connexion, une seule attente suffit.
        if !matches!(self.app_state, AppState::Installing | AppState::Login) {
            self.open_app(want, false);
        }
    }
    /// `fresh` : l'app vient d'être installée, il faut laisser le temps de s'y connecter.
    fn open_app(&mut self, want: Want, fresh: bool) {
        if self.demo {
            return;
        }
        let known = self.app_device.clone();
        if known.is_none() {
            if !fresh {
                self.app_state = AppState::Opening;
            }
            if !matches!(want, Want::Nothing) {
                // Rien d'utile à lire tant qu'elle s'ouvre ; `Msg::App` lève l'attente.
                self.hold = Instant::now() + Duration::from_secs(30);
            }
        }
        self.task(move |a, m| {
            if matches!(want, Want::Resume) {
                match a.player(Method::PUT, "play", &[]) {
                    Ok(()) => return,
                    // Aucun appareil actif : ce sera donc ce PC.
                    Err(ApiError::NoDevice) => {}
                    Err(e) => return m.fail(e),
                }
            }
            let act = |id: &str| match &want {
                Want::Nothing => Ok(()),
                Want::Play(body) => a.play(id, Some(body.clone())),
                Want::Resume => a.play(id, None),
                Want::Transfer(play) => a.transfer(id, *play),
            };
            let absent = |e: &ApiError| matches!(e, ApiError::NoDevice | ApiError::Other(502, _));
            if let Some(id) = known.filter(|_| !matches!(want, Want::Nothing)) {
                match act(&id) {
                    Ok(()) => return m.send(Msg::App(Ok(id))),
                    // Elle a été fermée entre-temps : on la rouvre.
                    Err(e) if absent(&e) => {}
                    Err(e) => return m.fail(e),
                }
            }
            if let Err(e) = player_app::open(!fresh) {
                return m.send(Msg::App(Err(e)));
            }
            let pc = player_app::pc_name();
            for turn in 0..if fresh { 90 } else { 18 } {
                match a.devices() {
                    Ok(list) => if let Some(d) = player_app::pick(&list, &pc) {
                        match act(&d.id) {
                            Ok(()) => return m.send(Msg::App(Ok(d.id.clone()))),
                            Err(e) if absent(&e) => {}
                            Err(e) => {
                                m.send(Msg::App(Ok(d.id.clone())));
                                return m.fail(e);
                            }
                        }
                    },
                    Err(ApiError::Net) => {}
                    Err(e) => {
                        m.send(Msg::App(Err(e.to_string())));
                        return if e == ApiError::LoggedOut { m.fail(e) };
                    }
                }
                // La première connexion peut prendre quelques minutes : on interroge alors moins souvent.
                std::thread::sleep(Duration::from_millis(if turn < 18 { 1300 } else { 4000 }));
            }
            m.send(Msg::App(Err("L'app Spotify est ouverte, mais Spotify ne la voit pas. Vérifie qu'elle est connectée au même compte que Waves.".into())));
        });
    }
    fn on_app(&mut self, r: Result<String, String>) {
        if !self.uses_app() {
            return;
        }
        // Le relais est passé : Soloist n'a plus de raison de tourner.
        self.stop_soloist();
        self.hold = Instant::now() + Duration::from_millis(500);
        self.next_poll = Instant::now() + Duration::from_millis(700);
        match r {
            Ok(id) => (self.app_device, self.app_state) = (Some(id), AppState::Ready),
            Err(e) => {
                (self.app_device, self.now.playing) = (None, false);
                self.app_state = AppState::Failed(e.clone());
                self.toast(e, true);
            }
        }
    }
    /// Prépare une nouvelle version sans déranger celle qui joue. `show` : montrer l'erreur éventuelle.
    fn stage_soloist(&mut self, file: PathBuf, show: bool) {
        let mut old = None;
        if let Some(g) = &mut self.guide {
            (g.busy, g.error) = (true, None);
            old = self.solo_build.clone().filter(|_| g.update);
        }
        self.task(move |_, m| m.send(Msg::SoloStaged(soloist::stage(&file, old.as_ref()).map(drop).map_err(|e| (e, show)))));
    }
    /// Ouvre une page dans le navigateur, ou l'app Spotify. En démo, rien ne s'ouvre.
    fn browse(&self, url: &str) -> bool {
        #[cfg(feature = "capture")]
        if let Some(p) = std::env::var_os("WAVES_TRACE") {
            use std::io::Write;
            let _ = std::fs::OpenOptions::new().create(true).append(true).open(p).and_then(|mut f| writeln!(f, "ouvre {url}"));
        }
        self.demo || open::that(url).is_ok()
    }
    /// Fait avancer l'assistant : chaque étape prépare la suivante, l'utilisateur ne fait que ce que
    /// Spotify demande de faire soi-même.
    fn run_guide(&mut self, ctx: &egui::Context) {
        use ui::guide::Step;
        let expired = self.solo_expired();
        let Some(g) = &mut self.guide else { return };
        match ui::guide::step(g.update && !g.installed, expired, &self.solo_state) {
            Step::Download => self.watch_downloads(),
            Step::Key => {
                if !std::mem::replace(&mut g.key_page, true) {
                    g.clip = Some(crate::clipboard::count());
                    // Un échec n'est pas toujours la faute de la clé : la page ne s'ouvre pas pour rien.
                    if self.solo_state == SoloState::NeedsKey {
                        self.browse(soloist::KEY_PAGE);
                    }
                    return;
                }
                // Seule une copie faite pendant cette étape est lue.
                let n = crate::clipboard::count();
                if g.clip.replace(n) != Some(n) {
                    let own = &self.cfg.client_id;
                    let Some((key, from)) = crate::clipboard::read(crate::clipboard::Origin::Dashboard).filter(|(t, _)| crate::clipboard::looks_like_key(t) && t != own) else {
                        g.found = None;
                        return;
                    };
                    if from == crate::clipboard::Origin::Dashboard {
                        // Copiée sur la page des clés : aucun doute, pas de question.
                        g.found = None;
                        self.act(Action::SoloistKey(key), ctx);
                    } else {
                        g.found = Some(key);
                    }
                    self.call_back(ctx);
                }
            }
            Step::Pair => {
                // Soloist passe aussi par cet état une fraction de seconde à chaque démarrage.
                let real = g.pairing.get_or_insert_with(Instant::now).elapsed() > Duration::from_secs(3);
                if real && !std::mem::replace(&mut g.spotify, true) && player_app::find().is_some() {
                    self.browse("spotify:");
                }
            }
            Step::Done => {
                let away = g.spotify || g.installed;
                if away && !std::mem::replace(&mut g.called, true) {
                    // Le navigateur ou Spotify est sans doute devant.
                    self.call_back(ctx);
                }
            }
            _ => {}
        }
    }
    /// Attend le Client ID copié sur la page de Spotify, puis lance la connexion.
    fn run_setup(&mut self, ctx: &egui::Context) {
        let n = crate::clipboard::count();
        if self.setup.replace(n) == Some(n) {
            return;
        }
        let Some((id, _)) = crate::clipboard::read(crate::clipboard::Origin::Dashboard).filter(|(t, _)| crate::clipboard::is_client_id(t)) else { return };
        // Pendant l'attente, un autre identifiant remplace le premier : c'était peut-être le « secret ».
        if matches!(self.session, Session::Waiting(_)) && id == self.cfg.client_id {
            return;
        }
        self.cfg.client_id = id;
        self.act(Action::Login, ctx);
    }
    /// Les succès ne se gagnent pas en démo.
    fn plays_for_real(&self) -> bool {
        matches!(self.session, Session::In) && (!self.demo || cfg!(feature = "capture") && std::env::var_os("WAVES_SUCCES").is_some())
    }
    /// Une annonce peut-elle être vue maintenant ? Ni pendant un jeu, ni sous l'écran de veille.
    pub fn can_cheer(&self) -> bool {
        if self.veille.on() || self.morph.is_some() || ui::veille::busy_screen() {
            return false;
        }
        (self.mini && self.mini_ready && !self.island.away()) || (!self.hidden && !self.minimized && self.covered.is_none())
    }
    fn feat(&mut self, id: &str) {
        if self.plays_for_real() {
            self.feats.win(id);
        }
    }
    /// Compte l'écoute, et reconnaît ce qui se voit dans les réglages.
    fn mind_feats(&mut self) {
        if !self.plays_for_real() {
            return;
        }
        let (uri, duration_ms) = self.now.track.as_ref().map_or(("", 0), |t| (t.uri.as_str(), t.duration_ms));
        let playing = self.now.playing && !self.held;
        // Trois quarts d'heure sans un geste : il n'y a sans doute plus personne, sauf devant un jeu ou un film.
        let present = !playing || ui::veille::idle().1 < 45 * 60 || ui::veille::busy_screen();
        let heard = crate::feats::Heard { uri, duration_ms, playing, volume: self.now.volume, present };
        self.feats.tick(&heard, self.cfg.feats_listen);
        self.stats.tick(&heard, self.now.track.as_ref(), self.cfg.stats);
        if Instant::now() >= self.next_feats {
            self.next_feats = Instant::now() + Duration::from_secs(2);
            let theme = self.cfg.theme.clone();
            self.feats.theme(&theme);
            for (id, won) in [
                ("vague", true),
                ("jour", std::env::args().any(|a| a == "--a-jour")),
                ("artiste", !theme::is_preset(&theme)),
                ("mesure", self.cfg.capsule.look != crate::config::Look::Black),
                ("jeu", self.cfg.games.iter().any(|g| !g.playlist.is_empty())),
                ("discord", self.discord.as_ref().is_some_and(|d| d.state() == crate::discord::State::Ready)),
                ("mini", self.mini && self.mini_ready),
                ("grand", self.scene.open),
            ] {
                if won {
                    self.feats.win(id);
                }
            }
        }
        ui::feats::advance(self);
    }
    /// Dit ce que l'installation vient de faire.
    fn greet(&mut self) {
        let has = |x: &str| std::env::args().any(|a| a == x);
        if has("--installe") {
            self.toast("Waves est installé. Tu le retrouves sur le bureau et dans le menu Démarrer.", false);
        } else if has("--a-jour") {
            self.set_page = SetPage::Log;
            self.toast(format!("Waves {} est installé. Tout est dans Paramètres, Update log.", crate::install::VERSION), false);
        }
        if crate::install::settled() {
            if self.cfg.startup.is_none() {
                self.act_startup(true);
            }
            // Le programme téléchargé finit d'abord d'inscrire la nouvelle version.
            std::thread::spawn(|| {
                std::thread::sleep(Duration::from_secs(6));
                crate::update::clean();
            });
        }
    }
    fn act_startup(&mut self, on: bool) {
        self.cfg.startup = Some(on);
        self.cfg.save();
        std::thread::spawn(move || crate::install::startup(on));
    }
    /// Reprend le titre de la dernière fois, là où il en était. `step` : passe d'abord au suivant ou au précédent.
    fn take_up(&mut self, step: Option<bool>) {
        if let Some(next) = step {
            self.now.skip(next, false);
            self.now.anchor(0.0);
        }
        let Some(x) = Resume::new(&self.now) else { return };
        if std::mem::take(&mut self.held) {
            self.feat("reprise");
        }
        if !self.demo && self.on_this_pc() && !self.uses_app() && matches!(self.solo_state, SoloState::Starting | SoloState::Pairing) {
            // Le lecteur s'ouvre encore : la musique partira dès qu'il sera prêt.
            self.resume = Some(x);
            return self.toast("Le lecteur démarre, la musique arrive.", false);
        }
        self.start_playback(x.body, Some(x.uri), None);
        self.now.anchor(x.ms as f64);
    }
    /// Plus rien ne joue nulle part : « lecture » reprendra d'ici.
    fn rest(&mut self, ms: u64) {
        self.now.playing = false;
        self.now.anchor(ms as f64);
        self.held = self.now.track.is_some();
        self.hold = Instant::now();
    }
    /// Garde de quoi reprendre à la prochaine ouverture.
    fn keep(&mut self) {
        self.kept = Instant::now();
        if self.held || (self.demo && std::env::var_os("WAVES_REPRISE").is_none()) {
            return;
        }
        if let Some(t) = Kept::new(&self.now).and_then(|k| serde_json::to_string(&k).ok()) {
            // En pause, rien ne change : inutile de réécrire le même fichier.
            if t != self.kept_text && crate::config::write_atomic(&Kept::path(), &t).is_ok() {
                self.kept_text = t;
            }
        }
    }
    /// Le lecteur dit où il en est. Vrai si cette position ne doit pas être montrée : la reprise n'y est pas encore.
    fn astray(&mut self, ms: f64, playing: bool) -> bool {
        let (Some(a), Some(t)) = (&mut self.aim, &self.now.track) else { return false };
        match a.check(t, ms, playing, Instant::now()) {
            Aimed::Done => self.aim = None,
            Aimed::Other => {}
            Aimed::Wait => return true,
            Aimed::Seek(ms) => {
                self.now.anchor(ms as f64);
                match self.direct() {
                    Some(s) => s.send("seek", json!({"position_ms": ms})),
                    None => self.remote("seek", Method::PUT, vec![("position_ms", ms.to_string())]),
                }
                return true;
            }
        }
        false
    }
    /// Relance la musique à l'ouverture, si le réglage le demande et que rien ne joue ailleurs.
    fn start_alone(&mut self) {
        if self.held && self.auto_play.take().is_some_and(|t| t.elapsed() < Duration::from_secs(60)) {
            self.take_up(None);
        }
    }
    /// Playlists où l'on peut ranger un titre : les dernières utilisées, puis les autres dans l'ordre de la colonne.
    pub fn own_lists(&self) -> Vec<(String, String, Option<String>)> {
        let mut l: Vec<&Playlist> = self.playlists.iter().filter(|p| p.owner.id == self.me.id || p.collaborative).collect();
        l.sort_by_key(|p| self.cfg.recent_lists.iter().position(|r| *r == p.id).unwrap_or(usize::MAX));
        l.into_iter().map(|p| (p.id.clone(), p.name.clone(), p.cover.small.clone().or(p.cover.large.clone()))).collect()
    }
    /// Dernier message sans gravité, pour la capsule.
    pub fn notice(&self) -> Option<&str> {
        self.toasts.last().filter(|t| !t.bad && t.since.elapsed() < Duration::from_millis(2600)).map(|t| t.text.as_str())
    }
    /// Un jeu s'ouvre : lance sa playlist. Retient aussi les programmes vus en plein écran, pour les proposer.
    fn watch_games(&mut self, ctx: &egui::Context) {
        if Instant::now() < self.next_game || !matches!(self.session, Session::In) {
            return;
        }
        self.next_game = Instant::now() + Duration::from_millis(1800);
        let Some(f) = crate::games::front() else { return };
        let exe = f.exe();
        if f.full && !crate::games::is_tool(&exe) && !self.cfg.seen_games.first().is_some_and(|g| g.exe == exe) {
            let name = crate::games::title(&f.path);
            self.cfg.seen_games.retain(|g| g.exe != exe);
            self.cfg.seen_games.insert(0, crate::games::Game { exe, name, ..Default::default() });
            self.cfg.seen_games.truncate(8);
            self.cfg.save();
        }
        let Some(g) = self.watch.started(&f, &self.cfg.games).filter(|_| self.cfg.play_games).cloned() else { return };
        let uri = format!("spotify:playlist:{}", g.playlist);
        if self.now.playing && self.now.context.as_deref() == Some(uri.as_str()) {
            return;
        }
        let list = self.playlists.iter().find(|p| p.id == g.playlist).map_or("sa playlist".to_owned(), |p| format!("« {} »", p.name));
        #[cfg(feature = "capture")]
        if let Some(p) = std::env::var_os("WAVES_TRACE") {
            use std::io::Write;
            let _ = std::fs::OpenOptions::new().create(true).append(true).open(p).and_then(|mut f| writeln!(f, "jeu {} lance {uri}", g.name));
        }
        self.act(Action::PlayContext { uri, start: None }, ctx);
        self.toast(format!("{} : {list}", g.name), false);
    }
    /// Baisse la musique de ce PC quand quelqu'un parle sur Discord.
    fn mind_voices(&mut self) {
        let real = !self.demo || cfg!(feature = "capture") && std::env::var_os("WAVES_VOIX").is_some();
        if !self.cfg.duck || !real {
            self.duck = None;
            return;
        }
        let active = self.now.playing && self.on_this_pc();
        self.duck.get_or_insert_with(crate::duck::Duck::start).set(active, self.cfg.duck_to);
    }
    /// Cherche de temps en temps une version plus récente, sans déranger.
    fn seek_update(&mut self) {
        let real = !self.demo && crate::install::settled();
        #[cfg(feature = "capture")]
        let real = real || std::env::var_os("WAVES_DEPOT_ESSAI").is_some();
        if self.cfg.updates && real && Instant::now() >= self.next_update {
            self.look_for_update();
        }
    }
    /// L'utilisateur revient sur Waves : c'est le bon moment pour regarder.
    fn back_in_sight(&mut self, focused: bool) {
        if focused && !std::mem::replace(&mut self.was_focused, focused) && self.update_seen.elapsed() > Duration::from_secs(30) && !matches!(self.update, crate::update::State::Failed(_)) {
            self.next_update = Instant::now();
        }
        self.was_focused = focused;
    }
    fn look_for_update(&mut self) {
        use crate::update::State::*;
        self.next_update = Instant::now() + crate::update::pause(false, false);
        let Some(repo) = crate::update::repo().filter(|_| !self.update_busy && !matches!(self.update, Getting(_))) else { return };
        // Faite toute seule, la recherche ne change rien à l'écran tant qu'elle n'a rien trouvé.
        if self.update_asked || self.update == Unknown {
            self.update = Checking;
        }
        self.update_busy = true;
        self.task(move |_, m| m.send(Msg::Found(crate::update::check(&repo, crate::install::VERSION))));
    }
    fn on_found(&mut self, r: Result<Option<String>, String>) {
        use crate::update::State::*;
        (self.update_busy, self.update_seen) = (false, Instant::now());
        let asked = std::mem::take(&mut self.update_asked);
        self.next_update = Instant::now() + crate::update::pause(r.is_err(), crate::games::front().is_some_and(|f| f.full));
        match r {
            _ if matches!(self.update, Getting(_)) => {}
            Ok(Some(tag)) => {
                if std::mem::replace(&mut self.update_told, tag.clone()) != tag {
                    self.toast(format!("Waves {} est disponible.", tag.trim_start_matches('v')), false);
                }
                self.update = Ready(tag);
            }
            Ok(None) => self.update = Fresh,
            Err(e) => {
                if asked {
                    self.toast(e.clone(), true);
                }
                // Une coupure n'efface pas une version déjà trouvée.
                if !matches!(self.update, Ready(_)) {
                    self.update = Failed(e);
                }
            }
        }
    }
    /// L'utilisateur a allumé les paroles, et cette version sait les montrer.
    pub fn wants_lyrics(&self) -> bool {
        crate::lyrics::BUILT && self.cfg.lyrics
    }
    /// Cherche les paroles du titre à l'écran, seulement quand elles y seront montrées.
    pub fn seek_lyrics(&mut self) {
        if !self.wants_lyrics() {
            self.lyrics = None;
            return;
        }
        let Some(t) = &self.now.track else { return };
        let ctx = &self.mail.ctx;
        self.lyrics.get_or_insert_with(|| { let ctx = ctx.clone(); crate::lyrics::Store::new(move || ctx.request_repaint()) }).want(t);
    }
    /// Traduit les paroles à l'écran, si elles sont là et dans une autre langue.
    pub fn seek_words(&mut self) {
        if !self.cfg.translate || !self.wants_lyrics() {
            self.translated = None;
            return;
        }
        let Some(t) = &self.now.track else { return };
        let Some(found) = self.lyrics.as_ref().and_then(|l| l.get(&t.uri)).filter(|f| f.readable()) else { return };
        let ctx = &self.mail.ctx;
        self.translated.get_or_insert_with(|| { let ctx = ctx.clone(); crate::translate::Store::new(move || ctx.request_repaint()) }).want(&t.uri, &self.cfg.translate_to, found);
    }
    /// La vue plein écran, ou la veille, est devant les yeux.
    fn on_stage(&self) -> bool {
        self.veille.on() || (self.scene.open && !self.hidden && !self.minimized)
    }
    /// Prépare le fond de cette image : réglages, et vidéo de l'utilisateur s'il en a choisi une.
    fn mind_back(&mut self, ctx: &egui::Context) {
        let mut image = None;
        if let ui::backs::Pick::File(name) = &self.cfg.back.pick {
            if self.live.as_ref().is_none_or(|l| l.name != *name) {
                self.live = Some(crate::live::Live::open(name));
            }
            // Fenêtre rangée : le décodeur attend, il ne tourne pas pour personne.
            if let Some(l) = self.live.as_mut().filter(|_| !(self.hidden || self.minimized) || self.veille.on()) {
                image = l.frame(ctx).map(|(id, size)| (id, size, l.fixed()));
            }
            if let Some(e) = self.live.as_mut().and_then(|l| l.error.take()) {
                self.toast(e, true);
                self.pick_back(ui::backs::Pick::Theme, ctx);
            }
        } else {
            self.live = None;
        }
        let b = &self.cfg.back;
        ui::decor::Look { veil: f32::from(b.veil) / 100.0, speed: f32::from(b.speed) / 100.0, full: b.full, mix: b.mix.clone(), image }.put(ctx);
    }
    /// Écoute la manette si des boutons sont réglés, ou pendant qu'on les règle.
    fn mind_pad(&mut self) {
        let page = self.pad_page.is_some_and(|t| t.elapsed() < Duration::from_millis(1500));
        if !page {
            self.pick.now = None;
        }
        let want = page || self.cfg.pad.on && !self.cfg.pad.binds.is_empty() && matches!(self.session, Session::In);
        if !want {
            self.pad = None;
            return;
        }
        let mail = self.mail.clone();
        let p = self.pad.get_or_insert_with(|| crate::pad::Pad::start(move |d| mail.send(Msg::Pad(d))));
        p.set(if self.cfg.pad.on { &self.cfg.pad.binds } else { &[] });
        p.live.quiet.store(self.pick.now.is_some(), Ordering::Relaxed);
    }
    fn on_pad(&mut self, d: crate::pad::Do) {
        use crate::pad::Do;
        let step = |v: i32| Action::Volume(v.clamp(0, 100) as u8, true);
        let now = i32::from(self.now.volume);
        let a = match d {
            Do::Toggle => Action::Toggle,
            Do::Next => Action::Next,
            Do::Previous => Action::Previous,
            Do::Louder => step(now + 5),
            Do::Quieter => step(now - 5),
            Do::Mute => Action::Mute,
            Do::Shuffle => Action::Shuffle,
            Do::Capsule => if self.mini { Action::MiniClose } else { Action::Mini },
            Do::Full => Action::Full(!self.scene.open),
            Do::Like => match self.now.track.clone() { Some(t) => Action::Like(t, self.now.saved != Some(true)), None => return },
        };
        if matches!(d, Do::Louder | Do::Quieter) {
            self.volume_seen = Some(Instant::now());
        }
        self.acts.push(a);
    }
    /// Tient l'égaliseur en marche tant que la musique sort de ce PC.
    pub fn mind_eq(&mut self) {
        #[cfg(feature = "capture")]
        let real = !self.demo || std::env::var_os("WAVES_LECTEUR").is_some();
        #[cfg(not(feature = "capture"))]
        let real = !self.demo;
        if !self.cfg.eq.on || !real || !matches!(self.session, Session::In) || !self.on_this_pc() {
            self.eq = None;
        } else if let Some(e) = &self.eq {
            e.set(self.cfg.eq.safe());
        } else if !self.cfg.eq.flat() {
            // À plat, le son passe tel quel : inutile de s'en mêler.
            self.eq = Some(crate::eq::Eq::start(self.cfg.eq.safe()));
        }
    }
    /// Écoute le rythme, seulement tant que les vagues se voient.
    fn mind_beat(&mut self) {
        let want = self.cfg.beat && self.on_stage() && self.now.playing && !self.held && self.on_this_pc();
        if !want {
            self.pulse = None;
        } else if self.pulse.is_none() {
            self.pulse = Some(crate::pulse::Pulse::start(self.levels.clone()));
        }
    }
    /// Demande une fois les préférés de Spotify pour la période choisie dans le bilan.
    pub fn seek_tops(&mut self, i: usize) {
        if std::mem::replace(&mut self.recap.asked[i], true) {
            return;
        }
        if self.demo {
            self.recap.tops[i] = Some((crate::demo::tracks(4 + i, 20), crate::demo::artists()));
            return;
        }
        let range = ui::recap::RANGES[i];
        self.ask(move |a| Ok((a.top_tracks(range)?, a.top_artists(range)?)), move |r| Msg::Tops(i, r));
    }
    /// Numéro de l'app Discord : celui de l'utilisateur, sinon celui livré avec Waves.
    pub fn discord_id(&self) -> &str {
        let own = self.cfg.discord_id.trim();
        if crate::discord::is_id(own) { own } else { crate::discord::APP_ID }
    }
    /// Attend le numéro copié sur la page de Discord, puis allume le statut.
    fn run_discord_setup(&mut self, ctx: &egui::Context) {
        let n = crate::clipboard::count();
        if self.discord_wait.replace(n) == Some(n) {
            return;
        }
        if let Some((id, _)) = crate::clipboard::read(crate::clipboard::Origin::Discord).filter(|(t, _)| crate::discord::is_id(t)) {
            self.cfg.discord_id = id;
            self.act(Action::Discord(true), ctx);
            self.call_back(ctx);
        }
    }
    /// Tient Discord au courant du titre en cours. En pause, il ne montre rien.
    fn tell_discord(&mut self) {
        #[cfg(feature = "capture")]
        let real = !self.demo || std::env::var_os("WAVES_DISCORD").is_some();
        #[cfg(not(feature = "capture"))]
        let real = !self.demo;
        let id = self.discord_id().to_owned();
        if !self.cfg.discord || !real || id.is_empty() || !matches!(self.session, Session::In) {
            self.discord = None;
            return;
        }
        if self.discord.as_ref().is_none_or(|d| d.id != id) {
            let ctx = self.mail.ctx.clone();
            self.discord = Some(Discord::start(&id, move || ctx.request_repaint()));
        }
        let card = self.now.track.as_ref().filter(|t| self.now.playing && !t.name.is_empty()).map(|t| crate::discord::Card::new(t, self.now.position()).with(self.cfg.discord_level.then(|| ui::feats::level_name(&self.feats))));
        if let Some(d) = &mut self.discord {
            d.show(card);
        }
    }
    /// Revient devant si Windows l'accepte, sinon fait clignoter l'icône de la barre des tâches.
    fn call_back(&self, ctx: &egui::Context) {
        if !ctx.input(|i| i.focused) {
            for c in [egui::ViewportCommand::Focus, egui::ViewportCommand::RequestUserAttention(egui::UserAttentionType::Informational)] {
                ctx.send_viewport_cmd_to(egui::ViewportId::ROOT, c);
            }
        }
    }
    /// L'assistant attend un téléchargement : prend le fichier dès qu'il arrive.
    fn watch_downloads(&mut self) {
        let Some(g) = &mut self.guide else { return };
        if g.busy {
            return;
        }
        if let Some(x) = soloist::downloaded().into_iter().find(|x| !g.tried.contains(x)) {
            g.tried.push(x.clone());
            // Un vieux fichier refusé n'a pas à inquiéter : l'utilisateur n'a encore rien téléchargé.
            let fresh = x.2 >= g.since;
            self.stage_soloist(x.0, fresh);
        } else if !g.waiting {
            // Rien d'utile dans les téléchargements : on va chercher le fichier.
            self.acts.push(Action::GuidePage);
        }
    }
    pub fn solo_expired(&self) -> bool {
        self.solo_build.as_ref().is_some_and(|b| b.left(soloist::now()) <= 0) || matches!(&self.solo_state, SoloState::Failed(e) if e == soloist::EXPIRED)
    }
    /// Secondes avant l'expiration, si Soloist est le lecteur choisi.
    pub fn solo_left(&self) -> Option<i64> {
        self.solo_build.as_ref().filter(|_| !self.uses_app()).map(|b| b.left(soloist::now()))
    }
    /// Prévient quand la fin approche : au démarrage, puis une fois par jour si Waves reste ouvert.
    fn remind(&mut self) {
        let Some(left) = self.solo_left().filter(|l| *l <= ui::guide::SOON) else { return };
        if self.guide.is_none() && self.reminded.is_none_or(|t| t.elapsed() > Duration::from_secs(86400)) {
            self.reminded = Some(Instant::now());
            self.toast(format!("{} Tu peux le mettre à jour dans Paramètres.", ui::guide::sentence(left)), true);
        }
    }
    fn stop_soloist(&mut self) {
        self.solo = None;
        (self.solo_active, self.mirror) = (false, false);
        self.solo_gen += 1;
        self.solo_state = SoloState::Missing;
        self.now.quality.clear();
    }
    /// Compare les lecteurs, avec des mesures renouvelées tant que la fenêtre est ouverte.
    fn open_choice(&mut self) {
        if self.choosing.is_some() {
            return;
        }
        let stop = Arc::new(AtomicBool::new(false));
        self.choosing = Some(stop.clone());
        self.no_app = player_app::find().is_none();
        self.task(move |_, m| {
            let mut meter = player_app::Meter::default();
            while !stop.load(Ordering::Relaxed) {
                m.send(Msg::Usage(meter.read()));
                std::thread::sleep(Duration::from_secs(2));
            }
        });
    }
    fn close_choice(&mut self) {
        if let Some(stop) = self.choosing.take() {
            stop.store(true, Ordering::Relaxed);
        }
    }
    fn choose_player(&mut self, p: Player) {
        self.close_choice();
        if self.demo {
            return self.toast("En démo, il n'y a pas de lecteur à choisir.", false);
        }
        let same = self.cfg.player == Some(p);
        self.cfg.player = Some(p);
        self.cfg.output = "ce-pc".into();
        self.cfg.save();
        match p {
            Player::App => {
                let play = self.solo_active && self.now.playing;
                // La musique en cours continue dans l'app au lieu de s'arrêter net.
                if player_app::find().is_none() {
                    // Le bouton l'annonçait : elle s'installe, puis Waves continue tout seul.
                    self.app_state = AppState::Installing;
                    self.task(|_, m| m.send(Msg::Installed(crate::winget::SPOTIFY, crate::winget::install(crate::winget::SPOTIFY))));
                    return;
                }
                self.with_app(if play { Want::Transfer(true) } else { Want::Nothing });
            }
            Player::Soloist if same && self.solo.is_some() => {}
            Player::Soloist => {
                (self.app_state, self.app_device) = (AppState::Closed, None);
                self.start_soloist();
                if self.solo_state != SoloState::Starting {
                    // Il reste à l'installer ou à lui donner sa clé.
                    self.guide = Some(Guide::new(false));
                }
            }
        }
    }
    fn start_soloist(&mut self) {
        self.solo = None;
        self.solo_active = false;
        self.solo_gen += 1;
        if self.demo {
            #[cfg(feature = "capture")]
            if let (true, Some(exe)) = (self.guide.as_ref().is_some_and(|g| g.installed), self.cfg.soloist_path.clone()) {
                // Essais : la version vraiment installée, sans la lancer.
                (self.solo_build, self.solo_state) = (soloist::build(&exe), if self.guide.as_ref().unwrap().update { SoloState::Ready } else { SoloState::NeedsKey });
            }
            return;
        }
        let Some(exe) = soloist::find(self.cfg.soloist_path.as_ref()) else {
            self.solo_state = SoloState::Missing;
            return;
        };
        let file = exe.clone();
        self.task(move |_, m| m.send(Msg::SoloBuild(soloist::build(&file))));
        if !self.cfg.soloist_key_set {
            self.solo_state = SoloState::NeedsKey;
            return;
        }
        self.solo_state = SoloState::Starting;
        let (mail, g) = (self.mail.clone(), self.solo_gen);
        self.solo = Some(Soloist::start(exe, move |e| mail.send(Msg::Solo(g, e))));
    }
    fn on_this_pc(&self) -> bool {
        self.cfg.output == "ce-pc"
    }
    /// Soloist joue en ce moment : on le pilote directement, c'est immédiat.
    /// Soloist, s'il renseigne sur la musique en cours, qu'il la joue ou non.
    fn follower(&self) -> Option<&Soloist> {
        self.solo.as_ref().filter(|_| self.solo_state == SoloState::Ready && (self.solo_active || self.mirror))
    }
    fn direct(&self) -> Option<&Soloist> {
        self.solo.as_ref().filter(|_| self.solo_active && self.solo_state == SoloState::Ready)
    }

    fn start_playback(&mut self, body: Value, fallback: Option<String>, first: Option<Track>) {
        self.held = false;
        self.auto_play = None;
        let from = body["position_ms"].as_u64().unwrap_or(0);
        self.aim = fallback.clone().filter(|_| from > 3000 && first.is_none()).map(|u| Aim::new(u, self.now.track.as_ref().map(|t| t.name.clone()).unwrap_or_default(), from));
        let launch_no = self.launches.fetch_add(1, Ordering::Relaxed) + 1;
        // Une reprise connaît la suite : elle sert si la playlist elle-même est refusée.
        let mut list: Vec<String> = fallback.iter().filter(|u| u.starts_with("spotify:track:")).cloned().collect();
        if first.is_none() && !list.is_empty() {
            list.extend(self.now.queue.iter().map(|t| t.uri.clone()));
        }
        if let Some(t) = first {
            self.now.chosen(t.clone());
            self.track_changed(&t);
        }
        self.now.playing = true;
        self.now.anchor(0.0);
        self.hold = Instant::now() + Duration::from_millis(2500);
        self.next_poll = Instant::now() + Duration::from_millis(2600);
        // Laisse à Spotify le temps d'établir la nouvelle file.
        self.refresh_queue(2500);
        if self.demo {
            return;
        }
        if !self.on_this_pc() {
            let id = self.cfg.output.clone();
            return self.order(move |a| a.play(&id, Some(body)));
        }
        if self.uses_app() {
            return self.with_app(Want::Play(body));
        }
        if self.solo_state != SoloState::Ready {
            let text = match &self.solo_state {
                SoloState::Pairing => "Il reste une étape : dans l'app Spotify, choisis l'appareil « Waves ».".into(),
                SoloState::Starting => "Le lecteur démarre, réessaie dans quelques secondes.".into(),
                SoloState::Failed(e) => e.clone(),
                _ => "Installe le lecteur dans Paramètres, ou choisis un autre appareil en bas à droite.".to_string(),
            };
            self.now.playing = false;
            self.toast(text, true);
            return;
        }
        let Some(solo) = self.solo.clone() else { return };
        if !self.solo_active {
            // Le lecteur peut mettre quelques secondes à se réveiller : l'affichage attend avec lui.
            self.hold = Instant::now() + Duration::from_secs(7);
            self.next_poll = self.hold;
        }
        let launches = self.launches.clone();
        self.task(move |a, m| {
            let ms = body["position_ms"].as_u64().unwrap_or(0);
            let wanted = || launches.load(Ordering::Relaxed) == launch_no;
            match launch(a, &|c, v| solo.send(c, v), body, list, fallback, Duration::from_millis(700), &wanted) {
                Err(ApiError::LoggedOut) => m.fail(ApiError::LoggedOut),
                Err(e) if wanted() => m.send(Msg::Unplayed(e, ms)),
                _ => {}
            }
        });
    }

    fn track_changed(&mut self, t: &Track) {
        let (uri, id) = (t.uri.clone(), t.id.clone());
        if self.demo || !uri.starts_with("spotify:track:") {
            return;
        }
        let incomplete = t.artists.iter().any(|a| a.id.is_empty()) || t.artists.is_empty() || t.album.id.is_empty() || t.cover.full.is_none();
        self.task(move |a, m| {
            if let Ok(s) = a.is_saved(&uri) {
                m.send(Msg::Saved(uri, s));
            }
            if let (true, Ok(t)) = (incomplete, a.track(&id)) {
                m.send(Msg::FullTrack(t));
            }
        });
    }

    pub fn toast(&mut self, text: impl Into<String>, bad: bool) {
        let text = text.into();
        self.toasts.retain(|t| t.text != text);
        self.toasts.push(Toast { text, bad, since: Instant::now() });
        if self.toasts.len() > 3 {
            self.toasts.remove(0);
        }
    }

    fn open_page(&mut self, view: &View, force: bool) {
        match view {
            View::Home if force => return self.load_home(),
            View::Albums if self.albums.is_empty() || force => return self.ask(|a| a.saved_albums(), Msg::Albums),
            View::Queue => return self.load_queue(),
            View::Playlist(_) | View::Album(_) | View::Artist(_) | View::Liked => {}
            _ => return,
        }
        let p = self.pages.entry(view.clone()).or_default();
        // Une page se recharge seule après 10 minutes.
        if !force && (p.loading || p.loaded.is_some_and(|t| t.elapsed() < Duration::from_secs(600))) {
            return;
        }
        self.counter += 1;
        let g = self.counter;
        *p = Page { loading: true, generation: g, list: std::mem::take(&mut p.list), ..Default::default() };
        if self.demo {
            return self.demo_page(view.clone());
        }
        let v = view.clone();
        if let View::Playlist(id) = view {
            if let Some(known) = self.playlists.iter().find(|x| x.id == *id) {
                p.head = Head::Playlist(known.clone());
            }
        }
        self.task(move |a, m| {
            let pages = |path: &str, limit| a.paged_tracks(path, limit, |t, last| {
                m.send(Msg::Tracks(v.clone(), g, t, last));
                true
            });
            let r = match &v {
                View::Liked => pages("/me/tracks", 50),
                View::Playlist(id) => a.playlist(id).and_then(|p| {
                    m.send(Msg::Head(v.clone(), g, Head::Playlist(p)));
                    pages(&format!("/playlists/{id}/items"), 100)
                }),
                View::Album(id) => a.album(id).map(|(al, t)| {
                    m.send(Msg::Head(v.clone(), g, Head::Album(al)));
                    m.send(Msg::Tracks(v.clone(), g, t, true));
                }),
                View::Artist(id) => a.artist(id).map(|(ar, t, al)| {
                    m.send(Msg::Head(v.clone(), g, Head::Artist(ar, al)));
                    m.send(Msg::Tracks(v.clone(), g, t, true));
                }),
                _ => Ok(()),
            };
            if let Err(e) = r {
                m.send(Msg::PageError(v.clone(), g, e));
            }
        });
    }
    fn demo_page(&mut self, view: View) {
        let n = match &view { View::Playlist(id) | View::Album(id) | View::Artist(id) => id.chars().filter_map(|c| c.to_digit(10)).sum::<u32>() as usize, _ => 3 };
        let p = self.pages.get_mut(&view).unwrap();
        p.loading = false;
        p.loaded = Some(Instant::now());
        (p.head, p.tracks) = match &view {
            View::Playlist(id) => {
                let pl = self.playlists.iter().find(|x| x.id == *id).cloned().unwrap_or_default();
                let t = crate::demo::tracks(n, pl.total as usize);
                (Head::Playlist(pl), t)
            }
            View::Album(_) => {
                let al = crate::demo::albums(0)[n % 7].clone();
                let mut t = crate::demo::tracks(n, 11);
                t.iter_mut().for_each(|t| (t.album, t.cover) = (Named { name: al.name.clone(), id: al.id.clone() }, al.cover.clone()));
                (Head::Album(al), t)
            }
            View::Artist(_) => (Head::Artist(crate::demo::artists()[n % 8].clone(), crate::demo::albums(n)), crate::demo::tracks(n, 10)),
            _ => (Head::None, crate::demo::tracks(n, 320)),
        };
    }
    fn load_queue(&mut self) {
        if let Some(s) = self.direct() {
            s.send("get_queue", json!({"limit": 50}));
        } else {
            self.ask(|a| a.queue(), |r| r.map_or_else(|e| Msg::Problem(e.to_string()), |(c, q)| Msg::Queue(c, q)));
        }
    }

    /// Demande la suite, dont dépend l'affichage immédiat du titre suivant. Sans message en cas d'échec.
    fn refresh_queue(&self, after_ms: u64) {
        if self.demo {
            return;
        }
        // Soloist annonce de lui-même chaque changement de file.
        if let Some(s) = self.follower() {
            return if after_ms == 0 { s.send("get_queue", json!({"limit": 50})) };
        }
        self.task(move |a, m| {
            std::thread::sleep(Duration::from_millis(after_ms));
            if let Ok((current, q)) = a.queue() {
                m.send(Msg::Queue(current, q));
            }
        });
    }
    /// La file peut venir sans pochettes : on complète les titres qu'un clic peut amener.
    fn on_queue(&mut self, current: Option<String>, queue: Vec<Track>, previous: Option<Vec<Track>>) {
        if self.held {
            return;
        }
        let known: Vec<Track> = self.now.queue.iter().chain(&self.now.previous).chain(&self.now.track).filter(|t| t.cover.large.is_some()).cloned().collect();
        if !self.now.follow(current.as_deref(), queue, previous) {
            // Faite pour un titre déjà passé. Une fois le titre confirmé, on en demande une autre.
            return;
        }
        known.iter().for_each(|t| self.now.fill(t));
        let missing: Vec<Track> = self.now.neighbours().filter(|t| t.cover.large.is_none() && t.uri.starts_with("spotify:track:")).cloned().collect();
        for t in missing {
            if self.asked_details.insert(t.uri.clone()) {
                self.task(move |a, m| if let Ok(t) = a.track(&t.id) {
                    m.send(Msg::FullTrack(t));
                });
            }
        }
    }
    /// Le lecteur annonce un titre : met à jour ce qui en dépend.
    fn on_track(&mut self, t: Track) {
        let heard = self.now.heard(t.clone());
        if heard == Heard::Changed {
            self.now.anchor(0.0);
        }
        if matches!(heard, Heard::Changed | Heard::Confirmed) {
            self.track_changed(&t);
            self.refresh_queue(0);
        }
        if let (Heard::Confirmed, Some(s)) = (heard, self.follower()) {
            // La position annoncée pendant le saut a été ignorée.
            s.send("get_state", Value::Null);
        }
    }
    /// Garde prêtes les pochettes des titres voisins, pour qu'elles changent en même temps que le titre.
    /// Au changement de titre, retient de quel côté le nouveau doit entrer : partout le même.
    fn notice_way(&mut self, ctx: &egui::Context) {
        let uri = self.now.track.as_ref().map_or("", |t| t.uri.as_str());
        if uri != self.way_uri {
            let asked = self.skipped.filter(|(t, _)| t.elapsed() < Duration::from_secs(5)).is_some_and(|(_, back)| back);
            let back = self.now.went_back(&self.way_uri).unwrap_or(asked);
            self.way_uri = uri.to_owned();
            ctx.data_mut(|d| d.insert_temp(egui::Id::unique("recule"), back));
        }
    }
    fn preload(&mut self) {
        let (big, full) = (!self.hidden && !self.minimized, self.scene.open);
        // La dernière demandée passe en premier : on finit donc par les plus proches, et par les petites.
        if full {
            for u in self.now.neighbours().rev().filter_map(|t| t.cover.full.as_deref()) {
                self.images.full(u);
            }
        }
        for c in self.now.neighbours().rev().map(|t| &t.cover) {
            for u in [&c.small, &c.large].into_iter().take(1 + usize::from(big || self.mini)).rev().flatten() {
                self.images.get(u);
            }
        }
    }
    /// Le vrai lecteur confirme chaque saut ; en démo, c'est nous.
    fn demo_answer(&mut self) {
        let Some(t) = self.now.track.clone() else { return };
        #[cfg(feature = "capture")]
        if let Some(ms) = std::env::var("WAVES_LENT").ok().and_then(|v| v.parse().ok()) {
            // Essais : une réponse tardive, comme celle de Spotify.
            return self.task(move |_, m| {
                std::thread::sleep(Duration::from_millis(ms));
                m.send(Msg::Dit(t));
            });
        }
        self.now.heard(t);
    }
    /// Une question est affichée par-dessus tout.
    pub fn asking(&self) -> bool {
        self.new_playlist.is_some() || self.choosing.is_some() || self.guide.is_some()
    }

    fn go(&mut self, v: View) {
        self.scene.open = false;
        if v == self.view {
            return;
        }
        self.back.push(std::mem::replace(&mut self.view, v));
        if self.back.len() > 60 {
            self.back.remove(0);
        }
        self.forward.clear();
        self.shown();
    }
    fn shown(&mut self) {
        self.view_since = Instant::now();
        if self.view == View::Search {
            self.search.focus = true;
        }
        self.open_page(&self.view.clone(), false);
    }

    fn act(&mut self, a: Action, ctx: &egui::Context) {
        // Une action change l'écran : on le redessine sans attendre le prochain passage.
        ctx.request_repaint_of(egui::ViewportId::ROOT);
        match a {
            Action::Go(v) => self.go(v),
            Action::Back if self.scene.open => self.scene.open = false,
            Action::Back => if let Some(v) = self.back.pop() {
                self.forward.push(std::mem::replace(&mut self.view, v));
                self.shown();
            },
            Action::Forward => if let Some(v) = self.forward.pop() {
                self.back.push(std::mem::replace(&mut self.view, v));
                self.shown();
            },
            Action::Reload => {
                self.load_playlists();
                self.open_page(&self.view.clone(), true);
            }
            Action::PlayContext { uri, start } => {
                let mut body = json!({"context_uri": uri});
                if let Some(t) = &start {
                    body["offset"] = json!({"uri": t.uri});
                }
                self.now.context = Some(uri.clone());
                self.start_playback(body, Some(start.as_ref().map_or(uri, |t| t.uri.clone())), start);
            }
            Action::PlayTracks(list) => if let Some(first) = list.first().cloned() {
                let uris: Vec<&str> = list.iter().map(|t| t.uri.as_str()).collect();
                self.now.context = None;
                self.start_playback(json!({"uris": uris}), Some(first.uri.clone()), Some(first));
            },
            Action::Toggle if self.held => self.take_up(None),
            Action::Next | Action::Previous if self.held => self.take_up(Some(matches!(a, Action::Next))),
            // Rien ne joue : on choisit seulement d'où reprendre.
            Action::Seek(ms) if self.held => self.now.anchor(ms as f64),
            Action::Startup(on) => self.act_startup(on),
            Action::Settings(p) => {
                self.set_page = p;
                self.go(View::Settings);
            }
            Action::Feat(id) => self.feat(id),
            Action::FeatsReset => {
                self.feats.reset();
                self.fete = None;
                self.toast("Tes succès sont effacés.", false);
            }
            Action::Prestige => if let Some(p) = self.feats.go_prestige() {
                self.feats.save();
                self.crown = Some(ui::crown::Crown { prestige: p, since: Instant::now() });
            },
            Action::BackAdd => {
                if let Some(p) = rfd::FileDialog::new().set_title("Choisis ton fond animé").add_filter("Vidéo, GIF ou image", &crate::live::kinds()).pick_file() {
                    self.toast("Je vérifie et je copie ce fond…", false);
                    self.task(move |_, m| m.send(Msg::Back(crate::live::add(&p))));
                }
            }
            Action::GamePick => {
                if let Some(p) = rfd::FileDialog::new().set_title("Choisis le programme du jeu").add_filter("Programme", &["exe"]).pick_file() {
                    let exe = crate::games::file(&p);
                    if self.cfg.games.iter().any(|g| g.exe == exe) {
                        return self.toast("Ce jeu est déjà dans la liste.", false);
                    }
                    self.cfg.games.push(crate::games::Game { exe, name: crate::games::title(&p), ..Default::default() });
                    self.cfg.save();
                }
            }
            Action::Veille => {
                if self.now.track.is_none() || !self.now.playing {
                    return self.toast("Lance d'abord un titre.", false);
                }
                ui::veille::open(self);
            }
            Action::Toggle => {
                if self.now.track.is_none() {
                    return self.toast("Choisis d'abord un titre.", false);
                }
                let pos = self.now.position() as f64;
                self.now.playing = !self.now.playing;
                self.now.anchor(pos);
                self.now.speed = 1.0;
                let play = self.now.playing;
                if !play {
                    // Une lecture encore en train de partir ne partira plus.
                    self.launches.fetch_add(1, Ordering::Relaxed);
                }
                match self.direct() {
                    Some(s) => s.send(if play { "play" } else { "pause" }, Value::Null),
                    None => self.remote(if play { "play" } else { "pause" }, Method::PUT, vec![]),
                }
            }
            Action::Next | Action::Previous => {
                self.aim = None;
                let next = matches!(a, Action::Next);
                if next && self.plays_for_real() {
                    self.feats.skipped();
                }
                self.skipped = Some((Instant::now(), !next));
                let here = self.demo || self.direct().is_some();
                self.now.skip(next, here);
                if self.demo {
                    return self.demo_answer();
                }
                match self.direct() {
                    Some(s) => s.send(if next { "skip_next" } else { "skip_prev" }, Value::Null),
                    None => {
                        let device = Some(self.cfg.output.clone()).filter(|_| !self.on_this_pc());
                        let _ = self.skips.send((if next { "next" } else { "previous" }, device));
                        // Sans attendre le prochain passage, qui peut être dans cinq secondes.
                        self.next_poll = Instant::now() + Duration::from_millis(900);
                    }
                }
            }
            Action::Seek(ms) => {
                self.aim = None;
                self.now.anchor(ms as f64);
                match self.direct() {
                    Some(s) => s.send("seek", json!({"position_ms": ms})),
                    None => self.remote("seek", Method::PUT, vec![("position_ms", ms.to_string())]),
                }
            }
            Action::Volume(v, done) => {
                self.now.volume = v;
                self.cfg.volume = v;
                self.hold = Instant::now() + Duration::from_millis(1500);
                if let Some(s) = self.direct() {
                    if done || self.volume_sent.elapsed() > Duration::from_millis(60) {
                        s.send("set_volume", json!({"volume": v}));
                        self.volume_sent = Instant::now();
                    }
                } else if done {
                    self.remote("volume", Method::PUT, vec![("volume_percent", v.to_string())]);
                }
                if done {
                    self.cfg.save();
                }
            }
            Action::Shuffle => {
                self.now.shuffle = !self.now.shuffle;
                let on = self.now.shuffle;
                match self.direct() {
                    Some(s) => s.send("set_shuffle", json!({"enabled": on})),
                    None => {
                        self.remote("shuffle", Method::PUT, vec![("state", on.to_string())]);
                        self.refresh_queue(900);
                    }
                }
            }
            Action::Repeat => {
                self.now.repeat = match self.now.repeat.as_str() { "off" => "context", "context" => "track", _ => "off" }.into();
                let mode = self.now.repeat.clone();
                match self.direct() {
                    // Soloist demande deux commandes, dans cet ordre.
                    Some(s) if mode == "track" => {
                        s.send("set_repeat_context", json!({"enabled": false}));
                        s.send("set_repeat_track", json!({"enabled": true}));
                    }
                    Some(s) => {
                        s.send("set_repeat_track", json!({"enabled": false}));
                        s.send("set_repeat_context", json!({"enabled": mode == "context"}));
                    }
                    None => self.remote("repeat", Method::PUT, vec![("state", mode)]),
                }
            }
            Action::Queue(t) => {
                match self.direct() {
                    Some(s) => s.send("add_to_queue", json!({"uri": t.uri})),
                    None => {
                        self.remote("queue", Method::POST, vec![("uri", t.uri.clone())]);
                        self.refresh_queue(900);
                    }
                }
                self.toast(format!("« {} » est dans la file.", t.name), false);
                fx::start(ctx, fx::key("file"), 1);
                self.now.queue.push(t);
            }
            Action::Like(t, on) => {
                if self.now.track.as_ref().is_some_and(|x| x.uri == t.uri) {
                    self.now.saved = Some(on);
                }
                if on {
                    self.feat("coeur");
                    fx::start(ctx, fx::key("likes"), 1);
                }
                self.pages.remove(&View::Liked);
                self.toast(if on { "Ajouté à tes titres likés." } else { "Retiré de tes titres likés." }, false);
                self.order(move |a| a.set_saved(&t.uri, on));
                if self.view == View::Liked {
                    self.open_page(&View::Liked, true);
                }
            }
            Action::AddTo { playlist, name, uris } => {
                self.just_added.retain(|_, t| t.elapsed() < Duration::from_secs(30));
                self.feat("range");
                self.cfg.recent_lists.retain(|p| *p != playlist);
                self.cfg.recent_lists.insert(0, playlist.clone());
                self.cfg.recent_lists.truncate(12);
                if let [uri] = &uris[..] {
                    if self.already_in(&playlist, uri) {
                        return self.toast(format!("Ce titre est déjà dans « {name} »."), false);
                    }
                    self.just_added.insert((playlist.clone(), uri.clone()), Instant::now());
                }
                if self.demo {
                    if let Some(p) = self.playlists.iter_mut().find(|p| p.id == playlist) {
                        p.total += uris.len() as u32;
                    }
                    fx::start(ctx, fx::key(("ajout", &playlist)), uris.len() as u32);
                    return self.toast(format!("Ajouté à « {name} »."), false);
                }
                self.task(move |a, m| match a.add_to_playlist(&playlist, &uris) {
                    Ok(()) => {
                        m.send(Msg::Added(playlist.clone(), uris.len() as u32));
                        m.send(Msg::Changed(playlist));
                        m.send(Msg::Toast(format!("Ajouté à « {name} ».")));
                    }
                    Err(e) => {
                        m.send(Msg::AddFailed(playlist));
                        m.fail(e);
                    }
                });
            }
            Action::RemoveFrom { playlist, track } => {
                self.just_added.remove(&(playlist.clone(), track.uri.clone()));
                if let Some(p) = self.pages.get_mut(&View::Playlist(playlist.clone())) {
                    // La place à l'écran dépend du tri et du filtre en cours.
                    if let Some(n) = ui::tracks::arrange(&p.tracks, &p.list).iter().position(|&i| p.tracks[i].uri == track.uri) {
                        fx::start(ctx, fx::key("retrait"), n as u32);
                    }
                    p.tracks.retain(|t| t.uri != track.uri);
                }
                self.toast(format!("« {} » est retiré de la playlist.", track.name), false);
                if !self.demo {
                    self.task(move |a, m| if let Err(e) = a.remove_from_playlist(&playlist, &track.uri) {
                        m.fail(e);
                        // On recharge : l'affichage doit redevenir vrai.
                        m.send(Msg::Changed(playlist));
                    });
                }
            }
            Action::MoveTrack { playlist, from, to } => {
                let Some(p) = self.pages.get_mut(&View::Playlist(playlist.clone())) else { return };
                if from == to || from.max(to) >= p.tracks.len() {
                    return;
                }
                let (a, b) = (p.tracks[from].uri.clone(), p.tracks[to].uri.clone());
                let t = p.tracks.remove(from);
                p.tracks.insert(to, t);
                fx::start(ctx, fx::key("deplace"), (from as u32) << 16 | (to as u32 & 0xffff));
                if !self.demo {
                    let _ = self.moves.send((playlist, (from, a), (to, b)));
                }
            }
            Action::Mute => {
                let v = self.now.volume;
                let to = if v == 0 { self.loud.max(5) } else { 0 };
                self.loud = v;
                self.act(Action::Volume(to, true), ctx);
            }
            Action::Library => {
                self.cfg.library_hidden = !self.cfg.library_hidden;
                self.cfg.save();
            }
            Action::MovePlaylist { id, after, before } => {
                self.feat("ordre");
                move_list(&mut self.playlists, &id, after.as_deref(), before.as_deref());
                if !self.demo {
                    self.cfg.playlist_order = self.playlists.iter().map(|p| p.id.clone()).collect();
                    self.cfg.save();
                }
            }
            Action::ResetOrder => {
                self.cfg.playlist_order.clear();
                self.cfg.save();
                self.load_playlists();
            }
            Action::NewPlaylist(uris) => self.new_playlist = Some(NewPlaylist { name: String::new(), uris }),
            Action::Output(id) => {
                let pc = id == "ce-pc";
                self.cfg.output = id.clone();
                self.cfg.save();
                let play = self.now.playing;
                self.hold = Instant::now() + Duration::from_millis(1500);
                self.next_poll = Instant::now() + Duration::from_millis(1600);
                if pc && self.uses_app() {
                    self.with_app(Want::Transfer(play));
                } else if pc {
                    if let Some(s) = &self.solo { s.send("activate", Value::Null) }
                } else {
                    self.order(move |a| a.transfer(&id, play));
                }
            }
            Action::Choice(true) => self.open_choice(),
            Action::Choice(false) => self.close_choice(),
            Action::Player(p) => self.choose_player(p),
            Action::OpenApp => {
                self.app_device = None;
                self.with_app(Want::Nothing);
            }
            Action::Devices => self.ask(|a| a.devices(), Msg::Devices),
            Action::Open(url) => ctx.open_url(egui::OpenUrl::new_tab(url)),
            Action::Copy(t) => {
                ctx.copy_text(t);
                self.toast("Copié.", false);
            }
            Action::Toast(t) => self.toast(t, false),
            Action::Problem(t) => self.toast(t, true),
            Action::Login => {
                let id = self.cfg.client_id.trim().to_owned();
                if id.len() != 32 || !id.chars().all(|c| c.is_ascii_hexdigit()) {
                    self.login_error = Some("Un Client ID contient 32 lettres et chiffres. Copie-le depuis la page de ton app Spotify.".into());
                    return;
                }
                self.cfg.client_id = id.clone();
                self.cfg.save();
                self.login_error = None;
                if let Session::Waiting(old) = &self.session {
                    old.store(true, Ordering::Relaxed);
                }
                let stop = Arc::new(AtomicBool::new(false));
                self.session = Session::Waiting(stop.clone());
                self.login_gen += 1;
                let n = self.login_gen;
                self.task(move |a, m| m.send(Msg::Login(n, auth::login(&a.http, &id, &stop))));
            }
            Action::Setup => {
                if !self.demo {
                    ctx.copy_text(auth::REDIRECT.into());
                }
                self.login_error = None;
                // Notre propre copie arrive à la fin de l'image : `run_setup` l'ignore, ce n'est pas un Client ID.
                self.setup = Some(crate::clipboard::count());
                self.browse(auth::CREATE_PAGE);
            }
            Action::CancelLogin => if let Session::Waiting(s) = &self.session {
                s.store(true, Ordering::Relaxed);
            },
            Action::Logout if self.demo => {
                self.clear_account();
                self.demo = false;
                // La démo ne touche pas à une vraie connexion : on la retrouve.
                self.resume();
            }
            Action::Logout => {
                self.logout(None);
                // L'association et la clé de Soloist appartiennent aussi à ce compte.
                self.cfg.soloist_key_set = false;
                self.cfg.playlist_order.clear();
                self.cfg.save();
                std::thread::spawn(|| {
                    std::thread::sleep(Duration::from_millis(600));
                    soloist::forget();
                });
            }
            Action::Demo => self.enter_demo(),
            Action::Guide(None) => self.guide = None,
            Action::Guide(Some(update)) => {
                self.guide = Some(Guide::new(update && self.solo_build.is_some()));
                self.close_choice();
            }
            Action::GuidePage => {
                if let Some(g) = &mut self.guide {
                    (g.waiting, g.error, g.since) = (true, None, std::time::SystemTime::now());
                }
                self.browse(soloist::DOWNLOAD_PAGE);
            }
            Action::GuideKey(yes) => if let Some(key) = self.guide.as_mut().and_then(|g| g.found.take()).filter(|_| yes) {
                self.act(Action::SoloistKey(key), ctx);
            },
            Action::ShowSpotify => if !self.browse("spotify:") {
                self.toast("L'app Spotify ne s'ouvre pas. Tu peux utiliser celle de ton téléphone.", true);
            },
            Action::SoloistInstall(p) => self.stage_soloist(p, true),
            Action::SoloistPick => {
                let mail = self.mail.clone();
                std::thread::spawn(move || {
                    if let Some(p) = rfd::FileDialog::new().add_filter("Soloist", &["zip", "exe"]).pick_file() {
                        mail.send(Msg::Picked(p));
                    }
                });
            }
            Action::SoloistKey(key) => if let Some(exe) = soloist::find(self.cfg.soloist_path.as_ref()) {
                if let Some(g) = &mut self.guide {
                    g.error = None;
                }
                self.solo = None;
                self.solo_gen += 1;
                self.solo_state = SoloState::Starting;
                self.task(move |_, m| {
                    std::thread::sleep(Duration::from_millis(400));
                    m.send(Msg::SoloKey(soloist::set_key(&exe, &key)));
                });
            },
            Action::SoloistRestart => self.start_soloist(),
            Action::Suggest => self.load_suggestions(),
            Action::VideoStart => self.start_video(),
            Action::VideoStop => if let Some(s) = &self.video.running {
                s.store(true, Ordering::Relaxed);
            },
            Action::VideoPick => {
                if let Some(p) = rfd::FileDialog::new().add_filter("Vidéo ou son", &["mp4", "m4a", "mov", "mp3", "wav", "flac", "ogg", "mkv", "aac"]).pick_file() {
                    self.video.input = p.display().to_string();
                    self.start_video();
                }
            }
            Action::VideoSave => self.save_video(),
            Action::InstallYtdlp => {
                self.then_video = !self.video.input.trim().is_empty() && self.view == View::Video;
                self.install_ytdlp();
            }
            Action::SaveConfig => self.cfg.save(),
            Action::SetTheme(t) => match theme::reward(&t.name).filter(|r| self.feats.best_rank().is_none_or(|b| b < *r)) {
                Some(r) => self.toast(format!("« {} » se débloque au rang {}.", t.name, crate::feats::RANKS[r]), false),
                None => self.set_theme(t, ctx),
            },
            // Une transformation à la fois.
            Action::Mini | Action::ShowWindow if self.morph.is_some() || self.waiting_shot.is_some() => {}
            Action::Mini if self.mini => self.act(Action::MiniClose, ctx),
            Action::Mini if !self.cfg.capsule_on => self.toast("La capsule est désactivée. Tu peux la rallumer dans Paramètres, Capsule.", false),
            Action::Full(true) => {
                if self.now.track.is_none() {
                    return self.toast("Choisis d'abord un titre.", false);
                }
                self.scene.enter();
                self.refresh_queue(0);
            }
            Action::Full(false) => self.scene.open = false,
            Action::Discord(on) => {
                self.cfg.discord = on;
                self.discord_wait = None;
                self.cfg.save();
            }
            Action::DiscordPage => {
                self.discord_wait = Some(crate::clipboard::count());
                if !self.browse(crate::discord::PAGE) {
                    self.toast(format!("Le navigateur ne s'ouvre pas. Va sur {}", crate::discord::PAGE), true);
                }
            }
            Action::UpdateCheck => {
                self.update_asked = true;
                self.look_for_update();
            }
            Action::UpdateGet => {
                use crate::update::State::*;
                if let (Ready(tag), Some(repo)) = (self.update.clone(), crate::update::repo()) {
                    self.update_asked = true;
                    self.update = Getting(tag.clone());
                    self.task(move |_, m| {
                        // Le programme reçu demande à celui-ci de se fermer, prend sa place et s'ouvre.
                        if let Err(e) = crate::update::get(&repo, &tag).and_then(|exe| std::process::Command::new(exe).spawn().map(drop).map_err(|e| format!("La nouvelle version ne s'ouvre pas : {e}"))) {
                            m.send(Msg::Update(Failed(e)));
                        }
                    });
                }
            }
            Action::DiscordForget => {
                self.cfg.discord_id.clear();
                self.act(Action::Discord(false), ctx);
            }
            Action::Mini => {
                // La grande fenêtre se range à l'image suivante, une fois la petite affichée.
                self.mini = true;
                (self.mini_ready, self.mini_frames) = (false, 0);
                self.mini_start = Some(ui::island::prepare(self, ctx));
                if self.th.animation > 0.0 && !self.hidden && self.big.is_some() {
                    if self.minimized {
                        self.start_morph(ctx, true);
                    } else {
                        self.waiting_shot = Some(Instant::now());
                        self.take_shot(ctx);
                    }
                }
            }
            Action::MiniClose => {
                self.mini = false;
                (self.morph, self.waiting_shot) = (None, None);
                ui::mini::cloak_titled(ui::island::TITLE);
                ui::mini::cloak_titled(ui::passage::TITLE);
                self.cfg.save();
                // Sans icône près de l'horloge, il ne resterait aucun moyen de revenir.
                if self.tray.is_none() {
                    self.show_window(ctx);
                }
            }
            Action::ShowWindow => {
                let from_mini = self.mini && self.mini_opened && self.th.animation > 0.0 && self.big.is_some();
                self.mini = false;
                if from_mini {
                    self.start_morph(ctx, false);
                } else {
                    self.show_window(ctx);
                }
            }
            Action::Quit => {
                self.quitting = true;
                ctx.send_viewport_cmd_to(egui::ViewportId::ROOT, egui::ViewportCommand::Close);
            }
        }
    }
    /// Photographie la fenêtre, pour que l'animation parte de ce qui est vraiment à l'écran.
    fn take_shot(&mut self, ctx: &egui::Context) {
        self.shot_asked = Instant::now();
        let mail = self.mail.clone();
        let f = move |img| mail.send(Msg::Snapshot(img));
        ctx.send_viewport_cmd_to(egui::ViewportId::ROOT, egui::ViewportCommand::Screenshot(egui::ScreenshotCallback::new(f)));
        ctx.request_repaint_of(egui::ViewportId::ROOT);
    }
    fn start_morph(&mut self, ctx: &egui::Context, shrink: bool) {
        self.waiting_shot = None;
        let Some(big) = self.big else { return };
        let ppp = ctx.pixels_per_point();
        // Au retour, l'îlot est souvent ouvert : on part de sa taille du moment.
        let small = self.island.on_screen(ppp);
        self.morph = Some(Morph { shrink, big, small, started: None, asked: Instant::now(), after: 0, frames: 0, ready: false });
        ctx.request_repaint_of(egui::ViewportId::ROOT);
    }
    /// Dévoile la grande fenêtre une fois redessinée. `drawn` : elle vient de l'être.
    fn uncover(&mut self, ctx: &egui::Context, drawn: bool) {
        let Some((since, frames)) = &mut self.covered else { return };
        *frames += u8::from(drawn);
        // Le délai garantit qu'elle ne reste jamais invisible, même si rien ne se dessine.
        if *frames >= 3 || since.elapsed() > Duration::from_millis(400) {
            self.covered = None;
            ui::mini::cloak(self.hwnd, false);
        }
        ctx.request_repaint_of(egui::ViewportId::ROOT);
    }
    /// Une image par passage dans `ui`, dans l'ordre : passage, puis vraie fenêtre dessous, puis fin.
    fn run_windows(&mut self, ctx: &egui::Context) {
        if self.waiting_shot.is_some_and(|t| t.elapsed() > Duration::from_millis(250)) {
            // L'image n'arrive pas : on n'attend pas plus.
            self.start_morph(ctx, true);
        }
        let speed = self.th.animation;
        let (shrink, begun, arrived) = self.morph.as_ref().map_or((false, true, true), |m| (m.shrink, m.started.is_some(), m.arrived(speed)));
        // Au retour, le mini-lecteur reste jusqu'à ce que la carte soit posée dessus.
        let show_mini = if self.morph.is_some() { if shrink { arrived } else { !begun } } else { self.mini && self.waiting_shot.is_none() };
        if show_mini {
            ui::island::show(self, ctx);
        }
        if self.morph.is_some() && !shrink && begun {
            ui::mini::cloak_titled(ui::island::TITLE);
        }
        if self.morph.is_some() {
            // Une image vieille de plus de 20 s ne ressemble plus à la fenêtre ; au retour, elle suffit.
            let shot = self.shot.as_ref().filter(|(_, t)| !shrink || t.elapsed() < Duration::from_secs(20)).map(|s| s.0.clone());
            ui::passage::show(self, ctx, shot.as_ref());
        }
        ui::veille::show(self, ctx);
        if self.morph.as_ref().is_some_and(|m| m.started.is_none()) || (show_mini && !self.mini_ready) {
            // La petite fenêtre se prépare cachée : sans cette demande, plus rien ne dessinerait la suite.
            ctx.send_viewport_cmd_to(egui::ViewportId::ROOT, egui::ViewportCommand::RequestPaintWhileHidden);
        }
        // La carte doit être visible avant que la grande fenêtre disparaisse.
        let covered = self.morph.as_ref().map_or(self.mini_ready, |m| m.started.is_some());
        let leaving = covered && self.mini && !self.mini_opened && self.waiting_shot.is_none();
        if leaving && !self.hidden && !self.minimized {
            self.hide_window(ctx);
        }
        self.mini_opened = covered && self.mini && self.waiting_shot.is_none();
        if arrived && self.morph.is_some() {
            let after = self.morph.as_mut().map_or(0, |m| { m.after += 1; m.after });
            if !shrink && after == 1 {
                self.show_window(ctx);
            }
            // Quelques images de plus : la vraie fenêtre est prête avant que la carte disparaisse.
            if after > 4 && self.covered.is_none() && (!shrink || self.mini_ready) {
                ui::mini::cloak_titled(ui::passage::TITLE);
                self.morph = None;
                if !shrink {
                    self.shot = None;
                }
            }
        }
    }
    /// Coupe le fondu de Windows à la fermeture : la carte est déjà à la place de la fenêtre.
    #[cfg(windows)]
    fn set_quick_hide(&mut self) {
        use windows_sys::Win32::Graphics::Dwm::*;
        // L'animation de Windows gênerait celle vers la capsule ; pour agrandir ou rétablir, elle est la bienvenue.
        let growing = self.grow.is_some_and(|t| t.elapsed() < Duration::from_millis(700));
        let on = self.cfg.mini_auto && self.cfg.capsule_on && self.th.animation > 0.0 && !growing;
        if self.hwnd != 0 && self.quick_hide != Some(on) {
            if self.quick_hide.is_none() {
                // Sans la barre de Windows, les coins arrondis se demandent.
                let v: i32 = DWMWCP_ROUND;
                // SAFETY : comme ci-dessous.
                unsafe { DwmSetWindowAttribute(self.hwnd as _, DWMWA_WINDOW_CORNER_PREFERENCE as u32, (&raw const v).cast(), 4) };
            }
            self.quick_hide = Some(on);
            let v: i32 = on.into();
            // SAFETY : la fenêtre vit autant que l'app ; valeur et taille correspondent à l'attribut.
            unsafe { DwmSetWindowAttribute(self.hwnd as _, DWMWA_TRANSITIONS_FORCEDISABLED as u32, (&raw const v).cast(), 4) };
        }
    }
    #[cfg(not(windows))]
    fn set_quick_hide(&mut self) {}
    /// Agrandit la fenêtre, ou lui rend sa taille, avec l'animation de Windows.
    pub fn enlarge(&mut self, ctx: &egui::Context, big: bool) {
        self.let_grow(ctx);
        ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(big));
    }
    /// À appeler juste avant un geste qui peut agrandir la fenêtre, comme la glisser vers le haut de l'écran.
    pub fn let_grow(&mut self, ctx: &egui::Context) {
        self.grow = Some(Instant::now());
        self.set_quick_hide();
        ctx.request_repaint_after(Duration::from_millis(750));
    }
    /// Garde la place de la fenêtre, et une image récente quand la souris part vers la barre de titre.
    fn watch_window(&mut self, ctx: &egui::Context) {
        #[cfg(windows)]
        if self.grow.is_some() && unsafe { windows_sys::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState(1) } < 0 {
            // Le bouton est encore tenu : le geste n'est pas fini.
            self.grow = Some(Instant::now());
            ctx.request_repaint_after(Duration::from_millis(750));
        }
        self.set_quick_hide();
        let ppp = ctx.pixels_per_point();
        let (rect, leaving) = ctx.input(|i| (i.viewport().inner_rect, i.events.iter().any(|e| matches!(e, egui::Event::PointerGone))));
        if let Some(r) = rect.filter(|r| r.width() > 100.0 && r.height() > 100.0) {
            self.big = Some(r * ppp);
        }
        let leaving = leaving | std::mem::take(&mut self.leaving_soon);
        if leaving && self.wants_auto_mini() && self.th.animation > 0.0 && self.shot_asked.elapsed() > Duration::from_secs(2) {
            self.take_shot(ctx);
        }
    }
    /// Range la fenêtre près de l'horloge, ou la réduit si l'icône manque.
    fn hide_window(&mut self, ctx: &egui::Context) {
        let cmd = if self.tray.is_some() { egui::ViewportCommand::Visible(false) } else { egui::ViewportCommand::Minimized(true) };
        self.hidden = self.tray.is_some();
        ctx.send_viewport_cmd_to(egui::ViewportId::ROOT, cmd);
    }
    fn show_window(&mut self, ctx: &egui::Context) {
        if self.hidden || self.minimized {
            ui::mini::cloak(self.hwnd, true);
            self.covered = Some((Instant::now(), 0));
        }
        self.hidden = false;
        for c in [egui::ViewportCommand::Visible(true), egui::ViewportCommand::Minimized(false), egui::ViewportCommand::Focus] {
            ctx.send_viewport_cmd_to(egui::ViewportId::ROOT, c);
        }
        ctx.request_repaint_of(egui::ViewportId::ROOT);
    }
    fn wants_auto_mini(&self) -> bool {
        self.cfg.capsule_on && self.cfg.mini_auto && matches!(self.session, Session::In) && self.now.track.is_some()
    }
    /// Réduire ouvre le mini-lecteur, revenir le ferme. La fenêtre reste dans la barre des tâches.
    fn follow_minimize(&mut self, ctx: &egui::Context) {
        let now = !self.hidden && ctx.input(|i| i.viewport().minimized == Some(true));
        if now != self.minimized {
            self.minimized = now;
            if now && self.wants_auto_mini() && !self.mini {
                self.act(Action::Mini, ctx);
            } else if !now && !self.hidden && self.mini {
                self.act(Action::MiniClose, ctx);
            }
        }
        if self.mini && !self.mini_opened || self.veille.on() && !self.veille.ready() {
            // Fenêtre cachée ou réduite : sans cette demande, `ui` ne tournerait pas et rien ne s'ouvrirait.
            ctx.send_viewport_cmd_to(egui::ViewportId::ROOT, egui::ViewportCommand::RequestPaintWhileHidden);
            ctx.request_repaint_of(egui::ViewportId::ROOT);
        }
    }
    /// La croix de la fenêtre quitte Waves, sauf si l'utilisateur préfère garder la musique.
    fn on_close(&mut self, ctx: &egui::Context) {
        // Sans compte ou sans icône, il n'y aurait rien à garder ou aucun moyen de revenir.
        let useful = matches!(self.session, Session::In) && self.tray.is_some();
        if self.cfg.close_hides && useful && !self.quitting {
            ctx.send_viewport_cmd_to(egui::ViewportId::ROOT, egui::ViewportCommand::CancelClose);
            self.hide_window(ctx);
        }
    }
    pub fn problem(&self) -> Option<&str> {
        self.toasts.iter().rev().find(|t| t.bad && t.since.elapsed() < Duration::from_secs(6)).map(|t| t.text.as_str())
    }
    fn remote(&mut self, command: &'static str, method: Method, mut query: Vec<(&'static str, String)>) {
        if command == "play" && self.on_this_pc() && self.uses_app() {
            return self.with_app(Want::Resume);
        }
        let here = self.on_this_pc();
        if !here {
            query.push(("device_id", self.cfg.output.clone()));
        }
        if self.demo {
            return;
        }
        self.task(move |a, m| match a.player(method, command, &query.iter().map(|(k, v)| (*k, v.as_str())).collect::<Vec<_>>()) {
            Ok(()) => {}
            Err(ApiError::NoDevice) if here => m.send(Msg::NoPlace(command)),
            Err(e) => m.fail(e),
        });
    }
    fn logout(&mut self, reason: Option<String>) {
        auth::forget();
        self.api.set_session("", None);
        self.solo = None;
        self.solo_active = false;
        self.solo_state = SoloState::Missing;
        self.clear_account();
        self.login_error = reason;
    }
    fn clear_account(&mut self) {
        self.session = Session::Out;
        // Règle de Spotify : on n'affiche ni ne garde rien du compte après la déconnexion.
        (self.playlists, self.albums, self.home, self.me) = Default::default();
        self.pages.clear();
        self.shot = None;
        self.search = Default::default();
        self.suggest = Default::default();
        self.video.rows.clear();
        self.now.track = None;
        self.now = Now::new(self.cfg.volume);
        self.asked_details.clear();
        self.recap = Default::default();
        self.stats.save();
        self.stats = crate::stats::Stats::load();
        self.feats.save();
        self.feats = crate::feats::Feats::load();
        self.feats.adopt(&self.stats.days(crate::feats::DAILY));
        self.close_choice();
        self.guide = None;
        (self.app_state, self.app_device) = (AppState::Closed, None);
        self.now.playing = false;
        (self.view, self.back, self.forward) = (View::Home, vec![], vec![]);
    }

    pub fn set_theme(&mut self, t: Theme, ctx: &egui::Context) {
        if t.font != self.theme_to.font {
            ctx.set_fonts(theme::fonts(&t.font));
        }
        let renamed = self.cfg.theme != t.name;
        self.cfg.theme = t.name.clone();
        self.theme_from = self.th.clone();
        self.theme_to = self.dress(t.clone());
        self.theme_since = Some(Instant::now());
        self.editor.draft = t;
        if renamed {
            self.cfg.save();
        }
    }
    fn save_theme(&mut self) {
        if let Some((t, _)) = self.editor.unsaved.take() {
            if let Err(e) = theme::save(&t) {
                self.toast(format!("Thème non enregistré : {e}"), true);
            }
        }
    }
    fn animate_theme(&mut self, ctx: &egui::Context) {
        let Some(since) = self.theme_since else { return };
        let len = 0.28 * self.theme_to.animation;
        let t = if len <= 0.0 { 1.0 } else { (since.elapsed().as_secs_f32() / len).min(1.0) };
        self.th = if t >= 1.0 { self.theme_to.clone() } else { self.theme_from.mix(&self.theme_to, egui::emath::easing::cubic_out(t)) };
        if t >= 1.0 {
            self.theme_since = None;
        }
        self.th.apply(ctx);
        ctx.request_repaint();
    }

    fn start_video(&mut self) {
        if self.video.running.is_some() || self.video.input.trim().is_empty() {
            return;
        }
        let input = self.video.input.trim().to_owned();
        self.counter += 1;
        let g = self.counter;
        let cancel = Arc::new(AtomicBool::new(false));
        let keep = (std::mem::take(&mut self.video.input), std::mem::take(&mut self.video.target));
        self.video = VideoState { input: keep.0, target: keep.1, running: Some(cancel.clone()), info: None, progress: 0.0, step: "Démarrage…".into(), rows: vec![], error: None, finished: false, name: String::new(), saving: false, saved: None, source: input.clone(), generation: g };
        if self.demo {
            self.video.running = None;
            self.video.finished = true;
            self.video.info = Some(("Road trip sur la côte, jour 3".into(), "Camille en vadrouille".into(), 754.0));
            self.video.name = "Musiques de « Road trip sur la côte, jour 3 »".into();
            self.video.rows = crate::demo::rows();
            return;
        }
        self.ytdlp = video::find_ytdlp(self.cfg.ytdlp_path.as_ref());
        let job = video::Job { input, ytdlp: self.ytdlp.clone(), precision: self.cfg.video_precision, cancel, api: self.api.clone() };
        let mail = self.mail.clone();
        std::thread::spawn(move || video::run(job, move |e| mail.send(Msg::Video(g, e))));
    }
    fn on_video(&mut self, e: video::Event) {
        let v = &mut self.video;
        match e {
            video::Event::Info { title, author, seconds } => {
                v.name = format!("Musiques de « {} »", title.chars().take(75).collect::<String>());
                v.info = Some((title, author, seconds));
            }
            // Trois écoutes en parallèle : la barre ne doit pas reculer.
            video::Event::Progress(p, step) => (v.progress, v.step) = (v.progress.max(p), step),
            video::Event::Row(r) => {
                v.rows.push(r);
                v.rows.sort_by(|a, b| a.found.at.unwrap_or(-1.0).total_cmp(&b.found.at.unwrap_or(-1.0)));
            }
            video::Event::Hit(k) => if let Some(r) = v.rows.iter_mut().find(|r| video::key(&r.found.artist, &r.found.title) == k) {
                r.hits += 1;
            },
            video::Event::Done(r) => {
                v.running = None;
                v.finished = true;
                v.error = r.err();
                let auto = self.cfg.video_auto_create && v.error.is_none() && v.rows.iter().any(|r| r.keep && !r.matches.is_empty());
                if auto {
                    self.save_video();
                }
            }
        }
    }
    fn save_video(&mut self) {
        let mut seen = std::collections::HashSet::new();
        let uris: Vec<String> = self.video.rows.iter().filter(|r| r.keep).filter_map(|r| r.matches.get(r.chosen)).map(|t| t.uri.clone()).filter(|u| seen.insert(u.clone())).collect();
        if uris.is_empty() || self.video.saving {
            return;
        }
        if self.demo {
            self.video.saved = Some(("demo6".into(), "Musiques de vidéos".into()));
            return;
        }
        self.video.saving = true;
        let name = if self.video.name.trim().is_empty() { "Musiques de vidéos".to_string() } else { self.video.name.trim().to_owned() };
        let target = self.playlists.iter().find(|p| p.id == self.video.target).map(|p| (p.id.clone(), p.name.clone()));
        let source = if video::is_link(&self.video.source) { format!("Trouvées par Waves dans {}", self.video.source) } else { "Trouvées par Waves dans un fichier.".into() };
        self.task(move |a, m| {
            let r = (|| {
                let (id, name, uris) = match target {
                    Some((id, name)) => {
                        // Pas de doublon dans une playlist qui existe déjà.
                        let mut have = std::collections::HashSet::new();
                        a.paged_tracks(&format!("/playlists/{id}/items"), 100, |t, _| {
                            have.extend(t.into_iter().map(|t| t.uri));
                            true
                        })?;
                        (id, name, uris.into_iter().filter(|u| !have.contains(u)).collect::<Vec<_>>())
                    }
                    None => {
                        let p = a.create_playlist(&name, &source)?;
                        let out = (p.id.clone(), p.name.clone(), uris);
                        m.send(Msg::Created(p));
                        out
                    }
                };
                a.add_to_playlist(&id, &uris)?;
                Ok((id, name, uris.len()))
            })();
            m.send(Msg::VideoSaved(r));
        });
    }
    /// Ouvre winget dans une fenêtre visible : l'utilisateur voit et accepte lui-même.
    fn install_ytdlp(&mut self) {
        if !std::mem::replace(&mut self.installing_ytdlp, true) {
            self.task(|_, m| m.send(Msg::Installed(crate::winget::YTDLP, crate::winget::install(crate::winget::YTDLP))));
        }
    }
    fn on_installed(&mut self, what: &str, r: Result<(), String>) {
        if what == crate::winget::YTDLP {
            self.installing_ytdlp = false;
            self.ytdlp = video::find_ytdlp(self.cfg.ytdlp_path.as_ref());
            let go = std::mem::take(&mut self.then_video);
            match r {
                _ if self.ytdlp.is_some() => {
                    self.toast("yt-dlp est installé.", false);
                    if go {
                        self.start_video();
                    }
                }
                Err(e) => self.toast(format!("yt-dlp : {e}"), true),
                Ok(()) => self.toast("yt-dlp est installé. Relance Waves pour l'utiliser.", false),
            }
            return;
        }
        match r {
            _ if player_app::find().is_some() => {
                self.app_state = AppState::Login;
                self.open_app(Want::Nothing, true);
            }
            r => self.on_app(Err(r.err().unwrap_or_else(|| "L'app Spotify est introuvable après son installation.".into()))),
        }
    }
    fn pump(&mut self) {
        while let Ok(m) = self.rx.try_recv() {
            self.on(m);
        }
    }
    fn failed(&mut self, e: ApiError) {
        match e {
            ApiError::LoggedOut => self.logout(Some(e.to_string())),
            // Au démarrage de Windows, le réseau arrive souvent après Waves.
            ApiError::Net if self.me.id.is_empty() && matches!(self.session, Session::In) => {
                if self.retry.is_none() {
                    self.retry = Some(Instant::now() + Duration::from_secs(6));
                    if self.born.elapsed() > Duration::from_secs(60) {
                        self.toast(e.to_string(), true);
                    }
                }
            }
            e => self.toast(e.to_string(), true),
        }
    }
    fn on(&mut self, m: Msg) {
        // Ces demandes valent aussi sans compte connecté.
        match m {
            Msg::Relaunched => return self.acts.push(Action::ShowWindow),
            Msg::Leave => return self.acts.push(Action::Quit),
            Msg::Found(r) => return self.on_found(r),
            Msg::News => {
                // À la seconde, si une recherche n'est pas déjà en route.
                self.next_update = Instant::now();
                return;
            }
            Msg::Update(s) => {
                // Une recherche faite toute seule échoue en silence : Paramètres le dit.
                if let (crate::update::State::Failed(e), true) = (&s, std::mem::take(&mut self.update_asked)) {
                    self.toast(e.clone(), true);
                }
                self.update = s;
                return;
            }
            Msg::Tray(Click::Open) => return self.acts.push(Action::ShowWindow),
            Msg::Tray(Click::Quit) => return self.acts.push(Action::Quit),
            _ => {}
        }
        // Une réponse arrivée après la déconnexion ne doit pas remplir l'écran.
        #[cfg(feature = "capture")]
        if let Msg::Essai(a) = m {
            return self.acts.push(a);
        }
        if !matches!(self.session, Session::In) && !matches!(m, Msg::Login(..)) {
            return;
        }
        match m {
            // Une tentative remplacée par une autre n'a plus rien à dire.
            Msg::Login(n, _) if n != self.login_gen => {}
            Msg::Login(_, Ok(t)) => {
                self.setup = None;
                if let Err(e) = auth::save_refresh(&t.refresh) {
                    self.toast(format!("Connecté, mais Windows n'a pas pu retenir la connexion : {e}"), true);
                }
                self.api.set_session(&self.cfg.client_id, Some(t));
                self.enter();
                let ctx = self.mail.ctx.clone();
                self.call_back(&ctx);
            }
            Msg::Login(_, Err(e)) => {
                self.session = Session::Out;
                self.login_error = Some(e).filter(|e| !e.is_empty());
            }
            Msg::Me(Ok(me)) => self.me = me,
            Msg::Playlists(r) => {
                self.playlists_loading = false;
                match r { Ok(mut p) => {
                    sort_lists(&mut p, &self.cfg.playlist_order);
                    self.playlists = p;
                }
                Err(e) => self.failed(e) }
            }
            Msg::Recent(Ok(t)) => self.home.recent = t,
            Msg::Top(Ok(t)) => self.home.top = t,
            Msg::Tops(i, Ok(t)) => self.recap.tops[i] = Some(t),
            Msg::Tops(i, Err(e)) => {
                (self.recap.asked[i], self.recap.tops[i]) = (true, Some(Default::default()));
                self.failed(e);
            }
            Msg::TopArtists(Ok(t)) => self.home.artists = t,
            Msg::Albums(Ok(a)) => self.albums = a,
            Msg::Devices(Ok(d)) => self.devices = d,
            Msg::Me(Err(e)) | Msg::Recent(Err(e)) | Msg::Top(Err(e)) | Msg::TopArtists(Err(e)) | Msg::Albums(Err(e)) | Msg::Devices(Err(e)) => self.failed(e),
            Msg::Head(v, g, h) => if let Some(p) = self.pages.get_mut(&v).filter(|p| p.generation == g) {
                p.head = h;
            },
            Msg::Tracks(v, g, t, last) => if let Some(p) = self.pages.get_mut(&v).filter(|p| p.generation == g) {
                p.tracks.extend(t);
                if last {
                    (p.loading, p.loaded) = (false, Some(Instant::now()));
                }
            },
            Msg::PageError(v, g, e) => {
                if e == ApiError::LoggedOut {
                    return self.failed(e);
                }
                if let Some(p) = self.pages.get_mut(&v).filter(|p| p.generation == g) {
                    (p.loading, p.error) = (false, Some(e.to_string()));
                }
            }
            Msg::Search(q, r) => if q == self.search.sent {
                self.search.loading = false;
                match r {
                    Ok(r) => (self.search.result, self.search.error) = (Some(r), None),
                    Err(ApiError::LoggedOut) => self.failed(ApiError::LoggedOut),
                    Err(e) => self.search.error = Some(e.to_string()),
                }
            },
            Msg::Suggest(g, r) => if g == self.suggest.generation {
                if r.is_ok() {
                    fx::start(&self.mail.ctx, fx::key("suggestions"), 0);
                }
                let st = &mut self.suggest;
                st.loading = false;
                match r {
                    // L'ancienne liste reste en place jusqu'ici, puis change d'un coup.
                    Ok(list) => (st.list, st.made, st.error, st.next) = (list, Some(Instant::now()), None, Some(Instant::now() + SUGGEST_EVERY)),
                    Err(ApiError::LoggedOut) => self.failed(ApiError::LoggedOut),
                    Err(e) => (st.error, st.next) = (Some(e.to_string()), Some(Instant::now() + Duration::from_secs(600))),
                }
            },
            Msg::Solo(g, e) if g == self.solo_gen => self.on_solo(e),
            Msg::Solo(..) => {}
            Msg::Picked(p) => self.acts.push(Action::SoloistInstall(p)),
            Msg::SoloBuild(b) => {
                // Une version expirée peut refuser de répondre : on garde ce qu'on savait.
                self.solo_build = b.or(self.solo_build.take());
                self.remind();
            }
            Msg::SoloStaged(Ok(())) => {
                if self.solo_active && self.now.playing {
                    self.resume = Resume::new(&self.now);
                    let ms = self.now.position() as f64;
                    self.now.playing = false;
                    self.now.anchor(ms);
                }
                // Il faut arrêter l'ancien pour pouvoir le remplacer.
                self.solo = None;
                self.solo_gen += 1;
                self.solo_state = SoloState::Starting;
                self.task(|_, m| m.send(Msg::SoloInstalled(soloist::commit())));
            }
            Msg::SoloStaged(Err((e, show))) => if let Some(g) = &mut self.guide {
                (g.busy, g.error) = (false, show.then_some(e));
            } else if show {
                self.toast(e, true);
            },
            Msg::SoloInstalled(Ok(p)) => {
                if let Some(g) = &mut self.guide {
                    (g.busy, g.installed, g.error) = (false, true, None);
                }
                self.solo_build = None;
                self.cfg.soloist_path = Some(p);
                self.cfg.save();
                self.start_soloist();
            }
            Msg::SoloKey(Ok(())) => {
                self.cfg.soloist_key_set = true;
                self.cfg.save();
                self.solo_key.clear();
                self.start_soloist();
            }
            Msg::SoloInstalled(Err(e)) | Msg::SoloKey(Err(e)) => {
                self.start_soloist();
                match &mut self.guide {
                    Some(g) => (g.busy, g.error) = (false, Some(e)),
                    None => self.toast(e, true),
                }
            }
            Msg::Remote(Ok(r)) => self.on_remote(r),
            Msg::Remote(Err(ApiError::LoggedOut)) | Msg::LoggedOut => self.failed(ApiError::LoggedOut),
            // Une lecture d'état ratée n'a pas besoin d'un message ; on espace les suivantes.
            Msg::Remote(Err(_)) => self.next_poll = Instant::now() + Duration::from_secs(60),
            Msg::Queue(current, q) => self.on_queue(current, q, None),
            Msg::Skipped => self.now.sent(),
            Msg::Moved(id) => if self.now.context.as_deref().is_some_and(|c| c.ends_with(&id)) {
                // La suite à jouer vient de changer.
                self.refresh_queue(1200);
            },
            #[cfg(feature = "capture")]
            Msg::Touche(e) => self.typed.push(e),
            // Le lecteur s'est réveillé entre-temps : il dira lui-même où il en est.
            Msg::NoPlace(_) if self.solo_active => if let Some(s) = self.direct() {
                s.send("get_state", Value::Null);
            },
            Msg::NoPlace("play" | "next" | "previous") if self.now.track.is_some() => self.take_up(None),
            Msg::NoPlace("pause" | "seek" | "volume") if self.now.track.is_some() => self.rest(self.now.position()),
            Msg::NoPlace(_) => self.failed(ApiError::NoDevice),
            Msg::Unplayed(e, ms) => {
                if let Some(s) = self.direct() {
                    // L'ancien titre joue peut-être encore.
                    s.send("get_state", Value::Null);
                } else {
                    self.rest(ms);
                }
                match e {
                    ApiError::NoDevice => self.toast("Le lecteur de Waves ne répond pas encore. Appuie de nouveau sur lecture.", true),
                    e => self.failed(e),
                }
            }
            Msg::App(r) => self.on_app(r),
            Msg::Installed(what, r) => self.on_installed(what, r),
            Msg::Usage(u) => {
                self.usage = u;
                if !self.demo {
                    self.cfg.soloist_mb = u.soloist.map(|x| x.ram_mb).or(self.cfg.soloist_mb);
                    self.cfg.app_mb = u.app.map(|x| x.ram_mb).or(self.cfg.app_mb);
                }
            }
            Msg::Saved(uri, s) => if self.now.track.as_ref().is_some_and(|t| t.uri == uri) {
                self.now.saved = Some(s);
            },
            Msg::FullTrack(t) => self.now.fill(&t),
            Msg::Video(g, e) => if g == self.video.generation {
                self.on_video(e);
            },
            Msg::VideoSaved(r) => {
                self.video.saving = false;
                match r {
                    Ok((id, name, n)) => {
                        self.pages.remove(&View::Playlist(id.clone()));
                        self.toast(match n { 0 => format!("Tout était déjà dans « {name} »."), 1 => format!("1 titre ajouté à « {name} »."), n => format!("{n} titres ajoutés à « {name} ».") }, false);
                        if n > 0 {
                            self.feat("detective");
                            fx::start(&self.mail.ctx, fx::key(("ajout", &id)), n as u32);
                        }
                        self.video.saved = Some((id, name));
                        self.load_playlists();
                    }
                    Err(e) => self.failed(e),
                }
            }
            Msg::Added(id, n) => fx::start(&self.mail.ctx, fx::key(("ajout", &id)), n),
            Msg::AddFailed(id) => self.just_added.retain(|(p, _), _| *p != id),
            Msg::Created(p) => {
                self.playlists.insert(0, p);
                self.feat("creer");
            }
            Msg::Changed(id) => {
                let v = View::Playlist(id);
                self.pages.remove(&v);
                if self.view == v {
                    self.open_page(&v, true);
                }
                self.load_playlists();
            }
            Msg::Tray(c) => self.acts.extend(match c {
                Click::Mini if self.mini => None,
                Click::Mini => Some(Action::Mini),
                Click::Toggle => Some(Action::Toggle),
                Click::Next => Some(Action::Next),
                Click::Previous => Some(Action::Previous),
                Click::Open | Click::Quit => None,
            }),
            Msg::Snapshot(img) => {
                let o = egui::TextureOptions { mipmap_mode: Some(egui::TextureFilter::Linear), ..egui::TextureOptions::LINEAR };
                self.shot = Some((self.mail.ctx.load_texture("fenetre", img, o), Instant::now()));
                if self.waiting_shot.is_some() {
                    let ctx = self.mail.ctx.clone();
                    self.start_morph(&ctx, true);
                }
            }
            Msg::Relaunched | Msg::Leave | Msg::Update(_) | Msg::Found(_) | Msg::News => {}
            #[cfg(feature = "capture")]
            Msg::Essai(_) => {}
            #[cfg(feature = "capture")]
            Msg::Etat(s, update, days) => {
                self.solo_state = s;
                self.solo_build = (days > 0).then(|| Build { version: "2.1.0.3".into(), made: soloist::now() + days * 86400 - soloist::LIFE });
                self.guide = Some(Guide::new(update));
                // 5 ou 12 jours : le rappel seul, sans l'assistant.
                if days % 7 == 5 {
                    self.guide = None;
                }
                self.remind();
            }
            #[cfg(feature = "capture")]
            Msg::Copie => if let Some(g) = &mut self.guide {
                g.found = Some("essai".repeat(8));
            },
            #[cfg(feature = "capture")]
            Msg::Sortir => self.session = Session::Out,
            #[cfg(feature = "capture")]
            Msg::EtatApp(x) => {
                (self.cfg.player, self.app_state) = (Some(Player::App), x);
                self.go(View::Settings);
            }
            #[cfg(feature = "capture")]
            Msg::Rangs => self.feats.pretend(29.9995, 420),
            #[cfg(feature = "capture")]
            Msg::Ouverture => self.opening.wanted = true,
            #[cfg(feature = "capture")]
            Msg::Fonds(p) => { self.feats.pretend_prestige(p); self.editor.tab = 3; self.acts.push(Action::Go(View::Themes)); }
            #[cfg(feature = "capture")]
            Msg::Galerie => { self.editor.tab = 2; self.acts.push(Action::Go(View::Themes)); }
            #[cfg(feature = "capture")]
            Msg::Lien(t) => {
                self.search.text = t;
                self.search_changed();
            }
            #[cfg(feature = "capture")]
            Msg::Dit(t) => self.on_track(t),
            Msg::Pad(d) => self.on_pad(d),
            Msg::Back(Err(e)) => self.toast(e, true),
            Msg::Back(Ok(n)) => {
                self.posters = Default::default();
                let ctx = self.mail.ctx.clone();
                self.pick_back(ui::backs::Pick::File(n), &ctx);
                self.toast("Ton fond est en place.", false);
            }
            Msg::Toast(t) => self.toast(t, false),
            Msg::Problem(t) => self.toast(t, true),
            Msg::Media(e) => {
                use souvlaki::{MediaControlEvent as E, SeekDirection as D};
                let playing = self.now.playing;
                let step = |now: &Now, d: D, ms: u64| match d { D::Forward => now.position() + ms, D::Backward => now.position().saturating_sub(ms) };
                self.acts.extend(match e {
                    E::Toggle => Some(Action::Toggle),
                    E::Play if !playing => Some(Action::Toggle),
                    E::Pause | E::Stop if playing => Some(Action::Toggle),
                    E::Next => Some(Action::Next),
                    E::Previous => Some(Action::Previous),
                    E::SetPosition(p) => Some(Action::Seek(p.0.as_millis() as u64)),
                    E::Seek(d) => Some(Action::Seek(step(&self.now, d, 10_000))),
                    E::SeekBy(d, by) => Some(Action::Seek(step(&self.now, d, by.as_millis() as u64))),
                    _ => None,
                });
            }
        }
    }
    fn on_solo(&mut self, e: soloist::Event) {
        use soloist::Event as E;
        if self.held {
            match &e {
                // La musique est partie d'ailleurs, par exemple du téléphone : elle passe avant le souvenir.
                // Fermé brusquement la dernière fois, Soloist peut se croire encore en lecture sans jouer : la réponse de Spotify tranche.
                E::Status(s) if s == "playing" && !self.solo_active => {
                    self.next_poll = self.next_poll.min(Instant::now() + Duration::from_millis(300));
                    return;
                }
                E::Status(s) if s == "playing" => {
                    self.held = false;
                    if let Some(s) = &self.solo {
                        s.send("get_state", Value::Null);
                    }
                }
                E::Item(_) | E::Position { .. } | E::Status(_) | E::Options { .. } | E::Context(_) | E::Queue { .. } => return,
                _ => {}
            }
        }
        match e {
            E::Connected => {
                self.solo_state = SoloState::Pairing;
                if let Some(s) = &self.solo {
                    s.send("get_auth_state", Value::Null);
                }
            }
            E::Auth { logged_in, active } => {
                self.solo_state = if logged_in { SoloState::Ready } else { SoloState::Pairing };
                self.solo_active = logged_in && active;
                if let Some(x) = self.resume.take_if(|_| logged_in).filter(|x| x.since.elapsed() < Duration::from_secs(90)) {
                    self.start_playback(x.body, Some(x.uri), None);
                    self.now.anchor(x.ms as f64);
                }
                if self.solo_active {
                    self.now.device = "Ce PC".into();
                    self.start_alone();
                }
            }
            E::Stopped(why) => {
                self.solo = None;
                (self.solo_active, self.mirror) = (false, false);
                self.solo_state = SoloState::Failed(if why.is_empty() { "Soloist s'est arrêté.".into() } else { why.clone() });
                self.now.quality.clear();
                if self.on_this_pc() {
                    self.now.playing = false;
                    self.toast(if why.is_empty() { "Soloist s'est arrêté.".into() } else { why }, true);
                }
            }
            E::Error(m) => eprintln!("Soloist : {m}"),
            // La musique sort d'un autre appareil : Soloist en suit le titre et la file, mais le volume et la
            // qualité sont les siens. Rien ne s'affiche tant que Spotify n'a pas dit qu'un appareil joue.
            E::Volume(_) | E::Quality(_) if !self.solo_active => {}
            _ if !self.solo_active && self.now.track.is_none() => {}
            E::Item(t) => {
                self.mirror = !self.solo_active;
                self.on_track(t);
            }
            // Elle parle encore du titre précédent.
            E::Position { .. } if self.now.guessing() => {}
            E::Status(s) => {
                let pos = self.now.position() as f64;
                self.now.playing = matches!(s.as_str(), "playing" | "buffering");
                self.now.anchor(pos);
            }
            E::Position { ms, .. } if self.astray(ms, self.now.playing) => {}
            E::Position { ms, at, speed } => (self.now.ms, self.now.at, self.now.speed) = (ms, at, speed),
            E::Volume(v) => if Instant::now() > self.hold {
                self.now.volume = v;
            },
            E::Options { shuffle, repeat } => (self.now.shuffle, self.now.repeat) = (shuffle, repeat),
            E::Context(c) => self.now.context = c,
            E::Quality(q) => self.now.quality = q,
            E::Queue { previous, next } => self.on_queue(None, next, Some(previous)),
        }
    }
    fn on_remote(&mut self, r: Option<Remote>) {
        if self.solo_active || Instant::now() < self.hold {
            return;
        }
        // Juste après une fermeture, Spotify croit encore un moment que l'ancien Waves joue : l'endroit gardé fait foi.
        if self.held && !r.as_ref().is_some_and(|r| r.playing && r.device.name != soloist::DEVICE_NAME) {
            return self.start_alone();
        }
        self.held = false;
        let Some(r) = r else {
            self.now.playing = false;
            return;
        };
        if let Some(t) = r.track {
            let differs = self.now.track.as_ref().is_some_and(|x| x.uri != t.uri);
            if let (true, true, Some(s)) = (differs && self.disputes < 2, self.mirror, self.follower()) {
                // Soloist est prévenu en direct, l'API Web parfois en retard : on lui redemande avant de trancher.
                s.send("get_state", Value::Null);
                self.disputes += 1;
                self.next_poll = Instant::now() + Duration::from_millis(1500);
                return;
            }
            self.disputes = 0;
            self.on_track(t);
            if self.now.guessing() {
                // Spotify n'a pas encore suivi : on redemande bientôt.
                self.next_poll = Instant::now() + Duration::from_millis(900);
                return;
            }
        }
        self.now.device = r.device.name;
        self.now.quality.clear();
        self.now.playing = r.playing;
        self.now.speed = 1.0;
        if !self.astray(r.position_ms as f64, r.playing) {
            self.now.anchor(r.position_ms as f64);
        }
        if let Some(v) = r.volume {
            self.now.volume = v;
        }
        (self.now.shuffle, self.now.repeat, self.now.context) = (r.shuffle, r.repeat, r.context);
    }

    fn tick(&mut self, ctx: &egui::Context) {
        let now = Instant::now();
        // Fenêtre cachée ou réduite : l'état clavier est celui de la dernière image, on ne s'y fie pas.
        let focused = !self.hidden && ctx.input(|i| i.focused && i.viewport().visible().unwrap_or(true));
        let logged = matches!(self.session, Session::In) && !self.demo;
        if let Some(real) = self.now.expired() {
            if let Some(t) = real.or_else(|| self.now.track.clone()) {
                self.track_changed(&t);
            }
            self.refresh_queue(0);
            if let Some(s) = self.follower() {
                s.send("get_state", Value::Null);
            }
        }
        // Le quota de l'identifiant est limité : on n'interroge que si Soloist ne nous informe pas déjà.
        if logged && !self.solo_active && now >= self.next_poll {
            let usual = Duration::from_secs(match (focused, self.now.playing) { (true, true) => 5, (true, false) => 15, _ => 45 });
            // Le titre suivant commence bientôt : on regarde juste après, pour ne pas garder l'ancien à l'écran.
            let left = self.now.track.as_ref().map_or(0, |t| t.duration_ms).saturating_sub(self.now.position());
            let soon = Duration::from_millis(if left > 0 { left + 500 } else { 2000 });
            self.next_poll = now + if self.now.playing { usual.min(soon) } else { usual };
            self.ask(|a| a.playback(), Msg::Remote);
        }
        // On attend les playlists et le profil, pour savoir ce que l'utilisateur a déjà.
        let known = !self.playlists_loading && !self.me.id.is_empty();
        if logged && known && !self.suggest.loading && self.suggest.next.is_none_or(|t| now >= t) {
            self.load_suggestions();
        }
        if focused && now >= self.next_tool_check && matches!(self.view, View::Settings | View::Video | View::Home) {
            self.next_tool_check = now + Duration::from_secs(4);
            self.remind();
            self.ytdlp = video::find_ytdlp(self.cfg.ytdlp_path.as_ref());
        }
        self.tell_discord();
        self.mind_voices();
        self.mind_beat();
        self.mind_eq();
        self.mind_pad();
        self.watch_games(ctx);
        ui::veille::watch(self);
        self.mind_feats();
        if self.kept.elapsed() > Duration::from_secs(5) {
            self.keep();
        }
        if self.retry.is_some_and(|t| now >= t) {
            self.retry = None;
            self.enter();
        }
        self.back_in_sight(focused);
        self.seek_update();
        if self.view != View::Settings {
            self.discord_wait = None;
        }
        if (self.guide.is_some() || self.setup.is_some() || self.discord_wait.is_some()) && now >= self.next_download_check {
            self.next_download_check = now + Duration::from_millis(500);
            if self.setup.is_some() {
                self.run_setup(ctx);
            }
            if self.discord_wait.is_some() {
                self.run_discord_setup(ctx);
            }
            self.run_guide(ctx);
        }
        if self.editor.unsaved.as_ref().is_some_and(|(_, t)| t.elapsed() > Duration::from_millis(500)) {
            self.save_theme();
        }
        if self.search.text.trim() != self.search.sent && self.search.changed.is_some_and(|t| t.elapsed() > Duration::from_millis(350)) {
            self.send_search();
        }
        if let Some(t) = &mut self.tray {
            let song = self.now.track.as_ref().map(|t| format!("{} - {}", t.name, t.artist_line())).unwrap_or_default();
            t.update(&song, self.now.playing);
            t.allow_mini(self.cfg.capsule_on);
        }
        if let Some(m) = &mut self.media {
            let key = (self.now.track.as_ref().map(|t| format!("{}{}", t.uri, t.cover.large.is_some())).unwrap_or_default(), self.now.playing);
            if key != self.media_shown {
                if let (true, Some(t)) = (key.0 != self.media_shown.0, &self.now.track) {
                    let _ = m.set_metadata(souvlaki::MediaMetadata { title: Some(&t.name), artist: Some(&t.artist_line()), album: Some(&t.album.name), cover_url: t.cover.large.as_deref(), duration: Some(Duration::from_millis(t.duration_ms)) });
                }
                let progress = Some(souvlaki::MediaPosition(Duration::from_millis(self.now.position())));
                let _ = m.set_playback(if self.now.track.is_none() { souvlaki::MediaPlayback::Stopped } else if self.now.playing { souvlaki::MediaPlayback::Playing { progress } } else { souvlaki::MediaPlayback::Paused { progress } });
                self.media_shown = key;
            }
        }
        // Rien à dessiner en continu quand tout est à l'arrêt.
        ctx.request_repaint_after(if self.guide.is_some() || self.setup.is_some() || self.discord_wait.is_some() { Duration::from_millis(500) } else if self.now.playing && focused { Duration::from_millis(250) } else { Duration::from_secs(2) });
    }
    /// Le titre est-il déjà dans cette playlist, d'après ce qui est chargé ?
    fn already_in(&self, playlist: &str, uri: &str) -> bool {
        self.just_added.contains_key(&(playlist.to_owned(), uri.to_owned()))
            || self.pages.get(&View::Playlist(playlist.into())).is_some_and(|p| p.tracks.iter().any(|t| t.uri == uri))
            || self.playlists.iter().find(|p| p.id == playlist).is_some_and(|p| self.suggest.owned.contains(p, uri))
    }
    fn load_suggestions(&mut self) {
        if self.suggest.loading {
            return;
        }
        if self.demo {
            self.suggest.list.tracks = crate::demo::tracks(rand::random_range(5..40), 20);
            self.suggest.made = Some(Instant::now());
            return;
        }
        self.counter += 1;
        let g = self.counter;
        (self.suggest.loading, self.suggest.generation) = (true, g);
        let (mine, me, owned) = (self.playlists.clone(), self.me.id.clone(), self.suggest.owned.clone());
        self.ask(move |a| suggest::make(a, &mine, &me, &owned), move |r| Msg::Suggest(g, r));
    }
    pub fn search_changed(&mut self) {
        self.search.changed = Some(Instant::now());
        self.mail.ctx.request_repaint_after(Duration::from_millis(370));
        if self.view != View::Search {
            self.go(View::Search);
        }
    }
    /// Ouvre un lien Spotify collé. Faux si le texte n'en contient pas.
    fn open_link(&mut self, text: &str) -> bool {
        if ["spotify.link/", "spotify.app.link/"].iter().any(|s| text.contains(s)) {
            self.toast("C'est un lien raccourci : ouvre-le dans ton navigateur, puis colle l'adresse complète.", true);
            return true;
        }
        let Some((kind, id)) = crate::model::link(text) else { return false };
        let id = id.to_owned();
        self.feat("lien");
        self.search.text.clear();
        (self.search.sent, self.search.changed) = (String::new(), None);
        match kind {
            "album" => self.go(View::Album(id)),
            "artist" => self.go(View::Artist(id)),
            "playlist" => self.go(View::Playlist(id)),
            "track" => {
                self.go(View::Search);
                (self.search.result, self.search.error, self.search.loading) = (None, None, true);
                let one = |t: Track| SearchResult { tracks: vec![t], ..Default::default() };
                if self.demo {
                    (self.search.result, self.search.loading) = (Some(one(crate::demo::tracks(3, 1).remove(0))), false);
                    return true;
                }
                self.ask(move |a| a.track(&id), move |r| Msg::Search(String::new(), r.map(one)));
            }
            _ => self.toast("Les podcasts ne s'ouvrent pas encore dans Waves.", false),
        }
        true
    }
    pub fn send_search(&mut self) {
        let q = self.search.text.trim().to_owned();
        if self.open_link(&q) {
            self.search.text.clear();
            self.search.changed = None;
            return;
        }
        self.search.sent = q.clone();
        self.search.changed = None;
        if q.is_empty() {
            (self.search.result, self.search.error, self.search.loading) = (None, None, false);
            return;
        }
        if self.demo {
            let f = deunicode::deunicode(&q).to_lowercase();
            let has = |t: &str| deunicode::deunicode(t).to_lowercase().contains(&f);
            self.search.result = Some(SearchResult {
                tracks: crate::demo::tracks(5, 28).into_iter().filter(|t| has(&t.name) || has(&t.artist_line())).collect(),
                albums: crate::demo::albums(0).into_iter().filter(|a| has(&a.name) || has(&a.artists[0].name)).collect(),
                artists: crate::demo::artists().into_iter().filter(|a| has(&a.name)).collect(),
                playlists: crate::demo::playlists().into_iter().filter(|p| has(&p.name)).collect(),
            });
            return;
        }
        self.search.loading = true;
        let asked = q.clone();
        self.ask(move |a| a.search(&q), move |r| Msg::Search(asked, r));
    }

    fn shortcuts(&mut self, ctx: &egui::Context) {
        // Un bouton ou une ligne choisis au clavier ne comptent pas : seulement un champ où l'on écrit.
        let typing = ctx.text_edit_focused();
        let hit = |m: Modifiers, k: Key| ctx.input_mut(|i| i.consume_key(m, k));
        let mut acts = vec![];
        // Ctrl+V n'importe où dans Waves, hors d'un champ, ouvre un lien Spotify.
        if let (false, Some(t)) = (typing, ctx.input(|i| i.events.iter().find_map(|e| if let egui::Event::Paste(t) = e { Some(t.clone()) } else { None }))) {
            self.open_link(&t);
        }
        // D'abord les combinaisons les plus longues : « Alt+J » répondrait aussi à « Alt+Maj+J ».
        self.spotify_keys(ctx, &mut acts);
        if !self.asking() && hit(Modifiers::COMMAND, Key::F) {
            let page = matches!(self.view, View::Playlist(_) | View::Liked) && !self.scene.open;
            if page {
                ui::wish(ctx, "filtre-titres");
            } else {
                self.reach_library(ctx);
            }
        }
        if !typing && !self.scene.open && !self.asking() && hit(Modifiers::ALT, Key::J) {
            ui::wish(ctx, "menu");
            if !ui::tracks::holds_keys(ctx) {
                ui::wish(ctx, "fleche");
            }
        }
        // Rien n'est choisi au clavier : une flèche entre dans la liste.
        if !typing && !self.scene.open && !self.asking() && ctx.memory(|m| m.focused().is_none()) && !egui::Popup::is_any_open(ctx) && (hit(Modifiers::NONE, Key::ArrowDown) || hit(Modifiers::NONE, Key::ArrowUp)) {
            // egui avancerait sinon d'une ligne de plus dans la foulée.
            ctx.memory_mut(|m| m.move_focus(egui::FocusDirection::None));
            ui::wish(ctx, "fleche");
        }
        if !typing && hit(Modifiers::NONE, Key::M) {
            acts.push(Action::Mute);
        }
        if hit(Modifiers::COMMAND, Key::K) || hit(Modifiers::COMMAND, Key::L) {
            self.search.focus = true;
            acts.push(Action::Go(View::Search));
        }
        for (m, k, a) in [
            (Modifiers::ALT, Key::ArrowLeft, Action::Back),
            (Modifiers::ALT, Key::ArrowRight, Action::Forward),
            (Modifiers::COMMAND, Key::ArrowRight, Action::Next),
            (Modifiers::COMMAND, Key::ArrowLeft, Action::Previous),
            (Modifiers::COMMAND, Key::ArrowUp, Action::Volume((self.now.volume + 5).min(100), true)),
            (Modifiers::COMMAND, Key::ArrowDown, Action::Volume(self.now.volume.saturating_sub(5), true)),
            (Modifiers::COMMAND, Key::S, Action::Shuffle),
            (Modifiers::COMMAND, Key::R, Action::Repeat),
            (Modifiers::NONE, Key::F5, Action::Reload),
            (Modifiers::COMMAND, Key::M, Action::Mini),
            (Modifiers::NONE, Key::F11, Action::Full(!self.scene.open)),
        ] {
            // Dans un champ, Ctrl+flèche doit continuer à déplacer le curseur.
            if !(typing && m == Modifiers::COMMAND) && hit(m, k) {
                acts.push(a);
            }
        }
        // Une question ouverte garde Échap pour elle.
        if self.scene.open && !self.asking() && hit(Modifiers::NONE, Key::Escape) {
            acts.push(Action::Full(false));
        }
        // Espace active aussi le bouton choisi au clavier : on lui laisse la priorité.
        if !typing && (ctx.memory(|m| m.focused().is_none()) || ui::tracks::holds_keys(ctx)) && hit(Modifiers::NONE, Key::Space) {
            acts.push(Action::Toggle);
        }
        if ctx.input(|i| i.pointer.button_clicked(egui::PointerButton::Extra1)) {
            acts.push(Action::Back);
        }
        if ctx.input(|i| i.pointer.button_clicked(egui::PointerButton::Extra2)) {
            acts.push(Action::Forward);
        }
        self.acts.extend(acts);
    }

    /// Raccourcis de Spotify en « Alt+Maj », aux mêmes touches que dans son app, plus l'aide et les Paramètres.
    fn spotify_keys(&mut self, ctx: &egui::Context, acts: &mut Vec<Action>) {
        let both = Modifiers::ALT | Modifiers::SHIFT;
        let hit = |m: Modifiers, k: Key| ctx.input_mut(|i| i.consume_key(m, k));
        // Selon le clavier, « Maj+1 » donne un chiffre ou un signe : c'est la touche elle-même qui compte.
        let digit = |k: Key| ctx.input_mut(|i| {
            let n = i.events.len();
            i.events.retain(|e| !matches!(e, egui::Event::Key { key, physical_key, pressed: true, modifiers, .. } if modifiers.alt && modifiers.shift && !modifiers.ctrl && (*key == k || *physical_key == Some(k))));
            n != i.events.len()
        });
        for (k, v) in [(Key::H, View::Home), (Key::S, View::Liked), (Key::Q, View::Queue)] {
            if hit(both, k) {
                acts.push(Action::Go(v));
            }
        }
        if digit(Key::Num4) {
            acts.push(Action::Go(View::Albums));
        }
        if digit(Key::Num0) || digit(Key::Num1) {
            self.reach_library(ctx);
        }
        if hit(both, Key::J) {
            let part = |c: &str, kind: &str| c.strip_prefix(kind).map(str::to_owned);
            let place = self.now.context.as_deref().and_then(|c| part(c, "spotify:playlist:").map(View::Playlist).or(part(c, "spotify:album:").map(View::Album)));
            let album = self.now.track.as_ref().filter(|t| !t.album.id.is_empty()).map(|t| View::Album(t.album.id.clone()));
            acts.push(place.or(album).map_or(Action::Toast("Rien n'est en lecture.".into()), Action::Go));
        }
        if hit(both, Key::M) {
            self.search.text.clear();
            self.search_changed();
            acts.push(Action::Go(View::Search));
        }
        if hit(both, Key::B) {
            acts.extend(self.now.track.clone().map(|t| Action::Like(t, self.now.saved != Some(true))));
        }
        if hit(both, Key::R) {
            acts.push(Action::Full(!self.scene.open));
        }
        if hit(both, Key::L) {
            acts.push(Action::Library);
        }
        if hit(both, Key::F6) {
            acts.push(Action::Settings(SetPage::Account));
        }
        for (on, what) in [(digit(Key::Num2), "podcasts"), (digit(Key::Num3), "artistes"), (digit(Key::Num5), "livres audio"), (hit(both, Key::N), "nouveautés"), (hit(both, Key::C), "classements")] {
            if on {
                acts.push(Action::Toast(format!("Waves n'a pas de page « {what} ».")));
            }
        }
        if hit(Modifiers::COMMAND, Key::Questionmark) || hit(Modifiers::COMMAND, Key::Slash) || hit(Modifiers::NONE, Key::F1) {
            acts.push(Action::Settings(SetPage::About));
        }
        if hit(Modifiers::COMMAND, Key::Comma) {
            acts.push(Action::Go(View::Settings));
        }
    }
    /// Montre la colonne des playlists et place le curseur dans son filtre.
    fn reach_library(&mut self, ctx: &egui::Context) {
        self.cfg.library_hidden = false;
        self.scene.open = false;
        ui::wish(ctx, "filtre-playlists");
    }

    fn background(&self, ui: &egui::Ui) {
        // Sous la barre de titre, qui a sa propre couleur.
        let r = ui.available_rect_before_wrap();
        let p = ui.painter();
        if self.th.glass > 0.0 {
            return ui::glass::backdrop(ui, &self.th, r);
        }
        p.rect_filled(r, 0, self.th.bg.0);
        if self.th.gradient {
            let mut m = egui::Mesh::default();
            let (top, bot) = (self.th.topbar.0, self.th.bg.0);
            let y = r.top() + 260.0;
            for (pos, c) in [(r.left_top(), top), (r.right_top(), ui::mix(top, bot, 0.35)), (pos2(r.right(), y), bot), (pos2(r.left(), y), bot)] {
                m.colored_vertex(pos, c);
            }
            m.add_triangle(0, 1, 2);
            m.add_triangle(0, 2, 3);
            p.add(m);
        }
    }

    fn content(&mut self, ui: &mut egui::Ui) {
        let len = 0.2 * self.th.animation;
        let t = if len <= 0.0 { 1.0 } else { (self.view_since.elapsed().as_secs_f32() / len).min(1.0) };
        if t < 1.0 {
            ui.ctx().request_repaint();
        }
        let e = egui::emath::easing::cubic_out(t);
        let mut r = ui.available_rect_before_wrap();
        r.min.y += 10.0 * (1.0 - e);
        // Un identifiant par page : le défilement de chacune est retenu.
        ui.scope_builder(egui::UiBuilder::new().max_rect(r).id_salt(&self.view), |ui| {
            ui.set_opacity(e);
            match self.view.clone() {
                View::Home => ui::pages::home(self, ui),
                View::Search => ui::pages::search(self, ui),
                View::Albums => ui::pages::albums(self, ui),
                View::Queue => ui::pages::queue(self, ui),
                View::Video => ui::video::show(self, ui),
                View::Recap => ui::recap::show(self, ui),
                View::RecapArtists => ui::recap::artists(self, ui),
                View::RecapSongs => ui::recap::songs(self, ui),
                View::RecapLost => ui::recap::lost(self, ui),
                View::Themes => ui::themes::show(self, ui),
                View::Settings => ui::settings::show(self, ui),
                v => ui::pages::collection(self, ui, v),
            }
        });
    }

    /// Prête aux pages ce qu'il faut pour s'afficher, avec une page de la liste.
    pub fn with_page<R>(&mut self, v: &View, f: impl FnOnce(&mut Cx, &mut Page) -> R) -> R {
        let mut page = self.pages.remove(v).unwrap_or_default();
        let r = f(&mut cx!(self), &mut page);
        self.pages.insert(v.clone(), page);
        r
    }

    /// Pose chaque bloc de son côté, du bord vers le centre ; la page prend ce qui reste.
    fn arrange(&mut self, root: &mut egui::Ui, glass: bool) {
        use crate::layout::{Block, Side};
        let none = egui::Frame::NONE;
        let (behind_lib, behind) = (root.painter().add(egui::Shape::Noop), root.painter().add(egui::Shape::Noop));
        let order = self.cfg.layout.order(!self.cfg.library_hidden);
        // Sans rien en haut ou en bas, tout garde la même marge avec la fenêtre.
        for (side, id) in [(Side::Top, "vide-haut"), (Side::Bottom, "vide-bas")] {
            if !order.iter().any(|x| x.1 == side) {
                if side == Side::Top { egui::Panel::top(id) } else { egui::Panel::bottom(id) }.show_separator_line(false).resizable(false).exact_size(10.0).frame(none).show(root, |_| {});
            }
        }
        // Ce qui touche déjà chaque bord : un bloc sans voisin garde une marge avec la fenêtre.
        let (mut left, mut right) = (false, false);
        let mut lib = None;
        for (n, (block, side)) in order.iter().copied().enumerate() {
            let place = |id: &'static str| match side {
                Side::Left => egui::Panel::left(id),
                Side::Right => egui::Panel::right(egui::Id::unique((id, "droite"))),
                Side::Top => egui::Panel::top(id),
                Side::Bottom => egui::Panel::bottom(egui::Id::unique((id, "bas"))),
            }.show_separator_line(false);
            match block {
                Block::Search => {
                    let (top, bottom) = if side == Side::Top { (10, 8) } else if n + 1 == order.len() || order[n + 1].1 != Side::Bottom { (8, 10) } else { (8, 8) };
                    place("haut").frame(none.inner_margin(egui::Margin { left: 14, right: 14, top, bottom })).show(root, |ui| ui::pages::top_bar(self, ui));
                }
                Block::Player => {
                    let m = if !self.th.floating_player { egui::Margin::ZERO } else if side == Side::Top { egui::Margin { left: 10, right: 10, top: 2, bottom: 10 } } else { egui::Margin { left: 10, right: 10, top: 8, bottom: 10 } };
                    place("lecteur").frame(none.inner_margin(m)).show(root, |ui| ui::player::show(self, ui));
                }
                Block::Rail => {
                    let p = place("rail").resizable(false).frame(none);
                    if side.tall() { p.exact_size(60.0) } else { p.exact_size(56.0) }.show(root, |ui| ui::pages::rail(self, ui));
                }
                Block::Library => {
                    // Une marge de chaque côté qu'aucun autre bloc ne touche.
                    let out = match side { Side::Left if !left => egui::Margin { left: 10, ..Default::default() }, Side::Right if !right => egui::Margin { right: 10, ..Default::default() }, _ => egui::Margin::ZERO };
                    let r = place("bibliotheque").resizable(true).default_size(self.cfg.library_width).size_range(190.0..=400.0).frame(none.fill(self.th.panel.0).corner_radius(self.th.rad()).inner_margin(10).outer_margin(out)).show(root, |ui| ui::pages::library(self, ui)).response.rect;
                    self.cfg.library_width = r.width();
                    lib = Some(r - out);
                }
                Block::Page => {}
            }
            match side { Side::Left => left = true, Side::Right => right = true, _ => {} }
        }
        let after = |s: Side| order.iter().rev().find(|x| x.1 == s).map(|x| x.0);
        // Contre la barre d'icônes, l'écart est déjà dans sa largeur.
        let gap = |s: Side| match after(s) { None => 10, Some(Block::Rail) => 0, _ => 8 };
        let out = egui::Margin { left: gap(Side::Left), right: gap(Side::Right), top: 0, bottom: 0 };
        let page = egui::CentralPanel::default().frame(none.fill(self.th.panel.0).corner_radius(self.th.rad()).inner_margin(egui::Margin { left: 22, right: 14, top: 16, bottom: 6 }).outer_margin(out)).show(root, |ui| self.content(ui)).response.rect - out;
        self.floor = page.bottom();
        if glass {
            if let Some(r) = lib {
                root.painter().set(behind_lib, ui::glass::pane(root, &self.th, r, self.th.radius));
            }
            root.painter().set(behind, ui::glass::pane(root, &self.th, page, self.th.radius));
        }
    }
    fn overlays(&mut self, ctx: &egui::Context) {
        ui::tracks::ghost(ctx, &mut self.images, &self.th);
        ui::pages::list_ghost(ctx, &mut self.images, &self.th, &self.playlists);
        if let Some(mut np) = self.new_playlist.take() {
            let th = self.th.clone();
            let mut open = true;
            let m = egui::Modal::new(egui::Id::unique("nouvelle-playlist")).frame(egui::Frame::new().fill(th.panel.0).stroke(Stroke::new(1.0, th.line.0)).corner_radius(th.rad()).inner_margin(22)).show(ctx, |ui| {
                ui.set_width(360.0);
                ui.label(egui::RichText::new("Nouvelle playlist").font(egui::FontId::new(19.0, theme::semi())));
                ui.add_space(6.0);
                let f = ui::field(ui, &th, &mut np.name, "Nom de la playlist", "", 360.0, false);
                if ui.memory(|m| m.focused().is_none()) {
                    f.request_focus();
                }
                let enter = f.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    let ok = !np.name.trim().is_empty();
                    let create = ui.add_enabled_ui(ok, |ui| ui::button(ui, &th, icon::PLUS, "Créer", ui::Kind::Main)).inner;
                    if ok && (create.clicked() || enter) {
                        open = false;
                        self.create_playlist(np.name.trim().to_owned(), np.uris.clone());
                    }
                    if ui::button(ui, &th, "", "Annuler", ui::Kind::Quiet).clicked() {
                        open = false;
                    }
                });
            });
            if open && !m.should_close() {
                self.new_playlist = Some(np);
            }
        }
        if self.choosing.is_some() {
            ui::choice::show(self, ctx);
        }
        if self.guide.is_some() {
            ui::guide::show(self, ctx);
        }
        ui::feats::banner(self, ctx);
        self.toasts.retain(|t| t.since.elapsed() < Duration::from_millis(if t.bad { 7000 } else { 3200 }));
        let area = ctx.content_rect();
        // Juste au-dessus du bas de la page, où que soit le lecteur.
        let mut y = if self.floor > 100.0 && matches!(self.session, Session::In) { self.floor.min(area.bottom()) - 22.0 } else { area.bottom() - 34.0 };
        for t in self.toasts.iter().rev() {
            let life = if t.bad { 7.0 } else { 3.2 };
            let s = t.since.elapsed().as_secs_f32();
            let a = (s / 0.18).min((life - s) / 0.25).clamp(0.0, 1.0);
            let p = ctx.layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::unique("messages")));
            let color = if t.bad { self.th.error.0 } else { self.th.success.0 };
            let g = p.layout(t.text.clone(), egui::FontId::proportional(14.0), self.th.text.0, 520.0);
            let size = g.size() + vec2(58.0, 24.0);
            y -= size.y * a;
            let r = Rect::from_min_size(pos2(area.center().x - size.x / 2.0, y + 8.0 * (1.0 - a)), size);
            p.rect(r, self.th.rad(), self.th.card.0.gamma_multiply(a), Stroke::new(1.0, color.gamma_multiply(a * 0.7)), egui::StrokeKind::Inside);
            p.text(pos2(r.left() + 16.0, r.center().y), egui::Align2::LEFT_CENTER, if t.bad { icon::WARNING_CIRCLE } else { icon::CHECK_CIRCLE }, egui::FontId::proportional(19.0), color.gamma_multiply(a));
            p.galley_with_override_text_color(pos2(r.left() + 44.0, r.center().y - g.size().y / 2.0), g, self.th.text.0.gamma_multiply(a));
            y -= 8.0;
        }
        if !self.toasts.is_empty() {
            ctx.request_repaint_after_secs(0.03);
        }
    }
    fn create_playlist(&mut self, name: String, uris: Vec<String>) {
        if self.demo {
            return self.toast(format!("« {name} » est créée."), false);
        }
        self.task(move |a, m| {
            let r = a.create_playlist(&name, "").and_then(|p| {
                let r = if uris.is_empty() { Ok(()) } else { a.add_to_playlist(&p.id, &uris) };
                m.send(Msg::Created(p));
                r
            });
            match r {
                Ok(()) => m.send(Msg::Toast(format!("« {name} » est créée."))),
                Err(e) => m.fail(e),
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn lists(ids: &str) -> Vec<Playlist> {
        ids.chars().map(|c| Playlist { id: c.into(), ..Default::default() }).collect()
    }
    fn ids(l: &[Playlist]) -> String {
        l.iter().map(|p| p.id.as_str()).collect()
    }
    #[test]
    fn deplacer_une_playlist() {
        let go = |id, after, before| {
            let mut l = lists("abcde");
            move_list(&mut l, id, after, before);
            ids(&l)
        };
        assert_eq!(go("d", Some("a"), Some("b")), "adbce");
        assert_eq!(go("a", Some("e"), None), "bcdea");
        // Avec un filtre, seuls les voisins visibles sont connus.
        assert_eq!(go("e", Some("b"), None), "abecd");
        assert_eq!(go("x", None, Some("a")), "abcde");
        assert_eq!(go("c", None, None), "abcde");
    }
    #[test]
    fn reprise_au_meme_endroit() {
        let mut n = Now::new(50);
        assert!(Resume::new(&n).is_none());
        let list = crate::demo::tracks(0, 4);
        (n.track, n.queue) = (Some(list[0].clone()), list[1..].to_vec());
        n.anchor(61_000.0);
        n.context = Some("spotify:playlist:p".into());
        let x = Resume::new(&n).unwrap();
        assert_eq!((x.ms, x.body), (61_000, json!({"context_uri": "spotify:playlist:p", "offset": {"uri": list[0].uri}, "position_ms": 61_000})));
        // Un artiste n'accepte pas de titre de départ : on redonne la liste.
        n.context = Some("spotify:artist:a".into());
        let x = Resume::new(&n).unwrap();
        assert_eq!((x.body["uris"].as_array().unwrap().len(), &x.body["uris"][0]), (4, &json!(list[0].uri)));
    }
    /// Lance contre un faux Spotify ; rend le résultat, les corps reçus par « play » et les ordres donnés à Soloist.
    fn try_launch(answers: Vec<(&'static str, &'static str)>, body: Value, wanted: &dyn Fn() -> bool) -> (Res<()>, Vec<String>, Vec<String>) {
        let (api, h) = crate::api::tests::server(answers.into_iter().map(|(s, b)| (s, "", b)).collect());
        let told = std::cell::RefCell::new(vec![]);
        let r = launch(&api, &|c, v| told.borrow_mut().push(format!("{c} {v}")), body, vec!["spotify:track:a".into(), "spotify:track:b".into()], Some("spotify:track:a".into()), Duration::from_millis(5), wanted);
        let plays = h.join().unwrap().into_iter().filter(|r| r.starts_with("PUT /me/player/play?device_id=w ")).map(|r| r.split("\r\n\r\n").nth(1).unwrap().to_owned()).collect();
        (r, plays, told.into_inner())
    }
    const LISTED: (&str, &str) = ("200 OK", r#"{"devices":[{"id":"w","name":"Waves","type":"Speaker"}]}"#);
    const ABSENT: (&str, &str) = ("404 Not Found", r#"{"error":{"status":404,"message":"Device not found"}}"#);
    const DONE: (&str, &str) = ("204 No Content", "");
    #[test]
    fn lecteur_pas_encore_pret() {
        let body = json!({"context_uri": "spotify:playlist:p", "offset": {"uri": "spotify:track:a"}, "position_ms": 61_000});
        // Pas encore dans la liste, puis inconnu, puis prêt : rien ne s'affiche.
        let (r, plays, told) = try_launch(vec![("200 OK", r#"{"devices":[]}"#), LISTED, ABSENT, LISTED, DONE], body.clone(), &|| true);
        assert_eq!((r, plays.len(), told.as_slice()), (Ok(()), 2, ["activate null".to_string()].as_slice()));
        assert_eq!(serde_json::from_str::<Value>(&plays[1]).unwrap(), body);
        // La playlist est refusée : les titres la remplacent, au même endroit.
        let (r, plays, _) = try_launch(vec![LISTED, ABSENT, LISTED, ABSENT, LISTED, ABSENT, LISTED, ABSENT, LISTED, DONE], body.clone(), &|| true);
        assert_eq!(r, Ok(()));
        assert_eq!(serde_json::from_str::<Value>(plays.last().unwrap()).unwrap(), json!({"uris": ["spotify:track:a", "spotify:track:b"], "position_ms": 61_000}));
        // Toujours refusé : Soloist s'en charge directement.
        let (r, _, told) = try_launch([LISTED, ABSENT].repeat(6), body.clone(), &|| true);
        assert_eq!((r, &told[told.len() - 2..]), (Ok(()), ["play {\"uri\":\"spotify:track:a\"}".to_string(), "seek {\"position_ms\":61000}".into()].as_slice()));
        // Un vrai refus s'affiche tout de suite, et un départ abandonné ne demande rien.
        let (r, _, told) = try_launch(vec![LISTED, ("403 Forbidden", r#"{"error":{"status":403,"reason":"PREMIUM_REQUIRED"}}"#)], body.clone(), &|| true);
        assert_eq!((r, told.len()), (Err(ApiError::Premium), 0));
        let (r, plays, told) = try_launch(vec![], body, &|| false);
        assert_eq!((r, plays.len(), told.len()), (Ok(()), 0, 0));
    }
    #[test]
    fn la_reprise_vise_le_bon_endroit() {
        let t = |uri: &str, name: &str| Track { uri: uri.into(), name: name.into(), ..Default::default() };
        let (here, now) = (t("a", "Titre"), Instant::now());
        let after = |ms| now + Duration::from_millis(ms);
        let mut a = Aim::new("a".into(), "Titre".into(), 61_000);
        assert_eq!(a.check(&t("z", "Autre"), 5000.0, true, after(10)), Aimed::Other, "l'ancien titre ne compte pas");
        assert_eq!(a.check(&here, 0.0, false, after(20)), Aimed::Wait, "pas encore parti");
        assert_eq!(a.check(&here, 0.0, true, after(30)), Aimed::Seek(61_000), "reparti du début");
        assert_eq!(a.check(&here, 400.0, true, after(400)), Aimed::Wait, "on lui laisse le temps");
        assert_eq!(a.check(&t("copie", "Titre"), 61_200.0, true, after(900)), Aimed::Done, "arrivé, même sous une autre adresse");
        // Il refuse toujours : on n'insiste pas sans fin.
        let seeks = (0..20).filter(|i| matches!(a.check(&here, 100.0, true, after(2000 + i * 1600)), Aimed::Seek(_))).count();
        assert_eq!((seeks, a.check(&here, 100.0, true, after(40_000))), (2, Aimed::Done));
    }
    #[test]
    fn retrouve_la_musique_d_hier() {
        let list = crate::demo::tracks(0, 60);
        let mut n = Now::new(50);
        assert!(Kept::new(&n).is_none());
        (n.track, n.queue, n.context) = (Some(list[0].clone()), list[1..].to_vec(), Some("spotify:playlist:p".into()));
        n.playing = false;
        n.anchor(61_000.0);
        let text = serde_json::to_string(&Kept::new(&n).unwrap()).unwrap();
        let mut m = Now::new(50);
        serde_json::from_str::<Kept>(&text).unwrap().put_back(&mut m);
        assert_eq!((m.track.as_ref(), m.position(), m.queue.len(), m.playing), (Some(&list[0]), 61_000, 50, false));
        assert_eq!(Resume::new(&m).unwrap().body, json!({"context_uri": "spotify:playlist:p", "offset": {"uri": list[0].uri}, "position_ms": 61_000}));
        // Arrêtée à la toute fin : elle reprend du début.
        n.anchor(list[0].duration_ms as f64 - 1000.0);
        Kept::new(&n).unwrap().put_back(&mut m);
        assert_eq!(m.position(), 0);
    }
    #[test]
    fn ordre_garde_apres_rechargement() {
        let order: Vec<String> = ["c", "a", "supprimee", "b"].map(Into::into).into();
        let mut l = lists("abNc");
        sort_lists(&mut l, &order);
        assert_eq!(ids(&l), "Ncab");
        let mut l = lists("ab");
        sort_lists(&mut l, &[]);
        assert_eq!(ids(&l), "ab");
    }
}

impl eframe::App for App {
    /// Tourne aussi quand la fenêtre est cachée : c'est ce qui garde la musique, l'icône
    /// près de l'horloge et les touches multimédia en marche.
    fn logic(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        self.pump();
        self.tick(ctx);
        if ctx.input(|i| i.viewport().close_requested()) {
            self.on_close(ctx);
        }
        for a in std::mem::take(&mut self.acts) {
            self.act(a, ctx);
        }
        self.follow_minimize(ctx);
        self.uncover(ctx, false);
        #[cfg(feature = "capture")]
        self.trace();
    }
    fn ui(&mut self, root: &mut egui::Ui, _: &mut eframe::Frame) {
        let ctx = root.ctx().clone();
        self.images.update(&ctx);
        self.animate_theme(&ctx);
        fx::set_speed(&ctx, self.th.animation);
        self.mind_back(&ctx);
        self.preload();
        self.notice_way(&ctx);
        if self.hide_first > 0 {
            self.hide_first -= 1;
            if self.hide_first == 0 && self.hidden {
                ctx.send_viewport_cmd_to(egui::ViewportId::ROOT, egui::ViewportCommand::Visible(false));
            }
        }
        self.run_windows(&ctx);
        if self.hidden || self.minimized {
            // Seule la petite fenêtre est à l'écran : inutile de composer la grande.
            self.toasts.retain(|t| t.since.elapsed() < Duration::from_secs(7));
            for a in std::mem::take(&mut self.acts) {
                self.act(a, &ctx);
            }
            return;
        }
        self.watch_window(&ctx);
        self.uncover(&ctx, true);
        let inside = matches!(self.session, Session::In);
        if inside {
            self.shortcuts(&ctx);
        } else {
            self.scene.drop();
        }
        self.scene.advance(&ctx, self.th.animation, self.hwnd);
        // Une fois la vue plein écran en place, l'app dessous n'est plus dessinée.
        let covered = self.scene.shown() >= 1.0;
        if !covered {
            ui::titlebar::show(self, root, |app, ui| app.background(ui));
        }
        // Ce qui est posé sur le fond devient translucide dans un thème de verre ; menus et questions restent pleins.
        let film = (self.th.glass > 0.0 && !covered).then(|| self.th.see_through());
        let solid = film.as_ref().map(|f| std::mem::replace(&mut self.th, f.clone()));
        if inside && !covered {
            self.arrange(root, film.is_some());
        } else if !inside {
            ui::setup::login(self, root);
        }
        if let (Some(f), Some(s)) = (film, solid) {
            // Une retouche faite à l'instant dans l'éditeur a déjà pris la place.
            if self.th == f {
                self.th = s;
            }
        }
        if !covered {
            ui::titlebar::over(self, root);
        }
        if self.scene.shown() > 0.0 {
            ui::scene::show(self, root);
        }
        self.overlays(&ctx);
        ui::crown::show(self, &ctx);
        ui::opening::show(self, &ctx);
        for a in std::mem::take(&mut self.acts) {
            self.act(a, &ctx);
        }
        #[cfg(feature = "capture")]
        self.capture_step(&ctx);
    }
    #[cfg(feature = "capture")]
    fn raw_input_hook(&mut self, _: &egui::Context, raw: &mut egui::RawInput) {
        raw.events.append(&mut self.typed);
        self.capture_input(raw);
    }
    fn clear_color(&self, _: &egui::Visuals) -> [f32; 4] {
        Color32::to_normalized_gamma_f32(self.th.bg.0)
    }
    fn on_exit(&mut self, _: Option<&eframe::glow::Context>) {
        // Rien ne reste à l'écran pendant que le lecteur s'arrête.
        ui::mini::cloak(self.hwnd, true);
        ui::mini::cloak_titled(ui::island::TITLE);
        // Le volume est rendu avant que le lecteur ne parte.
        self.eq = None;
        self.duck = None;
        self.feats.save();
        self.stats.save();
        self.keep();
        self.save_theme();
        self.cfg.save();
        if let Some(s) = self.direct().filter(|_| self.now.playing) {
            // Mis en pause avant de partir : Spotify retient l'endroit et ne croit pas qu'il joue encore.
            s.send("pause", Value::Null);
            std::thread::sleep(Duration::from_millis(350));
        }
        self.solo = None;
        if let (true, Some(id)) = (self.uses_app() && self.on_this_pc() && self.now.playing && !self.demo, self.app_device.clone()) {
            // L'app Spotify reste ouverte : sans cela, la musique continuerait sans Waves.
            let (api, (tx, rx)) = (self.api.clone(), mpsc::channel());
            std::thread::spawn(move || {
                let _ = api.player(Method::PUT, "pause", &[("device_id", &id)]);
                let _ = tx.send(());
            });
            let _ = rx.recv_timeout(Duration::from_millis(1500));
        }
        // Laisse au lecteur le temps de se fermer proprement.
        std::thread::sleep(Duration::from_millis(120));
    }
}

/// Essais seulement (`--features capture`) : enregistre une image de chaque page.
#[cfg(feature = "capture")]
mod capture {
    use super::*;
    #[derive(Default)]
    pub struct Capture {
        step: usize,
        frames: u32,
    }
    /// Thème des captures : celui de départ, ou `WAVES_THEME`.
    fn usual() -> Theme {
        std::env::var("WAVES_THEME").ok().and_then(|n| theme::load_all().into_iter().find(|t| t.name == n)).unwrap_or_default()
    }
    impl App {
        /// Écrit l'état toutes les demi-secondes, pour les essais de la fenêtre cachée.
        pub fn trace(&self) {
            use std::sync::atomic::AtomicU64;
            static LAST: AtomicU64 = AtomicU64::new(0);
            static CALLS: AtomicU64 = AtomicU64::new(0);
            let Some(path) = std::env::var_os("WAVES_TRACE") else { return };
            let n = CALLS.fetch_add(1, Ordering::Relaxed);
            let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as u64 / 500;
            if LAST.swap(t, Ordering::Relaxed) != t {
                let line = format!("cachee={} mini={} lecture={} volume={} position={} vue={:?} colonne={} plein={} aime={:?} file={} titres={:?} message={:?} appels={n}\n", self.hidden, self.mini, self.now.playing, self.now.volume, clock(self.now.position()), self.view, !self.cfg.library_hidden, self.scene.open, self.now.saved, self.now.queue.len(), self.pages.get(&self.view).map(|p| p.tracks.iter().take(5).map(|t| t.name.as_str()).collect::<Vec<_>>()), self.toasts.last().map(|t| &t.text));
                use std::io::Write;
                let _ = std::fs::OpenOptions::new().create(true).append(true).open(path).and_then(|mut f| f.write_all(line.as_bytes()));
            }
        }
        /// Vrais événements de souris, comme si quelqu'un cliquait.
        pub fn capture_input(&mut self, raw: &mut egui::RawInput) {
            if std::env::var_os("WAVES_CAPTURE").is_none() {
                return;
            }
            // La vraie souris de l'utilisateur ne doit pas troubler l'essai.
            raw.events.retain(|e| !matches!(e, egui::Event::PointerMoved(_) | egui::Event::PointerButton { .. } | egui::Event::PointerGone));
            let (step, f) = (self.capture.step, self.capture.frames);
            // Gestes écrits dans un fichier, une ligne chacun : image, x, y dans la fenêtre, puis « va », « prend », « lache » ou « roule n ».
            if let Some(t) = std::env::var_os("WAVES_GESTES").and_then(|p| std::fs::read_to_string(p).ok()) {
                for l in t.lines().map(|l| l.split_whitespace().collect::<Vec<_>>()).filter(|l| l.len() >= 4 && l[0].parse() == Ok(f)) {
                    let pos = pos2(l[1].parse().unwrap_or(0.0), l[2].parse().unwrap_or(0.0));
                    raw.events.push(egui::Event::PointerMoved(pos));
                    match l[3] {
                        "roule" => raw.events.push(egui::Event::MouseWheel { unit: egui::MouseWheelUnit::Point, delta: vec2(0.0, l[4].parse().unwrap_or(0.0)), phase: egui::TouchPhase::Move, modifiers: Modifiers::NONE, source: egui::MouseWheelSource::Wheel }),
                        "va" => {}
                        "ecrit" => raw.events.push(egui::Event::Text(l[4..].join(" "))),
                        k => raw.events.push(egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed: k == "prend", modifiers: Modifiers::NONE }),
                    }
                }
            }
            let mut at = |x: f32, y: f32, press: Option<bool>| {
                let pos = pos2(x, y + 31.0);
                raw.events.push(egui::Event::PointerMoved(pos));
                if let Some(pressed) = press {
                    raw.events.push(egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Modifiers::NONE });
                }
            };
            match (step, f) {
                (13, 20) => at(1131.0, 413.0, None),
                (13, 35) => at(1131.0, 413.0, Some(true)),
                (13, 37) => at(1131.0, 413.0, Some(false)),
                (14, 3) => at(900.0, 250.0, Some(true)),
                (14, 5) => at(900.0, 250.0, Some(false)),
                (14, 20) => at(450.0, 772.0, Some(true)),
                (14, 30) => at(700.0, 772.0, None),
                (14, 40) => at(730.0, 772.0, Some(false)),
                (15, 20) => at(420.0, 290.0, Some(true)),
                (15, 22) => at(420.0, 290.0, Some(false)),
                (15, 45) => at(400.0, 490.0, Some(true)),
                (15, 50) => at(405.0, 495.0, Some(false)),
                (16, 3) => at(1100.0, 600.0, Some(true)),
                (16, 5) => at(1100.0, 600.0, Some(false)),
                (16, 20) => at(1200.0, 750.0, Some(true)),
                (16, 24) => at(1200.0, 750.0, Some(false)),
                // Prend « Cap au large » et le pose sur « Concentration ».
                (19, 20) | (21, 10) | (22, 10) => at(650.0, 413.0, Some(true)),
                (19, 23) | (21, 13) | (22, 13) => at(600.0, 400.0, None),
                (19, 30) | (21, 20) => at(200.0, 223.0, None),
                (20, 5) | (21, 25) => at(200.0, 223.0, Some(false)),
                // « Découvertes 2026 » est à quelqu'un d'autre.
                (22, 20) => at(200.0, 392.0, None),
                (22, 72) => at(200.0, 392.0, Some(false)),
                // Tient « Sport » et le pose en deuxième place.
                (23, 20) => at(180.0, 338.0, Some(true)),
                (23, 24) => at(182.0, 320.0, None),
                (23, 30) => at(182.0, 232.0, None),
                (24, 58) => at(182.0, 232.0, Some(false)),
                // Lâchée hors de la colonne : elle reprend sa place.
                (25, 10) => at(180.0, 178.0, Some(true)),
                (25, 14) => at(182.0, 200.0, None),
                (25, 25) => at(700.0, 420.0, None),
                (25, 30) => at(700.0, 420.0, Some(false)),
                // Dépose un titre et saisit l'effet au vol.
                (26, 20) => at(650.0, 413.0, Some(true)),
                (26, 23) => at(600.0, 400.0, None),
                (26, 30) => at(200.0, 338.0, None),
                (27, 20) => at(760.0, 772.0, None),
                (28, 3) => at(700.0, 450.0, None),
                (26, 60) => at(200.0, 338.0, Some(false)),
                // Touche une carte de la maquette, règle sa couleur, recolore tout, puis annule.
                (31, 10) => at(585.0, 565.0, Some(true)),
                (31, 12) => at(585.0, 565.0, Some(false)),
                (31, 50) => at(1000.0, 480.0, Some(true)),
                (31, 58) => at(1150.0, 420.0, None),
                (31, 62) => at(1150.0, 420.0, Some(false)),
                (31, 90) => at(659.0, 265.0, Some(true)),
                (31, 92) => at(659.0, 265.0, Some(false)),
                (31, 135) | (31, 175) => raw.events.push(egui::Event::Key { key: Key::Z, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::COMMAND | Modifiers::CTRL }),
                // Prend le premier titre et le pose après le troisième.
                (32, 20) => at(650.0, 362.0, Some(true)),
                (32, 24) => at(650.0, 380.0, None),
                (32, 30) => at(650.0, 500.0, None),
                (32, 84) => at(650.0, 500.0, Some(false)),
                // Rien sous la souris, puis elle touche le haut, vise « fermer », et repart.
                (33, 220) => at(600.0, -30.0, None),
                (33, 278) => at(1216.0, -14.0, None),
                (33, 300) => at(600.0, 400.0, None),
                (30, 9) => at(30.0, 178.0, None),
                (30, 24) => at(30.0, 272.0, None),
                (30, 60) => at(700.0, 400.0, None),
                _ => {}
            }
        }
        pub fn capture_step(&mut self, ctx: &egui::Context) {
            let Some(dir) = std::env::var_os("WAVES_CAPTURE").map(PathBuf::from) else { return };
            ctx.request_repaint();
            if let (0, Some(n)) = (self.capture.step, std::env::var("WAVES_STEP").ok().and_then(|n| n.parse().ok())) {
                self.capture.step = n;
            }
            self.capture.frames += 1;
            let names = ["accueil", "playlist", "likes", "recherche", "artiste", "album", "file", "video", "themes", "themes-formes", "parametres", "aube", "braise", "menu", "avance", "couleur", "volume", "petite", "suggestions", "glisser", "depose", "encore", "refuse", "deplace", "place", "hors", "effets", "barre", "pause", "galerie", "liquide", "palette", "ranger", "barres", "dispos", "bilan", "connexion"];
            let Some(name) = names.get(self.capture.step) else { return ctx.send_viewport_cmd(egui::ViewportCommand::Close) };
            if self.capture.frames == 1 {
                match *name {
                    "accueil" => {}
                    "playlist" => self.go(View::Playlist("demo0".into())),
                    "likes" => self.go(View::Liked),
                    "recherche" => {
                        self.go(View::Search);
                        self.search.text = "ma".into();
                        self.send_search();
                    }
                    "artiste" => self.go(View::Artist("demoartist1".into())),
                    "album" => self.go(View::Album("demoalbum2".into())),
                    "file" => self.go(View::Queue),
                    "video" => {
                        self.go(View::Video);
                        self.video.input = "https://exemple.fr/video/123".into();
                        self.start_video();
                    }
                    "themes" => self.go(View::Themes),
                    "themes-formes" => self.editor.tab = 1,
                    "parametres" => self.go(View::Settings),
                    "aube" => {
                        self.go(View::Playlist("demo2".into()));
                        self.set_theme(theme::presets()[1].clone(), ctx);
                    }
                    "braise" => {
                        self.go(View::Home);
                        self.set_theme(theme::presets()[3].clone(), ctx);
                    }
                    "menu" => {
                        self.set_theme(usual(), ctx);
                        self.go(View::Playlist("demo0".into()));
                    }
                    "couleur" => {
                        self.editor.tab = 0;
                        self.go(View::Themes);
                    }
                    "petite" => {
                        self.go(View::Video);
                        ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(vec2(860.0, 591.0)));
                    }
                    "suggestions" => {
                        self.set_theme(usual(), ctx);
                        ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(vec2(1240.0, 831.0)));
                        self.search.text.clear();
                        self.send_search();
                        self.go(View::Search);
                    }
                    "pause" => self.now.playing = false,
                    "bilan" => self.go(View::Recap),
                    "liquide" | "barres" | "dispos" => self.go(View::Home),
                    "ranger" => {
                        self.set_theme(usual(), ctx);
                        self.go(View::Playlist("demo0".into()));
                    }
                    "palette" => {
                        self.set_theme(usual(), ctx);
                        self.go(View::Themes);
                        self.editor.tab = 0;
                    }
                    "galerie" => {
                        self.go(View::Themes);
                        self.editor.tab = 2;
                    }
                    "glisser" => self.go(View::Playlist("demo0".into())),
                    "avance" | "volume" | "depose" | "encore" | "refuse" | "deplace" | "place" | "hors" | "effets" | "barre" => {}
                    _ => {
                        self.set_theme(usual(), ctx);
                        self.session = Session::Out;
                    }
                }
            }
            let len = if *name == "barres" { 420 } else if *name == "dispos" { 640 } else if matches!(*name, "liquide" | "palette" | "ranger" | "bilan") { 200 } else { 70 };
            if *name == "dispos" {
                let (f, list) = (self.capture.frames as usize, crate::layout::presets());
                if let Some((_, l, shown)) = list.get(f / 40) {
                    (self.cfg.layout, self.cfg.library_hidden) = (l.clone(), !shown);
                } else if f == 40 * list.len() {
                    (self.cfg.layout, self.cfg.library_hidden) = (Default::default(), false);
                    self.set_page = SetPage::Layout;
                    self.go(View::Settings);
                }
                if f % 40 == 38 {
                    let path = dir.join(format!("film-{f:03}.png"));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::ScreenshotCallback::new(move |img: Arc<egui::ColorImage>| {
                        let raw: Vec<u8> = img.pixels().iter().flat_map(|c| c.to_array()).collect();
                        let _ = image::save_buffer(path, &raw, img.width() as u32, img.height() as u32, image::ColorType::Rgba8);
                    })));
                }
            }
            if *name == "barres" {
                use crate::config::{Bar, BarButtons as B, BarPlace as P};
                let f = self.capture.frames as usize;
                let list: Vec<Bar> = [P::Above, P::Merged].into_iter().flat_map(|place| [B::Dots, B::DotsLeft, B::Windows].map(|buttons| Bar { place, buttons, themed: true })).chain([Bar { place: P::Above, buttons: B::Windows, themed: false }]).chain([B::Dots, B::DotsLeft, B::Windows].map(|buttons| Bar { place: P::Hidden, buttons, themed: false })).collect();
                if let Some(b) = list.get(f / 30) {
                    self.cfg.bar = *b;
                }
                if f % 30 == 26 {
                    let path = dir.join(format!("film-{f:03}.png"));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::ScreenshotCallback::new(move |img: Arc<egui::ColorImage>| {
                        let tall = img.height() * 150 / 831;
                        let raw: Vec<u8> = img.pixels()[..tall * img.width()].iter().flat_map(|c| c.to_array()).collect();
                        let _ = image::save_buffer(path, &raw, img.width() as u32, tall as u32, image::ColorType::Rgba8);
                    })));
                }
            }
            if matches!(*name, "palette" | "ranger") && [40, 80, 120, 160, 190].contains(&self.capture.frames) {
                let path = dir.join(format!("film-{:03}.png", self.capture.frames));
                ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::ScreenshotCallback::new(move |img: Arc<egui::ColorImage>| {
                    let raw: Vec<u8> = img.pixels().iter().flat_map(|c| c.to_array()).collect();
                    let _ = image::save_buffer(path, &raw, img.width() as u32, img.height() as u32, image::ColorType::Rgba8);
                })));
            }
            if *name == "liquide" {
                // La barre seule, image par image : voisin, long trajet, puis une playlist.
                match self.capture.frames {
                    42 => self.go(View::Search),
                    75 => self.go(View::Settings),
                    130 => self.go(View::Playlist("demo0".into())),
                    155 => self.go(View::Playlist("demo3".into())),
                    _ => {}
                }
                let f = self.capture.frames;
                if (6..190).contains(&f) && f % 3 == 0 {
                    let path = dir.join(format!("film-{f:03}.png"));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::ScreenshotCallback::new(move |img: Arc<egui::ColorImage>| {
                        let w = img.width().min(img.height() * 330 / 831);
                        let raw: Vec<u8> = (0..img.height()).flat_map(|y| img.pixels()[y * img.width()..][..w].iter().flat_map(|c| c.to_array())).collect();
                        let _ = image::save_buffer(path, &raw, w as u32, img.height() as u32, image::ColorType::Rgba8);
                    })));
                }
            }
            if self.capture.frames == len - 1 {
                println!("ordre={:?}", self.playlists.iter().take(5).map(|p| p.name.as_str()).collect::<Vec<_>>());
                println!("{name}: concentration={} position={} volume={} theme={} page={:?}", self.playlists.get(1).map_or(0, |p| p.total), clock(self.now.position()), self.now.volume, self.cfg.theme, self.view);
            }
            if self.capture.frames == len {
                let path = dir.join(format!("{:02}-{name}.png", self.capture.step));
                ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::ScreenshotCallback::new(move |img: Arc<egui::ColorImage>| {
                    let raw: Vec<u8> = img.pixels().iter().flat_map(|c| c.to_array()).collect();
                    let _ = image::save_buffer(path, &raw, img.resolution()[0] as u32, img.resolution()[1] as u32, image::ColorType::Rgba8);
                })));
            }
            if self.capture.frames == len + 6 {
                self.capture.frames = 0;
                self.capture.step += 1;
            }
        }
    }
}
