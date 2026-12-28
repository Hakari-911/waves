//! Page « Bilan » : ce qui a été écouté, par semaine, mois, année ou depuis toujours.
use super::pages::{artist_tile, credit, grid, scroll};
use super::*;
use crate::app::App;
use crate::cx;
use crate::stats::{Recap, Span, long, song_key};
use std::time::Instant;

/// Période, recul, et version des chiffres : tant qu'ils ne changent pas, rien n'est recalculé.
type Key = (Span, i32, u64);
/// Un artiste de la période : son temps, ses écoutes, et ses titres du plus écouté au moins écouté.
#[derive(Clone, Debug)]
pub struct Person {
    who: Named,
    cover: Cover,
    secs: f64,
    n: u32,
    tracks: Vec<Track>,
}
/// Un titre oublié, et ce qu'on en sait.
#[derive(Clone, Debug)]
struct Old {
    track: Track,
    much: String,
    since: String,
}
/// Changement de place depuis la période d'avant.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Move {
    Up(usize),
    Down(usize),
    Same,
    New,
}
fn moved(now: usize, was: Option<&usize>) -> Move {
    match was {
        None => Move::New,
        Some(w) if *w > now => Move::Up(w - now),
        Some(w) if *w < now => Move::Down(now - w),
        Some(_) => Move::Same,
    }
}
/// La même chose en toutes lettres, sous la souris.
fn moved_text(m: Move, now: usize, span: Span) -> String {
    let ago = match span { Span::Week => "la semaine d'avant", Span::Year => "l'année d'avant", _ => "le mois d'avant" };
    let place = |i: usize| if i == 0 { "1er".to_owned() } else { format!("{}e", i + 1) };
    match m {
        Move::Up(n) => format!("{} {ago}", place(now + n)),
        Move::Down(n) => format!("{} {ago}", place(now - n)),
        Move::Same => format!("Même place que {ago}"),
        Move::New => format!("Pas écouté {ago}"),
    }
}
/// La flèche et le nombre de places, sous le rang. `ink` : une seule couleur, pour les plaques de métal.
fn arrow(ui: &Ui, th: &Theme, c: egui::Pos2, m: Move, ink: Option<Color32>, tip: impl FnOnce() -> String, id: egui::Id) {
    let clear = |c: Color32| if th.dark { c } else { mix(c, th.text.0, 0.35) };
    let (ic, text, color) = match m {
        Move::Up(n) => (icon::CARET_UP, n.to_string(), clear(th.success.0)),
        Move::Down(n) => (icon::CARET_DOWN, n.to_string(), clear(th.error.0)),
        Move::Same => (icon::MINUS, String::new(), th.text_dim.0),
        Move::New => ("", "NEW".to_owned(), clear(th.info.0)),
    };
    let color = ink.unwrap_or(color);
    let a = (!ic.is_empty()).then(|| ui.painter().layout_no_wrap(ic.into(), FontId::new(11.0, if m == Move::Same { egui::FontFamily::Proportional } else { fill() }), color));
    let b = ui.painter().layout_no_wrap(text, FontId::new(if m == Move::New { 9.5 } else { 11.5 }, semi()), color);
    let (wa, wb) = (a.as_ref().map_or(0.0, |g| g.size().x), b.size().x);
    let gap = if wa > 0.0 && wb > 0.0 { 1.5 } else { 0.0 };
    let x = c.x - (wa + gap + wb) / 2.0;
    if let Some(g) = a {
        ui.painter().galley(pos2(x, c.y - g.size().y / 2.0), g, color);
    }
    let high = b.size().y;
    ui.painter().galley(pos2(x + wa + gap, c.y - high / 2.0), b, color);
    let r = ui.interact(Rect::from_center_size(c, vec2(44.0, 18.0)), id, Sense::hover());
    if r.hovered() {
        r.on_hover_text(tip());
    }
}
pub struct RecapState {
    span: Span,
    back: i32,
    made: Option<(Key, Recap)>,
    /// Les artistes de cette même période, déjà rangés.
    people: Option<(Key, Vec<Person>)>,
    /// Les oubliés, selon la version des chiffres et ce que Spotify a déjà répondu.
    lost: Option<((u64, bool), Vec<Old>)>,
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
        Self { span: Span::Month, back: 0, made: None, people: None, lost: None, since: Instant::now(), far: 0, tops: Default::default(), asked: [false; 3], pass: 0 }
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

pub fn show(app: &mut App, ui: &mut Ui) {
    let th = app.th.clone();
    let pass = ui.ctx().cumulative_pass_nr();
    if pass.saturating_sub(app.recap.pass) > 2 {
        app.recap.since = Instant::now();
    }
    app.recap.pass = pass;
    app.seek_tops(app.recap.far);
    scroll(ui, "bilan", |ui| {
        ui.set_max_width(ui.available_width() - 8.0);
        ui.label(egui::RichText::new("Bilan").font(FontId::new(26.0, semi())));
        period(app, ui, &th);
        let made = made(app);
        let t = app.recap.since.elapsed().as_secs_f32();
        if t < 1.8 * th.animation.max(0.1) {
            ui.ctx().request_repaint();
        }
        ui.add_space(10.0);
        ui.label(egui::RichText::new(&made.1.title).font(FontId::new(19.0, semi())).color(th.primary.0));
        if made.1.plays == 0 {
            dim(ui, &th, if !app.cfg.stats { "Le bilan est arrêté : rallume-le en bas de cette page." } else if app.stats.is_empty() { "Waves commence à compter maintenant. Écoute de la musique, et ton bilan se remplit tout seul." } else { "Rien d'écouté dans Waves pendant cette période." });
        } else {
            mosaic(app, ui, &th, &made.1, t);
            tops(app, ui, &th, &made.1, t);
        }
        app.recap.made = Some(made);
        lost_card(app, ui, &th);
        spotify(app, ui, &th);
        settings(app, ui, &th);
        credit(ui, &th);
    });
}
/// Choix de la période, commun aux deux pages du bilan.
fn period(app: &mut App, ui: &mut Ui, th: &Theme) {
    let before = (app.recap.span, app.recap.back);
    ui.horizontal_wrapped(|ui| {
        if segmented(ui, th, &mut app.recap.span, &[(Span::Week, "Semaine"), (Span::Month, "Mois"), (Span::Year, "Année"), (Span::All, "Toujours")]) {
            app.recap.back = 0;
        }
        if app.recap.span != Span::All {
            let (older, newer) = (app.stats.earlier(app.recap.span, app.recap.back), app.recap.back > 0);
            if ui.add_enabled_ui(older, |ui| icon_btn(ui, th, icon::CARET_LEFT, 32.0, false, "Avant")).inner.clicked() {
                app.recap.back += 1;
            }
            if ui.add_enabled_ui(newer, |ui| icon_btn(ui, th, icon::CARET_RIGHT, 32.0, false, "Après")).inner.clicked() {
                app.recap.back -= 1;
            }
        }
    });
    if (app.recap.span, app.recap.back) != before {
        app.recap.since = Instant::now();
    }
}
/// Le bilan de la période choisie, refait seulement s'il a changé. À rendre à `app.recap.made` après usage.
fn made(app: &mut App) -> (Key, Recap) {
    let key = (app.recap.span, app.recap.back, app.stats.version);
    app.recap.made.take().filter(|m| m.0 == key).unwrap_or_else(|| (key, app.stats.recap(key.0, key.1)))
}
/// Les artistes d'une période, par temps d'écoute. Un titre à plusieurs compte pour chacun.
fn people(r: &Recap) -> Vec<Person> {
    let mut out: Vec<Person> = vec![];
    let mut place = std::collections::HashMap::new();
    for (uri, s, p) in &r.songs {
        for w in &s.artists {
            let i = *place.entry(w.name.to_lowercase()).or_insert_with(|| {
                out.push(Person { who: w.clone(), cover: s.cover.clone(), secs: 0.0, n: 0, tracks: vec![] });
                out.len() - 1
            });
            let e = &mut out[i];
            // Crédité deux fois sur le même titre, il ne l'a écouté qu'une.
            if e.tracks.last().is_none_or(|t| t.uri != *uri) {
                (e.secs, e.n) = (e.secs + p.secs, e.n + p.n);
                e.tracks.push(track_of(uri, s));
            }
        }
    }
    out.sort_by(|a, b| b.secs.total_cmp(&a.secs).then_with(|| a.who.name.cmp(&b.who.name)));
    out
}
/// Le haut commun aux pages de classement : retour, titre et période. Rend le bilan et l'âge de la page.
fn opened(app: &mut App, ui: &Ui, th: &Theme) -> ((Key, Recap), f32) {
    let pass = ui.ctx().cumulative_pass_nr();
    if pass.saturating_sub(app.recap.pass) > 2 {
        app.recap.since = Instant::now();
    }
    app.recap.pass = pass;
    let made = made(app);
    let t = app.recap.since.elapsed().as_secs_f32();
    if t < 1.8 * th.animation.max(0.1) {
        ui.ctx().request_repaint();
    }
    (made, t)
}
fn title(app: &mut App, ui: &mut Ui, th: &Theme, text: &str) {
    ui.horizontal(|ui| {
        if icon_btn(ui, th, icon::ARROW_LEFT, 34.0, false, "Retour au bilan").clicked() {
            app.acts.push(Action::Go(View::Recap));
        }
        ui.label(egui::RichText::new(text).font(FontId::new(26.0, semi())));
    });
}
/// Un podium : plus on est haut, plus la ligne est grande.
fn place(ui: &mut Ui, i: usize, sense: Sense) -> (Rect, Response) {
    let high = [84.0, 78.0, 73.0].get(i).copied().unwrap_or(68.0);
    let r = ui.allocate_exact_size(vec2(ui.available_width(), high), sense);
    if i == 2 {
        ui.add_space(6.0);
    }
    r
}
fn many(n: u32) -> String {
    format!("{n} écoute{}", if n > 1 { "s" } else { "" })
}
/// Tous les artistes de la période, du plus écouté au moins écouté.
pub fn artists(app: &mut App, ui: &mut Ui) {
    let th = app.th.clone();
    let (made, t) = opened(app, ui, &th);
    let list = app.recap.people.take().filter(|p| p.0 == made.0).unwrap_or_else(|| (made.0, people(&made.1)));
    scroll(ui, "bilan-artistes", |ui| {
        ui.set_max_width(ui.available_width() - 8.0);
        title(app, ui, &th, "Tes artistes");
        period(app, ui, &th);
        ui.add_space(10.0);
        ui.label(egui::RichText::new(&made.1.title).font(FontId::new(19.0, semi())).color(th.primary.0));
        let n = list.1.len();
        if n == 0 {
            dim(ui, &th, "Aucun artiste écouté dans Waves pendant cette période.");
            return;
        }
        dim(ui, &th, &format!("{n} artiste{}, du plus écouté au moins écouté.", if n > 1 { "s" } else { "" }));
        ui.add_space(8.0);
        let (most, all) = (list.1[0].secs.max(1.0), made.1.secs.max(1.0));
        for (i, a) in list.1.iter().enumerate() {
            let (row, resp) = place(ui, i, Sense::click());
            // Une longue liste ne dessine que ce qui se voit.
            if !ui.is_rect_visible(row) {
                continue;
            }
            let best = a.tracks.first().map_or("", |t| t.name.as_str());
            let e = Entry {
                i,
                name: &a.who.name,
                sub: if a.tracks.len() > 1 { format!("{} titres, surtout « {best} »", a.tracks.len()) } else { format!("« {best} »") },
                cover: a.cover.small.as_deref(),
                ic: icon::USER,
                big: long(a.secs),
                small: format!("{} · {:.0} %", many(a.n), a.secs / all * 100.0),
                part: (a.secs / most) as f32,
                moved: made.1.was.as_ref().map(|w| moved(i, w.1.get(&a.who.name.to_lowercase()))),
                play: Some("Lire ses titres de cette période"),
                now: false,
            };
            if ranked(app, ui, &th, &e, (row, &resp), made.0.0, grown(t, i.min(14), &th)) {
                app.acts.push(Action::PlayTracks(a.tracks.clone()));
            } else if !a.who.id.is_empty() && resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                app.acts.push(Action::Go(View::Artist(a.who.id.clone())));
            }
        }
        credit(ui, &th);
    });
    (app.recap.made, app.recap.people) = (Some(made), Some(list));
}
/// Tous les titres de la période, du plus écouté au moins écouté.
pub fn songs(app: &mut App, ui: &mut Ui) {
    let th = app.th.clone();
    let (made, t) = opened(app, ui, &th);
    scroll(ui, "bilan-titres", |ui| {
        ui.set_max_width(ui.available_width() - 8.0);
        title(app, ui, &th, "Tes titres");
        period(app, ui, &th);
        ui.add_space(10.0);
        ui.label(egui::RichText::new(&made.1.title).font(FontId::new(19.0, semi())).color(th.primary.0));
        let list = &made.1.songs;
        if list.is_empty() {
            dim(ui, &th, "Aucun titre écouté dans Waves pendant cette période.");
            return;
        }
        dim(ui, &th, &format!("{} titre{}, du plus écouté au moins écouté.", list.len(), if list.len() > 1 { "s" } else { "" }));
        ui.add_space(4.0);
        keep(app, ui, &th, list.len(), |n| list.iter().take(n).map(|(u, s, _)| track_of(u, s)).collect());
        ui.add_space(8.0);
        let most = list[0].2.n.max(1) as f32;
        for (i, (uri, s, p)) in list.iter().enumerate() {
            let (row, resp) = place(ui, i, Sense::click_and_drag());
            if !ui.is_rect_visible(row) {
                continue;
            }
            super::tracks::draggable(&resp, &track_of(uri, s));
            let e = Entry {
                i,
                name: &s.name,
                sub: s.artists.iter().map(|a| a.name.as_str()).collect::<Vec<_>>().join(", "),
                cover: s.cover.small.as_deref(),
                ic: icon::MUSIC_NOTE,
                big: many(p.n),
                small: long(p.secs),
                part: p.n as f32 / most,
                moved: made.1.was.as_ref().map(|w| moved(i, w.0.get(uri))),
                play: None,
                now: app.now.track.as_ref().is_some_and(|n| n.uri == *uri),
            };
            ranked(app, ui, &th, &e, (row, &resp), made.0.0, grown(t, i.min(14), &th));
            if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                app.acts.push(Action::PlayTracks(list[i..].iter().take(50).map(|(u, s, _)| track_of(u, s)).collect()));
            }
        }
        credit(ui, &th);
    });
    app.recap.made = Some(made);
}
/// « Tout lire » et « Garder en playlist », pour une liste de `len` titres. Elle n'est faite qu'au clic.
fn keep(app: &mut App, ui: &mut Ui, th: &Theme, len: usize, list: impl Fn(usize) -> Vec<Track>) {
    ui.horizontal(|ui| {
        if button(ui, th, icon::PLAY, "Tout lire", Kind::Main).clicked() {
            app.acts.push(Action::PlayTracks(list(50)));
        }
        if button(ui, th, icon::PLAYLIST, if len > 50 { "Garder les 50 premiers en playlist" } else { "Garder en playlist" }, Kind::Quiet).clicked() {
            app.acts.push(Action::NewPlaylist(list(50).into_iter().map(|t| t.uri).collect()));
        }
    });
}
/// « 5 semaines » ou « 3 mois ».
fn while_ago(days: i32) -> String {
    if days < 60 { format!("{} semaines", days / 7) } else if days < 730 { format!("{} mois", days / 30) } else { format!("{} ans", days / 365) }
}
/// Les titres laissés : d'après Waves, puis ceux du top de l'année de Spotify qui ont quitté celui du mois.
fn forgotten((mine, recent): (Vec<crate::stats::Lost>, std::collections::HashSet<String>), year: &[Track], month: &[Track]) -> Vec<Old> {
    let key = |t: &Track| song_key(&t.name, &t.artists);
    let mut seen: std::collections::HashSet<String> = recent;
    let mut out: Vec<Old> = vec![];
    for l in mine {
        if seen.insert(song_key(&l.song.name, &l.song.artists)) {
            out.push(Old { track: track_of(&l.uri, &l.song), much: many(l.play.n), since: format!("Pas lancé depuis {}", while_ago(l.days)) });
        }
    }
    // Sans le top du mois, on ne sait pas lesquels sont oubliés.
    if !month.is_empty() {
        seen.extend(month.iter().map(key));
        for t in year {
            if seen.insert(key(t)) {
                out.push(Old { track: t.clone(), much: "Dans ton top de l'année".into(), since: "Absent des 4 dernières semaines".into() });
            }
        }
    }
    out.truncate(100);
    out
}
/// La liste des oubliés, refaite seulement quand les chiffres changent.
fn olds(app: &mut App) -> ((u64, bool), Vec<Old>) {
    app.seek_tops(0);
    app.seek_tops(2);
    let ready = app.recap.tops[0].is_some() && app.recap.tops[2].is_some();
    let key = (app.stats.version, ready);
    app.recap.lost.take().filter(|l| l.0 == key).unwrap_or_else(|| {
        let of = |i: usize| app.recap.tops[i].as_ref().filter(|_| ready).map_or(&[][..], |t| &t.0);
        (key, forgotten(app.stats.lost(), of(2), of(0)))
    })
}
/// L'entrée vers les oubliés, sur le bilan : trois pochettes en éventail et le nombre de titres.
fn lost_card(app: &mut App, ui: &mut Ui, th: &Theme) {
    let list = olds(app);
    if !list.1.is_empty() {
        ui.add_space(14.0);
        let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 96.0), Sense::click());
        let h = hover_t(ui, &resp);
        let rad = CornerRadius::same((th.radius * 1.5).clamp(6.0, 22.0) as u8);
        ui.painter().rect(r, rad, mix(th.card.0, th.secondary.0, 0.05 + 0.06 * h), Stroke::new(1.0, mix(th.line.0.gamma_multiply(0.7), th.secondary.0, 0.35 + 0.4 * h)), StrokeKind::Inside);
        glass::rim(ui.painter(), th, r, f32::from(rad.nw), 0.6);
        // La première est devant, les autres s'écartent sous la souris.
        let shown = list.1.len().min(3);
        for (i, o) in list.1.iter().take(3).enumerate().rev() {
            let side = 60.0 - 7.0 * i as f32;
            let at = Rect::from_center_size(pos2(r.left() + 50.0 + (17.0 + 5.0 * h) * i as f32, r.center().y), Vec2::splat(side));
            faded(ui, at, 1.0 - 0.25 * i as f32, ("oubli", i), |ui| cover(ui, &mut app.images, th, o.track.cover.small.as_deref(), at, false, icon::MUSIC_NOTE));
        }
        let x = r.left() + 96.0 + 22.0 * (shown as f32 - 1.0);
        let n = list.1.len();
        line(ui, Rect::from_min_max(pos2(x, r.center().y - 25.0), pos2(r.right() - 46.0, r.center().y + 1.0)), "Les oubliés", FontId::new(18.0, semi()), th.text.0);
        line(ui, Rect::from_min_max(pos2(x, r.center().y + 2.0), pos2(r.right() - 46.0, r.center().y + 24.0)), &if n > 1 { format!("{n} titres que tu écoutais souvent, et plus maintenant") } else { "Un titre que tu écoutais souvent, et plus maintenant".into() }, FontId::proportional(13.5), th.text_dim.0);
        ui.painter().text(pos2(r.right() - 26.0 + 4.0 * h, r.center().y), Align2::CENTER_CENTER, icon::CARET_RIGHT, FontId::proportional(19.0), mix(th.text_dim.0, th.text.0, h));
        focus_ring(ui, &resp, r, rad, th);
        label_for(&resp, "Voir les oubliés");
        if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
            app.acts.push(Action::Go(View::RecapLost));
        }
    }
    app.recap.lost = Some(list);
}
/// Page des oubliés.
pub fn lost(app: &mut App, ui: &mut Ui) {
    let th = app.th.clone();
    let list = olds(app);
    scroll(ui, "bilan-oublies", |ui| {
        ui.set_max_width(ui.available_width() - 8.0);
        title(app, ui, &th, "Les oubliés");
        dim(ui, &th, "Les titres que tu écoutais souvent et que tu n'as pas relancés depuis un mois. En attendant que Waves te connaisse assez, Spotify complète avec ton top de l'année.");
        ui.add_space(8.0);
        if list.1.is_empty() {
            if list.0.1 {
                dim(ui, &th, "Rien d'oublié pour l'instant : tu écoutes encore tous tes préférés.");
            } else {
                skeleton(ui, &th, 5);
            }
            return;
        }
        keep(app, ui, &th, list.1.len(), |n| list.1.iter().take(n).map(|o| o.track.clone()).collect());
        ui.add_space(8.0);
        for (i, o) in list.1.iter().enumerate() {
            let (row, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 62.0), Sense::click_and_drag());
            if !ui.is_rect_visible(row) {
                continue;
            }
            super::tracks::draggable(&resp, &o.track);
            let h = hover_t(ui, &resp);
            ui.painter().rect_filled(row, th.rad(), th.hover.0.gamma_multiply(0.7 * h));
            let y = row.center().y;
            let img = Rect::from_center_size(pos2(row.left() + 34.0, y), Vec2::splat(48.0));
            cover(ui, &mut app.images, &th, o.track.cover.small.as_deref(), img, false, icon::MUSIC_NOTE);
            let side = (row.width() * 0.36).min(250.0);
            let now = app.now.track.as_ref().is_some_and(|n| n.uri == o.track.uri);
            let cell = |x: f32, to: f32, y: f32| Rect::from_min_max(pos2(x, y), pos2(to, y + 21.0));
            line(ui, cell(img.right() + 14.0, row.right() - side - 12.0, y - 21.0), &o.track.name, FontId::new(15.0, semi()), if now { th.primary.0 } else { th.text.0 });
            line(ui, cell(img.right() + 14.0, row.right() - side - 12.0, y + 1.0), &o.track.artist_line(), FontId::proportional(13.0), th.text_dim.0);
            line(ui, cell(row.right() - side, row.right() - 14.0, y - 21.0), &o.much, FontId::proportional(13.5), th.text.0);
            line(ui, cell(row.right() - side, row.right() - 14.0, y + 1.0), &o.since, FontId::proportional(12.5), th.text_dim.0);
            focus_ring(ui, &resp, row, th.rad(), &th);
            label_for(&resp, &format!("Lire {}", o.track.name));
            if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                app.acts.push(Action::PlayTracks(list.1[i..].iter().take(50).map(|o| o.track.clone()).collect()));
            }
        }
        credit(ui, &th);
    });
    app.recap.lost = Some(list);
}
/// Or, argent, bronze : le métal à gauche, où il est le plus clair, et à droite.
const METALS: [(Color32, Color32); 3] = [
    (Color32::from_rgb(0xff, 0xdf, 0x86), Color32::from_rgb(0xe3, 0xab, 0x2e)),
    (Color32::from_rgb(0xf0, 0xf4, 0xf9), Color32::from_rgb(0xae, 0xba, 0xca)),
    (Color32::from_rgb(0xec, 0xb0, 0x82), Color32::from_rgb(0xc0, 0x7c, 0x48)),
];
/// Encres gravées dans ce métal : la forte, puis la discrète. Les mêmes dans tous les thèmes.
fn engraved(i: usize) -> (Color32, Color32) {
    (mix(METALS[i].1, Color32::BLACK, 0.90), mix(METALS[i].1, Color32::BLACK, 0.78))
}
/// Une plaque de métal : un dégradé, un bord clair, et un reflet qui passe de temps en temps.
fn plaque(ui: &Ui, th: &Theme, r: Rect, i: usize, h: f32) {
    let rad = th.radius.clamp(6.0, 20.0);
    let (a, b) = METALS[i];
    let p = ui.painter().with_clip_rect(r.intersect(ui.clip_rect()));
    // Les deux bouts sont arrondis et unis ; le dégradé court entre eux.
    let (l, e) = (r.left() + rad, r.right() - rad);
    p.rect_filled(Rect::from_x_y_ranges(r.left()..=l + rad, r.y_range()), CornerRadius::same(rad as u8), a);
    p.rect_filled(Rect::from_x_y_ranges(e - rad..=r.right(), r.y_range()), CornerRadius::same(rad as u8), b);
    let mut m = egui::Mesh::default();
    for k in 0..=12 {
        let q = k as f32 / 12.0;
        let c = mix(a, b, q);
        // Le haut accroche la lumière au milieu ; aux bouts, il rejoint les arrondis sans trace.
        m.colored_vertex(pos2(egui::lerp(l..=e, q), r.top()), mix(c, Color32::WHITE, 0.26 * (q * std::f32::consts::PI).sin()));
        m.colored_vertex(pos2(egui::lerp(l..=e, q), r.bottom()), c);
    }
    (0..24).for_each(|k| m.add_triangle(k, k + 1, k + 2));
    p.add(m);
    if h > 0.0 {
        p.rect_filled(r, CornerRadius::same(rad as u8), Color32::WHITE.gamma_multiply(0.16 * h));
    }
    if th.animation > 0.0 {
        // Le reflet part de l'or, puis descend d'une marche.
        let t = (ui.input(|i| i.time) as f32 - 0.35 * i as f32).rem_euclid(6.5) / 1.5;
        if t < 1.0 {
            let (w, lean) = (90.0, r.height() * 0.6);
            let x = l - w + (e - l + 2.0 * w) * t;
            let glow = Color32::WHITE.gamma_multiply(0.62 * (t * std::f32::consts::PI).sin());
            let mut m = egui::Mesh::default();
            for (d, c) in [(-w, Color32::TRANSPARENT), (0.0, glow), (w, Color32::TRANSPARENT)] {
                m.colored_vertex(pos2((x + d + lean / 2.0).clamp(l, e), r.top()), c);
                m.colored_vertex(pos2((x + d - lean / 2.0).clamp(l, e), r.bottom()), c);
            }
            (0..4).for_each(|k| m.add_triangle(k, k + 1, k + 2));
            p.add(m);
        }
        if ui.input(|i| i.focused) {
            ui.ctx().request_repaint_after_secs(1.0 / 40.0);
        }
    }
    ui.painter().rect_stroke(r, CornerRadius::same(rad as u8), Stroke::new(1.5, mix(b, if th.dark { Color32::WHITE } else { Color32::BLACK }, if th.dark { 0.35 + 0.35 * h } else { 0.22 })), StrokeKind::Inside);
}
/// Ce que montre une ligne de classement.
struct Entry<'a> {
    i: usize,
    name: &'a str,
    sub: String,
    cover: Option<&'a str>,
    ic: &'a str,
    /// Ce qui classe, puis le détail à droite.
    big: String,
    small: String,
    /// Longueur de la barre, de 0 à 1.
    part: f32,
    moved: Option<Move>,
    /// Le bouton lecture et ce qu'il fait. `None` : c'est la ligne entière qui lance.
    play: Option<&'a str>,
    /// C'est ce qui joue.
    now: bool,
}
/// Une ligne de classement. Vrai si on a cliqué sur son bouton lecture.
fn ranked(app: &mut App, ui: &mut Ui, th: &Theme, l: &Entry, (row, resp): (Rect, &Response), span: Span, k: f32) -> bool {
    let i = l.i;
    let inside = ui.rect_contains_pointer(row);
    let h = ui.ctx().animate_bool_responsive(resp.id.with("survol"), inside || resp.has_focus());
    let mut play = false;
    faded(ui, row, k, ("place", i), |ui| {
        let y = row.center().y;
        let top = i < METALS.len();
        // Sur le métal, les textes sont gravés en sombre.
        let (strong, soft) = if top { engraved(i) } else { (th.text.0, th.text_dim.0) };
        // Avec une flèche dessous, le rang remonte un peu.
        let up = if l.moved.is_some() { 9.0 } else { 0.0 };
        if top {
            plaque(ui, th, row.shrink2(vec2(0.0, 1.0)), i, h);
            let c = pos2(row.left() + 30.0, y - up);
            ui.painter().circle(c, if up > 0.0 { 15.5 } else { 17.0 }, strong, Stroke::new(2.0, mix(METALS[i].0, Color32::WHITE, 0.4)));
            ui.painter().text(c, Align2::CENTER_CENTER, (i + 1).to_string(), FontId::new(18.0, semi()), METALS[i].0);
        } else {
            ui.painter().rect_filled(row, th.rad(), th.hover.0.gamma_multiply(0.7 * h));
            ui.painter().text(pos2(row.left() + 30.0, y - up), Align2::CENTER_CENTER, (i + 1).to_string(), FontId::new(15.0, semi()), th.text_dim.0);
        }
        if let Some(m) = l.moved {
            arrow(ui, th, pos2(row.left() + 30.0, y + if top { 18.0 } else { 11.0 }), m, top.then_some(soft), || moved_text(m, i, span), resp.id.with("place"));
        }
        let img = Rect::from_center_size(pos2(row.left() + 90.0, y), Vec2::splat([60.0, 56.0, 54.0].get(i).copied().unwrap_or(52.0)));
        cover(ui, &mut app.images, th, l.cover, img, false, l.ic);
        let side = (row.width() * 0.34).min(280.0);
        let end = row.right() - side - 14.0;
        let text = Rect::from_min_max(pos2(img.right() + 14.0, row.top()), pos2(end - if l.play.is_some() { 40.0 * h } else { 0.0 }, row.bottom()));
        line(ui, Rect::from_min_max(pos2(text.left(), y - 24.0), pos2(text.right(), y)), l.name, FontId::new(if top { 18.0 } else { 16.0 }, semi()), if l.now && !top { th.primary.0 } else { strong });
        line(ui, Rect::from_min_max(pos2(text.left(), y + 1.0), pos2(text.right(), y + 22.0)), &l.sub, FontId::proportional(13.0), soft);
        if let Some(tip) = l.play.filter(|_| h > 0.05) {
            let b = Rect::from_center_size(pos2(end - 16.0, y), Vec2::splat(34.0));
            let pr = ui.interact(b, resp.id.with("lire"), Sense::click()).on_hover_cursor(CursorIcon::PointingHand).on_hover_text(tip);
            let c = if top { mix(strong, Color32::WHITE, if pr.hovered() { 0.18 } else { 0.0 }) } else if pr.hovered() { th.secondary.0 } else { th.primary.0 };
            ui.painter().circle_filled(b.center(), 17.0 * h, c);
            ui.painter().text(b.center(), Align2::CENTER_CENTER, icon::PLAY, FontId::new((15.0 * h).max(1.0), fill()), Theme::on(c));
            label_for(&pr, &format!("{tip} : {}", l.name));
            play = pr.clicked();
        }
        // Le temps d'abord : c'est lui qui classe.
        let bar = Rect::from_min_size(pos2(row.right() - side, y + 9.0), vec2(side - 24.0, 6.0));
        let (rail, ink) = if top {
            (strong.gamma_multiply(0.20), soft)
        } else {
            (th.selected.0, mix(th.selected.0, th.primary.0, 0.45 + 0.45 * l.part))
        };
        ui.painter().rect_filled(bar, 3, rail);
        ui.painter().rect_filled(Rect::from_min_size(bar.min, vec2((bar.width() * l.part * k).max(6.0), 6.0)), 3, ink);
        ui.painter().text(pos2(bar.left(), y - 9.0), Align2::LEFT_CENTER, &l.big, FontId::new(if top { 17.0 } else { 15.0 }, semi()), strong);
        ui.painter().text(pos2(bar.right(), y - 9.0), Align2::RIGHT_CENTER, &l.small, FontId::proportional(12.5), soft);
    });
    focus_ring(ui, resp, row, th.rad(), th);
    label_for(resp, &format!("{} : {}", l.name, l.big));
    play
}
/// Barres de la petite tuile : nom court, nom complet, secondes. Un mois se lit mieux par semaine.
fn chunks(span: Span, bars: &[(String, String, f64)]) -> Vec<(String, String, f64)> {
    if span != Span::Month {
        return bars.to_vec();
    }
    bars.chunks(7)
        .enumerate()
        .map(|(i, c)| {
            let (from, to) = (i * 7 + 1, i * 7 + c.len());
            (format!("{from}"), if from == to { c[0].1.clone() } else { format!("Du {from} au {}", c[c.len() - 1].1) }, c.iter().map(|b| b.2).sum())
        })
        .collect()
}
/// La période en tuiles : le temps en grand, le titre préféré avec sa pochette, puis quatre repères.
fn mosaic(app: &mut App, ui: &mut Ui, th: &Theme, r: &Recap, t: f32) {
    ui.add_space(8.0);
    const GAP: f32 = 12.0;
    let span = app.recap.span;
    let w = ui.available_width();
    let wide = w > 640.0;
    // Tuiles : place dans la grille, en points.
    let (one, two) = (164.0, 138.0);
    let at = |x: f32, y: f32, w: f32, h: f32| Rect::from_min_size(pos2(x, y), vec2(w, h));
    let high = if wide { one + GAP + two } else { one + two + 2.0 * two + 3.0 * GAP };
    let (all, _) = ui.allocate_exact_size(vec2(w, high), Sense::hover());
    let o = all.min;
    let tiles: [Rect; 6] = if wide {
        let big = ((w - GAP) * 0.56).round();
        // La tuile des barres est un peu plus large que les trois autres.
        let small = (w - 3.0 * GAP) / 4.5;
        let y = o.y + one + GAP;
        [at(o.x, o.y, big, one), at(o.x + big + GAP, o.y, w - big - GAP, one), at(o.x, y, small, two), at(o.x + small + GAP, y, small, two), at(o.x + 2.0 * (small + GAP), y, small, two), at(o.x + 3.0 * (small + GAP), y, small * 1.5, two)]
    } else {
        let half = (w - GAP) / 2.0;
        let (y1, y2) = (o.y + one + GAP, o.y + one + two + 2.0 * GAP);
        let y3 = y2 + two + GAP;
        [at(o.x, o.y, w, one), at(o.x, y1, w, two), at(o.x, y2, half, two), at(o.x + half + GAP, y2, half, two), at(o.x, y3, half, two), at(o.x + half + GAP, y3, half, two)]
    };
    let rad = CornerRadius::same((th.radius * 1.5).clamp(6.0, 22.0) as u8);
    let k = f64::from(grown(t * 0.7, 0, th));
    let best = r.bars.iter().enumerate().max_by(|a, b| a.1.2.total_cmp(&b.1.2)).map_or(0, |b| b.0);
    let tint = |c: Color32, k: f32| mix(if th.dark { mix(th.card.0, th.bg.0, 0.35) } else { th.card.0 }, c, k);
    let fills = [tint(th.primary.0, if th.dark { 0.42 } else { 0.20 }), th.card.0, th.card.0, th.card.0, tint(th.alternate.0, if th.dark { 0.26 } else { 0.18 }), th.card.0];
    let song = r.songs.first();
    let (mut play, mut open) = (false, None);
    for (i, tile) in tiles.into_iter().enumerate() {
        let a = grown(t, i * 3, th);
        let tile = tile.translate(vec2(0.0, 16.0 * (1.0 - a)));
        faded(ui, tile, a, ("tuile", i), |ui| {
            let resp = ui.interact(tile, ui.scope_id().with("tuile"), if matches!(i, 1..=3) { Sense::click() } else { Sense::hover() });
            let h = hover_t(ui, &resp);
            ui.painter().rect(tile, rad, mix(fills[i], th.text.0, 0.035 * h), Stroke::new(1.0, mix(th.line.0.gamma_multiply(0.7), [th.primary.0, th.primary.0, th.line.0, th.info.0, th.alternate.0, th.line.0][i], 0.35 + 0.4 * h)), StrokeKind::Inside);
            glass::rim(ui.painter(), th, tile, f32::from(rad.nw), 0.6);
            let q = tile.shrink2(vec2(20.0, 16.0));
            let row = |y: f32, h: f32| Rect::from_min_size(pos2(q.left(), q.top() + y), vec2(q.width(), h));
            let soft = mix(th.text_dim.0, th.text.0, 0.35);
            // Le gabarit commun des petites tuiles : un signe, une valeur, une légende, un détail.
            let small = |ui: &Ui, ic: &str, color: Color32, value: &str, name: &str, sub: &str| {
                let ink = if th.dark { color } else { mix(color, th.text.0, 0.4) };
                ui.painter().text(pos2(q.left() + 9.0, q.top() + 10.0), Align2::CENTER_CENTER, ic, FontId::proportional(19.0), ink);
                line(ui, Rect::from_min_max(pos2(q.left() + 26.0, q.top()), pos2(q.right(), q.top() + 20.0)), name, FontId::proportional(13.0), soft);
                let size = if ui.painter().layout_no_wrap(value.into(), FontId::new(30.0, semi()), th.text.0).size().x > q.width() { 23.0 } else { 30.0 };
                line(ui, row(34.0, 40.0), value, FontId::new(size, semi()), th.text.0);
                line(ui, row(82.0, 20.0), sub, FontId::proportional(13.0), th.text_dim.0);
            };
            match i {
                0 => {
                    line(ui, row(0.0, 20.0), "Temps d'écoute", FontId::proportional(14.0), soft);
                    ui.painter().text(pos2(q.left() - 2.0, q.top() + 63.0), Align2::LEFT_CENTER, long(r.secs * k), FontId::new(58.0, semi()), th.text.0);
                    let change = r.before.filter(|b| *b >= 60.0).map(|b| ((r.secs / b - 1.0) * 100.0).round());
                    let (ic, text) = match change {
                        Some(v) if v >= 1.0 => (icon::TREND_UP, format!("{v:.0} % de plus que la période d'avant")),
                        Some(v) if v <= -1.0 => (icon::TREND_DOWN, format!("{:.0} % de moins que la période d'avant", -v)),
                        Some(_) => (icon::EQUALS, "Autant que la période d'avant".into()),
                        None => (icon::CALENDAR_BLANK, format!("{} par jour d'écoute", long(r.secs / r.days.max(1) as f64))),
                    };
                    ui.painter().text(pos2(q.left() + 9.0, q.bottom() - 10.0), Align2::CENTER_CENTER, ic, FontId::proportional(18.0), th.text.0);
                    line(ui, Rect::from_min_max(pos2(q.left() + 28.0, q.bottom() - 20.0), q.max), &text, FontId::proportional(13.5), soft);
                }
                1 => {
                    let Some((uri, s, p)) = song else { return };
                    // La pochette entière et carrée : le reste de la tuile s'arrange autour.
                    let side = tile.height() - 32.0;
                    let img = Rect::from_min_size(tile.min + vec2(16.0, 16.0), Vec2::splat(side));
                    cover(ui, &mut app.images, th, s.cover.large.as_deref(), img, false, icon::MUSIC_NOTE);
                    let x = img.right() + 16.0;
                    let row = |y: f32, h: f32| Rect::from_min_max(pos2(x, tile.center().y + y), pos2(tile.right() - 16.0, tile.center().y + y + h));
                    let label = match span { Span::Week => "Titre de la semaine", Span::Month => "Titre du mois", Span::Year => "Titre de l'année", Span::All => "Ton titre préféré" };
                    line(ui, row(-52.0, 20.0), label, FontId::proportional(12.5), if th.dark { th.primary.0 } else { mix(th.primary.0, th.text.0, 0.2) });
                    let now = app.now.track.as_ref().is_some_and(|t| t.uri == *uri);
                    line(ui, row(-31.0, 28.0), &s.name, FontId::new(19.0, semi()), if now { th.primary.0 } else { th.text.0 });
                    line(ui, row(-3.0, 20.0), &s.artists.iter().map(|a| a.name.as_str()).collect::<Vec<_>>().join(", "), FontId::proportional(13.5), th.text_dim.0);
                    line(ui, row(27.0, 20.0), &format!("{} écoute{} · {}", p.n, if p.n > 1 { "s" } else { "" }, long(p.secs)), FontId::proportional(13.0), soft);
                    label_for(&resp, &format!("Lire {}", s.name));
                    focus_ring(ui, &resp, tile, rad, th);
                    play = resp.on_hover_cursor(CursorIcon::PointingHand).on_hover_text("Lire ce titre").clicked();
                }
                2 | 3 => {
                    let (ink, tip, to) = if i == 2 { (th.primary.0, "Voir tous tes titres", View::RecapSongs) } else { (th.info.0, "Voir tous tes artistes", View::RecapArtists) };
                    if i == 2 {
                        let s = if r.distinct > 1 { "s" } else { "" };
                        small(ui, icon::MUSIC_NOTES, ink, &format!("{:.0}", f64::from(r.plays) * k), if r.plays > 1 { "Écoutes" } else { "Écoute" }, &format!("{} titre{s} différent{s}", r.distinct));
                    } else {
                        small(ui, icon::USERS_THREE, ink, &format!("{:.0}", r.artists.len() as f64 * k), if r.artists.len() > 1 { "Artistes" } else { "Artiste" }, &r.artists.first().map_or(String::new(), |a| format!("surtout {}", a.0.name)));
                    }
                    // Une flèche dit qu'il y a une page derrière ; elle avance sous la souris.
                    ui.painter().text(pos2(q.right() - 6.0 + 4.0 * h, q.top() + 10.0), Align2::CENTER_CENTER, icon::CARET_RIGHT, FontId::proportional(16.0), mix(th.text_dim.0, ink, h));
                    label_for(&resp, tip);
                    focus_ring(ui, &resp, tile, rad, th);
                    if resp.on_hover_cursor(CursorIcon::PointingHand).on_hover_text(tip).clicked() {
                        open = Some(to);
                    }
                }
                4 => small(ui, icon::TROPHY, th.alternate.0, &long(r.bars[best].2), "Record", &r.bars[best].1),
                _ => {
                    let bars = chunks(span, &r.bars);
                    let name = match span { Span::Week => "Par jour", Span::Month => "Par semaine", Span::Year => "Par mois", Span::All => "Au fil du temps" };
                    line(ui, row(0.0, 20.0), name, FontId::proportional(13.0), soft);
                    let top = bars.iter().map(|b| b.2).fold(0.0, f64::max).max(1.0);
                    let most = bars.iter().enumerate().max_by(|a, b| a.1.2.total_cmp(&b.1.2)).map_or(0, |b| b.0);
                    let area = Rect::from_min_max(pos2(q.left(), q.top() + 28.0), pos2(q.right(), q.bottom() - 16.0));
                    let step = area.width() / bars.len() as f32;
                    let bw = (step * 0.66).min(30.0);
                    for (j, (short, name, secs)) in bars.iter().enumerate() {
                        let x = area.left() + step * (j as f32 + 0.5);
                        let cell = ui.interact(Rect::from_x_y_ranges(x - step / 2.0..=x + step / 2.0, area.top()..=q.bottom()), ui.scope_id().with(("barre", j)), Sense::hover());
                        let h = hover_t(ui, &cell);
                        let v = (secs / top) as f32;
                        let tall = if *secs > 0.0 { (area.height() * v * grown(t, 10 + j * 8 / bars.len().max(8), th)).max(4.0) } else { 3.0 };
                        let c = if *secs <= 0.0 { th.selected.0 } else if j == most { th.primary.0 } else { mix(th.selected.0, th.primary.0, 0.30 + 0.40 * v) };
                        ui.painter().rect_filled(Rect::from_min_max(pos2(x - bw / 2.0, area.bottom() - tall), pos2(x + bw / 2.0, area.bottom())), CornerRadius::same((bw / 3.0).min(6.0) as u8), mix(c, th.text.0, 0.22 * h));
                        // Douze mois ne tiennent pas en toutes lettres : leur initiale suffit.
                        let text: String = if short.is_empty() { String::new() } else if bars.len() > 7 && span == Span::Year { short.chars().take(1).collect::<String>().to_uppercase() } else if bars.len() > 8 && j % 2 == 1 { String::new() } else if span == Span::Week { short.chars().take(1).collect() } else { short.trim_end_matches('.').to_owned() };
                        ui.painter().text(pos2(x, q.bottom() - 4.0), Align2::CENTER_CENTER, text, FontId::proportional(11.0), mix(th.text_dim.0, th.text.0, h));
                        cell.on_hover_text_at_pointer(format!("{name} : {}", if *secs > 0.0 { long(*secs) } else { "rien".into() }));
                    }
                }
            }
        });
    }
    if let Some(v) = open {
        app.acts.push(Action::Go(v));
    }
    if let (true, Some((uri, s, _))) = (play, song) {
        app.acts.push(Action::PlayTracks(vec![track_of(uri, s)]));
    }
}
/// Un titre du bilan, tel que le lecteur l'attend.
fn track_of(uri: &str, s: &crate::stats::Song) -> Track {
    Track { uri: uri.into(), id: uri.rsplit(':').next().unwrap_or_default().into(), name: s.name.clone(), artists: s.artists.clone(), album: s.album.clone(), cover: s.cover.clone(), duration_ms: s.ms, playable: true, ..Default::default() }
}
fn tops(app: &mut App, ui: &mut Ui, th: &Theme, r: &Recap, t: f32) {
    section(ui, "Tes titres");
    let list: Vec<Track> = r.songs.iter().take(50).map(|(uri, s, _)| track_of(uri, s)).collect();
    let most = r.songs.first().map_or(1, |s| s.2.n).max(1) as f32;
    for (i, ((_, s, p), track)) in r.songs.iter().zip(&list).take(10).enumerate() {
        let a = grown(t, i, th);
        let (row, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 52.0), Sense::click_and_drag());
        super::tracks::draggable(&resp, track);
        let h = hover_t(ui, &resp);
        faded(ui, row, a, ("titre", i), |ui| {
            ui.painter().rect_filled(row, th.rad(), th.hover.0.gamma_multiply(0.7 * h));
            let y = row.center().y;
            let m = r.was.as_ref().map(|w| moved(i, w.0.get(&track.uri)));
            ui.painter().text(pos2(row.left() + 22.0, y - if m.is_some() { 8.0 } else { 0.0 }), Align2::CENTER_CENTER, format!("{}", i + 1), FontId::new(if i < 3 { 19.0 } else { 15.0 }, semi()), if i < 3 { th.primary.0 } else { th.text_dim.0 });
            if let Some(m) = m {
                arrow(ui, th, pos2(row.left() + 22.0, y + 12.0), m, None, || moved_text(m, i, app.recap.span), resp.id.with("place"));
            }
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
    keep(app, ui, th, r.songs.len(), |_| list.clone());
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

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn podium_lisible() {
        for (i, (a, b)) in METALS.into_iter().enumerate() {
            let (strong, soft) = engraved(i);
            for c in [a, b] {
                let (x, y) = (crate::theme::ratio(strong, c), crate::theme::ratio(soft, c));
                assert!(x >= 4.5 && y >= 4.5, "marche {} : {x:.1} {y:.1}", i + 1);
            }
        }
    }
    #[test]
    fn les_artistes_sont_ranges_par_temps() {
        use crate::stats::{Play, Song};
        let song = |u: &str, who: &[&str], n: u32, secs: f64| (u.to_owned(), Song { name: u.into(), artists: who.iter().map(|w| Named { name: w.to_string(), id: w.to_string() }).collect(), ..Default::default() }, Play { n, secs });
        // Beaucoup de titres courts, ou un seul très long : c'est le temps qui classe.
        let r = Recap { songs: vec![song("a", &["Court"], 9, 300.0), song("b", &["Long", "Court"], 2, 900.0), song("c", &["Long", "long"], 1, 50.0)], ..Default::default() };
        let p = people(&r);
        let got: Vec<_> = p.iter().map(|p| (p.who.name.as_str(), p.secs, p.n, p.tracks.len())).collect();
        assert_eq!(got, [("Court", 1200.0, 11, 2), ("Long", 950.0, 3, 2)]);
        assert_eq!(p[1].tracks[0].name, "b");
    }
    #[test]
    fn les_fleches_disent_le_chemin() {
        assert_eq!((moved(0, Some(&2)), moved(3, Some(&1)), moved(1, Some(&1)), moved(0, None)), (Move::Up(2), Move::Down(2), Move::Same, Move::New));
        assert_eq!((moved_text(Move::Up(2), 0, Span::Month), moved_text(Move::Down(2), 2, Span::Week)), ("3e le mois d'avant".into(), "1er la semaine d'avant".into()));
    }
    #[test]
    fn les_oublies_viennent_de_waves_puis_de_spotify() {
        use crate::stats::{Lost, Play, Song};
        let t = |n: &str| Track { uri: format!("spotify:track:{n}"), name: n.into(), artists: vec![Named { name: "Un".into(), ..Default::default() }], ..Default::default() };
        let mine = || (vec![Lost { uri: "spotify:track:a".into(), song: Song { name: "A".into(), artists: t("a").artists, ..Default::default() }, play: Play { n: 9, secs: 900.0 }, days: 87 }], [song_key("b", &t("b").artists)].into());
        let names = |l: Vec<Old>| l.into_iter().map(|o| o.track.name).collect::<Vec<_>>();
        // « a » n'est montré qu'une fois ; « b » vient d'être écouté ; « c » est encore dans le top du mois.
        assert_eq!(names(forgotten(mine(), &[t("a"), t("b"), t("c"), t("d")], &[t("c")])), ["A", "d"]);
        assert_eq!(names(forgotten(mine(), &[t("d")], &[])), ["A"], "sans top du mois, Spotify ne complète pas");
        assert_eq!((while_ago(30), while_ago(87)), ("4 semaines".into(), "2 mois".into()));
    }
    #[test]
    fn un_mois_se_lit_par_semaine() {
        let bars: Vec<_> = (1..=30).map(|d| (String::new(), format!("{d} novembre"), 10.0)).collect();
        let c = chunks(Span::Month, &bars);
        assert_eq!((c.len(), c[0].2, c[4].2, c[4].1.as_str()), (5, 70.0, 20.0, "Du 29 au 30 novembre"));
        assert_eq!(c.iter().map(|b| b.2).sum::<f64>(), 300.0, "aucun jour oublié");
        assert_eq!(chunks(Span::Month, &bars[..29])[4].1, "29 novembre");
        assert_eq!(chunks(Span::Year, &bars[..12]).len(), 12);
    }
}
