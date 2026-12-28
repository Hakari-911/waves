//! Barre du haut, rail, bibliothèque et pages de musique.
use super::tracks::{From, ListState, Opts, list, plain};
use super::*;
use crate::app::{App, Head, Page};
use crate::cx;
use crate::layout::{Icon, Part, Side};

pub fn top_bar(app: &mut App, ui: &mut Ui) {
    let th = app.th.clone();
    // Sans barre au-dessus, celle-ci la remplace : on la tient pour déplacer la fenêtre.
    let window = ui.ctx().viewport_rect();
    let row = ui.max_rect();
    let whole = if app.cfg.layout.search == Side::Top { Rect::from_min_max(window.min, pos2(window.right(), row.top() + 46.0)) } else { Rect::from_x_y_ranges(window.x_range(), row.top() - 8.0..=row.top() + 46.0) };
    if titlebar::place(app) != crate::config::BarPlace::Above {
        titlebar::grip(app, ui, whole);
    }
    if titlebar::place(app) == crate::config::BarPlace::Merged {
        titlebar::merged(app, ui, whole);
    }
    let (left, right) = titlebar::merged_room(app, ui.ctx());
    let mut free = ui.max_rect();
    // La marge du panneau compte déjà pour une partie de cette place.
    (free.min.x, free.max.x) = (free.min.x + (left - 6.0).max(0.0), free.max.x - (right - 4.0).max(0.0));
    ui.scope_builder(egui::UiBuilder::new().max_rect(free).layout(egui::Layout::left_to_right(egui::Align::Center)), |ui| {
        ui.set_height(38.0);
        let (r, _) = ui.allocate_exact_size(vec2(34.0, 34.0), Sense::hover());
        logo(ui, r.center(), 30.0);
        ui.add(egui::Label::new(egui::RichText::new("Waves").font(FontId::new(19.0, semi()))).selectable(false));
        if app.demo {
            let (r, _) = ui.allocate_exact_size(vec2(52.0, 22.0), Sense::hover());
            ui.painter().rect_stroke(r, 11, Stroke::new(1.0, th.tertiary.0.gamma_multiply(0.7)), StrokeKind::Inside);
            ui.painter().text(r.center(), Align2::CENTER_CENTER, "Démo", FontId::new(12.0, semi()), if th.dark { th.tertiary.0 } else { th.warning.0 });
        }
        ui.add_space(6.0);
        ui.add_enabled_ui(!app.back.is_empty(), |ui| if icon_btn(ui, &th, icon::CARET_LEFT, 32.0, false, "Précédent (Alt+←)").clicked() { app.acts.push(Action::Back) });
        ui.add_enabled_ui(!app.forward.is_empty(), |ui| if icon_btn(ui, &th, icon::CARET_RIGHT, 32.0, false, "Suivant (Alt+→)").clicked() { app.acts.push(Action::Forward) });
        let w = (ui.available_width() - 330.0).clamp(200.0, 460.0);
        ui.add_space(((ui.available_width() - w - 200.0) / 2.0).max(4.0));
        let f = field(ui, &th, &mut app.search.text, "Rechercher, ou coller un lien Spotify…  (Ctrl+K)", icon::MAGNIFYING_GLASS, w, false);
        if std::mem::take(&mut app.search.focus) {
            f.request_focus();
        }
        if f.changed() {
            app.search_changed();
        }
        if f.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
            app.acts.push(Action::Go(View::Search));
            app.send_search();
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let name = if app.me.name.is_empty() { "Compte".to_owned() } else { app.me.name.chars().take(22).collect() };
            let r = ui.add(egui::Button::new(format!("{}  {name}", icon::USER_CIRCLE)).frame_when_inactive(false)).on_hover_cursor(CursorIcon::PointingHand);
            egui::Popup::menu(&r).show(|ui| {
                ui.set_min_width(200.0);
                if ui.button(format!("{}  Paramètres", icon::GEAR_SIX)).clicked() {
                    app.acts.push(Action::Settings(crate::app::SetPage::Account));
                }
                if !app.demo && ui.button(format!("{}  Ouvrir Spotify", icon::ARROW_SQUARE_OUT)).clicked() {
                    app.acts.push(Action::Open("https://open.spotify.com".into()));
                }
                if ui.button(format!("{}  {}", icon::SIGN_OUT, if app.demo { "Quitter la démo" } else { "Se déconnecter" })).clicked() {
                    app.acts.push(Action::Logout);
                }
            });
            if app.cfg.level_badge && matches!(app.session, crate::app::Session::In) && super::feats::badge(app, ui, &th) {
                app.acts.push(Action::Settings(crate::app::SetPage::Feats));
            }
            if app.cfg.flame_badge && matches!(app.session, crate::app::Session::In) && super::feats::flame_badge(app, ui, &th) {
                app.acts.push(Action::Settings(crate::app::SetPage::Feats));
            }
            fresh(app, ui, &th);
        });
    });
}

/// Nouvelle version trouvée : un bouton visible sur toutes les pages, qui apparaît pendant que Waves tourne.
fn fresh(app: &mut App, ui: &mut Ui, th: &Theme) {
    use crate::update::State::*;
    let (text, tip, ready) = match &app.update {
        Ready(t) => ("Mettre à jour", format!("Waves {} est disponible. Waves se rouvre tout seul.", t.trim_start_matches('v')), true),
        Getting(_) => ("Installation…", "La nouvelle version se télécharge.".to_owned(), false),
        _ => return,
    };
    // Dans une petite fenêtre, l'icône seule.
    let wide = ui.ctx().viewport_rect().width() > 1080.0;
    let id = egui::Id::unique("mise-a-jour-vue");
    if ui.data(|d| d.get_temp::<bool>(id)).is_none() {
        ui.data_mut(|d| d.insert_temp(id, true));
        fx::start(ui.ctx(), id.with("arrive"), 0);
    }
    let k = fx::progress(ui.ctx(), id.with("arrive"), 0.9);
    ui.scope(|ui| {
        ui.set_opacity(k.map_or(1.0, |(k, _)| fx::out(k * 2.0)));
        ui.add_enabled_ui(ready, |ui| {
            let r = if wide { button(ui, th, icon::DOWNLOAD_SIMPLE, text, Kind::Main) } else { icon_btn(ui, th, icon::DOWNLOAD_SIMPLE, 34.0, true, text) };
            if let Some((k, _)) = k {
                fx::ring(ui, r.rect.center(), r.rect.width() * 0.6, k, th.primary.0);
            }
            if r.on_hover_text(tip).clicked() {
                app.acts.push(Action::UpdateGet);
            }
        });
    });
}

/// Une icône de la barre : sa place, à dessiner une fois la goutte de verre posée.
struct Spot {
    shape: egui::layers::ShapeIdx,
    rect: Rect,
    ic: &'static str,
    on: bool,
    hovered: bool,
    scale: f32,
}
/// Icône, nom et page d'un élément de la barre.
pub fn rail_item(i: Icon) -> (&'static str, &'static str, View) {
    match i {
        Icon::Home => (icon::HOUSE, "Accueil", View::Home),
        Icon::Search => (icon::MAGNIFYING_GLASS, "Recherche", View::Search),
        Icon::Liked => (icon::HEART, "Titres likés", View::Liked),
        Icon::Albums => (icon::VINYL_RECORD, "Albums enregistrés", View::Albums),
        Icon::Queue => (icon::QUEUE, "File d'attente", View::Queue),
        Icon::Recap => (icon::CHART_BAR, "Bilan", View::Recap),
        Icon::Video => (icon::FILM_STRIP, "Musiques d'une vidéo", View::Video),
        Icon::Gap => (icon::ARROWS_OUT_LINE_HORIZONTAL, "Espace", View::Home),
        Icon::Themes => (icon::PALETTE, "Thèmes", View::Themes),
        Icon::Settings => (icon::GEAR_SIX, "Paramètres", View::Settings),
    }
}
/// Centre de chaque icône le long de la barre : le premier groupe au début, le second à la fin.
/// Un seul groupe dans une barre couchée se place au milieu, comme un dock.
fn rail_places(from: f32, to: f32, first: usize, last: usize, center: bool) -> Vec<f32> {
    const STEP: f32 = 48.0;
    let n = (first + last) as f32;
    // Trop d'icônes pour la place : elles se serrent.
    let step = STEP.min((to - from) / (n + if last > 0 { 0.4 } else { 0.0 }).max(1.0));
    let start = if center && last == 0 { (from + to - step * n) / 2.0 } else { from };
    (0..first).map(|k| start + step * (k as f32 + 0.5)).chain((0..last).map(|k| to - step * (last - k) as f32 + step * 0.5)).collect()
}
pub fn rail(app: &mut App, ui: &mut Ui) {
    let th = app.th.clone();
    let (glass, tall) = (th.glass > 0.0, app.cfg.layout.rail.tall());
    // Dessous, dans l'ordre : les plaques de verre, la goutte du survol, la pastille de la page ouverte.
    let [plates, ghost, under] = std::array::from_fn(|_| ui.painter().add(egui::Shape::Noop));
    let (first, last) = app.cfg.layout.groups();
    let all = ui.max_rect();
    let edge = if glass { 1.0 } else { 0.0 };
    let (from, to) = if tall { (all.top() + edge, all.bottom() - edge) } else { (all.left() + 12.0, all.right() - 12.0) };
    let places = rail_places(from, to, first.len(), last.len(), !tall);
    let gap = places.windows(2).map(|w| w[1] - w[0]).fold(48.0, f32::min);
    let mut spots: Vec<Spot> = vec![];
    for (i, at) in first.iter().chain(&last).zip(places) {
        let (ic, tip, v) = rail_item(*i);
        // Ses pages font partie du bilan.
        let on = app.view == v || v == View::Recap && matches!(app.view, View::RecapArtists | View::RecapSongs | View::RecapLost);
        let c = if tall { pos2(all.center().x, at) } else { pos2(at, all.center().y) };
        let sq = Rect::from_center_size(c, Vec2::splat(40.0f32.min(gap - 2.0)));
        let cell = Rect::from_center_size(c, if tall { vec2(all.width(), gap) } else { vec2(gap, all.height()) });
        let r = ui.interact(cell, ui.scope_id().with(ic), Sense::click());
        let (t, h) = (ui.ctx().animate_bool(r.id.with("ouvert"), on), hover_t(ui, &r));
        if !glass {
            if !on {
                ui.painter().rect_filled(sq, th.rad(), th.hover.0.gamma_multiply(h));
            }
            let c = mix(mix(th.text_dim.0, th.text.0, h), Theme::on(th.primary.0), t);
            ui.painter().text(sq.center(), Align2::CENTER_CENTER, ic, FontId::new(21.0, if on { fill() } else { egui::FontFamily::Proportional }), c);
        }
        let press = ui.ctx().animate_bool(r.id.with("presse"), r.is_pointer_button_down_on());
        let pop = fx::progress(ui.ctx(), r.id.with("clic"), 0.45).map_or(0.0, |(k, _)| fx::bump(k));
        spots.push(Spot { shape: ui.painter().add(egui::Shape::Noop), rect: sq, ic, on, hovered: r.hovered() || r.has_focus(), scale: 1.0 - 0.14 * press + 0.16 * pop });
        focus_ring(ui, &r, sq, th.rad(), &th);
        label_for(&r, tip);
        if v == View::Liked {
            let (over, dropped) = super::tracks::drop_on(&r, "Ajouter aux titres likés");
            if over {
                ui.painter().rect_stroke(sq, th.rad(), Stroke::new(2.0, th.primary.0), StrokeKind::Outside);
            }
            app.acts.extend(dropped.map(|t| Action::Like(t, true)));
            if let Some((k, n)) = fx::progress(ui.ctx(), fx::key("likes"), 0.8) {
                fx::ring(ui, sq.center(), 24.0, k, th.alternate.0);
                fx::plus(ui, sq.right_top() + vec2(2.0, 6.0), k, n, th.alternate.0);
            }
        }
        let id = r.id;
        if r.on_hover_cursor(CursorIcon::PointingHand).on_hover_text(tip).clicked() {
            fx::start(ui.ctx(), id.with("clic"), 0);
            app.acts.push(Action::Go(v));
        }
    }
    if spots.is_empty() {
        return;
    }
    let (id, ctx) = (egui::Id::unique(("rail-pastille", tall)), ui.ctx().clone());
    let open = spots.iter().find(|s| s.on).map(|s| s.rect);
    let a = ctx.animate_bool(id.with("visible"), open.is_some());
    if glass {
        return liquid(ui, &th, id, a, &spots, first.len(), tall, [plates, ghost, under]);
    }
    let along = |r: Rect| if tall { r.top() - all.top() } else { r.left() - all.left() };
    let at = match open {
        Some(sq) => Some(fx::glide(&ctx, id, along(sq), 16.0)),
        None => fx::hold(&ctx, id),
    };
    if let Some(at) = at.filter(|_| a > 0.0) {
        let size = spots[0].rect.size();
        let min = if tall { pos2(all.center().x - size.x / 2.0, all.top() + at) } else { pos2(all.left() + at, all.center().y - size.y / 2.0) };
        ui.painter().set(under, egui::epaint::RectShape::filled(Rect::from_min_size(min, size), th.rad(), th.primary.0.gamma_multiply(a)));
    }
}
/// Barre en verre : deux plaques en pilule, une goutte qui coule vers la page ouverte, une autre sous la souris.
#[allow(clippy::too_many_arguments)]
fn liquid(ui: &Ui, th: &Theme, id: egui::Id, a: f32, spots: &[Spot], first: usize, tall: bool, [plates, ghost, under]: [egui::layers::ShapeIdx; 3]) {
    const TALL: f32 = 40.0;
    let ctx = ui.ctx();
    let plate = |l: &[Spot]| {
        if l.is_empty() {
            return egui::Shape::Noop;
        }
        let r = l.iter().fold(Rect::NOTHING, |r, s| r.union(s.rect)).expand(4.0);
        egui::Shape::Vec(vec![egui::epaint::RectShape::filled(r, CornerRadius::same(24), th.panel.0).into(), glass::pane(ui, th, r, 24.0)])
    };
    let (up, down) = spots.split_at(first);
    ui.painter().set(plates, egui::Shape::Vec(vec![plate(up), plate(down)]));

    // Les places se comptent depuis le haut de la barre : si toute la colonne bouge, la goutte la suit d'un bloc.
    let start = |r: Rect| if tall { r.top() } else { r.left() };
    let (mid, base) = (spots[0].rect.center(), start(spots[0].rect));
    let shape = |d: glass::Drop, alpha: f32| {
        // Le même volume : plus elle s'allonge, plus elle est fine ; tassée, elle s'élargit.
        let s = d.stretch(TALL).clamp(-0.3, 1.0);
        let w = TALL * (1.0 - if s > 0.0 { 0.24 } else { 0.5 } * s);
        let long = base + d.top..=base + d.bottom;
        let r = if tall { Rect::from_x_y_ranges(mid.x - w / 2.0..=mid.x + w / 2.0, long) } else { Rect::from_x_y_ranges(long, mid.y - w / 2.0..=mid.y + w / 2.0) };
        (r, glass::drop_shape(ui, th, r, w / 2.0, d.lift(), alpha))
    };
    let over = spots.iter().find(|s| s.hovered && !s.on).map(|s| start(s.rect) - base);
    let g = ctx.animate_bool_with_time(id.with("survol"), over.is_some(), 0.16 * th.animation);
    let gone = ctx.data(|d| d.get_temp::<f32>(id.with("efface"))).unwrap_or(0.0) <= 0.0;
    ctx.data_mut(|d| d.insert_temp(id.with("efface"), g));
    if let Some(d) = glass::flow(ctx, id.with("goutte-survol"), over, TALL, gone).filter(|_| g > 0.0) {
        ui.painter().set(ghost, shape(d, 0.5 * g).1);
    }
    let main = glass::flow(ctx, id.with("goutte"), spots.iter().find(|s| s.on).map(|s| start(s.rect) - base), TALL, false).filter(|_| a > 0.0);
    let (rect, lift) = main.map_or((Rect::NOTHING, 0.0), |d| {
        let (r, s) = shape(d, a);
        ui.painter().set(under, s);
        (r, d.lift())
    });
    for s in spots {
        // La couleur suit la goutte : une icône s'allume quand elle passe dessous, et grossit comme sous une loupe.
        let common = rect.intersect(s.rect).size();
        let k = (if tall { common.y } else { common.x } / TALL).clamp(0.0, 1.0) * a;
        let h = ctx.animate_bool_responsive(id.with(("icone", s.ic)), s.hovered);
        let c = mix(mix(th.text_dim.0, th.text.0, h), th.primary.0, k);
        let size = 21.0 * s.scale * (1.0 + 0.05 * h + 0.24 * lift * k);
        let font = FontId::new((size * 2.0).round() / 2.0, if k > 0.5 { fill() } else { egui::FontFamily::Proportional });
        let text = ui.painter().layout_no_wrap(s.ic.into(), font, c);
        ui.painter().set(s.shape, egui::epaint::TextShape::new(s.rect.center() - text.size() / 2.0, text, c));
    }
}

pub fn library(app: &mut App, ui: &mut Ui) {
    let th = app.th.clone();
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new("Playlists").font(FontId::new(16.0, semi())));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let plus = icon_btn(ui, &th, icon::PLUS, 30.0, false, "Nouvelle playlist");
            let (over, dropped) = super::tracks::drop_on(&plus, "Créer une playlist avec ce titre");
            if over {
                ui.painter().circle_stroke(plus.rect.center(), 16.0, Stroke::new(2.0, th.primary.0));
            }
            if plus.clicked() {
                app.acts.push(Action::NewPlaylist(vec![]));
            }
            app.acts.extend(dropped.map(|t| Action::NewPlaylist(vec![t.uri])));
        });
    });
    let w = ui.available_width();
    let f = field(ui, &th, &mut app.library_filter, "Filtrer", icon::FUNNEL_SIMPLE, w, false);
    if wished(ui.ctx(), "filtre-playlists") {
        f.request_focus();
    }
    ui.add_space(2.0);
    let f = deunicode::deunicode(app.library_filter.trim()).to_lowercase();
    let shown: Vec<usize> = (0..app.playlists.len()).filter(|&i| f.is_empty() || deunicode::deunicode(&app.playlists[i].name).to_lowercase().contains(&f)).collect();
    if app.playlists.is_empty() {
        if app.playlists_loading {
            skeleton(ui, &th, 7);
        } else {
            dim(ui, &th, "Aucune playlist pour le moment. Crée la première avec le bouton +.");
        }
        return;
    }
    if shown.is_empty() {
        dim(ui, &th, "Aucune playlist ne porte ce nom.");
    }
    ui.spacing_mut().item_spacing.y = 2.0;
    egui::ScrollArea::vertical().auto_shrink(false).show_rows(ui, 52.0, shown.len(), |ui, range| {
        const STEP: f32 = 54.0;
        let ctx = ui.ctx().clone();
        let dragging = egui::DragAndDrop::has_payload_of_type::<super::tracks::Dragged>(&ctx);
        let moved = egui::DragAndDrop::payload::<MovedList>(&ctx);
        let (at, clip) = (ctx.pointer_interact_pos(), ui.clip_rect());
        if let (true, Some(at)) = (dragging || moved.is_some(), at.filter(|p| clip.x_range().contains(p.x))) {
            // La liste défile seule quand on tient quelque chose près de son bord.
            let push = if at.y < clip.top() + 34.0 { 7.0 } else if at.y > clip.bottom() - 34.0 { -7.0 } else { 0.0 };
            if push != 0.0 {
                ui.scroll_with_delta(vec2(0.0, push));
                ctx.request_repaint();
            }
        }
        let top = ui.max_rect().top() - range.start as f32 * STEP;
        let mut order = shown.clone();
        let mut held = None;
        if let Some((m, from)) = moved.and_then(|m| Some((m.clone(), order.iter().position(|&i| app.playlists[i].id == m.0)?))) {
            held = Some(m.0.clone());
            // Les autres playlists s'écartent là où celle-ci serait posée ; hors de la colonne, rien ne change.
            if let Some(at) = at.filter(|p| clip.expand(24.0).contains(*p)) {
                let to = (((at.y - top) / STEP).max(0.0) as usize).min(order.len() - 1);
                let it = order.remove(from);
                order.insert(to, it);
                if ctx.input(|i| i.pointer.any_released()) {
                    egui::DragAndDrop::take_payload::<MovedList>(&ctx);
                    held = None;
                    fx::put(&ctx, row_id(&m.0), at.y - top - 26.0);
                    if to != from {
                        let id_at = |k: usize| order.get(k).map(|&i| app.playlists[i].id.clone());
                        app.acts.push(Action::MovePlaylist { id: m.0.clone(), after: to.checked_sub(1).and_then(id_at), before: id_at(to + 1) });
                    }
                }
            }
        }
        let glassy = th.glass > 0.0;
        let drops: [_; 2] = std::array::from_fn(|_| ui.painter().add(egui::Shape::Noop));
        let (left, width, mut over) = (ui.max_rect().left(), ui.available_width(), None);
        for i in range {
            let p = &app.playlists[order[i]];
            let v = View::Playlist(p.id.clone());
            let on = app.view == v;
            let (_, slot) = ui.allocate_space(vec2(ui.available_width(), 52.0));
            // L'identifiant suit la playlist, pas sa place : le geste continue quand l'ordre change.
            let r = ui.interact(slot, ui.scope_id().with(("ligne", &p.id)), Sense::click_and_drag());
            if r.drag_started() {
                egui::DragAndDrop::set_payload(&ctx, MovedList(p.id.clone()));
            }
            let y = fx::glide(&ctx, row_id(&p.id), slot.top() - top, 15.0);
            let rect = Rect::from_min_size(pos2(slot.left(), top + y), slot.size());
            if held.as_ref() == Some(&p.id) {
                ui.painter().rect(slot.shrink(1.0), th.rad(), th.primary.0.gamma_multiply(0.08), Stroke::new(1.0, th.primary.0.gamma_multiply(0.5)), StrokeKind::Inside);
                continue;
            }
            let h = ctx.animate_bool_responsive(ui.scope_id().with(("playlist", &p.id)), r.hovered() || r.has_focus());
            let t = ctx.animate_bool(ui.scope_id().with(("ouverte", &p.id)), on);
            if !glassy {
                ui.painter().rect_filled(rect, th.rad(), mix(th.hover.0.gamma_multiply(h), th.selected.0, t));
            } else if !on && (r.hovered() || r.has_focus()) {
                over = Some(i as f32 * STEP);
            }
            let img = Rect::from_min_size(rect.min + vec2(6.0, 6.0), Vec2::splat(40.0));
            cover(ui, &mut app.images, &th, p.cover.small.as_deref(), img, false, icon::PLAYLIST);
            let playing = app.now.context.as_deref() == Some(p.uri.as_str());
            let tx = Rect::from_min_max(pos2(img.right() + 10.0, rect.top() + 7.0), pos2(rect.right() - if playing { 26.0 } else { 6.0 }, rect.bottom() - 7.0));
            line(ui, Rect::from_min_size(tx.min, vec2(tx.width(), 20.0)), &p.name, FontId::new(13.5, semi()), if playing { mix(th.primary.0, th.text.0, 0.35) } else { th.text.0 });
            let sub = if p.owner.id == app.me.id { count(p.total, "titre") } else { format!("{} · {}", p.owner.name, count(p.total, "titre")) };
            line(ui, Rect::from_min_size(tx.min + vec2(0.0, 19.0), vec2(tx.width(), 18.0)), &sub, FontId::proportional(12.0), th.text_dim.0);
            if playing {
                super::tracks::equalizer(ui, pos2(rect.right() - 16.0, rect.center().y), &th, app.now.playing);
            }
            label_for(&r, &p.name);
            let mine = p.owner.id == app.me.id || p.collaborative;
            if mine {
                let (over, dropped) = super::tracks::drop_on(&r, &format!("Ajouter à « {} »", p.name));
                let k = ui.ctx().animate_bool_responsive(r.id.with("depot"), over);
                ui.painter().rect(rect, th.rad(), th.primary.0.gamma_multiply(0.22 * k), Stroke::new(2.0, th.primary.0.gamma_multiply(k)), StrokeKind::Inside);
                app.acts.extend(dropped.map(|t| Action::AddTo { playlist: p.id.clone(), name: p.name.clone(), uris: vec![t.uri] }));
            } else if dragging {
                // Playlist de quelqu'un d'autre : on ne peut rien y ajouter.
                ui.painter().rect_filled(rect, 0, th.panel.0.gamma_multiply(0.65));
            }
            if let Some((k, n)) = fx::progress(&ctx, fx::key(("ajout", &p.id)), 0.9) {
                ui.painter().rect(rect, th.rad(), th.success.0.gamma_multiply(0.16 * (1.0 - k)), Stroke::new(1.5, th.success.0.gamma_multiply(1.0 - k)), StrokeKind::Inside);
                fx::plus(ui, pos2(rect.right() - 22.0, rect.center().y + 6.0), k, n, th.success.0);
            }
            let r = r.on_hover_cursor(CursorIcon::PointingHand);
            if r.clicked() {
                app.acts.push(Action::Go(v));
            }
            if r.double_clicked() {
                app.acts.push(Action::PlayContext { uri: p.uri.clone(), start: None });
            }
            r.context_menu(|ui| {
                ui.set_min_width(190.0);
                if ui.button(format!("{}  Lire", icon::PLAY)).clicked() {
                    app.acts.push(Action::PlayContext { uri: p.uri.clone(), start: None });
                }
                let id_at = |k: Option<usize>| k.and_then(|k| order.get(k)).map(|&i| app.playlists[i].id.clone());
                if i > 0 && ui.button(format!("{}  Monter", icon::ARROW_UP)).clicked() {
                    app.acts.push(Action::MovePlaylist { id: p.id.clone(), after: None, before: id_at(i.checked_sub(1)) });
                }
                if i + 1 < order.len() && ui.button(format!("{}  Descendre", icon::ARROW_DOWN)).clicked() {
                    app.acts.push(Action::MovePlaylist { id: p.id.clone(), after: id_at(Some(i + 1)), before: None });
                }
                if !app.cfg.playlist_order.is_empty() && ui.button(format!("{}  Reprendre l'ordre de Spotify", icon::ARROW_COUNTER_CLOCKWISE)).clicked() {
                    app.acts.push(Action::ResetOrder);
                }
                if let Some(u) = web_url(&p.uri) {
                    if ui.button(format!("{}  Ouvrir dans Spotify", icon::ARROW_SQUARE_OUT)).clicked() {
                        app.acts.push(Action::Open(u.clone()));
                    }
                    if ui.button(format!("{}  Copier le lien", icon::LINK)).clicked() {
                        app.acts.push(Action::Copy(u));
                    }
                }
            });
        }
        if glassy {
            // Les mêmes gouttes que dans la barre d'icônes, à la taille d'une ligne.
            let id = egui::Id::unique("goutte-playlists");
            let open = order.iter().position(|&i| app.view == View::Playlist(app.playlists[i].id.clone())).map(|k| k as f32 * STEP);
            for (shape, name, to, full) in [(drops[0], "survol", over, 0.5), (drops[1], "ouverte", open, 1.0)] {
                let id = id.with(name);
                let gone = ctx.data(|d| d.get_temp::<f32>(id.with("efface"))).unwrap_or(0.0) <= 0.0;
                let k = ctx.animate_bool_with_time(id.with("visible"), to.is_some(), 0.16 * th.animation);
                ctx.data_mut(|d| d.insert_temp(id.with("efface"), k));
                if let Some(d) = glass::flow(&ctx, id, to, 52.0, gone).filter(|_| k > 0.0) {
                    let slim = 7.0 * d.stretch(52.0).clamp(-0.3, 1.0);
                    let r = Rect::from_x_y_ranges(left + slim.max(0.0)..=left + width - slim.max(0.0), top + d.top..=top + d.bottom);
                    ui.painter().set(shape, glass::drop_shape(ui, &th, r, th.radius, d.lift(), full * k));
                }
            }
        }
    });
}
/// Playlist tenue à la souris, pour la changer de place.
pub struct MovedList(pub String);
fn row_id(playlist: &str) -> egui::Id {
    fx::key(("place", playlist))
}
pub fn list_ghost(ctx: &egui::Context, app_images: &mut crate::images::Images, th: &Theme, lists: &[Playlist]) {
    let (Some(m), Some(at)) = (egui::DragAndDrop::payload::<MovedList>(ctx), ctx.pointer_interact_pos()) else { return };
    if let Some(p) = lists.iter().find(|p| p.id == m.0) {
        super::tracks::plate(ctx, app_images, th, at - vec2(26.0, 26.0), p.cover.small.as_deref(), &p.name, &count(p.total, "titre"), true, 1.0);
    }
}
pub fn count(n: u32, what: &str) -> String {
    format!("{n} {what}{}", if n > 1 { "s" } else { "" })
}

pub fn grid<T>(ui: &mut Ui, cx: &mut Cx, items: &[T], tile_of: impl Fn(&T) -> (Tile, View, Option<String>)) {
    let w = ui.available_width() - 8.0;
    let n = ((w + 12.0) / 172.0).floor().max(1.0);
    let size = ((w + 12.0) / n - 12.0).min(200.0);
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing = Vec2::splat(12.0);
        ui.horizontal_wrapped(|ui| {
            for it in items {
                let (t, v, uri) = tile_of(it);
                let (open, play) = tile(ui, cx, t, size, uri.is_some());
                if open {
                    cx.act(Action::Go(v));
                }
                if let (true, Some(uri)) = (play, uri) {
                    cx.act(Action::PlayContext { uri, start: None });
                }
            }
        });
    });
}
fn album_tile(a: &Album) -> (Tile<'_>, View, Option<String>) {
    (Tile { title: &a.name, sub: a.artists.first().map_or("", |x| &x.name), cover: a.cover.large.as_deref(), round: false, ic: icon::VINYL_RECORD }, View::Album(a.id.clone()), Some(a.uri.clone()))
}
pub fn artist_tile(a: &Artist) -> (Tile<'_>, View, Option<String>) {
    (Tile { title: &a.name, sub: "Artiste", cover: a.cover.large.as_deref(), round: true, ic: icon::USER }, View::Artist(a.id.clone()), Some(a.uri.clone()))
}
fn playlist_tile(p: &Playlist) -> (Tile<'_>, View, Option<String>) {
    (Tile { title: &p.name, sub: &p.owner.name, cover: p.cover.large.as_deref(), round: false, ic: icon::PLAYLIST }, View::Playlist(p.id.clone()), Some(p.uri.clone()))
}
pub fn scroll(ui: &mut Ui, id: &str, f: impl FnOnce(&mut Ui)) {
    egui::ScrollArea::vertical().id_salt(id).auto_shrink(false).show(ui, |ui| {
        f(ui);
        ui.add_space(20.0);
    });
}
pub fn credit(ui: &mut Ui, th: &Theme) {
    ui.add_space(14.0);
    ui.label(egui::RichText::new("Musique, pochettes et informations fournies par Spotify.").size(12.0).color(th.text_dim.0));
}

pub fn home(app: &mut App, ui: &mut Ui) {
    scroll(ui, "accueil", |ui| {
        let mut c = cx!(app);
        let hello = if c.me.name.is_empty() || c.me.id == "demo" { "Bon retour".to_owned() } else { format!("Bon retour, {}", c.me.name) };
        ui.label(egui::RichText::new(hello).font(FontId::new(26.0, semi())));
        setup::update_notice(ui, &mut c, &app.update);
        setup::player_notice(ui, &mut c, &app.solo_state, app.cfg.player.map(|p| (p, &app.app_state)), &app.cfg.output, app.solo_build.as_ref().map(|b| b.left(crate::soloist::now())));
        for (part, on) in &app.cfg.layout.home {
            match part {
                _ if !on => {}
                Part::Resume if !app.home.recent.is_empty() => {
                    section(ui, "Reprendre l'écoute");
                    quick(ui, &mut c, &app.home.recent);
                }
                Part::Playlists if !app.playlists.is_empty() => {
                    section(ui, "Tes playlists");
                    let n = (((ui.available_width() + 4.0) / 172.0).floor().max(1.0) as usize).min(app.playlists.len());
                    grid(ui, &mut c, &app.playlists[..n], playlist_tile);
                }
                Part::Tracks if !app.home.top.is_empty() => {
                    section(ui, "Tes titres du mois");
                    plain(ui, &mut c, &app.home.top, 8);
                }
                Part::Artists if !app.home.artists.is_empty() => {
                    section(ui, "Tes artistes du mois");
                    let n = (((ui.available_width() + 4.0) / 172.0).floor().max(1.0) as usize * 2).min(app.home.artists.len());
                    grid(ui, &mut c, &app.home.artists[..n], artist_tile);
                }
                _ => {}
            }
        }
        if app.home.recent.is_empty() && app.home.top.is_empty() {
            ui.add_space(16.0);
            skeleton(ui, c.th, 6);
        }
        credit(ui, c.th);
    });
}
/// Tuiles basses en colonnes, pour relancer un titre récent d'un clic.
fn quick(ui: &mut Ui, cx: &mut Cx, tracks: &[Track]) {
    let cols = ((ui.available_width() / 270.0).floor() as usize).clamp(1, 4);
    let w = (ui.available_width() - 8.0 - 10.0 * (cols - 1) as f32) / cols as f32;
    for (r, chunk) in tracks[..tracks.len().min(cols * 2)].chunks(cols).enumerate() {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            for (k, t) in chunk.iter().enumerate() {
                let (rect, resp) = ui.allocate_exact_size(vec2(w, 60.0), Sense::click_and_drag());
                super::tracks::draggable(&resp, t);
                let h = hover_t(ui, &resp);
                ui.painter().rect(rect, cx.th.rad(), mix(cx.th.card.0, cx.th.hover.0, h), Stroke::new(1.0, cx.th.line.0.gamma_multiply(0.4 + 0.6 * h)), StrokeKind::Inside);
                glass::rim(ui.painter(), cx.th, rect, cx.th.radius, 0.55 + 0.45 * h);
                let img = Rect::from_min_size(rect.min + Vec2::splat(8.0), Vec2::splat(44.0));
                cover(ui, cx.images, cx.th, t.cover.small.as_deref(), img, false, icon::MUSIC_NOTE);
                let tx = Rect::from_min_max(pos2(img.right() + 10.0, rect.top() + 11.0), pos2(rect.right() - 12.0 - 22.0 * h, rect.bottom() - 11.0));
                line(ui, Rect::from_min_size(tx.min, vec2(tx.width(), 20.0)), &t.name, FontId::new(14.0, semi()), cx.th.text.0);
                line(ui, Rect::from_min_size(tx.min + vec2(0.0, 19.0), vec2(tx.width(), 18.0)), &t.artist_line(), FontId::proportional(12.5), cx.th.text_dim.0);
                ui.painter().text(pos2(rect.right() - 18.0, rect.center().y), Align2::CENTER_CENTER, icon::PLAY, FontId::new(16.0, fill()), cx.th.primary.0.gamma_multiply(h));
                label_for(&resp, &format!("Lire {}", t.name));
                resp.context_menu(|ui| super::tracks::menu(ui, cx, t, None, None));
                if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                    let from = r * cols + k;
                    cx.act(Action::PlayTracks(tracks[from..].iter().filter(|t| t.playable).cloned().collect()));
                }
            }
        });
    }
}

pub fn search(app: &mut App, ui: &mut Ui) {
    let mut c = cx!(app);
    if let Some(e) = &app.search.error {
        return empty(ui, c.th, icon::WARNING_CIRCLE, "La recherche n'a pas abouti", e);
    }
    let Some(r) = &app.search.result else {
        if app.search.loading {
            return skeleton(ui, c.th, 8);
        }
        return suggestions(ui, &mut c, &app.suggest);
    };
    if r.tracks.is_empty() && r.albums.is_empty() && r.artists.is_empty() && r.playlists.is_empty() {
        return empty(ui, c.th, icon::MAGNIFYING_GLASS, "Aucun résultat", "Essaie avec moins de mots, ou une autre orthographe.");
    }
    scroll(ui, "recherche", |ui| {
        if !r.tracks.is_empty() {
            section(ui, "Titres");
            plain(ui, &mut c, &r.tracks, 20);
        }
        if !r.artists.is_empty() {
            section(ui, "Artistes");
            grid(ui, &mut c, &r.artists, artist_tile);
        }
        if !r.albums.is_empty() {
            section(ui, "Albums");
            grid(ui, &mut c, &r.albums, album_tile);
        }
        if !r.playlists.is_empty() {
            section(ui, "Playlists");
            grid(ui, &mut c, &r.playlists, playlist_tile);
        }
        credit(ui, c.th);
    });
}

fn suggestions(ui: &mut Ui, cx: &mut Cx, st: &crate::app::SuggestState) {
    let th = cx.th;
    let tracks = &st.list.tracks;
    scroll(ui, "suggestions", |ui| {
        ui.label(egui::RichText::new("Pour toi").font(FontId::new(26.0, semi())));
        let from = match &st.list.from[..] {
            [] => "D'après tes dernières écoutes".to_owned(),
            l => format!("D'après tes dernières écoutes : {}", l.join(", ")),
        };
        ui.add(egui::Label::new(egui::RichText::new(from).color(th.text_dim.0)).truncate());
        let when = st.made.map(|t| {
            let done = t.elapsed().as_secs() / 60;
            let ago = if done == 0 { "à l'instant".to_owned() } else { format!("il y a {done} min") };
            let left = (crate::app::SUGGEST_EVERY.as_secs() / 60).saturating_sub(done).max(1);
            format!("Mise à jour {ago}, la prochaine dans {left} min")
        });
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            if !tracks.is_empty() {
                if button(ui, th, icon::PLAY, "Tout lire", Kind::Main).clicked() {
                    cx.act(Action::PlayTracks(tracks.clone()));
                }
                if button(ui, th, icon::PLUS, "Garder en playlist", Kind::Quiet).clicked() {
                    cx.act(Action::NewPlaylist(tracks.iter().map(|t| t.uri.clone()).collect()));
                }
            }
            if st.loading {
                ui.add(egui::Spinner::new().color(th.primary.0));
                dim(ui, th, "Recherche de titres pour toi…");
            } else {
                if icon_btn(ui, th, icon::ARROW_CLOCKWISE, 34.0, false, "Proposer d'autres titres maintenant").clicked() {
                    cx.act(Action::Suggest);
                }
                if let (None, Some(w)) = (&st.error, &when) {
                    dim(ui, th, w);
                }
            }
        });
        if let Some(e) = &st.error {
            ui.add_space(4.0);
            super::video::notice(ui, th, th.warning.0, icon::WARNING_CIRCLE, &format!("Les suggestions n'ont pas pu être mises à jour. {e}"), |_| {});
        }
        ui.add_space(8.0);
        if !tracks.is_empty() {
            ui.scope(|ui| {
                let k = fx::progress(ui.ctx(), fx::key("suggestions"), 0.5).map_or(1.0, |(k, _)| fx::out(k));
                ui.multiply_opacity(k);
                ui.add_space(14.0 * (1.0 - k));
                plain(ui, cx, tracks, crate::suggest::COUNT);
            });
            credit(ui, th);
        } else if st.made.is_some() {
            empty(ui, th, icon::MUSIC_NOTES, "Pas encore assez d'écoutes", "Écoute quelques titres : la liste se remplira à la prochaine mise à jour.");
        } else if st.error.is_none() {
            skeleton(ui, th, 8);
        }
    });
}

pub fn albums(app: &mut App, ui: &mut Ui) {
    let mut c = cx!(app);
    if app.albums.is_empty() {
        return empty(ui, c.th, icon::VINYL_RECORD, "Tes albums enregistrés", "Les albums que tu enregistres dans Spotify apparaissent ici.");
    }
    scroll(ui, "albums", |ui| {
        ui.label(egui::RichText::new("Albums enregistrés").font(FontId::new(26.0, semi())));
        ui.add_space(8.0);
        grid(ui, &mut c, &app.albums, album_tile);
    });
}

pub fn queue(app: &mut App, ui: &mut Ui) {
    let mut c = cx!(app);
    if app.now.queue.is_empty() {
        return empty(ui, c.th, icon::QUEUE, "La file est vide", "Clic droit sur un titre, puis « Ajouter à la file ».");
    }
    scroll(ui, "file", |ui| {
        ui.label(egui::RichText::new("File d'attente").font(FontId::new(26.0, semi())));
        if let Some(t) = &app.now.track {
            section(ui, "En cours");
            plain(ui, &mut c, std::slice::from_ref(t), 1);
        }
        section(ui, "À suivre");
        plain(ui, &mut c, &app.now.queue, 50);
    });
}

pub fn collection(app: &mut App, ui: &mut Ui, v: View) {
    app.with_page(&v, |c, p| draw(ui, c, p, &v));
}
fn draw(ui: &mut Ui, cx: &mut Cx, p: &mut Page, v: &View) {
    let th = cx.th;
    if let Head::Artist(a, albums) = &p.head {
        return scroll(ui, "artiste", |ui| {
            banner(ui, cx, &a.name, "Artiste", "", a.cover.large.as_deref(), true, Some(&a.uri), &[], icon::USER);
            if !p.tracks.is_empty() {
                section(ui, "Titres");
                plain(ui, cx, &p.tracks, 10);
            }
            if !albums.is_empty() {
                section(ui, "Albums et singles");
                grid(ui, cx, albums, album_tile);
            }
            credit(ui, th);
        });
    }
    let total: u64 = p.tracks.iter().map(|t| t.duration_ms).sum();
    let len = if p.loading { format!("{} chargés…", count(p.tracks.len() as u32, "titre")) } else { format!("{} · {}", count(p.tracks.len() as u32, "titre"), long_duration(total)) };
    let (mut from, mut editable) = (From::Loose, None);
    match &p.head {
        Head::Playlist(pl) => {
            let by = format!("{} · {len}", pl.owner.name);
            banner(ui, cx, &pl.name, "Playlist", if pl.description.is_empty() { &by } else { &pl.description }, pl.cover.large.as_deref(), false, Some(&pl.uri), &p.tracks, icon::PLAYLIST);
            if !pl.description.is_empty() {
                dim(ui, th, &by);
            }
            from = From::Context(&pl.uri);
            editable = (pl.owner.id == cx.me.id || pl.collaborative).then_some(pl.id.as_str());
        }
        Head::Album(a) => {
            let by = format!("{} · {} · {len}", a.artists.iter().map(|x| x.name.as_str()).collect::<Vec<_>>().join(", "), a.year);
            banner(ui, cx, &a.name, &a.kind, &by, a.cover.large.as_deref(), false, Some(&a.uri), &p.tracks, icon::VINYL_RECORD);
            from = From::Context(&a.uri);
        }
        _ if *v == View::Liked => banner(ui, cx, "Titres likés", "Bibliothèque", &len, None, false, None, &p.tracks, icon::HEART),
        _ => {}
    }
    if let Some(e) = &p.error {
        empty(ui, th, icon::WARNING_CIRCLE, "Impossible d'afficher cette page", e);
        ui.vertical_centered(|ui| if button(ui, th, icon::ARROW_CLOCKWISE, "Réessayer", Kind::Quiet).clicked() { cx.act(Action::Reload) });
        return;
    }
    if p.tracks.is_empty() {
        return if p.loading { skeleton(ui, th, 9) } else { empty(ui, th, icon::MUSIC_NOTES, "Rien ici pour le moment", "Ajoute des titres avec un clic droit, depuis la recherche par exemple.") };
    }
    let album = matches!(p.head, Head::Album(_));
    if !album {
        ui.horizontal(|ui| {
            let f = field(ui, th, &mut p.list.filter, "Filtrer les titres  (Ctrl+F)", icon::FUNNEL_SIMPLE, 260.0, false);
            if wished(ui.ctx(), "filtre-titres") {
                f.request_focus();
            }
            if !p.list.filter.is_empty() && icon_btn(ui, th, icon::X, 28.0, false, "Effacer le filtre").clicked() {
                p.list.filter.clear();
            }
        });
    }
    let mut none = ListState::default();
    let st = if album { &mut none } else { &mut p.list };
    list(ui, cx, &format!("{v:?}"), &p.tracks, st, Opts { from, show_album: !album, show_date: !album, editable, sortable: !album, movable: !p.loading });
}

#[allow(clippy::too_many_arguments)]
fn banner(ui: &mut Ui, cx: &mut Cx, title: &str, kind: &str, sub: &str, img: Option<&str>, round: bool, uri: Option<&str>, tracks: &[Track], ic: &str) {
    let th = cx.th;
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width() - 8.0, 136.0), Sense::hover());
    let art = Rect::from_min_size(rect.min, Vec2::splat(132.0));
    if *kind == *"Bibliothèque" {
        ui.painter().rect_filled(art, 8, th.primary.0);
        ui.painter().text(art.center(), Align2::CENTER_CENTER, ic, FontId::new(56.0, fill()), Theme::on(th.primary.0));
    } else {
        cover(ui, cx.images, th, img, art, round, ic);
    }
    let x = art.right() + 20.0;
    let at = |y: f32, h: f32| Rect::from_min_max(pos2(x, rect.top() + y), pos2(rect.right(), rect.top() + y + h));
    line(ui, at(2.0, 18.0), kind, FontId::proportional(13.0), th.text_dim.0);
    // Un titre long est écrit plus petit avant d'être coupé.
    let size = [34.0, 28.0, 23.0].into_iter().find(|s| ui.painter().layout_no_wrap(title.into(), FontId::new(*s, semi()), th.text.0).size().x < rect.right() - x).unwrap_or(21.0);
    line(ui, at(20.0, 42.0), title, FontId::new(size, semi()), th.text.0);
    line(ui, at(62.0, 20.0), sub, FontId::proportional(13.5), th.text_dim.0);
    let mut row = ui.new_child(egui::UiBuilder::new().id_salt("actions").max_rect(at(90.0, 42.0)).layout(egui::Layout::left_to_right(egui::Align::Center)));
    let here = uri.is_some() && cx.now.context.as_deref() == uri;
    if play_circle(&mut row, th, here && cx.now.playing, 42.0).clicked() {
        match uri {
            _ if here => cx.act(Action::Toggle),
            Some(u) => cx.act(Action::PlayContext { uri: u.into(), start: None }),
            None => cx.act(Action::PlayTracks(tracks.iter().filter(|t| t.playable).take(100).cloned().collect())),
        }
    }
    if icon_btn(&mut row, th, icon::SHUFFLE, 36.0, cx.now.shuffle, "Lecture aléatoire (Ctrl+S)").clicked() {
        cx.act(Action::Shuffle);
    }
    if icon_btn(&mut row, th, icon::ARROW_CLOCKWISE, 36.0, false, "Actualiser (F5)").clicked() {
        cx.act(Action::Reload);
    }
    if let Some(u) = uri.and_then(web_url) {
        if icon_btn(&mut row, th, icon::ARROW_SQUARE_OUT, 36.0, false, "Ouvrir dans Spotify").clicked() {
            cx.act(Action::Open(u));
        }
    }
    ui.add_space(6.0);
}
