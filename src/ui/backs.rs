//! Onglet « Fonds » des Thèmes : choisir un fond animé, le régler, ajouter le sien ou le composer.
use super::fonds::{Mix, Motif};
use super::*;
use crate::app::App;
use crate::feats::{MAX_PRESTIGE, RANKS};
use crate::theme::Decor;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Ce qu'il faut pour avoir un fond.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Gate {
    Free,
    Rank(usize),
    Level(u32),
    Prestige(u32),
}
#[rustfmt::skip]
pub const ALL: [(Decor, &str, &str, Gate); 17] = [
    (Decor::Swell, "Houle", "De longues vagues aux couleurs de ton thème", Gate::Free),
    (Decor::Glow, "Lueurs", "Des lumières floues qui respirent, à tes couleurs", Gate::Free),
    (Decor::Fireflies, "Lucioles", "Une clairière la nuit. Elles viennent vers ta souris", Gate::Level(5)),
    (Decor::Cranes, "Grues de papier", "Un vol d'origamis au-dessus des nuages", Gate::Level(15)),
    (Decor::Stars, "Constellations", "Ta souris relie les étoiles entre elles", Gate::Level(30)),
    (Decor::Forge, "Forge", "Des braises montent, et le marteau frappe", Gate::Rank(0)),
    (Decor::Mercury, "Mercure", "Du métal liquide qui suit ta souris", Gate::Rank(1)),
    (Decor::Kintsugi, "Kintsugi", "Une céramique brisée, recollée à l'or", Gate::Rank(2)),
    (Decor::Aurora, "Aurore polaire", "Une nuit du nord, et son reflet dans un lac", Gate::Rank(3)),
    (Decor::Prism, "Prisme", "Un diamant dont ta souris est la lumière", Gate::Rank(4)),
    (Decor::Deep, "Grand fond", "Des méduses, du plancton, et parfois une baleine", Gate::Rank(5)),
    (Decor::Retro, "Horizon néon", "Une route sans fin vers un soleil rayé", Gate::Prestige(1)),
    (Decor::Blossom, "Cerisiers", "Le vent passe devant la lune, les pétales s'envolent", Gate::Prestige(2)),
    (Decor::Storm, "Orage en mer", "L'éclair se ramifie et allume tout le ciel", Gate::Prestige(3)),
    (Decor::Galaxy, "Galaxie", "Des milliers d'étoiles qui tournent sous tes yeux", Gate::Prestige(4)),
    (Decor::Hole, "Trou noir", "Il plie la lumière et avale les étoiles", Gate::Prestige(5)),
    (Decor::Dragon, "Dragon de lumière", "Il ondule entre les nuages et les lanternes", Gate::Prestige(6)),
];
/// Le fond donné par ce prestige.
pub fn of_prestige(p: u32) -> Option<(Decor, &'static str)> {
    ALL.iter().find(|a| a.3 == Gate::Prestige(p)).map(|a| (a.0, a.1))
}
/// Ce que donne ce niveau ou ce prestige : « fond « Lucioles » », « vinyle « Marbré » », ou les deux.
pub fn gift(g: Gate) -> Option<String> {
    let back = ALL.iter().find(|a| a.3 == g).map(|a| format!("fond « {} »", a.1));
    let vinyl = super::vinyls::given(g).map(|n| format!("vinyle « {n} »"));
    match (back, vinyl) {
        (Some(a), Some(b)) => Some(format!("{a} et {b}")),
        (a, b) => a.or(b),
    }
}
/// Le prochain cadeau des niveaux.
pub fn next_level(level: u32) -> Option<(u32, String)> {
    (level + 1..=crate::feats::LEVELS).find_map(|n| gift(Gate::Level(n)).map(|g| (n, g)))
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
pub enum Pick {
    /// Celui du thème, s'il en a un.
    #[default]
    Theme,
    None,
    Built(Decor),
    Mixed,
    File(String),
}
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Setting {
    pub pick: Pick,
    /// Voile de la couleur du thème par-dessus, en %.
    pub veil: u8,
    pub speed: u8,
    /// Aussi derrière la musique en plein écran.
    pub full: bool,
    pub mix: Mix,
}
impl Default for Setting {
    fn default() -> Self {
        Self { pick: Pick::Theme, veil: 0, speed: 100, full: true, mix: Mix::default() }
    }
}

/// Affiches des fonds de l'utilisateur : la première image de chacun.
#[derive(Default)]
pub struct Posters {
    list: Vec<String>,
    made: HashMap<String, (Option<crate::live::Live>, Option<egui::TextureHandle>)>,
    looked: Option<std::time::Instant>,
}
impl App {
    /// L'utilisateur a-t-il gagné ce fond ?
    pub fn has_back(&self, d: Decor) -> bool {
        ALL.iter().find(|a| a.0 == d).is_none_or(|a| self.feats.passes(a.3))
    }
    /// Le thème tel qu'il s'affiche, avec le fond choisi. Un fond a besoin de panneaux un peu translucides.
    pub fn dress(&self, mut t: Theme) -> Theme {
        let own = t.decor;
        t.decor = match &self.cfg.back.pick {
            Pick::Theme => own,
            Pick::None => Decor::None,
            Pick::Built(d) if self.has_back(*d) => *d,
            Pick::Built(_) => own,
            Pick::Mixed => Decor::Mixed,
            Pick::File(_) => Decor::File,
        };
        if t.decor != Decor::None && t.decor != own {
            t.glass = t.glass.max(if t.dark { 0.66 } else { 0.5 });
        }
        t
    }
    pub fn pick_back(&mut self, p: Pick, ctx: &egui::Context) {
        if matches!(p, Pick::File(_)) && self.cfg.back.veil == 0 {
            // Une vidéo est souvent claire et chargée : un voile garde les textes lisibles.
            self.cfg.back.veil = 45;
        }
        self.cfg.back.pick = p;
        let t = self.editor.draft.clone();
        self.set_theme(t, ctx);
        self.cfg.save();
    }
}

pub fn gate_text(app: &App, g: Gate) -> (String, Color32) {
    match g {
        Gate::Free => ("Libre".into(), app.th.primary.0),
        Gate::Rank(r) => (format!("Rang {}", RANKS[r]), super::feats::rank_color(r)),
        Gate::Level(n) => (format!("Niveau {n}"), app.th.info.0),
        Gate::Prestige(p) => (format!("Prestige {p}"), super::feats::prestige_color(p)),
    }
}

/// Ce qui manque pour l'avoir.
pub fn locked(app: &App, name: &str, g: Gate) -> String {
    match g {
        Gate::Rank(n) => format!("« {name} » se débloque au rang {}.", RANKS[n]),
        Gate::Level(n) => format!("« {name} » se débloque au niveau {n}. Tu es au niveau {}.", app.feats.level().level),
        Gate::Prestige(p) => format!("« {name} » se gagne au prestige {p}. Tu es au prestige {} sur {MAX_PRESTIGE}.", app.feats.prestige()),
        Gate::Free => String::new(),
    }
}
/// Cartes en colonnes : `draw` reçoit le numéro et la place de chacune.
fn cards(ui: &mut Ui, n: usize, high: f32, mut draw: impl FnMut(&mut Ui, usize, Rect)) {
    let gap = 14.0;
    let cols = ((ui.available_width() + gap) / 236.0).floor().clamp(1.0, 5.0) as usize;
    let w = (ui.available_width() - 4.0 - gap * (cols - 1) as f32) / cols as f32;
    let (all, _) = ui.allocate_exact_size(vec2(ui.available_width(), n.div_ceil(cols) as f32 * (high + gap) - gap), Sense::hover());
    for i in 0..n {
        let r = Rect::from_min_size(all.min + vec2((i % cols) as f32 * (w + gap), (i / cols) as f32 * (high + gap)), vec2(w, high));
        if ui.is_rect_visible(r) {
            draw(ui, i, r);
        }
    }
}
/// Le cadre d'une carte et ses deux lignes de texte. Rend sa réponse et la place de l'image.
fn frame(ui: &mut Ui, th: &Theme, r: Rect, id: impl std::hash::Hash + std::fmt::Debug, name: &str, note: (&str, Color32), on: bool) -> (Response, Rect) {
    let view = Rect::from_min_size(r.min, vec2(r.width(), r.height() - 34.0));
    let resp = ui.interact(r, ui.scope_id().with(id), Sense::click());
    let h = hover_t(ui, &resp);
    let edge = if on { th.primary.0 } else { mix(th.line.0, th.primary.0, 0.7 * h) };
    ui.painter().rect_stroke(view, CornerRadius::same(12), Stroke::new(if on { 2.5 } else { 1.2 }, edge), StrokeKind::Outside);
    let g = ui.painter().layout_no_wrap(note.0.into(), FontId::new(12.0, semi()), th.text.0);
    let y = view.bottom() + 19.0;
    let left = r.right() - 2.0 - g.size().x;
    let ink = if th.dark { note.1 } else { mix(note.1, th.text.0, 0.5) };
    ui.painter().galley_with_override_text_color(pos2(left, y - g.size().y / 2.0), g, ink);
    line(ui, Rect::from_min_max(pos2(r.left() + 3.0, view.bottom() + 8.0), pos2(left - 8.0, view.bottom() + 30.0)), name, FontId::new(14.0, semi()), th.text.0);
    focus_ring(ui, &resp, r, th.rad(), th);
    label_for(&resp, name);
    (resp.on_hover_cursor(CursorIcon::PointingHand), view)
}

pub fn show(app: &mut App, ui: &mut Ui, th: &Theme) {
    dim(ui, th, "Un fond qui bouge derrière tes playlists, avec le thème que tu veux. La souris agit sur la plupart.");
    let mut save = false;
    ui.add_space(6.0);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().slider_width = 150.0;
        let b = &mut app.cfg.back;
        ui.label("Voile");
        save |= ui.add(egui::Slider::new(&mut b.veil, 0..=85).step_by(5.0).suffix(" %")).on_hover_text("Assombrit le fond, ou l'éclaircit dans un thème clair, pour mieux lire").changed();
        ui.add_space(14.0);
        ui.label("Vitesse");
        save |= ui.add(egui::Slider::new(&mut b.speed, 20..=250).step_by(10.0).suffix(" %")).changed();
    });
    save |= toggle(ui, th, &mut app.cfg.back.full, "Le montrer aussi en plein écran, derrière la musique");
    let page = if th.glass > 0.0 { mix(th.bg.0, th.panel.0, 0.6) } else { th.panel.0 };
    let mut pick = None;

    section(ui, "Les tiens");
    let files = refresh(app, ui.ctx());
    let mut gone = None;
    let picked = app.cfg.back.pick.clone();
    cards(ui, files.len() + 2, 158.0, |ui, i, r| {
        if i == 0 {
            let (resp, view) = frame(ui, th, r, "ajouter", "Ajouter", ("Vidéo, GIF, image", th.text_dim.0), false);
            let h = hover_t(ui, &resp);
            ui.painter().rect_filled(view, CornerRadius::same(12), mix(th.card.0, th.hover.0, h));
            ui.painter().text(view.center(), Align2::CENTER_CENTER, icon::PLUS, FontId::proportional(30.0 + 5.0 * h), mix(th.text_dim.0, th.primary.0, h));
            if resp.clicked() {
                app.acts.push(Action::BackAdd);
            }
        } else if i == 1 {
            let (resp, view) = frame(ui, th, r, "composer", "Composé par toi", ("À régler", th.text_dim.0), picked == Pick::Mixed);
            super::decor::sample(ui, th, Decor::Mixed, view, 12.0, page, &app.cfg.back.mix);
            if resp.clicked() {
                pick = Some(Pick::Mixed);
            }
        } else {
            let name = &files[i - 2];
            let on = picked == Pick::File(name.clone());
            let shown = name.rsplit_once('.').map_or(name.as_str(), |n| n.0);
            let (resp, view) = frame(ui, th, r, ("fichier", name), shown, (if on { "Actif" } else { "" }, th.primary.0), on);
            match app.posters.made.get(name).and_then(|m| m.1.as_ref()) {
                Some(t) => { egui::Image::new((t.id(), view.size())).uv(crate::live::cover_uv(t.resolution_vec2(), view.size())).corner_radius(12).paint_at(ui, view); }
                None => { ui.painter().rect_filled(view, CornerRadius::same(12), th.card.0); }
            }
            if ui.rect_contains_pointer(r) {
                let b = Rect::from_center_size(view.right_top() + vec2(-20.0, 20.0), Vec2::splat(28.0));
                let del = ui.interact(b, resp.id.with("retirer"), Sense::click()).on_hover_cursor(CursorIcon::PointingHand).on_hover_text("Retirer de Waves. Ton fichier d'origine reste où il est.");
                ui.painter().circle_filled(b.center(), 14.0, Color32::from_black_alpha(170));
                ui.painter().text(b.center(), Align2::CENTER_CENTER, icon::TRASH, FontId::proportional(15.0), mix(Color32::WHITE, th.error.0, hover_t(ui, &del)));
                label_for(&del, "Retirer ce fond");
                if del.clicked() {
                    gone = Some(name.clone());
                    return;
                }
            }
            if resp.clicked() {
                pick = Some(Pick::File(name.clone()));
            }
        }
    });
    if picked == Pick::Mixed {
        ui.add_space(8.0);
        save |= compose(ui, th, &mut app.cfg.back.mix);
    }

    for (title, about, which) in [
        ("Libres", "", 0u8),
        ("Donnés par les niveaux", "Écoute de la musique : chaque minute et chaque titre donnent de l'expérience.", 1),
        ("Donnés par les rangs", "Les décors des thèmes à débloquer, à marier avec n'importe quel thème.", 2),
        ("Donnés par le prestige", "Au niveau 50, passe prestige : tu repars du niveau 1, et tu gagnes un de ces fonds pour toujours.", 3),
    ] {
        section(ui, title);
        if !about.is_empty() {
            dim(ui, th, about);
            ui.add_space(4.0);
        }
        let list: Vec<_> = ALL.iter().filter(|a| match a.3 { Gate::Free => 0, Gate::Level(_) => 1, Gate::Rank(_) => 2, Gate::Prestige(_) => 3 } == which).collect();
        // « Aucun » et « celui du thème » se choisissent avec les fonds libres.
        let extra = if which == 0 { 2 } else { 0 };
        cards(ui, list.len() + extra, 158.0, |ui, i, r| {
            if i < extra {
                let (p, name, d) = if i == 0 { (Pick::Theme, "Celui du thème", app.editor.draft.decor) } else { (Pick::None, "Aucun", Decor::None) };
                let on = picked == p;
                let (resp, view) = frame(ui, th, r, ("sans", i), name, (if on { "Actif" } else { "" }, th.primary.0), on);
                if d == Decor::None {
                    ui.painter().rect_filled(view, CornerRadius::same(12), th.card.0);
                    ui.painter().text(view.center(), Align2::CENTER_CENTER, if i == 0 { icon::PALETTE } else { icon::PROHIBIT }, FontId::proportional(28.0), th.text_dim.0);
                } else {
                    super::decor::sample(ui, th, d, view, 12.0, page, &app.cfg.back.mix);
                }
                if resp.clicked() {
                    pick = Some(p);
                }
                return;
            }
            let (d, name, about, gate) = *list[i - extra];
            let (open, on) = (app.feats.passes(gate), picked == Pick::Built(d));
            let (note, color) = gate_text(app, gate);
            let (resp, view) = frame(ui, th, r, ("fond", name), name, if on { ("Actif", th.primary.0) } else { (&note, color) }, on);
            super::decor::sample(ui, th, d, view, 12.0, page, &app.cfg.back.mix);
            if !open {
                let h = hover_t(ui, &resp);
                ui.painter().rect_filled(view, CornerRadius::same(12), Color32::from_black_alpha((165.0 - 80.0 * h) as u8));
                super::feats::medal(ui, view.center(), 21.0, color, icon::LOCK_SIMPLE, 1.0);
            }
            if resp.on_hover_text(about).clicked() {
                if open {
                    pick = Some(Pick::Built(d));
                } else {
                    app.acts.push(Action::Toast(locked(app, name, gate)));
                }
            }
        });
    }
    if let Some(n) = gone {
        if picked == Pick::File(n.clone()) {
            app.live = None;
            app.pick_back(Pick::Theme, ui.ctx());
        }
        app.posters.made.remove(&n);
        app.posters.looked = None;
        crate::live::remove(&n);
    } else if let Some(p) = pick {
        app.pick_back(p, ui.ctx());
    } else if save {
        app.acts.push(Action::SaveConfig);
    }
}
/// La liste des fichiers, et leurs affiches à mesure qu'elles arrivent.
fn refresh(app: &mut App, ctx: &egui::Context) -> Vec<String> {
    let p = &mut app.posters;
    if p.looked.is_none_or(|t| t.elapsed().as_secs() >= 3) {
        (p.list, p.looked) = (crate::live::list(), Some(std::time::Instant::now()));
        let list = p.list.clone();
        p.made.retain(|n, _| list.contains(n));
    }
    let mut opening = p.made.values().filter(|m| m.0.is_some()).count();
    for n in p.list.clone() {
        let e = p.made.entry(n.clone()).or_insert((None, None));
        if e.1.is_none() && e.0.is_none() && opening < 2 {
            e.0 = Some(crate::live::Live::open(&n));
            opening += 1;
        }
        if let Some(l) = &mut e.0 {
            l.frame(ctx);
            ctx.request_repaint_after_secs(0.05);
            if let Some(t) = l.poster() {
                // Une image suffit : le décodeur se ferme aussitôt.
                (e.0, e.1) = (None, Some(t));
            }
        }
    }
    p.list.clone()
}

fn compose(ui: &mut Ui, th: &Theme, m: &mut Mix) -> bool {
    let before = m.clone();
    egui::Frame::new().fill(th.card.0).stroke(Stroke::new(1.0, th.line.0)).corner_radius(th.rad()).inner_margin(16).show(ui, |ui| {
        ui.set_width(ui.available_width());
        segmented(ui, th, &mut m.motif, &[(Motif::Bubbles, "Bulles"), (Motif::Stars, "Étoiles"), (Motif::Ribbons, "Rubans"), (Motif::Hearts, "Cœurs"), (Motif::Squares, "Carrés"), (Motif::Notes, "Notes")]);
        ui.add_space(8.0);
        ui.spacing_mut().slider_width = 170.0;
        egui::Grid::new("composer").num_columns(4).spacing(vec2(18.0, 10.0)).show(ui, |ui| {
            ui.label("Nombre");
            ui.add(egui::Slider::new(&mut m.count, 8..=300));
            ui.label("Taille");
            ui.add(egui::Slider::new(&mut m.size, 6.0..=110.0).fixed_decimals(0));
            ui.end_row();
            ui.label("Direction");
            ui.add(egui::Slider::new(&mut m.angle, 0.0..=360.0).step_by(5.0).custom_formatter(|v, _| ["Droite", "Haut droite", "Haut", "Haut gauche", "Gauche", "Bas gauche", "Bas", "Bas droite"][((v / 45.0).round() as usize) % 8].into()));
            ui.label("Lueur");
            ui.add(egui::Slider::new(&mut m.glow, 0.0..=1.0).custom_formatter(|v, _| format!("{:.0} %", v * 100.0)));
            ui.end_row();
        });
        toggle(ui, th, &mut m.turn, "Les faire tourner");
        ui.horizontal_wrapped(|ui| {
            for (name, c) in [("Fond, en haut", &mut m.top), ("Fond, en bas", &mut m.low), ("Couleur 1", &mut m.one), ("Couleur 2", &mut m.two)] {
                ui.label(name);
                egui::color_picker::color_edit_button_srgba(ui, &mut c.0, egui::color_picker::Alpha::Opaque);
                ui.add_space(10.0);
            }
        });
        ui.horizontal(|ui| {
            if button(ui, th, icon::PALETTE, "Couleurs du thème", Kind::Quiet).clicked() {
                (m.top.0, m.low.0, m.one.0, m.two.0) = (th.bg.0, mix(th.bg.0, th.primary.0, 0.35), th.primary.0, th.alternate.0);
            }
            if button(ui, th, icon::SHUFFLE, "Au hasard", Kind::Quiet).clicked() {
                let (h, d): (f32, f32) = (rand::random(), rand::random());
                let c = |h: f32, s: f32, v: f32| -> Color32 { egui::ecolor::Hsva::new(h.rem_euclid(1.0), s, v, 1.0).into() };
                (m.top.0, m.low.0, m.one.0, m.two.0) = (c(h, 0.7, 0.012), c(h + 0.1, 0.65, 0.07), c(h + 0.35 + 0.2 * d, 0.55, 0.85), c(h + 0.6 + 0.2 * d, 0.55, 0.9));
                m.motif = [Motif::Bubbles, Motif::Stars, Motif::Ribbons, Motif::Hearts, Motif::Squares, Motif::Notes][(rand::random::<f32>() * 5.99) as usize];
                (m.count, m.size, m.angle, m.glow) = (20 + (rand::random::<f32>() * 120.0) as u16, 12.0 + rand::random::<f32>() * 50.0, (rand::random::<f32>() * 72.0).floor() * 5.0, rand::random());
            }
        });
    });
    *m != before
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn chaque_fond_se_gagne_une_fois() {
        for (i, a) in ALL.iter().enumerate() {
            assert!(ALL[i + 1..].iter().all(|b| b.0 != a.0 && b.1 != a.1), "{}", a.1);
        }
        assert!((1..=MAX_PRESTIGE).all(|p| of_prestige(p).is_some()) && of_prestige(MAX_PRESTIGE + 1).is_none(), "un fond par prestige");
        assert!((0..RANKS.len()).all(|r| ALL.iter().any(|a| a.3 == Gate::Rank(r) && crate::theme::rewards()[r].0.decor == a.0)));
        assert_eq!((next_level(1).unwrap().0, next_level(5).unwrap(), next_level(30).unwrap().0, next_level(40)), (5, (10, "vinyle « Transparent »".into()), 40, None));
        assert_eq!(gift(Gate::Prestige(1)).unwrap(), "fond « Horizon néon » et vinyle « Deux couleurs »");
        let s: Setting = serde_json::from_str(r#"{"pick":{"Built":"Storm"},"veil":20}"#).unwrap();
        assert_eq!((s.pick, s.veil, s.speed), (Pick::Built(Decor::Storm), 20, 100));
    }
}
