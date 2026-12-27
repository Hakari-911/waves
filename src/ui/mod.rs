//! Petits composants communs à toutes les pages.
pub mod arrange;
pub mod choice;
pub mod colors;
pub mod eq;
pub mod feats;
pub mod fx;
pub mod glass;
pub mod guide;
pub mod island;
pub mod mini;
pub mod pages;
pub mod passage;
pub mod player;
pub mod recap;
pub mod scene;
pub mod setup;
pub mod themes;
pub mod titlebar;
pub mod tracks;
pub mod veille;
pub mod video;

use crate::app::{Action, Now, View};
use crate::images::Images;
use crate::model::*;
use crate::theme::{Theme, fill, semi};
use eframe::egui::{self, Align2, Color32, CornerRadius, CursorIcon, FontId, Rect, Response, Sense, Stroke, StrokeKind, Ui, Vec2, pos2, vec2};
pub use egui_phosphor::regular as icon;

/// Ce dont une page a besoin pour s'afficher ; elle répond par des `Action`.
pub struct Cx<'a> {
    pub th: &'a Theme,
    pub images: &'a mut Images,
    pub acts: &'a mut Vec<Action>,
    pub now: &'a Now,
    pub playlists: &'a [Playlist],
    pub me: &'a Named,
}
impl Cx<'_> {
    pub fn act(&mut self, a: Action) {
        self.acts.push(a);
    }
}

/// Souhait adressé à une page, par un raccourci. Oublié s'il n'est pas exaucé tout de suite.
pub fn wish(ctx: &egui::Context, what: &'static str) {
    let pass = ctx.cumulative_pass_nr();
    ctx.data_mut(|d| d.insert_temp(egui::Id::unique(("souhait", what)), pass));
    ctx.request_repaint();
}
pub fn wished(ctx: &egui::Context, what: &'static str) -> bool {
    let (id, pass) = (egui::Id::unique(("souhait", what)), ctx.cumulative_pass_nr());
    ctx.data_mut(|d| d.remove_temp::<u64>(id)).is_some_and(|p| pass - p <= 3)
}

pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    a.lerp_to_gamma(b, t.clamp(0.0, 1.0))
}
pub fn hover_t(ui: &Ui, r: &Response) -> f32 {
    ui.ctx().animate_bool_responsive(r.id.with("survol"), r.hovered() || r.has_focus())
}
fn focus_ring(ui: &Ui, r: &Response, rect: Rect, rad: CornerRadius, th: &Theme) {
    // Seulement au clavier : un clic ne laisse pas de cadre.
    if r.has_focus() {
        ui.painter().rect_stroke(rect.expand(2.0), rad, Stroke::new(1.5, th.info.0), StrokeKind::Outside);
    }
}
fn label_for(r: &Response, text: &str) {
    let (enabled, text) = (r.enabled(), text.to_owned());
    r.widget_info(move || egui::WidgetInfo::labeled(egui::Role::Button, enabled, &text));
}

/// Bouton rond avec une seule icône. Au clic, l'icône bouge selon son sens.
pub fn icon_btn(ui: &mut Ui, th: &Theme, ic: &str, size: f32, on: bool, tip: &str) -> Response {
    let (rect, r) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
    let t = hover_t(ui, &r);
    let c = rect.center();
    ui.painter().circle_filled(c, size / 2.0, th.hover.0.gamma_multiply(t));
    let base = if on { th.primary.0 } else { th.text_dim.0 };
    let color = if ui.is_enabled() { mix(base, if on { th.primary.0 } else { th.text.0 }, t) } else { th.line.0 };
    if r.clicked() {
        fx::start(ui.ctx(), r.id, 0);
    }
    let (mut shift, mut angle, mut scale) = (0.0, 0.0, 1.0 - 0.1 * ui.ctx().animate_bool(r.id.with("presse"), r.is_pointer_button_down_on()));
    if let Some((k, _)) = fx::progress(ui.ctx(), r.id, 0.45) {
        match ic {
            icon::SKIP_FORWARD | icon::CARET_RIGHT => shift = size * 0.2 * fx::bump(k),
            icon::SKIP_BACK | icon::CARET_LEFT => shift = -size * 0.2 * fx::bump(k),
            icon::ARROW_CLOCKWISE | icon::REPEAT | icon::REPEAT_ONCE => angle = std::f32::consts::TAU * fx::out(k),
            icon::SHUFFLE => angle = 0.45 * (k * 9.4).sin() * (1.0 - k),
            _ => scale += 0.3 * fx::bump(k),
        }
        fx::ring(ui, c, size / 2.0, k, th.primary.0);
        if ic == icon::HEART && on {
            fx::burst(ui, c, size, k, th.primary.0);
        }
    }
    // Tailles arrondies au demi-point : on ne crée pas une police par image.
    let font = FontId::new((size * 0.54 * scale * 2.0).round() / 2.0, if on { fill() } else { egui::FontFamily::Proportional });
    let g = ui.painter().layout_no_wrap(ic.into(), font, color);
    let at = c + vec2(shift, 0.0) - g.size() / 2.0;
    ui.painter().add(egui::epaint::TextShape::new(at, g, color).with_angle_and_anchor(angle, Align2::CENTER_CENTER));
    focus_ring(ui, &r, rect, CornerRadius::same(255), th);
    label_for(&r, tip);
    r.on_hover_cursor(CursorIcon::PointingHand).on_hover_text(tip)
}

pub fn play_circle(ui: &mut Ui, th: &Theme, playing: bool, size: f32) -> Response {
    let (rect, r) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
    let t = hover_t(ui, &r);
    if r.clicked() {
        fx::start(ui.ctx(), r.id, 0);
    }
    let mut scale = 1.0 + 0.04 * t - 0.07 * ui.ctx().animate_bool(r.id.with("presse"), r.is_pointer_button_down_on());
    if let Some((k, _)) = fx::progress(ui.ctx(), r.id, 0.4) {
        scale += 0.08 * fx::bump(k);
        fx::ring(ui, rect.center(), size * 0.62, k, th.primary.0);
    }
    let fill_c = mix(th.primary.0, th.secondary.0, t);
    ui.painter().circle_filled(rect.center(), size / 2.0 * scale, fill_c);
    glass::rim(ui.painter(), th, Rect::from_center_size(rect.center(), Vec2::splat(size * scale)), size, 1.2);
    // Lecture et pause se fondent l'une dans l'autre.
    let k = ui.ctx().animate_bool(r.id.with("joue"), playing);
    for (ic, a) in [(icon::PLAY, 1.0 - k), (icon::PAUSE, k)] {
        if a > 0.01 {
            let s = (size * 0.46 * (0.6 + 0.4 * a) * 2.0).round() / 2.0;
            ui.painter().text(rect.center(), Align2::CENTER_CENTER, ic, FontId::new(s, fill()), Theme::on(fill_c).gamma_multiply(a));
        }
    }
    focus_ring(ui, &r, rect, CornerRadius::same(255), th);
    let tip = if playing { "Pause" } else { "Lecture" };
    label_for(&r, tip);
    r.on_hover_cursor(CursorIcon::PointingHand).on_hover_text(tip)
}

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Main,
    Quiet,
    Danger,
}
pub fn button(ui: &mut Ui, th: &Theme, ic: &str, text: &str, kind: Kind) -> Response {
    let color = match kind {
        Kind::Main => Theme::on(th.primary.0),
        Kind::Quiet => th.text.0,
        Kind::Danger => th.error.0,
    };
    let g = ui.painter().layout_no_wrap(text.into(), FontId::new(14.0, semi()), color);
    let ic_w = if ic.is_empty() { 0.0 } else { 24.0 };
    let (rect, r) = ui.allocate_exact_size(vec2(g.size().x + ic_w + 28.0, 36.0), Sense::click());
    let t = hover_t(ui, &r);
    let on = ui.is_enabled();
    if r.clicked() {
        fx::start(ui.ctx(), r.id, 0);
    }
    // Le bouton s'enfonce sous le doigt, puis un éclat confirme le clic.
    let rect = rect.shrink(1.6 * ui.ctx().animate_bool(r.id.with("presse"), r.is_pointer_button_down_on()));
    let flash = fx::progress(ui.ctx(), r.id, 0.35).map_or(0.0, |(k, _)| 1.0 - k);
    let (bg, line) = match kind {
        Kind::Main if !on => (th.selected.0, Color32::TRANSPARENT),
        Kind::Main => (mix(th.primary.0, th.secondary.0, t), Color32::TRANSPARENT),
        Kind::Quiet => (mix(th.card.0, th.hover.0, t), th.line.0),
        Kind::Danger => (mix(th.card.0, th.error.0, t * 0.18), th.error.0.gamma_multiply(0.6)),
    };
    let dim = if on { 1.0 } else { 0.6 };
    let color = if kind == Kind::Main && !on { th.text.0 } else if kind == Kind::Main { Theme::on(bg) } else { color };
    ui.painter().rect(rect, th.rad(), bg.gamma_multiply(dim), Stroke::new(1.0, line.gamma_multiply(dim)), StrokeKind::Inside);
    ui.painter().rect_filled(rect, th.rad(), Color32::WHITE.gamma_multiply(0.22 * flash));
    glass::rim(ui.painter(), th, rect, th.radius, 0.8 * dim);
    if !ic.is_empty() {
        ui.painter().text(pos2(rect.left() + 14.0, rect.center().y), Align2::LEFT_CENTER, ic, FontId::proportional(17.0), color.gamma_multiply(dim));
    }
    ui.painter().galley_with_override_text_color(pos2(rect.left() + 14.0 + ic_w, rect.center().y - g.size().y / 2.0), g, color.gamma_multiply(dim));
    focus_ring(ui, &r, rect, th.rad(), th);
    label_for(&r, text);
    r.on_hover_cursor(CursorIcon::PointingHand)
}

/// Choix parmi quelques options, côte à côte.
pub fn segmented<T: PartialEq + Copy>(ui: &mut Ui, th: &Theme, value: &mut T, options: &[(T, &str)]) -> bool {
    let mut changed = false;
    let out = egui::Frame::new().fill(th.card.0).stroke(Stroke::new(1.0, th.line.0)).corner_radius(th.rad()).inner_margin(3).show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            // La pastille est dessinée sous les textes, une fois sa place connue.
            let (under, left, base) = (ui.painter().add(egui::Shape::Noop), ui.max_rect().left(), ui.scope_id().with(options[0].1));
            for (v, text) in options {
                let on = *value == *v;
                let g = ui.painter().layout_no_wrap((*text).into(), FontId::new(13.0, semi()), th.text.0);
                let (rect, r) = ui.allocate_exact_size(vec2(g.size().x + 24.0, 28.0), Sense::click());
                let t = ui.ctx().animate_bool(r.id.with("choisi"), on);
                let h = hover_t(ui, &r);
                if on {
                    let x = left + fx::glide(ui.ctx(), base.with("x"), rect.left() - left, 18.0);
                    let w = fx::glide(ui.ctx(), base.with("l"), rect.width(), 18.0);
                    let pill = Rect::from_min_size(pos2(x, rect.top()), vec2(w, rect.height()));
                    ui.painter().set(under, egui::epaint::RectShape::filled(pill, th.rad_small(), th.primary.0));
                } else {
                    ui.painter().rect_filled(rect, th.rad_small(), th.hover.0.gamma_multiply(h * 0.7));
                }
                let c = mix(th.text_dim.0, Theme::on(th.primary.0), t);
                ui.painter().galley_with_override_text_color(rect.center() - g.size() / 2.0, g, c);
                label_for(&r, text);
                if r.on_hover_cursor(CursorIcon::PointingHand).clicked() && !on {
                    *value = *v;
                    changed = true;
                }
            }
        });
    });
    glass::rim(ui.painter(), th, out.response.rect, th.radius, 0.6);
    changed
}

pub fn toggle(ui: &mut Ui, th: &Theme, on: &mut bool, text: &str) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        let (rect, mut r) = ui.allocate_exact_size(vec2(40.0, 24.0), Sense::click());
        let l = ui.add(egui::Label::new(text).sense(Sense::click())).on_hover_cursor(CursorIcon::PointingHand);
        if r.clicked() || l.clicked() {
            *on = !*on;
            r.mark_changed();
            changed = true;
        }
        let t = ui.ctx().animate_bool(r.id, *on);
        let bg = mix(th.selected.0, th.primary.0, t);
        ui.painter().rect_filled(rect, CornerRadius::same(12), bg);
        ui.painter().circle_filled(pos2(egui::lerp(rect.left() + 12.0..=rect.right() - 12.0, t), rect.center().y), 8.5, Theme::on(bg));
        focus_ring(ui, &r, rect, CornerRadius::same(12), th);
        let (state, text) = (*on, text.to_owned());
        r.widget_info(move || egui::WidgetInfo::selected(egui::Role::CheckBox, true, state, &text));
        r.on_hover_cursor(CursorIcon::PointingHand);
    });
    changed
}

/// Geste commun aux barres : valeur montrée, valeur choisie pendant ou à la fin du geste, et fin du geste.
struct Drag {
    rect: Rect,
    r: Response,
    shown: f32,
    live: Option<f32>,
    held: bool,
    done: bool,
}
fn drag_value(ui: &mut Ui, id: &str, value: f32, size: Vec2, name: &str) -> Drag {
    let (rect, r) = ui.allocate_exact_size(size, Sense::click_and_drag());
    let id = ui.scope_id().with(id);
    let dragging: Option<f32> = ui.data(|d| d.get_temp(id));
    let mut live = None;
    if let Some(p) = r.interact_pointer_pos().filter(|_| r.is_pointer_button_down_on() || r.dragged() || r.clicked()) {
        let v = ((p.x - rect.left()) / rect.width()).clamp(0.0, 1.0);
        ui.data_mut(|d| d.insert_temp(id, v));
        live = Some(v);
    }
    let done = r.drag_stopped() || r.clicked();
    let shown = live.or(dragging).unwrap_or(value).clamp(0.0, 1.0);
    let held = r.is_pointer_button_down_on() || r.dragged();
    if done || !held {
        ui.data_mut(|d| d.remove_temp::<f32>(id));
    }
    let name = name.to_owned();
    r.widget_info(move || egui::WidgetInfo::slider(true, shown as f64, &name));
    // `dragging` couvre l'image où le bouton est relâché sans position.
    let live = live.or(if done { dragging } else { None });
    Drag { rect, r: r.on_hover_cursor(CursorIcon::PointingHand), shown, live, held, done }
}

/// Barre droite, pour le volume.
pub fn bar(ui: &mut Ui, th: &Theme, id: &str, value: f32, width: f32, name: &str) -> (Option<f32>, bool) {
    let d = drag_value(ui, id, value, vec2(width, 20.0), name);
    let t = ui.ctx().animate_bool_responsive(d.r.id.with("survol"), d.r.hovered() || d.held);
    let track = Rect::from_center_size(d.rect.center(), vec2(d.rect.width(), 4.0));
    let x = egui::lerp(track.left()..=track.right(), d.shown);
    ui.painter().rect_filled(track, 2, th.selected.0);
    ui.painter().rect_filled(Rect::from_min_max(track.min, pos2(x, track.bottom())), 2, th.primary.0);
    ui.painter().rect_filled(Rect::from_center_size(pos2(x, track.center().y), vec2(4.0, 10.0 + 4.0 * t)), 2, th.text.0);
    (d.live, d.done)
}

/// Barre d'avancement : la partie écoutée est une vague, comme le logo. Elle avance pendant la
/// lecture, s'aplatit en pause, et le survol montre le moment visé. `always` la laisse avancer
/// même quand une autre fenêtre est active.
pub fn wave_bar(ui: &mut Ui, th: &Theme, value: f32, width: f32, playing: bool, total_ms: u64, always: bool) -> (Option<f32>, bool) {
    const LENGTH: f32 = 30.0;
    let d = drag_value(ui, "avancement", value, vec2(width, 24.0), "Avancement");
    let (rect, y) = (d.rect, d.rect.center().y);
    let ctx = ui.ctx().clone();
    let t = ctx.animate_bool_responsive(d.r.id.with("survol"), d.r.hovered() || d.held);
    // Après un saut, le curseur glisse jusqu'à sa place ; sous la souris, il la suit exactement.
    let (id, target) = (d.r.id.with("place"), d.shown * rect.width());
    if d.held {
        fx::put(&ctx, id, target);
    }
    let x = rect.left() + fx::glide(&ctx, id, target, 16.0);

    let pointed = d.r.hover_pos().filter(|_| total_ms > 0).map(|p| p.x.clamp(rect.left(), rect.right()));
    let gap = 6.0;
    if x + gap < rect.right() {
        ui.painter().hline(x + gap..=rect.right(), y, Stroke::new(3.0, th.selected.0));
        if let Some(p) = pointed.filter(|p| *p > x + gap) {
            ui.painter().hline(x + gap..=p, y, Stroke::new(3.0, mix(th.selected.0, th.primary.0, 0.55 * t)));
        }
        ui.painter().circle_filled(pos2(rect.right(), y), 1.5, th.selected.0);
    }

    let moving = playing && !d.held && th.animation > 0.0;
    let height = 3.6 * ctx.animate_bool_with_time(d.r.id.with("vague"), playing, 0.35 * th.animation);
    let end = x - gap;
    if end > rect.left() + 1.0 {
        // La vague défile vers le curseur, et s'arrête où elle est quand la musique s'arrête.
        let (phase, dt) = (d.r.id.with("phase"), ui.input(|i| i.stable_dt).min(0.1));
        let mut shift = ui.data(|d| d.get_temp::<f32>(phase)).unwrap_or(0.0);
        if moving {
            shift = (shift + dt * 0.8).fract();
            ui.data_mut(|d| d.insert_temp(phase, shift));
        }
        let steps = ((end - rect.left()) / 2.0).ceil().max(1.0) as usize;
        let pts: Vec<_> = (0..=steps)
            .map(|k| {
                let px = egui::lerp(rect.left()..=end, k as f32 / steps as f32);
                // Les deux bouts rejoignent la ligne droite.
                let ease = ((px - rect.left()).min(end - px) / 14.0).clamp(0.0, 1.0);
                pos2(px, y - (((px - rect.left()) / LENGTH - shift) * std::f32::consts::TAU).sin() * height * ease)
            })
            .collect();
        let (from, to, left, span) = (th.secondary.0, th.primary.0, rect.left(), (end - rect.left()).max(1.0));
        for e in [(pts[0], from), (pts[steps], to)] {
            ui.painter().circle_filled(e.0, 1.75, e.1);
        }
        ui.painter().line(pts, egui::epaint::PathStroke::new_uv(3.5, move |_, p| mix(from, to, (p.x - left) / span)));
        if moving && height > 0.0 && (always || ui.input(|i| i.focused)) {
            ctx.request_repaint_after_secs(1.0 / 30.0);
        }
    }
    ui.painter().rect_filled(Rect::from_center_size(pos2(x, y), vec2(4.0, 14.0 + 5.0 * t)), 2, th.text.0);

    if let Some(px) = pointed.or(d.held.then_some(x)).filter(|_| t > 0.0 && total_ms > 0) {
        let ms = ((px - rect.left()) / rect.width() * total_ms as f32) as u64;
        let mut p = ctx.layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::unique("moment")));
        p.set_opacity(t);
        let g = p.layout_no_wrap(clock(ms), FontId::new(12.5, semi()), th.text.0);
        let b = Rect::from_center_size(pos2(px, y - 25.0), g.size() + vec2(16.0, 8.0));
        p.rect(b, th.rad_small(), th.bg.0, Stroke::new(1.0, th.line.0), StrokeKind::Inside);
        p.galley(b.center() - g.size() / 2.0, g, th.text.0);
    }
    (d.live, d.done)
}

pub fn field(ui: &mut Ui, th: &Theme, text: &mut String, hint: &str, ic: &str, width: f32, password: bool) -> Response {
    let out = egui::Frame::new().fill(th.card.0).corner_radius(th.rad()).inner_margin(egui::Margin::symmetric(12, 7)).show(ui, |ui| {
        ui.spacing_mut().interact_size.y = 22.0;
        ui.horizontal(|ui| {
            if !ic.is_empty() {
                ui.label(egui::RichText::new(ic).size(16.0).color(th.text_dim.0));
            }
            let w = (width - if ic.is_empty() { 24.0 } else { 50.0 }).max(40.0);
            ui.add(egui::TextEdit::singleline(text).hint_text(egui::RichText::new(hint).color(th.text_dim.0)).frame(egui::Frame::NONE).password(password).desired_width(w).min_size(vec2(0.0, 22.0)).align(Align2::LEFT_CENTER))
        })
        .inner
    });
    let t = ui.ctx().animate_bool(out.inner.id.with("bord"), out.inner.has_focus());
    ui.painter().rect_stroke(out.response.rect, th.rad(), Stroke::new(1.0, mix(th.line.0, th.primary.0, t)), StrokeKind::Inside);
    glass::rim(ui.painter(), th, out.response.rect, th.radius, 0.6);
    out.inner
}

/// Pochette sans aucun effet dessus : Spotify demande de ne pas la modifier.
pub fn cover(ui: &Ui, images: &mut Images, th: &Theme, url: Option<&str>, rect: Rect, round: bool, ic: &str) {
    let rad = if round { CornerRadius::same(255) } else { CornerRadius::same(if rect.width() > 90.0 { 8 } else { 4 }) };
    let tex = url.and_then(|u| images.get(u));
    let t = ui.ctx().animate_bool(egui::Id::unique(("pochette", url, rect.width() as i32)), tex.is_some());
    if t < 1.0 {
        ui.painter().rect_filled(rect, rad, th.selected.0);
        if url.is_none() {
            ui.painter().text(rect.center(), Align2::CENTER_CENTER, ic, FontId::proportional(rect.width() * 0.42), th.text_dim.0);
        }
    }
    if let Some(id) = tex {
        egui::Image::new((id, rect.size())).corner_radius(rad).tint(Color32::WHITE.gamma_multiply(t)).paint_at(ui, rect);
    }
}

/// Texte sur une ligne, coupé avec « … » ; le texte complet s'affiche au survol.
pub fn line(ui: &Ui, rect: Rect, text: &str, font: FontId, color: Color32) -> Rect {
    let mut job = egui::text::LayoutJob::simple_singleline(text.into(), font, color);
    job.wrap = egui::text::TextWrapping::truncate_at_width(rect.width().max(0.0));
    let g = ui.painter().layout_job(job);
    let r = Rect::from_min_size(pos2(rect.left(), rect.center().y - g.size().y / 2.0), g.size());
    let cut = g.elided;
    ui.painter().with_clip_rect(rect.expand(1.0).intersect(ui.clip_rect())).galley(r.min, g, color);
    if cut {
        ui.interact(r, ui.scope_id().with(("coupe", text, rect.left() as i32, rect.top() as i32)), Sense::hover()).on_hover_text(text);
    }
    r
}
/// Texte cliquable, souligné au survol.
pub fn link(ui: &Ui, rect: Rect, text: &str, font: FontId, color: Color32, hover: Color32, id: impl std::hash::Hash + std::fmt::Debug) -> Response {
    let mut job = egui::text::LayoutJob::simple_singleline(text.into(), font, Color32::PLACEHOLDER);
    job.wrap = egui::text::TextWrapping::truncate_at_width(rect.width().max(0.0));
    let g = ui.painter().layout_job(job);
    let r = Rect::from_min_size(pos2(rect.left(), rect.center().y - g.size().y / 2.0), g.size());
    let resp = ui.interact(r.intersect(rect), ui.scope_id().with(id), Sense::click());
    let t = hover_t(ui, &resp);
    let c = mix(color, hover, t);
    if t > 0.0 {
        ui.painter().hline(r.x_range(), r.bottom() - 1.0, Stroke::new(1.0, c.gamma_multiply(t)));
    }
    let cut = g.elided;
    ui.painter().galley_with_override_text_color(r.min, g, c);
    label_for(&resp, text);
    let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
    if cut { resp.on_hover_text(text) } else { resp }
}

pub struct Tile<'a> {
    pub title: &'a str,
    pub sub: &'a str,
    pub cover: Option<&'a str>,
    pub round: bool,
    pub ic: &'a str,
}
/// Carte avec pochette. Le bouton de lecture apparaît sous l'image, jamais dessus.
pub fn tile(ui: &mut Ui, cx: &mut Cx, t: Tile, w: f32, can_play: bool) -> (bool, bool) {
    let (rect, r) = ui.allocate_exact_size(vec2(w, w + 58.0), Sense::click());
    if !ui.is_rect_visible(rect) {
        return (false, false);
    }
    let over = ui.rect_contains_pointer(rect);
    let h = ui.ctx().animate_bool_responsive(r.id.with("survol"), over || r.has_focus());
    let th = cx.th;
    ui.painter().rect(rect, th.rad(), mix(th.panel.0, th.card.0, 0.45 + 0.55 * h), Stroke::new(1.0, th.line.0.gamma_multiply(0.35 + 0.65 * h)), StrokeKind::Inside);
    glass::rim(ui.painter(), th, rect, th.radius, 0.55 + 0.45 * h);
    let img = Rect::from_min_size(rect.min + Vec2::splat(10.0), Vec2::splat(w - 20.0));
    cover(ui, cx.images, th, t.cover, img, t.round, t.ic);
    let play_w = if can_play { 38.0 * h } else { 0.0 };
    let text = Rect::from_min_max(pos2(img.left(), img.bottom() + 8.0), pos2(img.right() - play_w, rect.bottom() - 8.0));
    line(ui, Rect::from_min_size(text.min, vec2(text.width(), 22.0)), t.title, FontId::new(14.0, semi()), th.text.0);
    line(ui, Rect::from_min_size(text.min + vec2(0.0, 21.0), vec2(text.width(), 18.0)), t.sub, FontId::proportional(12.5), th.text_dim.0);
    let mut play = false;
    if can_play && h > 0.05 {
        let b = Rect::from_center_size(pos2(img.right() - 15.0, text.center().y - 2.0), Vec2::splat(32.0));
        let pr = ui.interact(b, r.id.with("lire"), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
        let c = if pr.hovered() { th.secondary.0 } else { th.primary.0 };
        ui.painter().circle_filled(b.center(), 16.0 * h, c);
        ui.painter().text(b.center(), Align2::CENTER_CENTER, icon::PLAY, FontId::new(15.0 * h.max(0.1), fill()), Theme::on(c));
        label_for(&pr, &format!("Lire {}", t.title));
        play = pr.clicked();
    }
    focus_ring(ui, &r, rect, th.rad(), th);
    label_for(&r, t.title);
    (r.on_hover_cursor(CursorIcon::PointingHand).clicked() && !play, play)
}

pub fn section(ui: &mut Ui, text: &str) {
    ui.add_space(14.0);
    ui.label(egui::RichText::new(text).font(FontId::new(19.0, semi())));
    ui.add_space(4.0);
}
pub fn dim(ui: &mut Ui, th: &Theme, text: &str) -> Response {
    ui.label(egui::RichText::new(text).color(th.text_dim.0))
}
pub fn empty(ui: &mut Ui, th: &Theme, ic: &str, title: &str, text: &str) {
    ui.add_space((ui.available_height() * 0.28).min(160.0));
    ui.vertical_centered(|ui| {
        ui.label(egui::RichText::new(ic).size(44.0).color(th.primary.0));
        ui.add_space(6.0);
        ui.label(egui::RichText::new(title).font(FontId::new(19.0, semi())));
        ui.set_max_width(420.0);
        dim(ui, th, text);
    });
}
/// Lignes grises animées pendant un chargement.
pub fn skeleton(ui: &mut Ui, th: &Theme, rows: usize) {
    let pulse = (ui.input(|i| i.time) * 2.4).sin() as f32 * 0.5 + 0.5;
    for i in 0..rows {
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), th.row_height - 8.0), Sense::hover());
        let c = mix(th.panel.0, th.hover.0, 0.4 + 0.4 * pulse);
        let sq = Rect::from_min_size(rect.min + vec2(44.0, 3.0), Vec2::splat(rect.height() - 6.0));
        ui.painter().rect_filled(sq, 4, c);
        let w = 130.0 + (i * 53 % 110) as f32;
        ui.painter().rect_filled(Rect::from_min_size(pos2(sq.right() + 12.0, rect.center().y - 13.0), vec2(w, 10.0)), 4, c);
        ui.painter().rect_filled(Rect::from_min_size(pos2(sq.right() + 12.0, rect.center().y + 5.0), vec2(w * 0.6, 8.0)), 4, c);
    }
    ui.ctx().request_repaint_after_secs(0.05);
}

/// Logo de Waves, dessiné net à toutes les tailles.
pub fn logo(ui: &Ui, center: egui::Pos2, size: f32) {
    use crate::{LOGO_ROUND, WAVE_THICK, wave_point};
    let p = ui.painter();
    let r = Rect::from_center_size(center, Vec2::splat(size));
    // Le filet discret garde le carré visible sur un thème noir.
    p.rect(r, CornerRadius::same((size * LOGO_ROUND) as u8), Color32::BLACK, Stroke::new(1.0, Color32::from_white_alpha(38)), StrokeKind::Inside);
    for i in 0..2 {
        let pts: Vec<_> = (0..=48).map(|k| k as f32 / 48.0).map(|u| wave_point(i, u)).map(|(x, y)| center + vec2(x, y) * size).collect();
        for e in [pts[0], pts[48]] {
            p.circle_filled(e, size * WAVE_THICK / 2.0, Color32::WHITE);
        }
        p.line(pts, Stroke::new(size * WAVE_THICK, Color32::WHITE));
    }
}

