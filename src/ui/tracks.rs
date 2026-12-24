//! Liste de morceaux : tri, filtre, menu du clic droit.
use super::*;

pub enum From<'a> {
    /// Playlist ou album : Spotify enchaîne tout seul sur la suite.
    Context(&'a str),
    /// Simple liste : on envoie les morceaux un par un.
    Loose,
}
pub struct Opts<'a> {
    pub from: From<'a>,
    pub show_album: bool,
    pub show_date: bool,
    /// Playlist dont l'utilisateur peut retirer des morceaux.
    pub editable: Option<&'a str>,
    pub sortable: bool,
}
#[derive(Clone, Copy, PartialEq, Default)]
pub enum Sort {
    #[default]
    Order,
    Title,
    Artist,
    Album,
    Date,
    Length,
}
#[derive(Clone, Default)]
pub struct ListState {
    pub filter: String,
    pub sort: Sort,
    pub reverse: bool,
}

/// Indices à afficher, dans l'ordre voulu.
pub fn arrange(list: &[Track], st: &ListState) -> Vec<usize> {
    let f = deunicode::deunicode(st.filter.trim()).to_lowercase();
    let mut idx: Vec<usize> = (0..list.len())
        .filter(|&i| f.is_empty() || deunicode::deunicode(&format!("{} {} {}", list[i].name, list[i].artist_line(), list[i].album.name)).to_lowercase().contains(&f))
        .collect();
    match st.sort {
        Sort::Order => {}
        Sort::Title => idx.sort_by_cached_key(|&i| list[i].name.to_lowercase()),
        Sort::Artist => idx.sort_by_cached_key(|&i| list[i].artist_line().to_lowercase()),
        Sort::Album => idx.sort_by_cached_key(|&i| list[i].album.name.to_lowercase()),
        Sort::Date => idx.sort_by(|&a, &b| list[a].added_at.cmp(&list[b].added_at)),
        Sort::Length => idx.sort_by_key(|&i| list[i].duration_ms),
    }
    if st.reverse {
        idx.reverse();
    }
    idx
}

fn columns(rect: Rect, o: &Opts) -> (Rect, Rect, Rect, Rect) {
    let right = rect.right() - 14.0;
    let time = Rect::from_x_y_ranges(right - 52.0..=right, rect.y_range());
    let date_w = if o.show_date && rect.width() > 760.0 { 100.0 } else { 0.0 };
    let date = Rect::from_x_y_ranges(time.left() - date_w - 36.0..=time.left() - 36.0, rect.y_range());
    let left = rect.left() + 48.0;
    let space = date.left() - left - 12.0;
    let album_w = if o.show_album && rect.width() > 560.0 { space * 0.4 } else { 0.0 };
    let title = Rect::from_x_y_ranges(left..=left + space - album_w - 12.0, rect.y_range());
    let album = Rect::from_x_y_ranges(date.left() - 12.0 - album_w..=date.left() - 12.0, rect.y_range());
    (title, album, date, time)
}

fn header(ui: &mut Ui, cx: &Cx, st: &mut ListState, o: &Opts) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 30.0), Sense::hover());
    let (title, album, date, time) = columns(rect, o);
    let th = cx.th;
    let mut head = |r: Rect, text: &str, s: Sort| {
        if r.width() < 20.0 {
            return;
        }
        let on = st.sort == s;
        let shown = if on && s != Sort::Order { format!("{text} {}", if st.reverse { icon::CARET_DOWN } else { icon::CARET_UP }) } else { text.into() };
        let c = if on && s != Sort::Order { th.primary.0 } else { th.text_dim.0 };
        if !o.sortable {
            line(ui, r, text, FontId::proportional(12.5), th.text_dim.0);
        } else if link(ui, r, &shown, FontId::proportional(12.5), c, th.text.0, ("tri", text)).clicked() {
            // Un clic trie, un deuxième inverse, un troisième revient à l'ordre d'origine.
            (st.sort, st.reverse) = if !on { (s, false) } else if !st.reverse { (s, true) } else { (Sort::Order, false) };
        }
    };
    head(title, "Titre", Sort::Title);
    if title.width() > 220.0 {
        head(Rect::from_x_y_ranges(title.left() + 90.0..=title.right(), title.y_range()), "Artiste", Sort::Artist);
    }
    head(album, "Album", Sort::Album);
    if o.show_date {
        head(date, "Ajouté le", Sort::Date);
    }
    head(time, "Durée", Sort::Length);
    ui.painter().hline(rect.x_range(), rect.bottom(), Stroke::new(1.0, th.line.0));
}

/// En-tête + liste défilante. Seules les lignes visibles sont dessinées.
pub fn list(ui: &mut Ui, cx: &mut Cx, id: &str, tracks: &[Track], st: &mut ListState, o: Opts) {
    let before = (st.sort, st.reverse);
    header(ui, cx, st, &o);
    if before != (st.sort, st.reverse) {
        fx::start(ui.ctx(), fx::key("tri"), 0);
    }
    let idx = arrange(tracks, st);
    if idx.is_empty() && !st.filter.trim().is_empty() {
        ui.add_space(20.0);
        ui.vertical_centered(|ui| dim(ui, cx.th, "Aucun titre ne correspond au filtre."));
        return;
    }
    ui.spacing_mut().item_spacing.y = 0.0;
    // Un nouveau tri apparaît en fondu, au lieu de sauter.
    ui.multiply_opacity(fx::progress(ui.ctx(), fx::key("tri"), 0.28).map_or(1.0, |(k, _)| fx::out(k)));
    egui::ScrollArea::vertical().id_salt(id).auto_shrink(false).show_rows(ui, cx.th.row_height, idx.len(), |ui, range| {
        for n in range {
            row(ui, cx, tracks, &idx, n, &o);
        }
    });
}
/// Quelques lignes sans défilement propre (accueil, recherche, artiste).
pub fn plain(ui: &mut Ui, cx: &mut Cx, tracks: &[Track], max: usize) {
    let idx: Vec<usize> = (0..tracks.len()).collect();
    let o = Opts { from: From::Loose, show_album: true, show_date: false, editable: None, sortable: false };
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        for n in 0..tracks.len().min(max) {
            row(ui, cx, tracks, &idx, n, &o);
        }
    });
}

fn play(cx: &mut Cx, tracks: &[Track], idx: &[usize], n: usize, o: &Opts) {
    let natural = idx.len() == tracks.len() && idx.windows(2).all(|w| w[0] < w[1]);
    match o.from {
        // Une liste triée ou filtrée doit être jouée dans l'ordre affiché.
        From::Context(uri) if natural => cx.act(Action::PlayContext { uri: uri.into(), start: Some(tracks[idx[n]].clone()) }),
        _ => {
            let list: Vec<Track> = idx[n..].iter().map(|&i| &tracks[i]).filter(|t| t.playable).take(100).cloned().collect();
            cx.act(Action::PlayTracks(list));
        }
    }
}

fn row(ui: &mut Ui, cx: &mut Cx, tracks: &[Track], idx: &[usize], n: usize, o: &Opts) {
    let t = &tracks[idx[n]];
    let th = cx.th;
    let (rect, r) = ui.allocate_exact_size(vec2(ui.available_width(), th.row_height), Sense::click_and_drag());
    if !ui.is_rect_visible(rect) {
        return;
    }
    draggable(&r, t);
    // Après un retrait, les lignes du dessous remontent en douceur.
    let up = if o.editable.is_some() { fx::progress(ui.ctx(), fx::key("retrait"), 0.3).filter(|(_, from)| n >= *from as usize).map_or(0.0, |(k, _)| 1.0 - fx::out(k)) } else { 0.0 };
    let rect = rect.translate(vec2(0.0, up * th.row_height));
    let current = cx.now.track.as_ref().is_some_and(|x| x.uri == t.uri);
    // `rect_contains_pointer` reste vrai au-dessus des liens de la ligne.
    let over = ui.rect_contains_pointer(rect);
    let h = ui.ctx().animate_bool_responsive(ui.scope_id().with(("ligne", n, &t.uri)), over || r.has_focus());
    let inner = rect.shrink2(vec2(0.0, 1.0));
    if current {
        ui.painter().rect_filled(inner, th.rad_small(), th.primary.0.gamma_multiply(0.14));
    }
    ui.painter().rect_filled(inner, th.rad_small(), th.hover.0.gamma_multiply(h));
    let alpha = if t.playable { 1.0 } else { 0.4 };
    let (title, album, date, time) = columns(rect, o);

    let num = Rect::from_x_y_ranges(rect.left()..=rect.left() + 44.0, rect.y_range());
    if over && t.playable {
        let b = ui.interact(num, r.id.with("lire"), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
        let playing = current && cx.now.playing;
        ui.painter().text(num.center(), Align2::CENTER_CENTER, if playing { icon::PAUSE } else { icon::PLAY }, FontId::new(16.0, fill()), if b.hovered() { th.primary.0 } else { th.text.0 });
        label_for(&b, &format!("Lire {}", t.name));
        if b.clicked() {
            if current { cx.act(Action::Toggle) } else { play(cx, tracks, idx, n, o) }
        }
    } else if current {
        equalizer(ui, num.center(), th, cx.now.playing);
    } else {
        ui.painter().text(num.center(), Align2::CENTER_CENTER, (n + 1).to_string(), FontId::proportional(13.0), th.text_dim.0.gamma_multiply(alpha));
    }

    let s = th.row_height - 14.0;
    let img = Rect::from_min_size(pos2(title.left(), rect.center().y - s / 2.0), Vec2::splat(s));
    cover(ui, cx.images, th, t.cover.small.as_deref(), img, false, icon::MUSIC_NOTE);
    let tx = Rect::from_min_max(pos2(img.right() + 12.0, rect.center().y - 19.0), pos2(title.right(), rect.center().y + 19.0));
    let color = if current { mix(th.primary.0, th.text.0, 0.35) } else { th.text.0 };
    line(ui, Rect::from_min_size(tx.min, vec2(tx.width(), 20.0)), &t.name, FontId::new(14.0, semi()), color.gamma_multiply(alpha));
    let mut x = tx.left();
    let y = tx.top() + 19.0;
    if t.explicit {
        let b = Rect::from_min_size(pos2(x, y + 2.5), Vec2::splat(14.0));
        ui.painter().rect_filled(b, 3, th.selected.0);
        ui.painter().text(b.center(), Align2::CENTER_CENTER, "E", FontId::new(10.0, semi()), th.text.0);
        x += 19.0;
    }
    for (i, a) in t.artists.iter().enumerate() {
        if x > tx.right() - 16.0 {
            break;
        }
        if i > 0 {
            x = line(ui, Rect::from_min_size(pos2(x, y), vec2(12.0, 19.0)), ",", FontId::proportional(12.5), th.text_dim.0).right() + 3.0;
        }
        let area = Rect::from_min_max(pos2(x, y), pos2(tx.right(), y + 19.0));
        let l = link(ui, area, &a.name, FontId::proportional(12.5), th.text_dim.0.gamma_multiply(alpha), th.text.0, ("artiste", n, i));
        if l.clicked() && !a.id.is_empty() {
            cx.act(Action::Go(View::Artist(a.id.clone())));
        }
        x = l.rect.right();
    }
    if album.width() > 20.0 && link(ui, album, &t.album.name, FontId::proportional(13.0), th.text_dim.0.gamma_multiply(alpha), th.text.0, ("album", n)).clicked() && !t.album.id.is_empty() {
        cx.act(Action::Go(View::Album(t.album.id.clone())));
    }
    if date.width() > 20.0 && o.show_date {
        let d: Vec<&str> = t.added_at.split('-').collect();
        if let [y, m, d] = d[..] {
            line(ui, date, &format!("{d}/{m}/{y}"), FontId::proportional(13.0), th.text_dim.0);
        }
    }
    line(ui, time, &clock(t.duration_ms), FontId::proportional(13.0), th.text_dim.0.gamma_multiply(alpha));
    let b = Rect::from_center_size(pos2(time.left() - 18.0, rect.center().y), Vec2::splat(28.0));
    let m = ui.interact(b, r.id.with("menu"), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
    ui.painter().text(b.center(), Align2::CENTER_CENTER, icon::DOTS_THREE, FontId::proportional(20.0), mix(th.text_dim.0, th.text.0, hover_t(ui, &m)).gamma_multiply(h));
    label_for(&m, "Plus d'options");
    egui::Popup::menu(&m).show(|ui| menu(ui, cx, t, o.editable));
    r.context_menu(|ui| menu(ui, cx, t, o.editable));
    if !t.playable {
        r.on_hover_text("Ce titre n'est pas disponible.");
    } else if r.double_clicked() || (r.has_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter))) {
        play(cx, tracks, idx, n, o);
    }
}

/// Titre tenu à la souris, à déposer sur une playlist.
pub struct Dragged(pub Track);

pub fn draggable(r: &Response, t: &Track) {
    // Un fichier local n'existe pas chez Spotify : il ne peut pas être ajouté.
    if r.drag_started() && !t.uri.starts_with("spotify:local") {
        egui::DragAndDrop::set_payload(&r.ctx, Dragged(t.clone()));
    }
}
fn hint_id() -> egui::Id {
    egui::Id::unique("depot-ici")
}
fn arrival_id() -> egui::Id {
    egui::Id::unique("depot-arrivee")
}
/// Zone de dépôt : prévient de l'effet au survol et rend le titre quand il est lâché.
pub fn drop_on(r: &Response, hint: &str) -> (bool, Option<Track>) {
    let over = r.dnd_hover_payload::<Dragged>().is_some();
    if over {
        r.ctx.data_mut(|d| d.insert_temp(hint_id(), hint.to_owned()));
    }
    let got = r.dnd_release_payload::<Dragged>().map(|d| d.0.clone());
    if got.is_some() {
        r.ctx.data_mut(|d| d.insert_temp(arrival_id(), Some(r.rect.left_center())));
    }
    (over, got)
}

#[derive(Clone)]
struct Held {
    track: Track,
    at: egui::Pos2,
    to: egui::Pos2,
}
/// Étiquette qui suit la souris pendant le déplacement.
pub fn ghost(ctx: &egui::Context, images: &mut Images, th: &Theme) {
    let hint = ctx.data_mut(|d| d.remove_temp::<String>(hint_id()));
    let (held_id, fly_id) = (egui::Id::unique("titre-tenu"), egui::Id::unique("titre-lache"));
    if let (Some(d), Some(at)) = (egui::DragAndDrop::payload::<Dragged>(ctx), ctx.pointer_interact_pos()) {
        let to = ctx.input(|i| i.pointer.press_origin()).unwrap_or(at);
        ctx.data_mut(|m| m.insert_temp(held_id, Some(Held { track: d.0.clone(), at, to })));
        let sub = hint.as_deref().unwrap_or("Dépose-le sur une playlist");
        plate(ctx, images, th, at + vec2(14.0, 12.0), d.0.cover.small.as_deref(), &d.0.name, sub, hint.is_some(), 1.0);
        return;
    }
    // Lâché : le titre file vers la playlist, ou revient d'où il vient.
    if let Some(mut h) = ctx.data_mut(|d| d.remove_temp::<Option<Held>>(held_id)).flatten() {
        if let Some(to) = ctx.data_mut(|d| d.remove_temp::<Option<egui::Pos2>>(arrival_id())).flatten() {
            h.to = to;
        }
        ctx.data_mut(|d| d.insert_temp(fly_id, h));
        fx::start(ctx, fx::key("vol"), 0);
    }
    if let (Some((k, _)), Some(h)) = (fx::progress(ctx, fx::key("vol"), 0.3), ctx.data(|d| d.get_temp::<Held>(fly_id))) {
        plate(ctx, images, th, (h.at + vec2(14.0, 12.0)).lerp(h.to, fx::out(k)), h.track.cover.small.as_deref(), &h.track.name, &h.track.artist_line(), false, 1.0 - k);
    }
}
/// Plaque flottante : pochette, nom et une ligne d'aide.
#[allow(clippy::too_many_arguments)]
pub fn plate(ctx: &egui::Context, images: &mut Images, th: &Theme, at: egui::Pos2, url: Option<&str>, name: &str, sub: &str, hot: bool, alpha: f32) {
    let mut p = ctx.layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::unique("plaque")));
    p.set_opacity(alpha);
    let area = ctx.content_rect();
    let size = vec2(250.0, 52.0);
    let min = pos2(at.x.min(area.right() - size.x - 6.0), at.y.min(area.bottom() - size.y - 6.0));
    let r = Rect::from_min_size(min, size);
    p.add(egui::Shadow { offset: [0, 6], blur: 18, spread: 0, color: Color32::from_black_alpha(110) }.as_shape(r, th.rad()));
    p.rect(r, th.rad(), th.card.0, Stroke::new(if hot { 1.5 } else { 1.0 }, if hot { th.primary.0 } else { th.line.0 }), StrokeKind::Inside);
    let img = Rect::from_min_size(r.min + Vec2::splat(8.0), Vec2::splat(36.0));
    match url.and_then(|u| images.get(u)) {
        Some(id) => { p.image(id, img, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE); }
        None => { p.rect_filled(img, 4, th.selected.0); }
    }
    let row = |y: f32, text: &str, font: FontId, c: Color32| {
        let mut job = egui::text::LayoutJob::simple_singleline(text.into(), font, c);
        job.wrap = egui::text::TextWrapping::truncate_at_width(size.x - 64.0);
        p.galley(pos2(img.right() + 10.0, r.top() + y), p.layout_job(job), c);
    };
    row(7.0, name, FontId::new(13.5, semi()), th.text.0);
    row(26.0, sub, FontId::proportional(12.5), if hot { mix(th.primary.0, th.text.0, 0.35) } else { th.text_dim.0 });
}

/// Trois barres qui dansent à côté du titre en cours.
pub fn equalizer(ui: &Ui, c: egui::Pos2, th: &Theme, playing: bool) {
    let time = ui.input(|i| i.time) as f32;
    let live = ui.ctx().animate_bool(ui.scope_id().with("egaliseur"), playing) * th.animation.min(1.0);
    for i in 0..3 {
        let k = i as f32;
        let hgt = 4.0 + 10.0 * live * ((time * (4.0 + k) + k * 1.9).sin() * 0.5 + 0.5);
        ui.painter().rect_filled(Rect::from_min_max(pos2(c.x - 7.0 + k * 5.0, c.y + 7.0 - hgt), pos2(c.x - 4.0 + k * 5.0, c.y + 7.0)), 1, th.primary.0);
    }
    if live > 0.0 && ui.input(|i| i.focused) {
        ui.ctx().request_repaint_after_secs(0.05);
    }
}

pub fn menu(ui: &mut Ui, cx: &mut Cx, t: &Track, editable: Option<&str>) {
    ui.set_width(236.0);
    ui.spacing_mut().item_spacing.y = 2.0;
    let item = |ui: &mut Ui, ic: &str, text: &str| ui.add(egui::Button::new(format!("{ic}  {text}")).frame_when_inactive(false).min_size(vec2(ui.available_width(), 30.0))).clicked();
    if t.playable && item(ui, icon::QUEUE, "Ajouter à la file") {
        cx.act(Action::Queue(t.clone()));
    }
    if item(ui, icon::HEART, "Ajouter aux titres likés") {
        cx.act(Action::Like(t.clone(), true));
    }
    ui.menu_button(format!("{}  Ajouter à une playlist", icon::PLUS), |ui| {
        ui.set_min_width(220.0);
        if ui.button(format!("{}  Nouvelle playlist", icon::PLUS_CIRCLE)).clicked() {
            cx.act(Action::NewPlaylist(vec![t.uri.clone()]));
        }
        ui.separator();
        egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
            let mine: Vec<_> = cx.playlists.iter().filter(|p| p.owner.id == cx.me.id || p.collaborative).map(|p| (p.id.clone(), p.name.clone())).collect();
            for (id, name) in mine {
                if ui.add(egui::Button::new(&name).truncate()).clicked() {
                    cx.act(Action::AddTo { playlist: id, name, uris: vec![t.uri.clone()] });
                }
            }
        });
    });
    if let Some(p) = editable {
        if item(ui, icon::TRASH, "Retirer de cette playlist") {
            cx.act(Action::RemoveFrom { playlist: p.into(), track: t.clone() });
        }
    }
    ui.separator();
    if let Some(a) = t.artists.first().filter(|a| !a.id.is_empty()) {
        if item(ui, icon::USER, "Voir l'artiste") {
            cx.act(Action::Go(View::Artist(a.id.clone())));
        }
    }
    if !t.album.id.is_empty() && item(ui, icon::VINYL_RECORD, "Voir l'album") {
        cx.act(Action::Go(View::Album(t.album.id.clone())));
    }
    if let Some(u) = t.web_url() {
        ui.separator();
        if item(ui, icon::ARROW_SQUARE_OUT, "Ouvrir dans Spotify") {
            cx.act(Action::Open(u.clone()));
        }
        if item(ui, icon::LINK, "Copier le lien") {
            cx.act(Action::Copy(u));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tri_et_filtre() {
        let t = |n: &str, a: &str, d| Track { name: n.into(), artists: vec![Named { name: a.into(), id: String::new() }], duration_ms: d, ..Default::default() };
        let l = [t("Été", "Z", 3), t("bleu", "A", 1), t("Cap", "M", 2)];
        let st = |f: &str, sort, reverse| ListState { filter: f.into(), sort, reverse };
        assert_eq!(arrange(&l, &st("", Sort::Order, false)), [0, 1, 2]);
        assert_eq!(arrange(&l, &st("ete", Sort::Order, false)), [0]);
        assert_eq!(arrange(&l, &st("", Sort::Length, true)), [0, 2, 1]);
        assert_eq!(arrange(&l, &st("", Sort::Artist, false)), [1, 2, 0]);
    }
}
