//! Barre de titre dessinée par Waves : à part, fondue dans la recherche ou cachée, avec des ronds de couleur
//! ou les symboles de Windows.
//! Hauteur et place des boutons sont celles de Windows, pour que rien ne bouge en dessous.
use super::*;
use crate::app::App;
use crate::config::{BarButtons, BarPlace};
use eframe::egui::{ResizeDirection, ViewportCommand};

/// Hauteurs mesurées sur Windows 11, fenêtre normale puis agrandie.
const TALL: f32 = 31.0;
const TALL_MAX: f32 = 23.0;
/// Largeur d'un bouton : on clique dans toute la case, pas seulement sur le rond.
const CELL: f32 = 47.0;
/// Ronds à gauche : plus serrés.
const CELL_LEFT: f32 = 22.0;
const DOT: f32 = 6.5;
const EDGE: f32 = 5.0;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Dot {
    Minimize,
    Maximize,
    Close,
}
/// À droite : fermer au coin, puis agrandir, puis réduire. À gauche : fermer, réduire, agrandir, plus serrés.
pub fn cell(bar: Rect, d: Dot, unit: f32, style: BarButtons) -> Rect {
    if style == BarButtons::DotsLeft {
        let n = match d { Dot::Close => 0.0, Dot::Minimize => 1.0, Dot::Maximize => 2.0 };
        let left = bar.left() + (6.0 + n * CELL_LEFT) * unit;
        return Rect::from_min_max(pos2(left, bar.top()), pos2(left + CELL_LEFT * unit, bar.bottom()));
    }
    let n = match d { Dot::Close => 0.0, Dot::Maximize => 1.0, Dot::Minimize => 2.0 };
    let right = bar.right() - n * CELL * unit;
    Rect::from_min_max(pos2(right - CELL * unit, bar.top()), pos2(right, bar.bottom()))
}
/// Place que prennent les trois boutons, à gauche puis à droite.
pub fn room(style: BarButtons, unit: f32) -> (f32, f32) {
    if style == BarButtons::DotsLeft { ((6.0 + 3.0 * CELL_LEFT) * unit, 0.0) } else { (0.0, 3.0 * CELL * unit) }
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

/// La barre garde la taille de celle de Windows, quel que soit le zoom de l'app.
fn unit(ctx: &egui::Context) -> f32 {
    1.0 / ctx.zoom_factor()
}
fn big(ctx: &egui::Context) -> bool {
    ctx.input(|i| i.viewport().maximized.unwrap_or(false))
}
fn dark(th: &Theme) -> Color32 {
    if th.dark { mix(th.bg.0, Color32::BLACK, 0.6) } else { mix(th.bg.0, th.text.0, 0.16) }
}
/// Réglage appliqué : sans la recherche où se fondre, comme à la connexion, la barre reste à part.
pub fn place(app: &App) -> BarPlace {
    let inside = matches!(app.session, crate::app::Session::In) && app.cfg.layout.search == crate::layout::Side::Top;
    if app.cfg.bar.place == BarPlace::Merged && !inside { BarPlace::Above } else { app.cfg.bar.place }
}

/// À dessiner avant le reste de la fenêtre. `background` remplit l'espace restant.
pub fn show(app: &mut App, root: &mut Ui, background: impl Fn(&App, &Ui)) {
    let (th, unit) = (app.th.clone(), unit(root.ctx()));
    let tall = if big(root.ctx()) { TALL_MAX } else { TALL } * unit;
    if place(app) != BarPlace::Above {
        background(app, root);
        return;
    }
    let themed = app.cfg.bar.themed;
    if themed {
        // Le fond passe aussi derrière la barre.
        background(app, root);
    }
    let ground = if themed { Color32::TRANSPARENT } else { dark(&th) };
    egui::Panel::top("titre").show_separator_line(false).exact_size(tall).frame(egui::Frame::NONE.fill(ground)).show(root, |ui| {
        let bar = ui.max_rect();
        grip(app, ui, bar);
        full(app, ui, &th, bar, if themed { mix(th.topbar.0, th.bg.0, 0.5) } else { ground });
    });
    if !themed {
        background(app, root);
    }
}
/// Logo, nom et boutons, sur toute la largeur.
fn full(app: &mut App, ui: &mut Ui, th: &Theme, bar: Rect, ground: Color32) {
    let (unit, style) = (unit(ui.ctx()), app.cfg.bar.buttons);
    let (x, y) = (bar.left() + room(style, unit).0, bar.center().y);
    logo(ui, pos2(x + 16.0 * unit, y), 16.0 * unit);
    let ink = if ui.input(|i| i.focused) { th.text.0 } else { th.text_dim.0 };
    ui.painter().text(pos2(x + 30.0 * unit, y), Align2::LEFT_CENTER, "Waves", FontId::proportional(12.0 * unit), ink);
    buttons(app, ui, th, bar, ground);
}
/// Surface qui déplace la fenêtre ; un double-clic l'agrandit. À poser avant ce qui se trouve dessus.
pub fn grip(app: &mut App, ui: &Ui, rect: Rect) {
    let back = ui.interact(rect, ui.scope_id().with("barre"), Sense::click_and_drag());
    if back.double_clicked() {
        app.enlarge(ui.ctx(), !big(ui.ctx()));
    } else if back.drag_started_by(egui::PointerButton::Primary) {
        // Windows prend la main : il gère aussi l'ancrage aux bords de l'écran.
        app.let_grow(ui.ctx());
        ui.ctx().send_viewport_cmd(ViewportCommand::StartDrag);
    }
}
/// Boutons fondus dans la barre de recherche. `bar` : toute sa hauteur, jusqu'aux bords de la fenêtre.
pub fn merged(app: &mut App, ui: &mut Ui, bar: Rect) {
    let th = app.th.clone();
    // Ceux de Windows restent collés au coin ; les ronds s'alignent sur la recherche.
    let bar = if app.cfg.bar.buttons == BarButtons::Windows { Rect::from_min_max(bar.min, pos2(bar.right(), bar.top() + 34.0 * unit(ui.ctx()))) } else { bar };
    let ground = mix(th.topbar.0, th.bg.0, 0.5);
    buttons(app, ui, &th, bar, ground);
}
/// Place à laisser aux boutons fondus, à gauche puis à droite.
pub fn merged_room(app: &App, ctx: &egui::Context) -> (f32, f32) {
    if place(app) == BarPlace::Merged { room(app.cfg.bar.buttons, unit(ctx)) } else { (0.0, 0.0) }
}

/// Barre cachée, qui descend quand la souris touche le haut ; puis les bords, pour changer la taille.
pub fn over(app: &mut App, root: &mut Ui) {
    let ctx = root.ctx().clone();
    let (unit, window) = (unit(&ctx), ctx.viewport_rect());
    let tall = TALL * unit;
    let bar = Rect::from_min_size(window.min, vec2(window.width(), tall));
    if place(app) == BarPlace::Hidden && app.scene.shown() <= 0.0 {
        let id = egui::Id::unique("barre-cachee");
        let (at, down, now) = ctx.input(|i| (i.pointer.latest_pos(), i.pointer.any_down(), i.time));
        let (open, seen): (bool, f64) = ctx.data(|d| d.get_temp(id)).unwrap_or((false, 0.0));
        let near = at.is_some_and(|p| window.contains(p) && p.y - window.top() <= if open { tall + 6.0 * unit } else { 4.0 * unit });
        // Un titre ou un curseur tenu près du bord ne doit pas la faire descendre.
        let near = near && (open || !down);
        let seen = if near { now } else { seen };
        let show = near || (open && now - seen < 0.35);
        ctx.data_mut(|d| d.insert_temp(id, (show, seen)));
        if show && !near {
            ctx.request_repaint_after_secs(0.1);
        }
        let k = passage::ease(ctx.animate_bool_with_time(id.with("ouverte"), show, 0.18 * app.th.animation));
        if k > 0.0 {
            let th = app.th.clone();
            let ground = if app.cfg.bar.themed { th.card.0 } else { dark(&th) };
            let place = bar.translate(vec2(0.0, -tall * (1.0 - k)));
            egui::Area::new(id).order(egui::Order::Foreground).fixed_pos(place.min).constrain(false).show(&ctx, |ui| {
                let (r, _) = ui.allocate_exact_size(place.size(), Sense::hover());
                ui.painter().add(egui::Shadow { offset: [0, 4], blur: 16, spread: 0, color: Color32::from_black_alpha(110) }.as_shape(r, 0));
                ui.painter().rect_filled(r, 0, ground);
                grip(app, ui, r);
                full(app, ui, &th, r, ground);
            });
        }
    }
    edges(app, &ctx, unit, window, cell(bar, Dot::Close, unit, app.cfg.bar.buttons));
}
fn edges(app: &App, ctx: &egui::Context, unit: f32, window: Rect, close: Rect) {
    if big(ctx) || app.scene.window {
        return;
    }
    let Some(p) = ctx.input(|i| i.pointer.latest_pos()) else { return };
    let Some(d) = edge(window, p, EDGE * unit) else { return };
    let (down, pressed) = ctx.input(|i| (i.pointer.any_down(), i.pointer.primary_pressed()));
    use ResizeDirection::*;
    // Pendant un autre geste (volume, titre déplacé), le bord ne doit pas prendre la main.
    if !down || pressed {
        ctx.set_cursor_icon(match d {
            North | South => CursorIcon::ResizeVertical,
            East | West => CursorIcon::ResizeHorizontal,
            NorthWest | SouthEast => CursorIcon::ResizeNwSe,
            NorthEast | SouthWest => CursorIcon::ResizeNeSw,
        });
    }
    // Le coin en haut à droite reste au bouton Fermer.
    if pressed && !close.contains(p) {
        ctx.send_viewport_cmd(ViewportCommand::BeginResize(d));
    }
}

/// Réduire, agrandir et fermer, dans le style choisi. `ground` : la couleur derrière eux.
fn buttons(app: &mut App, ui: &mut Ui, th: &Theme, bar: Rect, ground: Color32) {
    let (unit, big, active, style) = (unit(ui.ctx()), big(ui.ctx()), ui.input(|i| i.focused), app.cfg.bar.buttons);
    let all = [Dot::Minimize, Dot::Maximize, Dot::Close].map(|d| cell(bar, d, unit, style)).into_iter().fold(Rect::NOTHING, Rect::union);
    let over = ui.rect_contains_pointer(all);
    let k = ui.ctx().animate_bool_responsive(ui.scope_id().with("symboles"), over);
    for d in [Dot::Minimize, Dot::Maximize, Dot::Close] {
        let at = cell(bar, d, unit, style);
        let r = ui.interact(at, ui.scope_id().with(format!("{d:?}")), Sense::click());
        let (color, tip) = match d {
            Dot::Minimize => (Color32::from_rgb(0xf0, 0xb4, 0x4c), "Réduire"),
            Dot::Maximize if big => (Color32::from_rgb(0x45, 0xc4, 0x8b), "Rétablir"),
            Dot::Maximize => (Color32::from_rgb(0x45, 0xc4, 0x8b), "Agrandir"),
            Dot::Close => (Color32::from_rgb(0xee, 0x5d, 0x6c), "Fermer"),
        };
        let h = hover_t(ui, &r);
        let press = ui.ctx().animate_bool(r.id.with("presse"), r.is_pointer_button_down_on());
        let c = at.center();
        if style == BarButtons::Windows {
            // Comme dans Windows : une case qui s'éclaire, rouge pour fermer.
            let fill = if d == Dot::Close { Color32::from_rgb(0xc4, 0x2b, 0x1c) } else { th.text.0.gamma_multiply(0.14) };
            ui.painter().rect_filled(at, 0, fill.gamma_multiply(h * (1.0 - 0.3 * press)));
            let ink = if active || over { th.text.0 } else { th.text_dim.0 };
            symbol(ui, d, big, c, 4.6 * unit, if d == Dot::Close { mix(ink, Color32::WHITE, h) } else { ink }, unit * 0.85);
            focus_ring(ui, &r, at.shrink(4.0 * unit), CornerRadius::same(4), th);
        } else {
            // Fenêtre inactive : les ronds se retirent, et reviennent sous la souris.
            let color = if active || over { color } else { mix(ground, th.text_dim.0, 0.45) };
            let size = DOT * unit * (1.0 + 0.12 * h - 0.14 * press);
            ui.painter().circle_filled(c, size, mix(color, Color32::WHITE, 0.16 * h));
            symbol(ui, d, big, c, 2.5 * unit, mix(color, Color32::BLACK, 0.68).gamma_multiply(k), unit);
            focus_ring(ui, &r, Rect::from_center_size(c, Vec2::splat(size * 2.0)), CornerRadius::same(255), th);
        }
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
            assert!((cell(bar, d, 1.0, BarButtons::Dots).center().x - x).abs() <= 2.0, "{d:?}");
        }
        for style in [BarButtons::Dots, BarButtons::Windows] {
            assert!(cell(bar, Dot::Close, 1.0, style).contains(pos2(1240.0, 0.0)), "le coin de l'écran doit fermer");
        }
        // Dans chaque style, les boutons tiennent dans la place réservée, sans se chevaucher.
        for style in [BarButtons::Dots, BarButtons::DotsLeft, BarButtons::Windows] {
            let (left, right) = room(style, 1.0);
            let all = [Dot::Close, Dot::Minimize, Dot::Maximize].map(|d| cell(bar, d, 1.0, style));
            for (i, a) in all.iter().enumerate() {
                assert!(a.right() <= left || a.left() >= bar.right() - right, "{style:?}");
                assert!(all[i + 1..].iter().all(|b| a.intersect(*b).width() <= 0.01), "{style:?}");
            }
        }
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
