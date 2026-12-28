//! L'îlot : le mini-lecteur, une capsule noire posée au bord de l'écran.
//!
//! Il a trois tailles. Au repos, une capsule fine ; à chaque nouveau titre, une annonce de quelques
//! secondes ; sous la souris, une carte avec la pochette et les commandes. La fenêtre, transparente, a
//! toujours la taille de la carte : seul le dessin grandit, sans jamais redimensionner de fenêtre. Une
//! région de Windows laisse passer les clics autour de la capsule. Pendant un jeu en plein écran, elle
//! s'enfonce dans le bord : il n'en reste qu'une languette.
use super::*;
use crate::app::App;
use crate::config::{Capsule, Look};
use eframe::egui::{Pos2, ViewportBuilder, ViewportId};
use std::time::Instant;

pub const TITLE: &str = "Waves - mini-lecteur";
/// Tailles d'origine, avant l'échelle choisie dans Paramètres.
const REST: Vec2 = vec2(216.0, 36.0);
const NEWS: Vec2 = vec2(300.0, 60.0);
const OPEN: Vec2 = vec2(420.0, 160.0);
/// Pendant un jeu ; seule la moitié dépasse du bord.
const TUCK: Vec2 = vec2(112.0, 36.0);
/// Distance au bord de l'écran.
const GAP: f32 = 8.0;
/// La carte, l'ombre, le rebond, et la place des bulles d'aide.
const WINDOW: Vec2 = vec2(OPEN.x + 40.0, OPEN.y + GAP + 44.0);
/// Lâché à moins de cette distance du milieu, l'îlot s'y range.
const CENTER: f32 = 90.0;
const NEWS_SECONDS: f32 = 2.8;

/// Échelle choisie dans Paramètres.
pub fn unit(app: &App) -> f32 {
    f32::from(app.cfg.capsule.scale.clamp(70, 170)) / 100.0
}
/// Taille au repos, selon ce que la capsule montre.
fn rest(c: &Capsule) -> Vec2 {
    let w = match (c.title, c.cover, c.bars) {
        (true, ..) => f32::from(c.width.clamp(140, 360)),
        (_, true, true) => 82.0,
        (_, true, _) => 44.0,
        _ => 54.0,
    };
    vec2(w, REST.y)
}
fn news(rest: Vec2) -> Vec2 {
    vec2(NEWS.x.max(rest.x + 30.0), NEWS.y)
}

/// Une valeur au bout d'un ressort : elle dépasse un peu sa cible, puis s'y pose.
#[derive(Clone, Copy)]
struct Spring {
    x: f32,
    v: f32,
}
impl Spring {
    fn step(&mut self, to: f32, dt: f32, speed: f32) {
        if speed <= 0.0 {
            (self.x, self.v) = (to, 0.0);
            return;
        }
        let w = std::f32::consts::TAU / (0.40 * speed);
        let n = (dt * 480.0 / speed.min(1.0)).ceil().max(1.0);
        let h = dt / n;
        for _ in 0..n as u32 {
            self.v += (w * w * (to - self.x) - 2.0 * 0.76 * w * self.v) * h;
            self.x += self.v * h;
        }
        if (to - self.x).abs() < 0.2 && self.v.abs() < 6.0 {
            (self.x, self.v) = (to, 0.0);
        }
    }
    /// Sans rebond, pour une valeur entre 0 et 1.
    fn glide(&mut self, to: f32, dt: f32, speed: f32) {
        self.x += (to - self.x) * if speed <= 0.0 { 1.0 } else { 1.0 - (-dt * 11.0 / speed).exp() };
        if (to - self.x).abs() < 0.004 {
            self.x = to;
        }
    }
}

/// Endroit où l'îlot est rangé : le long du bord haut ou bas d'un écran. En pixels réels.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
struct Spot {
    x: f32,
    bottom: bool,
    /// Gauche, haut, droite, bas de l'écran, sans la barre des tâches.
    area: [f32; 4],
}
impl Spot {
    /// Le bord le plus proche de `p` ; le milieu attire.
    fn near(p: Option<Pos2>, area: [f32; 4], ppp: f32) -> Self {
        let [l, t, r, b] = area;
        let mid = (l + r) / 2.0;
        let Some(p) = p else { return Self { x: mid, bottom: false, area } };
        let half = ((OPEN.x / 2.0 + GAP) * ppp).min((r - l) / 2.0);
        let x = if (p.x - mid).abs() < CENTER * ppp { mid } else { p.x.clamp(l + half, r - half) };
        Self { x, bottom: p.y > (t + b) / 2.0, area }
    }
    /// Coin de la fenêtre.
    fn window(&self, ppp: f32) -> Pos2 {
        let [_, t, _, b] = self.area;
        pos2(self.x - WINDOW.x * ppp / 2.0, if self.bottom { b - WINDOW.y * ppp } else { t }).round()
    }
    /// Centre de la capsule au repos : c'est lui qu'on retient.
    fn pill(&self, ppp: f32) -> [f32; 2] {
        let [_, t, _, b] = self.area;
        let y = (GAP + REST.y / 2.0) * ppp;
        [self.x, if self.bottom { b - y } else { t + y }]
    }
}
/// Le dessin dans la fenêtre : il grandit depuis le bord où il est posé.
/// `sink` : 0, posé ; 1, à moitié rentré dans le bord.
fn shape(size: Vec2, bottom: bool, sink: f32) -> Rect {
    let down = sink * (GAP + TUCK.y / 2.0);
    let y = if bottom { WINDOW.y - GAP - size.y + down } else { GAP - down };
    Rect::from_min_size(pos2((WINDOW.x - size.x) / 2.0, y), size)
}
/// Le même, à l'échelle.
fn scaled(size: Vec2, bottom: bool, sink: f32, u: f32) -> Rect {
    shape(size, bottom, sink) * u
}
pub fn radius(h: f32) -> f32 {
    (h / 2.0).clamp(0.0, 34.0)
}
/// Taille de la pochette selon la hauteur : elle grandit avec l'îlot, sans saut.
fn cover_size(h: f32) -> f32 {
    let (a, b, c) = ((REST.y, 24.0), (NEWS.y, 42.0), (OPEN.y, 124.0));
    let on = |p: (f32, f32), q: (f32, f32)| egui::remap(h, p.0..=q.0, p.1..=q.1);
    if h < b.0 { on(a, b).max(12.0) } else { on(b, c) }
}
fn between(v: f32, from: f32, to: f32) -> f32 {
    let t = ((v - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

pub struct Island {
    /// Échelle, et taille au repos.
    u: f32,
    rest: Vec2,
    w: Spring,
    h: Spring,
    sink: Spring,
    /// Une app est en plein écran sur cet écran ; sa fenêtre, et le dernier regard.
    tucked: bool,
    game: isize,
    looked: Option<Instant>,
    open: bool,
    /// Depuis quand la souris demande l'inverse de `open`.
    asked: Option<Instant>,
    seen: Option<String>,
    news: Option<Instant>,
    spot: Spot,
    /// Coin de la fenêtre, en pixels réels ; il glisse vers `spot`.
    at: Pos2,
    sent: Option<(Pos2, u32)>,
    /// Choix d'une playlist pour le titre en cours : défilement de la liste.
    picking: Option<f32>,
    grab: Option<Vec2>,
    region: Option<(u8, bool, u32)>,
}
impl Default for Island {
    fn default() -> Self {
        let s = |x| Spring { x, v: 0.0 };
        Self { u: 1.0, rest: REST, w: s(REST.x), h: s(REST.y), sink: s(0.0), tucked: false, game: 0, looked: None, open: false, asked: None, seen: None, news: None, spot: Spot::default(), at: Pos2::ZERO, sent: None, picking: None, grab: None, region: None }
    }
}
impl Island {
    fn shape(&self) -> Rect {
        scaled(vec2(self.w.x, self.h.x.max(20.0)), self.spot.bottom, self.sink.x, self.u)
    }
    /// Rentré dans le bord pour un jeu, ou ouvert sous la souris : pas le moment d'annoncer.
    pub fn away(&self) -> bool {
        self.tucked || self.open
    }
    /// Place du dessin sur l'écran, en pixels réels.
    pub fn on_screen(&self, ppp: f32) -> Rect {
        (self.shape() * ppp).translate(self.at.to_vec2())
    }
    /// Un petit délai évite de s'ouvrir quand la souris ne fait que passer, et de se fermer au moindre écart.
    fn follow_mouse(&mut self, ctx: &egui::Context) {
        let (inside, down, pressed) = ctx.input(|i| (i.pointer.hover_pos().is_some_and(|p| self.shape().contains(p)), i.pointer.any_down(), i.pointer.any_pressed()));
        #[cfg(feature = "capture")]
        let inside = if std::env::var_os("WAVES_SOURIS").is_some() { let ppp = ctx.pixels_per_point(); cursor().is_some_and(|c| self.on_screen(ppp).contains(c)) } else { inside };
        if self.grab.is_some() || (down && self.open) || inside == self.open {
            self.asked = None;
            return;
        }
        // En jeu, la souris passe souvent par le bord : il faut s'y arrêter vraiment.
        let wait = if inside { if self.tucked { 0.7 } else { 0.09 } } else { 0.32 } - self.asked.get_or_insert_with(Instant::now).elapsed().as_secs_f32();
        if wait <= 0.0 || (inside && pressed && !self.tucked) {
            (self.open, self.asked) = (inside, None);
        } else {
            ctx.request_repaint_after_secs(wait);
        }
    }
}

/// Prépare une ouverture : l'îlot repart au repos, à sa place. Rend le coin de la fenêtre, en points.
pub fn prepare(app: &mut App, ctx: &egui::Context) -> Pos2 {
    let ppp = ctx.pixels_per_point();
    let spot = spot(app, ppp);
    let (u, rest) = (unit(app), rest(&app.cfg.capsule));
    app.island = Island { u, rest, w: Spring { x: rest.x, v: 0.0 }, spot, at: spot.window(ppp * u), seen: Some(playing(app)), ..Default::default() };
    app.island.at / ppp
}
fn playing(app: &App) -> String {
    app.now.track.as_ref().map(|t| t.uri.clone()).unwrap_or_default()
}
fn spot(app: &App, ppp: f32) -> Spot {
    let ppp = ppp * unit(app);
    let p = app.cfg.island_at.map(|[x, y]| pos2(x, y));
    // Un écran débranché : l'îlot revient en haut de celui de la grande fenêtre.
    let whole = app.island.tucked;
    match p.and_then(|p| area(Some(p), 0, whole)) {
        Some(a) => Spot::near(p, a, ppp),
        None => Spot::near(None, area(None, app.hwnd, whole).unwrap_or([0.0, 0.0, 1920.0, 1040.0]), ppp),
    }
}
#[cfg(windows)]
fn area(p: Option<Pos2>, hwnd: isize, whole: bool) -> Option<[f32; 4]> {
    use windows_sys::Win32::{Foundation::POINT, Graphics::Gdi::*};
    // SAFETY : la structure est faite d'entiers et sa taille est donnée ; une fenêtre inconnue rend l'écran principal.
    unsafe {
        let m = match p {
            Some(p) => MonitorFromPoint(POINT { x: p.x as i32, y: p.y as i32 }, MONITOR_DEFAULTTONULL),
            None => MonitorFromWindow(hwnd as _, MONITOR_DEFAULTTOPRIMARY),
        };
        let mut i: MONITORINFO = std::mem::zeroed();
        i.cbSize = size_of::<MONITORINFO>() as u32;
        // Un jeu recouvre aussi la barre des tâches.
        let r = if whole { &raw const i.rcMonitor } else { &raw const i.rcWork };
        (!m.is_null() && GetMonitorInfoW(m, &mut i) != 0).then(|| { let r = r.read(); [r.left, r.top, r.right, r.bottom].map(|v| v as f32) })
    }
}
#[cfg(not(windows))]
fn area(_: Option<Pos2>, _: isize, _: bool) -> Option<[f32; 4]> {
    None
}
/// La souris sur l'écran. Dans la fenêtre, sa place changerait à mesure qu'on déplace la fenêtre.
#[cfg(windows)]
fn cursor() -> Option<Pos2> {
    #[cfg(feature = "capture")]
    if let Some(p) = std::env::var_os("WAVES_SOURIS") {
        let t = std::fs::read_to_string(p).ok()?;
        let mut n = t.split_whitespace().filter_map(|v| v.parse().ok());
        return Some(pos2(n.next()?, n.next()?));
    }
    let mut p = windows_sys::Win32::Foundation::POINT { x: 0, y: 0 };
    // SAFETY : `p` vit pendant l'appel.
    (unsafe { windows_sys::Win32::UI::WindowsAndMessaging::GetCursorPos(&mut p) } != 0).then_some(pos2(p.x as f32, p.y as f32))
}
#[cfg(not(windows))]
fn cursor() -> Option<Pos2> {
    None
}
/// Fenêtre en plein écran là où est l'îlot, 0 s'il n'y en a pas. `before` : celle du dernier regard, qui
/// compte encore quand l'utilisateur va sur un autre écran.
#[cfg(windows)]
fn game(at: Pos2, before: isize) -> isize {
    use windows_sys::Win32::{Foundation::*, Graphics::Gdi::*};
    // SAFETY : une fenêtre disparue rend un écran vide, jamais une erreur.
    unsafe {
        let here = MonitorFromPoint(POINT { x: at.x as i32, y: at.y as i32 }, MONITOR_DEFAULTTONEAREST);
        let covers = |w: HWND| crate::games::fills(w as isize) && MonitorFromWindow(w, MONITOR_DEFAULTTONEAREST) == here;
        let front = crate::games::foreground() as HWND;
        if covers(front) {
            front as isize
        } else if !front.is_null() && MonitorFromWindow(front, MONITOR_DEFAULTTONEAREST) != here && covers(before as _) {
            before
        } else {
            0
        }
    }
}
#[cfg(not(windows))]
fn game(_: Pos2, _: isize) -> isize {
    0
}
#[cfg(windows)]
fn move_to(hwnd: isize, p: Pos2) {
    use windows_sys::Win32::UI::WindowsAndMessaging::*;
    // SAFETY : appel sans pointeur, sur une fenêtre à nous.
    unsafe { SetWindowPos(hwnd as _, std::ptr::null_mut(), p.x as i32, p.y as i32, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE) };
}
#[cfg(not(windows))]
fn move_to(_: isize, _: Pos2) {}
/// Partie de la fenêtre qui existe pour la souris, en pixels réels. Autour, les clics vont à l'app dessous.
#[cfg(windows)]
fn set_region(hwnd: isize, r: Rect) {
    use windows_sys::Win32::Graphics::Gdi::*;
    // SAFETY : la région appartient à Windows dès que l'appel réussit ; sinon on la rend.
    unsafe {
        let g = CreateRectRgn(r.left() as i32, r.top() as i32, r.right().ceil() as i32, r.bottom().ceil() as i32);
        if SetWindowRgn(hwnd as _, g, 1) == 0 {
            DeleteObject(g as _);
        }
    }
}
#[cfg(not(windows))]
fn set_region(_: isize, _: Rect) {}

pub fn show(app: &mut App, ctx: &egui::Context) {
    let start = match app.mini_start {
        Some(p) => p,
        None => prepare(app, ctx),
    };
    app.mini_start = Some(start);
    let window = ViewportBuilder::default()
        .with_title(TITLE)
        .with_inner_size(WINDOW * unit(app))
        .with_position(start)
        .with_transparent(true)
        .with_has_shadow(false)
        .with_resizable(false)
        .with_decorations(false)
        .with_always_on_top()
        .with_taskbar(false)
        // Il ne prend pas le clavier à la fenêtre où l'utilisateur continue d'écrire.
        .with_active(false)
        .with_visible(app.mini_frames > 0);
    ctx.show_viewport_immediate(ViewportId::from_hash_of("mini-lecteur"), window, |ui, _| {
        let ctx = ui.ctx().clone();
        app.mini_ready = mini::reveal(TITLE, false, &mut app.mini_frames);
        if !app.mini_ready {
            ctx.request_repaint();
        }
        if ctx.input(|i| i.viewport().close_requested()) {
            app.acts.push(Action::MiniClose);
        }
        #[cfg(feature = "capture")]
        if let Some(p) = std::env::var_os("WAVES_TRACE") {
            let events = ui.input(|i| if i.events.is_empty() { String::new() } else { format!("  mini recoit {:?}\n", i.events) });
            let s = app.island.on_screen(ctx.pixels_per_point());
            use std::io::Write;
            let _ = std::fs::OpenOptions::new().create(true).append(true).open(p).and_then(|mut f| write!(f, "{events}ilot {:.0},{:.0} {:.0}x{:.0} ouvert={}\n", s.left(), s.top(), s.width(), s.height(), app.island.open));
        }
        advance(app, &ctx);
        draw(app, ui);
    });
}

/// Fait avancer la taille, la place et la zone sensible à la souris.
fn advance(app: &mut App, ctx: &egui::Context) {
    let (ppp, speed) = (ctx.pixels_per_point(), app.th.animation);
    let dt = ctx.input(|i| i.stable_dt).min(0.05);
    let uri = playing(app);
    let busy = app.fete.is_some() || app.problem().is_some() || app.volume_seen.is_some_and(|t| t.elapsed().as_millis() < 900);
    // Un jeu en plein écran ? Le regard ne coûte presque rien, deux fois par seconde.
    let tuck = app.cfg.tuck;
    let (u, rest, tell) = (unit(app), rest(&app.cfg.capsule), app.cfg.capsule.news);
    let i = &mut app.island;
    (i.u, i.rest) = (u, rest);
    let news_size = news(rest);
    if i.looked.is_none_or(|t| t.elapsed().as_millis() > 450) {
        i.looked = Some(Instant::now());
        i.game = if tuck { game(i.on_screen(ppp).center(), i.game) } else { 0 };
        if i.tucked != (i.game != 0) {
            i.tucked = i.game != 0;
            // Le jeu qui s'ouvre passe devant tout : la languette se remet au premier plan.
            mini::raise(TITLE);
        }
    }
    ctx.request_repaint_after_secs(0.5);
    let here = if app.island.grab.is_none() { Some(spot(app, ppp)) } else { None };
    let i = &mut app.island;
    if i.seen.as_ref() != Some(&uri) {
        i.news = (tell && i.seen.is_some()).then(Instant::now);
        i.seen = Some(uri);
        fx::start(ctx, fx::key("ilot-titre"), 0);
    }
    i.follow_mouse(ctx);

    let news = i.news.map_or(0.0, |t| NEWS_SECONDS - t.elapsed().as_secs_f32());
    if news > 0.0 {
        ctx.request_repaint_after_secs(news);
    }
    if busy {
        ctx.request_repaint_after_secs(0.25);
    }
    // En jeu, pas d'annonce : la languette reste discrète.
    if !i.open {
        i.picking = None;
    }
    let to = if i.open { OPEN } else if i.tucked { TUCK } else if news > 0.0 || busy { news_size } else { rest };
    let down = f32::from(i.tucked && !i.open);
    i.w.step(to.x, dt, speed);
    i.h.step(to.y, dt, speed);
    i.sink.glide(down, dt, speed);
    if (i.w.x, i.h.x, i.sink.x) != (to.x, to.y, down) {
        ctx.request_repaint();
    }

    // Déplacement : suit la souris, puis se range contre le bord le plus proche.
    if let Some(g) = i.grab {
        if ctx.input(|i| i.pointer.primary_down()) {
            if let Some(c) = cursor() {
                i.at = (c - g).round();
            }
        } else {
            i.grab = None;
            let center = i.on_screen(ppp).center();
            let p = cursor().unwrap_or(center);
            if let Some(a) = area(Some(p), 0, false) {
                let new = Spot::near(Some(pos2(center.x, p.y)), a, ppp * u);
                // En changeant de bord, le dessin change de place dans la fenêtre, pas sur l'écran.
                let old = i.shape().top();
                i.spot = new;
                i.at.y += (old - i.shape().top()) * ppp;
                app.cfg.island_at = Some(new.pill(ppp * u));
                app.cfg.save();
            }
        }
        ctx.request_repaint();
    } else if let Some(s) = here {
        i.spot = s;
        let goal = s.window(ppp * u);
        let d = goal - i.at;
        if d.length() > 1.0 && speed > 0.0 {
            i.at += d * (1.0 - (-dt * 13.0 / speed).exp());
            ctx.request_repaint();
        } else {
            i.at = goal;
        }
    }

    let hwnd = mini::find(TITLE);
    if hwnd == 0 {
        return;
    }
    let i = &mut app.island;
    let sent = Some((i.at.round(), (ppp * u).to_bits()));
    if i.sent != sent {
        move_to(hwnd, i.at.round());
        i.sent = sent;
    }
    // La zone ne change qu'au début et à la fin d'un mouvement : Windows redessine à chaque fois.
    let level = |h: f32| if h > NEWS.y + 3.0 { 2 } else if h > REST.y + 0.6 { 1 } else { 0u8 };
    // 3 : la languette, une fois rentrée.
    let size = if i.sink.x == 1.0 && i.w.x == TUCK.x { 3 } else { level(i.h.x).max(level(to.y)).max(u8::from((i.w.x - to.x).abs() > 1.0)) };
    let region = Some((size, i.spot.bottom, (ppp * u * (1000.0 + rest.x)).to_bits()));
    if i.region != region {
        let r = match size {
            3 => scaled(TUCK, i.spot.bottom, 1.0, u).expand(2.0),
            0 => scaled(rest, i.spot.bottom, 0.0, u).expand(3.0),
            1 => scaled(news_size, i.spot.bottom, 0.0, u).expand(8.0),
            _ => Rect::from_min_size(Pos2::ZERO, WINDOW * u),
        };
        // Sans le bord : Windows y trace une ligne claire d'un pixel.
        // La languette touche le bord : elle ne peut pas s'en passer.
        let edge = if size == 3 { 0.0 } else { 2.0 };
        set_region(hwnd, r.intersect(Rect::from_min_size(Pos2::ZERO, WINDOW * u).shrink(edge)) * ppp);
        i.region = region;
    }
}

/// Le fond : la capsule elle-même, avant son contenu.
fn body(app: &App, ui: &Ui, s: Rect, u: f32) {
    let h = s.height() / u;
    let rad = CornerRadius::same((radius(h) * u) as u8);
    let (p, bg) = (ui.painter(), ground(app, ui.ctx()));
    let lift = between(h, NEWS.y, OPEN.y);
    if lift > 0.0 {
        p.add(egui::Shadow { offset: [0, 4], blur: 14, spread: 0, color: Color32::from_black_alpha((90.0 * lift) as u8) }.as_shape(s, rad));
    }
    // Ouverte, il y a de quoi lire : elle devient presque pleine.
    let full = f32::from(app.cfg.capsule.opacity.clamp(40, 100)) / 100.0;
    p.rect(s, rad, bg.gamma_multiply(egui::lerp(full..=full.max(0.95), between(h, REST.y, NEWS.y))), Stroke::new(1.0, edge(bg).gamma_multiply(full.max(0.6))), StrokeKind::Inside);
}
fn draw(app: &mut App, ui: &mut Ui) {
    let (s, u) = (app.island.shape(), app.island.u);
    body(app, ui, s, u);

    // Le fond sert à déplacer l'îlot ; les boutons, posés après, passent devant.
    let back = ui.interact(s, ui.scope_id().with("fond"), Sense::click_and_drag());
    if back.drag_started_by(egui::PointerButton::Primary) {
        app.island.grab = cursor().map(|c| c - app.island.at);
    }
    if back.double_clicked() {
        app.acts.push(Action::ShowWindow);
    }
    match &mut app.island.picking {
        // Le choix d'une playlist défile à la molette ; sinon, elle règle le volume.
        Some(y) => *y -= ui.input(|i| i.smooth_scroll_delta().y),
        None => player::wheel(app, ui),
    }
    ui.set_clip_rect(ui.max_rect());
    content(app, ui, s, u, true);
}

fn light(c: Color32) -> f32 {
    let c = egui::Rgba::from(c);
    0.2126 * c.r() + 0.7152 * c.g() + 0.0722 * c.b()
}
/// Couleur de la capsule. Elle passe en douceur d'un titre à l'autre.
pub fn ground(app: &App, ctx: &egui::Context) -> Color32 {
    let c = match app.cfg.capsule.look {
        Look::Black => return Color32::BLACK,
        Look::Theme => app.th.card.0,
        Look::Own => app.cfg.capsule.color.0,
        Look::Cover => {
            let art = app.now.track.as_ref().map(|t| &t.cover);
            let tint = art.and_then(|c| [&c.small, &c.large].into_iter().flatten().find_map(|u| app.images.tint(u)));
            tint.map_or(Color32::BLACK, |c| {
                let h = egui::ecolor::Hsva::from(c);
                egui::ecolor::Hsva::new(h.h, h.s.min(0.85), h.v.clamp(0.03, 0.085), 1.0).into()
            })
        }
    };
    let slow = |n: &str, v: u8| ctx.animate_value_with_time(egui::Id::unique(("fond-capsule", n)), f32::from(v), 0.5 * app.th.animation) as u8;
    Color32::from_rgb(slow("r", c.r()), slow("g", c.g()), slow("b", c.b()))
}
pub fn edge(bg: Color32) -> Color32 {
    mix(bg, ink(bg), 0.16)
}
fn ink(bg: Color32) -> Color32 {
    let c = Theme::on(bg);
    if c == Color32::WHITE { Color32::from_rgb(0xf7, 0xf7, 0xf9) } else { c }
}
/// Les couleurs du thème, adaptées à celle de la capsule pour que tout reste lisible.
fn palette(th: &Theme, bg: Color32) -> Theme {
    let (mut t, text) = (th.clone(), ink(bg));
    for (slot, k) in [(&mut t.bg, 0.0), (&mut t.card, 0.05), (&mut t.hover, 0.17), (&mut t.selected, 0.25), (&mut t.line, 0.18), (&mut t.text, 1.0), (&mut t.text_dim, 0.68)] {
        slot.0 = mix(bg, text, k);
    }
    for c in [&mut t.primary, &mut t.secondary, &mut t.alternate, &mut t.error] {
        c.0 = visible(c.0, bg);
    }
    t
}
/// Éloigne une couleur de celle du fond, jusqu'à ce qu'elle se voie.
fn visible(mut c: Color32, bg: Color32) -> Color32 {
    let (b, text) = (light(bg), ink(bg));
    for _ in 0..24 {
        let l = light(c);
        if (l.max(b) + 0.05) / (l.min(b) + 0.05) >= 5.0 {
            break;
        }
        c = mix(c, text, 0.12);
    }
    c
}

/// Petites barres qui dansent pendant la lecture et se posent en pause.
fn bars(ui: &Ui, r: Rect, color: Color32, playing: bool, speed: f32, fps: f32) {
    let on = ui.ctx().animate_bool_with_time(ui.scope_id().with("barres"), playing, 0.3 * speed);
    let t = ui.input(|i| i.time) as f32;
    let moving = playing && speed > 0.0;
    let step = r.width() / 5.0;
    for k in 0..5 {
        let f = k as f32;
        // Deux rythmes mêlés par barre : le motif ne se répète pas à l'œil.
        let v = if moving { 0.5 + 0.28 * (t * (5.3 + 1.1 * f) + f * 1.9).sin() + 0.22 * (t * (8.9 - 0.7 * f) + f * 0.8).sin() } else { [0.45, 0.8, 1.0, 0.7, 0.4][k] };
        let h = egui::lerp(3.0..=r.height() * (0.25 + 0.75 * v), on);
        let b = Rect::from_center_size(pos2(r.left() + step * (f + 0.5), r.center().y), vec2(2.6, h));
        ui.painter().rect_filled(b, CornerRadius::same(2), color.gamma_multiply(0.55 + 0.45 * on));
    }
    if moving {
        ui.ctx().request_repaint_after_secs(1.0 / fps);
    }
}

/// Le contenu pour n'importe quelle taille : les trois états se fondent l'un dans l'autre.
/// `u` : échelle. `live` : les boutons répondent.
pub fn content(app: &mut App, ui: &mut Ui, s: Rect, u: f32, live: bool) {
    let bg = ground(app, ui.ctx());
    let th = palette(&app.th, bg);
    let mode = app.cfg.capsule.clone();
    let track = app.now.track.clone();
    let sink = if live { app.island.sink.x } else { 0.0 };
    // Tout est pensé pour l'échelle 1 ; `h` est la hauteur à cette échelle.
    let h = s.height() / u;
    let size = cover_size(h);
    let inset = ((h - size) / 2.0).max(6.0) + 4.0 * between(h, REST.y, REST.y + 1.0).min(1.0 - between(h, NEWS.y, OPEN.y));
    let img = Rect::from_min_size(s.min + vec2(inset.max(if mode.title { 0.0 } else { 10.0 * (1.0 - between(h, REST.y, NEWS.y)) }), (h - size) / 2.0) * u, Vec2::splat(size * u));
    // Cachée au repos si l'utilisateur le veut ; elle revient dès que la capsule grandit.
    let art_on = if mode.cover { 1.0 } else { between(h, REST.y + 2.0, NEWS.y - 4.0) };
    let art = track.as_ref().map(|t| t.cover.clone()).unwrap_or_default();
    // La petite image suffit au repos ; elle sert aussi en attendant la grande.
    let url = if size * u > 50.0 && art.large.as_deref().is_some_and(|u| app.images.get(u).is_some()) { art.large.as_deref() } else { art.small.as_deref().or(art.large.as_deref()) };
    // Un succès prend la place du titre, le temps de l'annonce.
    let won = app.fete.as_ref().filter(|_| live).map(|(w, t)| (super::feats::words(w), t.elapsed().as_secs_f32()));
    let cheer = if won.is_some() { between(h, REST.y + 6.0, NEWS.y - 4.0) * (1.0 - between(h, NEWS.y + 4.0, NEWS.y + 30.0)) } else { 0.0 };
    let art_on = art_on * (1.0 - cheer);
    if let (Some(((_, _, ic, color), t)), true) = (&won, cheer > 0.0) {
        let mut c = ui.new_child(egui::UiBuilder::new().id_salt("medaille").max_rect(s));
        c.multiply_opacity(cheer);
        super::feats::medal(&c, img.center(), size * u * 0.5, *color, ic, if app.th.animation > 0.0 { (t / 0.9).min(1.0) } else { 1.0 });
    }
    // À moitié rentré, la pochette serait coupée : elle s'efface.
    if sink < 0.6 && art_on > 0.0 {
        let mut c = ui.new_child(egui::UiBuilder::new().id_salt("pochette").max_rect(s));
        c.multiply_opacity(art_on * (1.0 - between(sink, 0.1, 0.6)));
        cover(&c, &mut app.images, &th, url, img, false, icon::MUSIC_NOTE);
    }
    let glow = visible(url.and_then(|u| app.images.tint(u)).unwrap_or(th.primary.0), bg);

    let name = track.as_ref().map_or("Rien en lecture", |t| t.name.as_str());
    // La deuxième ligne sert aussi aux messages, invisibles quand la grande fenêtre est cachée.
    let volume = app.volume_seen.filter(|t| t.elapsed().as_millis() < 900).map(|_| format!("Volume {} %", app.now.volume));
    let picking = live && app.island.picking.is_some();
    let (sub, sub_color) = match (app.problem(), volume, app.notice()) {
        (Some(p), ..) => (p.to_owned(), th.error.0),
        _ if picking => ("Ajouter à…".to_owned(), th.text_dim.0),
        (_, Some(v), _) => (v, th.primary.0),
        (_, _, Some(n)) if live && app.island.open => (n.to_owned(), th.primary.0),
        _ => (track.as_ref().map(Track::artist_line).unwrap_or_default(), th.text_dim.0),
    };
    // Un nouveau titre entre par le côté où l'on va.
    let back = ui.data(|d| d.get_temp::<bool>(egui::Id::unique("recule"))).unwrap_or(false);
    let k = fx::progress(ui.ctx(), fx::key("ilot-titre"), 0.4).map_or(1.0, |(k, _)| fx::out(k));
    let shift = vec2(16.0 * u * (1.0 - k) * if back { -1.0 } else { 1.0 }, 0.0);
    let opacity = ui.opacity();
    let child = |ui: &mut Ui, id: &str, a: f32| {
        let mut c = ui.new_child(egui::UiBuilder::new().id_salt(id).max_rect(s));
        c.set_clip_rect(s.intersect(ui.clip_rect()));
        c.set_opacity(opacity * a);
        c
    };
    let font = |v: f32| (v * u * 2.0).round() / 2.0;
    let roll = mode.roll && app.now.playing && app.th.animation > 0.0;

    // Au repos et en annonce.
    let small = 1.0 - between(h, NEWS.y + 4.0, NEWS.y + 34.0);
    if sink > 0.4 {
        // La languette : seulement les barres, dans la moitié qui dépasse.
        let c = child(ui, "languette", between(sink, 0.4, 1.0));
        let y = if app.island.spot.bottom { s.top() + TUCK.y * 0.25 * u } else { s.bottom() - TUCK.y * 0.25 * u };
        bars(&c, Rect::from_center_size(pos2(s.center().x, y), vec2(24.0, 10.0) * u), glow, app.now.playing, app.th.animation, 12.0);
    }
    let small = small * (1.0 - between(sink, 0.1, 0.6));
    if small > 0.0 {
        let grown = between(h, REST.y + 2.0, NEWS.y - 4.0);
        // Sans rien d'autre à montrer, les barres restent.
        let bars_on = if mode.bars || !(mode.title || mode.cover) { 1.0 } else { grown };
        let mut c = child(ui, "capsule", small * bars_on);
        let r = Rect::from_center_size(pos2(s.right() - 27.0 * u, s.center().y), vec2(22.0, 16.0 + 6.0 * between(h, REST.y, NEWS.y)) * u);
        if bars_on > 0.0 {
            bars(&c, r, glow, app.now.playing, app.th.animation, 24.0);
        }
        let two = between(h, REST.y + 8.0, NEWS.y - 4.0);
        let title_on = if mode.title { 1.0 } else { grown };
        c.set_opacity(opacity * small * k * title_on);
        let left = egui::lerp(s.left() + 16.0 * u..=img.right() + 10.0 * u, art_on.max(cheer));
        // Le nom du succès, puis à nouveau celui du titre.
        let (name, sub, sub_color) = match &won { Some(((n, d, _, c), _)) if cheer > 0.5 => (n.as_str(), d.trim_start_matches("Succès · ").to_owned(), visible(*c, bg)), _ => (name, sub.clone(), sub_color) };
        let right = egui::lerp(s.right() - 14.0 * u..=r.left() - 10.0 * u, bars_on);
        let at = |y: f32| Rect::from_min_max(pos2(left, s.center().y + (y - 10.0) * u), pos2(right, s.center().y + (y + 10.0) * u)).translate(shift);
        if title_on > 0.0 {
            title(&c, at(-9.0 * two), name, FontId::new(font(12.5 + 1.5 * two), semi()), th.text.0, roll, u);
        }
        c.set_opacity(opacity * small * k * two);
        text(&c, at(10.0), &sub, FontId::proportional(font(12.5)), sub_color);
    }

    // Ouvert.
    let large = between(h, NEWS.y + 24.0, OPEN.y - 24.0);
    if large <= 0.0 {
        return;
    }
    let asked = app.acts.len();
    let mut c = child(ui, "carte", large);
    // Pendant l'ouverture, les lignes s'écartent avec la carte : rien n'est coupé.
    let (x0, x1, row) = (img.right() + 16.0 * u, s.right() - 20.0 * u, |y: f32| s.top() + y * s.height() / OPEN.y);
    let mid = (x0 + x1) / 2.0;
    c.set_opacity(opacity * large * k);
    title(&c, Rect::from_min_max(pos2(x0, row(29.0) - 11.0 * u), pos2(x1 - 26.0 * u, row(29.0) + 11.0 * u)).translate(shift), name, FontId::new(font(16.0), semi()), th.text.0, roll, u);
    text(&c, Rect::from_min_max(pos2(x0, row(48.5) - 9.5 * u), pos2(x1, row(48.5) + 9.5 * u)).translate(shift), &sub, FontId::proportional(font(13.0)), sub_color);
    c.set_opacity(opacity * large);
    let mut put = |ui: &mut Ui, id: &str, at: Pos2, w: f32, f: &mut dyn FnMut(&mut App, &mut Ui)| {
        let mut c = ui.new_child(egui::UiBuilder::new().id_salt(id).max_rect(Rect::from_center_size(at, vec2(w, 44.0) * u)).layout(egui::Layout::left_to_right(egui::Align::Center)));
        c.spacing_mut().item_spacing.x = 8.0 * u;
        f(app, &mut c);
    };
    put(&mut c, "fermer", pos2(x1 - 9.0 * u, row(29.0)), 26.0, &mut |app, ui| {
        if picking {
            if icon_btn(ui, &th, icon::ARROW_LEFT, 26.0 * u, false, "Retour").clicked() {
                app.island.picking = None;
            }
        } else if icon_btn(ui, &th, icon::X, 26.0 * u, false, "Fermer le mini-lecteur, la musique continue").clicked() {
            app.acts.push(Action::MiniClose);
        }
    });
    if picking {
        lists(app, &mut c, &th, Rect::from_min_max(pos2(x0 - 8.0 * u, row(62.0)), pos2(x1 + 8.0 * u, s.bottom() - 10.0 * u)), u);
        if large < 0.6 {
            app.acts.truncate(asked);
        }
        return;
    }
    put(&mut c, "temps", pos2(mid, row(80.0)), (x1 - x0) / u, &mut |app, ui| player::timeline(app, ui, &th, pos2(mid, row(80.0)), x1 - x0 - 84.0 * u, font(11.5), th.text_dim.0, true));
    let y = row(121.0);
    if let Some(t) = track.clone() {
        put(&mut c, "aimer", pos2(x0 + 10.0 * u, y), 28.0, &mut |app, ui| player::heart(app, ui, &th, 28.0 * u, t.clone()));
        put(&mut c, "ajouter", pos2(x0 + 39.0 * u, y), 28.0, &mut |app, ui| {
            if icon_btn(ui, &th, icon::PLUS, 28.0 * u, false, "Ajouter à une playlist").clicked() && live {
                app.island.picking = Some(0.0);
            }
        });
    }
    put(&mut c, "commandes", pos2(mid, y), 130.0, &mut |app, ui| {
        if icon_btn(ui, &th, icon::SKIP_BACK, 36.0 * u, false, "Titre précédent").clicked() {
            app.acts.push(Action::Previous);
        }
        if play_circle(ui, &th, app.now.playing, 42.0 * u).clicked() {
            app.acts.push(Action::Toggle);
        }
        if icon_btn(ui, &th, icon::SKIP_FORWARD, 36.0 * u, false, "Titre suivant").clicked() {
            app.acts.push(Action::Next);
        }
    });
    put(&mut c, "ouvrir", pos2(x1 - 13.0 * u, y), 32.0, &mut |app, ui| {
        if icon_btn(ui, &th, icon::ARROWS_OUT_SIMPLE, 32.0 * u, false, "Ouvrir Waves").clicked() {
            app.acts.push(Action::ShowWindow);
        }
    });
    // Pendant l'ouverture, un bouton à peine visible ne doit pas répondre.
    if !live || large < 0.6 {
        app.acts.truncate(asked);
    }
}
/// La capsule telle qu'elle sera, dans un cadre des Paramètres. `state` : 0 au repos, 1 annonce, 2 ouverte.
pub fn preview(app: &mut App, ui: &mut Ui, r: Rect, state: u8) -> Rect {
    let c = &app.cfg.capsule;
    let rest = rest(c);
    let to = [rest, news(rest), OPEN][state.min(2) as usize];
    // Dans une petite fenêtre, l'aperçu se réduit pour tenir.
    let u = unit(app).min((r.width() - 24.0) / OPEN.x);
    let slide = |n: &str, v: f32| ui.ctx().animate_value_with_time(ui.scope_id().with(n), v, 0.25 * app.th.animation);
    let size = vec2(slide("l", to.x), slide("h", to.y)) * u;
    let s = Rect::from_center_size(r.center(), size);
    let mut u2 = ui.new_child(egui::UiBuilder::new().id_salt("apercu-capsule").max_rect(r));
    u2.set_clip_rect(r.intersect(ui.clip_rect()));
    body(app, &u2, s, u);
    content(app, &mut u2, s, u, false);
    s
}

/// Les playlists où ranger le titre en cours, les dernières utilisées d'abord.
fn lists(app: &mut App, ui: &mut Ui, th: &Theme, r: Rect, z: f32) {
    let high = 28.0 * z;
    let all = app.own_lists();
    // « Retour » vient peut-être de fermer la liste.
    let (Some(track), Some(_)) = (app.now.track.clone(), app.island.picking) else { return };
    let mut u = ui.new_child(egui::UiBuilder::new().id_salt("listes").max_rect(r));
    u.set_clip_rect(r.intersect(ui.clip_rect()));
    if all.is_empty() {
        return text(&u, Rect::from_min_size(r.min + vec2(8.0, 4.0) * z, vec2(r.width(), 24.0 * z)), "Aucune playlist à toi pour l'instant.", FontId::proportional(13.0 * z), th.text_dim.0);
    }
    let end = (all.len() as f32 * high - r.height()).max(0.0);
    let to = app.island.picking.map_or(0.0, |y| y.clamp(0.0, end));
    app.island.picking = Some(to);
    let y = fx::glide(u.ctx(), egui::Id::unique("listes-ilot"), to, 18.0);
    for (i, (id, name, art)) in all.into_iter().enumerate() {
        let row = Rect::from_min_size(pos2(r.left(), r.top() + i as f32 * high - y), vec2(r.width(), high));
        if !row.intersects(r) {
            continue;
        }
        let hit = u.interact(row.intersect(r), u.scope_id().with(("liste", i)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
        u.painter().rect_filled(row.shrink2(vec2(0.0, 1.0)), 7, th.hover.0.gamma_multiply(hover_t(&u, &hit)));
        cover(&u, &mut app.images, th, art.as_deref(), Rect::from_center_size(pos2(row.left() + 19.0 * z, row.center().y), Vec2::splat(20.0 * z)), false, icon::PLAYLIST);
        text(&u, Rect::from_min_max(pos2(row.left() + 38.0 * z, row.top()), pos2(row.right() - 8.0 * z, row.bottom())), &name, FontId::new(13.0 * z, semi()), th.text.0);
        label_for(&hit, &name);
        if hit.clicked() {
            app.acts.push(Action::AddTo { playlist: id, name, uris: vec![track.uri.clone()] });
            app.island.picking = None;
        }
    }
    // Les lignes s'effacent au bord quand il en reste.
    for (more, a, b) in [(y > 1.0, r.top(), r.top() + 12.0), (y < end - 1.0, r.bottom(), r.bottom() - 16.0)] {
        if more {
            let mut m = egui::Mesh::default();
            for (y, c) in [(a, th.bg.0), (b, Color32::TRANSPARENT)] {
                m.colored_vertex(pos2(r.left(), y), c);
                m.colored_vertex(pos2(r.right(), y), c);
            }
            m.add_triangle(0, 1, 2);
            m.add_triangle(1, 2, 3);
            u.painter().add(m);
        }
    }
}
/// Un titre trop long défile : une pause pour lire le début, puis il passe en boucle.
fn title(ui: &Ui, r: Rect, name: &str, font: FontId, color: Color32, roll: bool, u: f32) {
    const PAUSE: f64 = 2.2;
    let g = ui.painter().layout_no_wrap(name.into(), font.clone(), color);
    let id = ui.scope_id().with("defile");
    let now = ui.input(|i| i.time);
    let (_, since) = ui.data(|d| d.get_temp::<(String, f64)>(id)).filter(|(t, _)| t == name).unwrap_or_else(|| {
        ui.data_mut(|d| d.insert_temp(id, (name.to_owned(), now)));
        (String::new(), now)
    });
    if !roll || g.size().x <= r.width() {
        return text(ui, r, name, font, color);
    }
    let loop_w = g.size().x + 36.0 * u;
    let (pace, y) = (f64::from(26.0 * u), r.center().y - g.size().y / 2.0);
    let turn = PAUSE + f64::from(loop_w) / pace;
    let x = (((now - since) % turn - PAUSE).max(0.0) * pace) as f32;
    let p = ui.painter().with_clip_rect(r.intersect(ui.clip_rect()));
    for shift in [0.0, loop_w] {
        p.galley(pos2(r.left() - x + shift, y), g.clone(), color);
    }
    ui.ctx().request_repaint_after_secs(1.0 / 30.0);
}
/// Comme `line`, sans bulle d'aide : elle gênerait le déplacement et cacherait l'îlot.
fn text(ui: &Ui, r: Rect, text: &str, font: FontId, color: Color32) {
    let mut job = egui::text::LayoutJob::simple_singleline(text.into(), font, color);
    job.wrap = egui::text::TextWrapping::truncate_at_width(r.width().max(0.0));
    let g = ui.painter().layout_job(job);
    ui.painter().galley(pos2(r.left(), r.center().y - g.size().y / 2.0), g, color);
}

#[cfg(test)]
mod tests {
    use super::*;
    const SCREEN: [f32; 4] = [0.0, 0.0, 2560.0, 1392.0];

    #[test]
    fn le_ressort_depasse_a_peine_puis_se_pose() {
        for speed in [0.5, 1.0, 2.0] {
            let mut s = Spring { x: REST.x, v: 0.0 };
            let mut top = 0.0f32;
            for _ in 0..(180.0 * speed) as u32 {
                s.step(OPEN.x, 1.0 / 60.0, speed);
                top = top.max(s.x);
            }
            assert_eq!(s.x, OPEN.x);
            assert!(top > OPEN.x + 1.0 && top < WINDOW.x - 8.0, "le rebond reste dans la fenêtre : {top}");
        }
        let mut s = Spring { x: 0.0, v: 0.0 };
        s.step(50.0, 0.016, 0.0);
        assert_eq!(s.x, 50.0, "animations coupées : tout de suite en place");
        // Une image très en retard ne le fait pas exploser.
        s.step(400.0, 0.05, 0.05);
        assert!(s.x.is_finite() && s.x < 700.0);
    }
    #[test]
    fn se_range_contre_un_bord() {
        let s = Spot::near(None, SCREEN, 1.0);
        assert_eq!((s.x, s.bottom), (1280.0, false));
        assert_eq!(Spot::near(Some(pos2(1330.0, 100.0)), SCREEN, 1.0).x, 1280.0, "le milieu attire");
        let s = Spot::near(Some(pos2(2559.0, 1300.0)), SCREEN, 1.0);
        assert!(s.bottom && s.x + OPEN.x / 2.0 <= 2560.0, "ouvert, il tient dans l'écran");
        // La place retenue redonne exactement la même.
        for p in [pos2(300.0, 20.0), pos2(1900.0, 1200.0), pos2(1280.0, 5.0)] {
            for ppp in [1.0, 1.5] {
                let s = Spot::near(Some(p), SCREEN, ppp);
                let [x, y] = s.pill(ppp);
                assert_eq!(Spot::near(Some(pos2(x, y)), SCREEN, ppp), s);
            }
        }
    }
    #[test]
    fn grandit_depuis_son_bord() {
        for bottom in [false, true] {
            let (a, b) = (shape(REST, bottom, 0.0), shape(OPEN, bottom, 0.0));
            assert!(b.contains_rect(a) && Rect::from_min_size(Pos2::ZERO, WINDOW).contains_rect(b));
            assert_eq!(if bottom { a.bottom() - b.bottom() } else { a.top() - b.top() }, 0.0);
        }
    }
    #[test]
    fn s_enfonce_a_moitie() {
        let all = Rect::from_min_size(Pos2::ZERO, WINDOW);
        for bottom in [false, true] {
            let t = shape(TUCK, bottom, 1.0);
            assert_eq!(t.intersect(all).height(), TUCK.y / 2.0, "la moitié dépasse");
            assert_eq!(if bottom { t.intersect(all).bottom() == all.bottom() } else { t.intersect(all).top() == 0.0 }, true, "elle touche le bord");
        }
        assert!(TUCK.x < REST.x * 0.6);
    }
    #[test]
    fn la_pochette_grandit_sans_saut() {
        let mut last = cover_size(20.0);
        for h in 21..=170 {
            let v = cover_size(h as f32);
            assert!(v >= last && v - last < 1.5 && v < h as f32);
            last = v;
        }
    }
    #[test]
    fn couleurs_lisibles_sur_tous_les_fonds() {
        let ratio = |a: Color32, b: Color32| { let (x, y) = (light(a), light(b)); (x.max(y) + 0.05) / (x.min(y) + 0.05) };
        for t in crate::theme::presets() {
            for bg in [0x000000u32, 0xffffff, 0x2a1f5c, 0xffd9a0, 0x0b3d2e, 0xd2184e].map(|c| { let [_, r, g, b] = c.to_be_bytes(); Color32::from_rgb(r, g, b) }).into_iter().chain([t.card.0]) {
                let p = palette(&t, bg);
                assert!(ratio(p.text.0, bg) >= 4.5, "{} : titre sur {bg:?}", t.name);
                assert!(ratio(p.text_dim.0, bg) >= 2.4, "{} : artiste sur {bg:?}, {:.1}", t.name, ratio(p.text_dim.0, bg));
                assert!(ratio(p.primary.0, bg) >= 3.5 && ratio(Theme::on(p.primary.0), p.primary.0) >= 4.5, "{} : boutons sur {bg:?}", t.name);
            }
        }
    }
    #[test]
    fn la_largeur_suit_ce_qui_est_montre() {
        let c = |title, cover, bars| Capsule { title, cover, bars, ..Default::default() };
        assert_eq!(rest(&Capsule::default()), REST);
        assert!(rest(&c(false, true, true)).x < 100.0 && rest(&c(false, false, false)).x >= REST.y);
        for width in [0, 140, 216, 360, 9999] {
            let r = rest(&Capsule { width, ..Default::default() });
            assert!(r.x >= 140.0 && news(r).x > r.x && news(r).x < OPEN.x, "elle s'élargit à chaque étape");
        }
    }
}
