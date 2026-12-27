//! Page « Égaliseur » : une courbe dont on tire les points, et des sons tout prêts.
use super::*;
use crate::app::App;
use crate::eq::{BANDS, MAX, PRESETS, State, response};

const RATE: f32 = 48_000.0;
fn name(f: f32) -> String {
    if f >= 1000.0 { format!("{:.0} kHz", f / 1000.0) } else { format!("{f:.0} Hz") }
}
fn db(g: f32) -> String {
    let g = (g * 2.0).round() / 2.0;
    if g == 0.0 { "0 dB".into() } else { format!("{g:+} dB").replace('.', ",") }
}

pub fn page(app: &mut App, ui: &mut Ui, th: &Theme) {
    let mut save = toggle(ui, th, &mut app.cfg.eq.on, "Utiliser l'égaliseur");
    ui.add_space(8.0);
    // Les sons tout prêts, et le sien.
    let e = &mut app.cfg.eq;
    let mut pick = None;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::splat(7.0);
        for (n, g) in PRESETS.iter().map(|(n, g)| (*n, *g)).chain(e.own.map(|g| ("À moi", g))) {
            let on = e.gains == g;
            let t = ui.painter().layout_no_wrap(n.into(), FontId::new(13.0, semi()), th.text.0);
            let (r, resp) = ui.allocate_exact_size(vec2(t.size().x + 26.0, 32.0), Sense::click());
            let (h, k) = (hover_t(ui, &resp), ui.ctx().animate_bool(resp.id.with("choisi"), on));
            let rad = CornerRadius::same(16);
            ui.painter().rect(r, rad, mix(mix(th.card.0, th.hover.0, h), th.primary.0, k), Stroke::new(1.0, mix(th.line.0, th.primary.0, k)), StrokeKind::Inside);
            ui.painter().galley_with_override_text_color(r.center() - t.size() / 2.0, t, mix(th.text.0, Theme::on(th.primary.0), k));
            focus_ring(ui, &resp, r, rad, th);
            label_for(&resp, n);
            if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                pick = Some(g);
            }
        }
    });
    if let Some(g) = pick {
        (e.gains, e.on, save) = (g, true, true);
    }
    ui.add_space(12.0);
    save |= curve(ui, th, e);
    if save {
        app.acts.push(Action::SaveConfig);
        app.mind_eq();
    }
    ui.add_space(8.0);
    match (app.cfg.eq.on, app.eq.as_ref().map(|e| e.state())) {
        (false, _) => { dim(ui, th, "Il est éteint : le son passe tel quel."); }
        (true, _) if app.cfg.output != "ce-pc" => { dim(ui, th, "La musique sort d'un autre appareil. L'égaliseur ne règle que le son de ce PC."); }
        (true, Some(State::Refused)) => super::video::notice(ui, th, th.warning.0, icon::WARNING_CIRCLE, "Windows n'a pas laissé Waves régler ce son : il passe tel quel. Waves réessaie tout seul.", |_| {}),
        (true, Some(State::On)) => { dim(ui, th, "En marche. Tire un point vers le haut ou le bas ; un double-clic le remet à zéro."); }
        (true, _) => { dim(ui, th, "Prêt : il s'applique dès que la musique joue. Tire un point vers le haut ou le bas ; un double-clic le remet à zéro."); }
    }
    dim(ui, th, "Seule ta musique change, pas les jeux ni Discord. Dans le mélangeur de Windows, le lecteur apparaît alors presque à zéro et c'est Waves qui joue : c'est normal, et tout est rendu quand tu l'éteins.");
}

/// Vrai quand un réglage est à enregistrer.
fn curve(ui: &mut Ui, th: &Theme, e: &mut crate::eq::Setting) -> bool {
    let (all, _) = ui.allocate_exact_size(vec2(ui.available_width(), 290.0), Sense::hover());
    let p = ui.painter().clone();
    p.rect(all, th.rad(), th.card.0, Stroke::new(1.0, th.line.0.gamma_multiply(0.7)), StrokeKind::Inside);
    glass::rim(&p, th, all, th.radius, 0.6);
    let area = Rect::from_min_max(all.min + vec2(48.0, 24.0), all.max - vec2(28.0, 40.0));
    let lit = ui.ctx().animate_bool(ui.scope_id().with("allume"), e.on);
    let y = |g: f32| area.center().y - g / (MAX * 1.12) * area.height() / 2.0;
    // Chaque octave a la même largeur.
    let (lo, hi) = (BANDS[0].log2() - 0.45, BANDS[9].log2() + 0.45);
    let x = |f: f32| egui::remap(f.log2(), lo..=hi, area.x_range());
    for g in [-12.0, -6.0, 0.0, 6.0, 12.0] {
        p.hline(area.x_range(), y(g), Stroke::new(1.0, th.line.0.gamma_multiply(if g == 0.0 { 0.9 } else { 0.4 })));
        p.text(pos2(area.left() - 10.0, y(g)), Align2::RIGHT_CENTER, if g == 0.0 { "0".into() } else { format!("{g:+.0}") }, FontId::proportional(11.5), th.text_dim.0);
    }
    // Les points glissent vers leur place quand on choisit un son tout prêt.
    let mut save = false;
    let mut shown = [0.0; 10];
    let mut held = [0.0; 10];
    for (i, f) in BANDS.iter().enumerate() {
        let id = ui.scope_id().with(("bande", i));
        let cx = x(*f);
        let w = area.width() / 10.6;
        let r = ui.interact(Rect::from_x_y_ranges(cx - w / 2.0..=cx + w / 2.0, area.top() - 14.0..=area.bottom() + 34.0), id, Sense::click_and_drag()).on_hover_cursor(CursorIcon::ResizeVertical);
        let now = e.gains[i];
        let mut set = |g: f32| {
            let g = ((g * 2.0).round() / 2.0).clamp(-MAX, MAX);
            if g != e.gains[i] {
                e.gains[i] = g;
                e.own = Some(e.gains);
                e.on = true;
            }
        };
        if r.double_clicked() {
            set(0.0);
            save = true;
        } else if let Some(at) = r.interact_pointer_pos().filter(|_| r.dragged() || r.is_pointer_button_down_on() && r.drag_started()) {
            set((area.center().y - at.y) / (area.height() / 2.0) * MAX * 1.12);
        }
        save |= r.drag_stopped();
        if r.has_focus() {
            let d = ui.input(|i| f32::from(i.key_pressed(egui::Key::ArrowUp)) - f32::from(i.key_pressed(egui::Key::ArrowDown)));
            if d != 0.0 {
                set(now + d * 0.5);
                save = true;
            }
            ui.memory_mut(|m| m.set_focus_lock_filter(r.id, egui::EventFilter { vertical_arrows: true, ..Default::default() }));
        }
        shown[i] = fx::glide(ui.ctx(), id.with("place"), e.gains[i], if r.dragged() { 60.0 } else { 14.0 });
        held[i] = ui.ctx().animate_bool(id.with("tenu"), r.dragged() || r.hovered() || r.has_focus());
        let (enabled, value) = (r.enabled(), f64::from(e.gains[i]));
        r.widget_info(move || { let mut w = egui::WidgetInfo::labeled(egui::Role::Slider, enabled, name(BANDS[i])); w.value = Some(value); w });
    }
    let ink = mix(th.text_dim.0, th.primary.0, lit);
    let n = 150;
    let line: Vec<_> = (0..=n).map(|k| { let f = 2f32.powf(egui::lerp(lo..=hi, k as f32 / n as f32)); pos2(x(f), y(response(&shown, f, RATE).clamp(-MAX * 1.1, MAX * 1.1))) }).collect();
    // Sous la courbe, la couleur s'efface vers la ligne du zéro.
    let mut m = egui::Mesh::default();
    for q in &line {
        let far = ((q.y - y(0.0)).abs() / (area.height() / 2.0)).min(1.0);
        m.colored_vertex(*q, ink.gamma_multiply(0.10 + 0.34 * far));
        m.colored_vertex(pos2(q.x, y(0.0)), ink.gamma_multiply(0.03));
    }
    for k in 0..n as u32 * 2 {
        m.add_triangle(k, k + 1, k + 2);
    }
    p.add(m);
    p.line(line, Stroke::new(2.5, ink));
    for (i, f) in BANDS.iter().enumerate() {
        let c = pos2(x(*f), y(shown[i]));
        let h = held[i];
        p.vline(c.x, c.y.min(y(0.0))..=c.y.max(y(0.0)), Stroke::new(1.0 + h, ink.gamma_multiply(0.25 + 0.35 * h)));
        p.circle_filled(c, 7.0 + 3.0 * h, th.card.0);
        p.circle(c, 5.5 + 2.5 * h, mix(ink, th.text.0, 0.25 * h), Stroke::new(1.5, th.card.0));
        p.text(pos2(c.x, area.bottom() + 20.0), Align2::CENTER_CENTER, name(*f), FontId::proportional(11.5), mix(th.text_dim.0, th.text.0, h));
        if h > 0.0 {
            // Tout en haut, le nombre passe à côté du point au lieu de couvrir la courbe.
            let side = if c.y < area.top() + 16.0 { vec2(if i < 8 { 40.0 } else { -40.0 }, -4.0) } else { vec2(0.0, -22.0) };
            p.text(c + side, Align2::CENTER_CENTER, db(e.gains[i]), FontId::new(13.0, semi()), th.text.0.gamma_multiply(h));
        }
    }
    save
}
