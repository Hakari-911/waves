//! Page « Manette » : le plan de la manette, PlayStation ou Xbox, et les boutons de chaque action.
use super::*;
use crate::app::App;
use crate::pad::{ALL, BUTTONS, Button, Button::*, Do, Look};
use eframe::egui::{Mesh, Painter, Pos2, Shape};
use std::sync::atomic::Ordering::Relaxed;

/// Choix en cours : l'action, les boutons déjà donnés, et s'ils viennent de la manette.
#[derive(Default)]
pub struct Pick {
    pub now: Option<(Do, u32, bool)>,
}

fn action_icon(d: Do) -> &'static str {
    match d {
        Do::Toggle => icon::PLAY_PAUSE,
        Do::Next => icon::SKIP_FORWARD,
        Do::Previous => icon::SKIP_BACK,
        Do::Louder => icon::SPEAKER_HIGH,
        Do::Quieter => icon::SPEAKER_LOW,
        Do::Mute => icon::SPEAKER_X,
        Do::Like => icon::HEART,
        Do::Shuffle => icon::SHUFFLE,
        Do::Capsule => icon::PILL,
        Do::Full => icon::CORNERS_OUT,
    }
}
/// Hauteur du corps à cette distance du milieu : une courbe douce qui passe par quelques points.
fn curve(pts: &[(f32, f32)], x: f32) -> f32 {
    let i = pts.windows(2).position(|w| x <= w[1].0).unwrap_or(pts.len() - 2);
    let g = |k: usize| pts[k.min(pts.len() - 1)];
    let (a, b, c, d) = (g(i.saturating_sub(1)), g(i), g(i + 1), g(i + 2));
    let t = ((x - b.0) / (c.0 - b.0)).clamp(0.0, 1.0);
    let slope = |p: (f32, f32), q: (f32, f32)| if q.0 > p.0 { (q.1 - p.1) / (q.0 - p.0) } else { 0.0 };
    // Au milieu, la courbe est plate : les deux moitiés se raccordent sans pli.
    let (m0, m1) = (if i == 0 { 0.0 } else { slope(a, c) }, if i + 2 >= pts.len() { slope(b, c) } else { slope(b, d) });
    let w = c.0 - b.0;
    let (t2, t3) = (t * t, t * t * t);
    (2.0 * t3 - 3.0 * t2 + 1.0) * b.1 + (t3 - 2.0 * t2 + t) * w * m0 + (-2.0 * t3 + 3.0 * t2) * c.1 + (t3 - t2) * w * m1
}
/// Bord haut ou bas à cette distance du milieu. Au bout de la poignée, les deux se rejoignent en rond.
fn edge(pts: &[(f32, f32)], x: f32) -> f32 {
    const CAP: f32 = 0.84;
    if x <= CAP {
        return curve(pts, x);
    }
    let (end, from) = (pts[pts.len() - 1].1, curve(pts, CAP));
    let k = (x - CAP) / (1.0 - CAP);
    // La courbe d'abord, l'arrondi de plus en plus : le raccord ne se voit pas.
    let (line, cap) = (curve(pts, x), end + (from - end) * (1.0 - k * k).max(0.0).sqrt());
    line + (cap - line) * k * k * (3.0 - 2.0 * k)
}
/// Centre et taille de chaque bouton, en demi-largeurs de manette.
fn spot(b: Button, look: Look) -> (Vec2, Vec2) {
    let ps = look == Look::Ps;
    let (cross, face) = if ps { (vec2(-0.60, -0.10), vec2(0.60, -0.10)) } else { (vec2(-0.27, 0.13), vec2(0.56, -0.13)) };
    let (ls, rs) = if ps { (vec2(-0.27, 0.13), vec2(0.27, 0.13)) } else { (vec2(-0.56, -0.13), vec2(0.27, 0.13)) };
    let (d, f, k) = (0.078, 0.112, vec2(0.092, 0.092));
    match b {
        South => (face + vec2(0.0, f), Vec2::splat(0.105)),
        North => (face - vec2(0.0, f), Vec2::splat(0.105)),
        East => (face + vec2(f, 0.0), Vec2::splat(0.105)),
        West => (face - vec2(f, 0.0), Vec2::splat(0.105)),
        Up => (cross - vec2(0.0, d), k),
        Down => (cross + vec2(0.0, d), k),
        Left => (cross - vec2(d, 0.0), k),
        Right => (cross + vec2(d, 0.0), k),
        L3 => (ls, Vec2::splat(0.25)),
        R3 => (rs, Vec2::splat(0.25)),
        L1 => (vec2(-0.56, -0.474), vec2(0.34, 0.075)),
        R1 => (vec2(0.56, -0.474), vec2(0.34, 0.075)),
        L2 => (vec2(-0.58, -0.595), vec2(0.24, 0.13)),
        R2 => (vec2(0.58, -0.595), vec2(0.24, 0.13)),
        View => if ps { (vec2(-0.345, -0.265), vec2(0.055, 0.10)) } else { (vec2(-0.13, -0.13), Vec2::splat(0.085)) },
        Menu => if ps { (vec2(0.345, -0.265), vec2(0.055, 0.10)) } else { (vec2(0.13, -0.13), Vec2::splat(0.085)) },
    }
}
/// Couleur habituelle d'un bouton de façade.
fn own(b: Button, look: Look) -> Option<Color32> {
    let c = match (b, look) {
        (South, Look::Ps) => 0x7fa8ff,
        (East, Look::Ps) => 0xff6f7d,
        (West, Look::Ps) => 0xf291d4,
        (North, Look::Ps) => 0x5fdcb4,
        (South, _) => 0x6fd36a,
        (East, _) => 0xff6b5e,
        (West, _) => 0x5aa2ff,
        (North, _) => 0xffd04d,
        _ => return None,
    };
    let [_, r, g, b] = u32::to_be_bytes(c);
    Some(Color32::from_rgb(r, g, b))
}
/// Le signe d'un bouton, dessiné : formes de PlayStation, lettres de Xbox, flèches.
fn sign(p: &Painter, c: Pos2, r: f32, b: Button, look: Look, color: Color32) {
    let s = Stroke::new((r * 0.17).max(1.3), color);
    let k = r * 0.46;
    match (b, look) {
        (South, Look::Ps) => for d in [vec2(k, k), vec2(k, -k)] { p.line_segment([c - d * 0.92, c + d * 0.92], s); },
        (East, Look::Ps) => { p.circle_stroke(c, k * 1.08, s); }
        (West, Look::Ps) => { p.rect_stroke(Rect::from_center_size(c, Vec2::splat(k * 1.9)), 1, s, StrokeKind::Middle); }
        (North, Look::Ps) => { p.add(Shape::closed_line(vec![c + vec2(0.0, -k * 1.15), c + vec2(k * 1.12, k * 0.8), c + vec2(-k * 1.12, k * 0.8)], s)); }
        (South | East | West | North, _) => { p.text(c, Align2::CENTER_CENTER, b.name(look), FontId::new((r * 1.15).max(9.0), semi()), color); }
        (Up | Down | Left | Right, _) => {
            let d = match b { Up => vec2(0.0, -1.0), Down => vec2(0.0, 1.0), Left => vec2(-1.0, 0.0), _ => vec2(1.0, 0.0) };
            p.add(Shape::convex_polygon(vec![c + d * k, c - d * k * 0.55 + d.rot90() * k * 0.9, c - d * k * 0.55 - d.rot90() * k * 0.9], color, Stroke::NONE));
        }
        (View, Look::Xbox) => for o in [-0.18, 0.18] { p.rect_stroke(Rect::from_center_size(c + vec2(o, o) * r, Vec2::splat(r * 0.75)), 1, Stroke::new(s.width * 0.75, color), StrokeKind::Middle); },
        (Menu, Look::Xbox) => for o in [-0.38, 0.0, 0.38] { p.hline(c.x - r * 0.46..=c.x + r * 0.46, c.y + o * r, Stroke::new(s.width * 0.8, color)); },
        _ => { p.text(c, Align2::CENTER_CENTER, b.name(look), FontId::new((r * 0.8).clamp(9.5, 14.0), semi()), color); }
    }
}
/// Un bouton en pastille, pour les listes. Rend sa largeur.
fn chip(p: &Painter, at: Pos2, b: Button, look: Look, th: &Theme) -> f32 {
    let face = own(b, look).is_some() || matches!(b, Up | Down | Left | Right) || look == Look::Xbox && matches!(b, View | Menu);
    let w = if face { 28.0 } else { p.layout_no_wrap(b.name(look).into(), FontId::new(12.5, semi()), th.text.0).size().x + 18.0 };
    let r = Rect::from_min_size(at - vec2(0.0, 14.0), vec2(w, 28.0));
    p.rect(r, CornerRadius::same(if face { 14 } else { 8 }), mix(th.bg.0, th.card.0, 0.35), Stroke::new(1.0, th.line.0), StrokeKind::Inside);
    let ink = own(b, look).map_or(th.text.0, |c| if th.dark { c } else { mix(c, th.text.0, 0.45) });
    if face { sign(p, r.center(), 11.0, b, look, ink) } else { p.text(r.center(), Align2::CENTER_CENTER, b.name(look), FontId::new(12.5, semi()), th.text.0); }
    w
}

/// Le plan : corps, boutons, et ceux qui sont tenus, choisis ou montrés. Rend le bouton cliqué.
fn plan(ui: &mut Ui, th: &Theme, look: Look, held: u32, picked: u32, shown: u32, used: u32, active: bool) -> Option<Button> {
    let (all, _) = ui.allocate_exact_size(vec2(ui.available_width(), 330.0), Sense::hover());
    let p = ui.painter().clone();
    p.rect(all, th.rad(), th.card.0, Stroke::new(1.0, th.line.0.gamma_multiply(0.7)), StrokeKind::Inside);
    glass::rim(&p, th, all, th.radius, 0.6);
    let s = (all.width() * 0.40).min(212.0);
    let c = pos2(all.center().x, all.center().y - 0.03 * s);
    let at = |v: Vec2| c + v * s;
    let ps = look == Look::Ps;
    let (top, low): (&[(f32, f32)], &[(f32, f32)]) = if ps {
        (&[(0.0, -0.36), (0.30, -0.36), (0.46, -0.43), (0.70, -0.42), (0.84, -0.24), (0.94, 0.10), (1.0, 0.50)], &[(0.0, 0.26), (0.26, 0.28), (0.42, 0.30), (0.56, 0.48), (0.72, 0.72), (0.88, 0.75), (1.0, 0.50)])
    } else {
        (&[(0.0, -0.34), (0.22, -0.34), (0.42, -0.42), (0.66, -0.42), (0.82, -0.26), (0.93, 0.04), (1.0, 0.44)], &[(0.0, 0.28), (0.26, 0.29), (0.42, 0.31), (0.58, 0.46), (0.74, 0.66), (0.89, 0.69), (1.0, 0.44)])
    };
    let ink = mix(th.text_dim.0, th.text.0, 0.2);
    let on = |b: Button| (if held & b.bit() != 0 { 1.0f32 } else { 0.0 }).max(if picked & b.bit() != 0 { 1.0 } else { 0.0 }).max(if shown & b.bit() != 0 { 0.85 } else { 0.0 });
    let key = ui.scope_id();
    let lit = |b: Button| ui.ctx().animate_value_with_time(key.with(("bouton", b as u8)), on(b), 0.10);
    let fill = |b: Button, k: f32| mix(mix(th.bg.0, th.panel.0, 0.6), own(b, look).unwrap_or(th.primary.0), k * if own(b, look).is_some() { 0.9 } else { 1.0 });
    // Gâchettes et tranches, en partie derrière le corps.
    for b in [L2, R2, L1, R1] {
        let (o, z) = spot(b, look);
        let k = lit(b);
        let r = Rect::from_center_size(at(o) + vec2(0.0, 3.0 * k), z * s);
        let big = matches!(b, L2 | R2);
        p.rect(r, CornerRadius { nw: if big { 16 } else { 8 }, ne: if big { 16 } else { 8 }, sw: 5, se: 5 }, fill(b, k), Stroke::new(1.5, mix(th.line.0, ink, 0.5)), StrokeKind::Inside);
        p.text(r.center(), Align2::CENTER_CENTER, b.name(look), FontId::new(if big { 13.0 } else { 11.0 }, semi()), if k > 0.5 { Theme::on(th.primary.0) } else { ink });
    }
    // Le corps, fait de fines bandes verticales.
    const N: usize = 120;
    let mut m = Mesh::default();
    let (mut up, mut down) = (vec![], vec![]);
    for k in 0..=N {
        // Plus de bandes vers les bouts, là où le contour tourne vite.
        let x = ((k as f32 / N as f32 - 0.5) * std::f32::consts::PI).sin();
        let (a, b) = (at(vec2(x, edge(top, x.abs()))), at(vec2(x, edge(low, x.abs()))));
        m.colored_vertex(a, mix(th.panel.0, th.text.0, 0.16));
        m.colored_vertex(b, mix(th.panel.0, th.text.0, 0.05));
        up.push(a);
        down.push(b);
    }
    for k in 0..N as u32 * 2 {
        m.add_triangle(k, k + 1, k + 2);
    }
    p.add(m);
    up.extend(down.into_iter().rev());
    p.add(Shape::closed_line(up, Stroke::new(2.0, ink)));
    if ps {
        p.rect(Rect::from_center_size(at(vec2(0.0, -0.20)), vec2(0.54, 0.27) * s), 10, mix(th.panel.0, th.text.0, 0.08), Stroke::new(1.2, th.line.0), StrokeKind::Inside);
    } else {
        logo(ui, at(vec2(0.0, -0.26)), 0.11 * s);
    }
    let mut click = None;
    for b in BUTTONS {
        let (o, z) = spot(b, look);
        let r = Rect::from_center_size(at(o), z * s);
        let resp = ui.interact(r.expand(2.0), key.with(("plan", b as u8)), if active { Sense::click() } else { Sense::hover() });
        let h = if active { hover_t(ui, &resp) } else { 0.0 };
        let k = lit(b).max(0.35 * h);
        let edge = Stroke::new(1.5, mix(mix(th.line.0, ink, 0.5), th.primary.0, k.max(if used & b.bit() != 0 { 0.7 } else { 0.0 })));
        let on_top = if k > 0.5 { Theme::on(own(b, look).unwrap_or(th.primary.0)) } else { ink };
        match b {
            L1 | R1 | L2 | R2 => {}
            L3 | R3 => {
                p.circle(r.center(), r.width() / 2.0, mix(th.bg.0, th.panel.0, 0.3), Stroke::new(1.2, th.line.0));
                p.circle(r.center(), r.width() * 0.36, fill(b, k), edge);
                p.text(r.center(), Align2::CENTER_CENTER, b.name(look), FontId::new(11.5, semi()), on_top);
            }
            South | East | West | North => {
                p.circle(r.center(), r.width() / 2.0 + 1.5, fill(b, k), edge);
                sign(&p, r.center(), r.width() * 0.46, b, look, if k > 0.5 { on_top } else { own(b, look).map_or(ink, |c| if th.dark { c } else { mix(c, th.text.0, 0.4) }) });
            }
            Up | Down | Left | Right => {
                p.rect(r, 4, fill(b, k), edge, StrokeKind::Inside);
                sign(&p, r.center(), r.width() * 0.42, b, look, on_top);
            }
            View | Menu => {
                p.rect(r, CornerRadius::same(if ps { 5 } else { (r.width() / 2.0) as u8 }), fill(b, k), edge, StrokeKind::Inside);
                if !ps {
                    sign(&p, r.center(), r.width() * 0.42, b, look, on_top);
                }
            }
        }
        let name = b.name(look);
        label_for(&resp, name);
        let resp = if active { resp.on_hover_cursor(CursorIcon::PointingHand) } else { resp };
        if resp.on_hover_text(name).clicked() {
            click = Some(b);
        }
    }
    click
}

pub fn page(app: &mut App, ui: &mut Ui, th: &Theme) {
    app.pad_page = Some(std::time::Instant::now());
    let (held, kind) = app.pad.as_ref().map_or((0, 0), |p| (p.live.held.load(Relaxed), p.live.kind.load(Relaxed)));
    let mut save = toggle(ui, th, &mut app.cfg.pad.on, "Commander la musique à la manette");
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        save |= segmented(ui, th, &mut app.cfg.pad.look, &[(Look::Ps, "PlayStation"), (Look::Xbox, "Xbox")]);
        ui.add_space(8.0);
        let (ic, text, c) = match kind {
            0 => (icon::PLUGS, "Aucune manette branchée", th.text_dim.0),
            1 => (icon::CHECK_CIRCLE, "Manette Xbox ou compatible", th.success.0),
            _ => (icon::CHECK_CIRCLE, "Manette PlayStation", th.success.0),
        };
        ui.label(egui::RichText::new(ic).size(17.0).color(c));
        dim(ui, th, text);
    });
    ui.add_space(8.0);
    let look = app.cfg.pad.look;
    let hovered: Option<Do> = ui.data(|d| d.get_temp(egui::Id::unique("manette-survol")));
    let picked = app.pick.now.map_or(0, |p| p.1);
    let used = app.cfg.pad.binds.iter().fold(0, |a, b| a | b.1);
    let shown = if app.pick.now.is_none() { hovered.map_or(0, |d| app.cfg.pad.get(d)) } else { 0 };
    let click = plan(ui, th, look, held, picked, shown, used, app.pick.now.is_some());
    // La manette parle vite : la page la suit de près.
    if kind != 0 {
        ui.ctx().request_repaint_after_secs(1.0 / 60.0);
    } else {
        ui.ctx().request_repaint_after_secs(0.5);
    }
    let mut done = None;
    if let Some((d, mask, from_pad)) = &mut app.pick.now {
        if let Some(b) = click {
            *mask ^= b.bit();
            *from_pad = false;
        }
        if held != 0 {
            // Tous les boutons tenus ensemble, jusqu'à ce qu'ils soient relâchés.
            *mask = if *from_pad { *mask | held } else { held };
            *from_pad = true;
        } else if *from_pad && *mask != 0 {
            done = Some((*d, *mask));
        }
    }
    ui.add_space(8.0);
    if let Some((d, mask, from_pad)) = app.pick.now {
        let name = ALL.iter().find(|a| a.0 == d).map_or("", |a| a.1);
        ui.label(egui::RichText::new(format!("{name} : appuie sur le ou les boutons que tu veux, puis relâche")).font(FontId::new(15.0, semi())));
        dim(ui, th, "Sans manette sous la main, clique sur les boutons du dessin.");
        ui.horizontal(|ui| {
            if ui.add_enabled_ui(mask != 0 && !from_pad, |ui| button(ui, th, icon::CHECK, "Valider", Kind::Main)).inner.clicked() {
                done = Some((d, mask));
            }
            if button(ui, th, "", "Annuler", Kind::Quiet).clicked() || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                app.pick.now = None;
            }
        });
    } else {
        dim(ui, th, if app.cfg.pad.binds.is_empty() { "Aucun bouton n'est réglé : choisis les tiens. Un seul suffit, ou plusieurs ensemble." } else { "Passe sur une ligne pour voir ses boutons sur le plan." });
    }
    if let Some((d, mask)) = done {
        app.pick.now = None;
        if let Some(lost) = app.cfg.pad.set(d, mask) {
            let name = ALL.iter().find(|a| a.0 == lost).map_or("", |a| a.1);
            app.toast(format!("« {name} » avait ces boutons : elle n'en a plus."), false);
        }
        save = true;
    }
    ui.add_space(8.0);
    let mut over = None;
    for (d, name) in ALL {
        let (row, r) = ui.allocate_exact_size(vec2(ui.available_width(), 46.0), Sense::click());
        let mask = app.cfg.pad.get(d);
        let now = app.pick.now.is_some_and(|p| p.0 == d);
        let inside = ui.rect_contains_pointer(row);
        if inside {
            over = Some(d);
        }
        let h = ui.ctx().animate_bool_responsive(r.id.with("survol"), inside || r.has_focus());
        let p = ui.painter().clone();
        p.rect_filled(row, th.rad(), if now { th.selected.0 } else { th.hover.0.gamma_multiply(0.7 * h) });
        p.text(pos2(row.left() + 22.0, row.center().y), Align2::CENTER_CENTER, action_icon(d), FontId::proportional(18.0), if mask != 0 { th.primary.0 } else { th.text_dim.0 });
        line(ui, Rect::from_min_max(pos2(row.left() + 44.0, row.top()), pos2(row.left() + 270.0, row.bottom())), name, FontId::proportional(14.5), th.text.0);
        let mut x = row.left() + 280.0;
        for (n, b) in BUTTONS.into_iter().filter(|b| mask & b.bit() != 0).enumerate() {
            if n > 0 {
                p.text(pos2(x + 1.0, row.center().y), Align2::CENTER_CENTER, "+", FontId::proportional(13.0), th.text_dim.0);
                x += 9.0;
            }
            x += chip(&p, pos2(x, row.center().y), b, look, th) + 5.0;
        }
        if mask == 0 && !now {
            p.text(pos2(x, row.center().y), Align2::LEFT_CENTER, "Choisir…", FontId::proportional(13.5), mix(th.text_dim.0, th.primary.0, h));
        } else if now {
            p.text(pos2(x, row.center().y), Align2::LEFT_CENTER, "…", FontId::new(16.0, semi()), th.primary.0);
        }
        focus_ring(ui, &r, row, th.rad(), th);
        label_for(&r, name);
        if mask != 0 && h > 0.0 {
            let b = Rect::from_center_size(pos2(row.right() - 20.0, row.center().y), Vec2::splat(28.0));
            let del = ui.interact(b, r.id.with("retirer"), Sense::click()).on_hover_cursor(CursorIcon::PointingHand).on_hover_text("Ne plus utiliser de bouton");
            p.text(b.center(), Align2::CENTER_CENTER, icon::X, FontId::proportional(15.0), mix(th.text_dim.0, th.error.0, hover_t(ui, &del)).gamma_multiply(h));
            label_for(&del, "Ne plus utiliser de bouton");
            if del.clicked() {
                app.cfg.pad.set(d, 0);
                save = true;
                continue;
            }
        }
        if r.on_hover_cursor(CursorIcon::PointingHand).clicked() {
            app.pick.now = Some((d, 0, false));
            app.cfg.pad.on = true;
        }
    }
    ui.data_mut(|m| match over { Some(d) => { m.insert_temp(egui::Id::unique("manette-survol"), d); } None => m.remove::<Do>(egui::Id::unique("manette-survol")) });
    ui.add_space(4.0);
    dim(ui, th, "Ça marche aussi pendant un jeu, sans quitter ta partie. Le jeu reçoit quand même les boutons : choisis des combinaisons qu'il n'utilise pas.");
    if save {
        app.acts.push(Action::SaveConfig);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn les_boutons_ne_se_touchent_pas() {
        for look in [Look::Ps, Look::Xbox] {
            let r = |b: Button| { let (c, z) = spot(b, look); Rect::from_center_size(c.to_pos2(), z) };
            for (i, a) in BUTTONS.iter().enumerate() {
                for b in &BUTTONS[i + 1..] {
                    let (x, y) = (r(*a), r(*b));
                    // Croix et façade : ronds ou en croix, leurs coins peuvent se croiser.
                    assert!(!x.shrink(0.016).intersects(y.shrink(0.016)), "{look:?} : {a:?} et {b:?}");
                }
                assert!(!a.name(look).is_empty());
            }
        }
        assert_eq!(BUTTONS.iter().fold(0, |m, b| m | b.bit()), 0xffff);
    }
}
