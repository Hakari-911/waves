//! Page « Disposition » : une maquette dont on attrape les blocs, des dispositions prêtes, et des listes à ordonner.
use super::*;
use crate::app::App;
use crate::layout::{self, Block, Icon, Layout, Order, Part};
use eframe::egui::Painter;

pub fn page(app: &mut App, ui: &mut Ui, th: &Theme) {
    let before = (app.cfg.layout.clone(), app.cfg.library_hidden);
    ready(app, ui, th);
    ui.add_space(12.0);
    ui.label(egui::RichText::new("Attrape un bloc et pose-le ailleurs").font(FontId::new(15.0, semi())));
    model(app, ui, th);
    ui.add_space(4.0);
    let mut shown = !app.cfg.library_hidden;
    if toggle(ui, th, &mut shown, "Montrer la colonne des playlists") {
        app.cfg.library_hidden = !shown;
    }
    toggle(ui, th, &mut app.cfg.layout.swapped, "Dans le lecteur, titre à droite et boutons à gauche");
    ui.add_space(10.0);
    lists(app, ui, th);
    ui.add_space(12.0);
    if (app.cfg.layout != Layout::default() || app.cfg.library_hidden) && button(ui, th, icon::ARROW_COUNTER_CLOCKWISE, "Remettre comme au départ", Kind::Quiet).clicked() {
        (app.cfg.layout, app.cfg.library_hidden) = (Layout::default(), false);
    }
    // Pendant un glissé, tout suit à l'écran ; le fichier n'est écrit qu'une fois lâché.
    let id = egui::Id::unique("disposition-changee");
    let dirty = before != (app.cfg.layout.clone(), app.cfg.library_hidden) || ui.data(|d| d.get_temp(id)).unwrap_or(false);
    let held = ui.input(|i| i.pointer.any_down());
    ui.data_mut(|d| d.insert_temp(id, dirty && held));
    if dirty && !held {
        app.acts.push(Action::SaveConfig);
    }
}

/// Vignettes des dispositions toutes prêtes.
fn ready(app: &mut App, ui: &mut Ui, th: &Theme) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::splat(10.0);
        let wide = ((ui.available_width() - 52.0) / 6.0).clamp(90.0, 108.0);
        for (name, l, library) in layout::presets() {
            let on = app.cfg.layout == l && app.cfg.library_hidden != library;
            let (rect, r) = ui.allocate_exact_size(vec2(wide, 84.0), Sense::click());
            let h = hover_t(ui, &r);
            ui.painter().rect(rect, th.rad_small(), mix(th.card.0, th.hover.0, h), Stroke::new(if on { 2.0 } else { 1.0 }, if on { th.primary.0 } else { mix(th.line.0, th.primary.0, h) }), StrokeKind::Inside);
            let all = Rect::from_min_size(rect.min + vec2(8.0, 8.0), vec2(wide - 16.0, 50.0));
            ui.painter().rect_filled(all, 4, th.bg.0);
            for (b, r) in places(&l, library, all) {
                block(ui.painter(), th, b, r.shrink(1.0), &l, true, 1.0);
            }
            ui.painter().text(pos2(rect.center().x, rect.bottom() - 13.0), Align2::CENTER_CENTER, name, FontId::new(12.5, semi()), if on { th.primary.0 } else { th.text.0 });
            label_for(&r, name);
            if r.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                (app.cfg.layout, app.cfg.library_hidden) = (l, !library);
            }
        }
    });
}
pub fn places(l: &Layout, library: bool, all: Rect) -> Vec<(Block, Rect)> {
    let at = |x: f32, y: f32| all.min + all.size() * vec2(x, y);
    l.sketch(library).into_iter().map(|(b, r)| (b, Rect::from_min_max(at(r[0], r[1]), at(r[2], r[3])))).collect()
}
fn name(b: Block) -> &'static str {
    match b { Block::Search => "Recherche", Block::Rail => "Icônes", Block::Library => "Playlists", Block::Player => "Lecteur", Block::Page => "Page" }
}
/// Un bloc en miniature. `small` : sans texte, pour les vignettes.
pub fn block(p: &Painter, th: &Theme, b: Block, r: Rect, l: &Layout, small: bool, alpha: f32) {
    let c = |c: Color32, k: f32| c.gamma_multiply(alpha * k);
    let rad = CornerRadius::same(if small { 2 } else { 8 });
    let ground = match b { Block::Page => th.panel.0, Block::Library => mix(th.panel.0, th.selected.0, 0.5), Block::Player => mix(th.selected.0, th.primary.0, 0.18), Block::Search => mix(th.panel.0, th.hover.0, 0.7), Block::Rail => mix(th.selected.0, th.primary.0, 0.45) };
    p.rect(r, rad, c(ground, 1.0), Stroke::new(if small { 0.0 } else { 1.0 }, c(th.line.0, 1.0)), StrokeKind::Inside);
    if small {
        return;
    }
    let ink = c(th.text.0, 0.9);
    let bar = |x: f32, y: f32, w: f32, h: f32, k: f32| { p.rect_filled(Rect::from_min_size(pos2(x, y), vec2(w, h)), (h / 2.0) as u8, c(th.text_dim.0, k)); };
    match b {
        Block::Search => {
            let w = (r.width() * 0.4).min(220.0);
            p.rect_filled(Rect::from_center_size(r.center(), vec2(w, r.height() * 0.5)), 10, c(th.text_dim.0, 0.25));
            p.text(r.center(), Align2::CENTER_CENTER, format!("{}  Recherche", icon::MAGNIFYING_GLASS), FontId::proportional(11.5), ink);
        }
        Block::Rail => {
            let (a, z) = l.groups();
            let tall = r.height() > r.width();
            let (from, to) = if tall { (r.top() + 6.0, r.bottom() - 6.0) } else { (r.left() + 10.0, r.right() - 10.0) };
            let step = 24.0f32.min((to - from) / (a.len() + z.len()).max(1) as f32);
            let start = if !tall && z.is_empty() { (from + to - step * a.len() as f32) / 2.0 } else { from };
            let spots = (0..a.len()).map(|k| start + step * (k as f32 + 0.5)).chain((0..z.len()).map(|k| to - step * (z.len() - k) as f32 + step / 2.0));
            for (i, at) in a.iter().chain(&z).zip(spots) {
                let c = if tall { pos2(r.center().x, at) } else { pos2(at, r.center().y) };
                p.text(c, Align2::CENTER_CENTER, pages::rail_item(*i).0, FontId::proportional((step * 0.62).min(14.0)), ink);
            }
        }
        Block::Library => {
            p.text(r.left_top() + vec2(9.0, 8.0), Align2::LEFT_TOP, "Playlists", FontId::new(11.5, semi()), ink);
            for k in 0..((r.height() - 34.0) / 21.0).max(0.0) as usize {
                let y = r.top() + 28.0 + k as f32 * 21.0;
                p.rect_filled(Rect::from_min_size(pos2(r.left() + 9.0, y), Vec2::splat(15.0)), 3, c([th.secondary.0, th.tertiary.0, th.alternate.0, th.info.0][k % 4], 0.8));
                bar(r.left() + 30.0, y + 5.0, (r.width() - 42.0) * [0.9, 0.6, 0.75][k % 3], 5.0, 0.6);
            }
        }
        Block::Player => {
            let y = r.center().y;
            let x = if l.swapped { r.right() - 92.0 } else { r.left() + 10.0 };
            p.rect_filled(Rect::from_center_size(pos2(x + 11.0, y), Vec2::splat(22.0)), 4, c(th.secondary.0, 0.9));
            bar(x + 28.0, y - 7.0, 50.0, 5.0, 0.9);
            bar(x + 28.0, y + 3.0, 34.0, 4.0, 0.5);
            p.circle_filled(r.center() - vec2(0.0, 5.0), 9.0, c(th.primary.0, 1.0));
            bar(r.center().x - r.width() * 0.16, r.bottom() - 8.0, r.width() * 0.32, 3.0, 0.6);
            let tools: Vec<_> = l.tools.iter().filter(|x| x.1).collect();
            for (k, (t, _)) in tools.iter().enumerate() {
                let x = if l.swapped { r.left() + 16.0 + k as f32 * 18.0 } else { r.right() - 16.0 - (tools.len() - 1 - k) as f32 * 18.0 };
                p.text(pos2(x, y), Align2::CENTER_CENTER, player::tool_name(*t).0, FontId::proportional(12.0), ink);
            }
        }
        Block::Page => {
            let shown: Vec<Part> = l.home.iter().filter(|x| x.1).map(|x| x.0).collect();
            let step = (r.height() - 20.0) / shown.len().max(1) as f32;
            for (k, part) in shown.iter().enumerate() {
                let y = r.top() + 12.0 + k as f32 * step;
                p.text(pos2(r.left() + 14.0, y), Align2::LEFT_TOP, part_name(*part).1, FontId::new(11.0, semi()), ink);
                let (n, h) = match part { Part::Resume => (3, 14.0f32), Part::Playlists => (5, 26.0), Part::Artists => (5, 26.0), Part::Tracks => (1, 8.0) };
                let (w, h) = ((r.width() - 28.0 - 6.0 * (n - 1) as f32) / n as f32, h.min(step - 22.0).max(3.0));
                for i in 0..n {
                    let cell = Rect::from_min_size(pos2(r.left() + 14.0 + i as f32 * (w + 6.0), y + 17.0), vec2(w, h));
                    if *part == Part::Artists { p.circle_filled(cell.center(), h.min(w) / 2.0, c(th.text_dim.0, 0.3)) } else { p.rect_filled(cell, 4, c(th.text_dim.0, 0.3)) };
                }
            }
        }
    }
}
fn part_name(p: Part) -> (&'static str, &'static str) {
    match p {
        Part::Resume => (icon::CLOCK_COUNTER_CLOCKWISE, "Reprendre l'écoute"),
        Part::Playlists => (icon::PLAYLIST, "Tes playlists"),
        Part::Tracks => (icon::MUSIC_NOTES, "Tes titres du mois"),
        Part::Artists => (icon::USERS_THREE, "Tes artistes du mois"),
    }
}

fn model(app: &mut App, ui: &mut Ui, th: &Theme) {
    let w = (ui.available_width() - 4.0).min(620.0);
    let (all, _) = ui.allocate_exact_size(vec2(w, w * 0.6), Sense::hover());
    let (ctx, id) = (ui.ctx().clone(), egui::Id::unique("maquette"));
    let library = !app.cfg.library_hidden;
    ui.painter().rect(all.expand(4.0), CornerRadius::same(12), th.bg.0, Stroke::new(1.0, th.line.0), StrokeKind::Outside);
    let mut next = app.cfg.layout.clone();
    let mut held = None;
    for (b, r) in places(&app.cfg.layout, library, all).into_iter().filter(|x| x.0 != Block::Page) {
        let resp = ui.interact(r, id.with(name(b)), Sense::drag()).on_hover_cursor(CursorIcon::Grab);
        label_for(&resp, name(b));
        if let Some(at) = resp.interact_pointer_pos().filter(|_| resp.dragged() || resp.drag_stopped()) {
            let k = (at - all.min) / all.size();
            // Loin de la maquette, on abandonne : le bloc revient à sa place.
            if all.expand(50.0).contains(at) {
                next = app.cfg.layout.drop(b, k.x.clamp(0.0, 1.0), k.y.clamp(0.0, 1.0));
            }
            if resp.drag_stopped() {
                app.cfg.layout = next.clone();
            } else {
                held = Some((b, at, r.size()));
                ctx.set_cursor_icon(CursorIcon::Grabbing);
            }
        }
        if resp.hovered() && held.is_none() {
            resp.on_hover_text_at_pointer(name(b));
        }
    }
    // Les autres blocs s'écartent déjà, en glissant ; la place d'arrivée se dessine en creux.
    for (b, r) in places(&next, library, all) {
        let go = |k: &str, v: f32| fx::glide(&ctx, id.with((name(b), k)), v, 18.0);
        let r = Rect::from_min_max(pos2(all.left() + go("g", r.left() - all.left()), all.top() + go("h", r.top() - all.top())), pos2(all.left() + go("d", r.right() - all.left()), all.top() + go("b", r.bottom() - all.top()))).shrink(3.0);
        if held.is_some_and(|x| x.0 == b) {
            ui.painter().rect(r, CornerRadius::same(8), th.primary.0.gamma_multiply(0.16), Stroke::new(2.0, th.primary.0), StrokeKind::Inside);
        } else {
            block(ui.painter(), th, b, r, &next, false, 1.0);
        }
    }
    if let Some((b, at, size)) = held {
        let p = ctx.layer_painter(egui::LayerId::new(egui::Order::Tooltip, id.with("tenu")));
        // Un bloc long est tenu en plus petit : il ne cache pas la maquette.
        let r = Rect::from_center_size(at, size.min(vec2(all.width() * 0.45, all.height() * 0.45)));
        p.add(egui::Shadow { offset: [0, 8], blur: 24, spread: 0, color: Color32::from_black_alpha(120) }.as_shape(r, CornerRadius::same(8)));
        p.rect_filled(r, CornerRadius::same(8), th.bg.0.gamma_multiply(0.85));
        block(&p, th, b, r, &next, false, 0.92);
        ctx.request_repaint();
    }
}

fn lists(app: &mut App, ui: &mut Ui, th: &Theme) {
    let icons = |i: Icon| if i == Icon::Gap { (icon::ARROWS_OUT_LINE_HORIZONTAL, "Espace") } else { let x = pages::rail_item(i); (x.0, x.1) };
    let l = &mut app.cfg.layout;
    let wide = ui.available_width() > 640.0;
    let w = if wide { (ui.available_width() - 32.0) / 3.0 } else { ui.available_width().min(340.0) };
    let mut show = |ui: &mut Ui| {
        ui.vertical(|ui| {
            ui.set_width(w);
            sortable(ui, th, "Icônes", w, &mut l.icons, icons);
        });
        ui.vertical(|ui| {
            ui.set_width(w);
            sortable(ui, th, "Accueil", w, &mut l.home, part_name);
        });
        ui.vertical(|ui| {
            ui.set_width(w);
            sortable(ui, th, "Boutons du lecteur", w, &mut l.tools, player::tool_name);
        });
    };
    if wide {
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 16.0;
            show(ui);
        });
    } else {
        show(ui);
    }
    dim(ui, th, "L'œil cache ou remontre un élément. Dans les icônes, ce qui est sous « Espace » va à l'autre bout de la barre ; sans lui, une barre couchée se range au milieu.");
}
/// Liste dont on glisse les lignes. L'ordre change dès qu'on passe une voisine, qui s'écarte.
fn sortable<T: Copy + PartialEq + std::fmt::Debug>(ui: &mut Ui, th: &Theme, title: &str, w: f32, list: &mut Order<T>, name: impl Fn(T) -> (&'static str, &'static str)) {
    const STEP: f32 = 38.0;
    ui.label(egui::RichText::new(title).font(FontId::new(15.0, semi())));
    let (all, _) = ui.allocate_exact_size(vec2(w, STEP * list.len() as f32), Sense::hover());
    let (ctx, id) = (ui.ctx().clone(), egui::Id::unique(("ordre", title)));
    let mut moved = None;
    for (n, (item, on)) in list.iter_mut().enumerate() {
        let id = id.with(format!("{item:?}"));
        let slot = Rect::from_min_size(all.min + vec2(0.0, n as f32 * STEP), vec2(w, STEP - 4.0));
        let r = ui.interact(slot, id, Sense::drag()).on_hover_cursor(CursorIcon::Grab);
        let grab = id.with("prise");
        if let (true, Some(p)) = (r.drag_started(), r.interact_pointer_pos()) {
            ctx.data_mut(|d| d.insert_temp(grab, p.y - slot.top()));
        }
        let mut y = n as f32 * STEP;
        let hold = r.dragged();
        if let (true, Some(p)) = (hold, r.interact_pointer_pos()) {
            y = (p.y - all.top() - ctx.data(|d| d.get_temp::<f32>(grab)).unwrap_or(0.0)).clamp(-6.0, all.height() - STEP + 6.0);
            fx::put(&ctx, id.with("y"), y);
            let to = ((y + STEP / 2.0) / STEP).max(0.0) as usize;
            if to != n {
                moved = Some((n, to));
            }
            ctx.set_cursor_icon(CursorIcon::Grabbing);
        } else {
            y = fx::glide(&ctx, id.with("y"), y, 20.0);
        }
        let rect = Rect::from_min_size(all.min + vec2(0.0, y), slot.size());
        let h = ctx.animate_bool_responsive(id.with("survol"), r.hovered() || hold);
        let (ic, text) = name(*item);
        let paint = |p: &Painter| {
            if hold {
                p.add(egui::Shadow { offset: [0, 5], blur: 16, spread: 0, color: Color32::from_black_alpha(110) }.as_shape(rect, th.rad_small()));
                p.rect_filled(rect, th.rad_small(), th.bg.0);
            }
            p.rect(rect, th.rad_small(), mix(th.card.0, th.hover.0, h), Stroke::new(1.0, if hold { th.primary.0 } else { th.line.0 }), StrokeKind::Inside);
            let ink = if *on { th.text.0 } else { th.text_dim.0.gamma_multiply(0.6) };
            p.text(pos2(rect.left() + 14.0, rect.center().y), Align2::CENTER_CENTER, icon::DOTS_SIX_VERTICAL, FontId::proportional(16.0), th.text_dim.0.gamma_multiply(0.5 + 0.5 * h));
            p.text(pos2(rect.left() + 36.0, rect.center().y), Align2::CENTER_CENTER, ic, FontId::proportional(16.0), ink);
            let mut job = egui::text::LayoutJob::simple_singleline(text.into(), FontId::proportional(13.0), ink);
            job.wrap = egui::text::TextWrapping::truncate_at_width(rect.width() - 84.0);
            let g = p.layout_job(job);
            p.galley(pos2(rect.left() + 50.0, rect.center().y - g.size().y / 2.0), g, ink);
        };
        if hold {
            // Tenue, elle passe au-dessus des autres.
            paint(&ui.painter().clone().with_layer_id(egui::LayerId::new(egui::Order::Foreground, id)));
        } else {
            paint(ui.painter());
        }
        label_for(&r, text);
        let eye = Rect::from_center_size(pos2(rect.right() - 19.0, rect.center().y), Vec2::splat(28.0));
        let e = ui.interact(eye, id.with("oeil"), Sense::click()).on_hover_cursor(CursorIcon::PointingHand).on_hover_text(if *on { "Cacher" } else { "Montrer" });
        if !hold {
            ui.painter().text(eye.center(), Align2::CENTER_CENTER, if *on { icon::EYE } else { icon::EYE_SLASH }, FontId::proportional(16.0), mix(th.text_dim.0, th.text.0, hover_t(ui, &e)));
        }
        label_for(&e, &format!("{} {text}", if *on { "Cacher" } else { "Montrer" }));
        if e.clicked() {
            *on = !*on;
        }
    }
    if let Some((from, to)) = moved {
        let to = to.min(list.len() - 1);
        let x = list.remove(from);
        list.insert(to, x);
        ctx.request_repaint();
    }
}
