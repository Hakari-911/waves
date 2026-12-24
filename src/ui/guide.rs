//! Assistant qui installe Soloist ou le remplace avant son expiration, et compte à rebours.
use super::*;
use crate::app::{App, SoloState};
use crate::soloist::{self, Build, LIFE};
use std::path::PathBuf;
use std::time::SystemTime;

/// À partir de là, Waves rappelle de prendre la nouvelle version.
pub const SOON: i64 = 14 * 86400;
const URGENT: i64 = 3 * 86400;

pub struct Guide {
    /// Remplace une version déjà en place : la clé et l'association sont gardées.
    pub update: bool,
    pub since: SystemTime,
    pub waiting: bool,
    pub busy: bool,
    pub error: Option<String>,
    /// Fichiers déjà essayés, avec leur taille et leur date : un même fichier n'est pas repris en boucle.
    pub tried: Vec<(PathBuf, u64, SystemTime)>,
    pub installed: bool,
    /// Pages ouvertes une seule fois : les rouvrir gênerait l'utilisateur.
    pub key_page: bool,
    pub spotify: bool,
    pub pairing: Option<std::time::Instant>,
    /// La fenêtre a été rappelée à la fin.
    pub called: bool,
    /// Compteur du presse-papiers à la dernière lecture.
    pub clip: Option<u32>,
    /// Clé copiée, proposée sans jamais être affichée.
    pub found: Option<String>,
}
impl Guide {
    pub fn new(update: bool) -> Self {
        Self { update, since: SystemTime::now(), waiting: false, busy: false, error: None, tried: vec![], installed: false, key_page: false, spotify: false, pairing: None, called: false, clip: None, found: None }
    }
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Step {
    Download,
    Key,
    Pair,
    Wait,
    Done,
}
pub fn step(update_left: bool, expired: bool, st: &SoloState) -> Step {
    if update_left || expired {
        return Step::Download;
    }
    match st {
        SoloState::Missing => Step::Download,
        // Le plus souvent, une clé refusée.
        SoloState::NeedsKey | SoloState::Failed(_) => Step::Key,
        SoloState::Pairing => Step::Pair,
        SoloState::Starting => Step::Wait,
        SoloState::Ready => Step::Done,
    }
}

/// Temps restant en clair. `full` ajoute les minutes et les secondes.
pub fn remaining(left: i64, full: bool) -> String {
    if left <= 0 {
        return "expiré".into();
    }
    let (d, h, m, s) = (left / 86400, left / 3600 % 24, left / 60 % 60, left % 60);
    match (full, d) {
        (true, 0) => format!("{h} h {m:02} min {s:02} s"),
        (true, _) => format!("{d} j {h:02} h {m:02} min {s:02} s"),
        (false, 0) if h == 0 => "moins d'une heure".into(),
        (false, 0) => format!("{h} h"),
        (false, 1) => "1 jour".into(),
        (false, _) => format!("{d} jours"),
    }
}
fn tone(th: &Theme, left: i64) -> Color32 {
    if left <= URGENT { th.error.0 } else if left <= SOON { th.warning.0 } else { th.success.0 }
}
/// « Soloist expire dans 6 jours. »
pub fn sentence(left: i64) -> String {
    if left <= 0 { "Soloist a expiré : il ne joue plus.".into() } else { format!("Soloist expire dans {}.", remaining(left, false)) }
}

/// Le compte à rebours, avec la part des 90 jours qui reste.
pub fn countdown(ui: &mut Ui, th: &Theme, b: &Build) {
    let left = b.left(soloist::now());
    let c = tone(th, left);
    egui::Frame::new().fill(th.card.0).stroke(Stroke::new(1.0, mix(th.line.0, c, 0.4))).corner_radius(th.rad()).inner_margin(14).show(ui, |ui| {
        let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 62.0), Sense::hover());
        let p = ui.painter();
        p.text(pos2(rect.left() + 14.0, rect.top() + 22.0), Align2::CENTER_CENTER, icon::TIMER, FontId::proportional(26.0), c);
        let x = rect.left() + 42.0;
        p.text(pos2(x, rect.top()), Align2::LEFT_TOP, if left > 0 { "Soloist expire dans" } else { "Soloist a" }, FontId::proportional(13.0), th.text_dim.0);
        p.text(pos2(x, rect.top() + 17.0), Align2::LEFT_TOP, remaining(left, true), FontId::new(21.0, semi()), th.text.0);
        let date = soloist::local_day(b.made + LIFE).map(|d| format!("{} {d}", if left > 0 { "le" } else { "depuis le" })).unwrap_or_default();
        p.text(rect.right_top(), Align2::RIGHT_TOP, &date, FontId::proportional(13.0), th.text.0);
        p.text(rect.right_top() + vec2(0.0, 20.0), Align2::RIGHT_TOP, format!("version {}", b.version), FontId::proportional(12.0), th.text_dim.0);
        let bar = Rect::from_min_max(pos2(rect.left(), rect.bottom() - 7.0), rect.max);
        p.rect_filled(bar, 3, th.selected.0);
        let part = (left as f32 / LIFE as f32).clamp(0.0, 1.0);
        if part > 0.0 {
            p.rect_filled(Rect::from_min_size(bar.min, vec2((bar.width() * part).max(7.0), bar.height())), 3, c);
        }
        let text = format!("{} {date}", sentence(left));
        resp.widget_info(move || egui::WidgetInfo::labeled(egui::Role::Label, true, &text));
    });
    if left > 0 {
        ui.ctx().request_repaint_after_secs(1.0);
    }
}

pub fn show(app: &mut App, ctx: &egui::Context) {
    let th = app.th.clone();
    let Some(g) = &app.guide else { return };
    let (update, busy, waiting, error, found) = (g.update, g.busy, g.waiting, g.error.clone(), g.found.as_ref().map(|k| k.len()));
    let expired = app.solo_expired();
    let now = step(update && !g.installed, expired, &app.solo_state);
    let w = (ctx.content_rect().width() - 80.0).min(600.0);
    egui::Modal::new(egui::Id::unique("assistant-soloist")).frame(egui::Frame::new().fill(th.panel.0).stroke(Stroke::new(1.0, th.line.0)).corner_radius(th.rad()).inner_margin(24)).show(ctx, |ui| {
        ui.set_width(w);
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new(if update { "Mettre Soloist à jour" } else { "Installer Soloist" }).font(FontId::new(21.0, semi())));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if icon_btn(ui, &th, icon::X, 32.0, false, "Fermer").clicked() {
                    app.acts.push(Action::Guide(None));
                }
            });
        });
        ui.add_space(8.0);
        let names: &[&str] = if update { &["Télécharger", "Prêt"] } else { &["Télécharger", "Clé", "Associer", "Prêt"] };
        let at = match (now, update) { (Step::Download, _) => 0, (Step::Done, true) => 1, (_, true) => 1, (Step::Key, _) => 1, (Step::Pair | Step::Wait, _) => 2, (Step::Done, _) => 3 };
        path(ui, &th, names, at, now == Step::Done);
        ui.add_space(14.0);
        let title = |ui: &mut Ui, t: &str| ui.label(egui::RichText::new(t).font(FontId::new(16.0, semi())));
        let spin = |ui: &mut Ui, t: &str| {
            ui.horizontal(|ui| {
                ui.add(egui::Spinner::new().color(th.primary.0));
                ui.add(egui::Label::new(t).wrap());
            });
        };
        match now {
            Step::Download => {
                title(ui, if update { "Télécharge la nouvelle version" } else { "Télécharge Soloist chez Spotify" });
                dim(ui, &th, "Sur la page, clique sur « soloist_release_windows_x86_64.zip ». Waves repère le fichier et l'installe tout seul.");
                ui.add_space(10.0);
                if busy {
                    spin(ui, "Fichier trouvé, installation en cours…");
                } else {
                    ui.horizontal(|ui| {
                        if button(ui, &th, icon::ARROW_SQUARE_OUT, if waiting { "Rouvrir la page de Spotify" } else { "Ouvrir la page de Spotify" }, if waiting { Kind::Quiet } else { Kind::Main }).clicked() {
                            app.acts.push(Action::GuidePage);
                        }
                        if button(ui, &th, icon::FOLDER_OPEN, "Choisir le fichier", Kind::Quiet).clicked() {
                            app.acts.push(Action::SoloistPick);
                        }
                    });
                    if waiting {
                        ui.add_space(8.0);
                        spin(ui, "J'attends le fichier dans tes téléchargements…");
                    }
                }
                if update {
                    ui.add_space(6.0);
                    dim(ui, &th, "Ta clé et ton association sont gardées. La musique s'arrête pendant le remplacement, puis reprend toute seule.");
                }
            }
            Step::Key => {
                title(ui, "Donne-lui ta clé");
                dim(ui, &th, "Crée une clé sur la page de Spotify et copie-la : Waves la repère. Elle va directement à Soloist, Waves ne la garde pas.");
                ui.add_space(10.0);
                if button(ui, &th, icon::KEY, "Ouvrir la page des clés", Kind::Quiet).clicked() {
                    app.acts.push(Action::Open(soloist::KEY_PAGE.into()));
                }
                if let Some(n) = found {
                    ui.add_space(8.0);
                    super::video::notice(ui, &th, th.success.0, icon::CLIPBOARD_TEXT, &format!("Texte copié ({n} caractères). C'est ta clé ?"), |ui| {
                        if button(ui, &th, icon::CHECK, "Oui, l'utiliser", Kind::Main).clicked() {
                            app.acts.push(Action::GuideKey(true));
                        }
                        if button(ui, &th, "", "Non", Kind::Quiet).clicked() {
                            app.acts.push(Action::GuideKey(false));
                        }
                    });
                }
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    let wide = ui.available_width() - 130.0;
                    let f = field(ui, &th, &mut app.solo_key, "Ou colle la clé ici", icon::KEY, wide, true);
                    let enter = f.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    let ok = !app.solo_key.trim().is_empty();
                    let go = ui.add_enabled_ui(ok, |ui| button(ui, &th, icon::CHECK, "Valider", Kind::Main).clicked()).inner;
                    if ok && (go || enter) {
                        app.acts.push(Action::SoloistKey(std::mem::take(&mut app.solo_key)));
                    }
                });
            }
            Step::Pair => {
                title(ui, "Associe-le à ton compte");
                dim(ui, &th, "C'est à faire une seule fois. Dans l'app Spotify, sur ce PC ou sur ton téléphone (même réseau) :");
                for (n, t) in [("1", "lance un titre"), ("2", "touche l'icône des appareils"), ("3", "choisis « Waves »")] {
                    ui.horizontal(|ui| {
                        let (r, _) = ui.allocate_exact_size(Vec2::splat(24.0), Sense::hover());
                        ui.painter().circle_filled(r.center(), 11.0, th.selected.0);
                        ui.painter().text(r.center(), Align2::CENTER_CENTER, n, FontId::new(12.5, semi()), th.text.0);
                        ui.label(t);
                    });
                }
                ui.add_space(6.0);
                if button(ui, &th, icon::ARROW_SQUARE_OUT, "Ouvrir l'app Spotify", Kind::Main).clicked() {
                    app.acts.push(Action::ShowSpotify);
                }
                ui.add_space(6.0);
                spin(ui, "J'attends l'association…");
            }
            Step::Wait => spin(ui, "Soloist démarre…"),
            Step::Done => {
                title(ui, if update { "Soloist est à jour." } else { "Soloist est prêt." });
                dim(ui, &th, "Waves te préviendra 14 jours avant la fin.");
                ui.add_space(8.0);
                if let Some(b) = &app.solo_build {
                    countdown(ui, &th, b);
                    ui.add_space(8.0);
                }
                if button(ui, &th, icon::CHECK, "Terminer", Kind::Main).clicked() {
                    app.acts.push(Action::Guide(None));
                }
            }
        }
        let failed = match &app.solo_state { SoloState::Failed(e) if now == Step::Key => Some(e.clone()), _ => None };
        if let Some(e) = error.or(failed) {
            ui.add_space(10.0);
            super::video::notice(ui, &th, th.error.0, icon::WARNING_CIRCLE, &e, |_| {});
        }
    });
    // Un clic à côté ne ferme pas : on revient souvent du navigateur en cliquant sur la fenêtre.
    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        app.acts.push(Action::Guide(None));
    }
}

/// Les étapes, reliées par un trait.
fn path(ui: &mut Ui, th: &Theme, names: &[&str], at: usize, done: bool) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 46.0), Sense::hover());
    let gap = rect.width() / names.len() as f32;
    let x = |i: usize| rect.left() + gap * (i as f32 + 0.5);
    let y = rect.top() + 13.0;
    let reach = fx::glide(ui.ctx(), ui.scope_id().with("chemin"), x(at), 10.0);
    ui.painter().hline(x(0)..=x(names.len() - 1), y, Stroke::new(3.0, th.selected.0));
    ui.painter().hline(x(0)..=reach, y, Stroke::new(3.0, th.primary.0));
    for (i, name) in names.iter().enumerate() {
        let (past, here) = (i < at || (done && i == at), i == at);
        let fill_c = if past || here { th.primary.0 } else { th.selected.0 };
        let c = pos2(x(i), y);
        ui.painter().circle_filled(c, 13.0, fill_c);
        let (text, font) = if past { (icon::CHECK.to_owned(), FontId::proportional(14.0)) } else { ((i + 1).to_string(), FontId::new(13.0, semi())) };
        ui.painter().text(c, Align2::CENTER_CENTER, text, font, if past || here { Theme::on(fill_c) } else { th.text_dim.0 });
        ui.painter().text(pos2(x(i), rect.bottom()), Align2::CENTER_BOTTOM, *name, FontId::proportional(13.0), if here { th.text.0 } else { th.text_dim.0 });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn temps_restant_lisible() {
        let d = 86400;
        assert_eq!(remaining(89 * d + 3 * 3600 + 5 * 60 + 9, true), "89 j 03 h 05 min 09 s");
        assert_eq!((remaining(89 * d, false), remaining(d + 5, false), remaining(7200, false), remaining(59, false)), ("89 jours".into(), "1 jour".into(), "2 h".into(), "moins d'une heure".into()));
        assert_eq!((remaining(0, true), remaining(-5, false), remaining(65, true)), ("expiré".into(), "expiré".into(), "0 h 01 min 05 s".into()));
    }
    #[test]
    fn etapes_dans_l_ordre() {
        use SoloState::*;
        let s = |st| step(false, false, &st);
        assert_eq!([s(Missing), s(NeedsKey), s(Starting), s(Pairing), s(Ready), s(Failed(String::new()))], [Step::Download, Step::Key, Step::Wait, Step::Pair, Step::Done, Step::Key]);
        assert_eq!(step(true, false, &Ready), Step::Download, "une mise à jour part du téléchargement");
        assert_eq!(step(false, true, &Failed(String::new())), Step::Download, "une version expirée se remplace, la clé n'y est pour rien");
    }
}
