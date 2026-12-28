//! Éditeur de thèmes : couleurs, formes et galerie.
use super::*;
use crate::app::App;
use crate::theme::{self, FONTS};

pub fn show(app: &mut App, ui: &mut Ui) {
    let th = app.th.clone();
    let mut d = app.editor.draft.clone();
    let before = d.clone();
    app.editor.settle();
    if app.editor.tab < 2 {
        super::colors::keys(app, ui.ctx());
    }
    egui::ScrollArea::vertical().id_salt(("themes", app.editor.tab)).auto_shrink(false).show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("Thèmes").font(FontId::new(26.0, semi())));
            ui.add_space(14.0);
            segmented(ui, &th, &mut app.editor.tab, &[(0, "Couleurs"), (1, "Police et formes"), (2, "Galerie"), (3, "Fonds")]);
        });
        ui.horizontal(|ui| {
            dim(ui, &th, &format!("Thème actif : {}", d.name));
            if theme::is_preset(&d.name) {
                dim(ui, &th, "· le modifier crée ta propre version");
            }
        });
        ui.add_space(4.0);
        if app.editor.tab == 3 {
            super::backs::show(app, ui, &th);
            ui.add_space(24.0);
            return;
        }
        ui.horizontal_wrapped(|ui| {
            if button(ui, &th, icon::FOLDER_OPEN, "Importer", Kind::Quiet).on_hover_text("Un thème Waves (.json) ou un color.ini de Spicetify").clicked() {
                import(app);
            }
            if button(ui, &th, icon::IMAGE, "Depuis une image", Kind::Quiet).clicked() {
                if let Some(p) = rfd::FileDialog::new().add_filter("Image", &["png", "jpg", "jpeg", "webp"]).pick_file() {
                    match theme::from_image(&p) { Ok(t) => adopt(app, t), Err(e) => app.acts.push(Action::Problem(e)) }
                }
            }
            if button(ui, &th, icon::SHUFFLE, "Au hasard", Kind::Quiet).clicked() {
                adopt(app, theme::random());
            }
            if button(ui, &th, icon::EXPORT, "Exporter", Kind::Quiet).clicked() {
                if let Some(p) = rfd::FileDialog::new().set_file_name(format!("{}.json", d.name)).add_filter("Thème Waves", &["json"]).save_file() {
                    let r = serde_json::to_string_pretty(&d).map_err(|e| e.to_string()).and_then(|t| std::fs::write(&p, t).map_err(|e| e.to_string()));
                    app.acts.push(match r { Ok(()) => Action::Toast("Thème exporté.".into()), Err(e) => Action::Problem(e) });
                }
            }
        });
        ui.add_space(8.0);
        match app.editor.tab {
            0 => super::colors::show(app, ui, &th, &mut d),
            1 => shapes(ui, &th, &mut d),
            _ => gallery(app, ui, &th),
        }
        ui.add_space(24.0);
    });
    if d != before {
        app.editor.remember(before);
        edited(app, d, ui.ctx());
        app.editor.undo_for = app.editor.draft.name.clone();
    }
    if let Some(t) = app.editor.wish.take().and_then(|again| app.editor.travel(again)) {
        edited(app, t, ui.ctx());
    }
}

/// Une retouche s'applique tout de suite ; un thème fourni devient d'abord une copie.
fn edited(app: &mut App, mut d: Theme, ctx: &egui::Context) {
    d.sanitize();
    if theme::is_preset(&d.name) {
        d.name = free_name(app, &format!("{} (perso)", d.name));
    }
    match app.editor.all.iter_mut().find(|t| t.name == d.name) {
        Some(t) => *t = d.clone(),
        None => app.editor.all.push(d.clone()),
    }
    // Écrit sur le disque une fois le réglage terminé, pas à chaque image.
    app.editor.unsaved = Some((d.clone(), std::time::Instant::now()));
    // Pas de fondu pendant qu'on règle une couleur : le rendu doit suivre la souris.
    app.th = app.dress(d.clone());
    app.set_theme(d, ctx);
}
fn free_name(app: &App, base: &str) -> String {
    (1..).map(|i| if i == 1 { base.to_owned() } else { format!("{base} {i}") }).find(|n| !app.editor.all.iter().any(|t| t.name == *n)).unwrap()
}
fn adopt(app: &mut App, mut t: Theme) {
    t.name = free_name(app, &t.name);
    if let Err(e) = theme::save(&t) {
        app.acts.push(Action::Problem(format!("Thème non enregistré : {e}")));
    }
    app.editor.all.push(t.clone());
    app.acts.push(Action::SetTheme(t));
}
fn import(app: &mut App) {
    let Some(p) = rfd::FileDialog::new().add_filter("Thème", &["json", "ini"]).pick_file() else { return };
    match theme::import(&p) {
        Ok(list) => {
            let n = list.len();
            for mut t in list.into_iter().skip(1) {
                t.name = free_name(app, &t.name);
                let _ = theme::save(&t);
                app.editor.all.push(t);
            }
            // `list` est consommée : on relit la première palette pour l'activer.
            if let Some(first) = theme::import(&p).ok().and_then(|l| l.into_iter().next()) {
                adopt(app, first);
            }
            if n > 1 {
                app.editor.tab = 2;
                app.acts.push(Action::Toast(format!("{n} palettes importées, elles sont dans la galerie.")));
            }
        }
        Err(e) => app.acts.push(Action::Problem(e)),
    }
}

fn shapes(ui: &mut Ui, th: &Theme, d: &mut Theme) {
    let row = |ui: &mut Ui, name: &str, hint: &str, f: &mut dyn FnMut(&mut Ui)| {
        ui.horizontal(|ui| {
            ui.allocate_ui_with_layout(vec2(250.0, 44.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                ui.set_min_width(250.0);
                ui.spacing_mut().item_spacing.y = 1.0;
                ui.label(egui::RichText::new(name).font(FontId::new(14.0, semi())));
                ui.label(egui::RichText::new(hint).size(12.5).color(th.text_dim.0));
            });
            f(ui);
        });
        ui.add_space(6.0);
    };
    if !theme::is_preset(&d.name) {
        ui.label(egui::RichText::new(format!("Fichier : {}.json, dans le dossier des thèmes", d.name)).size(12.5).color(th.text_dim.0));
    }
    row(ui, "Police", "Celle de toute l'application", &mut |ui| {
        egui::ComboBox::from_id_salt("police").selected_text(&d.font).width(200.0).show_ui(ui, |ui| {
            for f in FONTS {
                ui.selectable_value(&mut d.font, f.0.into(), f.0);
            }
        });
    });
    ui.spacing_mut().slider_width = 220.0;
    row(ui, "Arrondi", "Des angles droits aux formes rondes", &mut |ui| {
        ui.add(egui::Slider::new(&mut d.radius, 0.0..=22.0).step_by(1.0).fixed_decimals(0).suffix(" px"));
    });
    row(ui, "Hauteur des lignes", "Listes compactes ou aérées", &mut |ui| {
        ui.add(egui::Slider::new(&mut d.row_height, 40.0..=72.0).step_by(1.0).fixed_decimals(0).suffix(" px"));
    });
    row(ui, "Durée des animations", "À gauche, aucune animation", &mut |ui| {
        ui.add(egui::Slider::new(&mut d.animation, 0.0..=3.0).step_by(0.1).custom_formatter(|v, _| if v < 0.05 { "Aucune".into() } else { format!("×{v:.1}") }));
    });
    row(ui, "Effet de verre", "Plaques translucides sur un fond coloré", &mut |ui| {
        ui.add(egui::Slider::new(&mut d.glass, 0.0..=1.0).step_by(0.05).custom_formatter(|v, _| if v < 0.03 { "Aucun".into() } else { format!("{:.0} %", v * 100.0) }));
    });
    row(ui, "Base du thème", "Ombres et contrastes", &mut |ui| {
        segmented(ui, th, &mut d.dark, &[(true, "Sombre"), (false, "Claire")]);
    });
    toggle(ui, th, &mut d.gradient, "Dégradé en haut de la fenêtre");
    toggle(ui, th, &mut d.floating_player, "Lecteur détaché du bord");
}

/// Les thèmes de rang : une grande vignette vivante chacun, ouverte ou encore fermée.
fn rewards(app: &mut App, ui: &mut Ui, th: &Theme) {
    use crate::feats::{Ladder, RANKS, STAGES};
    let best = app.feats.best_rank();
    let list = theme::rewards();
    let open = best.map_or(0, |b| b + 1);
    section(ui, &format!("À débloquer · {open} sur {}", list.len()));
    dim(ui, th, "Un thème par rang, avec un décor qui vit derrière tes playlists. Le temps d'écoute ou les titres écoutés suffisent, au choix.");
    ui.add_space(6.0);
    let gap = 14.0;
    let cols = ((ui.available_width() + gap) / 300.0).floor().clamp(1.0, 3.0) as usize;
    let w = (ui.available_width() - 4.0 - gap * (cols - 1) as f32) / cols as f32;
    let high = 214.0;
    let rows = list.len().div_ceil(cols);
    let (all, _) = ui.allocate_exact_size(vec2(ui.available_width(), rows as f32 * (high + gap) - gap), Sense::hover());
    for (i, (t, about)) in list.into_iter().enumerate() {
        let r = Rect::from_min_size(all.min + vec2((i % cols) as f32 * (w + gap), (i / cols) as f32 * (high + gap)), vec2(w, high));
        if !ui.is_rect_visible(r) {
            continue;
        }
        let (won, on) = (best.is_some_and(|b| b >= i), t.name == app.cfg.theme);
        let resp = ui.interact(r, ui.scope_id().with(("recompense", i)), Sense::click());
        let h = hover_t(ui, &resp);
        let metal = super::feats::rank_color(i);
        let view = Rect::from_min_size(r.min, vec2(w, high - 62.0));
        super::decor::card(ui, &t, view, 16.0, if th.glass > 0.0 { mix(th.bg.0, th.panel.0, 0.6) } else { th.panel.0 });
        let p = ui.painter().clone();
        // Fermé, il se laisse deviner, et un peu plus sous la souris.
        if !won {
            p.rect_filled(view, CornerRadius::same(16), Color32::from_black_alpha((150.0 - 70.0 * h) as u8));
            super::feats::medal(ui, view.center(), 26.0, metal, icon::LOCK_SIMPLE, 1.0);
        }
        p.rect_stroke(view, CornerRadius::same(16), Stroke::new(if on { 2.5 } else { 1.5 }, if on { th.primary.0 } else { metal.gamma_multiply(0.55 + 0.45 * h) }), StrokeKind::Outside);
        let row = |y: f32, tall: f32, end: f32| Rect::from_min_max(pos2(r.left() + 4.0, view.bottom() + y), pos2(r.right() - end, view.bottom() + y + tall));
        line(ui, row(8.0, 22.0, 96.0), &t.name, FontId::new(15.5, semi()), th.text.0);
        ui.painter().text(pos2(r.right() - 4.0, view.bottom() + 19.0), Align2::RIGHT_CENTER, if on { "Actif".to_owned() } else { RANKS[i].to_owned() }, FontId::new(13.0, semi()), if on { th.primary.0 } else if th.dark { metal } else { mix(metal, th.text.0, 0.5) });
        let sub = if won { about.to_owned() } else { format!("{} d'écoute ou {} titres", Ladder::Time.goal_text(i * STAGES), Ladder::Tracks.goal_text(i * STAGES)) };
        line(ui, row(30.0, 20.0, 4.0), &sub, FontId::proportional(12.5), th.text_dim.0);
        focus_ring(ui, &resp, r, th.rad(), th);
        label_for(&resp, &t.name);
        let resp = if won { resp } else { resp.on_hover_text(about) };
        if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() && !on {
            app.acts.push(if won { Action::SetTheme(t) } else { Action::Toast(format!("« {} » se débloque au rang {} : {sub}.", t.name, RANKS[i])) });
        }
    }
}
fn gallery(app: &mut App, ui: &mut Ui, th: &Theme) {
    rewards(app, ui, th);
    section(ui, "Tous les autres");
    let mut gone = None;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::splat(12.0);
        for (i, t) in app.editor.all.iter().enumerate().filter(|(_, t)| theme::reward(&t.name).is_none()) {
            let on = t.name == app.cfg.theme;
            let (rect, r) = ui.allocate_exact_size(vec2(216.0, 150.0), Sense::click());
            let h = hover_t(ui, &r);
            let rad = t.rad();
            let p = ui.painter();
            p.rect(rect, rad, t.bg.0, Stroke::new(if on { 2.0 } else { 1.0 }, if on { th.primary.0 } else { mix(th.line.0, th.primary.0, h) }), StrokeKind::Outside);
            if t.glass > 0.0 {
                glass::sample(p, t, rect, t.radius);
            }
            // Aperçu miniature de l'app avec les couleurs du thème.
            let solid = t;
            let t = &t.see_through();
            let a = Rect::from_min_size(rect.min + vec2(10.0, 12.0), vec2(48.0, 66.0));
            p.rect_filled(a, 5, t.panel.0);
            for k in 0..4 {
                p.rect_filled(Rect::from_min_size(a.min + vec2(6.0, 7.0 + k as f32 * 14.0), vec2(36.0, 8.0)), 3, if k == 1 { t.primary.0 } else { t.card.0 });
            }
            let b = Rect::from_min_size(rect.min + vec2(66.0, 12.0), vec2(140.0, 66.0));
            p.rect_filled(b, 5, t.panel.0);
            for k in 0..3 {
                let y = b.top() + 11.0 + k as f32 * 19.0;
                p.rect_filled(Rect::from_min_size(pos2(b.left() + 8.0, y), Vec2::splat(12.0)), 3, [t.secondary.0, t.tertiary.0, t.alternate.0][k]);
                p.rect_filled(Rect::from_min_size(pos2(b.left() + 27.0, y + 1.0), vec2(66.0 - k as f32 * 11.0, 4.0)), 2, t.text.0);
                p.rect_filled(Rect::from_min_size(pos2(b.left() + 27.0, y + 8.0), vec2(42.0, 3.0)), 2, t.text_dim.0);
            }
            let c = Rect::from_min_size(rect.min + vec2(10.0, 86.0), vec2(196.0, 18.0));
            p.rect_filled(c, 5, t.card.0);
            p.circle_filled(c.center(), 6.0, t.primary.0);
            for (r, k) in [(a, 5.0), (b, 5.0), (c, 5.0), (rect, t.radius)] {
                glass::rim(p, t, r, k, 0.8);
            }
            let t = solid;
            line(ui, Rect::from_min_size(rect.min + vec2(12.0, 114.0), vec2(150.0, 24.0)), &t.name, FontId::new(13.5, semi()), t.text.0);
            if on {
                ui.painter().text(pos2(rect.right() - 20.0, rect.bottom() - 24.0), Align2::CENTER_CENTER, icon::CHECK_CIRCLE, FontId::new(19.0, fill()), t.primary.0);
            } else if !theme::is_preset(&t.name) && h > 0.0 {
                let b = Rect::from_center_size(pos2(rect.right() - 20.0, rect.bottom() - 24.0), Vec2::splat(28.0));
                let del = ui.interact(b, r.id.with("supprimer"), Sense::click()).on_hover_cursor(CursorIcon::PointingHand).on_hover_text("Supprimer ce thème");
                ui.painter().text(b.center(), Align2::CENTER_CENTER, icon::TRASH, FontId::proportional(17.0), if del.hovered() { t.error.0 } else { t.text_dim.0 });
                label_for(&del, "Supprimer ce thème");
                if del.clicked() {
                    gone = Some(i);
                }
            }
            label_for(&r, &t.name);
            if r.on_hover_cursor(CursorIcon::PointingHand).clicked() && !on && gone.is_none() {
                app.acts.push(Action::SetTheme(t.clone()));
            }
        }
    });
    if let Some(i) = gone {
        let t = app.editor.all.remove(i);
        theme::delete(&t.name);
        app.acts.push(Action::Toast(format!("« {} » est supprimé.", t.name)));
    }
    ui.add_space(8.0);
    if button(ui, th, icon::FOLDER, "Ouvrir le dossier des thèmes", Kind::Quiet).clicked() {
        let _ = open::that_detached(theme::folder());
    }
}
