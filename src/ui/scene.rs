//! Lecture en plein écran : la pochette, le titre et la vague, sur tout l'écran.
//!
//! La fenêtre passe en plein écran d'un coup ; la vue s'ouvre ensuite par-dessus l'app, la pochette
//! partant de sa place dans le lecteur. À la fermeture, c'est l'inverse, puis la fenêtre reprend sa taille.
use super::*;
use crate::app::App;
use eframe::egui::{Context, ViewportCommand, ecolor::Hsva};
use std::f32::consts::TAU;
use std::time::Instant;

const SECONDS: f32 = 0.5;
/// Sans souris pendant ce temps, les commandes s'effacent.
const IDLE: f32 = 3.0;

pub struct Scene {
    pub open: bool,
    /// La fenêtre est en plein écran, ou va l'être.
    pub window: bool,
    /// 0 : l'app ; 1 : la vue plein écran seule.
    k: f32,
    /// La fenêtre était agrandie avant : elle le redeviendra.
    was_big: bool,
    /// Sa taille normale, à lui rendre une fois agrandie.
    normal: Option<[i32; 4]>,
    stretched: bool,
    asked: Instant,
    moved: Instant,
    phase: f32,
    /// Écran de veille : il reste ouvert longtemps, les vagues se contentent de moins d'images.
    quiet: bool,
    strip: Strip,
    /// Paroles montrées ; le bouton les cache sans changer le réglage.
    pub words: bool,
    /// On attend un clic sur la phrase entendue, pour caler les paroles.
    pub tuning: bool,
    /// 0 : la pochette au centre ; 1 : la pochette à gauche, les paroles à droite.
    q: f32,
    /// 0 : la pochette seule ; 1 : le vinyle sorti à moitié.
    v: f32,
    /// Angle du vinyle.
    spin: f32,
    verse: Verse,
    /// Pochette du lecteur en bas, d'où part l'animation.
    pub from: Rect,
}
impl Scene {
    pub fn new() -> Self {
        Self { open: false, window: false, k: 0.0, was_big: false, normal: None, stretched: false, asked: Instant::now(), moved: Instant::now(), phase: 0.0, quiet: false, strip: Strip::default(), words: true, tuning: false, q: 0.0, v: 0.0, spin: 0.0, verse: Verse::default(), from: Rect::from_min_size(pos2(20.0, 700.0), Vec2::splat(56.0)) }
    }
    pub fn enter(&mut self) {
        (self.open, self.asked, self.moved) = (true, Instant::now(), Instant::now());
    }
    /// Retour immédiat à l'app, sans animation.
    pub fn drop(&mut self) {
        (self.open, self.k) = (false, 0.0);
    }
    pub fn shown(&self) -> f32 {
        self.k
    }
    /// Pour l'écran de veille : la vue entière tout de suite, sans commandes, dans une autre fenêtre.
    pub fn settle(&mut self, on: bool) {
        self.k = f32::from(on);
        self.quiet = on;
        if on {
            self.moved = Instant::now().checked_sub(std::time::Duration::from_secs(60)).unwrap_or(self.moved);
        }
    }
    /// Avance d'une image. Rend l'ordre à donner à la fenêtre, s'il y en a un.
    fn step(&mut self, dt: f32, speed: f32, full: bool, waited: f32) -> Option<bool> {
        if self.open && !self.window {
            self.window = true;
            return Some(true);
        }
        // Le temps que Windows agrandisse la fenêtre ne mange pas l'animation.
        if self.open && self.k == 0.0 && !full && waited < 0.4 {
            return None;
        }
        let way: f32 = if self.open { 1.0 } else { -1.0 };
        self.k = if speed <= 0.0 { way.max(0.0) } else { (self.k + way * dt / (SECONDS * speed)).clamp(0.0, 1.0) };
        if !self.open && self.window && self.k == 0.0 {
            self.window = false;
            return Some(false);
        }
        None
    }
    pub fn advance(&mut self, ctx: &Context, speed: f32, hwnd: isize) {
        let (dt, full) = ctx.input(|i| (i.stable_dt.min(0.034), i.viewport().fullscreen == Some(true)));
        if let Some(on) = self.step(dt, speed, full, self.asked.elapsed().as_secs_f32()) {
            // Des coins arrondis laisseraient voir le bureau aux quatre coins de l'écran.
            mini::corners(hwnd, !on);
            // Une fenêtre agrandie s'arrête à la barre des tâches : elle quitte d'abord cet état.
            if on {
                self.was_big = ctx.input(|i| i.viewport().maximized == Some(true));
                self.stretched = false;
                if self.was_big {
                    // Elle passe ainsi droit à la taille de l'écran, sans redevenir petite un instant.
                    self.normal = self.normal.take().or_else(|| mini::swap_normal(hwnd, None));
                    ctx.send_viewport_cmd(ViewportCommand::Maximized(false));
                }
            }
            ctx.send_viewport_cmd(ViewportCommand::Fullscreen(on));
            // Redemander l'absence de cadre ôte l'ombre de Windows, qui décale l'image d'un pixel.
            ctx.send_viewport_cmd(ViewportCommand::Decorations(false));
            if !on && std::mem::take(&mut self.was_big) {
                ctx.send_viewport_cmd(ViewportCommand::Maximized(true));
            }
            ctx.request_repaint();
        }
        if self.window && full && !std::mem::replace(&mut self.stretched, true) {
            mini::overshoot(hwnd);
        }
        if !self.window && self.normal.is_some() && ctx.input(|i| i.viewport().maximized == Some(true)) {
            mini::swap_normal(hwnd, self.normal.take());
        }
        if self.k != if self.open { 1.0 } else { 0.0 } {
            ctx.request_repaint();
        }
    }
}

/// Un titre et sa place sur le ruban.
struct Slide {
    n: i32,
    track: Option<Track>,
}
/// Les titres défilent sur un ruban : un par largeur d'écran, le suivant à droite, le précédent à gauche.
/// Le regard glisse vers le titre en cours ; plusieurs sauts de suite ne font qu'un long mouvement.
#[derive(Default)]
struct Strip {
    slides: Vec<Slide>,
    n: i32,
    at: f32,
    speed: f32,
    pass: u64,
}
impl Strip {
    /// Après une longue rafale, le regard ne traîne pas plus loin que cela.
    const LAG: f32 = 2.0;

    fn show(&mut self, track: &Option<Track>, back: bool) {
        let uri = |t: &Option<Track>| t.as_ref().map(|t| t.uri.clone());
        match self.slides.iter_mut().find(|s| s.n == self.n) {
            None => *self = Self { slides: vec![Slide { n: 0, track: track.clone() }], pass: self.pass, ..Default::default() },
            // Le même, avec peut-être des détails arrivés depuis.
            Some(s) if uri(&s.track) == uri(track) => s.track = track.clone(),
            Some(_) => {
                self.n += if back { -1 } else { 1 };
                self.slides.retain(|s| s.n != self.n);
                self.slides.push(Slide { n: self.n, track: track.clone() });
            }
        }
    }
    /// Vrai tant que le ruban bouge.
    fn step(&mut self, dt: f32, speed: f32) -> bool {
        let to = self.n as f32;
        self.at = self.at.clamp(to - Self::LAG, to + Self::LAG);
        if speed > 0.0 {
            // Ressort sans rebond : il part et s'arrête en douceur, et garde son élan entre deux sauts.
            let w = 9.0 / speed;
            let n = (dt * w * 8.0).ceil().max(1.0);
            for _ in 0..n as u32 {
                self.speed += (w * w * (to - self.at) - 2.0 * w * self.speed) * dt / n;
                self.at += self.speed * dt / n;
            }
        }
        if speed <= 0.0 || ((to - self.at).abs() < 0.0004 && self.speed.abs() < 0.01) {
            (self.at, self.speed) = (to, 0.0);
        }
        let (n, at) = (self.n, self.at);
        self.slides.retain(|s| s.n == n || (s.n as f32 - at).abs() < 1.0);
        self.at != to
    }
}

/// Couleurs du fond, tirées de la pochette mais assez proches du thème pour que le texte reste lisible.
fn backdrop(th: &Theme, tint: Color32) -> (Color32, Color32) {
    // `Hsva` est en lumière linéaire : 0.1 est déjà un ton moyen à l'écran.
    let h = Hsva::from(tint);
    let c: Color32 = if th.dark { Hsva::new(h.h, h.s.min(0.85), h.v.clamp(0.03, 0.09), 1.0) } else { Hsva::new(h.h, h.s * 0.3, 0.9, 1.0) }.into();
    (mix(th.bg.0, c, 0.8), mix(th.bg.0, c, 0.15))
}
/// Couleur d'une vague : celle de la pochette, assez vive pour se détacher du fond, qui en est une version sombre.
fn crest(th: &Theme, tint: Color32) -> Color32 {
    let h = Hsva::from(tint);
    // Une pochette grise garde des vagues grises ; dès qu'elle a une couleur, celle-ci est franche.
    let s = h.s + (h.s.max(0.72) - h.s) * ((h.s - 0.06) / 0.2).clamp(0.0, 1.0);
    let c = egui::Rgba::from(Hsva::new(h.h, s.min(0.92), if th.dark { h.v.clamp(0.36, 0.75) } else { h.v.clamp(0.34, 0.6) }, 1.0));
    let light = 0.2126 * c.r() + 0.7152 * c.g() + 0.0722 * c.b();
    // Un jaune éclaire bien plus qu'un bleu : chacun est ramené à un éclat qui laisse lire les textes posés dessus.
    if th.dark {
        let k = (0.23 / light).min(1.0);
        egui::Rgba::from_rgb(c.r() * k, c.g() * k, c.b() * k)
    } else {
        let k = ((0.24 - light) / (1.0 - light)).max(0.0);
        egui::Rgba::from_rgb(c.r() + (1.0 - c.r()) * k, c.g() + (1.0 - c.g()) * k, c.b() + (1.0 - c.b()) * k)
    }
    .into()
}
/// Texte secondaire, renforcé car le fond n'est pas celui du thème.
fn soft(th: &Theme) -> Color32 {
    mix(th.text_dim.0, th.text.0, 0.45)
}
/// Part du vinyle qui dépasse de la pochette, et son diamètre, par rapport à elle.
/// Son centre est juste sur le bord de la pochette : il dépasse de la moitié.
const OUT: f32 = DISC / 2.0;
const DISC: f32 = 0.95;
/// Bord et taille communs : tout suit la taille de l'écran.
fn unit(all: Rect) -> f32 {
    (all.height() / 900.0).min(all.width() / 1400.0).clamp(0.55, 2.4)
}
/// Pochette et textes, centrés ensemble quelle que soit la longueur du titre.
/// `v` : le vinyle prend un peu de place à gauche de la pochette.
fn place(all: Rect, u: f32, text: Vec2, v: f32) -> (Rect, Rect) {
    let side = (all.height() * egui::lerp(0.5..=0.48, v)).min(all.width() * egui::lerp(0.36..=0.34, v));
    let (gap, out) = (60.0 * u, side * OUT * v);
    let (left, y) = (all.center().x - (out + side + gap + text.x) / 2.0 + out, all.top() + all.height() * 0.42);
    let cover = Rect::from_min_size(pos2(left, y - side / 2.0), Vec2::splat(side));
    (cover, Rect::from_min_size(pos2(cover.right() + gap, y - text.y / 2.0), text))
}
/// Avec les paroles : la pochette et ses textes dans une colonne, les paroles dans l'autre.
fn place_words(all: Rect, u: f32, text: Vec2, v: f32) -> (Rect, Rect, Rect) {
    let side = (all.height() * 0.40).min(all.width() * 0.27) * (1.0 - 0.12 * v);
    let (gap, out) = (egui::lerp(90.0..=70.0, v) * u, side * OUT * v);
    let wide = (all.width() * 0.86 - out - side - gap).min(900.0 * u);
    let left = all.center().x - (out + side + gap + wide) / 2.0 + out;
    let top = all.top() + all.height() * 0.43 - (side + 24.0 * u + text.y) / 2.0;
    let cover = Rect::from_min_size(pos2(left, top), Vec2::splat(side));
    let words = Rect::from_min_max(pos2(cover.right() + gap, all.top() + 40.0 * u), pos2(cover.right() + gap + wide, all.bottom() - 185.0 * u));
    (cover, Rect::from_min_size(pos2(left, cover.bottom() + 24.0 * u), text), words)
}
/// Un vinyle dessiné, avec la pochette au milieu : ronde et tournante, comme Kyou l'a voulue, alors que
/// Spotify demande de ne pas la découper. L'autre, à côté, reste entière. Sans image, la rondelle
/// prend ses couleurs. La lumière reste en place, le disque tourne dessous.
fn disc(ui: &Ui, c: egui::Pos2, r: f32, spin: f32, tones: [Color32; 3], hole: Color32, art: Option<egui::TextureId>) {
    let p = ui.painter();
    let at = |a: f32, r: f32| c + vec2(a.cos(), a.sin()) * r;
    let arc = |from: f32, to: f32, r: f32, w: f32, color: Color32| {
        let n = ((to - from) * r / 5.0).ceil().clamp(6.0, 90.0) as usize;
        p.line((0..=n).map(|k| at(egui::lerp(from..=to, k as f32 / n as f32), r)).collect(), Stroke::new(w, color));
    };
    p.circle_filled(c, r, Color32::from_rgb(13, 13, 16));
    p.circle_stroke(c, r - 0.6, Stroke::new(1.2, Color32::from_white_alpha(34)));
    // Les sillons, avec un creux plus sombre entre deux morceaux.
    let (inner, outer) = (r * 0.42, r * 0.965);
    let step = (r * 0.013).max(2.2);
    for k in 0..((outer - inner) / step) as usize {
        let soft = [5, 9, 6, 12][k % 4];
        p.circle_stroke(c, outer - k as f32 * step, Stroke::new(1.0, Color32::from_white_alpha(soft)));
    }
    for x in [0.55, 0.70, 0.83] {
        p.circle_stroke(c, r * x, Stroke::new((r * 0.009).max(1.5), Color32::from_rgb(6, 6, 8)));
    }
    // Des reflets gravés tournent avec lui : c'est ce qui fait voir le mouvement.
    for (k, x) in [0.49, 0.62, 0.76, 0.90].into_iter().enumerate() {
        let a = spin + k as f32 * 1.9;
        arc(a, a + 0.5 + 0.12 * k as f32, r * x, (r * 0.006).max(1.0), Color32::from_white_alpha(26));
        arc(a + 2.8, a + 3.1, r * x, (r * 0.006).max(1.0), Color32::from_white_alpha(18));
    }
    // Deux éclats de lumière face à face, qui ondulent à peine.
    for side in [0.0, TAU / 2.0] {
        let mid = -0.85 + side + 0.03 * (spin * 2.0).sin();
        let mut m = egui::Mesh::default();
        const N: u32 = 14;
        for k in 0..=N {
            let t = k as f32 / N as f32 * 2.0 - 1.0;
            let a = mid + t * 0.42;
            let glow = Color32::from_white_alpha((30.0 * (1.0 - t * t).powi(2)) as u8);
            m.colored_vertex(at(a, inner), glow.gamma_multiply(0.55));
            m.colored_vertex(at(a, outer), glow);
        }
        for k in 0..N * 2 {
            m.add_triangle(k, k + 1, k + 2);
        }
        p.add(m);
    }
    let label = r * 0.38;
    p.circle_filled(c, label, tones[0]);
    if let Some(id) = art {
        // Un éventail de triangles : l'image tourne avec eux.
        const N: u32 = 96;
        let mut m = egui::Mesh::with_texture(id);
        let mut dot = |pos, uv| m.vertices.push(egui::epaint::Vertex { pos, uv, color: Color32::WHITE });
        dot(c, pos2(0.5, 0.5));
        for k in 0..N {
            let a = k as f32 / N as f32 * TAU;
            dot(at(spin + a, label), pos2(0.5 + a.cos() * 0.5, 0.5 + a.sin() * 0.5));
        }
        for k in 0..N {
            m.add_triangle(0, k + 1, (k + 1) % N + 1);
        }
        p.add(m);
    } else {
        let band = label * 0.24;
        arc(spin, spin + 2.1, label * 0.76, band, tones[1]);
        arc(spin + 3.3, spin + 4.6, label * 0.76, band, tones[2]);
    }
    // Ce cerceau cache aussi le bord des triangles.
    p.circle_stroke(c, label, Stroke::new((r * 0.014).max(2.0), Color32::from_rgb(9, 9, 11)));
    p.circle_filled(c, (r * 0.034).max(3.2), Color32::from_black_alpha(120));
    p.circle_filled(c, (r * 0.026).max(2.5), hole);
}
fn between(e: f32, from: f32, to: f32) -> f32 {
    let t = ((e - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Force de chaque vague, de la plus lointaine à la plus proche.
fn foam(th: &Theme) -> [f32; 3] {
    if th.dark { [0.20, 0.25, 0.30] } else { [0.12, 0.15, 0.19] }
}
/// Trois vagues qui passent lentement en bas ; elles se calment en pause.
fn sea(ui: &Ui, all: Rect, u: f32, th: &Theme, tones: [Color32; 3], phase: f32, calm: f32, beat: [f32; 3]) {
    // Hauteur, amplitude, longueur, vitesse. La couleur dominante est devant, là où elle se voit le mieux.
    for (i, (base, amp, len, speed)) in [(0.27, 26.0, 1150.0, 0.34), (0.20, 22.0, 860.0, -0.46), (0.13, 18.0, 640.0, 0.62)].into_iter().enumerate() {
        // La vague de devant suit les graves, celle du milieu les voix, celle du fond les aigus.
        let hit = beat[2 - i] * calm;
        let amp = amp * u * (0.3 + 0.7 * calm) * (1.0 + 1.1 * hit);
        let lift = 26.0 * u * hit;
        let (color, alpha) = (tones[2 - i], foam(th)[i]);
        let steps = 140;
        let top: Vec<_> = (0..=steps)
            .map(|k| {
                let x = egui::lerp(all.left()..=all.right(), k as f32 / steps as f32);
                let a = (x - all.left()) / (len * u) * TAU + i as f32 * 1.9;
                pos2(x, all.bottom() - all.height() * base - lift + ((a + phase * speed).sin() + 0.35 * (a * 1.7 - phase * speed * 0.7).sin()) * amp)
            })
            .collect();
        let (hi, lo) = (color.gamma_multiply(alpha), color.gamma_multiply(alpha * 0.25));
        let mut m = egui::Mesh::default();
        for p in &top {
            m.colored_vertex(*p, hi);
            m.colored_vertex(pos2(p.x, all.bottom()), lo);
        }
        for k in 0..steps as u32 * 2 {
            m.add_triangle(k, k + 1, k + 2);
        }
        ui.painter().add(m);
        ui.painter().line(top, Stroke::new(1.5, color.gamma_multiply(alpha * 1.7)));
    }
}

pub fn show(app: &mut App, root: &mut Ui) {
    let (ctx, th) = (root.ctx().clone(), app.th.clone());
    let all = ctx.viewport_rect();
    let u = unit(all);
    let e = passage::ease(app.scene.k);
    let playing = app.now.playing;
    let mut ui = root.new_child(egui::UiBuilder::new().id_salt("plein-ecran").max_rect(all).layout(egui::Layout::top_down(egui::Align::Min)));
    ui.set_clip_rect(all);
    // Couvre toute l'app : rien de ce qui est dessous ne reçoit la souris.
    let back = ui.interact(all, ui.scope_id().with("fond"), Sense::click_and_drag());
    if back.double_clicked() {
        app.acts.push(Action::Full(false));
    }
    // Sur les paroles, la molette les fait défiler ; ailleurs, elle règle le volume.
    let column = place_words(all, u, Vec2::ZERO, passage::ease(app.scene.v)).2;
    if app.scene.q > 0.5 && ui.rect_contains_pointer(column) {
        app.scene.verse.pull(ctx.input(|i| i.smooth_scroll_delta().y));
    } else {
        player::wheel(app, &ui);
    }

    // Les commandes restent tant que la souris ou le clavier servent, et en pause.
    let used = ctx.input(|i| i.pointer.delta() != Vec2::ZERO || i.pointer.any_down() || i.smooth_scroll_delta() != Vec2::ZERO || i.events.iter().any(|e| matches!(e, egui::Event::Key { .. })));
    if used {
        app.scene.moved = Instant::now();
    }
    let rest = IDLE - app.scene.moved.elapsed().as_secs_f32();
    let awake = !playing || rest > 0.0 || app.scene.k < 1.0 || app.asking();
    let c = ctx.animate_bool_with_time(ui.scope_id().with("commandes"), awake, 0.35 * th.animation);
    if awake {
        ctx.request_repaint_after_secs(rest.max(0.1));
    } else {
        ctx.set_cursor_icon(CursorIcon::None);
    }

    // Fond : la couleur de la pochette, qui glisse d'un titre à l'autre.
    let track = app.now.track.clone();
    let tints = track.as_ref().and_then(|t| t.cover.large.as_deref()).and_then(|u| app.images.tints(u)).unwrap_or([th.primary.0, th.secondary.0, th.primary.0]);
    let slow = |n: usize, c: Color32| {
        let [r, g, b] = std::array::from_fn(|k| ctx.animate_value_with_time(ui.scope_id().with(("teinte", n, k)), c[k] as f32, 0.9 * th.animation) as u8);
        Color32::from_rgb(r, g, b)
    };
    let (a, b) = backdrop(&th, slow(0, tints[0]));
    // Les vagues suivent la pochette comme le fond, et passent en douceur aux couleurs du titre suivant.
    let tones = [slow(1, crest(&th, tints[0])), slow(2, crest(&th, tints[1])), slow(3, crest(&th, tints[2]))];
    let veil = between(e, 0.0, 0.7);
    let calm = ctx.animate_bool_with_time(ui.scope_id().with("calme"), playing, 1.2 * th.animation);
    let beat = if app.cfg.beat { app.levels.get() } else { [0.0; 3] };
    ui.scope(|ui| {
        ui.set_opacity(veil);
        let mut m = egui::Mesh::default();
        for (p, c) in [(all.left_top(), a), (all.right_top(), mix(a, b, 0.45)), (all.right_bottom(), b), (all.left_bottom(), mix(a, b, 0.7))] {
            m.colored_vertex(p, c);
        }
        m.add_triangle(0, 1, 2);
        m.add_triangle(0, 2, 3);
        ui.painter().add(m);
        sea(ui, all, u, &th, tones, app.scene.phase, calm, beat);
    });
    if calm > 0.0 && th.animation > 0.0 {
        let dt = ctx.input(|i| i.stable_dt).min(0.05) * calm;
        app.scene.phase += dt * (1.0 + 0.9 * beat[1]);
        // Un tour en six secondes, plus calme qu'un vrai ; en pause, il ralentit et s'arrête avec les vagues.
        app.scene.spin = (app.scene.spin + dt * TAU / 6.0) % TAU;
        ctx.request_repaint_after_secs(if app.scene.quiet { 1.0 / 30.0 } else { 1.0 / 60.0 });
    }

    // Les titres glissent ensemble, pochette et noms, du côté où l'on va.
    let pass = ctx.cumulative_pass_nr();
    let mut strip = std::mem::take(&mut app.scene.strip);
    if pass.saturating_sub(strip.pass) > 2 {
        // La vue vient de s'ouvrir : rien à faire défiler.
        strip.slides.clear();
    }
    strip.pass = pass;
    strip.show(&track, ui.data(|d| d.get_temp::<bool>(egui::Id::unique("recule"))).unwrap_or(false));
    if strip.step(ctx.input(|i| i.stable_dt).min(0.034), th.animation) {
        ctx.request_repaint();
    }
    // La mise en page suit les paroles. Tant qu'elles se cherchent, rien ne bouge.
    app.seek_lyrics();
    let found = track.as_ref().and_then(|t| app.lyrics.as_ref()?.get(&t.uri));
    let split = match found {
        _ if !app.scene.words || !app.wants_lyrics() || track.is_none() => { app.scene.tuning = false; false }
        Some(crate::lyrics::Found::Later(_)) | None => app.scene.verse.split,
        Some(f) => f.readable(),
    };
    use crate::lyrics::Found::Other;
    let missing = match found {
        Some(crate::lyrics::Found::Nothing) => "Pas de paroles pour ce titre",
        Some(crate::lyrics::Found::Instrumental) => "Titre instrumental",
        Some(crate::lyrics::Found::Later(_)) => "Les paroles ne répondent pas, nouvel essai bientôt",
        _ if !app.scene.words || !app.wants_lyrics() => "",
        _ if app.scene.tuning => "Clique sur la phrase que tu entends maintenant",
        Some(Other { auto: true, .. }) => "Paroles de l'original, à la vitesse de cette version",
        Some(Other { auto: false, .. }) if track.as_ref().is_some_and(|t| app.fits.get(&t.uri).is_empty()) => "Paroles de l'original : le chrono sert à les caler sur cette version",
        _ => "",
    };
    app.scene.verse.split = split;
    app.scene.q = if e < 0.05 { f32::from(split) } else { ctx.animate_bool_with_time(ui.scope_id().with("paroles"), split, 0.6 * th.animation) };
    app.seek_words();
    // Le vinyle sort de derrière la pochette une fois qu'elle est en place.
    let out = app.cfg.vinyl && track.is_some();
    app.scene.v = if e < 0.05 || app.scene.quiet && app.scene.v == 0.0 { f32::from(out && app.scene.quiet) } else { ctx.animate_bool_with_time(ui.scope_id().with("vinyle"), out && e > 0.75, 0.8 * th.animation) };
    for s in &strip.slides {
        slide(app, &mut ui, &th, s, (s.n as f32 - strip.at, s.n == strip.n), all, u, e);
        let q = between(app.scene.q, 0.74, 1.0) * between(e, 0.55, 1.0);
        if q > 0.0 {
            words(app, &mut ui, &th, s, (s.n as f32 - strip.at, s.n == strip.n), column, u, q);
        }
    }
    app.scene.strip = strip;

    // La vague reste toujours visible : c'est elle qui dit où l'on en est.
    let show = between(e, 0.55, 1.0);
    let y = all.bottom() - 148.0 * u;
    let mut low = ui.new_child(egui::UiBuilder::new().id_salt("bas").max_rect(all));
    low.set_opacity(show);
    let mut line = th.clone();
    (line.primary.0, line.secondary.0) = (tones[0], tones[1]);
    player::timeline(app, &mut low, &line, pos2(all.center().x, y), (all.width() * 0.72).min(1500.0 * u), (14.0 * u).round(), soft(&th), true);

    if c * show > 0.01 {
        low.multiply_opacity(c);
        if (app.scene.words || app.scene.tuning) && !missing.is_empty() {
            low.painter().text(pos2(all.center().x, y - 34.0 * u), Align2::CENTER_CENTER, missing, FontId::proportional((14.0 * u).round()), soft(&th));
        }
        commands(app, &mut low, all, u, &th);
    }
}

/// Une pochette et ses textes. `d` : distance au centre, en largeurs d'écran.
#[allow(clippy::too_many_arguments)]
fn slide(app: &mut App, ui: &mut Ui, th: &Theme, s: &Slide, (d, current): (f32, bool), all: Rect, u: f32, e: f32) {
    let ctx = ui.ctx().clone();
    let shift = vec2(d * all.width(), 0.0);
    let near = (1.0 - between(d.abs(), 0.25, 0.95)) * if current { 1.0 } else { between(e, 0.55, 1.0) };
    let mut ui = ui.new_child(egui::UiBuilder::new().id_salt(("ruban", s.n)).max_rect(all));
    ui.set_opacity(near);
    let track = &s.track;

    // Titre, artiste, album : mesurés d'abord, pour centrer l'ensemble. À gauche des paroles, ils sont plus petits.
    let q = app.scene.q;
    let column = q > 0.5;
    let wide = if column { place_words(all, u, Vec2::ZERO, f32::from(app.cfg.vinyl)).0.width() } else { (all.width() * 0.44).min(820.0 * u) };
    let k = if column { 0.62 } else { 1.0 };
    let name = track.as_ref().map_or("Rien en lecture", |t| t.name.as_str());
    let head = |size: f32| {
        let mut job = egui::text::LayoutJob::simple(name.into(), FontId::new((size * u * k).round(), semi()), th.text.0, wide);
        job.wrap.max_rows = 2;
        ui.painter().layout_job(job)
    };
    // Un titre très long passe en plus petit avant d'être coupé.
    let title = Some(head(50.0)).filter(|g| !g.elided).unwrap_or_else(|| head(34.0));
    let (who, album) = track.as_ref().map(|t| (t.artist_line(), t.album.name.clone())).unwrap_or_default();
    let (f_who, f_album) = (FontId::proportional((25.0 * u * k.max(0.72)).round()), FontId::proportional((17.0 * u * k.max(0.85)).round()));
    let width = |t: &str, f: &FontId| ui.painter().layout_no_wrap(t.into(), f.clone(), th.text.0).size().x.min(wide);
    let (h_who, h_album) = if column { (30.0 * u, 25.0 * u) } else { (40.0 * u, 30.0 * u) };
    let size = vec2(title.size().x.max(width(&who, &f_who)).max(width(&album, &f_album)).ceil() + 1.0, title.size().y + 10.0 * u + h_who + h_album);
    let v = if track.is_some() { passage::ease(app.scene.v) } else { 0.0 };
    let (img, text) = place(all, u, size, v);
    let (img_words, text_words, _) = place_words(all, u, size, v);
    // La pochette glisse d'une place à l'autre ; les textes, qui changent de taille, s'effacent en route.
    let (img, text) = (passage::card(img, img_words, passage::ease(q)), if column { text_words } else { text });

    // La pochette voyage depuis le lecteur en bas. Jamais rien dessus : Spotify le demande.
    let img = passage::card(app.scene.from, img, e).translate(shift);
    let rad = CornerRadius::same(8);
    if let (true, Some(t)) = (v > 0.0, track) {
        // Derrière la pochette : elle reste entière, sans rien dessus.
        let tints = t.cover.large.as_deref().and_then(|u| app.images.tints(u)).unwrap_or([th.primary.0, th.secondary.0, th.tertiary.0]);
        let r = img.width() * DISC / 2.0;
        let c = pos2(egui::lerp(img.center().x..=img.left() - img.width() * OUT + r, v), img.center().y);
        ui.painter().add(egui::Shadow { offset: [0, (10.0 * u) as i8], blur: (34.0 * u).min(90.0) as u8, spread: 0, color: Color32::from_black_alpha((if th.dark { 110.0 } else { 60.0 } * v) as u8) }.as_shape(Rect::from_center_size(c, Vec2::splat(r * 2.0)), CornerRadius::same(255)));
        let sharp = t.cover.full.as_deref().and_then(|u| app.images.full(u));
        let art = sharp.or_else(|| t.cover.large.as_deref().and_then(|u| app.images.get(u)));
        disc(&ui, c, r, app.scene.spin, tints.map(|c| crest(th, c)), backdrop(th, tints[0]).0, art);
    }
    ui.painter().add(egui::Shadow { offset: [0, (14.0 * u) as i8], blur: (46.0 * u).min(120.0) as u8, spread: 0, color: Color32::from_black_alpha((if th.dark { 120.0 } else { 70.0 } * e) as u8) }.as_shape(img, rad));
    if let Some(t) = track {
        // En attendant l'image, la petite déjà vue ailleurs vaut mieux qu'un carré vide.
        let (large, small) = (t.cover.large.as_deref(), t.cover.small.as_deref());
        let first = if large.is_some_and(|u| app.images.get(u).is_none()) && small.is_some_and(|u| app.images.get(u).is_some()) { small } else { large };
        cover(&ui, &mut app.images, th, first, img, false, icon::MUSIC_NOTE);
        // La version nette arrive ensuite et se pose sur la première.
        let sharp = t.cover.full.as_deref().and_then(|u| app.images.full(u));
        let k = ctx.animate_bool(egui::Id::unique(("nette", &t.cover.full)), sharp.is_some());
        if let Some(id) = sharp {
            egui::Image::new((id, img.size())).corner_radius(rad).tint(Color32::WHITE.gamma_multiply(k)).paint_at(&ui, img);
        }
    } else {
        cover(&ui, &mut app.images, th, None, img, false, icon::MUSIC_NOTE);
    }

    ui.set_opacity(near * between(e, 0.55, 1.0) * between((q - 0.5).abs(), 0.08, 0.5));
    let text = text.translate(shift + vec2(26.0 * u * (1.0 - e), 0.0));
    let y = text.top() + title.size().y + 10.0 * u;
    ui.painter().galley(text.min, title, th.text.0);
    if let Some(t) = track {
        let row = |y: f32, h: f32| Rect::from_min_size(pos2(text.left(), y), vec2(text.width(), h));
        let r = link(&ui, row(y, h_who), &who, f_who, soft(th), th.text.0, "artiste");
        if let (true, Some(a)) = (current && r.clicked(), t.artists.first().filter(|a| !a.id.is_empty())) {
            app.acts.push(Action::Go(View::Artist(a.id.clone())));
        }
        if !album.is_empty() && link(&ui, row(y + h_who, h_album), &album, f_album, soft(th), th.text.0, "album").clicked() && current && !t.album.id.is_empty() {
            app.acts.push(Action::Go(View::Album(t.album.id.clone())));
        }
    }
}

/// Où en est la lecture des paroles.
#[derive(Default)]
struct Verse {
    split: bool,
    uri: String,
    /// Défilement à l'écran, en points.
    at: f32,
    speed: f32,
    /// Écart choisi à la molette, et quand : il s'efface tout seul si les paroles suivent la musique.
    by_hand: f32,
    touched: Option<Instant>,
}
impl Verse {
    /// Temps de lecture libre après un coup de molette.
    const HOLD: f32 = 4.0;
    fn pull(&mut self, d: f32) {
        if d != 0.0 {
            self.by_hand -= d;
            self.touched = Some(Instant::now());
        }
    }
    /// Va vers `to`, en douceur. Vrai tant que ça bouge.
    fn step(&mut self, to: f32, dt: f32, speed: f32) -> bool {
        if speed <= 0.0 {
            (self.at, self.speed) = (to, 0.0);
            return false;
        }
        let w = 8.0 / speed;
        let n = (dt * w * 8.0).ceil().max(1.0);
        for _ in 0..n as u32 {
            self.speed += (w * w * (to - self.at) - 2.0 * w * self.speed) * dt / n;
            self.at += self.speed * dt / n;
        }
        if (to - self.at).abs() < 0.3 && self.speed.abs() < 3.0 {
            (self.at, self.speed) = (to, 0.0);
        }
        self.at != to
    }
}

/// Les paroles : la ligne chantée s'allume et reste à la même hauteur, un clic y va.
#[allow(clippy::too_many_arguments)]
fn words(app: &mut App, ui: &mut Ui, th: &Theme, s: &Slide, (d, now): (f32, bool), r: Rect, u: f32, opacity: f32) {
    use crate::lyrics::current;
    let Some((uri, long_ms)) = s.track.as_ref().map(|t| (t.uri.clone(), t.duration_ms)) else { return };
    let ctx = ui.ctx().clone();
    let Some(found) = app.lyrics.as_ref().and_then(|l| l.get(&uri)) else { return };
    let (lines, timed) = found.at(long_ms, app.fits.get(&uri));
    if lines.is_empty() {
        return;
    }
    let tuning = now && app.scene.tuning && found.origin(0).is_some();
    // La traduction de chaque ligne, en plus petit dessous.
    let told = match app.translated.as_ref().and_then(|t| t.get(&uri, &app.cfg.translate_to)) {
        Some(crate::translate::Told::Lines(t)) if t.len() == lines.len() => t.clone(),
        _ => vec![],
    };
    let slide = vec2(d * ctx.viewport_rect().width(), 0.0);
    let r = r.translate(slide);
    let mut ui = ui.new_child(egui::UiBuilder::new().id_salt(("paroles", s.n)).max_rect(r));
    ui.set_clip_rect(r.expand2(vec2(12.0 * u, 0.0)));
    let opacity = opacity * (1.0 - between(d.abs(), 0.25, 0.95));
    let speed = th.animation;
    let ms = app.now.position();
    // Un rien d'avance : l'œil a le temps de lire le début de la ligne.
    let on = if timed && now { current(&lines, ms + 180) } else { None };

    let font = FontId::new((if timed { 31.0 } else { 23.0 } * u).round(), semi());
    let (gap, small) = (if timed { 20.0 } else { 7.0 } * u, 34.0 * u);
    let below = FontId::proportional((if timed { 20.0 } else { 16.5 } * u).round());
    let mut y = 0.0;
    let rows: Vec<_> = lines
        .iter()
        .enumerate()
        .map(|(i, l)| {
            let g = (!l.text.is_empty()).then(|| {
                let mut job = egui::text::LayoutJob::simple(l.text.clone(), font.clone(), Color32::PLACEHOLDER, r.width());
                job.wrap.max_rows = 4;
                ui.painter().layout_job(job)
            });
            let t = told.get(i).filter(|t| !t.is_empty()).map(|t| {
                let mut job = egui::text::LayoutJob::simple(t.clone(), below.clone(), Color32::PLACEHOLDER, r.width());
                job.wrap.max_rows = 3;
                ui.painter().layout_job(job)
            });
            let h = g.as_ref().map_or(small, |g| g.size().y) + t.as_ref().map_or(0.0, |t| t.size().y + 3.0 * u);
            let top = y;
            y += h + gap;
            (top, h, g, t)
        })
        .collect();
    let long = (y - gap).max(0.0);

    // Où regarder : la ligne en cours, un peu au-dessus du milieu.
    let eye = r.height() * 0.42;
    let v = &mut app.scene.verse;
    let fresh = now && v.uri != uri;
    if fresh {
        (v.uri, v.by_hand, v.touched) = (uri.clone(), 0.0, None);
    }
    let free = v.touched.map_or(0.0, |t| Verse::HOLD - t.elapsed().as_secs_f32());
    let base = if timed { rows[on.unwrap_or(0)].0 + rows[on.unwrap_or(0)].1 / 2.0 - eye } else { -r.height() * 0.12 };
    if now {
        if timed && free <= 0.0 {
            v.by_hand = 0.0;
        } else {
            let (lo, hi) = if timed { (-eye, long - eye) } else { (base, (long - r.height() * 0.8).max(base)) };
            v.by_hand = v.by_hand.clamp(lo - base, hi - base);
            if timed {
                ctx.request_repaint_after_secs(free);
            }
        }
        let to = base + v.by_hand;
        if fresh || v.at == 0.0 && v.speed == 0.0 {
            (v.at, v.speed) = (to, 0.0);
        }
        if v.step(to, ctx.input(|i| i.stable_dt).min(0.034), speed) {
            ctx.request_repaint();
        }
    }
    let at = if now { v.at } else { base };

    let mut go = None;
    let edge = r.height() * 0.16;
    for (i, (top, h, g, t)) in rows.iter().enumerate() {
        let row = Rect::from_min_size(pos2(r.left(), r.top() + top - at), vec2(r.width(), *h));
        if row.bottom() < r.top() || row.top() > r.bottom() {
            continue;
        }
        // Les lignes s'effacent en haut et en bas de la colonne.
        let c = row.center().y;
        let fade = between(c - r.top(), 0.0, edge) * between(r.bottom() - c, 0.0, edge);
        let lit = ctx.animate_bool_with_time(ui.scope_id().with(("ligne", i)), on == Some(i), 0.3 * speed);
        let mut color = mix(soft(th), th.text.0, lit);
        let mut a = if timed { let far = on.map_or(i, |o| i.abs_diff(o)) as f32; egui::lerp((0.58 - 0.05 * far.min(5.0))..=1.0, lit) } else { 0.9 };
        if (timed || tuning) && now && !(tuning && lines[i].text.is_empty()) {
            let hit = ui.interact(row.expand2(vec2(0.0, gap / 2.0)).intersect(r), ui.scope_id().with(("aller", i)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
            let h = hover_t(&ui, &hit);
            a = a.max(0.85 * h);
            color = mix(color, th.text.0, h);
            if tuning && h > 0.0 {
                ui.painter().rect_filled(row.expand2(vec2(10.0 * u, gap / 2.0)).intersect(r.expand2(vec2(10.0 * u, 0.0))), th.rad(), th.primary.0.gamma_multiply(0.28 * h));
            }
            if hit.clicked() {
                go = Some(i);
            }
        }
        ui.set_opacity(opacity * a * fade);
        match g {
            Some(g) => {
                ui.painter().galley_with_override_text_color(row.min, g.clone(), color);
                if let Some(t) = t {
                    ui.painter().galley_with_override_text_color(pos2(row.left(), row.bottom() - t.size().y), t.clone(), mix(soft(th), color, 0.35));
                }
            }
            // La musique seule : trois points se remplissent jusqu'à la ligne suivante.
            None if timed => {
                let end = lines.get(i + 1).map_or(app.now.track.as_ref().map_or(0, |t| t.duration_ms), |n| n.at);
                let k = if on == Some(i) { (ms.saturating_sub(lines[i].at)) as f32 / end.saturating_sub(lines[i].at).max(1) as f32 } else { 0.0 };
                for n in 0..3 {
                    let full = (k * 3.0 - n as f32).clamp(0.0, 1.0);
                    let p = pos2(row.left() + (8.0 + 24.0 * n as f32) * u, c);
                    ui.painter().circle_filled(p, (4.5 + 2.0 * full * lit) * u, mix(soft(th).gamma_multiply(0.45), th.primary.0, full));
                }
            }
            None => {}
        }
    }
    if let (true, Some(at)) = (tuning, go.and_then(|i| app.lyrics.as_ref()?.get(&uri)?.origin(i))) {
        // La phrase vient de commencer : le temps de l'entendre et de cliquer est retiré.
        app.fits.add(&uri, (at, ms.saturating_sub(350)));
        app.scene.tuning = false;
        app.scene.verse.touched = None;
        app.toast("Paroles calées. Si elles se décalent plus loin, recommence sur une autre phrase.", false);
    } else if let Some(ms) = go.map(|i| lines[i].at) {
        // La vue se recale tout de suite sur la ligne choisie.
        app.scene.verse.touched = None;
        app.acts.push(Action::Seek(ms));
        app.acts.push(Action::Feat("karaoke"));
    }
}

fn commands(app: &mut App, ui: &mut Ui, all: Rect, u: f32, th: &Theme) {
    let y = all.bottom() - 74.0 * u;
    let (edge, side) = (44.0 * u, all.width() * 0.27);
    // Les commandes du milieu font 306 de large : les options prennent ce qui reste à droite.
    let far = all.width() / 2.0 - 153.0 * u - edge - 12.0 * u;
    let child = |ui: &mut Ui, id: &str, r: Rect, l: egui::Layout| ui.new_child(egui::UiBuilder::new().id_salt(id).max_rect(r).layout(l));
    let (small, big, gap) = (46.0 * u, 66.0 * u, 14.0 * u);
    let mut th = th.clone();
    th.text_dim.0 = soft(&th);
    let mut c = child(ui, "commandes", Rect::from_center_size(pos2(all.center().x, y), vec2(small * 4.0 + big + gap * 4.0, big)), egui::Layout::left_to_right(egui::Align::Center));
    c.spacing_mut().item_spacing.x = gap;
    player::transport(app, &mut c, &th, small, big);

    let mut c = child(ui, "options", Rect::from_min_max(pos2(all.right() - edge - far, y - big / 2.0), pos2(all.right() - edge, y + big / 2.0)), egui::Layout::right_to_left(egui::Align::Center));
    c.spacing_mut().item_spacing.x = 5.0 * u;
    let size = 39.0 * u;
    if icon_btn(&mut c, &th, icon::CORNERS_IN, size, false, "Quitter le plein écran (Échap)").clicked() {
        app.acts.push(Action::Full(false));
    }
    player::volume(app, &mut c, &th, size, 90.0 * u);
    if let Some(t) = app.now.track.clone() {
        player::heart(app, &mut c, &th, size, t);
    }
    if app.wants_lyrics() && icon_btn(&mut c, &th, icon::MICROPHONE_STAGE, size, app.scene.words, if app.scene.words { "Cacher les paroles" } else { "Montrer les paroles" }).clicked() {
        app.scene.words = !app.scene.words;
    }
    if app.wants_lyrics() && app.scene.words && icon_btn(&mut c, &th, icon::TRANSLATE, size, app.cfg.translate, if app.cfg.translate { "Cacher la traduction" } else { "Traduire les paroles" }).clicked() {
        app.cfg.translate = !app.cfg.translate;
        app.acts.push(Action::SaveConfig);
    }
    let timed = app.now.track.as_ref().filter(|_| app.wants_lyrics() && app.scene.words).filter(|t| app.lyrics.as_ref().and_then(|l| l.get(&t.uri)).is_some_and(|f| f.origin(0).is_some())).map(|t| t.uri.clone());
    if let Some(uri) = timed {
        if icon_btn(&mut c, &th, icon::TIMER, size, app.scene.tuning, if app.scene.tuning { "Annuler le calage" } else { "Caler les paroles : elles sont en avance ou en retard" }).clicked() {
            app.scene.tuning = !app.scene.tuning;
        }
        if app.scene.tuning && !app.fits.get(&uri).is_empty() && icon_btn(&mut c, &th, icon::ARROW_COUNTER_CLOCKWISE, size, false, "Oublier mes calages de ce titre").clicked() {
            app.fits.forget(&uri);
            app.scene.tuning = false;
        }
    }
    if icon_btn(&mut c, &th, icon::WAVEFORM, size, app.cfg.beat, if app.cfg.beat { "Les vagues ne suivent plus la musique" } else { "Les vagues suivent la musique" }).clicked() {
        app.cfg.beat = !app.cfg.beat;
        app.acts.push(Action::SaveConfig);
    }
    if icon_btn(&mut c, &th, icon::VINYL_RECORD, size, app.cfg.vinyl, if app.cfg.vinyl { "Ranger le vinyle" } else { "Sortir le vinyle" }).clicked() {
        app.cfg.vinyl = !app.cfg.vinyl;
        app.acts.push(Action::SaveConfig);
    }

    // La suite, sauf si le même titre se répète.
    if let Some(t) = app.now.queue.first().filter(|_| app.now.repeat != "track").cloned() {
        let img = Rect::from_min_size(pos2(all.left() + edge, y - 25.0 * u), Vec2::splat(50.0 * u));
        cover(ui, &mut app.images, &th, t.cover.small.as_deref(), img, false, icon::MUSIC_NOTE);
        let row = |top: f32, h: f32| Rect::from_min_size(pos2(img.right() + 14.0 * u, y + top * u), vec2(side - 64.0 * u, h * u));
        line(ui, row(-24.0, 24.0), &format!("Ensuite : {}", t.name), FontId::new((15.0 * u).round(), semi()), th.text.0);
        line(ui, row(1.0, 22.0), &t.artist_line(), FontId::proportional((13.5 * u).round()), th.text_dim.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ouverture_puis_fermeture() {
        let mut s = Scene::new();
        assert_eq!((s.step(0.016, 1.0, false, 0.0), s.shown()), (None, 0.0), "au repos, rien ne se passe");
        s.enter();
        assert_eq!(s.step(0.016, 1.0, false, 0.0), Some(true));
        assert_eq!((s.step(0.016, 1.0, false, 0.1), s.shown()), (None, 0.0), "on attend la fenêtre");
        for _ in 0..40 {
            assert_eq!(s.step(0.016, 1.0, true, 0.2), None);
        }
        assert_eq!(s.shown(), 1.0);
        s.open = false;
        assert_eq!(s.step(0.016, 1.0, true, 9.0), None, "la fenêtre garde sa taille pendant l'animation");
        let orders: Vec<_> = (0..60).filter_map(|_| s.step(0.016, 1.0, true, 9.0)).collect();
        assert_eq!((orders, s.shown(), s.window), (vec![false], 0.0, false));
    }
    #[test]
    fn sans_animation_ni_reponse_de_windows() {
        let mut s = Scene::new();
        s.enter();
        s.step(0.016, 0.0, false, 0.0);
        s.step(0.016, 0.0, false, 0.5);
        assert_eq!(s.shown(), 1.0, "la vue s'ouvre même si Windows ne répond pas");
        s.drop();
        assert_eq!(s.step(0.016, 0.0, true, 1.0), Some(false));
    }
    #[test]
    fn texte_lisible_sur_toutes_les_pochettes() {
        let l = |c: Color32| { let r = egui::Rgba::from(c); 0.2126 * r.r() + 0.7152 * r.g() + 0.0722 * r.b() };
        let ratio = |a: Color32, b: Color32| { let (x, y) = (l(a), l(b)); (x.max(y) + 0.05) / (x.min(y) + 0.05) };
        for t in crate::theme::presets() {
            for i in 0..48 {
                for (s, v) in [(0.0, 0.0), (0.0, 1.0), (0.5, 0.5), (1.0, 0.2), (1.0, 1.0)] {
                    let (a, _) = backdrop(&t, Hsva::new(i as f32 / 48.0, s, v, 1.0).into());
                    assert!(ratio(t.text.0, a) >= 7.0, "{} : titre {:.1}", t.name, ratio(t.text.0, a));
                    assert!(ratio(soft(&t), a) >= 4.5, "{} : artiste {:.1}", t.name, ratio(soft(&t), a));
                    // En bas, les trois vagues se superposent sous « Ensuite » et les durées.
                    let tint: Color32 = Hsva::new(i as f32 / 48.0, s, v, 1.0).into();
                    let (a, b) = backdrop(&t, tint);
                    // Part de chaque vague à la hauteur des durées, puis de « Ensuite ».
                    for part in [[0.70, 0.85, 0.0], [0.48, 0.55, 0.71]] {
                        let c = (0..3).fold(mix(a, b, 0.5), |c, k| glass::over(c, crest(&t, tint).gamma_multiply(foam(&t)[k] * part[k])));
                        let (big, small) = (ratio(t.text.0, c), ratio(soft(&t), c));
                        assert!(big >= 6.0 && small >= 4.5, "{} : sur les vagues {big:.1} {small:.1}", t.name);
                    }
                }
            }
        }
    }
    #[test]
    fn le_ruban_glisse_du_bon_cote() {
        let t = |n: &str| Some(Track { uri: n.into(), ..Default::default() });
        let mut s = Strip::default();
        s.show(&t("a"), true);
        assert!(!s.step(0.016, 1.0), "à l'ouverture, rien ne bouge");
        for (name, back) in [("b", false), ("a", true)] {
            s.show(&t(name), back);
            s.step(0.001, 1.0);
            let d = s.n as f32 - s.at;
            assert!(if back { d < -0.9 } else { d > 0.9 }, "{name} entre par le bon côté");
            assert_eq!(s.slides.len(), 2, "l'ancien sort en même temps");
            let (mut last, mut frames) = (d.abs(), 0);
            while s.step(0.016, 1.0) {
                let d = (s.n as f32 - s.at).abs();
                assert!(d <= last, "sans rebond");
                (last, frames) = (d, frames + 1);
            }
            assert!((30..90).contains(&frames), "{frames} images");
            assert_eq!(s.slides.len(), 1);
        }
        // Rafale : un seul mouvement, jamais trop loin derrière, et le dernier titre au centre.
        for i in 0..12 {
            s.show(&t(&format!("r{i}")), false);
            let before = s.at;
            s.step(0.016, 1.0);
            assert!(s.at > before && s.n as f32 - s.at <= Strip::LAG && s.slides.len() <= 3);
        }
        while s.step(0.016, 1.0) {}
        assert_eq!((s.slides.len(), s.slides[0].track.clone().unwrap().uri.as_str()), (1, "r11"));
        s.show(&t("z"), true);
        assert!(!s.step(0.016, 0.0), "animations coupées : tout de suite en place");
    }
    #[test]
    fn rien_ne_deborde_de_l_ecran() {
        for (w, h) in [(1280.0, 720.0), (1920.0, 1080.0), (3440.0, 1440.0), (1080.0, 1920.0), (2560.0, 1600.0)] {
            let all = Rect::from_min_size(pos2(0.0, 0.0), vec2(w, h));
            let u = unit(all);
            for v in [0.0, 1.0] {
            let (img, text) = place(all, u, vec2((w * 0.44).min(820.0 * u), 220.0 * u), v);
            assert!(img.left() - img.width() * OUT * v > all.left() + 8.0, "{w}x{h} : le vinyle sort de l'écran");
            assert!(all.contains_rect(img) && all.contains_rect(text) && !img.intersects(text), "{w}x{h}");
            assert!(img.bottom() < h - 148.0 * u, "{w}x{h} : la pochette touche la vague");
            let side = place_words(all, u, Vec2::ZERO, v).0.width();
            let (img, text, words) = place_words(all, u, vec2(side, 150.0 * u), v);
            assert!(img.left() - img.width() * OUT * v > all.left() + 8.0, "{w}x{h} : le vinyle sort de l'écran avec les paroles");
            assert!(all.contains_rect(img) && all.contains_rect(text) && all.contains_rect(words), "{w}x{h} avec paroles");
            assert!(!words.intersects(img) && !words.intersects(text) && text.top() > img.bottom() && text.bottom() < h - 160.0 * u && words.width() > 300.0 * u, "{w}x{h} avec paroles");
            }
        }
    }
}
