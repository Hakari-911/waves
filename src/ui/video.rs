//! Onglet « Musiques d'une vidéo ».
use super::*;
use crate::app::App;
use crate::config::Precision;
use crate::video::{Row, Source, is_link};

pub fn show(app: &mut App, ui: &mut Ui) {
    let th = app.th.clone();
    // Un fichier déposé dans la fenêtre lance l'écoute.
    let dropped = ui.input(|i| i.raw.dropped_files.first().map(|f| f.path().to_path_buf()));
    if let Some(p) = dropped {
        app.video.input = p.display().to_string();
        app.acts.push(Action::VideoStart);
    }
    egui::ScrollArea::vertical().id_salt("video").auto_shrink(false).show(ui, |ui| {
        ui.set_max_width(ui.available_width().min(980.0));
        ui.label(egui::RichText::new("Musiques d'une vidéo").font(FontId::new(26.0, semi())));
        dim(ui, &th, "Colle le lien d'une vidéo : Waves écoute le son, reconnaît les musiques et les range dans une playlist.");
        ui.add_space(8.0);
        let busy = app.video.running.is_some();
        let mut start = false;
        ui.horizontal(|ui| {
            let w = (ui.available_width() - 330.0).max(200.0);
            let f = field(ui, &th, &mut app.video.input, "https://…", icon::LINK, w, false);
            start = f.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if busy {
                if button(ui, &th, icon::STOP, "Arrêter", Kind::Danger).clicked() {
                    app.acts.push(Action::VideoStop);
                }
            } else {
                let ok = !app.video.input.trim().is_empty();
                start |= ui.add_enabled_ui(ok, |ui| button(ui, &th, icon::MAGNIFYING_GLASS, "Chercher", Kind::Main).clicked()).inner;
                if button(ui, &th, icon::FILE_VIDEO, "Un fichier", Kind::Quiet).on_hover_text("Ou dépose-le dans la fenêtre").clicked() {
                    app.acts.push(Action::VideoPick);
                }
            }
        });
        let need = app.ytdlp.is_none() && !app.demo;
        if start && !busy {
            if need && is_link(&app.video.input) {
                app.acts.push(Action::Problem("Il manque yt-dlp pour lire un lien. Clique sur « Installer et continuer ».".into()));
            } else {
                app.acts.push(Action::VideoStart);
            }
        }
        if need {
            ui.add_space(4.0);
            if app.installing_ytdlp {
                ui.horizontal(|ui| {
                    ui.add(egui::Spinner::new().color(th.primary.0));
                    ui.label("Installation de yt-dlp en cours, une minute environ…");
                });
            } else {
                notice(ui, &th, th.warning.0, icon::DOWNLOAD_SIMPLE, "Il manque yt-dlp, l'outil libre qui lit le son des vidéos en ligne. L'installer vaut accord avec ses conditions. Les fichiers locaux marchent déjà.", |ui| {
                    if button(ui, &th, "", if is_link(&app.video.input) { "Installer et continuer" } else { "Installer yt-dlp" }, Kind::Quiet).clicked() {
                        app.acts.push(Action::InstallYtdlp);
                    }
                });
            }
        }
        ui.horizontal(|ui| {
            ui.set_min_height(36.0);
            dim(ui, &th, "Écoute");
            if segmented(ui, &th, &mut app.cfg.video_precision, &[(Precision::Rapide, "Rapide"), (Precision::Normale, "Normale"), (Precision::Fine, "Fine")]) {
                app.acts.push(Action::SaveConfig);
            }
        });
        if toggle(ui, &th, &mut app.cfg.video_auto_create, "Créer la playlist sans demander") {
            app.acts.push(Action::SaveConfig);
        }
        if let Some((title, author, secs)) = &app.video.info {
            ui.add_space(12.0);
            ui.label(egui::RichText::new(title).font(FontId::new(17.0, semi())));
            let long = if *secs > 0.0 { format!("{author} · {}", clock((*secs * 1000.0) as u64)) } else { author.clone() };
            dim(ui, &th, &long);
        }
        if busy {
            let (r, _) = ui.allocate_exact_size(vec2(ui.available_width() - 10.0, 6.0), Sense::hover());
            let p = ui.ctx().animate_value_with_time(ui.scope_id().with("progres"), app.video.progress, 0.4 * th.animation);
            ui.painter().rect_filled(r, 3, th.selected.0);
            ui.painter().rect_filled(Rect::from_min_size(r.min, vec2(r.width() * p, 6.0)), 3, th.primary.0);
            dim(ui, &th, &app.video.step);
            ui.ctx().request_repaint_after_secs(0.05);
        }
        if let Some(e) = &app.video.error {
            ui.add_space(6.0);
            notice(ui, &th, th.error.0, icon::WARNING_CIRCLE, e, |_| {});
        }
        if app.video.rows.is_empty() {
            if app.video.finished && app.video.error.is_none() {
                empty(ui, &th, icon::EAR_SLASH, "Aucune musique reconnue", "Essaie l'écoute fine. Une musique très basse ou couverte par une voix reste difficile à reconnaître.");
            } else if !busy && app.video.error.is_none() {
                empty(ui, &th, icon::FILM_STRIP, "Prêt à écouter", "La plupart des sites de vidéos sont pris en charge. Le son est effacé dès la fin de l'analyse.");
            }
            return;
        }
        ui.add_space(8.0);
        let kept = app.video.rows.iter().filter(|r| r.keep && !r.matches.is_empty()).count();
        ui.label(egui::RichText::new(format!("{} · {kept} à garder", pages::count(app.video.rows.len() as u32, "musique"))).font(FontId::new(16.0, semi())));
        let mut rows = std::mem::take(&mut app.video.rows);
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            for (i, r) in rows.iter_mut().enumerate() {
                result(app, ui, &th, r, i);
            }
        });
        app.video.rows = rows;
        ui.add_space(12.0);
        save_bar(app, ui, &th, kept, busy);
        ui.add_space(24.0);
    });
}

fn result(app: &mut App, ui: &mut Ui, th: &Theme, r: &mut Row, i: usize) {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width() - 10.0, 62.0), Sense::click());
    let have = r.matches.get(r.chosen).cloned();
    let h = ui.ctx().animate_bool_responsive(resp.id, ui.rect_contains_pointer(rect));
    let on = ui.ctx().animate_bool(resp.id.with("garde"), r.keep && have.is_some());
    ui.painter().rect(rect, th.rad(), mix(th.panel.0, th.card.0, 0.5 + 0.5 * h), Stroke::new(1.0, mix(th.line.0.gamma_multiply(0.6), th.primary.0, on * 0.7)), StrokeKind::Inside);
    let c = pos2(rect.left() + 24.0, rect.center().y);
    ui.painter().rect(Rect::from_center_size(c, Vec2::splat(20.0)), 6, th.primary.0.gamma_multiply(on), Stroke::new(1.5, mix(th.text_dim.0, th.primary.0, on)), StrokeKind::Inside);
    if on > 0.0 {
        ui.painter().text(c, Align2::CENTER_CENTER, icon::CHECK, FontId::proportional(14.0 * on), Theme::on(th.primary.0));
    }
    let img = Rect::from_min_size(pos2(rect.left() + 48.0, rect.center().y - 23.0), Vec2::splat(46.0));
    cover(ui, &mut app.images, th, have.as_ref().and_then(|t| t.cover.small.as_deref()), img, false, icon::MUSIC_NOTE);
    let end = rect.right() - 250.0;
    let tx = Rect::from_min_max(pos2(img.right() + 12.0, rect.top() + 11.0), pos2(end, rect.bottom()));
    let (title, sub) = match &have { Some(t) => (t.name.clone(), t.artist_line()), None => (r.found.title.clone(), format!("{} · introuvable sur Spotify", r.found.artist)) };
    line(ui, Rect::from_min_size(tx.min, vec2(tx.width(), 20.0)), &title, FontId::new(14.0, semi()), th.text.0);
    line(ui, Rect::from_min_size(tx.min + vec2(0.0, 20.0), vec2(tx.width(), 18.0)), &sub, FontId::proportional(12.5), th.text_dim.0);
    let (text, color) = if have.is_none() { ("Absente".to_owned(), th.error.0) } else if r.score < 0.55 { ("À vérifier".into(), th.warning.0) } else {
        (match r.found.source { Source::Audio if r.hits > 1 => format!("Entendue {} fois", r.hits), Source::Audio => "Entendue".into(), Source::Infos => "Page de la vidéo".into(), Source::Description => "Description".into() }, th.success.0)
    };
    ui.painter().circle_filled(pos2(end + 12.0, rect.center().y), 4.0, color);
    line(ui, Rect::from_min_size(pos2(end + 22.0, rect.top()), vec2(108.0, rect.height())), &text, FontId::proportional(12.5), th.text_dim.0);
    if let Some(at) = r.found.at {
        ui.painter().text(pos2(rect.right() - 84.0, rect.center().y), Align2::RIGHT_CENTER, clock((at * 1000.0) as u64), FontId::proportional(13.0), th.text_dim.0);
    }
    let mut b = ui.new_child(egui::UiBuilder::new().id_salt(("video", i)).max_rect(Rect::from_min_max(pos2(rect.right() - 76.0, rect.top()), pos2(rect.right() - 6.0, rect.bottom()))).layout(egui::Layout::right_to_left(egui::Align::Center)));
    b.spacing_mut().item_spacing.x = 2.0;
    if let Some(t) = &have {
        let m = icon_btn(&mut b, th, icon::SWAP, 32.0, false, "Choisir une autre version");
        egui::Popup::menu(&m).width(320.0).show(|ui| {
            dim(ui, th, &format!("Reconnue : {} - {}", r.found.artist, r.found.title));
            for (k, t) in r.matches.iter().enumerate() {
                if ui.add(egui::Button::selectable(k == r.chosen, format!("{} - {}", t.name, t.artist_line())).truncate()).clicked() {
                    (r.chosen, r.keep, r.score) = (k, true, r.score.max(0.6));
                }
            }
        });
        if icon_btn(&mut b, th, icon::PLAY, 32.0, false, "Écouter").clicked() {
            app.acts.push(Action::PlayTracks(vec![t.clone()]));
        }
    }
    let (state, name) = (r.keep, title);
    resp.widget_info(move || egui::WidgetInfo::selected(egui::Role::CheckBox, true, state, &name));
    if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() && have.is_some() {
        r.keep = !r.keep;
    }
}

fn save_bar(app: &mut App, ui: &mut Ui, th: &Theme, kept: usize, busy: bool) {
    if let Some((id, name)) = app.video.saved.clone() {
        return notice(ui, th, th.success.0, icon::CHECK_CIRCLE, &format!("C'est rangé dans « {name} »."), |ui| {
            if button(ui, th, icon::PLAYLIST, "Ouvrir la playlist", Kind::Quiet).clicked() {
                app.acts.push(Action::Go(View::Playlist(id)));
            }
        });
    }
    ui.horizontal(|ui| {
        let current = app.playlists.iter().find(|p| p.id == app.video.target).map_or("Nouvelle playlist".to_owned(), |p| p.name.clone());
        egui::ComboBox::from_id_salt("destination").selected_text(current).width(190.0).truncate().show_ui(ui, |ui| {
            ui.selectable_value(&mut app.video.target, String::new(), "Nouvelle playlist");
            for p in app.playlists.iter().filter(|p| p.owner.id == app.me.id) {
                ui.selectable_value(&mut app.video.target, p.id.clone(), &p.name);
            }
        });
        if app.video.target.is_empty() {
            let w = (ui.available_width() - 260.0).clamp(140.0, 420.0);
            field(ui, th, &mut app.video.name, "Nom de la playlist", "", w, false);
        }
        let text = if app.video.saving { "Enregistrement…".to_owned() } else { format!("Ajouter {}", pages::count(kept as u32, "titre")) };
        if ui.add_enabled_ui(kept > 0 && !app.video.saving && !busy, |ui| button(ui, th, icon::PLUS, &text, Kind::Main).clicked()).inner {
            app.acts.push(Action::VideoSave);
        }
    });
}

/// Encadré d'information avec une action à droite.
pub fn notice(ui: &mut Ui, th: &Theme, color: Color32, ic: &str, text: &str, right: impl FnOnce(&mut Ui)) {
    egui::Frame::new().fill(mix(th.panel.0, color, 0.1)).stroke(Stroke::new(1.0, color.gamma_multiply(0.5))).corner_radius(th.rad()).inner_margin(12).show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new(ic).size(20.0).color(color));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                right(ui);
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center).with_main_wrap(true), |ui| ui.add(egui::Label::new(text).wrap()));
            });
        });
    });
}
