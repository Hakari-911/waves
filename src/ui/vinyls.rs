//! Les vinyles du plein écran : huit pressages, donnés par les niveaux et les prestiges.
use super::backs::Gate;
use super::*;
use crate::app::App;
use serde::{Deserialize, Serialize};
use std::f32::consts::{PI, TAU};

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug, Default)]
pub enum Press {
    #[default]
    Black,
    Clear,
    Marble,
    Splash,
    Split,
    Neon,
    Galaxy,
    Gold,
}
#[rustfmt::skip]
pub const ALL: [(Press, &str, &str, Gate); 8] = [
    (Press::Black, "Noir", "Le classique", Gate::Free),
    (Press::Clear, "Transparent", "On voit la musique au travers", Gate::Level(10)),
    (Press::Marble, "Marbré", "Des veines d'eau dans la matière", Gate::Level(20)),
    (Press::Splash, "Éclaboussures", "De la peinture jetée sur le disque", Gate::Level(40)),
    (Press::Split, "Deux couleurs", "Coupé net en deux moitiés", Gate::Prestige(1)),
    (Press::Neon, "Néon", "Ses sillons s'allument dans le noir", Gate::Prestige(2)),
    (Press::Galaxy, "Galaxie", "Une spirale d'étoiles qui tourne vraiment", Gate::Prestige(4)),
    (Press::Gold, "Doré", "Le disque d'or", Gate::Prestige(6)),
];
/// Le vinyle donné par ce niveau ou ce prestige.
pub fn given(g: Gate) -> Option<&'static str> {
    ALL.iter().find(|a| a.3 == g).map(|a| a.1)
}
impl App {
    /// Le vinyle choisi, s'il est gagné.
    pub fn press(&self) -> Press {
        ALL.iter().find(|a| a.0 == self.cfg.press && self.feats.passes(a.3)).map_or(Press::Black, |a| a.0)
    }
}

fn rgb(c: u32) -> Color32 {
    let [_, r, g, b] = c.to_be_bytes();
    Color32::from_rgb(r, g, b)
}
/// Un nombre entre 0 et 1, toujours le même pour le même rang.
fn seed(i: u32, k: u32) -> f32 {
    let mut x = i.wrapping_mul(0x9E37_79B9) ^ k.wrapping_mul(0x85EB_CA6B);
    x = (x ^ (x >> 15)).wrapping_mul(0x2C1B_3C6D);
    x = (x ^ (x >> 12)).wrapping_mul(0x297A_2D39);
    ((x ^ (x >> 15)) & 0xFFFF) as f32 / 65535.0
}
/// Une matière peinte sur le disque : `color` reçoit l'angle et la distance au centre, dans le repère du disque.
fn paint(p: &egui::Painter, c: egui::Pos2, r: f32, spin: f32, (turns, rows): (u32, u32), color: impl Fn(f32, f32) -> Color32) {
    let mut m = egui::Mesh::default();
    for j in 0..=rows {
        let x = 0.36 + 0.635 * j as f32 / rows as f32;
        for i in 0..turns {
            let a = i as f32 / turns as f32 * TAU;
            m.colored_vertex(c + Vec2::angled(a + spin) * r * x, color(a, x));
        }
    }
    for j in 0..rows {
        for i in 0..turns {
            let (a, b) = (j * turns + i, j * turns + (i + 1) % turns);
            m.add_triangle(a, b, a + turns);
            m.add_triangle(b, b + turns, a + turns);
        }
    }
    p.add(m);
}
/// Ce qui change d'un pressage à l'autre, par-dessus la matière.
struct Look {
    /// Les sillons, et leur force.
    groove: Color32,
    power: f32,
    /// Le creux entre deux morceaux.
    gap: Color32,
    /// Les traits gravés, qui tournent.
    mark: Color32,
    /// Force de la lumière posée dessus.
    glint: f32,
    rim: Color32,
}
/// Un vinyle dessiné, avec la pochette au milieu : ronde et tournante, comme Kyou l'a voulue, alors que
/// Spotify demande de ne pas la découper. L'autre, à côté, reste entière. Sans image, la rondelle
/// prend ses couleurs. La lumière reste en place, le disque tourne dessous.
#[allow(clippy::too_many_arguments)]
pub fn disc(ui: &Ui, press: Press, c: egui::Pos2, r: f32, spin: f32, tones: [Color32; 3], hole: Color32, art: Option<egui::TextureId>) {
    let p = ui.painter();
    let at = |a: f32, r: f32| c + Vec2::angled(a) * r;
    let arc = |from: f32, to: f32, r: f32, w: f32, color: Color32| {
        let n = ((to - from) * r / 5.0).ceil().clamp(6.0, 120.0) as usize;
        p.line((0..=n).map(|k| at(egui::lerp(from..=to, k as f32 / n as f32), r)).collect(), Stroke::new(w, color));
    };
    let white = Color32::from_white_alpha;
    let dark = |c: u32, groove: u8| Look { groove: white(groove), power: 1.0, gap: rgb(c), mark: white(26), glint: 1.0, rim: white(34) };
    // Un petit disque, dans les réglages, n'a pas besoin d'autant de points.
    let fine = if r > 90.0 { 1 } else { 2 };
    let look = match press {
        Press::Black => {
            p.circle_filled(c, r, rgb(0x0d0d10));
            dark(0x060608, 12)
        }
        Press::Clear => {
            p.circle_filled(c, r, Color32::from_rgba_unmultiplied(0x8c, 0xc4, 0xf2, 84));
            // Le bord, plus épais, prend davantage la lumière.
            // Un bleu moyen se voit autant sur un fond clair que sur un fond sombre.
            for (x, w, a) in [(0.985, 0.03, 130), (0.95, 0.04, 50)] {
                p.circle_stroke(c, r * x, Stroke::new(r * w, Color32::from_rgba_unmultiplied(0x74, 0xb0, 0xe6, a)));
            }
            Look { groove: Color32::from_rgba_unmultiplied(0x4f, 0x8f, 0xc8, 60), power: 1.0, gap: Color32::from_rgba_unmultiplied(0x4f, 0x8f, 0xc8, 110), mark: white(110), glint: 2.4, rim: white(170) }
        }
        Press::Marble => {
            p.circle_filled(c, r, rgb(0xbfe3dc));
            let tones = [0xf4fbf8, 0xa9ddd4, 0x5fb0b4, 0x2f7f8e].map(rgb);
            paint(p, c, r, spin, (192 / fine, 40 / fine), |a, x| {
                let (u, v) = (a.cos() * x, a.sin() * x);
                // Une onde pliée par d'autres ondes : des veines, jamais régulières.
                let bend = (u * 3.1 + 1.7 * (v * 2.3 + 0.6).sin()).sin() + 0.6 * (v * 5.2 - u * 2.4).cos();
                let w = (0.5 + 0.5 * (v * 4.6 + bend * 1.9 + u * 1.3).sin()) * 3.0;
                let k = (w as usize).min(2);
                let f = (w - k as f32).clamp(0.0, 1.0);
                mix(tones[k], tones[k + 1], f * f * (3.0 - 2.0 * f))
            });
            Look { groove: Color32::from_black_alpha(18), power: 1.0, gap: Color32::from_rgba_unmultiplied(0x14, 0x50, 0x5c, 90), mark: white(90), glint: 2.0, rim: white(120) }
        }
        Press::Splash => {
            p.circle_filled(c, r, rgb(0xf3ede2));
            let paints = [0xff4f7b, 0xffc23d, 0x1fc4b0, 0x5a63f0].map(rgb);
            for i in 0..(150 / fine) {
                let q = seed(i, 1);
                // Beaucoup de gouttes, quelques taches.
                let size = 0.006 + 0.052 * seed(i, 2).powi(5) + 0.012 * seed(i, 3);
                let x = (0.40 + 0.57 * seed(i, 4).sqrt()).min(0.965 - size);
                let a = q * TAU + spin;
                let color = paints[(seed(i, 5) * 3.99) as usize];
                p.circle_filled(at(a, r * x), r * size, color);
                // La peinture a filé vers le bord.
                if size > 0.028 {
                    let far = (x + size * 2.6).min(0.955);
                    p.line_segment([at(a, r * x), at(a, r * far)], Stroke::new(r * size * 0.55, color));
                    p.circle_filled(at(a, r * far), r * size * 0.36, color);
                }
            }
            Look { groove: Color32::from_black_alpha(13), power: 1.0, gap: Color32::from_black_alpha(38), mark: Color32::from_black_alpha(26), glint: 1.8, rim: white(120) }
        }
        Press::Split => {
            let (one, two) = (rgb(0xff7a59), rgb(0x3b4cca));
            p.circle_filled(c, r, one);
            let mut half: Vec<_> = (0..=80).map(|k| at(spin + PI * k as f32 / 80.0, r)).collect();
            half.dedup();
            p.add(egui::Shape::convex_polygon(half, two, Stroke::NONE));
            Look { groove: Color32::from_black_alpha(24), power: 1.0, gap: Color32::from_black_alpha(70), mark: white(60), glint: 1.7, rim: white(90) }
        }
        Press::Neon => {
            p.circle_filled(c, r, rgb(0x08080f));
            let glow = |x: f32, from: f32, long: f32, color: Color32| {
                let breath = 0.82 + 0.18 * (spin * 3.0 + x * 9.0).sin();
                for (w, a) in [(0.052, 0.10), (0.028, 0.22), (0.010, 0.95)] {
                    arc(from + spin, from + long + spin, r * x, (r * w).max(1.0), color.gamma_multiply(a * breath));
                }
            };
            let (pink, blue) = (rgb(0xff4fd8), rgb(0x38e8ff));
            for (k, x) in [0.95, 0.84, 0.73, 0.62, 0.51].into_iter().enumerate() {
                let color = if k % 2 == 0 { pink } else { blue };
                // Chaque anneau est coupé ailleurs : on voit qu'il tourne.
                glow(x, k as f32 * 2.2, 3.7, color);
                glow(x, k as f32 * 2.2 + 4.1, 1.6, color);
            }
            Look { groove: white(8), power: 0.8, gap: rgb(0x08080f), mark: white(0), glint: 0.55, rim: pink.gamma_multiply(0.8) }
        }
        Press::Galaxy => {
            p.circle_filled(c, r, rgb(0x0d0a24));
            paint(p, c, r, spin, (160 / fine, 28 / fine), |a, x| {
                // Deux bras enroulés, plus clairs près du centre.
                let arm = (0.5 + 0.5 * ((a + 5.2 * x.ln()) * 2.0).cos()).powf(2.2);
                let fade = 1.0 - ((x - 0.36) / 0.64).powi(2);
                let dust = 0.75 + 0.25 * (a * 7.0 + x * 23.0).sin() * (a * 3.0 - x * 11.0).cos();
                let hue = mix(rgb(0x4f7dff), rgb(0xc45cff), 0.5 + 0.5 * (a + x * 4.0).sin());
                let near = mix(hue, rgb(0xffe3c4), ((0.62 - x) * 3.0).clamp(0.0, 0.8));
                mix(rgb(0x0d0a24), near, (0.10 + 0.72 * arm * dust) * fade.max(0.12))
            });
            for i in 0..(240 / fine) {
                let x = 0.40 + 0.56 * seed(i, 7).sqrt();
                let a = seed(i, 8) * TAU;
                let twinkle = 0.65 + 0.35 * (spin * 4.0 + i as f32).sin();
                p.circle_filled(at(a + spin, r * x), (r * (0.0016 + 0.0052 * seed(i, 9).powi(4))).max(0.5), white((235.0 * twinkle * (0.35 + 0.65 * seed(i, 10))) as u8));
            }
            Look { groove: white(7), power: 0.8, gap: Color32::from_black_alpha(60), mark: white(20), glint: 0.8, rim: white(60) }
        }
        Press::Gold => {
            p.circle_filled(c, r, rgb(0xc98f1c));
            // Le métal renvoie la lumière en rayons, qui ne tournent pas avec lui.
            paint(p, c, r, 0.0, (144 / fine, 6), |a, x| {
                let ray = (0.5 + 0.5 * ((a + 0.85) * 2.0).cos()).powi(3) + 0.35 * (0.5 + 0.5 * ((a - 0.35) * 2.0).cos()).powi(8);
                mix(mix(rgb(0xb67a12), rgb(0xe6b03a), x), rgb(0xfff3c2), (ray * 0.85).min(0.92))
            });
            Look { groove: Color32::from_rgba_unmultiplied(0x6b, 0x44, 0x04, 46), power: 1.0, gap: Color32::from_rgba_unmultiplied(0x5a, 0x38, 0x02, 120), mark: white(110), glint: 0.0, rim: rgb(0xffe9a3) }
        }
    };
    p.circle_stroke(c, r - 0.6, Stroke::new(if press == Press::Black { 1.2 } else { (r * 0.008).max(1.2) }, look.rim));
    // Les sillons, avec un creux plus sombre entre deux morceaux.
    let (inner, outer) = (r * 0.42, r * 0.965);
    let step = (r * 0.013).max(2.2);
    for k in 0..((outer - inner) / step) as usize {
        let soft = [0.42, 0.75, 0.5, 1.0][k % 4];
        p.circle_stroke(c, outer - k as f32 * step, Stroke::new(1.0, look.groove.gamma_multiply(soft * look.power)));
    }
    for x in [0.55, 0.70, 0.83] {
        if press != Press::Neon {
            p.circle_stroke(c, r * x, Stroke::new((r * 0.009).max(1.5), look.gap));
        }
    }
    // Des reflets gravés tournent avec lui : c'est ce qui fait voir le mouvement.
    for (k, x) in [0.49, 0.62, 0.76, 0.90].into_iter().enumerate() {
        let a = spin + k as f32 * 1.9;
        arc(a, a + 0.5 + 0.12 * k as f32, r * x, (r * 0.006).max(1.0), look.mark);
        arc(a + 2.8, a + 3.1, r * x, (r * 0.006).max(1.0), look.mark.gamma_multiply(0.7));
    }
    // Deux éclats de lumière face à face, qui ondulent à peine.
    for side in [0.0, PI] {
        let mid = -0.85 + side + 0.03 * (spin * 2.0).sin();
        let mut m = egui::Mesh::default();
        const N: u32 = 14;
        for k in 0..=N {
            let t = k as f32 / N as f32 * 2.0 - 1.0;
            let a = mid + t * 0.42;
            let glow = white((30.0 * look.glint * (1.0 - t * t).powi(2)) as u8);
            m.colored_vertex(at(a, inner), glow.gamma_multiply(0.55));
            m.colored_vertex(at(a, outer), glow);
        }
        for k in 0..N * 2 {
            m.add_triangle(k, k + 1, k + 2);
        }
        p.add(m);
    }
    let label = r * 0.38;
    p.circle_filled(c, label, tones[0]);
    if let Some(id) = art {
        // Un éventail de triangles : l'image tourne avec eux.
        const N: u32 = 96;
        let mut m = egui::Mesh::with_texture(id);
        let mut dot = |pos, uv| m.vertices.push(egui::epaint::Vertex { pos, uv, color: Color32::WHITE });
        dot(c, pos2(0.5, 0.5));
        for k in 0..N {
            let a = k as f32 / N as f32 * TAU;
            dot(at(spin + a, label), pos2(0.5 + a.cos() * 0.5, 0.5 + a.sin() * 0.5));
        }
        for k in 0..N {
            m.add_triangle(0, k + 1, (k + 1) % N + 1);
        }
        p.add(m);
    } else {
        let band = label * 0.24;
        arc(spin, spin + 2.1, label * 0.76, band, tones[1]);
        arc(spin + 3.3, spin + 4.6, label * 0.76, band, tones[2]);
    }
    // Ce cerceau cache aussi le bord des triangles.
    p.circle_stroke(c, label, Stroke::new((r * 0.014).max(2.0), rgb(0x09090b)));
    p.circle_filled(c, (r * 0.034).max(3.2), Color32::from_black_alpha(120));
    p.circle_filled(c, (r * 0.026).max(2.5), hole);
}

/// Les huit vinyles à choisir. Celui sous la souris tourne.
pub fn picker(app: &mut App, ui: &mut Ui, th: &Theme) {
    let (gap, high) = (12.0, 158.0);
    let cols = ((ui.available_width() + gap) / 158.0).floor().clamp(2.0, 4.0) as usize;
    let w = (ui.available_width() - gap * (cols - 1) as f32) / cols as f32;
    let (all, _) = ui.allocate_exact_size(vec2(ui.available_width(), ALL.len().div_ceil(cols) as f32 * (high + gap) - gap), Sense::hover());
    let now = app.press();
    let art = app.now.track.as_ref().and_then(|t| t.cover.large.clone()).and_then(|u| app.images.get(&u));
    for (i, (press, name, about, gate)) in ALL.into_iter().enumerate() {
        let r = Rect::from_min_size(all.min + vec2((i % cols) as f32 * (w + gap), (i / cols) as f32 * (high + gap)), vec2(w, high));
        let resp = ui.interact(r, ui.scope_id().with(("vinyle", i)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
        let (h, on, open) = (hover_t(ui, &resp), press == now, app.feats.passes(gate));
        ui.painter().rect(r, th.rad(), mix(th.card.0, th.hover.0, 0.6 * h), Stroke::new(if on { 2.0 } else { 1.0 }, if on { th.primary.0 } else { mix(th.line.0, th.primary.0, 0.6 * h) }), StrokeKind::Inside);
        // Il démarre et s'arrête en douceur, sans revenir à sa place.
        let key = resp.id.with("angle");
        let mut spin = ui.data(|d| d.get_temp::<f32>(key)).unwrap_or(0.5 + i as f32);
        if h > 0.0 && th.animation > 0.0 {
            spin = (spin + ui.input(|i| i.stable_dt).min(0.05) * 1.9 * h) % TAU;
            ui.data_mut(|d| d.insert_temp(key, spin));
            ui.ctx().request_repaint();
        }
        let c = pos2(r.center().x, r.top() + 62.0);
        ui.scope(|ui| {
            ui.multiply_opacity(if open { 1.0 } else { 0.38 + 0.3 * h });
            disc(ui, press, c, 50.0, spin, [th.primary.0, th.secondary.0, th.tertiary.0], th.card.0.to_opaque(), art);
        });
        let (note, color) = super::backs::gate_text(app, gate);
        if !open {
            super::feats::medal(ui, c, 17.0, color, icon::LOCK_SIMPLE, 1.0);
        }
        let ink = |c: Color32| if th.dark { c } else { mix(c, th.text.0, 0.5) };
        ui.painter().text(pos2(r.center().x, r.bottom() - 32.0), Align2::CENTER_CENTER, name, FontId::new(14.0, semi()), th.text.0);
        let (note, color) = if on { ("Choisi".into(), th.primary.0) } else { (note, color) };
        ui.painter().text(pos2(r.center().x, r.bottom() - 14.0), Align2::CENTER_CENTER, note, FontId::new(12.0, semi()), ink(color));
        focus_ring(ui, &resp, r, th.rad(), th);
        label_for(&resp, name);
        if resp.on_hover_text(about).clicked() {
            if open {
                app.cfg.press = press;
                app.acts.push(Action::SaveConfig);
            } else {
                app.acts.push(Action::Toast(super::backs::locked(app, name, gate)));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn chaque_vinyle_a_sa_cle() {
        assert!(ALL.iter().enumerate().all(|(i, a)| ALL[..i].iter().all(|b| b.0 != a.0 && b.3 != a.3)));
        assert_eq!((ALL[0].3, given(Gate::Level(20)), given(Gate::Prestige(3))), (Gate::Free, Some("Marbré"), None));
        assert!((0..500).all(|i| (0.0..=1.0).contains(&seed(i, 3))));
        assert!((0..200).map(|i| seed(i, 1)).sum::<f32>() / 200.0 > 0.4, "bien réparties");
    }
}
