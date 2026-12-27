//! Page « Bilan » : ce qui a été écouté, par semaine, mois, année ou depuis toujours.
use super::pages::{artist_tile, credit, grid, scroll};
use super::*;
use crate::app::App;
use crate::cx;
use crate::stats::{Recap, Span, long};
use std::time::Instant;

pub struct RecapState {
    span: Span,
    back: i32,
    made: Option<((Span, i32, u64), Recap)>,
    /// Quand la page a changé : les barres poussent depuis zéro.
    since: Instant,
    /// Période de Spotify : quatre semaines, six mois, un an.
    pub far: usize,
    pub tops: [Option<(Vec<Track>, Vec<Artist>)>; 3],
    pub asked: [bool; 3],
    pass: u64,
}
impl Default for RecapState {
    fn default() -> Self {
        Self { span: Span::Month, back: 0, made: None, since: Instant::now(), far: 0, tops: Default::default(), asked: [false; 3], pass: 0 }
    }
}
pub const RANGES: [&str; 3] = ["short_term", "medium_term", "long_term"];

/// Avance de l'élément `i` : chacun part un peu après le précédent.
fn grown(t: f32, i: usize, th: &Theme) -> f32 {
    if th.animation <= 0.0 { 1.0 } else { fx::out((t / th.animation - i as f32 * 0.03).max(0.0) / 0.6) }
}
/// Dessine par-dessus une place déjà prise, avec cette opacité.
fn faded(ui: &mut Ui, r: Rect, a: f32, id: impl std::hash::Hash + std::fmt::Debug, f: impl FnOnce(&mut Ui)) {
    let mut c = ui.new_child(egui::UiBuilder::new().id_salt(id).max_rect(r));
    c.multiply_opacity(a);
    f(&mut c);
}
fn card(ui: &Ui, th: &Theme, r: Rect) {
    ui.painter().rect(r, th.rad(), th.card.0, Stroke::new(1.0, th.line.0.gamma_multiply(0.6)), StrokeKind::Inside);
    glass::rim(ui.painter(), th, r, th.radius, 0.6);
}

pub fn show(app: &mut App, ui: &mut Ui) {
    let th = app.th.clone();
    let pass = ui.ctx().cumulative_pass_nr();
    if pass.saturating_sub(app.recap.pass) > 2 {
        app.recap.since = Instant::now();
    }
    app.recap.pass = pass;
    app.seek_tops();
    scroll(ui, "bilan", |ui| {
        ui.set_max_width(ui.available_width() - 8.0);
        ui.label(egui::RichText::new("Bilan").font(FontId::new(26.0, semi())));
        let before = (app.recap.span, app.recap.back);
        ui.horizontal_wrapped(|ui| {
            if segmented(ui, &th, &mut app.recap.span, &[(Span::Week, "Semaine"), (Span::Month, "Mois"), (Span::Year, "Année"), (Span::All, "Toujours")]) {
                app.recap.back = 0;
            }
            if app.recap.span != Span::All {
                let (older, newer) = (app.stats.earlier(app.recap.span, app.recap.back), app.recap.back > 0);
                if ui.add_enabled_ui(older, |ui| icon_btn(ui, &th, icon::CARET_LEFT, 32.0, false, "Avant")).inner.clicked() {
                    app.recap.back += 1;
                }
                if ui.add_enabled_ui(newer, |ui| icon_btn(ui, &th, icon::CARET_RIGHT, 32.0, false, "Après")).inner.clicked() {
                    app.recap.back -= 1;
                }
            }
        });
        if (app.recap.span, app.recap.back) != before {
            app.recap.since = Instant::now();
        }
        let key = (app.recap.span, app.recap.back, app.stats.version);
        let made = app.recap.made.take().filter(|m| m.0 == key).unwrap_or_else(|| (key, app.stats.recap(key.0, key.1)));
        let t = app.recap.since.elapsed().as_secs_f32();
        if t < 1.8 * th.animation.max(0.1) {
            ui.ctx().request_repaint();
        }
        ui.add_space(10.0);
        ui.label(egui::RichText::new(&made.1.title).font(FontId::new(19.0, semi())).color(th.primary.0));
        if made.1.plays == 0 {
            dim(ui, &th, if !app.cfg.stats { "Le bilan est arrêté : rallume-le en bas de cette page." } else if app.stats.is_empty() { "Waves commence à compter maintenant. Écoute de la musique, et ton bilan se remplit tout seul." } else { "Rien d'écouté dans Waves pendant cette période." });
        } else {
            numbers(ui, &th, &made.1, t);
            chart(ui, &th, &made.1, t);
            tops(app, ui, &th, &made.1, t);
        }
        app.recap.made = Some(made);
        spotify(app, ui, &th);
        settings(app, ui, &th);
        credit(ui, &th);
    });
}
/// Les grands nombres, qui montent jusqu'à leur valeur.
fn numbers(ui: &mut Ui, th: &Theme, r: &Recap, t: f32) {
    let k = f64::from(grown(t * 0.7, 0, th));
    let versus = r.before.filter(|b| *b >= 60.0).map(|b| ((r.secs / b - 1.0) * 100.0).round()).map(|p| if p.abs() < 1.0 { "autant que la période d'avant".to_owned() } else { format!("{p:+.0} % par rapport à avant") });
    let cards = [
        (icon::HOURGLASS, "Temps d'écoute", long(r.secs * k), versus.unwrap_or_else(|| format!("{} par jour d'écoute", long(r.secs / r.days.max(1) as f64)))),
        (icon::MUSIC_NOTES, "Écoutes", format!("{:.0}", f64::from(r.plays) * k), format!("{} titres différents", r.distinct)),
        (icon::USERS_THREE, "Artistes", format!("{:.0}", r.artists.len() as f64 * k), r.artists.first().map_or(String::new(), |a| format!("surtout {}", a.0.name))),
        (icon::TROPHY, "Jour record", r.best.as_ref().map_or("-".into(), |b| b.0.clone()), r.best.as_ref().map_or(String::new(), |b| long(b.1))),
    ];
    ui.add_space(6.0);
    let cols = if ui.available_width() > 760.0 { 4 } else { 2 };
    let (gap, high) = (10.0, 104.0);
    let w = (ui.available_width() - gap * (cols - 1) as f32) / cols as f32;
    let (all, _) = ui.allocate_exact_size(vec2(ui.available_width(), (4 / cols) as f32 * (high + gap) - gap), Sense::hover());
    for (i, (ic, name, big, sub)) in cards.into_iter().enumerate() {
        let a = grown(t, i * 2, th);
        let r = Rect::from_min_size(all.min + vec2((i % cols) as f32 * (w + gap), (i / cols) as f32 * (high + gap) + 10.0 * (1.0 - a)), vec2(w, high));
        faded(ui, r, a, ("nombre", i), |ui| {
            card(ui, th, r);
            ui.painter().text(pos2(r.left() + 16.0, r.top() + 22.0), Align2::LEFT_CENTER, ic, FontId::proportional(17.0), th.primary.0);
            let row = |y: f32, h: f32, x: f32| Rect::from_min_max(pos2(r.left() + x, r.top() + y), pos2(r.right() - 12.0, r.top() + y + h));
            line(ui, row(12.0, 20.0, 40.0), name, FontId::proportional(13.0), th.text_dim.0);
            line(ui, row(38.0, 32.0, 16.0), &big, FontId::new(24.0, semi()), th.text.0);
            line(ui, row(73.0, 20.0, 16.0), &sub, FontId::proportional(12.5), th.text_dim.0);
        });
    }
}
fn chart(ui: &mut Ui, th: &Theme, r: &Recap, t: f32) {
    let top = r.bars.iter().map(|b| b.2).fold(0.0, f64::max);
    if top <= 0.0 || r.bars.len() < 2 {
        return;
    }
    ui.add_space(12.0);
    let (all, _) = ui.allocate_exact_size(vec2(ui.available_width(), 176.0), Sense::hover());
    card(ui, th, all);
    let area = Rect::from_min_max(all.min + vec2(18.0, 18.0), all.max - vec2(18.0, 30.0));
    let step = area.width() / r.bars.len() as f32;
    let w = (step * 0.68).min(46.0);
    for (i, (short, name, secs)) in r.bars.iter().enumerate() {
        let x = area.left() + step * (i as f32 + 0.5);
        let k = (secs / top) as f32;
        let cell = ui.interact(Rect::from_x_y_ranges(x - step / 2.0..=x + step / 2.0, all.top()..=all.bottom()), ui.scope_id().with(("barre", i)), Sense::hover());
        let h = hover_t(ui, &cell);
        let high = if *secs > 0.0 { (area.height() * k * grown(t, i * 14 / r.bars.len().max(14), th)).max(4.0) } else { 2.0 };
        let b = Rect::from_min_max(pos2(x - w / 2.0, area.bottom() - high), pos2(x + w / 2.0, area.bottom()));
        // Le jour le plus musical porte la couleur vive ; les autres s'en approchent.
        let c = if *secs > 0.0 { mix(mix(th.selected.0, th.primary.0, 0.45 + 0.55 * k), th.text.0, 0.25 * h) } else { th.selected.0 };
        ui.painter().rect_filled(b, CornerRadius::same((w / 2.0).min(5.0) as u8), c);
        ui.painter().text(pos2(x, area.bottom() + 15.0), Align2::CENTER_CENTER, short, FontId::proportional(11.5), mix(th.text_dim.0, th.text.0, h));
        cell.on_hover_text_at_pointer(format!("{name} : {}", if *secs > 0.0 { long(*secs) } else { "rien".into() }));
    }
}
fn tops(app: &mut App, ui: &mut Ui, th: &Theme, r: &Recap, t: f32) {
    section(ui, "Tes titres");
    let list: Vec<Track> = r.songs.iter().take(50).map(|(uri, s, _)| Track { uri: uri.clone(), id: uri.rsplit(':').next().unwrap_or_default().into(), name: s.name.clone(), artists: s.artists.clone(), album: s.album.clone(), cover: s.cover.clone(), duration_ms: s.ms, playable: true, ..Default::default() }).collect();
    let most = r.songs.first().map_or(1, |s| s.2.n).max(1) as f32;
    for (i, ((_, s, p), track)) in r.songs.iter().zip(&list).take(10).enumerate() {
        let a = grown(t, i, th);
        let (row, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 52.0), Sense::click_and_drag());
        super::tracks::draggable(&resp, track);
        let h = hover_t(ui, &resp);
        faded(ui, row, a, ("titre", i), |ui| {
            ui.painter().rect_filled(row, th.rad(), th.hover.0.gamma_multiply(0.7 * h));
            let y = row.center().y;
            ui.painter().text(pos2(row.left() + 22.0, y), Align2::CENTER_CENTER, format!("{}", i + 1), FontId::new(if i < 3 { 19.0 } else { 15.0 }, semi()), if i < 3 { th.primary.0 } else { th.text_dim.0 });
            let img = Rect::from_center_size(pos2(row.left() + 68.0, y), Vec2::splat(40.0));
            cover(ui, &mut app.images, th, s.cover.small.as_deref(), img, false, icon::MUSIC_NOTE);
            let side = (row.width() * 0.34).min(260.0);
            let text = Rect::from_min_max(pos2(img.right() + 12.0, row.top()), pos2(row.right() - side - 12.0, row.bottom()));
            line(ui, Rect::from_min_max(text.min + vec2(0.0, 7.0), pos2(text.right(), y + 1.0)), &s.name, FontId::new(14.5, semi()), if app.now.track.as_ref().is_some_and(|n| n.uri == track.uri) { th.primary.0 } else { th.text.0 });
            line(ui, Rect::from_min_max(pos2(text.left(), y + 1.0), text.max - vec2(0.0, 6.0)), &track.artist_line(), FontId::proportional(12.5), th.text_dim.0);
            let bar = Rect::from_min_size(pos2(row.right() - side, y + 8.0), vec2(side - 14.0, 5.0));
            ui.painter().rect_filled(bar, 3, th.selected.0);
            ui.painter().rect_filled(Rect::from_min_size(bar.min, vec2((bar.width() * p.n as f32 / most * a).max(5.0), 5.0)), 3, th.primary.0);
            ui.painter().text(pos2(bar.left(), y - 8.0), Align2::LEFT_CENTER, format!("{} écoute{}", p.n, if p.n > 1 { "s" } else { "" }), FontId::proportional(12.5), th.text.0);
            ui.painter().text(pos2(bar.right(), y - 8.0), Align2::RIGHT_CENTER, long(p.secs), FontId::proportional(12.0), th.text_dim.0);
        });
        focus_ring(ui, &resp, row, th.rad(), th);
        label_for(&resp, &format!("Lire {}", s.name));
        if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
            app.acts.push(Action::PlayTracks(list[i..].to_vec()));
        }
    }
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        if button(ui, th, icon::PLAY, "Tout lire", Kind::Main).clicked() {
            app.acts.push(Action::PlayTracks(list.clone()));
        }
        if button(ui, th, icon::PLAYLIST, if list.len() == 50 { "Garder les 50 premiers en playlist" } else { "Garder en playlist" }, Kind::Quiet).clicked() {
            app.acts.push(Action::NewPlaylist(list.iter().map(|t| t.uri.clone()).collect()));
        }
    });
    section(ui, "Tes artistes");
    let n = (((ui.available_width() + 4.0) / 172.0).floor().max(1.0) as usize).max(4).min(r.artists.len());
    let subs: Vec<String> = r.artists[..n].iter().map(|a| format!("{} écoute{} · {}", a.2.n, if a.2.n > 1 { "s" } else { "" }, long(a.2.secs))).collect();
    let all: Vec<_> = r.artists[..n].iter().zip(&subs).collect();
    // La pochette de son titre le plus écouté : carrée, telle que Spotify la donne.
    grid(ui, &mut cx!(app), &all, |((who, cover, _), sub)| (Tile { title: &who.name, sub, cover: cover.large.as_deref(), round: false, ic: icon::USER }, View::Artist(who.id.clone()), None));
}
/// Avant Waves : les préférés que Spotify calcule lui-même, sans nombre d'écoutes.
fn spotify(app: &mut App, ui: &mut Ui, th: &Theme) {
    ui.add_space(10.0);
    section(ui, "D'après Spotify");
    dim(ui, th, "Tes préférés calculés par Spotify, avec tout ce que tu as écouté avant Waves et ailleurs. Il ne donne pas les durées.");
    ui.add_space(4.0);
    segmented(ui, th, &mut app.recap.far, &[(0, "4 semaines"), (1, "6 mois"), (2, "1 an")]);
    ui.add_space(6.0);
    let Some((tracks, artists)) = app.recap.tops[app.recap.far].clone() else { return skeleton(ui, th, 4) };
    if tracks.is_empty() && artists.is_empty() {
        dim(ui, th, "Spotify n'a encore rien à montrer pour cette période.");
        return;
    }
    super::tracks::plain(ui, &mut cx!(app), &tracks, 10);
    ui.add_space(8.0);
    let n = (((ui.available_width() + 4.0) / 172.0).floor().max(1.0) as usize).max(4).min(artists.len());
    grid(ui, &mut cx!(app), &artists[..n], artist_tile);
}
fn settings(app: &mut App, ui: &mut Ui, th: &Theme) {
    ui.add_space(10.0);
    section(ui, "Réglages");
    if toggle(ui, th, &mut app.cfg.stats, "Compter ce que j'écoute dans Waves") {
        app.acts.push(Action::SaveConfig);
    }
    dim(ui, th, "Un titre compte après trente secondes. Rien ne compte en pause, avec le son coupé, ou quand tu n'es plus devant le PC. Tout reste sur ce PC. Spotify interdit aux apps de mesurer l'écoute, et peut couper ton Client ID.");
    if app.stats.is_empty() {
        return;
    }
    ui.add_space(4.0);
    let key = ui.scope_id().with("effacer");
    let sure = ui.data(|d| d.get_temp::<Instant>(key)).is_some_and(|t| t.elapsed().as_secs() < 5);
    if button(ui, th, icon::TRASH, if sure { "Cliquer encore pour tout effacer" } else { "Effacer mon bilan" }, if sure { Kind::Danger } else { Kind::Quiet }).clicked() {
        if sure {
            app.stats.erase();
            app.toast("Ton bilan est effacé.", false);
            ui.data_mut(|d| d.remove::<Instant>(key));
        } else {
            ui.data_mut(|d| d.insert_temp(key, Instant::now()));
        }
    }
}
