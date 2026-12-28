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
        ui.add(egui::Label::new(egui::RichText::new(title).font(FontId::new(15.0, semi()))).wrap());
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

/// Les réglages d'un endroit de l'image. Les plus grandes pages ont leur propre fichier.
pub fn page(app: &mut App, ui: &mut Ui, th: &Theme, p: SetPage) {
    match p {
        SetPage::Theme => looks(app, ui, th),
        SetPage::Library => library(app, ui, th),
        SetPage::TopBar => top_bar(app, ui, th),
        SetPage::Window => window(app, ui, th),
        SetPage::CapShow | SetPage::CapLook | SetPage::CapSize | SetPage::CapDo => capsule(app, ui, th, p),
        SetPage::Vinyl => vinyl(app, ui, th),
        SetPage::Lyrics => lyrics(app, ui, th),
        SetPage::Sea => sea(app, ui, th),
        SetPage::Veille => veille(app, ui, th),
        SetPage::Sound => sound(app, ui, th),
        SetPage::Resume => resume(app, ui, th),
        SetPage::Duck => duck(app, ui, th),
        SetPage::Games => games(app, ui, th),
        SetPage::Discord => discord(app, ui, th),
        SetPage::Video => videos(app, ui, th),
        SetPage::Account => account(app, ui, th),
        SetPage::Keys => keys(ui, th),
        SetPage::Log => log(app, ui, th),
        SetPage::About => version(app, ui, th),
        SetPage::Progress | SetPage::Layout | SetPage::Eq | SetPage::Pad | SetPage::Feats => {}
    }
}
/// Un curseur avec son nom au-dessus, aussi large que la page le permet.
fn slider(ui: &mut Ui, th: &Theme, name: &str, v: &mut f64, range: std::ops::RangeInclusive<f64>, step: f64, unit: &'static str) -> Response {
    ui.add_space(4.0);
    ui.label(egui::RichText::new(name).color(th.text.0));
    ui.spacing_mut().slider_width = (ui.available_width() - 84.0).clamp(120.0, 340.0);
    ui.add(egui::Slider::new(v, range).step_by(step).custom_formatter(move |v, _| format!("{v:.0}{unit}")))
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
    ui.label(match app.cfg.player { Some(Player::App) => "La musique est jouée par l'app Spotify.", Some(Player::Soloist) => "La musique est jouée par Soloist, le petit lecteur de Spotify.", None => "Choisis ce qui joue la musique sur ce PC." });
    ui.add_space(4.0);
    if button(ui, th, icon::ARROWS_LEFT_RIGHT, "Comparer et choisir", if app.cfg.player.is_none() { Kind::Main } else { Kind::Quiet }).clicked() {
        app.acts.push(Action::Choice(true));
    }
    ui.add_space(8.0);
    match app.cfg.player {
        Some(Player::App) => spotify_app(app, ui, th),
        Some(Player::Soloist) => player(app, ui, th),
        None => {}
    }
}
fn resume(app: &mut App, ui: &mut Ui, th: &Theme) {
    if toggle(ui, th, &mut app.cfg.auto_play, "Relancer la musique toute seule") {
        app.acts.push(Action::SaveConfig);
    }
    dim(ui, th, "Sinon, le dernier titre attend en pause, là où il s'est arrêté. Rien ne se lance au démarrage de Windows, ni si ta musique joue déjà ailleurs.");
}
fn duck(app: &mut App, ui: &mut Ui, th: &Theme) {
    if toggle(ui, th, &mut app.cfg.duck, "Baisser la musique quand on parle sur Discord") {
        app.acts.push(Action::SaveConfig);
    }
    if app.cfg.duck {
        ui.add_space(4.0);
        ui.label("Volume gardé");
        if segmented(ui, th, &mut app.cfg.duck_to, &[(60, "60 %"), (35, "35 %"), (15, "15 %")]) {
            app.acts.push(Action::SaveConfig);
        }
    }
    ui.add_space(4.0);
    dim(ui, th, "Waves lit seulement le niveau sonore de Discord, il n'écoute aucune voix.");
}
/// Le thème et le fond ont leur propre page : ici, de quoi y aller tout droit.
fn looks(app: &mut App, ui: &mut Ui, th: &Theme) {
    let mut to = None;
    for (tab, ic, name, about) in [
        (2, icon::PALETTE, "Choisir un thème", "La galerie, et ceux à débloquer"),
        (3, icon::IMAGE, "Choisir un fond", "Animé, composé, ou ta propre vidéo"),
        (0, icon::PAINT_BRUSH, "Régler les couleurs", "Pour créer ton thème à toi"),
        (1, icon::TEXT_AA, "Police et formes", "Arrondis, verre, animations"),
    ] {
        let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 58.0), Sense::click());
        let h = hover_t(ui, &resp);
        ui.painter().rect(r, th.rad(), mix(th.card.0, th.hover.0, h), Stroke::new(1.0, mix(th.line.0, th.primary.0, 0.7 * h)), StrokeKind::Inside);
        ui.painter().text(pos2(r.left() + 28.0, r.center().y), Align2::CENTER_CENTER, ic, FontId::proportional(22.0), th.primary.0);
        line(ui, Rect::from_min_max(pos2(r.left() + 56.0, r.top() + 8.0), pos2(r.right() - 34.0, r.center().y + 2.0)), name, FontId::new(14.5, semi()), th.text.0);
        line(ui, Rect::from_min_max(pos2(r.left() + 56.0, r.center().y + 1.0), pos2(r.right() - 34.0, r.bottom() - 7.0)), about, FontId::proportional(12.5), th.text_dim.0);
        ui.painter().text(pos2(r.right() - 20.0 + 3.0 * h, r.center().y), Align2::CENTER_CENTER, icon::CARET_RIGHT, FontId::proportional(15.0), mix(th.text_dim.0, th.text.0, h));
        focus_ring(ui, &resp, r, th.rad(), th);
        label_for(&resp, name);
        if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
            to = Some(tab);
        }
    }
    if let Some(tab) = to {
        app.editor.tab = tab;
        app.acts.push(Action::Go(View::Themes));
    }
    ui.add_space(6.0);
    let mut v = f64::from(app.cfg.zoom) * 100.0;
    let r = slider(ui, th, "Taille de l'interface", &mut v, 70.0..=160.0, 5.0, " %");
    app.cfg.zoom = (v / 100.0) as f32;
    // Appliquée au relâchement : sinon le curseur glisse sous la souris.
    if r.drag_stopped() || (r.changed() && !r.dragged()) {
        ui.ctx().set_zoom_factor(app.cfg.zoom);
        app.acts.push(Action::SaveConfig);
    }
}
fn library(app: &mut App, ui: &mut Ui, th: &Theme) {
    let mut shown = !app.cfg.library_hidden;
    if toggle(ui, th, &mut shown, "Montrer la colonne des playlists") {
        app.acts.push(Action::Library);
    }
    dim(ui, th, "Ou Alt + Maj + L, n'importe quand. Tire son bord pour l'élargir, et tes playlists pour changer leur ordre.");
    ui.add_space(6.0);
    if button(ui, th, icon::LAYOUT, "La mettre ailleurs", Kind::Quiet).clicked() {
        app.acts.push(Action::Settings(SetPage::Layout));
    }
}
fn top_bar(app: &mut App, ui: &mut Ui, th: &Theme) {
    let (before, b) = (app.cfg.bar, &mut app.cfg.bar);
    ui.label("Place");
    segmented(ui, th, &mut b.place, &[(BarPlace::Above, "À part"), (BarPlace::Merged, "Fondue"), (BarPlace::Hidden, "Cachée")]);
    dim(ui, th, match b.place {
        BarPlace::Above => "Une barre à part, tout en haut de la fenêtre.",
        BarPlace::Merged => "Les boutons vont à côté de la recherche. Tiens un endroit vide de cette ligne pour déplacer Waves.",
        BarPlace::Hidden => "Touche le bord du haut avec la souris pour la faire descendre.",
    });
    ui.add_space(10.0);
    ui.label("Boutons");
    segmented(ui, th, &mut b.buttons, &[(BarButtons::Dots, "Ronds à droite"), (BarButtons::DotsLeft, "À gauche"), (BarButtons::Windows, "Windows")]);
    if b.place != BarPlace::Merged {
        ui.add_space(10.0);
        ui.label("Couleur");
        segmented(ui, th, &mut b.themed, &[(false, "Noire"), (true, "Du thème")]);
    }
    if *b != before {
        app.acts.push(Action::SaveConfig);
    }
}
fn window(app: &mut App, ui: &mut Ui, th: &Theme) {
    ui.label(egui::RichText::new("Ouvrir").font(FontId::new(15.0, semi())));
    if crate::install::settled() {
        let mut on = app.cfg.startup.unwrap_or(false);
        if toggle(ui, th, &mut on, if app.cfg.capsule_on { "Démarrer avec Windows, en capsule" } else { "Démarrer avec Windows, près de l'horloge" }) {
            app.acts.push(Action::Startup(on));
        }
    }
    if toggle(ui, th, &mut app.cfg.opening, "Dessiner le logo à l'ouverture") {
        app.acts.push(Action::SaveConfig);
    }
    if app.cfg.opening && button(ui, th, icon::PLAY, "Revoir le logo", Kind::Quiet).clicked() {
        app.opening.wanted = true;
    }
    ui.add_space(12.0);
    ui.label(egui::RichText::new("Réduire et fermer").font(FontId::new(15.0, semi())));
    if app.cfg.capsule_on && toggle(ui, th, &mut app.cfg.mini_auto, "Passer en capsule quand je réduis") {
        app.acts.push(Action::SaveConfig);
    }
    if toggle(ui, th, &mut app.cfg.close_hides, "Garder la musique quand je ferme") {
        app.acts.push(Action::SaveConfig);
    }
    dim(ui, th, if app.cfg.close_hides { "Waves se range près de l'horloge. Pour l'arrêter : clic droit sur son icône, puis « Quitter »." } else { "Fermer la fenêtre arrête la musique et quitte Waves." });
}
fn capsule(app: &mut App, ui: &mut Ui, th: &Theme, part: SetPage) {
    // L'interrupteur n'est que sur la première page, sauf si elle est éteinte.
    if (part == SetPage::CapShow || !app.cfg.capsule_on) && toggle(ui, th, &mut app.cfg.capsule_on, "Utiliser la capsule") {
        if app.mini {
            app.acts.push(Action::MiniClose);
        }
        app.acts.push(Action::SaveConfig);
    }
    if !app.cfg.capsule_on {
        dim(ui, th, "Elle ne s'ouvre plus : Waves se réduit dans la barre des tâches. Tes réglages de capsule sont gardés.");
        return;
    }
    let before = app.cfg.capsule.clone();
    let c = &mut app.cfg.capsule;
    match part {
        SetPage::CapShow => {
            ui.add_space(10.0);
            ui.label(egui::RichText::new("Au repos").font(FontId::new(15.0, semi())));
            toggle(ui, th, &mut c.cover, "La pochette");
            toggle(ui, th, &mut c.title, "Le titre");
            toggle(ui, th, &mut c.bars, "Les barres qui bougent");
            ui.add_space(10.0);
            if *c != Capsule::default() && button(ui, th, icon::ARROW_COUNTER_CLOCKWISE, "Tout remettre comme au départ", Kind::Quiet).clicked() {
                *c = Capsule::default();
            }
        }
        SetPage::CapLook => {
            segmented(ui, th, &mut c.look, &[(Look::Black, "Noire"), (Look::Theme, "Thème"), (Look::Cover, "Pochette"), (Look::Own, "À moi")]);
            if c.look == Look::Own {
                ui.add_space(4.0);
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
            ui.add_space(6.0);
            let mut v = f64::from(c.opacity);
            slider(ui, th, "Opacité", &mut v, 40.0..=100.0, 5.0, " %");
            c.opacity = v as u8;
        }
        SetPage::CapSize => {
            let mut v = f64::from(c.scale);
            slider(ui, th, "Taille", &mut v, 70.0..=170.0, 5.0, " %");
            c.scale = v as u8;
            if c.title {
                let mut v = f64::from(c.width);
                slider(ui, th, "Largeur au repos", &mut v, 140.0..=360.0, 4.0, "");
                c.width = v as u16;
            }
        }
        _ => {
            toggle(ui, th, &mut c.news, "S'élargir à chaque nouveau titre");
            toggle(ui, th, &mut c.roll, "Faire défiler les titres trop longs");
        }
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
    if part == SetPage::CapDo {
        if toggle(ui, th, &mut app.cfg.mini_auto, "S'ouvrir quand je réduis Waves") {
            app.acts.push(Action::SaveConfig);
        }
        if toggle(ui, th, &mut app.cfg.tuck, "Rentrer dans le bord pendant un jeu en plein écran") {
            app.acts.push(Action::SaveConfig);
        }
    }
}
fn vinyl(app: &mut App, ui: &mut Ui, th: &Theme) {
    if toggle(ui, th, &mut app.cfg.vinyl, "Sortir le vinyle") {
        app.acts.push(Action::SaveConfig);
    }
    if app.cfg.vinyl {
        ui.add_space(8.0);
        super::vinyls::picker(app, ui, th);
    }
}
fn lyrics(app: &mut App, ui: &mut Ui, th: &Theme) {
    if !crate::lyrics::BUILT {
        dim(ui, th, "Cette version de Waves n'a pas les paroles.");
        return;
    }
    if toggle(ui, th, &mut app.cfg.lyrics, "Montrer les paroles") {
        app.acts.push(Action::SaveConfig);
    }
    if app.cfg.lyrics {
        if toggle(ui, th, &mut app.cfg.translate, "Traduire chaque ligne") {
            app.acts.push(Action::SaveConfig);
        }
        if app.cfg.translate {
            let now = crate::translate::lang(&app.cfg.translate_to);
            let mut to = now;
            egui::ComboBox::from_id_salt("langue").selected_text(crate::translate::LANGS.iter().find(|l| l.0 == now).map_or("", |l| l.1)).width(180.0).show_ui(ui, |ui| {
                for (code, name) in crate::translate::LANGS {
                    ui.selectable_value(&mut to, code, name);
                }
            });
            if to != now {
                app.cfg.translate_to = to.into();
                app.acts.push(Action::SaveConfig);
            }
            dim(ui, th, "Le texte passe par Google Traduction, sans compte. Cet accès n'est pas officiel et peut cesser de marcher.");
        }
    }
    ui.add_space(6.0);
    dim(ui, th, "Elles viennent de LRCLIB, qui reçoit le titre, l'artiste, l'album et la durée, jamais ton compte.");
    dim(ui, th, "Spotify interdit aux apps d'ajouter les paroles d'un autre service, et peut couper ton Client ID.");
}
fn sea(app: &mut App, ui: &mut Ui, th: &Theme) {
    if toggle(ui, th, &mut app.cfg.beat, "Bouger avec la musique") {
        app.acts.push(Action::SaveConfig);
    }
    dim(ui, th, "Les basses devant, les voix au milieu, les aigus au fond. Seulement quand la musique sort de ce PC.");
    dim(ui, th, "Le son n'est ni gardé ni envoyé, mais Spotify interdit aux apps de l'analyser, et peut couper ton Client ID.");
}
fn veille(app: &mut App, ui: &mut Ui, th: &Theme) {
    let mut on = app.cfg.veille > 0;
    if toggle(ui, th, &mut on, "Ouvrir le plein écran tout seul") {
        app.cfg.veille = if on { 5 } else { 0 };
        app.acts.push(Action::SaveConfig);
    }
    if on {
        ui.add_space(6.0);
        ui.label("Après, sans geste");
        if segmented(ui, th, &mut app.cfg.veille, &[(2, "2 min"), (5, "5 min"), (10, "10 min"), (20, "20 min")]) {
            app.acts.push(Action::SaveConfig);
        }
        let key = ui.scope_id().with("ecrans");
        let several = ui.data(|d| d.get_temp::<bool>(key)).unwrap_or_else(|| super::veille::screens().len() > 1);
        ui.data_mut(|d| d.insert_temp(key, several));
        if several {
            ui.add_space(6.0);
            ui.label("Sur quel écran");
            if segmented(ui, th, &mut app.cfg.veille_on, &[(0, "Tous"), (1, "Principal"), (2, "Deuxième")]) {
                app.acts.push(Action::SaveConfig);
            }
        }
        ui.add_space(8.0);
        if button(ui, th, icon::MOON, "Essayer", Kind::Quiet).clicked() {
            app.acts.push(Action::Veille);
        }
    }
    ui.add_space(4.0);
    dim(ui, th, "Seulement quand la musique joue, jamais pendant un jeu ou une vidéo. Un geste la referme.");
}
fn games(app: &mut App, ui: &mut Ui, th: &Theme) {
    if toggle(ui, th, &mut app.cfg.play_games, "Lancer sa playlist quand j'ouvre un jeu") {
        app.acts.push(Action::SaveConfig);
    }
    if app.cfg.capsule_on && toggle(ui, th, &mut app.cfg.tuck, "Rentrer la capsule dans le bord pendant un jeu") {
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
                let list = (ui.available_width() * 0.46).clamp(110.0, 200.0);
                let room = (ui.available_width() - list - 72.0).max(60.0);
                let (r, _) = ui.allocate_exact_size(vec2(room, 24.0), Sense::hover());
                line(ui, r, &g.name, FontId::new(14.0, semi()), th.text.0);
                let current = lists.iter().find(|p| p.0 == g.playlist).map_or(if g.playlist.is_empty() { "Choisir une playlist" } else { "Playlist introuvable" }, |p| p.1.as_str());
                let before = g.playlist.clone();
                egui::ComboBox::from_id_salt(("jeu", &g.exe)).selected_text(current).width(list).truncate().show_ui(ui, |ui| {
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
    dim(ui, th, "Les jeux déjà vus en plein écran sont proposés ici. Waves lit seulement leur nom, et la liste reste sur ce PC.");
}
fn videos(app: &mut App, ui: &mut Ui, th: &Theme) {
    ui.horizontal_wrapped(|ui| {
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
    ui.horizontal_wrapped(|ui| {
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
fn version(app: &mut App, ui: &mut Ui, th: &Theme) {
    use crate::{install, update, update::State};
    let settled = install::settled();
    ui.horizontal_wrapped(|ui| {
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
            let name = super::feats::level_name(&app.feats);
            if toggle(ui, th, &mut app.cfg.discord_level, &format!("Ajouter mon niveau : « {name} »")) {
                app.acts.push(Action::SaveConfig);
            }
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
        ui.horizontal_wrapped(|ui| {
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
    ui.horizontal_wrapped(|ui| {
        ui.add(egui::Spinner::new().color(th.primary.0));
        ui.label("Waves attend la copie et fait le reste.");
        if button(ui, th, "", "Rouvrir la page", Kind::Quiet).clicked() {
            app.acts.push(Action::DiscordPage);
        }
    });
    let key = ui.scope_id().with("numero-discord");
    let mut typed: String = ui.data(|d| d.get_temp(key)).unwrap_or_default();
    ui.horizontal_wrapped(|ui| {
        field(ui, th, &mut typed, "Ou colle le numéro ici", icon::IDENTIFICATION_CARD, ui.available_width().min(340.0), false);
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
            ui.horizontal_wrapped(|ui| {
                ui.add(egui::Spinner::new().color(th.primary.0));
                ui.label("L'app Spotify s'ouvre…");
            });
        }
        AppState::Installing | AppState::Login => {
            ui.horizontal_wrapped(|ui| {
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
            ui.horizontal_wrapped(|ui| {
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
