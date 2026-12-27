//! Animations courtes des actions. Toutes suivent le réglage « Durée des animations » du thème ;
//! à zéro, rien ne bouge. Rien n'est redessiné une fois l'animation finie.
use eframe::egui::{Align2, Color32, Context, FontId, Id, Pos2, Stroke, Ui, emath::easing, vec2};
use std::f32::consts::PI;

#[derive(Clone, Copy)]
struct Pulse {
    at: f64,
    n: u32,
}
#[derive(Clone, Copy)]
struct Glide {
    value: f32,
    pass: u64,
}
fn speed_id() -> Id {
    Id::unique("fx-duree")
}
pub fn set_speed(ctx: &Context, s: f32) {
    ctx.data_mut(|d| d.insert_temp(speed_id(), s));
}
pub fn speed(ctx: &Context) -> f32 {
    ctx.data(|d| d.get_temp(speed_id())).unwrap_or(1.0)
}
pub fn key(k: impl std::hash::Hash + std::fmt::Debug) -> Id {
    Id::unique(("fx", k))
}

/// Lance une animation ponctuelle. `n` est un nombre à montrer, comme « +1 ».
pub fn start(ctx: &Context, id: Id, n: u32) {
    let at = ctx.input(|i| i.time);
    ctx.data_mut(|d| d.insert_temp(id, Pulse { at, n }));
    ctx.request_repaint();
}
/// Avancement de 0 à 1, ou `None` quand elle est finie.
pub fn progress(ctx: &Context, id: Id, secs: f32) -> Option<(f32, u32)> {
    let p: Pulse = ctx.data(|d| d.get_temp(id))?;
    let len = secs * speed(ctx);
    let k = (ctx.input(|i| i.time) - p.at) as f32 / len.max(1e-4);
    if len <= 0.0 || k >= 1.0 {
        ctx.data_mut(|d| d.remove::<Pulse>(id));
        return None;
    }
    ctx.request_repaint();
    Some((k.max(0.0), p.n))
}

/// Fait glisser une valeur vers sa cible, sans à-coup même si la cible change en route.
pub fn glide(ctx: &Context, id: Id, target: f32, rate: f32) -> f32 {
    let (s, pass) = (speed(ctx), ctx.cumulative_pass_nr());
    let old: Option<Glide> = ctx.data(|d| d.get_temp(id));
    // Un élément qui revient à l'écran se place directement, il ne traverse pas la liste.
    let mut value = old.filter(|g| s > 0.0 && pass.saturating_sub(g.pass) <= 2).map_or(target, |g| g.value);
    let dt = ctx.input(|i| i.stable_dt).min(0.05);
    value += (target - value) * (1.0 - (-dt * rate / s.max(0.01)).exp());
    if (target - value).abs() < 0.4 {
        value = target;
    } else {
        ctx.request_repaint();
    }
    ctx.data_mut(|d| d.insert_temp(id, Glide { value, pass }));
    value
}
/// Dernière valeur, gardée telle quelle.
pub fn hold(ctx: &Context, id: Id) -> Option<f32> {
    let pass = ctx.cumulative_pass_nr();
    let g: Glide = ctx.data(|d| d.get_temp(id))?;
    ctx.data_mut(|d| d.insert_temp(id, Glide { pass, ..g }));
    Some(g.value)
}
pub fn put(ctx: &Context, id: Id, value: f32) {
    let pass = ctx.cumulative_pass_nr();
    ctx.data_mut(|d| d.insert_temp(id, Glide { value, pass }));
}

pub fn out(k: f32) -> f32 {
    easing::cubic_out(k.clamp(0.0, 1.0))
}
/// Part de zéro, monte vite et revient à zéro.
pub fn bump(k: f32) -> f32 {
    (k * PI).sin() * (1.0 - k) * 1.7
}
pub fn ring(ui: &Ui, c: Pos2, radius: f32, k: f32, color: Color32) {
    ui.painter().circle_stroke(c, radius * (0.65 + 0.5 * out(k)), Stroke::new(2.0 * (1.0 - k), color.gamma_multiply(0.8 * (1.0 - k))));
}
/// Petits points qui s'écartent, pour un titre liké.
pub fn burst(ui: &Ui, c: Pos2, size: f32, k: f32, color: Color32) {
    for i in 0..8 {
        let a = i as f32 * PI / 4.0 + 0.4;
        ui.painter().circle_filled(c + vec2(a.cos(), a.sin()) * size * (0.3 + 0.42 * out(k)), size * 0.07 * (1.0 - k), color);
    }
}
/// « +1 » qui monte et s'efface.
pub fn plus(ui: &Ui, at: Pos2, k: f32, n: u32, color: Color32) {
    let a = (k * 8.0).min(1.0) * (1.0 - k).min(0.5) * 2.0;
    ui.painter().text(at - vec2(0.0, 16.0 * out(k)), Align2::CENTER_CENTER, format!("+{n}"), FontId::new(14.0, crate::theme::semi()), color.gamma_multiply(a));
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::RawInput;

    fn frame<R>(ctx: &Context, time: f64, f: impl FnOnce(&Context) -> R) -> R {
        ctx.begin_pass(RawInput { time: Some(time), ..Default::default() });
        let r = f(ctx);
        ctx.end_pass().textures_delta.clear();
        r
    }
    #[test]
    fn une_animation_se_termine() {
        let (ctx, id) = (Context::default(), key("a"));
        frame(&ctx, 0.0, |c| start(c, id, 3));
        let (k, n) = frame(&ctx, 0.1, |c| progress(c, id, 0.4)).unwrap();
        assert!((k - 0.25).abs() < 0.01 && n == 3);
        assert!(frame(&ctx, 0.5, |c| progress(c, id, 0.4)).is_none());
        assert!(frame(&ctx, 0.51, |c| progress(c, id, 9.0)).is_none(), "elle ne doit pas repartir");
    }
    #[test]
    fn reglage_a_zero_coupe_tout() {
        let (ctx, id) = (Context::default(), key("b"));
        frame(&ctx, 0.0, |c| { set_speed(c, 0.0); start(c, id, 1); glide(c, id.with("y"), 0.0, 16.0) });
        assert!(frame(&ctx, 0.01, |c| progress(c, id, 0.4)).is_none());
        assert_eq!(frame(&ctx, 0.02, |c| glide(c, id.with("y"), 100.0, 16.0)), 100.0);
    }
    #[test]
    fn glisse_puis_arrive() {
        let (ctx, id) = (Context::default(), key("c"));
        assert_eq!(frame(&ctx, 0.0, |c| glide(c, id, 0.0, 16.0)), 0.0);
        let mut last = 0.0;
        for i in 1..80 {
            let v = frame(&ctx, i as f64 / 60.0, |c| glide(c, id, 100.0, 16.0));
            assert!(v >= last && v <= 100.0);
            last = v;
        }
        assert_eq!(last, 100.0);
    }
}
