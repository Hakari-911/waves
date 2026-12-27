//! Barre de titre dessinée par Waves : plus sombre que celle de Windows, avec trois ronds de couleur.
//! Hauteur et place des boutons sont celles de Windows, pour que rien ne bouge en dessous.
use super::*;
use crate::app::App;
use eframe::egui::{ResizeDirection, ViewportCommand};

/// Hauteurs mesurées sur Windows 11, fenêtre normale puis agrandie.
const TALL: f32 = 31.0;
const TALL_MAX: f32 = 23.0;
/// Largeur d'un bouton : on clique dans toute la case, pas seulement sur le rond.
const CELL: f32 = 47.0;
const DOT: f32 = 6.5;
const EDGE: f32 = 5.0;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Dot {
    Minimize,
    Maximize,
    Close,
}
/// De droite à gauche : fermer, agrandir, réduire, comme avant.
pub fn cell(bar: Rect, d: Dot, unit: f32) -> Rect {
    let n = match d { Dot::Close => 0.0, Dot::Maximize => 1.0, Dot::Minimize => 2.0 };
    let right = bar.right() - n * CELL * unit;
    Rect::from_min_max(pos2(right - CELL * unit, bar.top()), pos2(right, bar.bottom()))
}
/// Bord ou coin sous la souris, pour redimensionner.
pub fn edge(r: Rect, p: egui::Pos2, size: f32) -> Option<ResizeDirection> {
    if !r.contains(p) {
        return None;
    }
    // Les coins sont plus larges que les bords : plus faciles à attraper.
    let near = |d: f32, wide: bool| d <= if wide { size * 2.5 } else { size };
    let (l, ri, t, b) = (p.x - r.left(), r.right() - p.x, p.y - r.top(), r.bottom() - p.y);
    let touching = l <= size || ri <= size || t <= size || b <= size;
    if !touching {
        return None;
    }
    use ResizeDirection::*;
    Some(match (near(t, true), near(b, true), near(l, true), near(ri, true)) {
        (true, _, true, _) => NorthWest,
        (true, _, _, true) => NorthEast,
        (_, true, true, _) => SouthWest,
        (_, true, _, true) => SouthEast,
        _ if t <= size => North,
        _ if b <= size => South,
        _ if l <= size => West,
        _ => East,
    })
}

pub fn show(app: &mut App, root: &mut Ui) {
    let th = app.th.clone();
    // La barre garde la taille de celle de Windows, quel que soit le zoom de l'app.
    let unit = 1.0 / root.ctx().zoom_factor();
    let (big, active) = root.input(|i| (i.viewport().maximized.unwrap_or(false), i.focused));
    let tall = if big { TALL_MAX } else { TALL } * unit;
    let dark = if th.dark { mix(th.bg.0, Color32::BLACK, 0.6) } else { mix(th.bg.0, th.text.0, 0.16) };
    let bar = egui::Panel::top("titre").show_separator_line(false).exact_size(tall).frame(egui::Frame::NONE.fill(dark)).show(root, |ui| {
        let bar = ui.max_rect();
        let back = ui.interact(bar, ui.scope_id().with("barre"), Sense::click_and_drag());
        if back.double_clicked() {
            app.enlarge(ui.ctx(), !big);
        } else if back.drag_started_by(egui::PointerButton::Primary) {
            // Windows prend la main : il gère aussi l'ancrage aux bords de l'écran.
            app.let_grow(ui.ctx());
            ui.ctx().send_viewport_cmd(ViewportCommand::StartDrag);
        }
        let y = bar.center().y;
        logo(ui, pos2(bar.left() + 16.0 * unit, y), 16.0 * unit);
        let ink = if active { th.text.0 } else { th.text_dim.0 };
        ui.painter().text(pos2(bar.left() + 30.0 * unit, y), Align2::LEFT_CENTER, "Waves", FontId::proportional(12.0 * unit), ink);

        let all = cell(bar, Dot::Minimize, unit).union(cell(bar, Dot::Close, unit));
        let over = ui.rect_contains_pointer(all);
        let k = ui.ctx().animate_bool_responsive(ui.scope_id().with("symboles"), over);
        for d in [Dot::Minimize, Dot::Maximize, Dot::Close] {
            let at = cell(bar, d, unit);
            let r = ui.interact(at, ui.scope_id().with(format!("{d:?}")), Sense::click());
            let (color, tip) = match d {
                Dot::Minimize => (Color32::from_rgb(0xf0, 0xb4, 0x4c), "Réduire"),
                Dot::Maximize if big => (Color32::from_rgb(0x45, 0xc4, 0x8b), "Rétablir"),
                Dot::Maximize => (Color32::from_rgb(0x45, 0xc4, 0x8b), "Agrandir"),
                Dot::Close => (Color32::from_rgb(0xee, 0x5d, 0x6c), "Fermer"),
            };
            // Fenêtre inactive : les ronds se retirent, et reviennent sous la souris.
            let color = if active || over { color } else { mix(dark, th.text_dim.0, 0.45) };
            let h = hover_t(ui, &r);
            let press = ui.ctx().animate_bool(r.id.with("presse"), r.is_pointer_button_down_on());
            let (c, size) = (at.center(), DOT * unit * (1.0 + 0.12 * h - 0.14 * press));
            ui.painter().circle_filled(c, size, mix(color, Color32::WHITE, 0.16 * h));
            symbol(ui, d, big, c, 2.5 * unit, mix(color, Color32::BLACK, 0.68).gamma_multiply(k), unit);
            focus_ring(ui, &r, Rect::from_center_size(c, Vec2::splat(size * 2.0)), CornerRadius::same(255), &th);
            label_for(&r, tip);
            if d == Dot::Minimize && r.hovered() {
                // Une image récente de la fenêtre, pour l'animation vers le mini-lecteur.
                app.leaving_soon = true;
            }
            if r.on_hover_text(tip).clicked() {
                match d {
                    Dot::Minimize => ui.ctx().send_viewport_cmd(ViewportCommand::Minimized(true)),
                    Dot::Maximize => app.enlarge(ui.ctx(), !big),
                    Dot::Close => ui.ctx().send_viewport_cmd(ViewportCommand::Close),
                }
            }
        }
        bar
    });
    if !big && !app.scene.window {
        let window = root.ctx().viewport_rect();
        if let Some(d) = root.input(|i| i.pointer.latest_pos()).and_then(|p| edge(window, p, EDGE * unit)) {
            use ResizeDirection::*;
            // Pendant un autre geste (volume, titre déplacé), le bord ne doit pas prendre la main.
            if !root.input(|i| i.pointer.any_down()) || root.input(|i| i.pointer.primary_pressed()) {
                root.ctx().set_cursor_icon(match d {
                    North | South => CursorIcon::ResizeVertical,
                    East | West => CursorIcon::ResizeHorizontal,
                    NorthWest | SouthEast => CursorIcon::ResizeNwSe,
                    NorthEast | SouthWest => CursorIcon::ResizeNeSw,
                });
            }
            // Le coin en haut à droite reste au bouton Fermer.
            let on_close = cell(bar.inner, Dot::Close, unit).contains(root.input(|i| i.pointer.latest_pos()).unwrap_or_default());
            if root.input(|i| i.pointer.primary_pressed()) && !on_close {
                root.ctx().send_viewport_cmd(ViewportCommand::BeginResize(d));
            }
        }
    }
}

fn symbol(ui: &Ui, d: Dot, big: bool, c: egui::Pos2, s: f32, color: Color32, unit: f32) {
    let (p, line) = (ui.painter(), Stroke::new(1.3 * unit, color));
    match d {
        Dot::Minimize => { p.line_segment([c - vec2(s, 0.0), c + vec2(s, 0.0)], line); }
        Dot::Close => {
            p.line_segment([c - vec2(s, s) * 0.85, c + vec2(s, s) * 0.85], line);
            p.line_segment([c + vec2(-s, s) * 0.85, c + vec2(s, -s) * 0.85], line);
        }
        // Un carré plein pour agrandir, un carré plus petit pour rétablir.
        Dot::Maximize => { p.rect_stroke(Rect::from_center_size(c, Vec2::splat(s * if big { 1.3 } else { 1.8 })), 1, line, StrokeKind::Middle); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn boutons_a_la_place_de_ceux_de_windows() {
        let bar = Rect::from_min_size(pos2(0.0, 0.0), vec2(1240.0, TALL));
        // Centres mesurés sur la barre de Windows, à 2 px près.
        for (d, x) in [(Dot::Close, 1217.0), (Dot::Maximize, 1170.0), (Dot::Minimize, 1124.0)] {
            assert!((cell(bar, d, 1.0).center().x - x).abs() <= 2.0, "{d:?}");
        }
        assert!(cell(bar, Dot::Close, 1.0).contains(pos2(1240.0, 0.0)), "le coin de l'écran doit fermer");
    }
    #[test]
    fn bords_et_coins() {
        let r = Rect::from_min_size(pos2(0.0, 0.0), vec2(1000.0, 700.0));
        use ResizeDirection::*;
        for (p, d) in [((2.0, 350.0), Some(West)), ((998.0, 350.0), Some(East)), ((500.0, 1.0), Some(North)), ((500.0, 699.0), Some(South)), ((3.0, 8.0), Some(NorthWest)), ((995.0, 692.0), Some(SouthEast)), ((500.0, 350.0), None), ((9.0, 9.0), None), ((1200.0, 10.0), None)] {
            assert_eq!(edge(r, pos2(p.0, p.1), EDGE), d, "{p:?}");
        }
    }
}
