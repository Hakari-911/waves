//! Passage entre la grande fenêtre et le mini-lecteur : l'une se transforme en l'autre.
//!
//! Redimensionner une vraie fenêtre à chaque image saccade. On pose donc une fenêtre transparente sur
//! tout le trajet, et une carte s'y déplace : elle part avec l'image de la grande fenêtre, repliée sur
//! sa barre de lecture, et arrive avec le dessin du mini-lecteur.
use super::*;
use crate::app::App;
use eframe::egui::{TextureHandle, ViewportBuilder, ViewportId};
use std::time::Instant;

pub const TITLE: &str = "Waves - passage";
const SECONDS: f32 = 0.42;

pub struct Morph {
    /// Vers le mini-lecteur, ou retour vers la grande fenêtre.
    pub shrink: bool,
    /// En pixels réels.
    pub big: Rect,
    pub small: Rect,
    /// Fixé à la première image affichée : le temps d'ouvrir la fenêtre ne mange pas l'animation.
    pub started: Option<Instant>,
    pub asked: Instant,
    /// Images dessinées depuis l'arrivée, le temps que la vraie fenêtre soit prête dessous.
    pub after: u32,
    pub frames: u8,
    pub ready: bool,
}
impl Morph {
    pub fn progress(&self, speed: f32) -> f32 {
        self.started.map_or(0.0, |s| (s.elapsed().as_secs_f32() / (SECONDS * speed).max(0.001)).min(1.0))
    }
    pub fn arrived(&self, speed: f32) -> bool {
        // Sécurité : quoi qu'il arrive, le passage ne reste jamais bloqué à l'écran.
        self.progress(speed) >= 1.0 || self.asked.elapsed().as_secs_f32() > 1.5 + SECONDS * speed
    }
}
/// Départ et arrivée en douceur.
pub fn ease(k: f32) -> f32 {
    if k < 0.5 { 4.0 * k * k * k } else { 1.0 - (-2.0 * k + 2.0).powi(3) / 2.0 }
}
fn between(e: f32, from: f32, to: f32) -> f32 {
    let t = ((e - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
pub fn card(big: Rect, small: Rect, e: f32) -> Rect {
    Rect::from_min_max(big.min.lerp(small.min, e), big.max.lerp(small.max, e))
}
/// Partie de l'image visible dans la carte : pleine largeur, calée du côté de la barre de lecture.
pub fn crop(card: Vec2, image: Vec2, top: bool) -> Rect {
    let full = card.x * image.y / image.x.max(1.0);
    let part = (card.y / full.max(1.0)).min(1.0);
    if top { Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, part)) } else { Rect::from_min_max(pos2(0.0, 1.0 - part), pos2(1.0, 1.0)) }
}

pub fn show(app: &mut App, ctx: &egui::Context, shot: Option<&TextureHandle>) {
    let Some(m) = &app.morph else { return };
    let ppp = ctx.pixels_per_point();
    let k = ease(m.progress(app.th.animation));
    let e = if m.shrink { k } else { 1.0 - k };
    let (big, small) = (m.big / ppp, m.small / ppp);
    // Marge pour l'ombre ; inégale, pour ne jamais avoir exactement la taille de l'écran,
    // ce que certains pilotes prennent pour un jeu en plein écran.
    let area = big.union(small);
    let area = Rect::from_min_max(area.min - vec2(20.0, 20.0), area.max + vec2(20.0, 27.0));
    let c = card(big, small, e).translate(-area.min.to_vec2());
    let window = ViewportBuilder::default()
        .with_title(TITLE)
        .with_position(area.min)
        .with_inner_size(area.size())
        .with_transparent(true)
        .with_decorations(false)
        .with_resizable(false)
        .with_has_shadow(false)
        .with_always_on_top()
        .with_taskbar(false)
        .with_active(false)
        .with_visible(m.frames > 0);
    ctx.show_viewport_immediate(ViewportId::from_hash_of("passage"), window, |ui, _| {
        if let Some(m) = &mut app.morph {
            m.ready = mini::reveal(TITLE, false, &mut m.frames);
            // Windows réorganise l'empilement quand la grande fenêtre se cache : on repasse devant à chaque image.
            mini::raise(TITLE);
        }
        #[cfg(feature = "capture")]
        if let Some(p) = std::env::var_os("WAVES_TRACE") {
            use std::io::Write;
            let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis();
            let _ = std::fs::OpenOptions::new().append(true).open(p).and_then(|mut f| writeln!(f, "image {t} {e:.3}"));
        }
        let th = app.th.clone();
        let (unit, ground) = (island::unit(app), island::ground(app, ui.ctx()));
        // Les coins et la couleur deviennent peu à peu ceux de l'îlot.
        let rad = CornerRadius::same(egui::lerp(8.0..=island::radius(small.height() / unit) * unit, between(e, 0.3, 1.0)) as u8);
        let ink = between(e, 0.45, 0.85);
        let p = ui.painter().clone();
        p.add(egui::Shadow { offset: [0, 5], blur: 16, spread: 0, color: Color32::from_black_alpha((110.0 * between(e, 0.0, 0.2)) as u8) }.as_shape(c, rad));
        p.rect_filled(c, rad, mix(th.card.0, ground, ink));
        if let Some(t) = shot {
            let a = 1.0 - between(e, 0.5, 0.9);
            p.add(egui::epaint::RectShape::filled(c, rad, Color32::WHITE.gamma_multiply(a)).with_texture(t.id(), crop(c.size(), t.resolution_vec2(), app.cfg.layout.player == crate::layout::Side::Top)));
        } else {
            // Pas d'image récente de la fenêtre : la carte porte le logo.
            let mut u = ui.new_child(egui::UiBuilder::new().max_rect(c));
            u.set_opacity(1.0 - between(e, 0.4, 0.8));
            logo(&u, c.center(), (c.height() * 0.3).clamp(30.0, 150.0));
        }
        let a = between(e, 0.6, 1.0);
        if a > 0.0 {
            let mut u = ui.new_child(egui::UiBuilder::new().id_salt("mini").max_rect(c));
            u.set_clip_rect(c);
            u.set_opacity(a);
            island::content(app, &mut u, Rect::from_center_size(c.center(), small.size()), unit, false);
        }
        p.rect_stroke(c, rad, Stroke::new(1.0, mix(th.line.0, island::edge(ground), ink)), StrokeKind::Inside);
    });
    if let Some(m) = app.morph.as_mut().filter(|m| m.ready) {
        m.started.get_or_insert_with(Instant::now);
    }
    // Une fenêtre cachée n'a droit qu'à dix images par seconde : c'est donc la carte
    // qui demande les suivantes, pas la grande fenêtre.
    ctx.request_repaint_of(ViewportId::from_hash_of("passage"));
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn la_carte_relie_les_deux_fenetres() {
        let (big, small) = (Rect::from_min_size(pos2(100.0, 50.0), vec2(1200.0, 800.0)), Rect::from_min_size(pos2(1500.0, 900.0), vec2(372.0, 116.0)));
        assert_eq!((card(big, small, ease(0.0)), card(big, small, ease(1.0))), (big, small));
        let mut last = big;
        for i in 1..=50 {
            let c = card(big, small, ease(i as f32 / 50.0));
            assert!(c.width() <= last.width() && c.left() >= last.left(), "le mouvement ne doit jamais reculer");
            last = c;
        }
    }
    #[test]
    fn l_image_reste_calee_sur_le_lecteur() {
        assert_eq!(crop(vec2(1200.0, 800.0), vec2(1200.0, 800.0), false), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)));
        assert_eq!(crop(vec2(372.0, 116.0), vec2(1200.0, 800.0), true).min.y, 0.0);
        let r = crop(vec2(372.0, 116.0), vec2(1200.0, 800.0), false);
        assert!(r.max.y == 1.0 && (r.height() - 116.0 / 248.0).abs() < 1e-4);
    }
    #[test]
    fn un_passage_finit_toujours() {
        let mut m = Morph { shrink: true, big: Rect::ZERO, small: Rect::ZERO, started: None, asked: Instant::now(), after: 0, frames: 0, ready: false };
        assert!(!m.arrived(1.0));
        m.asked -= std::time::Duration::from_secs(3);
        assert!(m.arrived(1.0), "même si aucune image n'a pu être affichée");
    }
}
