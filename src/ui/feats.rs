//! Page « Succès », médailles, et annonce d'un succès.
use super::*;
use crate::app::App;
use crate::feats::{ALL, BOOSTS, Feat, Ladder, RANKS, STAGES, Tier, Won, boost, boost_text, next_boost, rank};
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
/// Une couleur par prestige, de plus en plus rare.
pub fn prestige_color(p: u32) -> Color32 {
    hex([0x9fb3c8, 0xff6fc4, 0xffa9c6, 0x8aa6ff, 0xb48cff, 0xffb45a, 0xffd75e][(p as usize).min(6)])
}
/// L'emblème : niveau ou prestige au milieu, avancement autour, une étoile par prestige.
pub fn emblem(ui: &Ui, c: egui::Pos2, r: f32, prestige: u32, k: f32, born: f32) {
    use std::f32::consts::{PI, TAU};
    let (p, color) = (ui.painter(), prestige_color(prestige));
    p.circle_filled(c, r, mix(color, Color32::BLACK, 0.74));
    p.circle_stroke(c, r * 0.93, Stroke::new(r * 0.10, mix(color, Color32::BLACK, 0.55)));
    let n = 64;
    let arc: Vec<_> = (0..=n).map(|i| c + Vec2::angled(-PI / 2.0 + TAU * k.clamp(0.0, 1.0) * i as f32 / n as f32) * r * 0.93).collect();
    if k > 0.0 {
        p.add(egui::Shape::line(arc, Stroke::new(r * 0.10, color)));
    }
    p.circle_stroke(c, r * 0.80, Stroke::new((r * 0.02).max(0.8), color.gamma_multiply(0.5)));
    // Les étoiles sont en couronne, sous l'anneau.
    for i in 0..prestige {
        let a = PI / 2.0 + (i as f32 - (prestige as f32 - 1.0) / 2.0) * 0.42;
        let grow = fx::out((born * 1.6 - i as f32 * 0.12).clamp(0.0, 1.0));
        p.text(c + Vec2::angled(a) * r * 0.60, Align2::CENTER_CENTER, icon::STAR, FontId::new((r * 0.24 * grow).max(1.0), fill()), mix(color, Color32::WHITE, 0.35));
    }
}
/// Couleurs de la flamme, du bord au cœur : une par palier de points, et l'or au bout d'un an.
fn flame_tones(days: u32) -> [Color32; 3] {
    match (days, boost(days)) {
        (0, _) => [0x5c6675, 0x7d8899, 0xa3adbc],
        (365.., _) => [0xe39a12, 0xffd75e, 0xfffdf0],
        (_, 100) => [0xf5a623, 0xffd257, 0xfff6c9],
        (_, 110) => [0xff6a1f, 0xffa53a, 0xffeaa6],
        (_, 125) => [0xee2f2f, 0xff7a3c, 0xffe07a],
        (_, 150) => [0xe6278f, 0xff7ac0, 0xffe3f2],
        (_, 175) => [0x2f74ff, 0x63c0ff, 0xeaf8ff],
        _ => [0x8a3ffc, 0xd07dff, 0xfbe9ff],
    }
    .map(hex)
}
/// Une flamme posée sur `base`, haute de `h`. Éteinte, elle ne bouge plus.
pub fn flame(p: &egui::Painter, base: egui::Pos2, h: f32, days: u32, time: f32) {
    let tones = flame_tones(days);
    let live = if days > 0 { 1.0 } else { 0.0 };
    const N: usize = 26;
    for (k, (size, wide)) in [(1.0, 0.33), (0.70, 0.25), (0.40, 0.155)].into_iter().enumerate() {
        let (h2, w) = (h * size, h * wide);
        let foot = base.y - h * 0.035 * k as f32;
        let mut m = egui::Mesh::default();
        for i in 0..=N {
            let v = i as f32 / N as f32;
            // Large vers le bas, pointue en haut ; elle ondule de plus en plus vers la pointe.
            let half = w * (std::f32::consts::PI * v.powf(0.52)).sin().max(0.0) * (1.12 - 0.42 * v) * (1.0 + 0.03 * live * (time * 6.0 + k as f32).sin());
            let sway = live * h * 0.11 * v.powf(1.7) * ((time * 2.7 - v * 3.4 + k as f32 * 0.6).sin() + 0.45 * (time * 5.3 - v * 5.0).sin());
            let (x, y) = (base.x + sway, foot - h2 * v * (1.0 + 0.04 * live * (time * 4.1 + k as f32 * 2.0).sin()));
            let next = tones[(k + 1).min(2)];
            let c = mix(mix(tones[k], next, 0.45), tones[k], (v * 1.6).min(1.0));
            // Un point de bord fondu de chaque côté : pas d'escalier.
            for (dx, c) in [(-half - 0.9, Color32::TRANSPARENT), (-half, c), (half, c), (half + 0.9, Color32::TRANSPARENT)] {
                m.colored_vertex(pos2(x + dx, y), c);
            }
        }
        for i in 0..N as u32 {
            for j in 0..3 {
                let a = i * 4 + j;
                m.add_triangle(a, a + 1, a + 4);
                m.add_triangle(a + 1, a + 5, a + 4);
            }
        }
        p.add(m);
    }
}
/// « Niveau 12 · Prestige 1 ».
pub fn level_name(f: &crate::feats::Feats) -> String {
    let (l, p) = (f.level().level, f.prestige());
    if p == 0 { format!("Niveau {l}") } else { format!("Niveau {l} · Prestige {p}") }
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
        Won::Level(n) => {
            let cap = |s: String| s[..1].to_uppercase() + &s[1..];
            let text = match super::backs::gift(super::backs::Gate::Level(*n)) {
                Some(g) => format!("{} débloqué", cap(g)),
                None => super::backs::next_level(*n).map_or("Continue d'écouter pour monter encore".into(), |(at, g)| format!("{} au niveau {at}", cap(g))),
            };
            (format!("Niveau {n}"), text, icon::ARROW_FAT_UP, hex(0x7cc4ff))
        }
        Won::Flame(n) => (format!("{n} jours d'affilée"), if BOOSTS.iter().any(|b| b.0 == *n) { format!("Tes points comptent maintenant {}", boost_text(boost(*n))) } else { "Ta flamme grandit. Reviens demain pour la garder".into() }, icon::FIRE, flame_tones(*n)[0]),
        Won::Ready(p) => (format!("Prestige {p} possible"), "Niveau 50 : rendez-vous dans Paramètres, Succès".into(), icon::CROWN, prestige_color(*p)),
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
        // Première étape d'un nouveau rang : son thème s'ouvre.
        if let Some((Won::Rank(l, step), _)) = &app.fete {
            let other = if *l == Ladder::Time { Ladder::Tracks } else { Ladder::Time };
            let new = rank(*step).map(|r| r.1).filter(|r| (*step - 1) % STAGES == 0 && rank(other.step(app.feats.value(other))).is_none_or(|o| o.1 < *r));
            if let Some(r) = new {
                app.toast(format!("Thème « {} » débloqué : il t'attend dans Thèmes, Galerie.", crate::theme::rewards()[r].0.name), false);
            }
        }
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

    climb(app, ui, th);
    ui.add_space(10.0);
    streak(app, ui, th);
    ui.add_space(10.0);
    cards(ui, 2, 138.0, &mut |ui, i, r| ladder(app, ui, th, [Ladder::Time, Ladder::Tracks][i], r));

    ui.add_space(4.0);
    ui.horizontal(|ui| {
        for (tab, ic, name) in [(2, icon::PALETTE, "Thèmes à débloquer"), (3, icon::IMAGE, "Fonds à débloquer")] {
            if button(ui, th, ic, name, Kind::Quiet).clicked() {
                app.editor.tab = tab;
                app.acts.push(Action::Go(View::Themes));
            }
        }
    });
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
    if toggle(ui, th, &mut app.cfg.level_badge, "Montrer mon niveau en haut de la fenêtre") {
        app.acts.push(Action::SaveConfig);
    }
    if toggle(ui, th, &mut app.cfg.flame_badge, "Montrer ma flamme en haut de la fenêtre") {
        app.acts.push(Action::SaveConfig);
    }
    if toggle(ui, th, &mut app.cfg.feats_listen, "Compter mon temps et mes titres écoutés") {
        app.acts.push(Action::SaveConfig);
    }
    dim(ui, th, "Rien ne compte en pause, avec le son coupé, en boucle, ou quand tu n'es plus devant le PC. Tout reste sur ce PC, sans le nom des titres, sauf ton niveau si tu le montres sur Discord. Spotify interdit aux apps de mesurer l'écoute : c'est à toi de voir.");
    ui.add_space(4.0);
    let key = ui.scope_id().with("effacer");
    let sure = ui.data(|d| d.get_temp::<Instant>(key)).is_some_and(|t| t.elapsed().as_secs() < 5);
    if button(ui, th, icon::TRASH, if sure { "Cliquer encore pour tout effacer" } else { "Effacer mes succès, mes niveaux et ma flamme" }, if sure { Kind::Danger } else { Kind::Quiet }).clicked() {
        if sure {
            app.acts.push(Action::FeatsReset);
            ui.data_mut(|d| d.remove::<Instant>(key));
        } else {
            ui.data_mut(|d| d.insert_temp(key, Instant::now()));
        }
    }
}
/// Le niveau, ce qu'il reste, et le passage de prestige.
fn climb(app: &mut App, ui: &mut Ui, th: &Theme) {
    use crate::feats::{LEVELS, MAX_PRESTIGE};
    let (l, p) = (app.feats.level(), app.feats.prestige());
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 132.0), Sense::hover());
    let color = prestige_color(p);
    ui.painter().rect(r, th.rad(), th.card.0, Stroke::new(1.0, color.gamma_multiply(0.55)), StrokeKind::Inside);
    // Au dernier prestige, le niveau 50 n'est plus un mur.
    let full = l.level == LEVELS && p < MAX_PRESTIGE;
    let k = if full { 1.0 } else { (l.have / l.need) as f32 };
    let k = ui.ctx().animate_value_with_time(ui.scope_id().with("niveau"), k, 0.6 * th.animation);
    let c = pos2(r.left() + 68.0, r.center().y);
    emblem(ui, c, 50.0, p, k, 1.0);
    ui.painter().text(c - vec2(0.0, if p > 0 { 6.0 } else { 0.0 }), Align2::CENTER_CENTER, l.level.to_string(), FontId::new(match l.level { 0..100 => 30.0, 100..1000 => 26.0, _ => 20.0 }, semi()), Color32::WHITE);
    let x = r.left() + 138.0;
    let row = |y: f32, h: f32, end: f32| Rect::from_min_max(pos2(x, r.top() + y), pos2(r.right() - end, r.top() + y + h));
    let ready = app.feats.can_prestige();
    line(ui, row(16.0, 28.0, 14.0), &if p == 0 { format!("Niveau {}", l.level) } else { format!("Niveau {} · Prestige {p}", l.level) }, FontId::new(20.0, semi()), th.text.0);
    let text = if ready {
        super::backs::gift(super::backs::Gate::Prestige(p + 1)).map_or(String::new(), |g| format!("Repars du niveau 1 et gagne : {g}. Le reste est gardé."))
    } else {
        // En minutes de musique : plus parlant que des points.
        format!("Encore {:.0} points, environ {} de musique", (l.need - l.have).ceil(), crate::stats::long((l.need - l.have) / (1025.0 / 3600.0) / (f64::from(boost(app.feats.flame().days)) / 100.0)))
    };
    line(ui, row(45.0, 22.0, 14.0), &text, FontId::proportional(13.5), th.text_dim.0);
    if ready {
        let mut u = ui.new_child(egui::UiBuilder::new().id_salt("passer").max_rect(row(78.0, 40.0, 14.0)).layout(egui::Layout::left_to_right(egui::Align::Center)));
        let glow = 0.5 + 0.5 * (ui.input(|i| i.time) * 2.4).sin() as f32;
        let b = button(&mut u, th, icon::CROWN, &format!("Passer prestige {}", p + 1), Kind::Main);
        ui.painter().rect_stroke(b.rect.expand(2.0 + 3.0 * glow), th.rad(), Stroke::new(1.5, prestige_color(p + 1).gamma_multiply(0.8 - 0.6 * glow)), StrokeKind::Outside);
        ui.ctx().request_repaint_after_secs(1.0 / 30.0);
        if b.clicked() {
            app.acts.push(Action::Prestige);
        }
    } else {
        let bar = Rect::from_min_size(pos2(x, r.top() + 80.0), vec2(r.right() - 18.0 - x, 9.0));
        ui.painter().rect_filled(bar, 5, th.selected.0);
        ui.painter().rect_filled(Rect::from_min_size(bar.min, vec2((bar.width() * k).max(9.0), bar.height())), 5, color);
        let next = match super::backs::next_level(l.level).filter(|_| p == 0) {
            Some((n, g)) => format!("Au niveau {n} : {g}"),
            None => super::backs::gift(super::backs::Gate::Prestige(p + 1)).map_or(String::new(), |g| format!("Au prestige {} : {g}", p + 1)),
        };
        let next = if p == MAX_PRESTIGE { "Dernier prestige : tes niveaux n'ont plus de limite.".to_owned() } else { next };
        line(ui, row(97.0, 20.0, 14.0), &next, FontId::proportional(12.5), th.text_dim.0);
    }
}
/// La série de jours : la flamme, ce qu'il reste à faire aujourd'hui, et la semaine.
fn streak(app: &App, ui: &mut Ui, th: &Theme) {
    let f = app.feats.flame();
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 118.0), Sense::hover());
    let tones = flame_tones(f.days);
    ui.painter().rect(r, th.rad(), th.card.0, Stroke::new(1.0, tones[0].gamma_multiply(0.55)), StrokeKind::Inside);
    // Elle grandit pendant les trente premiers jours.
    let tall = 52.0 + 36.0 * (f.days as f32 / 30.0).min(1.0).sqrt();
    let c = pos2(r.left() + 68.0, r.center().y);
    if f.days > 0 && th.dark {
        ui.painter().add(egui::Shadow { offset: [0, 0], blur: 46, spread: 0, color: tones[0].gamma_multiply(0.30) }.as_shape(Rect::from_center_size(c, vec2(26.0, 40.0)), CornerRadius::same(20)));
    }
    flame(ui.painter(), pos2(c.x, c.y + tall / 2.0), tall, f.days, if th.animation > 0.0 { ui.input(|i| i.time) as f32 } else { 0.0 });
    if f.days > 0 && th.animation > 0.0 && ui.input(|i| i.focused) {
        ui.ctx().request_repaint_after_secs(1.0 / 40.0);
    }
    let x = r.left() + 138.0;
    let wide = r.width() > 560.0;
    let end = if wide { r.right() - 250.0 } else { r.right() - 14.0 };
    let row = |y: f32, h: f32| Rect::from_min_max(pos2(x, r.top() + y), pos2(end, r.top() + y + h));
    let left = crate::stats::long(f.left.max(60.0));
    let (name, text) = match (f.days, f.left > 0.0) {
        (0, _) => ("Pas encore de flamme".to_owned(), format!("Écoute {left} aujourd'hui pour l'allumer")),
        (1, true) => ("1 jour".to_owned(), format!("Encore {left} pour la garder")),
        (1, false) => ("1 jour".to_owned(), "C'est fait pour aujourd'hui. Reviens demain !".into()),
        (n, true) => (format!("{n} jours d'affilée"), format!("Encore {left} pour la garder")),
        (n, false) => (format!("{n} jours d'affilée"), "C'est fait pour aujourd'hui. Reviens demain !".into()),
    };
    let end = line(ui, row(12.0, 28.0), &name, FontId::new(20.0, semi()), th.text.0).right();
    let now = boost(f.days);
    if now > 100 {
        // Ce que la flamme rapporte, à côté du nombre de jours.
        let g = ui.painter().layout_no_wrap(format!("{} points", boost_text(now)), FontId::new(12.5, semi()), Theme::on(tones[0]));
        let pill = Rect::from_min_size(if wide { pos2(r.right() - 14.0 - g.size().x - 18.0, r.top() + 9.0) } else { pos2(end + 12.0, r.top() + 15.0) }, g.size() + vec2(18.0, 7.0));
        ui.painter().rect_filled(pill, CornerRadius::same(12), tones[0]);
        ui.painter().galley(pill.center() - g.size() / 2.0, g, th.text.0);
    }
    line(ui, row(41.0, 22.0), &if app.cfg.feats_listen { text } else { "Le comptage est coupé, plus bas sur cette page".into() }, FontId::proportional(13.5), th.text_dim.0);
    let best = if f.best > 0 { format!("Record : {} jour{}", f.best, if f.best > 1 { "s" } else { "" }) } else { String::new() };
    let next = next_boost(f.days).map_or("Points au maximum".into(), |(n, p)| format!("{} points à {n} jours", boost_text(p)));
    let mut place = row(63.0, 20.0);
    if let Some((n, _)) = next_boost(f.days) {
        // La couleur qui attend au prochain palier.
        flame(ui.painter(), pos2(x + 6.0, place.center().y + 7.0), 14.0, n, 0.0);
        place.min.x += 18.0;
    }
    line(ui, place, &next, FontId::proportional(12.5), th.text_dim.0);
    line(ui, row(83.0, 20.0), &best, FontId::proportional(12.5), th.text_dim.0);
    if !wide {
        return;
    }
    // Les sept derniers jours, aujourd'hui à droite.
    let w = crate::feats::now();
    let today = crate::stats::day_number(i32::from(w.year), u32::from(w.month), u32::from(w.day));
    for (i, on) in f.week.into_iter().enumerate() {
        let c = pos2(r.right() - 32.0 - 33.0 * (6 - i) as f32, r.center().y + if boost(f.days) > 100 { 7.0 } else { -7.0 });
        let now = i == 6;
        if on {
            ui.painter().circle_filled(c, 12.5, tones[0].gamma_multiply(if th.dark { 0.24 } else { 0.18 }));
            flame(ui.painter(), pos2(c.x, c.y + 8.5), 17.0, f.days.max(1), 0.0);
        } else {
            ui.painter().circle_stroke(c, 12.0, Stroke::new(1.3, if now && f.days > 0 { tones[0] } else { th.selected.0 }));
            if now && f.left < crate::feats::DAILY {
                // Le chemin déjà fait aujourd'hui.
                let k = (1.0 - f.left / crate::feats::DAILY) as f32;
                ui.painter().add(egui::Shape::line((0..=30).map(|j| c + Vec2::angled(-std::f32::consts::FRAC_PI_2 + std::f32::consts::TAU * k * j as f32 / 30.0) * 12.0).collect(), Stroke::new(3.0, if f.days > 0 { tones[0] } else { hex(0xff7a2f) })));
            }
        }
        // Le 1er janvier 1970 était un jeudi.
        let day = ["L", "M", "M", "J", "V", "S", "D"][(today - 6 + i as i32 + 3).rem_euclid(7) as usize];
        ui.painter().text(pos2(c.x, c.y + 25.0), Align2::CENTER_CENTER, day, FontId::new(11.5, if now { semi() } else { egui::FontFamily::Proportional }), if now { th.text.0 } else { th.text_dim.0 });
    }
}
/// La petite flamme à côté du niveau, dès le deuxième jour. Vrai si on a cliqué.
pub fn flame_badge(app: &App, ui: &mut Ui, th: &Theme) -> bool {
    let f = app.feats.flame();
    if f.days < 2 {
        return false;
    }
    let text = ui.painter().layout_no_wrap(f.days.to_string(), FontId::new(13.0, semi()), th.text.0);
    let (r, resp) = ui.allocate_exact_size(vec2(text.size().x + 32.0, 32.0), Sense::click());
    let h = hover_t(ui, &resp);
    ui.painter().rect_filled(r, CornerRadius::same(16), th.hover.0.gamma_multiply(0.8 * h));
    // Pâle tant que la journée n'est pas faite.
    let p = ui.painter().clone();
    let mut soft = p.clone();
    soft.set_opacity(p.opacity() * if f.left > 0.0 { 0.45 } else { 1.0 });
    flame(&soft, pos2(r.left() + 14.0, r.center().y + 9.5), 20.0, f.days, if th.animation > 0.0 { ui.input(|i| i.time) as f32 } else { 0.0 });
    ui.painter().galley(pos2(r.left() + 25.0, r.center().y - text.size().y / 2.0), text, th.text.0);
    focus_ring(ui, &resp, r, CornerRadius::same(16), th);
    let more = if boost(f.days) > 100 { format!(". Points {}", boost_text(boost(f.days))) } else { String::new() };
    let tip = if f.left > 0.0 { format!("{} jours d'affilée. Encore {} aujourd'hui pour garder ta flamme", f.days, crate::stats::long(f.left.max(60.0))) } else { format!("{} jours d'affilée. C'est fait pour aujourd'hui", f.days) };
    let tip = tip + &more;
    label_for(&resp, &tip);
    resp.on_hover_cursor(CursorIcon::PointingHand).on_hover_text(tip).clicked()
}
/// Petit emblème en haut de la fenêtre. Vrai si on a cliqué.
pub fn badge(app: &App, ui: &mut Ui, th: &Theme) -> bool {
    let (l, p) = (app.feats.level(), app.feats.prestige());
    let (r, resp) = ui.allocate_exact_size(vec2(34.0, 34.0), Sense::click());
    let h = hover_t(ui, &resp);
    let color = prestige_color(p);
    let k = if app.feats.can_prestige() { 1.0 } else { (l.have / l.need) as f32 };
    ui.painter().circle_filled(r.center(), 16.0, mix(th.card.0, th.hover.0, h));
    ui.painter().circle_stroke(r.center(), 14.5, Stroke::new(2.4, color.gamma_multiply(0.28)));
    let n = 40;
    ui.painter().add(egui::Shape::line((0..=n).map(|i| r.center() + Vec2::angled(-std::f32::consts::FRAC_PI_2 + std::f32::consts::TAU * k * i as f32 / n as f32) * 14.5).collect(), Stroke::new(2.4, if th.dark { color } else { mix(color, th.text.0, 0.35) })));
    ui.painter().text(r.center(), Align2::CENTER_CENTER, l.level.to_string(), FontId::new(match l.level { 0..100 => 12.5, 100..1000 => 10.5, _ => 8.5 }, semi()), th.text.0);
    if app.feats.can_prestige() {
        ui.painter().circle_filled(r.right_top() + vec2(-5.0, 5.0), 4.5, prestige_color(p + 1));
    }
    focus_ring(ui, &resp, r, CornerRadius::same(17), th);
    let tip = if p == 0 { format!("Niveau {}", l.level) } else { format!("Niveau {}, prestige {p}", l.level) };
    label_for(&resp, &tip);
    resp.on_hover_cursor(CursorIcon::PointingHand).on_hover_text(tip).clicked()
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

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn chaque_palier_a_sa_flamme() {
        let mut seen = vec![flame_tones(0), flame_tones(1), flame_tones(365)];
        for (n, _) in BOOSTS {
            assert_eq!(flame_tones(n), flame_tones(n + 1), "la couleur tient jusqu'au palier suivant");
            assert!(!seen.contains(&flame_tones(n)) && flame_tones(n - 1) != flame_tones(n), "{n} jours");
            seen.push(flame_tones(n));
        }
    }
}
