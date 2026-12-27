//! Éditeur de thèmes : couleurs, formes et galerie.
use super::*;
use crate::app::App;
use crate::theme::{self, FONTS, Hex};

pub fn show(app: &mut App, ui: &mut Ui) {
    let th = app.th.clone();
    let mut d = app.editor.draft.clone();
    let before = d.clone();
    egui::ScrollArea::vertical().id_salt(("themes", app.editor.tab)).auto_shrink(false).show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("Thèmes").font(FontId::new(26.0, semi())));
            ui.add_space(14.0);
            segmented(ui, &th, &mut app.editor.tab, &[(0, "Couleurs"), (1, "Police et formes"), (2, "Galerie")]);
        });
        ui.horizontal(|ui| {
            dim(ui, &th, &format!("Thème actif : {}", d.name));
            if theme::is_preset(&d.name) {
                dim(ui, &th, "· le modifier crée ta propre version");
            }
        });
        ui.add_space(4.0);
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
            0 => colors(ui, &th, &mut d),
            1 => shapes(ui, &th, &mut d),
            _ => gallery(app, ui, &th),
        }
        ui.add_space(24.0);
    });
    if d != before {
        edited(app, d, ui.ctx());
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
    app.th = d.clone();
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

fn colors(ui: &mut Ui, th: &Theme, d: &mut Theme) {
    let mut group = "";
    let mut i = 0;
    while i < Theme::SLOTS.len() {
        let g = Theme::SLOTS[i].0;
        if g != group {
            group = g;
            ui.add_space(6.0);
            ui.label(egui::RichText::new(g).font(FontId::new(14.0, semi())).color(th.text_dim.0));
        }
        let end = (i..Theme::SLOTS.len()).find(|&k| Theme::SLOTS[k].0 != g).unwrap_or(Theme::SLOTS.len());
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::splat(10.0);
            for k in i..end {
                swatch(ui, th, d, k);
            }
        });
        i = end;
    }
}
fn swatch(ui: &mut Ui, th: &Theme, d: &mut Theme, k: usize) {
    let (_, label, hint) = Theme::SLOTS[k];
    let (rect, r) = ui.allocate_exact_size(vec2(158.0, 92.0), Sense::click());
    let h = hover_t(ui, &r);
    let color = d.slot(k);
    ui.painter().rect(rect, th.rad(), th.card.0, Stroke::new(1.0, mix(th.line.0, th.primary.0, h)), StrokeKind::Inside);
    let top = (th.radius as u8).saturating_sub(1);
    let chip = Rect::from_min_max(rect.min + Vec2::splat(1.0), pos2(rect.right() - 1.0, rect.top() + 42.0));
    ui.painter().rect_filled(chip, CornerRadius { nw: top, ne: top, sw: 0, se: 0 }, *color);
    line(ui, Rect::from_min_size(pos2(rect.left() + 11.0, rect.top() + 47.0), vec2(138.0, 20.0)), label, FontId::new(13.5, semi()), th.text.0);
    line(ui, Rect::from_min_size(pos2(rect.left() + 11.0, rect.top() + 66.0), vec2(138.0, 18.0)), &Hex(*color).text(), FontId::monospace(12.0), th.text_dim.0);
    label_for(&r, label);
    let r = r.on_hover_cursor(CursorIcon::PointingHand).on_hover_text(hint);
    egui::Popup::menu(&r).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
        ui.label(egui::RichText::new(label).font(FontId::new(14.0, semi())));
        ui.spacing_mut().slider_width = 210.0;
        egui::color_picker::color_picker_color32(ui, color, egui::color_picker::Alpha::Opaque);
        let id = ui.scope_id().with("hexa");
        let mut text = ui.data(|m| m.get_temp::<String>(id)).unwrap_or_else(|| Hex(*color).text());
        let f = field(ui, th, &mut text, "#rrggbb", "", 160.0, false);
        if f.changed() {
            if let Some(c) = Hex::parse(&text) {
                *color = c.0;
            }
        }
        // Le texte tapé n'est gardé que pendant la saisie.
        // Lu avant : `has_focus` prend le même verrou que `data_mut`.
        let writing = f.has_focus();
        ui.data_mut(|m| {
            if writing {
                m.insert_temp(id, text);
            } else {
                m.remove_temp::<String>(id);
            }
        });
    });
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

fn gallery(app: &mut App, ui: &mut Ui, th: &Theme) {
    let mut gone = None;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::splat(12.0);
        for (i, t) in app.editor.all.iter().enumerate() {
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
