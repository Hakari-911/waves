#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
//! Waves : un client de bureau pour Spotify, écrit en Rust.
mod api;
mod app;
mod auth;
mod changelog;
mod clipboard;
mod config;
mod demo;
mod discord;
mod duck;
mod eq;
mod feats;
mod games;
mod images;
mod install;
mod layout;
mod live;
mod lyrics;
mod model;
mod now;
mod pad;
mod player_app;
mod pulse;
mod soloist;
mod stats;
mod suggest;
mod theme;
mod translate;
mod tray;
mod ui;
mod update;
mod video;
mod winget;

use eframe::egui;

pub const SHOW_EVENT: &str = if cfg!(feature = "capture") { "Local\\WavesEssaiMontreToi" } else { "Local\\WavesMontreToi" };
/// Tenu tant que Waves est ouvert. Il garde son premier nom : une ancienne version encore ouverte est
/// ainsi reconnue. Les essais ont le leur, pour ne pas se mêler au vrai Waves.
const MUTEX: &str = if cfg!(feature = "capture") { "Local\\WavesEssaiUnique" } else { "Local\\OndineInstanceUnique" };
/// Appelle `show` à chaque signal d'un autre Waves : se montrer, ou laisser la place.
#[cfg(windows)]
fn on_relaunch(name: &str, show: impl Fn() + Send + 'static) {
    use windows_sys::Win32::{Foundation::WAIT_OBJECT_0, System::Threading::*};
    let name: Vec<u16> = name.encode_utf16().chain([0]).collect();
    std::thread::spawn(move || {
        // SAFETY : le nom est terminé par zéro ; l'événement vit autant que l'app.
        unsafe {
            let e = CreateEventW(std::ptr::null(), 0, 0, name.as_ptr());
            while !e.is_null() && WaitForSingleObject(e, INFINITE) == WAIT_OBJECT_0 {
                show();
            }
        }
    });
}
#[cfg(not(windows))]
fn on_relaunch(_: &str, _: impl Fn() + Send + 'static) {}

/// Un seul Waves à la fois : la deuxième montre la première et se ferme.
#[cfg(windows)]
fn already_running() -> bool {
    use windows_sys::Win32::{Foundation::*, System::Threading::*, UI::WindowsAndMessaging::*};
    let wide = |t: &str| t.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let (mutex, title, old) = (wide(MUTEX), wide("Waves"), wide("Ondine"));
    // SAFETY : les deux chaînes sont terminées par zéro et vivent pendant les appels.
    unsafe {
        CreateMutexW(std::ptr::null(), 0, mutex.as_ptr());
        if GetLastError() != ERROR_ALREADY_EXISTS {
            return false;
        }
        // La fenêtre est peut-être cachée près de l'horloge : on lui demande de revenir.
        AllowSetForegroundWindow(ASFW_ANY);
        let event = CreateEventW(std::ptr::null(), 0, 0, wide(SHOW_EVENT).as_ptr());
        if !event.is_null() {
            SetEvent(event);
        }
        let mut w = FindWindowW(std::ptr::null(), title.as_ptr());
        if w.is_null() {
            w = FindWindowW(std::ptr::null(), old.as_ptr());
        }
        if !w.is_null() {
            if IsIconic(w) != 0 {
                ShowWindow(w, SW_RESTORE);
            }
            SetForegroundWindow(w);
        }
    }
    true
}
#[cfg(not(windows))]
fn already_running() -> bool {
    false
}

include!("icon.rs");
fn window_icon() -> egui::IconData {
    egui::IconData { rgba: icon_rgba(128), width: 128, height: 128 }
}

fn main() -> eframe::Result {
    let has = |x: &str| std::env::args().any(|a| a == x);
    let demo = has("--demo");
    if let Some(parent) = std::env::args().skip_while(|a| a != "--rends-le-son").nth(1).and_then(|p| p.parse().ok()) {
        eq::guard(parent);
        return Ok(());
    }
    if has("--desinstaller") {
        install::remove(|| install::make_room(MUTEX));
        return Ok(());
    }
    // Lancé par Windows alors que Waves est déjà là : rien à montrer.
    let capsule = has("--capsule");
    if capsule && install::open(MUTEX) {
        return Ok(());
    }
    if !demo && (install::settle(|| install::make_room(MUTEX)) || already_running()) {
        return Ok(());
    }
    let viewport = egui::ViewportBuilder::default().with_title("Waves").with_inner_size([1240.0, 831.0]).with_min_inner_size([860.0, 591.0])
        // La barre de titre est dessinée par Waves (`ui::titlebar`).
        .with_decorations(false).with_icon(window_icon())
        // La fenêtre reste opaque : c'est l'animation vers le mini-lecteur qui a besoin d'une surface transparente.
        .with_transparent(true)
        // En capsule, la grande fenêtre attend qu'on la demande.
        .with_visible(!capsule);
    let options = eframe::NativeOptions { viewport, centered: true, renderer: eframe::Renderer::Glow, ..Default::default() };
    #[cfg(all(windows, feature = "capture"))]
    let options = eframe::NativeOptions {
        event_loop_builder: std::env::var_os("WAVES_SOURIS").map(|_| {
            // Essais : la vraie souris est ailleurs, Windows annoncerait sans cesse que la fausse est sortie.
            Box::new(|b: &mut winit::event_loop::EventLoopBuilder<eframe::UserEvent>| {
                use windows_sys::Win32::UI::WindowsAndMessaging::MSG;
                use winit::platform::windows::EventLoopBuilderExtWindows;
                const WM_MOUSELEAVE: u32 = 0x02A3;
                // SAFETY : winit donne ici un `MSG` valable pendant l'appel.
                b.with_msg_hook(|m| unsafe { (*m.cast::<MSG>()).message == WM_MOUSELEAVE });
            }) as eframe::EventLoopBuilderHook
        }),
        ..options
    };
    eframe::run_native("Waves", options, Box::new(move |cc| Ok(Box::new(app::App::new(cc, demo)))))
}

#[cfg(all(test, windows))]
mod tests {
    /// Relancer Waves doit réveiller celui qui tourne, même caché.
    #[test]
    fn relance_reveille_l_app() {
        use windows_sys::Win32::System::Threading::*;
        let (tx, rx) = std::sync::mpsc::channel();
        // Un nom à part : un Waves ouvert sur ce PC ne doit pas recevoir le signal de l'essai.
        const NAME: &str = "Local\\WavesEssai";
        super::on_relaunch(NAME, move || tx.send(()).unwrap_or_default());
        let name: Vec<u16> = NAME.encode_utf16().chain([0]).collect();
        // SAFETY : le nom est terminé par zéro.
        unsafe { SetEvent(CreateEventW(std::ptr::null(), 0, 0, name.as_ptr())) };
        rx.recv_timeout(std::time::Duration::from_secs(3)).expect("l'app doit être prévenue");
    }
}
