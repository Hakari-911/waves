//! Page « Succès », médailles, et annonce d'un succès.
use super::*;
use crate::app::App;
use crate::feats::{ALL, Feat, Ladder, RANKS, STAGES, Tier, Won, rank};
use std::time::Instant;

/// Temps d'une annonce.
pub const SHOW: f32 = 5.0;

fn hex(c: u32) -> Color32 {
    let [_, r, g, b] = c.to_be_bytes();
    Color32::from_rgb(r, g, b)
}
pub fn rank_color(r: usize) -> Color32 {
    hex([0xc98a58, 0xb4c0ce, 0xf0bd48, 0x72d3c9, 0x86acff, 0xc583ff][r.min(5)])
}
fn tier_color(t: Tier) -> Color32 {
    rank_color(match t { Tier::Bronze => 0, Tier::Silver => 1, Tier::Gold => 2 })
}
fn feat_icon(id: &str) -> &'static str {
    match id {
        "vague" => icon::WAVES,
        "coeur" => icon::HEART,
        "range" => icon::PLUS_CIRCLE,
        "grand" => icon::CORNERS_OUT,
        "mini" => icon::PILL,
        "reprise" => icon::CLOCK_CLOCKWISE,
        "journal" => icon::BOOK_OPEN,
        "lien" => icon::LINK,
        "mesure" => icon::PAINT_BRUSH,
        "ordre" => icon::BROOM,
        "creer" => icon::PLAYLIST,
        "jeu" => icon::GAME_CONTROLLER,
        "karaoke" => icon::MICROPHONE_STAGE,
        "discord" => icon::DISCORD_LOGO,
        "jour" => icon::ROCKET_LAUNCH,
        "cameleon" => icon::SWATCHES,
        "curieux" => icon::GEAR_SIX,
        "artiste" => icon::PALETTE,
        "detective" => icon::DETECTIVE,
        "veille" => icon::MOON,
        "nuit" => icon::MOON_STARS,
        "indecis" => icon::SHUFFLE,
        "minuit" => icon::CLOCK,
        "noel" => icon::TREE_EVERGREEN,
        "silence" => icon::SPEAKER_X,
        _ => icon::TROPHY,
    }
}
fn ladder_icon(l: Ladder) -> &'static str {
    if l == Ladder::Time { icon::HOURGLASS } else { icon::MUSIC_NOTES }
}
/// Titre, détail, icône et couleur d'une annonce.
pub fn words(w: &Won) -> (String, String, &'static str, Color32) {
    match w {
        Won::Feat(f) => (f.name.into(), format!("Succès · {}", f.how), feat_icon(f.id), tier_color(f.tier)),
        Won::Rank(l, step) => {
            let (name, r) = rank(*step).unwrap_or_default();
            (name, format!("{} · nouvelle étape", l.name()), ladder_icon(*l), rank_color(r))
        }
    }
}
/// Une médaille ronde. `k` : 0 à 1, son arrivée.
pub fn medal(ui: &Ui, c: egui::Pos2, r: f32, color: Color32, ic: &str, k: f32) {
    let p = ui.painter();
    let grow = 1.0 + 0.14 * fx::bump(k);
    let r = r * (0.55 + 0.45 * fx::out(k * 1.6)) * grow;
    p.circle_filled(c, r, mix(color, Color32::BLACK, 0.62));
    p.circle_stroke(c, r - r * 0.07, Stroke::new(r * 0.13, color));
    p.circle_stroke(c, r * 0.74, Stroke::new(r * 0.04, color.gamma_multiply(0.5)));
    p.text(c, Align2::CENTER_CENTER, ic, FontId::new((r * 0.92 * 2.0).round() / 2.0, fill()), mix(color, Color32::WHITE, 0.45));
    // Des éclats s'écartent à l'arrivée.
    if k > 0.0 && k < 1.0 {
        for i in 0..12 {
            let a = i as f32 * std::f32::consts::TAU / 12.0 + 0.2;
            let far = r * (1.1 + 0.9 * fx::out(k));
            p.circle_filled(c + vec2(a.cos(), a.sin()) * far, r * 0.09 * (1.0 - k), if i % 2 == 0 { color } else { mix(color, Color32::WHITE, 0.5) });
        }
    }
}

/// Annonce en haut de la grande fenêtre.
pub fn banner(app: &App, ctx: &egui::Context) {
    let Some((w, since)) = &app.fete else { return };
    let th = &app.th;
    let t = since.elapsed().as_secs_f32();
    let quick = if th.animation > 0.0 { 1.0 } else { 100.0 };
    let a = (fx::out(t * 2.4 * quick) * ((SHOW - t) * 2.8 * quick).clamp(0.0, 1.0)).clamp(0.0, 1.0);
    let (name, sub, ic, color) = words(w);
    let layer = egui::LayerId::new(egui::Order::Tooltip, egui::Id::unique("succes"));
    let mut ui = Ui::new(ctx.clone(), egui::Id::unique("annonce-succes"), egui::UiBuilder::new().layer_id(layer).max_rect(ctx.content_rect()));
    ui.set_opacity(a);
    let g = ui.painter().layout_no_wrap(name, FontId::new(17.0, semi()), th.text.0);
    let h = ui.painter().layout_no_wrap(sub, FontId::proportional(13.0), th.text_dim.0);
    let size = vec2(g.size().x.max(h.size().x) + 104.0, 68.0);
    let area = ctx.content_rect();
    let r = Rect::from_min_size(pos2(area.center().x - size.x / 2.0, area.top() + 52.0 - 40.0 * (1.0 - a)), size);
    ui.painter().add(egui::Shadow { offset: [0, 8], blur: 28, spread: 0, color: Color32::from_black_alpha(110) }.as_shape(r, CornerRadius::same(34)));
    ui.painter().rect(r, CornerRadius::same(34), th.card.0, Stroke::new(1.5, color.gamma_multiply(0.8)), StrokeKind::Inside);
    medal(&ui, pos2(r.left() + 36.0, r.center().y), 23.0, color, ic, if th.animation > 0.0 { (t / 0.9).min(1.0) } else { 1.0 });
    ui.painter().galley(pos2(r.left() + 72.0, r.top() + 13.0), g, th.text.0);
    ui.painter().galley(pos2(r.left() + 72.0, r.top() + 37.0), h, th.text_dim.0);
    ctx.request_repaint();
}

/// Fait passer les annonces une par une, là où l'utilisateur peut les voir.
pub fn advance(app: &mut App) {
    // Quand plusieurs attendent, chacun reste un peu moins longtemps.
    let long = if app.feats.queue.is_empty() { SHOW } else { 3.4 };
    if app.fete.as_ref().is_some_and(|(_, t)| t.elapsed().as_secs_f32() > long) {
        app.fete = None;
    }
    if !app.cfg.feats {
        app.feats.queue.clear();
        return;
    }
    if app.fete.is_none() && !app.feats.queue.is_empty() && app.can_cheer() {
        app.fete = app.feats.queue.pop_front().map(|w| (w, Instant::now()));
    }
}

pub fn page(app: &mut App, ui: &mut Ui, th: &Theme) {
    let wide = ui.available_width() > 560.0;
    let gap = 10.0;
    let half = if wide { (ui.available_width() - gap) / 2.0 } else { ui.available_width() };
    let cards = |ui: &mut Ui, n: usize, high: f32, draw: &mut dyn FnMut(&mut Ui, usize, Rect)| {
        let cols = if wide { 2 } else { 1 };
        let rows = n.div_ceil(cols);
        let (all, _) = ui.allocate_exact_size(vec2(ui.available_width(), rows as f32 * (high + gap) - gap), Sense::hover());
        for i in 0..n {
            let at = all.min + vec2((i % cols) as f32 * (half + gap), (i / cols) as f32 * (high + gap));
            draw(ui, i, Rect::from_min_size(at, vec2(half, high)));
        }
    };

    cards(ui, 2, 138.0, &mut |ui, i, r| ladder(app, ui, th, [Ladder::Time, Ladder::Tracks][i], r));

    section(ui, &format!("Succès · {} sur {}", app.feats.count(), ALL.len()));
    // Obtenus d'abord, puis les autres, les secrets à la fin.
    let mut list: Vec<&Feat> = ALL.iter().collect();
    list.sort_by_key(|f| (app.feats.date(f.id).is_none(), f.secret));
    cards(ui, list.len(), 66.0, &mut |ui, i, r| {
        let (f, date) = (list[i], app.feats.date(list[i].id));
        let hidden = f.secret && date.is_none();
        let color = if date.is_some() { tier_color(f.tier) } else { th.selected.0 };
        ui.painter().rect(r, th.rad(), th.card.0.gamma_multiply(if date.is_some() { 1.0 } else { 0.55 }), Stroke::new(1.0, if date.is_some() { color.gamma_multiply(0.45) } else { th.line.0.gamma_multiply(0.6) }), StrokeKind::Inside);
        let c = pos2(r.left() + 34.0, r.center().y);
        if date.is_some() {
            medal(ui, c, 20.0, color, feat_icon(f.id), 1.0);
        } else {
            ui.painter().circle_filled(c, 20.0, th.selected.0.gamma_multiply(0.5));
            ui.painter().text(c, Align2::CENTER_CENTER, if hidden { icon::QUESTION } else { feat_icon(f.id) }, FontId::proportional(19.0), th.text_dim.0);
        }
        let (name, how) = if hidden { ("Succès secret", "À découvrir par toi-même") } else { (f.name, f.how) };
        let x = c.x + 32.0;
        let end = r.right() - 12.0;
        let mut name_end = end;
        if let Some(d) = date {
            name_end = ui.painter().text(pos2(end, r.top() + 21.0), Align2::RIGHT_CENTER, d, FontId::proportional(11.5), th.text_dim.0).left() - 8.0;
        }
        line(ui, Rect::from_min_max(pos2(x, r.top() + 11.0), pos2(name_end, r.top() + 32.0)), name, FontId::new(14.5, semi()), if date.is_some() { th.text.0 } else { th.text_dim.0 });
        line(ui, Rect::from_min_max(pos2(x, r.top() + 33.0), pos2(end, r.top() + 54.0)), how, FontId::proportional(12.5), th.text_dim.0);
    });

    section(ui, "Réglages");
    if toggle(ui, th, &mut app.cfg.feats, "Annoncer les nouveaux succès") {
        app.acts.push(Action::SaveConfig);
    }
    if toggle(ui, th, &mut app.cfg.feats_listen, "Compter mon temps et mes titres écoutés") {
        app.acts.push(Action::SaveConfig);
    }
    dim(ui, th, "Rien ne compte en pause, avec le son coupé, en boucle, ou quand tu n'es plus devant le PC. Tout reste sur ce PC, sans le nom des titres. Spotify interdit aux apps de mesurer l'écoute : garde ces chiffres pour toi.");
    ui.add_space(4.0);
    let key = ui.scope_id().with("effacer");
    let sure = ui.data(|d| d.get_temp::<Instant>(key)).is_some_and(|t| t.elapsed().as_secs() < 5);
    if button(ui, th, icon::TRASH, if sure { "Cliquer encore pour tout effacer" } else { "Effacer mes succès" }, if sure { Kind::Danger } else { Kind::Quiet }).clicked() {
        if sure {
            app.acts.push(Action::FeatsReset);
            ui.data_mut(|d| d.remove::<Instant>(key));
        } else {
            ui.data_mut(|d| d.insert_temp(key, Instant::now()));
        }
    }
}
fn ladder(app: &App, ui: &mut Ui, th: &Theme, l: Ladder, r: Rect) {
    let v = app.feats.value(l);
    let step = l.step(v);
    let now = rank(step);
    let color = now.as_ref().map_or(th.text_dim.0, |n| rank_color(n.1));
    ui.painter().rect(r, th.rad(), th.card.0, Stroke::new(1.0, color.gamma_multiply(0.5)), StrokeKind::Inside);
    medal(ui, pos2(r.left() + 46.0, r.top() + 46.0), 28.0, color, ladder_icon(l), 1.0);
    let x = r.left() + 90.0;
    line(ui, Rect::from_min_max(pos2(x, r.top() + 14.0), pos2(r.right() - 12.0, r.top() + 32.0)), l.name(), FontId::proportional(13.0), th.text_dim.0);
    line(ui, Rect::from_min_max(pos2(x, r.top() + 31.0), pos2(r.right() - 12.0, r.top() + 56.0)), now.as_ref().map_or("Pas encore de rang", |n| &n.0), FontId::new(20.0, semi()), if th.dark { color } else { mix(color, th.text.0, 0.5) });
    let left = match l.next(v) {
        Some((to, _)) => format!("{} sur {}", l.show(v), l.show(to)),
        None => format!("{}, tout est gagné", l.show(v)),
    };
    line(ui, Rect::from_min_max(pos2(x, r.top() + 56.0), pos2(r.right() - 12.0, r.top() + 76.0)), &left, FontId::proportional(13.0), th.text.0);

    // Vers la prochaine étape.
    let bar = Rect::from_min_size(pos2(r.left() + 16.0, r.top() + 90.0), vec2(r.width() - 32.0, 8.0));
    let k = l.next(v).map_or(1.0, |n| n.1);
    let k = ui.ctx().animate_value_with_time(ui.scope_id().with(("rang", l.name())), k, 0.6 * th.animation);
    let ahead = rank_color(rank(step + 1).map_or(5, |n| n.1));
    ui.painter().rect_filled(bar, 4, th.selected.0);
    ui.painter().rect_filled(Rect::from_min_size(bar.min, vec2((bar.width() * k).max(8.0), bar.height())), 4, ahead);
    // Les six rangs, trois étapes chacun.
    let w = bar.width() / RANKS.len() as f32;
    for i in 0..RANKS.len() {
        for j in 0..STAGES {
            let done = i * STAGES + j < step;
            let c = pos2(bar.left() + w * i as f32 + w / 2.0 + (j as f32 - 1.0) * 11.0, r.bottom() - 19.0);
            if done { ui.painter().circle_filled(c, 3.8, rank_color(i)) } else { ui.painter().circle_stroke(c, 3.2, Stroke::new(1.2, rank_color(i).gamma_multiply(0.55))) };
        }
        let at = Rect::from_center_size(pos2(bar.left() + w * (i as f32 + 0.5), r.bottom() - 19.0), vec2(w, 18.0));
        let goal = (i * STAGES..(i + 1) * STAGES).map(|n| l.goal_text(n)).collect::<Vec<_>>().join(", ");
        ui.interact(at, ui.scope_id().with((l.name(), i)), Sense::hover()).on_hover_text(format!("{} : {goal}", RANKS[i]));
    }
}
