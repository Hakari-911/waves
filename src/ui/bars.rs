//! La barre d'avancement : six dessins au choix, les mêmes gestes pour tous.
use super::*;
use crate::app::App;
use serde::{Deserialize, Serialize};
use std::f32::consts::{PI, TAU};

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug, Default)]
pub enum Style {
    #[default]
    Wave,
    Groove,
    Neon,
    Sound,
    Pearls,
    Reels,
}
#[rustfmt::skip]
pub const ALL: [(Style, &str, &str); 6] = [
    (Style::Wave, "Vague", "Elle ondule comme le logo"),
    (Style::Groove, "Sillon", "La tête de lecture suit les sillons"),
    (Style::Neon, "Néon", "Un tube de lumière qui respire"),
    (Style::Sound, "Barres de son", "Elles sautent autour du moment joué"),
    (Style::Pearls, "Perles", "Une perle pour chaque petit moment"),
    (Style::Reels, "Bobines", "La bande passe d'une bobine à l'autre"),
];
/// Où en est la barre au moment de la dessiner.
struct Pose {
    rect: Rect,
    /// Le moment joué, et celui que montre la souris.
    x: f32,
    pointed: Option<f32>,
    /// Survol, et musique qui joue : de 0 à 1, en douceur.
    hover: f32,
    live: f32,
    /// Secondes de lecture depuis que la barre existe.
    time: f32,
}
impl Pose {
    fn y(&self) -> f32 {
        self.rect.center().y
    }
    /// Couleur de la partie jouée, à cette place.
    fn ink(&self, th: &Theme, x: f32) -> Color32 {
        mix(th.secondary.0, th.primary.0, ((x - self.rect.left()) / (self.x - self.rect.left()).max(1.0)).clamp(0.0, 1.0))
    }
    /// Couleur de ce qui reste, un peu plus vive jusqu'à la souris.
    fn rest(&self, th: &Theme, x: f32) -> Color32 {
        mix(th.selected.0, th.primary.0, if self.pointed.is_some_and(|p| x <= p) { 0.55 * self.hover } else { 0.0 })
    }
    /// La ligne droite de ce qui reste, à partir de `from`.
    fn rail(&self, ui: &Ui, th: &Theme, from: f32, y: f32, w: f32) {
        if from < self.rect.right() {
            ui.painter().hline(from..=self.rect.right(), y, Stroke::new(w, th.selected.0));
            if let Some(p) = self.pointed.filter(|p| *p > from) {
                ui.painter().hline(from..=p, y, Stroke::new(w, self.rest(th, p)));
            }
        }
    }
}

/// La barre, avec ses gestes. `always` la laisse avancer même quand une autre fenêtre est active.
#[allow(clippy::too_many_arguments)]
pub fn show(ui: &mut Ui, th: &Theme, style: Style, value: f32, width: f32, playing: bool, total_ms: u64, always: bool) -> (Option<f32>, bool) {
    let d = drag_value(ui, "avancement", value, vec2(width, 24.0), "Avancement");
    let ctx = ui.ctx().clone();
    let hover = ctx.animate_bool_responsive(d.r.id.with("survol"), d.r.hovered() || d.held);
    // Après un saut, le curseur glisse jusqu'à sa place ; sous la souris, il la suit exactement.
    let (id, target) = (d.r.id.with("place"), d.shown * d.rect.width());
    if d.held {
        fx::put(&ctx, id, target);
    }
    let x = d.rect.left() + fx::glide(&ctx, id, target, 16.0);
    let pointed = d.r.hover_pos().filter(|_| total_ms > 0).map(|p| p.x.clamp(d.rect.left(), d.rect.right()));
    let moving = playing && !d.held && th.animation > 0.0;
    // Le dessin s'arrête où il est quand la musique s'arrête.
    let key = d.r.id.with("temps");
    let mut time = ui.data(|d| d.get_temp::<f32>(key)).unwrap_or(0.0);
    if moving {
        time += ui.input(|i| i.stable_dt).min(0.1);
        ui.data_mut(|d| d.insert_temp(key, time));
        if always || ui.input(|i| i.focused) {
            ctx.request_repaint_after_secs(1.0 / 30.0);
        }
    }
    let live = ctx.animate_bool_with_time(d.r.id.with("vague"), playing, 0.35 * th.animation);
    draw(ui, th, style, &Pose { rect: d.rect, x, pointed, hover, live, time });

    if let Some(px) = pointed.or(d.held.then_some(x)).filter(|_| hover > 0.0 && total_ms > 0) {
        let ms = ((px - d.rect.left()) / d.rect.width() * total_ms as f32) as u64;
        let mut p = ctx.layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::unique("moment")));
        p.set_opacity(hover);
        let g = p.layout_no_wrap(clock(ms), FontId::new(12.5, semi()), th.text.0);
        let b = Rect::from_center_size(pos2(px, d.rect.center().y - 25.0), g.size() + vec2(16.0, 8.0));
        p.rect(b, th.rad_small(), th.bg.0, Stroke::new(1.0, th.line.0), StrokeKind::Inside);
        p.galley(b.center() - g.size() / 2.0, g, th.text.0);
    }
    (d.live, d.done)
}

fn draw(ui: &Ui, th: &Theme, style: Style, s: &Pose) {
    let (p, y, left, right, x) = (ui.painter(), s.y(), s.rect.left(), s.rect.right(), s.x);
    let knob = |p: &egui::Painter| p.rect_filled(Rect::from_center_size(pos2(x, y), vec2(4.0, 14.0 + 5.0 * s.hover)), 2, th.text.0);
    match style {
        Style::Wave => {
            const LENGTH: f32 = 30.0;
            let gap = 6.0;
            s.rail(ui, th, x + gap, y, 3.0);
            if x + gap < right {
                p.circle_filled(pos2(right, y), 1.5, th.selected.0);
            }
            let end = x - gap;
            if end > left + 1.0 {
                let shift = (s.time * 0.8).fract();
                let steps = ((end - left) / 2.0).ceil().max(1.0) as usize;
                let pts: Vec<_> = (0..=steps)
                    .map(|k| {
                        let px = egui::lerp(left..=end, k as f32 / steps as f32);
                        // Les deux bouts rejoignent la ligne droite.
                        let ease = ((px - left).min(end - px) / 14.0).clamp(0.0, 1.0);
                        pos2(px, y - (((px - left) / LENGTH - shift) * TAU).sin() * 3.6 * s.live * ease)
                    })
                    .collect();
                let (from, to, span) = (th.secondary.0, th.primary.0, (end - left).max(1.0));
                for e in [(pts[0], from), (pts[steps], to)] {
                    p.circle_filled(e.0, 1.75, e.1);
                }
                p.line(pts, egui::epaint::PathStroke::new_uv(3.5, move |_, p| mix(from, to, (p.x - left) / span)));
            }
            knob(p);
        }
        Style::Groove => {
            // Cinq sillons ; ils vibrent juste derrière la pointe.
            for i in 0..5 {
                let gy = y + 2.0 + (i as f32 - 2.0) * 3.4;
                s.rail(ui, th, x, gy, 1.2);
                if x > left + 1.0 {
                    let steps = ((x - left) / 3.0).ceil().max(1.0) as usize;
                    let pts: Vec<_> = (0..=steps)
                        .map(|k| {
                            let px = egui::lerp(left..=x, k as f32 / steps as f32);
                            let near = (1.0 - (x - px) / 90.0).clamp(0.0, 1.0);
                            pos2(px, gy + 1.25 * s.live * near * (px * 0.42 + s.time * 13.0 + i as f32 * 1.4).sin())
                        })
                        .collect();
                    let (from, to, span) = (th.secondary.0, th.primary.0, (x - left).max(1.0));
                    p.line(pts, egui::epaint::PathStroke::new_uv(1.6, move |_, p| mix(from, to, (p.x - left) / span)));
                }
            }
            // La tête de lecture se penche de l'autre côté à la fin, pour ne pas toucher la durée.
            let side = if x + 20.0 > right { -1.0 } else { 1.0 };
            let bob = 0.5 * s.live * (s.time * 9.0).sin() - 1.0 * s.hover;
            let at = |dx: f32, dy: f32| pos2(x + side * dx, y + dy + bob);
            let mut body = vec![at(0.0, 1.0), at(5.0, -11.5), at(17.0, -11.5), at(12.5, -2.5)];
            if side < 0.0 {
                body.reverse();
            }
            p.add(egui::Shape::convex_polygon(body, th.text.0, Stroke::NONE));
            p.circle_filled(pos2(x, y + 2.0), 2.6 + 0.8 * s.hover, th.text.0);
            p.circle_filled(pos2(x, y + 2.0), 1.4 + 0.6 * s.hover, th.primary.0);
        }
        Style::Neon => {
            s.rail(ui, th, x, y, 3.0);
            if x > left + 0.5 {
                let breath = 0.80 + 0.20 * s.live * (s.time * 2.4).sin();
                let tube = |w: f32, c: Color32| p.rect_filled(Rect::from_min_max(pos2(left - w / 2.0, y - w / 2.0), pos2(x + w / 2.0, y + w / 2.0)), CornerRadius::same((w / 2.0).round() as u8), c);
                // La lumière s'étale en couches de plus en plus faibles.
                for (w, a) in [(20.0, 0.055), (15.0, 0.08), (11.0, 0.13), (7.5, 0.30)] {
                    tube(w + 2.0 * s.hover, th.primary.0.gamma_multiply(a * breath));
                }
                tube(4.0, mix(th.primary.0, Color32::WHITE, if th.dark { 0.68 } else { 0.18 }));
            }
            p.circle_filled(pos2(x, y), 5.0 + 1.5 * s.hover, th.primary.0);
            p.circle_filled(pos2(x, y), 3.0 + s.hover, Color32::WHITE);
        }
        Style::Sound => {
            let n = (s.rect.width() / 5.0).floor().max(1.0) as usize;
            let step = s.rect.width() / n as f32;
            for i in 0..n {
                let c = left + step * (i as f32 + 0.5);
                let k = i as f32;
                let base = 0.20 + 0.62 * ((k * 0.61).sin() * (k * 0.23 + 1.0).cos()).abs() + 0.16 * (k * 1.9).sin().abs();
                let near = (1.0 - (c - x).abs() / 46.0).clamp(0.0, 1.0);
                let jump = 0.55 * near * s.live * (0.5 + 0.5 * (s.time * 10.0 + k * 1.7).sin());
                let tall = (3.0 + 17.0 * (base + jump).min(1.05)) * (1.0 + 0.12 * s.hover * near);
                // La barre du moment se remplit peu à peu.
                let done = ((x - (c - step / 2.0)) / step).clamp(0.0, 1.0);
                p.rect_filled(Rect::from_center_size(pos2(c, y), vec2(step * 0.58, tall)), 2, mix(s.rest(th, c), s.ink(th, c), done));
            }
            if s.hover > 0.0 {
                p.vline(x, y - 11.0..=y + 11.0, Stroke::new(2.0, th.text.0.gamma_multiply(s.hover)));
            }
        }
        Style::Pearls => {
            let n = (s.rect.width() / 12.0).floor().clamp(2.0, 90.0) as usize;
            let step = s.rect.width() / n as f32;
            for i in 0..=n {
                let c = left + step * i as f32;
                let near = (1.0 - (c - x).abs() / step).clamp(0.0, 1.0);
                if c <= x {
                    let bob = 1.8 * s.live * (i as f32 * 0.7 - s.time * 4.0).sin();
                    p.circle_filled(pos2(c, y + bob), 3.4 * (1.0 - near), s.ink(th, c));
                } else {
                    p.circle_filled(pos2(c, y), 2.1 * (1.0 - near), s.rest(th, c));
                }
            }
            let r = 6.0 + 1.5 * s.hover + 0.5 * s.live * (s.time * 5.0).sin();
            p.circle_filled(pos2(x, y), r + 3.0, th.primary.0.gamma_multiply(0.28));
            p.circle_filled(pos2(x, y), r, th.text.0);
            p.circle_filled(pos2(x, y), r * 0.45, th.primary.0);
        }
        Style::Reels => {
            let k = ((x - left) / s.rect.width().max(1.0)).clamp(0.0, 1.0);
            let line = y + 9.5;
            p.hline(left + 9.0..=right - 9.0, line, Stroke::new(2.0, th.selected.0));
            s.rail(ui, th, x.max(left + 9.0), line, 2.0);
            p.hline(left + 9.0..=x.max(left + 9.0), line, Stroke::new(2.5, th.primary.0));
            // Celle de gauche se vide dans celle de droite : la même longueur de bande, toujours.
            let size = |part: f32| (5.0f32.powi(2) + (10.5f32.powi(2) - 5.0f32.powi(2)) * part).sqrt();
            for (c, part, tone) in [(left + 9.0, 1.0 - k, th.secondary.0), (right - 9.0, k, th.primary.0)] {
                let r = size(part);
                // Plus elle est petite, plus elle tourne vite.
                let a = s.time * 14.0 / r;
                p.circle_filled(pos2(c, y), 11.0, th.selected.0.gamma_multiply(0.55));
                p.circle_filled(pos2(c, y), r, tone);
                p.circle_filled(pos2(c, y), 4.2, th.text.0);
                for i in 0..3 {
                    let v = Vec2::angled(a + i as f32 * PI / 3.0) * 4.2;
                    p.line_segment([pos2(c, y) - v, pos2(c, y) + v], Stroke::new(1.0, mix(tone, Color32::BLACK, 0.55)));
                }
            }
            let head = Rect::from_center_size(pos2(x, line - 1.5), vec2(9.0 + 2.0 * s.hover, 9.0 + 2.0 * s.hover));
            p.rect(head, 3, th.text.0, Stroke::new(1.5, th.primary.0), StrokeKind::Inside);
        }
    }
}

/// Un exemple qui joue, jusqu'à cette part de sa longueur.
pub fn sample(ui: &Ui, th: &Theme, style: Style, rect: Rect, part: f32, time: f32) {
    draw(ui, th, style, &Pose { rect, x: egui::lerp(rect.left()..=rect.right(), part), pointed: None, hover: 0.0, live: 1.0, time });
}
/// Les six barres à choisir, chacune en train de jouer.
pub fn picker(app: &mut App, ui: &mut Ui, th: &Theme) {
    let (gap, high) = (12.0, 88.0);
    let cols = if ui.available_width() > 460.0 { 2 } else { 1 };
    let w = (ui.available_width() - gap * (cols - 1) as f32) / cols as f32;
    let (all, _) = ui.allocate_exact_size(vec2(ui.available_width(), ALL.len().div_ceil(cols) as f32 * (high + gap) - gap), Sense::hover());
    let time = if th.animation > 0.0 { ui.input(|i| i.time) as f32 } else { 0.0 };
    for (i, (style, name, about)) in ALL.into_iter().enumerate() {
        let r = Rect::from_min_size(all.min + vec2((i % cols) as f32 * (w + gap), (i / cols) as f32 * (high + gap)), vec2(w, high));
        let resp = ui.interact(r, ui.scope_id().with(("barre", i)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
        let (h, on) = (hover_t(ui, &resp), app.cfg.progress == style);
        ui.painter().rect(r, th.rad(), mix(th.card.0, th.hover.0, 0.6 * h), Stroke::new(if on { 2.0 } else { 1.0 }, if on { th.primary.0 } else { mix(th.line.0, th.primary.0, 0.6 * h) }), StrokeKind::Inside);
        let bar = Rect::from_min_size(r.min + vec2(18.0, 14.0), vec2(w - 36.0, 24.0));
        // Sous la souris, l'exemple avance vraiment.
        let part = if h > 0.0 && th.animation > 0.0 { 0.55 + 0.3 * h * (time * 0.6).sin() } else { 0.55 };
        sample(ui, th, style, bar, part, time);
        let y = r.bottom() - 24.0;
        let end = ui.painter().text(pos2(r.left() + 18.0, y), Align2::LEFT_CENTER, name, FontId::new(14.0, semi()), th.text.0).right();
        if on {
            ui.painter().text(pos2(r.right() - 16.0, y), Align2::RIGHT_CENTER, "Choisie", FontId::new(12.0, semi()), if th.dark { th.primary.0 } else { mix(th.primary.0, th.text.0, 0.5) });
        } else {
            line(ui, Rect::from_min_max(pos2(end + 10.0, y - 10.0), pos2(r.right() - 14.0, y + 10.0)), about, FontId::proportional(12.5), th.text_dim.0);
        }
        focus_ring(ui, &resp, r, th.rad(), th);
        label_for(&resp, name);
        if resp.on_hover_text(about).clicked() {
            app.cfg.progress = style;
            app.acts.push(Action::SaveConfig);
        }
    }
    if th.animation > 0.0 && ui.is_rect_visible(all) && ui.input(|i| i.focused) {
        ui.ctx().request_repaint_after_secs(1.0 / 30.0);
    }
}
