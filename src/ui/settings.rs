//! Paramètres : une image de Waves par onglet. On clique sur ce qu'on veut changer, ses réglages s'ouvrent à côté.
use super::*;
use crate::app::{App, SetPage as P};
use crate::config::{BarPlace, Player};
use crate::layout::Block;
use std::f32::consts::{PI, TAU};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Tab {
    Window,
    Capsule,
    Full,
    Sound,
    Pc,
    You,
}
const TABS: [(Tab, &str); 6] = [(Tab::Window, "Fenêtre"), (Tab::Capsule, "Capsule"), (Tab::Full, "Plein écran"), (Tab::Sound, "Son"), (Tab::Pc, "Jeux et PC"), (Tab::You, "Toi")];

/// Un endroit où cliquer, et la page qu'il ouvre.
pub struct Zone {
    pub page: P,
    tab: Tab,
    ic: &'static str,
    name: &'static str,
    about: &'static str,
    /// Sa page a besoin de place : l'image se fait plus petite.
    wide: bool,
}
const fn z(page: P, tab: Tab, ic: &'static str, name: &'static str, about: &'static str) -> Zone {
    Zone { page, tab, ic, name, about, wide: false }
}
const fn w(page: P, tab: Tab, ic: &'static str, name: &'static str, about: &'static str) -> Zone {
    Zone { page, tab, ic, name, about, wide: true }
}
#[rustfmt::skip]
pub const ZONES: [Zone; 27] = [
    z(P::Theme, Tab::Window, icon::PALETTE, "Thème et fond", "Les couleurs, le fond animé et la taille de l'interface."),
    z(P::Progress, Tab::Window, icon::WAVE_SINE, "Barre d'avancement", "La même dans la fenêtre, la capsule et le plein écran."),
    z(P::Library, Tab::Window, icon::PLAYLIST, "Playlists", "La colonne de tes playlists."),
    w(P::Layout, Tab::Window, icon::LAYOUT, "Disposition", "La place de chaque bloc, et ce qu'il contient."),
    z(P::TopBar, Tab::Window, icon::BROWSER, "Barre du haut", "La ligne tout en haut, avec les boutons."),
    z(P::Window, Tab::Window, icon::POWER, "Ouvrir et fermer", "Ce que fait Waves quand tu l'ouvres, le réduis ou le fermes."),
    z(P::CapShow, Tab::Capsule, icon::PILL, "Contenu", "Ce qu'elle montre quand tu n'y touches pas."),
    z(P::CapLook, Tab::Capsule, icon::PAINT_BRUSH, "Couleur", "Sa couleur et sa transparence."),
    z(P::CapSize, Tab::Capsule, icon::RESIZE, "Taille", "Plus petite, plus grande, plus large."),
    z(P::CapDo, Tab::Capsule, icon::LIGHTNING, "Comportement", "Quand elle s'ouvre et ce qu'elle annonce."),
    z(P::Vinyl, Tab::Full, icon::VINYL_RECORD, "Vinyle", "Le disque à côté de la pochette. Attrape-le pour le faire tourner."),
    z(P::Lyrics, Tab::Full, icon::MICROPHONE_STAGE, "Paroles", "La ligne chantée s'allume, un clic y va."),
    z(P::Sea, Tab::Full, icon::WAVES, "Vagues", "Elles peuvent bouger avec la musique."),
    z(P::Veille, Tab::Full, icon::MOON, "Écran de veille", "Le plein écran s'ouvre quand tu ne touches plus au PC."),
    z(P::Sound, Tab::Sound, icon::SPEAKER_HIGH, "Lecteur", "Ce qui joue la musique sur ce PC."),
    w(P::Eq, Tab::Sound, icon::EQUALIZER, "Égaliseur", "Plus de basses, plus d'aigus, ou le son que tu veux."),
    z(P::Resume, Tab::Sound, icon::PLAY_CIRCLE, "À l'ouverture", "Ce que fait la musique quand tu ouvres Waves."),
    z(P::Duck, Tab::Sound, icon::HEADSET, "Appels", "Baisser la musique quand quelqu'un parle."),
    z(P::Games, Tab::Pc, icon::JOYSTICK, "Jeux", "Une playlist par jeu, et la capsule pendant une partie."),
    w(P::Pad, Tab::Pc, icon::GAME_CONTROLLER, "Manette", "Tes boutons pour la musique, sans quitter ton jeu."),
    z(P::Discord, Tab::Pc, icon::DISCORD_LOGO, "Statut Discord", "Ce que tes amis voient."),
    z(P::Video, Tab::Pc, icon::FILM_STRIP, "Vidéos", "Retrouver la musique d'une vidéo."),
    w(P::Feats, Tab::You, icon::TROPHY, "Succès et niveaux", "Ton niveau, ta flamme et ce qu'il reste à découvrir."),
    z(P::Account, Tab::You, icon::USER_CIRCLE, "Compte", "Ta connexion à Spotify."),
    w(P::Keys, Tab::You, icon::KEYBOARD, "Raccourcis", "Les touches du clavier."),
    w(P::Log, Tab::You, icon::CLOCK_COUNTER_CLOCKWISE, "Update log", "Ce qui a changé à chaque version."),
    z(P::About, Tab::You, icon::INFO, "Version", "Les mises à jour de Waves."),
];
fn zone(page: P) -> &'static Zone {
    ZONES.iter().find(|z| z.page == page).unwrap_or(&ZONES[0])
}

/// Ce que la recherche connaît : le réglage, sa page, et d'autres mots pour le trouver.
#[rustfmt::skip]
const FIND: [(&str, P, &str); 62] = [
    ("Changer le thème", P::Theme, "couleur style sombre clair apparence"),
    ("Choisir un fond animé", P::Theme, "arrière-plan image vidéo gif décor"),
    ("Taille de l'interface", P::Theme, "zoom grand petit texte police échelle"),
    ("Dessin de la barre d'avancement", P::Progress, "vague sillon néon barres de son perles bobines progression lecture"),
    ("Montrer la colonne des playlists", P::Library, "bibliothèque cacher gauche"),
    ("Déplacer les blocs", P::Layout, "place organiser ranger bouger droite gauche bas"),
    ("Ordre des icônes et des boutons", P::Layout, "cacher accueil lecteur outils"),
    ("Place de la barre du haut", P::TopBar, "titre fondue cachée"),
    ("Boutons fermer et réduire", P::TopBar, "ronds windows mac croix"),
    ("Démarrer avec Windows", P::Window, "allumage lancement automatique"),
    ("Garder la musique quand je ferme", P::Window, "quitter croix arrière-plan horloge"),
    ("Passer en capsule quand je réduis", P::Window, "minimiser mini-lecteur"),
    ("Dessiner le logo à l'ouverture", P::Window, "animation démarrage intro"),
    ("Utiliser la capsule", P::CapShow, "mini-lecteur îlot activer éteindre"),
    ("Pochette, titre et barres de la capsule", P::CapShow, "contenu montrer"),
    ("Couleur de la capsule", P::CapLook, "noire thème pochette"),
    ("Transparence de la capsule", P::CapLook, "opacité"),
    ("Taille de la capsule", P::CapSize, "échelle largeur grande petite"),
    ("S'élargir à chaque nouveau titre", P::CapDo, "annonce capsule notification"),
    ("Faire défiler les titres trop longs", P::CapDo, "capsule texte"),
    ("Rentrer la capsule pendant un jeu", P::CapDo, "bord plein écran languette"),
    ("Sortir ou ranger le vinyle", P::Vinyl, "disque tourne"),
    ("Choisir un vinyle", P::Vinyl, "transparent marbré éclaboussures néon galaxie doré débloquer"),
    ("Montrer les paroles", P::Lyrics, "karaoké texte chanson lrclib"),
    ("Traduire les paroles", P::Lyrics, "langue français anglais traduction google"),
    ("Vagues en rythme", P::Sea, "musique basses bouger beat"),
    ("Écran de veille", P::Veille, "minutes automatique inactif"),
    ("Écrans de la veille", P::Veille, "deuxième moniteur principal"),
    ("Soloist ou app Spotify", P::Sound, "lecteur choisir comparer"),
    ("Mettre à jour Soloist", P::Sound, "clé expire réparer"),
    ("Égaliseur", P::Eq, "basses aigus son graves médiums bass boost"),
    ("Relancer la musique à l'ouverture", P::Resume, "reprise reprendre automatique"),
    ("Baisser la musique quand on parle", P::Duck, "discord voix vocal appel volume"),
    ("Playlist par jeu", P::Games, "programme lancer partie"),
    ("Manette PlayStation ou Xbox", P::Pad, "boutons ps5 ps4 contrôleur"),
    ("Montrer ce que j'écoute sur Discord", P::Discord, "statut activité amis"),
    ("Montrer mon niveau sur Discord", P::Discord, "prestige statut"),
    ("Liens de vidéos", P::Video, "youtube yt-dlp reconnaître shazam"),
    ("Mon niveau et mon prestige", P::Feats, "expérience xp rang"),
    ("Ma flamme", P::Feats, "série jours affilée streak points bonus multiplicateur boost"),
    ("Montrer mon niveau en haut de la fenêtre", P::Feats, "badge emblème"),
    ("Montrer ma flamme en haut de la fenêtre", P::Feats, "badge série"),
    ("Annoncer les nouveaux succès", P::Feats, "notification trophée"),
    ("Effacer mes succès", P::Feats, "remettre à zéro niveaux flamme"),
    ("Se déconnecter", P::Account, "compte changer spotify"),
    ("Raccourcis du clavier", P::Keys, "touches aide ctrl"),
    ("Nouveautés de chaque version", P::Log, "journal changements ajouté"),
    ("Chercher une mise à jour", P::About, "version nouvelle installer"),
    ("Me prévenir d'une nouvelle version", P::About, "mise à jour notification"),
    ("Fond en plein écran", P::Theme, "animé musique"),
    ("Polices et formes", P::Theme, "arrondi texte caractère"),
    ("Effet de verre", P::Theme, "liquide transparent flou"),
    ("Animations", P::Theme, "vitesse mouvement couper"),
    ("Remettre la disposition de départ", P::Layout, "réinitialiser défaut"),
    ("Remettre la capsule de départ", P::CapShow, "réinitialiser défaut"),
    ("Couleur de la barre du haut", P::TopBar, "noire thème"),
    ("Titre à droite dans le lecteur", P::Layout, "inverser boutons gauche"),
    ("Thèmes à débloquer", P::Feats, "récompenses rang"),
    ("Fonds à débloquer", P::Feats, "récompenses prestige"),
    ("Rangs d'écoute", P::Feats, "bronze argent or platine diamant légende"),
    ("Compter mon temps d'écoute", P::Feats, "titres mesure arrêter"),
    ("Pas de capsule", P::CapShow, "désactiver enlever"),
];
fn plain(t: &str) -> String {
    deunicode::deunicode(t).to_lowercase()
}
/// Les réglages qui répondent à ces mots, les plus proches d'abord.
fn search(q: &str) -> Vec<(&'static str, P)> {
    let q = plain(q);
    let mut words: Vec<&str> = q.split(|c: char| c.is_whitespace() || "'’«»,.".contains(c)).filter(|w| !w.is_empty()).collect();
    // « l' » et « d' » ne disent rien, sauf s'il n'y a encore qu'eux.
    if words.iter().any(|w| w.len() > 1) {
        words.retain(|w| w.len() > 1);
    }
    if words.is_empty() {
        return vec![];
    }
    let mut out: Vec<(usize, usize)> = FIND
        .iter()
        .enumerate()
        .filter_map(|(i, (text, page, more))| {
            let (text, zone) = (plain(text), zone(*page));
            let all = format!("{text} {} {}", plain(more), plain(zone.name));
            // Un début de mot suffit ; au milieu d'un mot, ce serait du hasard.
            let hit = |s: &str, w: &str| s.split(|c: char| !c.is_alphanumeric()).any(|x| x.starts_with(w)) || w.contains('-') && s.contains(w);
            words.iter().all(|w| hit(&all, w)).then(|| (words.iter().filter(|w| !hit(&text, w)).count(), i))
        })
        .collect();
    out.sort();
    out.into_iter().map(|(_, i)| (FIND[i].0, FIND[i].1)).collect()
}

/// Où en est ce réglage, en un ou deux mots.
fn state(app: &App, page: P) -> String {
    let c = &app.cfg;
    let on = |b: bool| if b { "Allumé" } else { "Éteint" }.to_owned();
    match page {
        P::Theme => app.editor.draft.name.clone(),
        P::Progress => bars::ALL.iter().find(|a| a.0 == c.progress).map_or(String::new(), |a| a.1.into()),
        P::Library => if c.library_hidden { "Cachée" } else { "Montrée" }.into(),
        P::TopBar => match c.bar.place { BarPlace::Above => "À part", BarPlace::Merged => "Fondue", BarPlace::Hidden => "Cachée" }.into(),
        P::CapShow if !c.capsule_on => "Éteinte".into(),
        P::CapSize => format!("{} %", c.capsule.scale),
        P::Vinyl => if c.vinyl { let p = app.press(); vinyls::ALL.iter().find(|a| a.0 == p).map_or(String::new(), |a| a.1.into()) } else { "Rangé".into() },
        P::Lyrics => if c.lyrics { "Allumées" } else { "Éteintes" }.into(),
        P::Sea => if c.beat { "En rythme" } else { "Calmes" }.into(),
        P::Veille => if c.veille > 0 { format!("{} min", c.veille) } else { on(false) },
        P::Sound => match c.player { Some(Player::App) => "App Spotify", Some(Player::Soloist) => "Soloist", None => "À choisir" }.into(),
        P::Eq => on(c.eq.on),
        P::Resume => if c.auto_play { "Repart seule" } else { "En pause" }.into(),
        P::Duck => if c.duck { format!("À {} %", c.duck_to) } else { on(false) },
        P::Games => match c.games.len() { 0 => "Aucun".into(), 1 => "1 jeu".into(), n => format!("{n} jeux") },
        P::Pad => if c.pad.on { "Allumée" } else { "Éteinte" }.into(),
        P::Discord => on(c.discord),
        P::Video => if app.ytdlp.is_some() { "Prêt" } else { "À installer" }.into(),
        P::Feats => format!("Niveau {}", app.feats.level().level),
        P::Account => if app.demo { "Démo".into() } else { app.me.name.clone() },
        P::About => crate::install::VERSION.into(),
        _ => String::new(),
    }
}
fn update_ready(app: &App) -> bool {
    matches!(app.update, crate::update::State::Ready(_))
}

pub fn show(app: &mut App, ui: &mut Ui) {
    let th = app.th.clone();
    let all = ui.available_rect_before_wrap();
    let mut go: Option<P> = None;

    // Le titre et la recherche.
    let narrow = all.width() < 700.0;
    let key = ui.scope_id().with("cherche");
    let mut typed: String = ui.data(|d| d.get_temp(key)).unwrap_or_default();
    ui.painter().text(all.left_top(), Align2::LEFT_TOP, "Paramètres", FontId::new(26.0, semi()), th.text.0);
    let long = (all.width() - 190.0).clamp(150.0, 290.0);
    let place = Rect::from_min_size(pos2(all.right() - long - 8.0, all.top() - 1.0), vec2(long, 36.0));
    let mut u = ui.new_child(egui::UiBuilder::new().id_salt("recherche").max_rect(place));
    let f = field(&mut u, &th, &mut typed, "Chercher un réglage", icon::MAGNIFYING_GLASS, long, false);
    let enter = f.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
    if !typed.is_empty() && ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        typed.clear();
    }

    // Les onglets, qui se souviennent chacun de leur dernière page.
    let now = zone(app.set_page);
    let last = |t: Tab| egui::Id::unique(("reglage-vu", t as u8));
    ui.data_mut(|d| d.insert_temp(last(now.tab), app.set_page as u8));
    let row = Rect::from_min_size(all.min + vec2(0.0, 48.0), vec2(all.width(), 38.0));
    let mut u = ui.new_child(egui::UiBuilder::new().id_salt("onglets").max_rect(row));
    let mut tab = now.tab;
    let mut options: Vec<(Tab, &str)> = TABS.to_vec();
    if all.width() < 440.0 {
        options[4].1 = "Jeux";
    }
    if segmented(&mut u, &th, &mut tab, &options) {
        let page = ui.data(|d| d.get_temp::<u8>(last(tab))).and_then(|n| ZONES.iter().find(|z| z.page as u8 == n && z.tab == tab)).or_else(|| ZONES.iter().find(|z| z.tab == tab));
        go = page.map(|z| z.page);
        typed.clear();
    }
    if update_ready(app) && now.tab != Tab::You {
        ui.painter().circle_filled(pos2(u.min_rect().right() - 8.0, u.min_rect().top() + 8.0), 4.0, th.primary.0);
    }
    let body = Rect::from_min_max(pos2(all.left(), row.bottom() + 16.0), all.max);

    if !typed.trim().is_empty() {
        let mut u = ui.new_child(egui::UiBuilder::new().id_salt("trouves").max_rect(body));
        if let Some(p) = results(app, &mut u, &th, &typed, enter) {
            go = Some(p);
            typed.clear();
        }
    } else if narrow {
        // Dans une petite fenêtre, l'image passe au-dessus et tout défile ensemble.
        let mut u = ui.new_child(egui::UiBuilder::new().id_salt("etroit").max_rect(body));
        egui::ScrollArea::vertical().id_salt("page").auto_shrink(false).show(&mut u, |ui| {
            ui.set_max_width(ui.available_width() - 8.0);
            let w = ui.available_width().min(460.0);
            go = go.or(picture(app, ui, &th, now, w, (body.height() * 0.62).min(230.0)));
            ui.add_space(10.0);
            ui.horizontal_wrapped(|ui| {
                for z in ZONES.iter().filter(|z| z.tab == now.tab) {
                    if button(ui, &th, z.ic, z.name, if z.page == now.page { Kind::Main } else { Kind::Quiet }).clicked() {
                        go = Some(z.page);
                    }
                }
            });
            ui.add_space(12.0);
            // Un clic sur l'image descend jusqu'aux réglages, qui sont dessous.
            let down = egui::Id::unique("descendre");
            if ui.data_mut(|d| d.remove_temp::<bool>(down)).is_some() {
                ui.scroll_to_cursor(Some(egui::Align::TOP));
            }
            if go.is_some() {
                ui.data_mut(|d| d.insert_temp(down, true));
            }
            panel(app, ui, &th, now);
        });
    } else {
        // Une page qui a besoin de place la prend à l'image, en douceur.
        let k = ui.ctx().animate_bool_with_time(ui.scope_id().with("large"), now.wide, 0.22 * th.animation);
        let w = egui::lerp((all.width() * 0.46).clamp(300.0, 520.0)..=(all.width() * 0.30).clamp(230.0, 300.0), k);
        let left = Rect::from_min_size(body.min, vec2(w, body.height()));
        let mut u = ui.new_child(egui::UiBuilder::new().id_salt("image").max_rect(left));
        go = go.or(picture(app, &mut u, &th, now, w, body.height() * 0.52));
        u.add_space(12.0);
        go = go.or(rows(app, &mut u, &th, now));
        let (t, down) = fx::progress(ui.ctx(), fx::key("page-reglages"), 0.28).map_or((1.0, 1), |(k, d)| (fx::out(k), d));
        let shift = vec2(0.0, if down == 1 { 14.0 } else { -14.0 } * (1.0 - t));
        let right = Rect::from_min_max(pos2(left.right() + 26.0, body.top()), body.max);
        let mut u = ui.new_child(egui::UiBuilder::new().id_salt(("reglages", now.page as u8)).max_rect(right.translate(shift)));
        u.set_opacity(t);
        egui::ScrollArea::vertical().id_salt("page").auto_shrink(false).show(&mut u, |ui| {
            ui.set_max_width((ui.available_width() - 8.0).min(720.0));
            panel(app, ui, &th, now);
        });
    }
    ui.data_mut(|d| d.insert_temp(key, typed));
    app.feats.page(ZONES.iter().position(|z| z.page == app.set_page).unwrap_or(0), ZONES.len());
    if let Some(p) = go.filter(|p| *p != app.set_page) {
        let at = |p: P| ZONES.iter().position(|z| z.page == p);
        fx::start(ui.ctx(), fx::key("page-reglages"), u32::from(at(p) > at(app.set_page)));
        app.set_page = p;
    }
    ui.allocate_rect(all, Sense::hover());
}

/// Ce que la recherche a trouvé.
fn results(app: &App, ui: &mut Ui, th: &Theme, typed: &str, enter: bool) -> Option<P> {
    let found = search(typed);
    if found.is_empty() {
        empty(ui, th, icon::MAGNIFYING_GLASS, "Aucun réglage trouvé", "Essaie un autre mot, comme « son », « capsule » ou « couleur ».");
        return None;
    }
    let mut pick = enter.then(|| found[0].1);
    egui::ScrollArea::vertical().id_salt("liste").auto_shrink(false).show(ui, |ui| {
        ui.set_max_width((ui.available_width() - 8.0).min(720.0));
        for (i, (text, page)) in found.into_iter().enumerate() {
            let z = zone(page);
            let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 52.0), Sense::click());
            let h = hover_t(ui, &resp);
            ui.painter().rect_filled(r, th.rad(), mix(th.card.0, th.hover.0, h).gamma_multiply(if i == 0 { 1.0 } else { 0.35 + 0.65 * h }));
            ui.painter().text(pos2(r.left() + 26.0, r.center().y), Align2::CENTER_CENTER, z.ic, FontId::proportional(20.0), th.primary.0);
            let value = state(app, page);
            let end = ui.painter().text(pos2(r.right() - 16.0, r.center().y), Align2::RIGHT_CENTER, value, FontId::proportional(13.0), th.text_dim.0).left() - 10.0;
            line(ui, Rect::from_min_max(pos2(r.left() + 52.0, r.top() + 6.0), pos2(end, r.center().y + 2.0)), text, FontId::new(14.5, semi()), th.text.0);
            let tab = TABS.iter().find(|t| t.0 == z.tab).map_or("", |t| t.1);
            line(ui, Rect::from_min_max(pos2(r.left() + 52.0, r.center().y + 2.0), pos2(end, r.bottom() - 6.0)), &format!("{tab}  ›  {}", z.name), FontId::proportional(12.5), th.text_dim.0);
            focus_ring(ui, &resp, r, th.rad(), th);
            label_for(&resp, text);
            if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                pick = Some(page);
            }
        }
    });
    pick
}

/// Les mêmes endroits, en liste, avec leur état. Survoler une ligne allume sa place dans l'image.
fn rows(app: &App, ui: &mut Ui, th: &Theme, now: &Zone) -> Option<P> {
    let list: Vec<&Zone> = ZONES.iter().filter(|z| z.tab == now.tab).collect();
    let high = ((ui.available_height() - 4.0) / list.len() as f32 - 3.0).clamp(26.0, 38.0);
    let mut pick = None;
    ui.spacing_mut().item_spacing.y = 3.0;
    for z in list {
        let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), high), Sense::click());
        let on = ui.ctx().animate_bool(resp.id.with("ici"), z.page == now.page);
        let h = hover_t(ui, &resp);
        ui.painter().rect_filled(r, th.rad(), mix(th.hover.0.gamma_multiply(0.7 * h), th.selected.0, on));
        ui.painter().rect_filled(Rect::from_center_size(pos2(r.left() + 3.0, r.center().y), vec2(3.0, 18.0 * on)), 2, th.primary.0);
        let c = mix(th.text_dim.0, th.text.0, on.max(h));
        ui.painter().text(pos2(r.left() + 24.0, r.center().y), Align2::CENTER_CENTER, z.ic, FontId::proportional(17.0), mix(c, th.primary.0, on));
        let mut end = r.right() - 12.0;
        if z.page == P::About && update_ready(app) {
            ui.painter().circle_filled(pos2(end - 4.0, r.center().y), 4.0, th.primary.0);
        } else {
            let name = ui.painter().layout_no_wrap(z.name.into(), FontId::new(14.0, semi()), c).size().x;
            let g = ui.painter().layout_no_wrap(state(app, z.page), FontId::proportional(12.5), th.text_dim.0);
            // L'état ne s'affiche que s'il tient à côté du nom.
            if g.size().x + name + 66.0 < r.width() {
                end -= g.size().x;
                ui.painter().galley(pos2(end, r.center().y - g.size().y / 2.0), g, th.text_dim.0);
            }
        }
        line(ui, Rect::from_min_max(pos2(r.left() + 44.0, r.top()), pos2(end - 8.0, r.bottom())), z.name, FontId::new(14.0, semi()), c);
        focus_ring(ui, &resp, r, th.rad(), th);
        label_for(&resp, z.name);
        if resp.hovered() {
            // Le numéro se lit avant : demandé pendant l'écriture, il bloquerait tout.
            let pass = ui.ctx().cumulative_pass_nr();
            ui.data_mut(|d| d.insert_temp(egui::Id::unique("zone-survol"), (z.page as u8, pass)));
        }
        if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
            pick = Some(z.page);
        }
    }
    pick
}

/// La page de réglages d'un endroit.
fn panel(app: &mut App, ui: &mut Ui, th: &Theme, z: &Zone) {
    ui.label(egui::RichText::new(z.name).font(FontId::new(21.0, semi())));
    dim(ui, th, z.about);
    ui.add_space(12.0);
    match z.page {
        P::Eq => super::eq::page(app, ui, th),
        P::Layout => super::arrange::page(app, ui, th),
        P::Pad => super::pads::page(app, ui, th),
        P::Feats => super::feats::page(app, ui, th),
        P::Progress => bars::picker(app, ui, th),
        p => super::setup::page(app, ui, th, p),
    }
    ui.add_space(24.0);
}

/// Un endroit de l'image, et où poser son nom dedans : au milieu, ou là où il ne cache rien.
type Spot = (P, Rect, [f32; 2]);
const MID: [f32; 2] = [0.5, 0.5];
/// L'image de l'onglet et ses endroits à cliquer.
fn picture(app: &mut App, ui: &mut Ui, th: &Theme, now: &Zone, w: f32, most: f32) -> Option<P> {
    let high = (w * 0.62).min(most.max(120.0));
    let (all, _) = ui.allocate_exact_size(vec2(w, high), Sense::hover());
    let time = if th.animation > 0.0 { ui.input(|i| i.time) as f32 } else { 0.0 };
    let rad = CornerRadius::same(12);
    ui.painter().rect(all, rad, mix(th.bg.0, th.panel.0.to_opaque(), 0.35), Stroke::new(1.0, th.line.0), StrokeKind::Inside);
    let mut spots: Vec<Spot> = vec![];
    // Ce qui est dessiné reste dans le cadre.
    let clip = ui.clip_rect();
    ui.set_clip_rect(clip.intersect(all.shrink(1.0)));
    match now.tab {
        Tab::Window => window(app, ui, th, all.shrink(8.0), time, &mut spots),
        Tab::Capsule => capsule(app, ui, th, all, &mut spots),
        Tab::Full => full(app, ui, th, all.shrink(1.0), time, &mut spots),
        Tab::Sound => sound(app, ui, th, all, time, &mut spots),
        Tab::Pc => pc(app, ui, th, all, time, &mut spots),
        Tab::You => you(app, ui, th, all, time, &mut spots),
    }
    ui.set_clip_rect(clip);
    if th.animation > 0.0 && ui.input(|i| i.focused) {
        ui.ctx().request_repaint_after_secs(1.0 / 30.0);
    }

    // Les plus petits passent devant : un grand endroit ne doit pas en couvrir un petit.
    spots.sort_by(|a, b| b.1.area().total_cmp(&a.1.area()));
    let pass = ui.ctx().cumulative_pass_nr();
    let from_row = ui.data(|d| d.get_temp::<(u8, u64)>(egui::Id::unique("zone-survol"))).filter(|x| pass.saturating_sub(x.1) <= 2).map(|x| x.0);
    let mut pick = None;
    for (page, r, at) in spots {
        let z = zone(page);
        let resp = ui.interact(r, ui.scope_id().with(("zone", page as u8)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
        let on = ui.ctx().animate_bool(resp.id.with("ici"), page == now.page);
        let h = ui.ctx().animate_bool_responsive(resp.id.with("survol"), resp.hovered() || from_row == Some(page as u8));
        let rad = 8.0;
        let ring = r.shrink(1.0);
        ui.painter().rect_filled(ring, CornerRadius::same(rad as u8), th.primary.0.gamma_multiply(0.22 * on + 0.16 * h * (1.0 - on)));
        if on > 0.5 || h > 0.5 {
            ui.painter().rect_stroke(ring, CornerRadius::same(rad as u8), Stroke::new(2.0, mix(th.primary.0, th.text.0, 0.25 * h)), StrokeKind::Inside);
        } else {
            // Des pointillés disent qu'on peut cliquer là.
            let c = ring.shrink(0.5);
            let round = |c: egui::Pos2, a: f32| (0..=4).map(move |k| c + Vec2::angled(a + PI / 2.0 * k as f32 / 4.0) * rad);
            let edge: Vec<_> = round(c.min + vec2(rad, rad), PI).chain(round(c.right_top() + vec2(-rad, rad), PI * 1.5)).chain(round(c.max - vec2(rad, rad), 0.0)).chain(round(c.left_bottom() + vec2(rad, -rad), PI / 2.0)).chain([pos2(c.left(), c.top() + rad)]).collect();
            ui.painter().extend(egui::Shape::dashed_line(&edge, Stroke::new(1.2, th.primary.0.gamma_multiply(0.75)), 4.0, 4.0));
        }
        // Le nom si la place suffit, sinon le signe seul.
        let ink = if on > 0.5 { Theme::on(th.primary.0) } else { th.text.0 };
        let g = ui.painter().layout_no_wrap(z.name.into(), FontId::new(12.0, semi()), ink);
        let named = g.size().x + 18.0 <= r.width() && r.height() >= 20.0;
        let size = if named { g.size() + vec2(16.0, 7.0) } else { Vec2::splat(24.0) };
        let room = r.shrink2((size / 2.0 + Vec2::splat(4.0)).min(r.size() / 2.0));
        let chip = Rect::from_center_size(room.min + room.size() * Vec2::from(at), size);
        ui.painter().rect_filled(chip, CornerRadius::same((size.y / 2.0) as u8), mix(mix(th.bg.0, th.panel.0.to_opaque(), 0.4).gamma_multiply(0.90), th.primary.0, on));
        if named {
            ui.painter().galley(chip.center() - g.size() / 2.0, g, ink);
        } else {
            ui.painter().text(chip.center(), Align2::CENTER_CENTER, z.ic, FontId::proportional(14.0), ink);
        }
        focus_ring(ui, &resp, ring, CornerRadius::same(rad as u8), th);
        label_for(&resp, z.name);
        if if named { resp } else { resp.on_hover_text(z.name) }.clicked() {
            pick = Some(page);
        }
    }
    if now.tab == Tab::Capsule {
        ui.add_space(4.0);
        let key = egui::Id::unique("etat-apercu");
        let mut state: u8 = ui.data(|d| d.get_temp(key)).unwrap_or(0);
        segmented(ui, th, &mut state, &[(0, "Au repos"), (1, "Nouveau titre"), (2, "Ouverte")]);
        ui.data_mut(|d| d.insert_temp(key, state));
    }
    pick
}

/// La vraie fenêtre en petit : ta disposition, tes couleurs, ta barre.
fn window(app: &mut App, ui: &mut Ui, th: &Theme, all: Rect, time: f32, spots: &mut Vec<Spot>) {
    let top = Rect::from_min_size(all.min, vec2(all.width(), (all.height() * 0.10).max(20.0)));
    let (l, library) = (app.cfg.layout.clone(), !app.cfg.library_hidden);
    let p = ui.painter().clone();
    p.rect_filled(top.shrink(1.0), 4, if app.cfg.bar.themed { th.bg.0 } else { Color32::from_rgb(8, 10, 14) });
    let gap = |r: Rect| r.shrink(2.0);
    let rest = Rect::from_min_max(pos2(all.left(), top.bottom() + 2.0), all.max);
    for (b, r) in super::arrange::places(&l, library, rest) {
        let r = gap(r);
        super::arrange::block(&p, th, b, r, &l, true, 1.0);
        let faint = |k: f32| th.text_dim.0.gamma_multiply(k);
        match b {
            Block::Page => {
                // Un aperçu du fond animé, puis des rangées de pochettes.
                if th.decor != crate::theme::Decor::None {
                    super::decor::sample(ui, th, th.decor, r, 6.0, th.panel.0, &app.cfg.back.mix);
                }
                let n = (r.width() / 62.0).floor().clamp(2.0, 6.0);
                let w = (r.width() - 16.0 - 8.0 * (n - 1.0)) / n;
                for j in 0..2 {
                    for i in 0..n as usize {
                        let c = [th.primary.0, th.secondary.0, th.tertiary.0, th.alternate.0, th.info.0][(i + j * 2) % 5];
                        let at = Rect::from_min_size(r.min + vec2(8.0 + i as f32 * (w + 8.0), 10.0 + j as f32 * r.height() * 0.5), vec2(w, r.height() * 0.32));
                        p.rect_filled(at, 4, c.gamma_multiply(0.45));
                        p.rect_filled(Rect::from_min_size(at.left_bottom() + vec2(0.0, 4.0), vec2(w * 0.7, 3.0)), 1, faint(0.5));
                    }
                }
                spots.push((P::Theme, r, MID));
            }
            Block::Library => {
                for k in 0..((r.height() - 12.0) / 17.0).max(0.0) as usize {
                    let y = r.top() + 8.0 + k as f32 * 17.0;
                    p.rect_filled(Rect::from_min_size(pos2(r.left() + 6.0, y), Vec2::splat(11.0)), 2, [th.secondary.0, th.tertiary.0, th.alternate.0, th.info.0][k % 4].gamma_multiply(0.7));
                    p.rect_filled(Rect::from_min_size(pos2(r.left() + 21.0, y + 4.0), vec2((r.width() - 30.0).max(2.0) * [0.9, 0.6, 0.75][k % 3], 3.5)), 1, faint(0.6));
                }
                spots.push((P::Library, r, MID));
            }
            Block::Rail => {
                let tall = r.height() > r.width();
                let long = if tall { r.height() } else { r.width() };
                let n = (long / 20.0).floor().clamp(1.0, 7.0);
                for k in 0..n as usize {
                    let at = (k as f32 + 0.5) * long / n;
                    p.circle_filled(if tall { pos2(r.center().x, r.top() + at) } else { pos2(r.left() + at, r.center().y) }, 3.0, faint(0.9));
                }
                spots.push((P::Layout, r, MID));
            }
            Block::Player => {
                // La barre laisse la droite au nom.
                let bar = Rect::from_min_max(pos2(r.left() + if l.swapped { 14.0 } else { 34.0 }, r.center().y - 12.0), pos2(r.left() + (r.width() * 0.60).max(60.0), r.center().y + 12.0));
                bars::sample(ui, th, app.cfg.progress, bar, 0.42 + 0.06 * (time * 0.5).sin(), time);
                p.rect_filled(Rect::from_center_size(pos2(if l.swapped { r.right() - 16.0 } else { r.left() + 16.0 }, r.center().y), Vec2::splat((r.height() * 0.6).min(20.0))), 3, th.secondary.0.gamma_multiply(0.8));
                spots.push((P::Progress, r, [0.97, 0.5]));
            }
            Block::Search => {
                p.rect_filled(Rect::from_center_size(r.center(), vec2(r.width() * 0.4, (r.height() * 0.5).max(4.0))), 6, faint(0.28));
            }
        }
    }
    // Les trois boutons à droite ouvrent et ferment ; le reste de la ligne est la barre elle-même.
    let doors = Rect::from_min_max(pos2(top.right() - (top.width() * 0.40).max(60.0), top.top()), top.max);
    for (k, c) in [0xf2b84bu32, 0x43c98e, 0xf0647a].into_iter().enumerate() {
        let [_, r, g, b] = c.to_be_bytes();
        p.circle_filled(pos2(top.right() - 34.0 + 12.0 * k as f32, top.center().y), 3.4, Color32::from_rgb(r, g, b));
    }
    spots.push((P::TopBar, Rect::from_min_max(top.min, pos2(doors.left() - 2.0, top.bottom())), MID));
    spots.push((P::Window, doors, [0.0, 0.5]));
}

/// La vraie capsule, posée sur un bureau.
fn capsule(app: &mut App, ui: &mut Ui, th: &Theme, all: Rect, spots: &mut Vec<Spot>) {
    let p = ui.painter().clone();
    p.rect_filled(all, 12, mix(th.bg.0, th.secondary.0, 0.45));
    // Un fond clair et sombre à la fois : la transparence se voit.
    for (i, c) in [th.tertiary.0, th.alternate.0, th.primary.0, th.bg.0].into_iter().enumerate() {
        p.circle_filled(pos2(all.left() + all.width() * (0.16 + 0.23 * i as f32), all.center().y + if i % 2 == 0 { -14.0 } else { 18.0 }), 40.0, c.gamma_multiply(0.70));
    }
    let state: u8 = ui.data(|d| d.get_temp(egui::Id::unique("etat-apercu"))).unwrap_or(0);
    let s = ui.scope(|ui| {
        ui.multiply_opacity(if app.cfg.capsule_on { 1.0 } else { 0.3 });
        super::island::preview(app, ui, all.shrink2(vec2(0.0, 40.0)), state)
    }).inner;
    let chip = |x: f32, y: f32, w: f32| Rect::from_center_size(all.min + all.size() * vec2(x, y), vec2(w, 26.0));
    let y = (20.0 / all.height()).max(0.10);
    spots.push((P::CapLook, chip(0.20, y, 84.0), MID));
    spots.push((P::CapSize, chip(0.80, y, 72.0), MID));
    spots.push((P::CapDo, chip(0.5, 1.0 - y, 124.0), MID));
    // Son nom irait sur les textes de la capsule : il est accroché dessous.
    let low = (s.bottom() + 5.0).min(all.bottom() - all.height() * y - 42.0);
    spots.push((P::CapShow, Rect::from_center_size(pos2(all.center().x, low + 13.0), vec2(86.0, 26.0)), MID));
}

/// Le plein écran : le vinyle choisi, des paroles, les vagues.
fn full(app: &mut App, ui: &mut Ui, th: &Theme, all: Rect, time: f32, spots: &mut Vec<Spot>) {
    let p = ui.painter().clone();
    let at = |x: f32, y: f32| all.min + all.size() * vec2(x, y);
    p.rect_filled(all, 11, mix(th.bg.0, th.primary.0, 0.12));
    for (k, (c, base)) in [(th.tertiary.0, 0.70), (th.secondary.0, 0.77), (th.primary.0, 0.85)].into_iter().enumerate() {
        let beat = if app.cfg.beat { 1.0 + 0.7 * (time * 5.0 + k as f32).sin().max(0.0) } else { 1.0 };
        let mut m = egui::Mesh::default();
        const N: u32 = 48;
        for i in 0..=N {
            let x = i as f32 / N as f32;
            let y = base + 0.022 * beat * (x * TAU * (1.2 + 0.3 * k as f32) + time * (0.5 + 0.2 * k as f32)).sin();
            m.colored_vertex(at(x, y), mix(th.bg.0, c, 0.42));
            m.colored_vertex(at(x, 1.0), mix(th.bg.0, c, 0.26));
        }
        (0..N * 2).for_each(|i| m.add_triangle(i, i + 1, i + 2));
        p.add(m);
    }
    let side = (all.height() * 0.42).min(all.width() * 0.26);
    let img = Rect::from_center_size(at(0.29, 0.36), Vec2::splat(side));
    let (small, large) = app.now.track.as_ref().map_or((None, None), |t| (t.cover.small.clone(), t.cover.large.clone()));
    if app.cfg.vinyl {
        let art = large.as_deref().and_then(|u| app.images.get(u));
        vinyls::disc(ui, app.press(), pos2(img.left(), img.center().y), side * 0.47, time * TAU / 6.0, [th.primary.0, th.secondary.0, th.tertiary.0], th.bg.0, art);
    }
    cover(ui, &mut app.images, th, large.as_deref().or(small.as_deref()), img, false, icon::MUSIC_NOTE);
    for i in 0..5 {
        let on = app.cfg.lyrics && i == (time * 0.6) as usize % 5;
        let long = [0.34, 0.26, 0.37, 0.22, 0.31][i];
        let r = Rect::from_min_size(at(0.56, 0.15 + 0.10 * i as f32), vec2(all.width() * long, (all.height() * 0.032).max(3.0)));
        p.rect_filled(r, 2, th.text.0.gamma_multiply(if !app.cfg.lyrics { 0.10 } else if on { 0.95 } else { 0.32 }));
    }
    p.text(at(0.955, 0.07), Align2::CENTER_CENTER, icon::MOON, FontId::new(15.0, fill()), th.text.0.gamma_multiply(if app.cfg.veille > 0 { 0.9 } else { 0.35 }));
    spots.push((P::Vinyl, Rect::from_min_max(pos2(img.left() - side * 0.52, img.top() - 7.0), img.max + vec2(7.0, 7.0)), [0.5, 0.95]));
    spots.push((P::Lyrics, Rect::from_min_max(at(0.53, 0.13), at(0.975, 0.63)), MID));
    spots.push((P::Sea, Rect::from_min_max(at(0.02, 0.69), at(0.98, 0.97)), MID));
    spots.push((P::Veille, Rect::from_min_size(at(0.985, 0.02) - vec2(136.0, 0.0), vec2(136.0, all.height() * 0.095)), [0.0, 0.5]));
}

/// Une enceinte, une table d'égaliseur, un bouton lecture et un casque.
fn sound(app: &mut App, ui: &mut Ui, th: &Theme, all: Rect, time: f32, spots: &mut Vec<Spot>) {
    let p = ui.painter().clone();
    let at = |x: f32, y: f32| all.min + all.size() * vec2(x, y);
    let live = if app.now.playing { 1.0 } else { 0.0 };
    // L'enceinte : ses membranes battent quand la musique joue.
    let body = Rect::from_min_max(at(0.05, 0.08), at(0.38, 0.92));
    p.rect(body, 14, mix(th.card.0, th.bg.0, 0.35), Stroke::new(1.0, th.line.0), StrokeKind::Inside);
    for (y, r, speed) in [(0.24, 0.17, 9.0), (0.66, 0.34, 5.0)] {
        let c = pos2(body.center().x, body.top() + body.height() * y);
        let r = body.width() * r * (1.0 + 0.045 * live * (time * speed).sin().max(0.0));
        p.circle(c, r, mix(th.bg.0, Color32::BLACK, 0.3), Stroke::new(3.0, mix(th.selected.0, th.primary.0, 0.45)));
        p.circle_filled(c, r * 0.66, mix(th.selected.0, th.bg.0, 0.4));
        p.circle_filled(c, r * 0.30, th.primary.0);
    }
    spots.push((P::Sound, body, [0.5, 0.36]));
    // Les dix vrais curseurs de l'égaliseur.
    let desk = Rect::from_min_max(at(0.42, 0.08), at(0.95, 0.52));
    p.rect(desk, 12, th.card.0, Stroke::new(1.0, th.line.0), StrokeKind::Inside);
    let lit = if app.cfg.eq.on { th.primary.0 } else { th.text_dim.0 };
    for (i, g) in app.cfg.eq.gains.iter().enumerate() {
        let x = egui::lerp(desk.left() + 14.0..=desk.right() - 14.0, i as f32 / 9.0);
        let (a, b) = (desk.top() + 14.0, desk.bottom() - 14.0);
        p.vline(x, a..=b, Stroke::new(2.0, th.selected.0));
        let y = egui::lerp(b..=a, 0.5 + 0.45 * g / crate::eq::MAX);
        p.rect_filled(Rect::from_center_size(pos2(x, y), vec2(11.0, 6.0)), 2, lit);
    }
    spots.push((P::Eq, desk, [0.5, 0.95]));
    let play = Rect::from_min_max(at(0.42, 0.58), at(0.67, 0.92));
    p.rect(play, 12, th.card.0, Stroke::new(1.0, th.line.0), StrokeKind::Inside);
    let (c, tone) = (play.center() - vec2(0.0, play.height() * 0.15), if app.cfg.auto_play { th.primary.0 } else { th.selected.0 });
    p.circle_filled(c, play.height() * 0.27, tone);
    p.text(c, Align2::CENTER_CENTER, icon::PLAY, FontId::new((play.height() * 0.24).max(6.0), fill()), Theme::on(tone));
    spots.push((P::Resume, play, [0.5, 0.95]));
    let call = Rect::from_min_max(at(0.70, 0.58), at(0.95, 0.92));
    p.rect(call, 12, th.card.0, Stroke::new(1.0, th.line.0), StrokeKind::Inside);
    for k in 0..3 {
        let r = call.height() * (0.12 + 0.08 * k as f32) + if app.cfg.duck { 2.0 * (time * 4.0 - k as f32).sin() } else { 0.0 };
        p.circle_stroke(call.center() - vec2(0.0, call.height() * 0.13), r, Stroke::new(2.0, th.info.0.gamma_multiply(if app.cfg.duck { 0.8 - 0.22 * k as f32 } else { 0.18 })));
    }
    spots.push((P::Duck, call, [0.5, 0.95]));
}

/// Un bureau : l'écran et son jeu, la manette, une bulle de Discord et une vidéo.
fn pc(app: &mut App, ui: &mut Ui, th: &Theme, all: Rect, time: f32, spots: &mut Vec<Spot>) {
    let p = ui.painter().clone();
    let at = |x: f32, y: f32| all.min + all.size() * vec2(x, y);
    let screen = Rect::from_min_max(at(0.05, 0.07), at(0.62, 0.62));
    p.rect_filled(Rect::from_min_max(at(0.29, 0.60), at(0.38, 0.70)), 0, th.selected.0);
    p.rect_filled(Rect::from_min_max(at(0.22, 0.685), at(0.45, 0.715)), 3, th.selected.0);
    p.rect_filled(screen, 8, mix(th.selected.0, th.text.0, 0.12));
    let glass = screen.shrink(5.0);
    p.rect_filled(glass, 4, mix(th.bg.0, th.info.0, 0.30));
    let q = |x: f32, y: f32| glass.min + glass.size() * vec2(x, y);
    p.circle_filled(q(0.76, 0.28), glass.height() * 0.11, th.warning.0.gamma_multiply(0.9));
    for (pts, c) in [([q(0.0, 0.86), q(0.27, 0.36), q(0.56, 0.86)], th.secondary.0), ([q(0.34, 0.86), q(0.66, 0.48), q(1.0, 0.86)], th.primary.0)] {
        p.add(egui::Shape::convex_polygon(pts.to_vec(), mix(th.bg.0, c, 0.55), Stroke::NONE));
    }
    p.rect_filled(Rect::from_min_max(q(0.0, 0.85), q(1.0, 1.0)), CornerRadius { sw: 4, se: 4, ..Default::default() }, mix(th.bg.0, th.success.0, 0.45));
    // Le héros du jeu saute de temps en temps.
    let hop = ((time * 1.4).sin().max(0.0) * 3.0 - 1.6).max(0.0);
    p.rect_filled(Rect::from_center_size(q(0.18 + 0.05 * (time * 0.7).sin(), 0.80) - vec2(0.0, 9.0 * hop), Vec2::splat(9.0)), 2, th.text.0);
    spots.push((P::Games, screen, MID));
    let bubble = Rect::from_min_max(at(0.66, 0.07), at(0.95, 0.40));
    p.rect(bubble, 14, Color32::from_rgb(0x4a, 0x57, 0xd8).gamma_multiply(if app.cfg.discord { 0.9 } else { 0.4 }), Stroke::NONE, StrokeKind::Inside);
    p.text(bubble.center() - vec2(0.0, bubble.height() * 0.27), Align2::CENTER_CENTER, icon::DISCORD_LOGO, FontId::new((bubble.height() * 0.28).max(12.0), fill()), Color32::WHITE);
    spots.push((P::Discord, bubble, [0.5, 0.88]));
    let film = Rect::from_min_max(at(0.66, 0.45), at(0.95, 0.70));
    p.rect(film, 6, mix(th.card.0, Color32::BLACK, 0.35), Stroke::new(1.0, th.line.0), StrokeKind::Inside);
    let n = 8;
    for i in 0..n {
        let x = film.left() + film.width() * ((i as f32 + 0.5 + (time * 0.4).fract()) / n as f32).fract();
        for y in [film.top() + 5.0, film.bottom() - 5.0] {
            p.rect_filled(Rect::from_center_size(pos2(x.clamp(film.left() + 5.0, film.right() - 5.0), y), vec2(5.0, 4.0)), 1, th.text_dim.0.gamma_multiply(0.7));
        }
    }
    spots.push((P::Video, film, MID));
    let pad = Rect::from_min_max(at(0.10, 0.755), at(0.90, 0.965));
    p.rect(pad, 14, th.card.0, Stroke::new(1.0, th.line.0), StrokeKind::Inside);
    for x in [0.14, 0.86] {
        p.text(pos2(egui::lerp(pad.left()..=pad.right(), x), pad.center().y), Align2::CENTER_CENTER, icon::GAME_CONTROLLER, FontId::new((pad.height() * 0.62).min(34.0), fill()), if app.cfg.pad.on { th.primary.0 } else { th.text_dim.0 });
    }
    spots.push((P::Pad, pad, MID));
}

/// Une carte à ton nom : ton emblème, ta flamme, ton compte.
fn you(app: &mut App, ui: &mut Ui, th: &Theme, all: Rect, time: f32, spots: &mut Vec<Spot>) {
    let p = ui.painter().clone();
    let at = |x: f32, y: f32| all.min + all.size() * vec2(x, y);
    let card = |r: Rect| p.rect(r, 12, th.card.0, Stroke::new(1.0, th.line.0), StrokeKind::Inside);
    let (l, prestige, f) = (app.feats.level(), app.feats.prestige(), app.feats.flame());
    let feats = Rect::from_min_max(at(0.05, 0.07), at(0.52, 0.93));
    card(feats);
    let r = (feats.width() * 0.32).min(feats.height() * 0.27);
    let c = pos2(feats.center().x, feats.top() + r + feats.height() * 0.07);
    super::feats::emblem(ui, c, r, prestige, (l.have / l.need) as f32, 1.0);
    p.text(c - vec2(0.0, if prestige > 0 { r * 0.12 } else { 0.0 }), Align2::CENTER_CENTER, l.level.to_string(), FontId::new(r * if l.level > 99 { 0.50 } else { 0.62 }, semi()), Color32::WHITE);
    let base = pos2(feats.center().x, feats.bottom() - feats.height() * 0.05);
    super::feats::flame(&p, base, feats.height() * 0.20, f.days, time);
    spots.push((P::Feats, feats, [0.5, 0.66]));
    let who = Rect::from_min_max(at(0.56, 0.07), at(0.95, 0.31));
    card(who);
    spots.push((P::Account, who, MID));
    let keys = Rect::from_min_max(at(0.56, 0.355), at(0.95, 0.595));
    card(keys);
    let w = (keys.width() - 20.0) / 8.0;
    for j in 0..3 {
        for i in 0..8 {
            let k = Rect::from_min_size(keys.min + vec2(10.0 + i as f32 * w, 8.0 + j as f32 * (keys.height() - 14.0) / 3.0), vec2(w - 3.0, (keys.height() - 14.0) / 3.0 - 3.0));
            // Une touche s'enfonce, puis une autre.
            let down = (time * 2.0) as usize * 7 % 24 == j * 8 + i;
            p.rect_filled(k, 2, if down { th.primary.0 } else { th.selected.0.gamma_multiply(0.8) });
        }
    }
    spots.push((P::Keys, keys, MID));
    let (log, about) = (Rect::from_min_max(at(0.56, 0.64), at(0.95, 0.765)), Rect::from_min_max(at(0.56, 0.805), at(0.95, 0.93)));
    for r in [log, about] {
        card(r);
    }
    spots.push((P::Log, log, MID));
    spots.push((P::About, about, MID));
    if update_ready(app) {
        p.circle_filled(about.right_top() + vec2(-8.0, 8.0), 4.0, th.primary.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn chaque_page_a_sa_place_et_se_trouve() {
        for (i, a) in ZONES.iter().enumerate() {
            assert!(ZONES[..i].iter().all(|b| b.page != a.page && b.name != a.name), "{}", a.name);
            assert!(FIND.iter().any(|f| f.1 == a.page), "{} ne se trouve pas", a.name);
            assert!(search(a.name).iter().any(|f| f.1 == a.page), "{} ne répond pas à son nom", a.name);
        }
        assert!(TABS.iter().all(|t| (4..=6).contains(&ZONES.iter().filter(|z| z.tab == t.0).count())));
        assert!(ZONES.len() <= 32, "le succès « Curieux » les compte dans 32 cases");
    }
    #[test]
    fn la_recherche_comprend() {
        let first = |q: &str| search(q).first().map(|f| f.1);
        assert_eq!((first("égaliseur"), first("EGALISEUR")), (Some(P::Eq), Some(P::Eq)));
        for (q, p) in [("demarrer", P::Window), ("zoom", P::Theme), ("ps5", P::Pad), ("bass boost", P::Eq), ("deconnecter", P::Account), ("galaxie", P::Vinyl), ("yt-dlp", P::Video), ("traduire", P::Lyrics), ("perles", P::Progress), ("flamme", P::Feats)] {
            assert_eq!(first(q), Some(p), "{q}");
        }
        assert!(search("  ").is_empty() && search("xyz").is_empty());
        // Un morceau de mot pris au milieu ne compte pas.
        assert!(!search("eur").iter().any(|f| f.1 == P::Eq));
    }
}
