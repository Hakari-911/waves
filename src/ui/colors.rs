//! Choix des couleurs : une maquette de l'app dont on touche les parties, une palette toujours ouverte,
//! et des couleurs qui recolorent tout le thème d'un coup.
use super::*;
use crate::app::App;
use crate::theme::{Hex, ratio};
use eframe::egui::{Mesh, Pos2, ecolor::HsvaGamma};

pub fn show(app: &mut App, ui: &mut Ui, th: &Theme, d: &mut Theme) {
    whole(app, ui, th, d);
    ui.add_space(10.0);
    let wide = ui.available_width() - 10.0;
    // Toujours côte à côte : la maquette et la palette se répondent, il faut voir les deux.
    let tools = if wide > 620.0 { 260.0 } else { 214.0 };
    let w = (wide - tools - 20.0).clamp(180.0, 760.0);
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 20.0;
        ui.vertical(|ui| {
            ui.set_width(w);
            ui.label(egui::RichText::new("Touche ce que tu veux changer").font(FontId::new(15.0, semi())));
            model(app, ui, th, d, w);
        });
        ui.vertical(|ui| {
            ui.set_width(tools);
            picker(app, ui, th, d, tools);
        });
    });
    ui.add_space(6.0);
    ui.label(egui::RichText::new("Toutes les couleurs").font(FontId::new(15.0, semi())));
    chips(app, ui, th, d);
}

/// Une couleur choisie ici recolore tout le thème.
fn whole(app: &mut App, ui: &mut Ui, th: &Theme, d: &mut Theme) {
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new("Une couleur, et tout suit").font(FontId::new(15.0, semi())));
        let (back, again) = (app.editor.can_undo(), app.editor.can_redo());
        if ui.add_enabled_ui(back, |ui| icon_btn(ui, th, icon::ARROW_U_UP_LEFT, 30.0, false, "Annuler (Ctrl+Z)").clicked()).inner {
            app.editor.wish = Some(false);
        }
        if ui.add_enabled_ui(again, |ui| icon_btn(ui, th, icon::ARROW_U_UP_RIGHT, 30.0, false, "Refaire (Ctrl+Y)").clicked()).inner {
            app.editor.wish = Some(true);
        }
    });
    let cover = app.now.track.as_ref().and_then(|t| t.cover.large.as_ref().or(t.cover.small.as_ref())).and_then(|u| app.images.tints(u));
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::splat(8.0);
        for k in 0..12 {
            let c: Color32 = HsvaGamma { h: k as f32 / 12.0, s: 0.80, v: 0.96, a: 1.0 }.into();
            if dot(ui, th, c, "Recolorer tout le thème") {
                *d = d.recolor(c);
            }
        }
        if dot(ui, th, Color32::from_gray(200), "Sans couleur : noir, blanc et gris") {
            *d = d.recolor(Color32::from_gray(200));
        }
        if let Some(tints) = cover {
            ui.add_space(6.0);
            dim(ui, th, "Pochette en cours");
            for c in tints {
                if dot(ui, th, c, "Recolorer le thème d'après cette pochette") {
                    *d = d.recolor(c);
                }
            }
        }
    });
}
fn dot(ui: &mut Ui, th: &Theme, c: Color32, tip: &str) -> bool {
    let (rect, r) = ui.allocate_exact_size(Vec2::splat(30.0), Sense::click());
    let h = hover_t(ui, &r);
    let press = ui.ctx().animate_bool(r.id.with("presse"), r.is_pointer_button_down_on());
    ui.painter().circle(rect.center(), 12.0 + 2.0 * h - 2.0 * press, c, Stroke::new(1.0, mix(th.line.0, th.text.0, h)));
    glass::rim(ui.painter(), th, Rect::from_center_size(rect.center(), Vec2::splat(24.0 + 4.0 * h)), 14.0, 0.8);
    label_for(&r, tip);
    r.on_hover_cursor(CursorIcon::PointingHand).on_hover_text(tip).clicked()
}

/// Les parties de la maquette, du fond vers l'avant : où, quelle couleur, quel arrondi.
fn parts(all: Rect, round: f32) -> Vec<(Rect, usize, f32)> {
    let u = all.width() / 600.0;
    let r = |x: f32, y: f32, w: f32, h: f32| Rect::from_min_size(all.min + vec2(x, y) * u, vec2(w, h) * u);
    let (k, pill) = (round * u, 99.0);
    let mut out = vec![(all, 6, k), (r(0.0, 0.0, 600.0, 44.0), 11, k)];
    out.extend([(r(14.0, 16.0, 70.0, 12.0), 4, 4.0), (r(200.0, 12.0, 200.0, 22.0), 8, k)]);
    // Colonne de gauche : une ligne ouverte, une ligne survolée.
    out.push((r(12.0, 50.0, 150.0, 244.0), 7, k));
    out.extend([(r(20.0, 58.0, 134.0, 42.0), 10, k), (r(20.0, 104.0, 134.0, 42.0), 9, k)]);
    for i in 0..5 {
        let y = 58.0 + 46.0 * i as f32;
        out.extend([(r(26.0, y + 7.0, 28.0, 28.0), [1, 0, 2, 3, 15][i], 4.0), (r(62.0, y + 11.0, 66.0 - 9.0 * (i % 3) as f32, 7.0), 4, 3.0), (r(62.0, y + 24.0, 44.0, 6.0), 5, 3.0)]);
    }
    // Page : titre, boutons, cartes, ligne de séparation, messages.
    out.push((r(172.0, 50.0, 416.0, 244.0), 7, k));
    out.extend([(r(190.0, 66.0, 150.0, 16.0), 4, 5.0), (r(190.0, 90.0, 210.0, 8.0), 5, 4.0)]);
    out.extend([(r(190.0, 110.0, 84.0, 26.0), 0, k), (r(282.0, 110.0, 84.0, 26.0), 1, k), (r(374.0, 114.0, 54.0, 18.0), 2, pill), (r(438.0, 112.0, 22.0, 22.0), 3, pill)]);
    out.push((r(190.0, 147.0, 380.0, 3.0), 16, 0.0));
    for i in 0..3 {
        let x = 190.0 + 130.0 * i as f32;
        out.extend([(r(x, 160.0, 120.0, 86.0), 8, k), (r(x + 10.0, 170.0, 100.0, 40.0), [1, 2, 3][i], 4.0), (r(x + 10.0, 218.0, 70.0, 7.0), 4, 3.0), (r(x + 10.0, 231.0, 48.0, 6.0), 5, 3.0)]);
    }
    for i in 0..4 {
        out.push((r(190.0 + 97.0 * i as f32, 258.0, 89.0, 24.0), 12 + i, k));
    }
    // Lecteur.
    out.push((r(12.0, 304.0, 576.0, 48.0), 8, k * 1.3));
    out.extend([(r(22.0, 312.0, 32.0, 32.0), 1, 4.0), (r(62.0, 316.0, 80.0, 7.0), 4, 3.0), (r(62.0, 330.0, 54.0, 6.0), 5, 3.0), (r(286.0, 309.0, 26.0, 26.0), 0, pill), (r(200.0, 341.0, 200.0, 4.0), 10, 2.0), (r(200.0, 341.0, 96.0, 4.0), 0, 2.0), (r(540.0, 318.0, 20.0, 20.0), 3, pill)]);
    out
}
fn model(app: &mut App, ui: &mut Ui, th: &Theme, d: &mut Theme, w: f32) {
    let (all, r) = ui.allocate_exact_size(vec2(w, w * 0.606), Sense::click());
    let p = ui.painter().with_clip_rect(all.expand(2.0).intersect(ui.clip_rect()));
    let (film, list) = (d.see_through(), parts(all, d.radius));
    let mut inks = film.clone();
    for (k, (rect, slot, rad)) in list.iter().enumerate() {
        let c = *inks.slot(*slot);
        let rad = CornerRadius::same(rad.min(rect.height() / 2.0) as u8);
        match k {
            0 if d.glass > 0.0 => glass::sample(&p, d, *rect, rad.nw as f32),
            1 if d.glass > 0.0 => {}
            // Le haut de la fenêtre se fond dans le reste, comme dans l'app.
            1 if d.gradient => {
                p.rect_filled(*rect, CornerRadius { sw: 0, se: 0, ..rad }, c);
                let mut m = Mesh::default();
                for (at, c) in [(pos2(rect.left(), rect.center().y), Color32::TRANSPARENT), (pos2(rect.right(), rect.center().y), Color32::TRANSPARENT), (rect.right_bottom(), d.bg.0), (rect.left_bottom(), d.bg.0)] {
                    m.colored_vertex(at, c);
                }
                m.add_triangle(0, 1, 2);
                m.add_triangle(0, 2, 3);
                p.add(m);
            }
            1 => {}
            _ => {
                p.rect_filled(*rect, rad, c);
                if matches!(slot, 7 | 8) {
                    glass::rim(&p, d, *rect, rad.nw as f32, 0.9);
                }
            }
        }
        if (12..16).contains(slot) && rect.width() > rect.height() * 2.0 {
            p.text(rect.center(), Align2::CENTER_CENTER, Theme::SLOTS[*slot].1, FontId::new((11.0 * w / 600.0).clamp(8.0, 14.0), semi()), Theme::on(c));
        }
    }
    p.rect_stroke(all, CornerRadius::same(d.radius as u8), Stroke::new(1.0, th.line.0), StrokeKind::Outside);

    let at = |pos: Pos2| list.iter().rev().find(|(rect, ..)| rect.expand(1.5).contains(pos)).map(|(_, slot, _)| *slot);
    let over = r.hover_pos().and_then(at);
    // Ce qui porte la couleur choisie est entouré ; ce qui est sous la souris aussi, plus légèrement.
    let ring = |slot: usize, a: f32| {
        for (rect, _, rad) in list.iter().filter(|x| x.1 == slot) {
            let rad = CornerRadius::same((rad.min(rect.height() / 2.0) + 2.0).min(255.0) as u8);
            p.rect_stroke(rect.expand(1.0), rad, Stroke::new(3.5, Color32::BLACK.gamma_multiply(0.55 * a)), StrokeKind::Outside);
            p.rect_stroke(rect.expand(1.0), rad, Stroke::new(1.8, Color32::WHITE.gamma_multiply(a)), StrokeKind::Outside);
        }
    };
    let pulse = fx::progress(ui.ctx(), fx::key("couleur-choisie"), 0.9).map_or(0.0, |(k, _)| 1.0 - k);
    ring(app.editor.slot, 0.35 + 0.65 * pulse);
    if let Some(s) = over {
        ring(s, 0.9);
        if r.clicked() {
            choose(app, ui, s);
        }
        r.on_hover_cursor(CursorIcon::PointingHand).on_hover_text_at_pointer(format!("{} : {}", Theme::SLOTS[s].1, Theme::SLOTS[s].2.to_lowercase()));
    }
}
fn choose(app: &mut App, ui: &Ui, slot: usize) {
    app.editor.slot = slot;
    fx::start(ui.ctx(), fx::key("couleur-choisie"), 0);
}

fn picker(app: &mut App, ui: &mut Ui, th: &Theme, d: &mut Theme, wide: f32) {
    let slot = app.editor.slot;
    let (_, name, hint) = Theme::SLOTS[slot];
    let color = *d.slot(slot);
    ui.spacing_mut().item_spacing = Vec2::splat(8.0);
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(38.0), Sense::hover());
        ui.painter().rect(rect, CornerRadius::same(10), color, Stroke::new(1.0, th.line.0), StrokeKind::Inside);
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.label(egui::RichText::new(name).font(FontId::new(16.0, semi())));
            ui.label(egui::RichText::new(hint).size(12.5).color(th.text_dim.0));
        });
    });
    // La teinte est retenue à part : sur un gris ou un noir, la couleur seule ne la dit plus.
    let id = egui::Id::unique("couleur-en-cours");
    let old: Option<HsvaGamma> = ui.data(|m| m.get_temp(id));
    let mut c = old.filter(|c| Color32::from(*c) == color).unwrap_or_else(|| {
        let mut c = HsvaGamma::from(color);
        if c.s < 0.01 || c.v < 0.01 {
            c.h = old.map_or(HsvaGamma::from(d.primary.0).h, |o| o.h);
        }
        c
    });
    let mut new = None;

    let (sq, r) = ui.allocate_exact_size(vec2(wide, 150.0), Sense::click_and_drag());
    if let Some(p) = r.interact_pointer_pos() {
        c.s = ((p.x - sq.left()) / sq.width()).clamp(0.0, 1.0);
        c.v = 1.0 - ((p.y - sq.top()) / sq.height()).clamp(0.0, 1.0);
        new = Some(c);
    }
    ui.painter().add(grid(sq, 16, 12, |x, y| HsvaGamma { h: c.h, s: x, v: 1.0 - y, a: 1.0 }.into()));
    ui.painter().rect_stroke(sq, 0, Stroke::new(1.0, th.line.0), StrokeKind::Outside);
    let at = pos2(egui::lerp(sq.x_range(), c.s), egui::lerp(sq.y_range(), 1.0 - c.v));
    knob(ui, at, c.into());
    label_for(&r, "Clarté et intensité");
    r.on_hover_cursor(CursorIcon::Crosshair);

    let (bar, r) = ui.allocate_exact_size(vec2(wide, 18.0), Sense::click_and_drag());
    if let Some(p) = r.interact_pointer_pos() {
        c.h = ((p.x - bar.left()) / bar.width()).clamp(0.0, 0.999);
        // Un gris ne montrerait rien : la teinte choisie se voit tout de suite.
        if c.s < 0.05 {
            c.s = 0.5;
        }
        c.v = c.v.max(0.08);
        new = Some(c);
    }
    let strip = bar.shrink2(vec2(0.0, 3.0));
    ui.painter().add(grid(strip, 36, 1, |x, _| HsvaGamma { h: x, s: 0.85, v: 1.0, a: 1.0 }.into()));
    knob(ui, pos2(egui::lerp(bar.x_range(), c.h), bar.center().y), HsvaGamma { h: c.h, s: 0.85, v: 1.0, a: 1.0 }.into());
    label_for(&r, "Teinte");
    r.on_hover_cursor(CursorIcon::PointingHand);

    // Nuances de la même teinte, du clair au foncé, puis des couleurs qui vont avec.
    let mut row = |ui: &mut Ui, tip: &str, list: &[Color32]| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            let w = (wide - 4.0 * (list.len() - 1) as f32) / list.len() as f32;
            for x in list {
                let (rect, r) = ui.allocate_exact_size(vec2(w, 24.0), Sense::click());
                let h = hover_t(ui, &r);
                ui.painter().rect(rect.expand(h), CornerRadius::same(6), *x, Stroke::new(1.0, mix(th.line.0, th.text.0, h)), StrokeKind::Inside);
                label_for(&r, tip);
                if r.on_hover_cursor(CursorIcon::PointingHand).on_hover_text(tip).clicked() {
                    new = Some((*x).into());
                }
            }
        });
    };
    let s = c.s.max(if c.s < 0.02 { 0.0 } else { 0.18 });
    let shades: Vec<Color32> = [(0.30, 1.0), (0.6, 0.96), (0.9, 0.82), (1.0, 0.62), (1.0, 0.42), (0.95, 0.26), (0.85, 0.13)].map(|(k, v)| HsvaGamma { h: c.h, s: s * k, v, a: 1.0 }.into()).into();
    row(ui, "Plus clair ou plus foncé", &shades);
    let lead = HsvaGamma::from(d.primary.0);
    let match_up: Vec<Color32> = [0.0, 0.08, -0.08, 0.33, 0.5, -0.33].map(|h| HsvaGamma { h: (lead.h + h).rem_euclid(1.0), s: lead.s.max(0.45), v: c.v.max(0.2), a: 1.0 }.into()).into();
    row(ui, "S'accorde avec la couleur principale", &match_up);

    let key = ui.scope_id().with("hexa");
    let shown = Hex(new.map_or(color, Into::into)).text();
    let mut text = ui.data(|m| m.get_temp::<String>(key)).unwrap_or(shown);
    let f = field(ui, th, &mut text, "#rrggbb", icon::HASH, 150.0, false);
    if let Some(x) = Hex::parse(&text).filter(|_| f.changed()) {
        new = Some(x.0.into());
    }
    let writing = f.has_focus();
    ui.data_mut(|m| {
        if writing {
            m.insert_temp(key, text);
        } else {
            m.remove_temp::<String>(key);
        }
    });
    if let Some(n) = new {
        *d.slot(slot) = n.into();
        c = n;
    }
    ui.data_mut(|m| m.insert_temp(id, c));

    let (text, small) = (ratio(d.text.0, d.panel.0), ratio(d.text_dim.0, d.panel.0));
    if text < 4.5 || small < 3.0 {
        ui.add_space(2.0);
        ui.label(egui::RichText::new(format!("{}  Les textes se lisent mal sur les panneaux.", icon::WARNING)).size(12.5).color(th.warning.0));
        if button(ui, th, icon::MAGIC_WAND, "Rendre lisible", Kind::Quiet).clicked() {
            if text < 4.5 {
                d.text.0 = Theme::on(d.panel.0);
            }
            if small < 3.0 {
                d.text_dim.0 = mix(d.panel.0, d.text.0, 0.68);
            }
        }
    }
}
fn knob(ui: &Ui, at: Pos2, c: Color32) {
    ui.painter().circle(at, 8.0, c, Stroke::new(3.5, Color32::from_black_alpha(130)));
    ui.painter().circle_stroke(at, 8.0, Stroke::new(2.0, Color32::WHITE));
}
/// Surface dont la couleur dépend de l'endroit, de 0 à 1 dans les deux sens.
fn grid(r: Rect, nx: u32, ny: u32, color: impl Fn(f32, f32) -> Color32) -> Mesh {
    let mut m = Mesh::default();
    for y in 0..=ny {
        for x in 0..=nx {
            let (u, v) = (x as f32 / nx as f32, y as f32 / ny as f32);
            m.colored_vertex(r.min + r.size() * vec2(u, v), color(u, v));
        }
    }
    for y in 0..ny {
        for x in 0..nx {
            let a = y * (nx + 1) + x;
            m.add_triangle(a, a + 1, a + nx + 1);
            m.add_triangle(a + 1, a + nx + 2, a + nx + 1);
        }
    }
    m
}

fn chips(app: &mut App, ui: &mut Ui, th: &Theme, d: &mut Theme) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::splat(8.0);
        for (k, (_, name, hint)) in Theme::SLOTS.iter().enumerate() {
            let g = ui.painter().layout_no_wrap((*name).into(), FontId::proportional(13.0), th.text.0);
            let (rect, r) = ui.allocate_exact_size(vec2(g.size().x + 42.0, 30.0), Sense::click());
            let (h, on) = (hover_t(ui, &r), ui.ctx().animate_bool(r.id.with("choisie"), app.editor.slot == k));
            ui.painter().rect(rect, th.rad(), mix(mix(th.card.0, th.hover.0, h), th.selected.0, on), Stroke::new(1.0, mix(th.line.0, th.primary.0, on)), StrokeKind::Inside);
            ui.painter().circle(pos2(rect.left() + 17.0, rect.center().y), 8.0, *d.slot(k), Stroke::new(1.0, th.text_dim.0.gamma_multiply(0.6)));
            ui.painter().galley(pos2(rect.left() + 31.0, rect.center().y - g.size().y / 2.0), g, th.text.0);
            label_for(&r, name);
            if r.on_hover_cursor(CursorIcon::PointingHand).on_hover_text(*hint).clicked() {
                choose(app, ui, k);
            }
        }
    });
}

/// Annuler et refaire au clavier, sauf pendant qu'on écrit dans un champ.
pub fn keys(app: &mut App, ctx: &egui::Context) {
    use egui::{Key, Modifiers};
    if ctx.text_edit_focused() {
        return;
    }
    let hit = |m: Modifiers, k: Key| ctx.input_mut(|i| i.consume_key(m, k));
    if hit(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z) || hit(Modifiers::COMMAND, Key::Y) {
        app.editor.wish = Some(true);
    } else if hit(Modifiers::COMMAND, Key::Z) {
        app.editor.wish = Some(false);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn chaque_couleur_se_touche() {
        for w in [300.0, 760.0] {
            let all = Rect::from_min_size(pos2(10.0, 10.0), vec2(w, w * 0.606));
            let list = parts(all, 12.0);
            // Vu de dessus : la partie est-elle atteignable quelque part ?
            let top = |p: Pos2| list.iter().rev().find(|(r, ..)| r.expand(1.5).contains(p)).map(|x| x.1);
            let seen: std::collections::HashSet<_> = (0..200).flat_map(|x| (0..160).map(move |y| (x, y))).filter_map(|(x, y)| top(all.min + all.size() * vec2(x as f32 / 200.0, y as f32 / 160.0))).collect();
            assert_eq!(seen.len(), Theme::SLOTS.len(), "largeur {w} : {seen:?}");
            assert!(list.iter().all(|(r, ..)| all.expand(0.5).contains_rect(*r)));
        }
    }
    #[test]
    fn recolorer_garde_les_textes_lisibles() {
        for t in crate::theme::presets() {
            for k in 0..13 {
                let c = if k == 12 { Color32::from_gray(200) } else { HsvaGamma { h: k as f32 / 12.0, s: 0.80, v: 0.96, a: 1.0 }.into() };
                let n = t.recolor(c);
                for bg in [n.bg, n.panel, n.card, n.hover] {
                    assert!(ratio(n.text.0, bg.0) >= 6.5 && ratio(n.text_dim.0, bg.0) >= 4.2, "{} {k} : {:.1} {:.1}", t.name, ratio(n.text.0, bg.0), ratio(n.text_dim.0, bg.0));
                }
                assert!(ratio(n.primary.0, n.panel.0) >= 2.5, "{} {k} : l'accent se voit {:.1}", t.name, ratio(n.primary.0, n.panel.0));
                assert_eq!((n.success, n.error, n.dark, n.radius), (t.success, t.error, t.dark, t.radius), "les états et les formes ne bougent pas");
            }
        }
    }
}
