//! Choix du lecteur de ce PC : Soloist ou l'app Spotify, avec leurs bons et mauvais points.
use super::*;
use crate::app::App;
use crate::config::Player;
use crate::player_app::Usage;

/// Relevés sur un PC Windows 11 le 2026-12-23, en attendant ceux de ce PC.
const SOLOIST_MB: f32 = 70.0;
const APP_MB: f32 = 710.0;

const SOLOIST: [(bool, &str); 7] = [
    (true, "Très léger, et invisible : aucune autre fenêtre."),
    (true, "Réagit tout de suite : Waves lui parle directement."),
    (true, "Waves connaît les titres voisins en direct, dans les deux sens."),
    (true, "S'arrête avec Waves."),
    (false, "À télécharger chez Spotify, avec une clé à créer. Waves te guide."),
    (false, "À associer une fois depuis l'app Spotify."),
    (false, "Expire au bout de 90 jours : Waves te prévient pour la mise à jour."),
];
const APP: [(bool, &str); 8] = [
    (true, "Rien à régler : ni clé, ni association. Waves l'installe si besoin."),
    (true, "Se met à jour toute seule."),
    (true, "Garde les réglages de Spotify : qualité du son, égaliseur."),
    (true, "Waves l'ouvre réduite et la choisit pour toi."),
    (false, "Utilise beaucoup plus de mémoire."),
    (false, "Doit rester ouverte. En quittant, Waves la met en pause sans la fermer."),
    (false, "Les ordres passent par Internet : le son suit avec un petit retard."),
    (false, "Met quelques secondes à s'ouvrir la première fois."),
];

/// « 10 fois moins » ou « 35 % de moins » : ce que Soloist économise.
fn saving(soloist: f32, app: f32) -> String {
    let (low, high, who, other) = if soloist <= app { (soloist, app, "Soloist", "l'app Spotify") } else { (app, soloist, "L'app Spotify", "Soloist") };
    let pct = (1.0 - low / high.max(1.0)) * 100.0;
    if pct < 5.0 {
        return "Les deux utilisent à peu près la même mémoire.".into();
    }
    format!("{who} utilise {pct:.0} % de mémoire en moins que {other}.")
}
fn size(mb: f32) -> String {
    if mb >= 1000.0 { format!("{:.1} Go", mb / 1024.0).replace('.', ",") } else { format!("{mb:.0} Mo") }
}
fn percent(v: f32) -> String {
    if v < 0.1 { "moins de 0,1 %".into() } else { format!("{v:.1} %").replace('.', ",") }
}

pub fn show(app: &mut App, ctx: &egui::Context) {
    let th = app.th.clone();
    let area = ctx.content_rect();
    let (w, h) = ((area.width() - 80.0).min(860.0), area.height() - 110.0);
    let m = egui::Modal::new(egui::Id::unique("choix-lecteur")).frame(egui::Frame::new().fill(th.panel.0).stroke(Stroke::new(1.0, th.line.0)).corner_radius(th.rad()).inner_margin(22)).show(ctx, |ui| {
        ui.set_width(w);
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("Avec quoi jouer la musique sur ce PC ?").font(FontId::new(21.0, semi())));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if icon_btn(ui, &th, icon::X, 32.0, false, "Fermer").clicked() {
                    app.acts.push(Action::Choice(false));
                }
            });
        });
        dim(ui, &th, "Les deux lecteurs sont de Spotify et demandent un compte Premium. Tu peux changer d'avis quand tu veux.");
        let ram = [memory(app, Player::Soloist), memory(app, Player::App)];
        ui.label(egui::RichText::new(saving(ram[0].0, ram[1].0)).font(FontId::new(15.0, semi())).color(th.primary.0));
        ui.add_space(8.0);
        egui::ScrollArea::vertical().max_height(h - 100.0).min_scrolled_height(h - 100.0).auto_shrink([false, true]).show(ui, |ui| {
            let now = app.cfg.player;
            let gap = 14.0;
            let col = (ui.available_width() - gap) / 2.0;
            // Les deux cartes prennent la hauteur de la plus grande.
            let id = egui::Id::unique("choix-hauteur");
            let tall: f32 = ui.data(|d| d.get_temp(id)).unwrap_or(0.0);
            let mut need = 0.0f32;
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for (p, ic, name, sub, points) in [(Player::Soloist, icon::FEATHER, "Soloist", "Le petit lecteur sans fenêtre de Spotify", &SOLOIST[..]), (Player::App, icon::DESKTOP, "App Spotify", "L'app habituelle, ouverte en arrière-plan", &APP[..])] {
                    need = need.max(card(ui, &th, app, p, now == Some(p), (ic, name, sub), points, col, tall, ram[0].0.max(ram[1].0)));
                }
            });
            if (need - tall).abs() > 0.5 {
                ui.data_mut(|d| d.insert_temp(id, need));
                ui.ctx().request_repaint();
            }
            ui.add_space(14.0);
            compare(ui, &th, app);
        });
    });
    if m.should_close() {
        app.acts.push(Action::Choice(false));
    }
}

/// Une carte ; rend la hauteur dont son texte a besoin.
#[allow(clippy::too_many_arguments)]
fn card(ui: &mut Ui, th: &Theme, app: &mut App, p: Player, on: bool, (ic, name, sub): (&str, &str, &str), points: &[(bool, &'static str)], w: f32, tall: f32, most: f32) -> f32 {
    let line = if on { th.primary.0 } else { th.line.0 };
    let mut need = 0.0;
    egui::Frame::new().fill(th.card.0).stroke(Stroke::new(if on { 2.0 } else { 1.0 }, line)).corner_radius(th.rad()).inner_margin(16).show(ui, |ui| {
        ui.vertical(|ui| {
            ui.set_width(w - 36.0);
            ui.spacing_mut().item_spacing.y = 6.0;
            let top = ui.cursor().top();
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(ic).size(26.0).color(th.primary.0));
                ui.label(egui::RichText::new(name).font(FontId::new(18.0, semi())));
                if on {
                    ui.label(egui::RichText::new("choisi").size(12.5).color(th.primary.0));
                }
            });
            dim(ui, th, sub);
            ram_bar(ui, th, app, p, most);
            if let (Player::Soloist, Some(b)) = (p, &app.solo_build) {
                ui.label(egui::RichText::new(super::guide::sentence(b.left(crate::soloist::now()))).size(13.0).color(th.text_dim.0));
            }
            for (title, good) in [("Bons points", true), ("Mauvais points", false)] {
                ui.add_space(4.0);
                ui.label(egui::RichText::new(title).font(FontId::new(14.0, semi())));
                for (_, text) in points.iter().filter(|x| x.0 == good) {
                    ui.horizontal_top(|ui| {
                        let (sign, c) = if good { (icon::PLUS_CIRCLE, th.success.0) } else { (icon::MINUS_CIRCLE, th.warning.0) };
                        ui.label(egui::RichText::new(sign).size(16.0).color(c));
                        ui.add(egui::Label::new(egui::RichText::new(*text).size(13.5)).wrap());
                    });
                }
            }
            let install = p == Player::App && app.no_app;
            if install {
                ui.label(egui::RichText::new("Pas encore sur ce PC. L'installer vaut accord avec les conditions de Spotify.").size(12.5).color(th.text_dim.0));
            }
            need = ui.cursor().top() - top;
            ui.add_space((tall - need).max(0.0) + 6.0);
            let text = if install { "Installer et utiliser l'app Spotify".into() } else if on { "Garder ce choix".into() } else { format!("Utiliser {}", if p == Player::App { "l'app Spotify" } else { name }) };
            if button(ui, th, if on { icon::CHECK } else { "" }, &text, Kind::Main).clicked() {
                app.acts.push(Action::Player(p));
            }
        });
    });
    need
}

/// Mémoire d'un lecteur en Mo, et d'où vient ce nombre.
fn memory(app: &App, p: Player) -> (f32, &'static str) {
    let (live, kept, typical) = match p {
        Player::Soloist => (app.usage.soloist, app.cfg.soloist_mb, SOLOIST_MB),
        Player::App => (app.usage.app, app.cfg.app_mb, APP_MB),
    };
    match (live, kept) {
        (Some(u), _) => (u.ram_mb, "mesuré maintenant"),
        (_, Some(v)) => (v, "dernière mesure sur ton PC"),
        _ => (typical, "estimation"),
    }
}
/// Même échelle pour les deux cartes : la longueur se compare d'un coup d'œil.
fn ram_bar(ui: &mut Ui, th: &Theme, app: &App, p: Player, most: f32) {
    let ((v, from), all) = (memory(app, p), app.usage.total_mb);
    let share = if all > 0.0 { format!(", {} de ton PC", percent(v / all * 100.0)) } else { String::new() };
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 42.0), Sense::hover());
    let text = format!("Mémoire : {}{share}", size(v));
    ui.painter().text(rect.left_top() + vec2(0.0, 6.0), Align2::LEFT_TOP, &text, FontId::new(14.0, semi()), th.text.0);
    ui.painter().text(rect.right_top() + vec2(0.0, 8.0), Align2::RIGHT_TOP, from, FontId::proportional(12.0), th.text_dim.0);
    let bar = Rect::from_min_size(pos2(rect.left(), rect.top() + 30.0), vec2(rect.width(), 8.0));
    ui.painter().rect_filled(bar, 4, th.selected.0);
    let long = fx::glide(ui.ctx(), egui::Id::unique(("memoire", p == Player::App)), bar.width() * (v / most.max(1.0)).min(1.0), 8.0);
    ui.painter().rect_filled(Rect::from_min_size(bar.min, vec2(long.max(8.0), bar.height())), 4, if p == Player::App { th.warning.0 } else { th.success.0 });
    let text = format!("{text}, {from}");
    resp.widget_info(move || egui::WidgetInfo::labeled(egui::Role::Label, true, &text));
}

fn compare(ui: &mut Ui, th: &Theme, app: &App) {
    let r = app.usage;
    ui.label(egui::RichText::new("En détail").font(FontId::new(17.0, semi())));
    ui.add_space(4.0);
    let cpu = |u: Option<Usage>| u.map_or("se mesure quand il tourne".into(), |u| u.cpu.map_or("mesure en cours…".into(), percent));
    let disk = |d: Option<f32>, known: &str| d.map_or(known.to_owned(), size);
    ui.spacing_mut().interact_size.y = 20.0;
    egui::Grid::new("couts").num_columns(3).striped(false).spacing([26.0, 8.0]).min_col_width(150.0).show(ui, |ui| {
        let head = |ui: &mut Ui, t: &str| ui.label(egui::RichText::new(t).font(FontId::new(13.5, semi())));
        head(ui, "");
        head(ui, "Soloist");
        head(ui, "App Spotify");
        ui.end_row();
        for (what, x, y) in [
            ("Processeur, en ce moment", cpu(r.soloist), cpu(r.app)),
            ("Place sur le disque", disk(r.soloist_disk_mb, "environ 22 Mo"), disk(r.app_disk_mb, "environ 470 Mo")),
            ("Installation", "téléchargement, clé, association".into(), "se connecter dans l'app".into()),
            ("Mises à jour", "à la main, tous les 90 jours".into(), "automatiques".into()),
            ("Réaction aux boutons", "directe, sur ce PC".into(), "passe par Internet".into()),
        ] {
            dim(ui, th, what);
            ui.label(x);
            ui.label(y);
            ui.end_row();
        }
    });
    ui.add_space(4.0);
    dim(ui, th, "Le processeur est la part de tout ton PC, sur les deux dernières secondes. La mémoire change selon l'usage.");
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn economie_dans_le_bon_sens() {
        assert_eq!(saving(70.0, 700.0), "Soloist utilise 90 % de mémoire en moins que l'app Spotify.");
        assert_eq!(saving(400.0, 200.0), "L'app Spotify utilise 50 % de mémoire en moins que Soloist.");
        assert_eq!(saving(100.0, 102.0), "Les deux utilisent à peu près la même mémoire.");
    }
    #[test]
    fn nombres_lisibles() {
        assert_eq!((size(70.4), size(1190.0), percent(2.17), percent(0.02)), ("70 Mo".into(), "1,2 Go".into(), "2,2 %".into(), "moins de 0,1 %".into()));
    }
}
