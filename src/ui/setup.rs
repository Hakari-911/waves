//! Connexion, installation du lecteur et paramètres.
use super::video::notice;
use super::*;
use crate::app::{SetPage, App, AppState, Session, SoloState};
use crate::config::{BarButtons, BarPlace, Capsule, Look, Player};
use crate::theme::Hex;
use crate::{auth, player_app};

pub fn login(app: &mut App, ui: &mut Ui) {
    let th = app.th.clone();
    let area = ui.available_rect_before_wrap();
    let w = 520.0f32.min(area.width() - 40.0);
    // Hauteur mesurée à l'image précédente, pour centrer le panneau.
    let id = egui::Id::unique("hauteur-connexion");
    let tall: f32 = ui.data(|d| d.get_temp(id)).unwrap_or(560.0);
    let top = ((area.height() - tall) / 2.0).max(10.0);
    let r = Rect::from_min_max(pos2(area.center().x - w / 2.0, area.top() + top), pos2(area.center().x + w / 2.0, area.bottom() - 6.0));
    let mut ui = ui.new_child(egui::UiBuilder::new().id_salt("connexion").max_rect(r));
    let used = egui::ScrollArea::vertical().show(&mut ui, |ui| {
        let under = ui.painter().add(egui::Shape::Noop);
        let out = egui::Frame::new().fill(th.panel.0).stroke(Stroke::new(1.0, th.line.0)).corner_radius(CornerRadius::same((th.radius * 1.6) as u8)).inner_margin(28).show(ui, |ui| {
            let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 48.0), Sense::hover());
            logo(ui, pos2(r.left() + 22.0, r.center().y), 42.0);
            ui.painter().text(pos2(r.left() + 54.0, r.center().y), Align2::LEFT_CENTER, "Waves", FontId::new(28.0, semi()), th.text.0);
            dim(ui, &th, "Ta musique Spotify, à tes couleurs. Il faut un compte Premium.");
            ui.add_space(12.0);
            if matches!(app.session, Session::Waiting(_)) {
                ui.horizontal(|ui| {
                    ui.add(egui::Spinner::new().color(th.primary.0));
                    ui.label("Accepte la connexion dans ton navigateur : Waves s'ouvre ensuite tout seul.");
                });
                if app.setup.is_some() {
                    ui.add_space(6.0);
                    dim(ui, &th, "Si la page dit « Invalid client », tu as copié le « Client secret » : copie plutôt le « Client ID », Waves recommence tout seul.");
                }
                ui.add_space(10.0);
                if button(ui, &th, "", "Annuler", Kind::Quiet).clicked() {
                    app.acts.push(Action::CancelLogin);
                }
                return;
            }
            let known = crate::clipboard::is_client_id(app.cfg.client_id.trim());
            if app.setup.is_none() && !known {
                step(ui, &th, "1", "Clique sur « Commencer »", "Waves ouvre la page de Spotify et copie l'adresse à y coller. C'est gratuit, une seule fois.");
                ui.add_space(4.0);
                step(ui, &th, "2", "Remplis la page", "Un nom au choix, l'adresse, et la case « Web API ». Waves te guide.");
                ui.add_space(4.0);
                step(ui, &th, "3", "Copie ton « Client ID »", "Waves le repère et te connecte.");
                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    if button(ui, &th, icon::ARROW_SQUARE_OUT, "Commencer", Kind::Main).clicked() {
                        app.acts.push(Action::Setup);
                    }
                    if button(ui, &th, "", "Essayer sans compte", Kind::Quiet).clicked() {
                        app.acts.push(Action::Demo);
                    }
                });
                ui.add_space(10.0);
                let wide = ui.available_width();
                field(ui, &th, &mut app.cfg.client_id, "Déjà un Client ID ? Colle-le ici", icon::IDENTIFICATION_CARD, wide, false);
                if let Some(e) = &app.login_error {
                    ui.add_space(4.0);
                    notice(ui, &th, th.error.0, icon::WARNING_CIRCLE, e, |_| {});
                }
                ui.add_space(8.0);
                ui.label(egui::RichText::new("Waves est une app indépendante, ni créée ni approuvée par Spotify.").size(12.0).color(th.text_dim.0));
                return;
            }
            if app.setup.is_some() {
                step(ui, &th, "1", "Donne un nom et une description", "Ce que tu veux, par exemple « Ma musique ».");
                step(ui, &th, "2", "Colle l'adresse dans « Redirect URIs », puis « Add »", "Elle est déjà copiée : Ctrl + V suffit.");
                copy_box(ui, &th, auth::REDIRECT, &mut app.acts);
                step(ui, &th, "3", "Coche « Web API », accepte, puis « Save »", "Rien d'autre à cocher.");
                step(ui, &th, "4", "Copie le « Client ID »", "Pas le « Client secret », qui ne se donne jamais.");
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.add(egui::Spinner::new().color(th.primary.0));
                    ui.label("J'attends ton Client ID…");
                });
                ui.add_space(4.0);
            }
            let wide = ui.available_width();
            let f = field(ui, &th, &mut app.cfg.client_id, if app.setup.is_some() { "Ou colle-le ici" } else { "Client ID" }, icon::IDENTIFICATION_CARD, wide, false);
            let enter = f.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if let Some(e) = &app.login_error {
                ui.add_space(4.0);
                notice(ui, &th, th.error.0, icon::WARNING_CIRCLE, e, |_| {});
            }
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                if ui.add_enabled_ui(known, |ui| button(ui, &th, icon::SIGN_IN, "Se connecter", Kind::Main).clicked()).inner || enter {
                    app.acts.push(Action::Login);
                }
                if button(ui, &th, icon::ARROW_SQUARE_OUT, if app.setup.is_some() { "Rouvrir la page" } else { "Créer un autre Client ID" }, Kind::Quiet).clicked() {
                    app.acts.push(Action::Setup);
                }
                if button(ui, &th, "", "Essayer sans compte", Kind::Quiet).clicked() {
                    app.acts.push(Action::Demo);
                }
            });
            ui.add_space(8.0);
            ui.label(egui::RichText::new("Waves est une app indépendante, ni créée ni approuvée par Spotify.").size(12.0).color(th.text_dim.0));
        });
        ui.painter().set(under, glass::pane(ui, &th, out.response.rect, th.radius * 1.6));
    });
    let h = used.content_size.y;
    if (h - tall).abs() > 1.0 {
        ui.data_mut(|d| d.insert_temp(id, h));
        ui.ctx().request_repaint();
    }
}
fn step(ui: &mut Ui, th: &Theme, n: &str, title: &str, text: &str) {
    ui.horizontal(|ui| {
        let (r, _) = ui.allocate_exact_size(Vec2::splat(26.0), Sense::hover());
        ui.painter().circle_filled(r.center(), 13.0, th.selected.0);
        ui.painter().text(r.center(), Align2::CENTER_CENTER, n, FontId::new(13.5, semi()), th.text.0);
        ui.label(egui::RichText::new(title).font(FontId::new(15.0, semi())));
    });
    ui.add(egui::Label::new(egui::RichText::new(text).size(13.0).color(th.text_dim.0)).wrap());
}
fn copy_box(ui: &mut Ui, th: &Theme, text: &str, acts: &mut Vec<Action>) {
    ui.horizontal(|ui| {
        egui::Frame::new().fill(th.card.0).stroke(Stroke::new(1.0, th.line.0)).corner_radius(th.rad()).inner_margin(egui::Margin::symmetric(12, 8)).show(ui, |ui| {
            ui.label(egui::RichText::new(text).monospace().size(13.0));
        });
        if icon_btn(ui, th, icon::COPY, 34.0, false, "Copier").clicked() {
            acts.push(Action::Copy(text.into()));
        }
    });
}

/// Rappel sur l'accueil tant que le son de ce PC n'est pas prêt.
/// Annonce une nouvelle version.
pub fn update_notice(ui: &mut Ui, cx: &mut Cx, s: &crate::update::State) {
    use crate::update::State::*;
    let (text, ready) = match s {
        Ready(t) => (format!("Waves {} est disponible.", t.trim_start_matches('v')), true),
        Getting(_) => ("Téléchargement de la nouvelle version. Waves va se rouvrir tout seul.".to_owned(), false),
        _ => return,
    };
    let th = cx.th;
    ui.add_space(6.0);
    notice(ui, th, th.info.0, icon::DOWNLOAD_SIMPLE, &text, |ui| {
        if ready && button(ui, th, "", "Mettre à jour", Kind::Quiet).clicked() {
            cx.act(Action::UpdateGet);
        }
    });
}
pub fn player_notice(ui: &mut Ui, cx: &mut Cx, st: &SoloState, choice: Option<(Player, &AppState)>, output: &str, left: Option<i64>) {
    if output != "ce-pc" || cx.me.id == "demo" && left.is_none_or(|l| l > super::guide::SOON) {
        return;
    }
    let th = cx.th;
    if let (Some((Player::Soloist, _)), Some(l)) = (choice, left.filter(|l| *l <= super::guide::SOON)) {
        ui.add_space(6.0);
        return notice(ui, th, if l <= 0 { th.error.0 } else { th.warning.0 }, icon::TIMER, &super::guide::sentence(l), |ui| {
            if button(ui, th, "", "Mettre à jour", Kind::Quiet).clicked() {
                cx.act(Action::Guide(Some(true)));
            }
        });
    }
    match choice {
        None if *st != SoloState::Ready => {
            ui.add_space(6.0);
            return notice(ui, th, th.info.0, icon::SPEAKER_HIGH, "Pour écouter sur ce PC, choisis d'abord ce qui joue la musique.", |ui| {
                if button(ui, th, "", "Choisir", Kind::Quiet).clicked() {
                    cx.act(Action::Choice(true));
                }
            });
        }
        Some((Player::App, AppState::Failed(e))) => {
            ui.add_space(6.0);
            return notice(ui, th, th.error.0, icon::SPEAKER_HIGH, e, |ui| if button(ui, th, "", "Régler le son", Kind::Quiet).clicked() {
                cx.act(Action::Settings(SetPage::Sound));
            });
        }
        Some((Player::App, _)) => return,
        _ => {}
    }
    let (color, text) = match st {
        SoloState::Ready | SoloState::Starting => return,
        SoloState::Pairing => (cx.th.info.0, "Dernière étape : ouvre l'app Spotify sur ce réseau et choisis l'appareil « Waves »."),
        SoloState::Failed(e) => (cx.th.error.0, e.as_str()),
        _ => (cx.th.info.0, "Pour écouter sur ce PC, il reste à installer le lecteur officiel de Spotify."),
    };
    ui.add_space(6.0);
    notice(ui, th, color, icon::SPEAKER_HIGH, text, |ui| {
        if button(ui, th, "", "Continuer", Kind::Quiet).clicked() {
            cx.act(Action::Guide(Some(false)));
        }
    });
}

/// Les pages, dans l'ordre de la colonne.
pub const PAGES: [(SetPage, &str, &str, &str); 13] = [
    (SetPage::Sound, icon::SPEAKER_HIGH, "Son", "Ce qui joue la musique sur ce PC."),
    (SetPage::Eq, icon::EQUALIZER, "Égaliseur", "Plus de basses, plus d'aigus, ou le son que tu veux."),
    (SetPage::Window, icon::APP_WINDOW, "Fenêtre", "Démarrer, réduire, fermer, et taille de l'interface."),
    (SetPage::Layout, icon::LAYOUT, "Disposition", "La place de chaque bloc, et l'ordre de ce qu'ils contiennent."),
    (SetPage::Capsule, icon::PILL, "Capsule", "Sa couleur, sa taille et ce qu'elle montre."),
    (SetPage::Full, icon::CORNERS_OUT, "Plein écran", "Vinyle, vagues, paroles et écran de veille."),
    (SetPage::Games, icon::GAME_CONTROLLER, "Jeux", "Une playlist par jeu, et la capsule pendant une partie."),
    (SetPage::Discord, icon::DISCORD_LOGO, "Discord", "Les voix, et ce que tes amis voient."),
    (SetPage::Video, icon::FILM_STRIP, "Vidéos", "Retrouver la musique d'une vidéo."),
    (SetPage::Account, icon::USER_CIRCLE, "Compte", "Ta connexion à Spotify."),
    (SetPage::Feats, icon::TROPHY, "Succès", "Tes rangs, et ce qu'il reste à découvrir."),
    (SetPage::Log, icon::CLOCK_COUNTER_CLOCKWISE, "Update log", "Ce qui a changé à chaque version."),
    (SetPage::About, icon::INFO, "Version et aide", "Mises à jour et raccourcis."),
];

pub fn settings(app: &mut App, ui: &mut Ui) {
    let th = app.th.clone();
    let all = ui.available_rect_before_wrap();
    ui.painter().text(all.left_top(), Align2::LEFT_TOP, "Paramètres", FontId::new(26.0, semi()), th.text.0);
    // Dans une petite fenêtre, la colonne ne garde que les icônes.
    let wide = all.width() > 640.0;
    // Les lignes se serrent un peu si la fenêtre est basse.
    let step = ((all.height() - 50.0) / PAGES.len() as f32).clamp(28.0, 42.0);
    let nav = Rect::from_min_size(all.min + vec2(0.0, 48.0), vec2(if wide { 196.0 } else { 44.0 }, PAGES.len() as f32 * step));
    let (left, id) = (ui.ctx().clone(), ui.scope_id().with("colonne"));
    let now = PAGES.iter().position(|p| p.0 == app.set_page).unwrap_or(0);
    // La pastille glisse d'une page à l'autre.
    let y = fx::glide(&left, id, now as f32 * step, 20.0);
    let pill = Rect::from_min_size(nav.min + vec2(0.0, y + 2.0), vec2(nav.width(), step - 4.0));
    ui.painter().rect_filled(pill, th.rad(), th.selected.0);
    ui.painter().rect_filled(Rect::from_center_size(pos2(pill.left() + 3.0, pill.center().y), vec2(3.0, 18.0)), 2, th.primary.0);
    for (i, (page, ic, name, _)) in PAGES.into_iter().enumerate() {
        let row = Rect::from_min_size(nav.min + vec2(0.0, i as f32 * step + 2.0), vec2(nav.width(), step - 4.0));
        let r = ui.interact(row, id.with(i), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
        let (h, on) = (hover_t(ui, &r), ui.ctx().animate_bool(r.id.with("ici"), i == now));
        ui.painter().rect_filled(row, th.rad(), th.hover.0.gamma_multiply(h * (1.0 - on) * 0.7));
        let c = mix(th.text_dim.0, th.text.0, on.max(h));
        let x = if wide { row.left() + 24.0 } else { row.center().x };
        ui.painter().text(pos2(x, row.center().y), Align2::CENTER_CENTER, ic, FontId::proportional(18.0), mix(c, th.primary.0, on));
        if wide {
            ui.painter().text(pos2(row.left() + 44.0, row.center().y), Align2::LEFT_CENTER, name, FontId::new(14.0, semi()), c);
        }
        // Un point signale une nouvelle version.
        if page == SetPage::About && matches!(app.update, crate::update::State::Ready(_)) {
            ui.painter().circle_filled(pos2(row.right() - 12.0, row.center().y), 4.0, th.primary.0);
        }
        focus_ring(ui, &r, row, th.rad(), &th);
        label_for(&r, name);
        let r = if wide { r } else { r.on_hover_text(name) };
        if r.clicked() && app.set_page != page {
            app.set_page = page;
            fx::start(ui.ctx(), fx::key("page-reglages"), u32::from(i > now));
        }
    }

    // La page entre du côté où l'on va dans la colonne.
    let (k, down) = fx::progress(ui.ctx(), fx::key("page-reglages"), 0.28).map_or((1.0, 1), |(k, d)| (fx::out(k), d));
    let area = Rect::from_min_max(pos2(nav.right() + if wide { 28.0 } else { 18.0 }, all.top() + if wide { 4.0 } else { 48.0 }), all.max);
    let shift = vec2(0.0, if down == 1 { 14.0 } else { -14.0 } * (1.0 - k));
    app.feats.page(app.set_page as usize, PAGES.len());
    let (_, _, name, about) = PAGES[now];
    let page = app.set_page;
    let mut u = ui.new_child(egui::UiBuilder::new().id_salt(("reglages", now)).max_rect(area.translate(shift)));
    u.set_opacity(k);
    egui::ScrollArea::vertical().id_salt("page").auto_shrink(false).show(&mut u, |ui| {
        ui.set_max_width((ui.available_width() - 8.0).min(720.0));
        ui.label(egui::RichText::new(name).font(FontId::new(21.0, semi())));
        dim(ui, &th, about);
        ui.add_space(10.0);
        match page {
            SetPage::Sound => sound(app, ui, &th),
            SetPage::Eq => super::eq::page(app, ui, &th),
            SetPage::Window => window(app, ui, &th),
            SetPage::Layout => super::arrange::page(app, ui, &th),
            SetPage::Capsule => capsule(app, ui, &th),
            SetPage::Full => full(app, ui, &th),
            SetPage::Games => games(app, ui, &th),
            SetPage::Discord => talk(app, ui, &th),
            SetPage::Video => videos(app, ui, &th),
            SetPage::Account => account(app, ui, &th),
            SetPage::Feats => super::feats::page(app, ui, &th),
            SetPage::Log => log(app, ui, &th),
            SetPage::About => {
                version(app, ui, &th);
                section(ui, "Raccourcis");
                keys(ui, &th);
            }
        }
        ui.add_space(24.0);
    });
    ui.allocate_rect(all, Sense::hover());
}
/// Une case par version : un clic l'ouvre ou la referme.
fn log(app: &mut App, ui: &mut Ui, th: &Theme) {
    app.feats.win("journal");
    use crate::changelog::{Kind as K, entries};
    if let crate::update::State::Ready(t) = &app.update {
        let text = format!("Waves {} est disponible.", t.trim_start_matches('v'));
        notice(ui, th, th.info.0, icon::DOWNLOAD_SIMPLE, &text, |ui| {
            if button(ui, th, "", "Mettre à jour", Kind::Quiet).clicked() {
                app.acts.push(Action::UpdateGet);
            }
        });
        ui.add_space(8.0);
    }
    for (n, e) in entries().iter().enumerate() {
        let id = ui.scope_id().with(("version", e.version));
        let mut state = egui::collapsing_header::CollapsingState::load_with_default_open(ui.ctx(), id, n == 0);
        let k = state.openness(ui.ctx());
        egui::Frame::new().fill(th.card.0).stroke(Stroke::new(1.0, mix(th.line.0, th.primary.0, 0.45 * k))).corner_radius(th.rad()).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 0.0;
            let (row, r) = ui.allocate_exact_size(vec2(ui.available_width(), 48.0), Sense::click());
            ui.painter().rect_filled(row, th.rad(), th.hover.0.gamma_multiply(0.6 * hover_t(ui, &r)));
            let y = row.center().y;
            // La flèche tourne avec l'ouverture.
            let g = ui.painter().layout_no_wrap(icon::CARET_RIGHT.into(), FontId::proportional(15.0), mix(th.text_dim.0, th.primary.0, k));
            ui.painter().add(egui::epaint::TextShape::new(pos2(row.left() + 20.0, y) - g.size() / 2.0, g, th.text.0).with_angle_and_anchor(k * std::f32::consts::FRAC_PI_2, Align2::CENTER_CENTER));
            let mut x = ui.painter().text(pos2(row.left() + 38.0, y), Align2::LEFT_CENTER, e.version, FontId::new(16.0, semi()), th.text.0).right() + 10.0;
            if e.version == crate::install::VERSION {
                let g = ui.painter().layout_no_wrap("Installée".into(), FontId::new(11.5, semi()), Theme::on(th.primary.0));
                let b = Rect::from_min_size(pos2(x, y - 10.0), vec2(g.size().x + 16.0, 20.0));
                ui.painter().rect_filled(b, 10, th.primary.0);
                ui.painter().galley(b.center() - g.size() / 2.0, g, th.text.0);
                x = b.right() + 10.0;
            }
            let date = ui.painter().text(pos2(row.right() - 14.0, y), Align2::RIGHT_CENTER, e.date, FontId::proportional(12.5), th.text_dim.0).left();
            line(ui, Rect::from_min_max(pos2(x, row.top()), pos2(date - 12.0, row.bottom())), e.title, FontId::proportional(14.0), th.text_dim.0);
            focus_ring(ui, &r, row, th.rad(), th);
            label_for(&r, &format!("Version {}, {}", e.version, e.title));
            if r.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                state.toggle(ui);
            }
            state.show_body_unindented(ui, |ui| {
                egui::Frame::new().inner_margin(egui::Margin { left: 38, right: 16, top: 2, bottom: 14 }).show(ui, |ui| {
                    for (i, (kind, items)) in e.parts.iter().enumerate() {
                        let (ic, c) = match kind {
                            K::Added => (icon::PLUS_CIRCLE, th.success.0),
                            K::Changed => (icon::PENCIL_SIMPLE, th.info.0),
                            K::Fixed => (icon::WRENCH, th.warning.0),
                            K::Removed => (icon::MINUS_CIRCLE, th.error.0),
                        };
                        ui.add_space(if i == 0 { 2.0 } else { 12.0 });
                        // Sur un thème clair, une couleur vive se lit mal : elle se rapproche du texte.
                        let ink = if th.dark { c } else { mix(c, th.text.0, 0.45) };
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 7.0;
                            ui.label(egui::RichText::new(ic).size(16.0).color(ink));
                            ui.label(egui::RichText::new(kind.name()).font(FontId::new(13.5, semi())).color(ink));
                        });
                        for t in items {
                            ui.add_space(5.0);
                            ui.horizontal_top(|ui| {
                                ui.spacing_mut().item_spacing.x = 8.0;
                                let (dot, _) = ui.allocate_exact_size(vec2(15.0, 18.0), Sense::hover());
                                ui.painter().circle_filled(dot.center(), 2.0, th.text_dim.0);
                                ui.add(egui::Label::new(egui::RichText::new(*t).color(th.text.0)).wrap());
                            });
                        }
                    }
                });
            });
        });
        ui.add_space(8.0);
    }
}
fn sound(app: &mut App, ui: &mut Ui, th: &Theme) {
    if toggle(ui, th, &mut app.cfg.auto_play, "Relancer la musique toute seule quand j'ouvre Waves") {
        app.acts.push(Action::SaveConfig);
    }
    dim(ui, th, "Sinon, le dernier titre attend en pause, là où il s'est arrêté. Jamais au démarrage de Windows, ni si la musique joue déjà ailleurs.");
    ui.add_space(8.0);
    ui.horizontal(|ui| {
        ui.label(match app.cfg.player { Some(Player::App) => "La musique est jouée par l'app Spotify.", Some(Player::Soloist) => "La musique est jouée par Soloist, le petit lecteur de Spotify.", None => "Choisis ce qui joue la musique sur ce PC." });
        if button(ui, th, icon::ARROWS_LEFT_RIGHT, "Comparer et choisir", if app.cfg.player.is_none() { Kind::Main } else { Kind::Quiet }).clicked() {
            app.acts.push(Action::Choice(true));
        }
    });
    ui.add_space(4.0);
    match app.cfg.player {
        Some(Player::App) => spotify_app(app, ui, th),
        Some(Player::Soloist) => player(app, ui, th),
        None => {}
    }
}
fn window(app: &mut App, ui: &mut Ui, th: &Theme) {
    if crate::install::settled() {
        let mut on = app.cfg.startup.unwrap_or(false);
        if toggle(ui, th, &mut on, if app.cfg.capsule_on { "Démarrer avec Windows, en capsule" } else { "Démarrer avec Windows, rangé près de l'horloge" }) {
            app.acts.push(Action::Startup(on));
        }
    }
    if app.cfg.capsule_on && toggle(ui, th, &mut app.cfg.mini_auto, "Passer en capsule quand je réduis Waves") {
        app.acts.push(Action::SaveConfig);
    }
    if toggle(ui, th, &mut app.cfg.close_hides, "Garder la musique quand je ferme la fenêtre") {
        app.acts.push(Action::SaveConfig);
    }
    dim(ui, th, if app.cfg.close_hides { "Fermer range Waves près de l'horloge. Pour l'arrêter : clic droit sur son icône, puis « Quitter »." } else { "Fermer la fenêtre arrête la musique et quitte Waves." });
    section(ui, "Barre du haut");
    let (before, b) = (app.cfg.bar, &mut app.cfg.bar);
    let row = |ui: &mut Ui, name: &str, f: &mut dyn FnMut(&mut Ui)| {
        ui.horizontal(|ui| {
            ui.allocate_ui_with_layout(vec2(110.0, 34.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                ui.set_min_width(110.0);
                ui.label(name);
            });
            f(ui);
        });
    };
    row(ui, "Place", &mut |ui| { segmented(ui, th, &mut b.place, &[(BarPlace::Above, "À part"), (BarPlace::Merged, "Fondue"), (BarPlace::Hidden, "Cachée")]); });
    row(ui, "Boutons", &mut |ui| { segmented(ui, th, &mut b.buttons, &[(BarButtons::Dots, "Ronds à droite"), (BarButtons::DotsLeft, "Ronds à gauche"), (BarButtons::Windows, "Windows")]); });
    if b.place != BarPlace::Merged {
        row(ui, "Couleur", &mut |ui| { segmented(ui, th, &mut b.themed, &[(false, "Noire"), (true, "Du thème")]); });
    }
    dim(ui, th, match b.place {
        BarPlace::Above => "Une barre à part, tout en haut de la fenêtre.",
        BarPlace::Merged => "Plus de barre : les boutons sont à côté de la recherche. Tiens un endroit vide de cette ligne pour déplacer Waves.",
        BarPlace::Hidden => "Plus rien en haut. Touche le bord du haut avec la souris pour la faire descendre.",
    });
    if *b != before {
        app.acts.push(Action::SaveConfig);
    }
    section(ui, "Affichage");
    let mut shown = !app.cfg.library_hidden;
    if toggle(ui, th, &mut shown, "Montrer la colonne des playlists (Alt+Maj+L)") {
        app.acts.push(Action::Library);
    }
    ui.horizontal(|ui| {
        ui.label("Taille de l'interface");
        ui.spacing_mut().slider_width = 200.0;
        let r = ui.add(egui::Slider::new(&mut app.cfg.zoom, 0.7..=1.6).step_by(0.05).custom_formatter(|v, _| format!("{:.0} %", v * 100.0)));
        // Appliquée au relâchement : sinon le curseur glisse sous la souris.
        if r.drag_stopped() || (r.changed() && !r.dragged()) {
            ui.ctx().set_zoom_factor(app.cfg.zoom);
            app.acts.push(Action::SaveConfig);
        }
    });
    ui.horizontal(|ui| {
        go(ui, app, th, icon::PALETTE, "Changer le thème", View::Themes);
        if button(ui, th, icon::LAYOUT, "Changer la disposition", Kind::Quiet).clicked() {
            app.set_page = SetPage::Layout;
        }
    });
}
fn capsule(app: &mut App, ui: &mut Ui, th: &Theme) {
    if toggle(ui, th, &mut app.cfg.capsule_on, "Utiliser la capsule") {
        if app.mini {
            app.acts.push(Action::MiniClose);
        }
        app.acts.push(Action::SaveConfig);
    }
    if !app.cfg.capsule_on {
        dim(ui, th, "Elle ne s'ouvre plus : Waves se réduit normalement dans la barre des tâches, et son bouton quitte le lecteur. Tes réglages de capsule sont gardés.");
        return;
    }
    ui.add_space(8.0);
    let before = app.cfg.capsule.clone();
    let key = ui.scope_id().with("etat-apercu");
    let mut state: u8 = ui.data(|d| d.get_temp(key)).unwrap_or(0);
    // Un fond clair et sombre à la fois : la transparence se voit.
    let high = 24.0 + 160.0 * (super::island::unit(app)).min((ui.available_width() - 24.0) / 420.0);
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), high.max(120.0)), Sense::hover());
    let p = ui.painter().with_clip_rect(r.intersect(ui.clip_rect()));
    p.rect_filled(r, th.rad(), mix(th.bg.0, th.secondary.0, 0.55));
    for (i, c) in [th.tertiary.0, th.alternate.0, th.primary.0, th.bg.0].into_iter().enumerate() {
        let x = r.left() + r.width() * (0.16 + 0.23 * i as f32);
        p.circle_filled(pos2(x, r.center().y + if i % 2 == 0 { -14.0 } else { 18.0 }), 44.0, c.gamma_multiply(0.75));
    }
    super::island::preview(app, ui, r, state);
    ui.add_space(4.0);
    segmented(ui, th, &mut state, &[(0, "Au repos"), (1, "Nouveau titre"), (2, "Ouverte")]);
    ui.data_mut(|d| d.insert_temp(key, state));

    section(ui, "Couleur");
    let c = &mut app.cfg.capsule;
    segmented(ui, th, &mut c.look, &[(Look::Black, "Noire"), (Look::Theme, "Thème"), (Look::Cover, "Pochette"), (Look::Own, "À moi")]);
    if c.look == Look::Own {
        ui.horizontal_wrapped(|ui| {
            for h in [0x2a1f5cu32, 0x14213d, 0x0b3d2e, 0x5c1a2e, 0x3b2a1a, 0xf2f4ff, 0xffd9a0, 0xffc2e2] {
                let [_, r, g, b] = h.to_be_bytes();
                let own = Color32::from_rgb(r, g, b);
                let (at, r) = ui.allocate_exact_size(Vec2::splat(30.0), Sense::click());
                ui.painter().circle_filled(at.center(), 12.0 + hover_t(ui, &r), own);
                ui.painter().circle_stroke(at.center(), 14.0, Stroke::new(if c.color.0 == own { 2.0 } else { 0.0 }, th.primary.0));
                label_for(&r, &Hex(own).text());
                if r.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                    c.color = Hex(own);
                }
            }
            egui::color_picker::color_edit_button_srgba(ui, &mut c.color.0, egui::color_picker::Alpha::Opaque).on_hover_text("Choisir une autre couleur");
        });
    }
    let slider = |ui: &mut Ui, name: &str, v: &mut f64, range: std::ops::RangeInclusive<f64>, step: f64, unit: &'static str| {
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(vec2(120.0, 24.0), Sense::hover());
            ui.painter().text(r.left_center(), Align2::LEFT_CENTER, name, FontId::proportional(14.0), th.text.0);
            ui.spacing_mut().slider_width = 220.0;
            ui.add(egui::Slider::new(v, range).step_by(step).custom_formatter(move |v, _| format!("{v:.0}{unit}")));
        });
    };
    let mut v = f64::from(c.opacity);
    slider(ui, "Opacité", &mut v, 40.0..=100.0, 5.0, " %");
    c.opacity = v as u8;

    section(ui, "Taille");
    let mut v = f64::from(c.scale);
    slider(ui, "Échelle", &mut v, 70.0..=170.0, 5.0, " %");
    c.scale = v as u8;
    if c.title {
        let mut v = f64::from(c.width);
        slider(ui, "Largeur au repos", &mut v, 140.0..=360.0, 4.0, "");
        c.width = v as u16;
    }

    section(ui, "Au repos, elle montre");
    toggle(ui, th, &mut c.cover, "La pochette");
    toggle(ui, th, &mut c.title, "Le titre");
    toggle(ui, th, &mut c.bars, "Les barres qui bougent");
    section(ui, "Comportement");
    toggle(ui, th, &mut c.news, "S'élargir à chaque nouveau titre");
    toggle(ui, th, &mut c.roll, "Faire défiler les titres trop longs");
    ui.add_space(6.0);
    if *c != Capsule::default() && button(ui, th, icon::ARROW_COUNTER_CLOCKWISE, "Remettre comme au départ", Kind::Quiet).clicked() {
        *c = Capsule::default();
    }
    // Enregistré une fois la souris relâchée, pas à chaque pixel d'un curseur.
    let dirty = ui.scope_id().with("a-enregistrer");
    if *c != before {
        ui.data_mut(|d| d.insert_temp(dirty, true));
    }
    if !ui.input(|i| i.pointer.any_down()) && ui.data(|d| d.get_temp::<bool>(dirty)).unwrap_or(false) {
        ui.data_mut(|d| d.insert_temp(dirty, false));
        app.acts.push(Action::SaveConfig);
    }
}
fn full(app: &mut App, ui: &mut Ui, th: &Theme) {
    dim(ui, th, "Le vinyle, les vagues en rythme et les paroles ont aussi leur bouton en bas du plein écran.");
    section(ui, "Vinyle");
    if toggle(ui, th, &mut app.cfg.vinyl, "Un disque qui tourne à côté de la pochette") {
        app.acts.push(Action::SaveConfig);
    }
    dim(ui, th, "Il porte la pochette en son centre, tourne avec la musique et ralentit en pause.");
    if crate::lyrics::BUILT {
        section(ui, "Paroles");
        if toggle(ui, th, &mut app.cfg.lyrics, "Montrer les paroles en plein écran") {
            app.acts.push(Action::SaveConfig);
        }
        dim(ui, th, "Spotify interdit aux apps d'ajouter les paroles d'un autre service, et peut couper ton Client ID.");
        if app.cfg.lyrics {
            if toggle(ui, th, &mut app.cfg.translate, "Traduire chaque ligne") {
                app.acts.push(Action::SaveConfig);
            }
            if app.cfg.translate {
                ui.horizontal_wrapped(|ui| {
                    ui.label("En");
                    let mut to = crate::translate::lang(&app.cfg.translate_to);
                    if segmented(ui, th, &mut to, &crate::translate::LANGS) {
                        app.cfg.translate_to = to.into();
                        app.acts.push(Action::SaveConfig);
                    }
                });
                dim(ui, th, "Le texte des paroles est envoyé à Google Traduction, sans compte. Ce n'est pas un accès officiel : il peut cesser de marcher.");
            }
        }
        dim(ui, th, "Elles viennent de LRCLIB, une base ouverte. Elle reçoit le titre, l'artiste, l'album et la durée de ce que tu écoutes en plein écran, jamais ton compte.");
    }
    section(ui, "Vagues");
    if toggle(ui, th, &mut app.cfg.beat, "Faire bouger les vagues avec la musique") {
        app.acts.push(Action::SaveConfig);
    }
    dim(ui, th, "Les graves soulèvent la vague de devant, les voix celle du milieu, les aigus celle du fond. Seulement quand la musique sort de ce PC. Le son n'est ni gardé ni envoyé, mais Spotify interdit aux apps de l'analyser, et peut couper ton Client ID.");
    section(ui, "Écran de veille");
    let mut on = app.cfg.veille > 0;
    if toggle(ui, th, &mut on, "Ouvrir la vue plein écran quand je ne touche plus au PC") {
        app.cfg.veille = if on { 5 } else { 0 };
        app.acts.push(Action::SaveConfig);
    }
    if on {
        ui.horizontal(|ui| {
            ui.label("Après");
            if segmented(ui, th, &mut app.cfg.veille, &[(2, "2 min"), (5, "5 min"), (10, "10 min"), (20, "20 min")]) {
                app.acts.push(Action::SaveConfig);
            }
        });
        let key = ui.scope_id().with("ecrans");
        let several = ui.data(|d| d.get_temp::<bool>(key)).unwrap_or_else(|| super::veille::screens().len() > 1);
        ui.data_mut(|d| d.insert_temp(key, several));
        if several {
            ui.horizontal(|ui| {
                ui.label("Sur");
                if segmented(ui, th, &mut app.cfg.veille_on, &[(0, "tous les écrans"), (1, "le principal"), (2, "le deuxième")]) {
                    app.acts.push(Action::SaveConfig);
                }
            });
        }
        if button(ui, th, icon::MOON, "Essayer", Kind::Quiet).clicked() {
            app.acts.push(Action::Veille);
        }
    }
    dim(ui, th, "Seulement quand la musique joue, jamais pendant un plein écran ou quand un autre programme fait du son. Un geste la referme. Si Windows éteint l'écran plus tôt, tu ne la verras pas.");
}
fn games(app: &mut App, ui: &mut Ui, th: &Theme) {
    if toggle(ui, th, &mut app.cfg.play_games, "Lancer la playlist d'un jeu quand je l'ouvre") {
        app.acts.push(Action::SaveConfig);
    }
    if app.cfg.capsule_on && toggle(ui, th, &mut app.cfg.tuck, "Rentrer la capsule dans le bord quand un jeu est en plein écran") {
        app.acts.push(Action::SaveConfig);
    }
    section(ui, "Mes jeux");
    let lists: Vec<(String, String)> = app.playlists.iter().map(|p| (p.id.clone(), p.name.clone())).collect();
    let mut gone = None;
    for (i, g) in app.cfg.games.iter_mut().enumerate() {
        egui::Frame::new().fill(th.card.0).corner_radius(th.rad()).inner_margin(egui::Margin::symmetric(12, 8)).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.set_min_width(ui.available_width());
                ui.label(egui::RichText::new(icon::GAME_CONTROLLER).size(19.0).color(th.primary.0));
                let room = (ui.available_width() - 272.0).max(80.0);
                let (r, _) = ui.allocate_exact_size(vec2(room, 24.0), Sense::hover());
                line(ui, r, &g.name, FontId::new(14.0, semi()), th.text.0);
                let current = lists.iter().find(|p| p.0 == g.playlist).map_or(if g.playlist.is_empty() { "Choisir une playlist" } else { "Playlist introuvable" }, |p| p.1.as_str());
                let before = g.playlist.clone();
                egui::ComboBox::from_id_salt(("jeu", &g.exe)).selected_text(current).width(200.0).truncate().show_ui(ui, |ui| {
                    for (id, name) in &lists {
                        ui.selectable_value(&mut g.playlist, id.clone(), name);
                    }
                });
                if g.playlist != before {
                    app.acts.push(Action::SaveConfig);
                }
                if icon_btn(ui, th, icon::X, 28.0, false, "Retirer ce jeu").clicked() {
                    gone = Some(i);
                }
            });
        });
        ui.add_space(4.0);
    }
    if let Some(i) = gone {
        app.cfg.games.remove(i);
        app.acts.push(Action::SaveConfig);
    }
    if app.cfg.games.is_empty() {
        dim(ui, th, "Ajoute un jeu, puis choisis sa playlist.");
    }
    let seen: Vec<_> = app.cfg.seen_games.iter().filter(|s| !app.cfg.games.iter().any(|g| g.exe == s.exe)).cloned().collect();
    ui.add_space(4.0);
    ui.horizontal_wrapped(|ui| {
        for g in seen {
            if button(ui, th, icon::PLUS, &g.name.chars().take(28).collect::<String>(), Kind::Quiet).clicked() {
                app.cfg.games.push(g);
                app.acts.push(Action::SaveConfig);
            }
        }
        if button(ui, th, icon::FOLDER_OPEN, "Choisir un programme", Kind::Quiet).clicked() {
            app.acts.push(Action::GamePick);
        }
    });
    dim(ui, th, "Un jeu déjà vu en plein écran est proposé ici. Waves lit seulement le nom du programme au premier plan, et garde cette liste sur ce PC.");
}
fn talk(app: &mut App, ui: &mut Ui, th: &Theme) {
    section(ui, "Voix");
    if toggle(ui, th, &mut app.cfg.duck, "Baisser la musique quand quelqu'un parle sur Discord") {
        app.acts.push(Action::SaveConfig);
    }
    if app.cfg.duck {
        ui.horizontal(|ui| {
            ui.label("Volume gardé");
            if segmented(ui, th, &mut app.cfg.duck_to, &[(60, "60 %"), (35, "35 %"), (15, "15 %")]) {
                app.acts.push(Action::SaveConfig);
            }
        });
    }
    dim(ui, th, "Waves lit seulement le niveau sonore de Discord. Il n'écoute et n'enregistre aucune voix.");
    section(ui, "Mon statut");
    discord(app, ui, th);
}
fn videos(app: &mut App, ui: &mut Ui, th: &Theme) {
    ui.horizontal(|ui| {
        let ok = app.ytdlp.is_some();
        ui.label(egui::RichText::new(if ok { icon::CHECK_CIRCLE } else { icon::DOWNLOAD_SIMPLE }).size(19.0).color(if ok { th.success.0 } else { th.warning.0 }));
        ui.label(if ok { "yt-dlp est installé : les liens de vidéos fonctionnent." } else { "yt-dlp manque : seuls les fichiers locaux fonctionnent." });
        if app.installing_ytdlp {
            ui.add(egui::Spinner::new().color(th.primary.0));
        } else if !ok && button(ui, th, "", "Installer yt-dlp", Kind::Quiet).on_hover_text("L'installer vaut accord avec ses conditions.").clicked() {
            app.acts.push(Action::InstallYtdlp);
        }
    });
    dim(ui, th, "La reconnaissance envoie une empreinte du son au service Shazam, jamais la vidéo ni ton compte. Cet accès n'est pas officiel et peut cesser de marcher.");
}
fn account(app: &mut App, ui: &mut Ui, th: &Theme) {
    ui.horizontal(|ui| {
        ui.label(if app.demo { "Démonstration, sans compte.".to_owned() } else { format!("Connecté : {}", app.me.name) });
        if button(ui, th, icon::SIGN_OUT, if app.demo { "Quitter la démo" } else { "Se déconnecter" }, Kind::Danger).clicked() {
            app.acts.push(Action::Logout);
        }
    });
    dim(ui, th, "La connexion est gardée dans le Gestionnaire d'identification de Windows. Ton mot de passe n'est jamais vu par Waves.");
}
/// Les raccourcis, par groupes. Ceux de Spotify gardent les mêmes touches.
const KEYS: [(&str, &[(&str, &str)]); 4] = [
    ("Lecture", &[
        ("Espace", "Lecture ou pause"),
        ("M", "Couper ou remettre le son"),
        ("Ctrl + ← →", "Titre précédent ou suivant"),
        ("Ctrl + ↑ ↓", "Volume"),
        ("Ctrl + S", "Lecture aléatoire"),
        ("Ctrl + R", "Répéter"),
        ("Alt + Maj + B", "Liker le titre en cours, ou retirer le like"),
    ]),
    ("Dans une liste de titres", &[
        ("↑ ↓", "Titre au-dessus ou en dessous"),
        ("Entrée", "Lire le titre choisi"),
        ("←", "L'ajouter aux titres likés"),
        ("→", "L'ajouter à la file"),
        ("Alt + J", "Ouvrir son menu"),
        ("Alt + Maj + ↑ ↓", "Le déplacer dans ta playlist"),
        ("Ctrl + F", "Filtrer la liste"),
    ]),
    ("Aller à", &[
        ("Ctrl + K  ou  Ctrl + L", "Recherche"),
        ("Alt + Maj + H", "Accueil"),
        ("Alt + Maj + S", "Titres likés"),
        ("Alt + Maj + Q", "File d'attente"),
        ("Alt + Maj + J", "Playlist ou album en cours"),
        ("Alt + Maj + M", "Pour toi"),
        ("Alt + Maj + 0  ou  1", "Chercher dans tes playlists"),
        ("Alt + Maj + 4", "Albums enregistrés"),
        ("Alt + ← →", "Page précédente ou suivante"),
    ]),
    ("Fenêtre", &[
        ("Alt + Maj + R  ou  F11", "Plein écran, Échap pour sortir"),
        ("Alt + Maj + L", "Montrer ou cacher la colonne des playlists"),
        ("Ctrl + M", "Mini-lecteur"),
        ("F5", "Actualiser la page"),
        ("Ctrl + ,", "Paramètres"),
        ("Ctrl + ?  ou  F1", "Cette aide"),
        ("Alt + Maj + F6", "Page Compte, pour se déconnecter"),
    ]),
];
fn keys(ui: &mut Ui, th: &Theme) {
    for (title, list) in KEYS {
        ui.add_space(6.0);
        ui.label(egui::RichText::new(title).font(FontId::new(14.0, semi())).color(th.text_dim.0));
        egui::Grid::new(("raccourcis", title)).num_columns(2).min_col_width(190.0).spacing([24.0, 7.0]).show(ui, |ui| {
            for (k, t) in list {
                ui.label(egui::RichText::new(*k).font(FontId::new(13.5, semi())));
                dim(ui, th, t);
                ui.end_row();
            }
        });
    }
    ui.add_space(6.0);
    dim(ui, th, "Podcasts, livres audio, artistes, nouveautés et classements n'ont pas de page dans Waves : leurs raccourcis Spotify le rappellent.");
}
fn go(ui: &mut Ui, app: &mut App, th: &Theme, ic: &str, text: &str, v: View) {
    if button(ui, th, ic, text, Kind::Quiet).clicked() {
        app.acts.push(Action::Go(v));
    }
}

fn version(app: &mut App, ui: &mut Ui, th: &Theme) {
    use crate::{install, update, update::State};
    let settled = install::settled();
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new(format!("Waves {}", install::VERSION)).font(FontId::new(14.0, semi())));
        if update::repo().is_none() {
            return;
        }
        match app.update.clone() {
            State::Checking => {
                ui.add(egui::Spinner::new().color(th.primary.0));
                ui.label("Recherche…");
            }
            State::Getting(t) => {
                ui.add(egui::Spinner::new().color(th.primary.0));
                ui.label(format!("Téléchargement de {t}. Waves va se rouvrir tout seul."));
            }
            State::Ready(t) => {
                ui.label(format!("{t} est disponible."));
                if button(ui, th, icon::DOWNLOAD_SIMPLE, "Mettre à jour", Kind::Main).clicked() {
                    app.acts.push(Action::UpdateGet);
                }
            }
            s => {
                match s {
                    State::Fresh => _ = ui.label("C'est la dernière version."),
                    State::Failed(e) => _ = ui.colored_label(th.error.0, e),
                    _ => {}
                }
                if button(ui, th, icon::ARROW_CLOCKWISE, "Chercher une mise à jour", Kind::Quiet).clicked() {
                    app.acts.push(Action::UpdateCheck);
                }
            }
        }
    });
    if update::repo().is_some() && toggle(ui, th, &mut app.cfg.updates, "Me prévenir quand une nouvelle version existe") {
        app.acts.push(Action::SaveConfig);
    }
    dim(ui, th, if settled { "Waves est installé. Pour le retirer : Paramètres de Windows, Applications. Tes réglages resteront." } else { "Cette copie de Waves n'est pas installée." });
    if button(ui, th, icon::CLOCK_COUNTER_CLOCKWISE, "Voir l'update log", Kind::Quiet).clicked() {
        app.acts.push(Action::Settings(SetPage::Log));
    }
}

/// Statut « Écoute Waves » : la première fois, il faut créer l'app chez Discord et copier son numéro.
fn discord(app: &mut App, ui: &mut Ui, th: &Theme) {
    use crate::discord::State;
    if !app.discord_id().is_empty() {
        let mut on = app.cfg.discord;
        if toggle(ui, th, &mut on, "Montrer ce que j'écoute sur Discord") {
            app.acts.push(Action::Discord(on));
        }
        if app.cfg.discord {
            let (c, ic, text) = match app.discord.as_ref().map(|d| d.state()) {
                _ if app.demo => (th.info.0, icon::INFO, "En démo, rien n'est envoyé à Discord.".to_owned()),
                Some(State::Ready) => (th.success.0, icon::CHECK_CIRCLE, "Relié à Discord. Ton statut dit « Écoute Waves », avec le titre, l'artiste et la pochette.".to_owned()),
                Some(State::Refused(e)) => (th.error.0, icon::WARNING_CIRCLE, format!("{e} Copie l'« Application ID », puis recommence.")),
                _ => (th.info.0, icon::INFO, "Discord n'est pas ouvert sur ce PC. Waves s'y reliera tout seul.".to_owned()),
            };
            ui.add_space(4.0);
            notice(ui, th, c, ic, &text, |ui| {
                if !app.cfg.discord_id.is_empty() && button(ui, th, "", "Changer de numéro", Kind::Quiet).clicked() {
                    app.acts.push(Action::DiscordForget);
                }
            });
            ui.add_space(4.0);
        }
        dim(ui, th, "Tes amis Discord voient alors le titre en cours. Si « Spotify » s'affiche aussi : dans Discord, Paramètres, Connexions, Spotify, coupe « Afficher Spotify en tant que statut ».");
        return;
    }
    if app.discord_wait.is_none() {
        ui.horizontal(|ui| {
            ui.label("Ton statut peut dire « Écoute Waves », avec le titre et la pochette.");
            if button(ui, th, icon::ARROW_SQUARE_OUT, "Commencer", Kind::Quiet).clicked() {
                app.acts.push(Action::DiscordPage);
            }
        });
        dim(ui, th, "C'est gratuit, à faire une seule fois : le nom affiché vient d'une petite app que tu crées chez Discord.");
        return;
    }
    step(ui, th, "1", "Clique sur « New Application » et appelle-la « Waves »", "C'est ce nom que Discord affichera. Accepte leurs conditions, puis « Create ».");
    step(ui, th, "2", "Copie l'« Application ID »", "Sur la page « General Information ». Pas le « Token » ni le « Secret », qui ne se donnent jamais.");
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        ui.add(egui::Spinner::new().color(th.primary.0));
        ui.label("Waves attend la copie et fait le reste.");
        if button(ui, th, "", "Rouvrir la page", Kind::Quiet).clicked() {
            app.acts.push(Action::DiscordPage);
        }
    });
    let key = ui.scope_id().with("numero-discord");
    let mut typed: String = ui.data(|d| d.get_temp(key)).unwrap_or_default();
    ui.horizontal(|ui| {
        field(ui, th, &mut typed, "Ou colle le numéro ici", icon::IDENTIFICATION_CARD, 340.0, false);
        if crate::discord::is_id(typed.trim()) && button(ui, th, "", "Valider", Kind::Main).clicked() {
            app.cfg.discord_id = typed.trim().to_owned();
            app.acts.push(Action::Discord(true));
        }
    });
    ui.data_mut(|d| d.insert_temp(key, typed));
}

fn spotify_app(app: &mut App, ui: &mut Ui, th: &Theme) {
    match app.app_state.clone() {
        AppState::Ready => notice(ui, th, th.success.0, icon::CHECK_CIRCLE, "L'app Spotify est prête.", |_| {}),
        AppState::Opening => {
            ui.horizontal(|ui| {
                ui.add(egui::Spinner::new().color(th.primary.0));
                ui.label("L'app Spotify s'ouvre…");
            });
        }
        AppState::Installing | AppState::Login => {
            ui.horizontal(|ui| {
                ui.add(egui::Spinner::new().color(th.primary.0));
                ui.label(if app.app_state == AppState::Login { "Connecte-toi dans l'app Spotify, avec le même compte. Waves continue ensuite tout seul." } else { "L'app Spotify s'installe, une minute ou deux…" });
            });
        }
        AppState::Closed => {}
        AppState::Failed(e) => notice(ui, th, th.error.0, icon::WARNING_CIRCLE, &e, |ui| {
            if button(ui, th, icon::ARROW_CLOCKWISE, "Réessayer", Kind::Quiet).clicked() {
                app.acts.push(if player_app::find().is_none() { Action::Choice(true) } else { Action::OpenApp });
            }
            if player_app::find().is_none() && button(ui, th, icon::DOWNLOAD_SIMPLE, "Télécharger Spotify", Kind::Quiet).clicked() {
                app.acts.push(Action::Open(player_app::DOWNLOAD_PAGE.into()));
            }
        }),
    }
    dim(ui, th, "Waves l'ouvre réduite au démarrage. Elle doit être connectée au même compte que Waves.");
}

fn player(app: &mut App, ui: &mut Ui, th: &Theme) {
    let state = app.solo_state.clone();
    if let Some(b) = &app.solo_build {
        super::guide::countdown(ui, th, b);
        ui.add_space(6.0);
    }
    let expired = app.solo_expired();
    match &state {
        SoloState::Ready => {
            notice(ui, th, th.success.0, icon::CHECK_CIRCLE, "Soloist est prêt.", |ui| {
                if button(ui, th, icon::DOWNLOAD_SIMPLE, "Mettre à jour", Kind::Quiet).clicked() {
                    app.acts.push(Action::Guide(Some(true)));
                }
            });
        }
        SoloState::Starting => {
            ui.horizontal(|ui| {
                ui.add(egui::Spinner::new().color(th.primary.0));
                ui.label("Soloist démarre…");
            });
        }
        SoloState::Failed(e) => notice(ui, th, th.error.0, icon::WARNING_CIRCLE, e, |ui| {
            if button(ui, th, "", if expired { "Mettre à jour" } else { "Réparer" }, Kind::Main).clicked() {
                app.acts.push(Action::Guide(Some(expired)));
            }
            if !expired && button(ui, th, icon::ARROW_CLOCKWISE, "Relancer", Kind::Quiet).clicked() {
                app.acts.push(Action::SoloistRestart);
            }
        }),
        _ => {
            let text = match state { SoloState::Missing => "Soloist n'est pas encore installé.", SoloState::NeedsKey => "Il manque ta clé Soloist.", _ => "Il reste à associer Soloist à ton compte." };
            notice(ui, th, th.info.0, icon::SPEAKER_HIGH, text, |ui| {
                if button(ui, th, "", if state == SoloState::Missing { "Installer" } else { "Continuer" }, Kind::Main).clicked() {
                    app.acts.push(Action::Guide(Some(false)));
                }
            });
        }
    }
}
