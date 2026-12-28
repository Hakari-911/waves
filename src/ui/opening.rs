//! L'ouverture : les deux vagues du logo se dessinent, puis l'eau descend et découvre Waves.
use super::*;
use crate::app::App;
use eframe::egui::{Mesh, Shape};
use std::f32::consts::TAU;
use std::time::Instant;

#[derive(Default)]
pub struct Opening {
    /// À jouer, dès que la fenêtre est vraiment à l'écran.
    pub wanted: bool,
    since: Option<Instant>,
    frames: u8,
}
const DRAW: f32 = 0.95;
const REST: f32 = 0.45;
const FALL: f32 = 0.95;

fn ease(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}
impl Opening {
    pub fn on(&self) -> bool {
        self.wanted || self.since.is_some()
    }
}

pub fn show(app: &mut App, ctx: &egui::Context) {
    let o = &mut app.opening;
    if !o.on() {
        return;
    }
    if app.th.animation <= 0.0 {
        *o = Opening::default();
        return;
    }
    ctx.request_repaint();
    // Les premières images d'une fenêtre sont lentes : elles ne mangent pas l'animation.
    if std::mem::take(&mut o.wanted) {
        (o.frames, o.since) = (0, Some(Instant::now()));
    }
    o.frames = o.frames.saturating_add(1);
    if o.frames < 4 {
        o.since = Some(Instant::now());
    }
    let speed = app.th.animation.clamp(0.5, 1.6);
    let t = o.since.map_or(0.0, |s| s.elapsed().as_secs_f32()) / speed;
    let fall = ((t - DRAW - REST) / FALL).clamp(0.0, 1.0);
    if fall >= 1.0 {
        o.since = None;
        return;
    }
    let th = app.th.clone();
    let all = ctx.viewport_rect();
    let mut skip = false;
    egui::Area::new(egui::Id::unique("ouverture")).order(egui::Order::Tooltip).fixed_pos(all.min).show(ctx, |ui| {
        let r = ui.allocate_rect(all, Sense::click_and_drag());
        skip = r.clicked() || ui.input(|i| i.events.iter().any(|e| matches!(e, egui::Event::Key { pressed: true, .. })));
        let p = ui.painter().clone();
        // Le niveau de l'eau : sa surface ondule, et penche un peu en descendant.
        let e = fall * fall * (3.0 - 2.0 * fall);
        let swell = 34.0 * (fall * 6.0).min(1.0);
        let level = |x: f32, lag: f32| {
            let u = x / all.width().max(1.0);
            let e = (e - lag * (1.0 - e)).max(0.0);
            all.top() - 60.0 + (all.height() + 140.0) * e + swell * ((u * 7.0 + t * 5.0).sin() + 0.5 * (u * 13.0 - t * 7.0).sin()) + 60.0 * (u - 0.5) * (fall * TAU / 2.0).sin()
        };
        let deep = mix(th.bg.0, Color32::BLACK, if th.dark { 0.35 } else { 0.0 });
        for (lag, top, low) in [(0.10, th.secondary.0.gamma_multiply(0.45), th.secondary.0.gamma_multiply(0.25)), (0.05, th.primary.0.gamma_multiply(0.65), th.primary.0.gamma_multiply(0.45)), (0.0, mix(deep, th.primary.0, 0.10), deep)] {
            // Les vagues claires dépassent un peu la surface sombre.
            let mut m = Mesh::default();
            const N: u32 = 70;
            for k in 0..=N {
                let x = all.left() + all.width() * k as f32 / N as f32;
                m.colored_vertex(pos2(x, level(x, lag)), top);
                m.colored_vertex(pos2(x, all.bottom() + 1.0), low);
            }
            for k in 0..N * 2 {
                m.add_triangle(k, k + 1, k + 2);
            }
            p.add(m);
        }
        // Le logo : chaque vague est tracée d'un geste, avec une lueur au bout du trait.
        let size = (all.height().min(all.width()) * 0.24).clamp(110.0, 230.0);
        let sink = vec2(0.0, all.height() * 0.42 * e * e);
        let c = all.center() - vec2(0.0, size * 0.16) + sink;
        let gone = 1.0 - ease(fall * 1.9);
        let born = ease(t / 0.35);
        let sq = Rect::from_center_size(c, Vec2::splat(size * (0.90 + 0.10 * born)));
        p.rect(sq, CornerRadius::same((size * crate::LOGO_ROUND) as u8), Color32::BLACK.gamma_multiply(born * gone), Stroke::new(1.5, Color32::from_white_alpha(40).gamma_multiply(born * gone)), StrokeKind::Inside);
        for i in 0..2 {
            let k = ease((t - 0.16 - 0.20 * i as f32) / (DRAW - 0.36));
            if k <= 0.0 {
                continue;
            }
            // Une fois tracées, elles ondulent encore un peu, puis se posent.
            let live = 0.018 * (1.0 - ease((t - DRAW) / 0.8)) * k;
            let pts: Vec<_> = (0..=56).map(|n| n as f32 / 56.0 * k).map(|u| { let (x, y) = crate::wave_point(i, u); c + vec2(x, y + live * (u * 9.0 - t * 11.0).sin()) * size }).collect();
            let (first, last) = (pts[0], pts[56]);
            let ink = Color32::WHITE.gamma_multiply(gone);
            let w = size * crate::WAVE_THICK;
            p.circle_filled(first, w / 2.0, ink);
            p.circle_filled(last, w / 2.0, ink);
            p.add(Shape::line(pts, Stroke::new(w, ink)));
            if k < 1.0 {
                for (r, a) in [(2.6, 0.10), (1.7, 0.18), (1.1, 0.35)] {
                    p.circle_filled(last, w * r, th.primary.0.gamma_multiply(a * gone));
                }
            }
        }
        // Le nom, lettre par lettre.
        let font = FontId::new((size * 0.24).round(), semi());
        let wide = p.layout_no_wrap("Waves".into(), font.clone(), th.text.0).size().x;
        let mut x = c.x - wide / 2.0;
        for (n, l) in "Waves".chars().enumerate() {
            let k = fx::out((t - 0.62 - 0.06 * n as f32) / 0.45);
            let g = p.layout_no_wrap(l.into(), font.clone(), th.text.0);
            let w = g.size().x;
            p.galley_with_override_text_color(pos2(x, c.y + size * 0.60 + 16.0 * (1.0 - k)), g, th.text.0.gamma_multiply(k * gone));
            x += w;
        }
    });
    if skip && fall <= 0.0 {
        // Un clic ou une touche : l'eau descend tout de suite.
        app.opening.since = Instant::now().checked_sub(std::time::Duration::from_secs_f32((DRAW + REST) * speed));
    }
}
