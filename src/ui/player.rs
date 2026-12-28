//! Lecteur : la barre du bas, ou du haut.
use super::*;
use crate::app::{App, AppState, SoloState};
use crate::layout::Tool;

pub fn show(app: &mut App, ui: &mut Ui) {
    let th = app.th.clone();
    let float = th.floating_player;
    let rad = if float { th.radius * 1.4 } else { 0.0 };
    // En verre, il est de la même matière que les panneaux, posé directement sur le fond.
    let ground = if th.glass > 0.0 { th.panel.0 } else { th.card.0 };
    let frame = egui::Frame::new().fill(ground).stroke(Stroke::new(1.0, th.line.0)).corner_radius(CornerRadius::same(rad as u8)).inner_margin(egui::Margin::symmetric(12, 8));
    let under = ui.painter().add(egui::Shape::Noop);
    let out = frame.show(ui, |ui| {
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 62.0), Sense::hover());
        let side = (rect.width() * 0.27).clamp(236.0, 340.0);
        let child = |ui: &mut Ui, id: &str, r: Rect, l: egui::Layout| ui.new_child(egui::UiBuilder::new().id_salt(id).max_rect(r).layout(l));

        // D'un côté, ce qui joue ; de l'autre, les boutons.
        let swap = app.cfg.layout.swapped;
        let left = if swap { rect.right() - side } else { rect.left() };
        let img = Rect::from_min_size(pos2(left, rect.center().y - 28.0), Vec2::splat(56.0));
        if let Some(t) = app.now.track.clone() {
            cover(ui, &mut app.images, &th, t.cover.small.as_deref(), img, false, icon::MUSIC_NOTE);
            app.scene.from = img;
            let r = ui.interact(img, ui.scope_id().with("pochette-en-cours"), Sense::click_and_drag()).on_hover_cursor(CursorIcon::PointingHand).on_hover_text("Plein écran (F11)");
            super::tracks::draggable(&r, &t);
            if r.clicked() {
                app.acts.push(Action::Full(true));
            }
            let tx = Rect::from_min_max(pos2(img.right() + 12.0, rect.center().y - 20.0), pos2(left + side - 40.0, rect.center().y + 20.0));
            // Un nouveau titre entre par le côté où l'on va.
            let (id, back) = (egui::Id::unique("titre-montre"), ui.data(|d| d.get_temp::<bool>(egui::Id::unique("recule"))).unwrap_or(false));
            if ui.data(|d| d.get_temp::<String>(id)).is_some_and(|u| u != t.uri) {
                fx::start(ui.ctx(), fx::key("titre"), 0);
            }
            ui.data_mut(|d| d.insert_temp(id, t.uri.clone()));
            let k = fx::progress(ui.ctx(), fx::key("titre"), 0.35).map_or(1.0, |(k, _)| fx::out(k));
            let mut names = child(ui, "noms", tx, egui::Layout::left_to_right(egui::Align::Center));
            names.multiply_opacity(k);
            let slide = tx;
            let tx = tx.translate(vec2(if back { -22.0 } else { 22.0 } * (1.0 - k), 0.0));
            let title = link(&names, Rect::from_min_size(tx.min, vec2(tx.width(), 21.0)), &t.name, FontId::new(14.5, semi()), th.text.0, th.text.0, "titre-en-cours");
            if title.clicked() && !t.album.id.is_empty() {
                app.acts.push(Action::Go(View::Album(t.album.id.clone())));
            }
            let who = link(&names, Rect::from_min_size(tx.min + vec2(0.0, 20.0), vec2(tx.width(), 19.0)), &t.artist_line(), FontId::proportional(13.0), th.text_dim.0, th.text.0, "artiste-en-cours");
            if let (true, Some(a)) = (who.clicked(), t.artists.first().filter(|a| !a.id.is_empty())) {
                app.acts.push(Action::Go(View::Artist(a.id.clone())));
            }
            let mut c = child(ui, "coeur", Rect::from_min_size(pos2(slide.right() + 4.0, rect.center().y - 17.0), Vec2::splat(34.0)), egui::Layout::left_to_right(egui::Align::Center));
            heart(app, &mut c, &th, 34.0, t);
        } else {
            ui.painter().rect_filled(img, 4, th.selected.0);
            ui.painter().text(img.center(), Align2::CENTER_CENTER, icon::MUSIC_NOTE, FontId::proportional(24.0), th.text_dim.0);
            line(ui, Rect::from_min_max(pos2(img.right() + 12.0, rect.top()), pos2(left + side, rect.bottom())), "Rien en lecture", FontId::proportional(14.0), th.text_dim.0);
        }

        // Au centre : commandes et avancement.
        let mid = Rect::from_min_max(pos2(rect.left() + side + 10.0, rect.top()), pos2(rect.right() - side - 10.0, rect.bottom()));
        let w = 34.0 * 4.0 + 40.0 + 8.0 * 4.0;
        let mut c = child(ui, "commandes", Rect::from_center_size(pos2(mid.center().x, mid.top() + 20.0), vec2(w, 40.0)), egui::Layout::left_to_right(egui::Align::Center));
        c.spacing_mut().item_spacing.x = 8.0;
        transport(app, &mut c, &th, 34.0, 40.0);
        let long = (mid.width() - 104.0).clamp(60.0, 620.0);
        timeline(app, ui, &th, pos2(mid.center().x, mid.bottom() - 9.0), long, 12.0, th.text_dim.0, false);

        // Les boutons gardent leur ordre à l'écran, calés contre le bord.
        let zone = if swap { Rect::from_min_max(rect.min, pos2(rect.left() + side, rect.bottom())) } else { Rect::from_min_max(pos2(rect.right() - side, rect.top()), rect.max) };
        let way = if swap { egui::Layout::left_to_right(egui::Align::Center) } else { egui::Layout::right_to_left(egui::Align::Center) };
        let mut c = child(ui, "options", zone, way);
        c.spacing_mut().item_spacing.x = 4.0;
        let mut list: Vec<Tool> = app.cfg.layout.tools.iter().filter(|x| x.1 && (x.0 != Tool::Mini || app.cfg.capsule_on)).map(|x| x.0).collect();
        if !swap {
            list.reverse();
        }
        for t in list {
            tool(app, &mut c, &th, t, side);
        }
        if !app.now.quality.is_empty() && side > 300.0 {
            c.label(egui::RichText::new(icon::WAVEFORM).size(17.0).color(th.success.0)).on_hover_text(format!("Qualité : {}", app.now.quality));
        }
    });
    ui.painter().set(under, glass::pane(ui, &th, out.response.rect, rad));
}

/// Icône et nom d'un bouton du lecteur.
pub fn tool_name(t: Tool) -> (&'static str, &'static str) {
    match t {
        Tool::Queue => (icon::QUEUE, "File d'attente"),
        Tool::Devices => (icon::DEVICES, "Choisir l'appareil"),
        Tool::Mini => (icon::PICTURE_IN_PICTURE, "Mini-lecteur"),
        Tool::Volume => (icon::SPEAKER_HIGH, "Volume"),
        Tool::Full => (icon::CORNERS_OUT, "Plein écran"),
    }
}
fn tool(app: &mut App, c: &mut Ui, th: &Theme, t: Tool, side: f32) {
    match t {
        Tool::Full => if icon_btn(c, th, icon::CORNERS_OUT, 32.0, false, "Plein écran (F11)").clicked() {
            app.acts.push(Action::Full(true));
        },
        Tool::Volume => volume(app, c, th, 32.0, (side - 262.0).clamp(46.0, 110.0)),
        Tool::Mini => if icon_btn(c, th, icon::PICTURE_IN_PICTURE, 32.0, app.mini, "Mini-lecteur (Ctrl+M)").clicked() {
            app.acts.push(Action::Mini);
        },
        Tool::Devices => {
            let r = icon_btn(c, th, icon::DEVICES, 32.0, app.cfg.output != "ce-pc", "Choisir l'appareil");
            if r.clicked() {
                app.acts.push(Action::Devices);
            }
            egui::Popup::menu(&r).width(270.0).show(|ui| devices(app, ui, th));
        }
        Tool::Queue => {
            let q = icon_btn(c, th, icon::QUEUE, 32.0, app.view == View::Queue, "File d'attente");
            if let Some((k, n)) = fx::progress(c.ctx(), fx::key("file"), 0.8) {
                fx::ring(c, q.rect.center(), 18.0, k, th.primary.0);
                fx::plus(c, q.rect.center_top() + vec2(0.0, 2.0), k, n, th.primary.0);
            }
            if q.clicked() {
                app.acts.push(if app.view == View::Queue { Action::Back } else { Action::Go(View::Queue) });
            }
        }
    }
}

/// Morceaux communs au lecteur, au mini-lecteur et au plein écran.
pub fn heart(app: &mut App, ui: &mut Ui, th: &Theme, size: f32, t: Track) {
    let saved = app.now.saved == Some(true);
    let mut th = th.clone();
    th.primary = th.alternate;
    if icon_btn(ui, &th, icon::HEART, size, saved, if saved { "Retirer des titres likés" } else { "Ajouter aux titres likés" }).clicked() {
        app.acts.push(Action::Like(t, !saved));
    }
}
pub fn transport(app: &mut App, ui: &mut Ui, th: &Theme, size: f32, play: f32) {
    if icon_btn(ui, th, icon::SHUFFLE, size, app.now.shuffle, "Lecture aléatoire (Ctrl+S)").clicked() {
        app.acts.push(Action::Shuffle);
    }
    if icon_btn(ui, th, icon::SKIP_BACK, size, false, "Titre précédent (Ctrl+←)").clicked() {
        app.acts.push(Action::Previous);
    }
    if play_circle(ui, th, app.now.playing, play).clicked() {
        app.acts.push(Action::Toggle);
    }
    if icon_btn(ui, th, icon::SKIP_FORWARD, size, false, "Titre suivant (Ctrl+→)").clicked() {
        app.acts.push(Action::Next);
    }
    let (ic, tip) = match app.now.repeat.as_str() { "track" => (icon::REPEAT_ONCE, "Répète ce titre (Ctrl+R)"), "context" => (icon::REPEAT, "Répète la liste (Ctrl+R)"), _ => (icon::REPEAT, "Répéter (Ctrl+R)") };
    if icon_btn(ui, th, ic, size, app.now.repeat != "off", tip).clicked() {
        app.acts.push(Action::Repeat);
    }
}
/// La barre d'avancement, avec le temps écoulé à gauche et la durée à droite.
#[allow(clippy::too_many_arguments)]
pub fn timeline(app: &mut App, ui: &mut Ui, th: &Theme, at: egui::Pos2, long: f32, font: f32, ink: Color32, always: bool) {
    let total = app.now.track.as_ref().map_or(0, |t| t.duration_ms);
    let pos = app.now.position();
    let mut c = ui.new_child(egui::UiBuilder::new().id_salt("avancement").max_rect(Rect::from_center_size(at, vec2(long, 24.0))).layout(egui::Layout::left_to_right(egui::Align::Center)));
    let (live, done) = bars::show(&mut c, th, app.cfg.progress, if total > 0 { pos as f32 / total as f32 } else { 0.0 }, long, app.now.playing, total, always);
    let shown = live.map_or(pos, |v| (v * total as f32) as u64);
    if let (Some(v), true, true) = (live, done, total > 0) {
        app.acts.push(Action::Seek((v * total as f32) as u64));
    }
    ui.painter().text(pos2(at.x - long / 2.0 - 10.0, at.y), Align2::RIGHT_CENTER, clock(shown), FontId::proportional(font), ink);
    ui.painter().text(pos2(at.x + long / 2.0 + 10.0, at.y), Align2::LEFT_CENTER, clock(total), FontId::proportional(font), ink);
}
/// Bouton muet, puis barre de volume, de gauche à droite dans les deux sens de rangement.
pub fn volume(app: &mut App, c: &mut Ui, th: &Theme, size: f32, long: f32) {
    let slide = |app: &mut App, c: &mut Ui| {
        let (live, done) = bar(c, th, "volume", app.now.volume as f32 / 100.0, long, "Volume");
        if let Some(v) = live {
            app.acts.push(Action::Volume((v * 100.0).round() as u8, done));
        }
    };
    let back = c.layout().prefer_right_to_left();
    if back {
        slide(app, c);
    }
    let ic = match app.now.volume { 0 => icon::SPEAKER_X, 1..=45 => icon::SPEAKER_LOW, _ => icon::SPEAKER_HIGH };
    if icon_btn(c, th, ic, size, false, if app.now.volume == 0 { "Remettre le son (M)" } else { "Couper le son (M)" }).clicked() {
        app.acts.push(Action::Mute);
    }
    if !back {
        slide(app, c);
    }
}
/// La molette règle le volume.
pub fn wheel(app: &mut App, ui: &Ui) {
    let wheel = ui.input(|i| i.smooth_scroll_delta().y);
    if wheel != 0.0 && app.now.track.is_some() {
        let v = (app.now.volume as f32 + wheel.signum() * wheel.abs().clamp(1.0, 5.0)).clamp(0.0, 100.0) as u8;
        app.acts.push(Action::Volume(v, true));
        app.volume_seen = Some(std::time::Instant::now());
    }
}

fn devices(app: &mut App, ui: &mut Ui, th: &Theme) {
    ui.label(egui::RichText::new("Écouter sur").font(FontId::new(15.0, semi())));
    let row = |ui: &mut Ui, ic: &str, name: &str, sub: &str, on: bool| {
        let (rect, r) = ui.allocate_exact_size(vec2(ui.available_width(), 46.0), Sense::click());
        ui.painter().rect_filled(rect, th.rad_small(), th.hover.0.gamma_multiply(hover_t(ui, &r)));
        let c = if on { th.primary.0 } else { th.text.0 };
        ui.painter().text(pos2(rect.left() + 20.0, rect.center().y), Align2::CENTER_CENTER, ic, FontId::proportional(20.0), c);
        let tx = pos2(rect.left() + 42.0, rect.top() + 5.0);
        line(ui, Rect::from_min_size(tx, vec2(rect.width() - 70.0, 19.0)), name, FontId::new(14.0, semi()), th.text.0);
        line(ui, Rect::from_min_size(tx + vec2(0.0, 18.0), vec2(rect.width() - 70.0, 17.0)), sub, FontId::proportional(12.0), th.text_dim.0);
        if on {
            ui.painter().text(pos2(rect.right() - 16.0, rect.center().y), Align2::CENTER_CENTER, icon::CHECK, FontId::proportional(17.0), c);
        }
        label_for(&r, name);
        r.on_hover_cursor(CursorIcon::PointingHand).clicked()
    };
    let expiry = app.solo_left().map_or("Soloist, prêt".into(), |l| format!("Soloist, expire dans {}", super::guide::remaining(l, false)));
    let sub = if app.uses_app() {
        match &app.app_state { AppState::Ready => "App Spotify, prête", AppState::Opening => "L'app Spotify s'ouvre…", AppState::Installing => "L'app Spotify s'installe…", AppState::Login => "Connecte-toi dans l'app Spotify", AppState::Closed => "App Spotify", AppState::Failed(_) => "App Spotify introuvable, clique pour réessayer" }
    } else {
        match &app.solo_state { SoloState::Ready => expiry.as_str(), SoloState::Pairing => "Soloist, à associer depuis l'app Spotify", SoloState::Starting => "Soloist démarre…", _ => "Choisir un lecteur" }
    };
    if row(ui, icon::DESKTOP, "Ce PC", sub, app.cfg.output == "ce-pc") {
        let ready = app.uses_app() || matches!(app.solo_state, SoloState::Ready | SoloState::Starting | SoloState::Pairing);
        app.acts.push(if ready { Action::Output("ce-pc".into()) } else { Action::Choice(true) });
    }
    if row(ui, icon::ARROWS_LEFT_RIGHT, "Changer de lecteur", "Comparer Soloist et l'app Spotify", false) {
        app.acts.push(Action::Choice(true));
    }
    // Déjà proposée sous le nom « Ce PC ».
    let ours = app.app_device.clone().filter(|_| app.uses_app());
    for d in app.devices.iter().filter(|d| d.name != crate::soloist::DEVICE_NAME && ours.as_ref() != Some(&d.id)) {
        let (ic, kind) = match d.kind.as_str() { "Smartphone" => (icon::DEVICE_MOBILE, "Téléphone"), "Speaker" => (icon::SPEAKER_HIFI, "Enceinte"), "Tablet" => (icon::DEVICE_TABLET, "Tablette"), "TV" => (icon::TELEVISION, "Télévision"), _ => (icon::LAPTOP, "Ordinateur") };
        if row(ui, ic, &d.name, if d.active { "Actif" } else { kind }, app.cfg.output == d.id) {
            app.acts.push(Action::Output(d.id.clone()));
        }
    }
    dim(ui, th, "Un appareil n'apparaît que si Spotify y est ouvert.");
}
