//! Écran de veille musical : après un moment sans toucher au PC, la vue plein écran s'ouvre d'elle-même,
//! sur l'écran choisi. Le moindre geste la referme, sans rien changer au reste de Waves.
use super::*;
use crate::app::App;
use eframe::egui::{ViewportBuilder, ViewportId};
use std::time::{Duration, Instant};

pub const TITLE: &str = "Waves - veille";
/// Un essai demandé d'un clic laisse le temps de lâcher la souris.
const GRACE: Duration = Duration::from_millis(1200);

#[derive(Default)]
pub struct Veille {
    /// Écran occupé, en pixels réels. `None` : fermée.
    at: Option<[i32; 4]>,
    asked: Option<Instant>,
    /// Première image visible.
    shown: Option<Instant>,
    frames: u8,
    touched: Option<u32>,
    looked: Option<Instant>,
    /// Secondes avant de regarder à nouveau.
    wait: u64,
}
impl Veille {
    pub fn on(&self) -> bool {
        self.at.is_some()
    }
    pub fn ready(&self) -> bool {
        self.shown.is_some()
    }
}

/// Dernier geste (un repère de Windows) et secondes écoulées depuis.
#[cfg(windows)]
fn idle() -> (u32, u32) {
    #[cfg(feature = "capture")]
    if let Some(p) = std::env::var_os("WAVES_VEILLE") {
        let n = std::fs::read_to_string(p).ok().and_then(|t| t.trim().parse().ok()).unwrap_or(0);
        return (u32::from(n == 0), n);
    }
    use windows_sys::Win32::{System::SystemInformation::GetTickCount, UI::Input::KeyboardAndMouse::*};
    let mut i = LASTINPUTINFO { cbSize: size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
    // SAFETY : la structure est à nous et sa taille est donnée.
    unsafe { if GetLastInputInfo(&mut i) == 0 { (0, 0) } else { (i.dwTime, GetTickCount().wrapping_sub(i.dwTime) / 1000) } }
}
#[cfg(not(windows))]
fn idle() -> (u32, u32) {
    (0, 0)
}
/// Écrans, le principal d'abord. En pixels réels.
#[cfg(windows)]
pub fn screens() -> Vec<[i32; 4]> {
    use windows_sys::Win32::{Foundation::*, Graphics::Gdi::*};
    unsafe extern "system" fn add(_: HMONITOR, _: HDC, r: *mut RECT, out: LPARAM) -> windows_sys::core::BOOL {
        // SAFETY : Windows donne un rectangle valable, et `out` est la liste passée plus bas.
        unsafe { (*(out as *mut Vec<[i32; 4]>)).push([(*r).left, (*r).top, (*r).right, (*r).bottom]) };
        1
    }
    let mut all: Vec<[i32; 4]> = vec![];
    // SAFETY : la liste vit pendant l'appel, qui se termine avant de rendre la main.
    unsafe { EnumDisplayMonitors(std::ptr::null_mut(), std::ptr::null(), Some(add), (&raw mut all) as LPARAM) };
    // L'écran principal est toujours à l'origine.
    all.sort_by_key(|r| ((r[0], r[1]) != (0, 0), r[0]));
    all
}
#[cfg(not(windows))]
pub fn screens() -> Vec<[i32; 4]> {
    vec![]
}
#[cfg(windows)]
fn cover_screen([l, t, r, b]: [i32; 4]) {
    use windows_sys::Win32::UI::WindowsAndMessaging::*;
    let w = mini::find(TITLE);
    if w != 0 {
        // Un pixel de plus en bas : voir `mini::overshoot`.
        // SAFETY : appel sans pointeur, sur une fenêtre à nous.
        unsafe { SetWindowPos(w as _, HWND_TOPMOST, l, t, r - l, b - t + 1, SWP_NOACTIVATE) };
    }
}
#[cfg(not(windows))]
fn cover_screen(_: [i32; 4]) {}

pub fn open(app: &mut App) {
    let all = screens();
    let Some(at) = all.get(app.cfg.veille_screen as usize).or(all.first()) else { return };
    app.veille = Veille { at: Some(*at), asked: Some(Instant::now()), ..Default::default() };
}
pub fn close(app: &mut App) {
    if app.veille.on() {
        mini::cloak_titled(TITLE);
        app.veille = Veille::default();
        app.scene.settle(false);
    }
}
/// Ouvre ou ferme, selon ce que fait l'utilisateur. À appeler souvent : ne regarde Windows que par moments.
pub fn watch(app: &mut App) {
    let v = &mut app.veille;
    if v.on() {
        let (tick, _) = idle();
        if v.asked.is_some_and(|t| t.elapsed() > GRACE) {
            let first = *v.touched.get_or_insert(tick);
            if first != tick || !app.now.playing {
                close(app);
            }
        }
        return;
    }
    if app.cfg.veille == 0 || !app.now.playing || v.looked.is_some_and(|t| t.elapsed().as_secs() < v.wait) {
        return;
    }
    v.looked = Some(Instant::now());
    v.wait = 1;
    if idle().1 >= u32::from(app.cfg.veille) * 60 && !app.scene.open && app.scene.shown() == 0.0 && !app.asking() && !busy_screen() {
        // Une vidéo ou un film : quelqu'un regarde peut-être sans toucher à rien.
        if crate::duck::others_play() {
            app.veille.wait = 8;
        } else {
            open(app);
        }
    }
}
#[cfg(windows)]
fn busy_screen() -> bool {
    crate::games::fills(crate::games::foreground())
}
#[cfg(not(windows))]
fn busy_screen() -> bool {
    false
}

pub fn show(app: &mut App, ctx: &egui::Context) {
    let Some(at) = app.veille.at else { return };
    let ppp = ctx.pixels_per_point();
    let window = ViewportBuilder::default()
        .with_title(TITLE)
        .with_position(pos2(at[0] as f32, at[1] as f32) / ppp)
        .with_inner_size(vec2((at[2] - at[0]) as f32, (at[3] - at[1] + 1) as f32) / ppp)
        .with_transparent(false)
        .with_has_shadow(false)
        .with_decorations(false)
        .with_resizable(false)
        .with_always_on_top()
        .with_taskbar(false)
        .with_active(false)
        .with_visible(app.veille.frames > 0);
    ctx.show_viewport_immediate(ViewportId::from_hash_of("veille"), window, |ui, _| {
        let ctx = ui.ctx().clone();
        if app.veille.frames < 2 {
            // Deux écrans peuvent avoir des échelles différentes : la taille exacte se donne en pixels.
            cover_screen(at);
        }
        if mini::reveal(TITLE, false, &mut app.veille.frames) {
            app.veille.shown.get_or_insert_with(Instant::now);
        }
        let acts = app.acts.len();
        app.scene.settle(true);
        scene::show(app, ui);
        app.scene.settle(false);
        // Un geste ferme la veille : il ne doit rien faire d'autre.
        app.acts.truncate(acts);
        // Elle sort du noir en douceur.
        let k = app.veille.shown.map_or(0.0, |t| (t.elapsed().as_secs_f32() / 1.4).min(1.0));
        if k < 1.0 {
            ctx.request_repaint();
            ui.painter().rect_filled(ctx.viewport_rect(), 0, Color32::from_black_alpha((255.0 * (1.0 - k * k * (3.0 - 2.0 * k))) as u8));
        }
        ctx.set_cursor_icon(CursorIcon::None);
        ctx.request_repaint_after_secs(1.0 / 30.0);
    });
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    #[test]
    fn l_ecran_principal_vient_en_premier() {
        let all = screens();
        assert!(!all.is_empty() && (all[0][0], all[0][1]) == (0, 0));
        assert!(all.iter().all(|r| r[2] > r[0] && r[3] > r[1]));
        let (_, secs) = idle();
        assert!(secs < 60 * 60 * 24 * 60);
    }
}
