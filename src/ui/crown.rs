//! Passage de prestige : la fenêtre s'assombrit, l'emblème se forme, et le fond gagné apparaît derrière.
use super::*;
use crate::app::App;

use std::time::Instant;

pub struct Crown {
    pub prestige: u32,
    pub since: Instant,
}
pub fn show(app: &mut App, ctx: &egui::Context) {
    let Some(c) = &app.crown else { return };
    let (p, t) = (c.prestige, c.since.elapsed().as_secs_f32() / app.th.animation.clamp(0.4, 1.6));
    let Some((d, name)) = super::backs::of_prestige(p) else { app.crown = None; return };
    let th = app.th.clone();
    let (all, color) = (ctx.viewport_rect(), super::feats::prestige_color(p));
    let (mut close, mut take) = (false, false);
    egui::Area::new(egui::Id::unique("prestige")).order(egui::Order::Foreground).fixed_pos(all.min).show(ctx, |ui| {
        ui.allocate_rect(all, Sense::click_and_drag());
        ui.painter().rect_filled(all, 0, Color32::from_black_alpha((235.0 * (t * 3.0).min(1.0)) as u8));
        let seen = ((t - 1.1) / 1.4).clamp(0.0, 1.0);
        if seen > 0.0 {
            ui.scope(|ui| {
                ui.multiply_opacity(fx::out(seen));
                super::decor::plain(ui, &th, d, all, &app.cfg.back.mix);
            });
        }
        let mid = all.center() - vec2(0.0, 70.0);
        // Des rais de lumière tournent derrière l'emblème.
        let k = fx::out(t / 0.9);
        for i in 0..14 {
            let a = i as f32 * std::f32::consts::TAU / 14.0 + t * 0.12;
            let (u, w) = (Vec2::angled(a), 0.055);
            let far = 330.0 * k * (1.0 + 0.10 * (t * 1.3 + i as f32).sin());
            let mut m = egui::Mesh::default();
            m.colored_vertex(mid, super::decor::beam(color, 0.34 * k));
            m.colored_vertex(mid + Vec2::angled(a - w) * far, super::decor::beam(color, 0.0));
            m.colored_vertex(mid + u * far, super::decor::beam(color, 0.0));
            m.colored_vertex(mid + Vec2::angled(a + w) * far, super::decor::beam(color, 0.0));
            m.add_triangle(0, 1, 2);
            m.add_triangle(0, 2, 3);
            ui.painter().add(m);
        }
        super::feats::emblem(ui, mid, 84.0 * k, p, 1.0, (t / 1.1).min(1.0));
        ui.painter().text(mid - vec2(0.0, 10.0), Align2::CENTER_CENTER, icon::CROWN, FontId::new((58.0 * k).max(1.0), fill()), mix(color, Color32::WHITE, 0.4));
        let text = |ui: &Ui, y: f32, s: String, f: FontId, c: Color32, from: f32| {
            let a = fx::out((t - from) / 0.5);
            ui.painter().text(pos2(all.center().x, mid.y + y + 14.0 * (1.0 - a)), Align2::CENTER_CENTER, s, f, c.gamma_multiply(a));
        };
        // Une plaque sombre garde les textes lisibles sur n'importe quel fond.
        let a = fx::out((t - 0.7) / 0.5);
        ui.painter().rect_filled(Rect::from_center_size(pos2(all.center().x, mid.y + 186.0), vec2(480.0, 176.0)), 22, Color32::from_black_alpha((165.0 * a) as u8));
        text(ui, 128.0, format!("Prestige {p}"), FontId::new(36.0, semi()), Color32::WHITE, 0.7);
        text(ui, 166.0, match super::vinyls::given(super::backs::Gate::Prestige(p)) { Some(v) => format!("Fond « {name} » et vinyle « {v} » débloqués"), None => format!("Fond « {name} » débloqué pour toujours") }, FontId::proportional(16.0), Color32::from_gray(225), 0.9);
        if t > 1.1 {
            let r = Rect::from_center_size(pos2(all.center().x, mid.y + 220.0), vec2(262.0, 40.0));
            let mut u = ui.new_child(egui::UiBuilder::new().max_rect(r).layout(egui::Layout::left_to_right(egui::Align::Center)));
            u.multiply_opacity(fx::out((t - 1.1) / 0.5));
            take = button(&mut u, &th, icon::CHECK, "Utiliser ce fond", Kind::Main).clicked();
            close = button(&mut u, &th, "", "Continuer", Kind::Quiet).clicked() || u.input(|i| i.key_pressed(egui::Key::Escape));
        }
    });
    ctx.request_repaint();
    if take {
        app.pick_back(super::backs::Pick::Built(d), ctx);
    }
    if take || close {
        app.crown = None;
    }
}
