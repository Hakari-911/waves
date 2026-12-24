//! Réglages des fenêtres que Windows ne propose qu'à lui-même : cape, coins, empilement.

/// Coins arrondis ou droits d'une fenêtre sans barre de Windows.
#[cfg(windows)]
pub fn corners(hwnd: isize, round: bool) {
    use windows_sys::Win32::Graphics::Dwm::*;
    let v: i32 = if round { DWMWCP_ROUND } else { DWMWCP_DONOTROUND };
    if hwnd != 0 {
        // SAFETY : comme `cloak`.
        unsafe { DwmSetWindowAttribute(hwnd as _, DWMWA_WINDOW_CORNER_PREFERENCE as u32, (&raw const v).cast(), 4) };
    }
}
#[cfg(not(windows))]
pub fn corners(_: isize, _: bool) {}
/// Dépasse l'écran d'un pixel en bas. À la taille exacte de l'écran, les pilotes graphiques prennent la
/// fenêtre pour un jeu : ils affichent leurs mesures dessus et peuvent faire clignoter l'écran.
#[cfg(windows)]
pub fn overshoot(hwnd: isize) {
    use windows_sys::Win32::{Foundation::RECT, UI::WindowsAndMessaging::*};
    let mut r = RECT { left: 0, top: 0, right: 0, bottom: 0 };
    // SAFETY : la fenêtre est à nous et `r` vit pendant l'appel.
    unsafe {
        if hwnd != 0 && GetWindowRect(hwnd as _, &mut r) != 0 {
            SetWindowPos(hwnd as _, std::ptr::null_mut(), 0, 0, r.right - r.left, r.bottom - r.top + 1, SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE);
        }
    }
}
#[cfg(not(windows))]
pub fn overshoot(_: isize) {}
/// Change la taille qu'aura la fenêtre en quittant l'état agrandi, et rend l'ancienne. Sans `new`,
/// elle devient celle de l'écran.
#[cfg(windows)]
pub fn swap_normal(hwnd: isize, new: Option<[i32; 4]>) -> Option<[i32; 4]> {
    use windows_sys::Win32::{Graphics::Gdi::*, UI::WindowsAndMessaging::*};
    if hwnd == 0 {
        return None;
    }
    // SAFETY : les deux structures sont faites d'entiers, et leur taille est donnée comme demandé.
    unsafe {
        let mut p: WINDOWPLACEMENT = std::mem::zeroed();
        p.length = size_of::<WINDOWPLACEMENT>() as u32;
        let mut m: MONITORINFO = std::mem::zeroed();
        m.cbSize = size_of::<MONITORINFO>() as u32;
        if GetWindowPlacement(hwnd as _, &mut p) == 0 || GetMonitorInfoW(MonitorFromWindow(hwnd as _, MONITOR_DEFAULTTONEAREST), &mut m) == 0 {
            return None;
        }
        let r = &mut p.rcNormalPosition;
        let old = [r.left, r.top, r.right, r.bottom];
        [r.left, r.top, r.right, r.bottom] = new.unwrap_or([m.rcMonitor.left, m.rcMonitor.top, m.rcMonitor.right, m.rcMonitor.bottom]);
        (SetWindowPlacement(hwnd as _, &p) != 0).then_some(old)
    }
}
#[cfg(not(windows))]
pub fn swap_normal(_: isize, _: Option<[i32; 4]>) -> Option<[i32; 4]> {
    None
}
/// Images dessinées sous la cape avant de montrer une fenêtre.
const UNDER: u8 = 4;
/// Masque ou dévoile une fenêtre sans la fermer (« cloak »). Une fenêtre vide est blanche : elle ne
/// doit être à l'écran ni avant son premier dessin, ni pendant sa destruction.
#[cfg(windows)]
pub fn cloak(hwnd: isize, on: bool) {
    use windows_sys::Win32::Graphics::Dwm::*;
    let v: i32 = on.into();
    if hwnd != 0 {
        // SAFETY : la valeur fait 4 octets, comme l'attend l'attribut ; une fenêtre disparue est ignorée.
        unsafe { DwmSetWindowAttribute(hwnd as _, DWMWA_CLOAK as u32, (&raw const v).cast(), 4) };
    }
}
#[cfg(not(windows))]
pub fn cloak(_: isize, _: bool) {}
#[cfg(windows)]
pub fn find(title: &str) -> isize {
    let title: Vec<u16> = title.encode_utf16().chain([0]).collect();
    // SAFETY : la chaîne est terminée par zéro.
    unsafe { windows_sys::Win32::UI::WindowsAndMessaging::FindWindowW(std::ptr::null(), title.as_ptr()) as isize }
}
#[cfg(not(windows))]
pub fn find(_: &str) -> isize {
    0
}
/// À appeler juste avant de cesser d'afficher une petite fenêtre.
pub fn cloak_titled(title: &str) {
    cloak(find(title), true);
}
/// Remet une fenêtre devant toutes les autres, sans lui donner le clavier. Ouverte sans être activée,
/// elle se range sinon sous les autres fenêtres « toujours au premier plan ».
#[cfg(windows)]
pub fn raise(title: &str) {
    use windows_sys::Win32::UI::WindowsAndMessaging::*;
    let w = find(title);
    if w != 0 {
        // SAFETY : appel sans pointeur, sur une fenêtre à nous.
        unsafe { SetWindowPos(w as _, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE) };
    }
}
#[cfg(not(windows))]
pub fn raise(_: &str) {}
/// Ouvre une fenêtre sans fondu ni éclair : créée cachée, mise sous cape, dessinée, puis dévoilée d'un
/// coup. À appeler à chaque dessin ; vrai une fois la fenêtre dévoilée.
#[cfg(windows)]
pub fn reveal(title: &str, rounded: bool, frames: &mut u8) -> bool {
    use windows_sys::Win32::{Graphics::Dwm::*, UI::WindowsAndMessaging::*};
    if *frames > UNDER {
        return true;
    }
    let w = find(title);
    if w == 0 {
        return false;
    }
    // SAFETY : la fenêtre est à nous ; chaque valeur fait 4 octets, comme l'attend l'attribut.
    unsafe {
        let set = |what: i32, v: u32| DwmSetWindowAttribute(w as _, what as u32, (&raw const v).cast(), 4);
        if *frames == 0 {
            cloak(w, true);
            set(DWMWA_TRANSITIONS_FORCEDISABLED, 1);
            set(DWMWA_WINDOW_CORNER_PREFERENCE, if rounded { DWMWCP_ROUND } else { DWMWCP_DONOTROUND } as u32);
            if !rounded {
                set(DWMWA_BORDER_COLOR, DWMWA_COLOR_NONE);
            }
            // Affichée seulement maintenant, sous la cape : cachée, elle n'aurait que dix images par seconde.
            ShowWindow(w as _, SW_SHOWNOACTIVATE);
        } else if *frames == UNDER {
            raise(title);
            cloak(w, false);
        }
    }
    *frames += 1;
    *frames > UNDER
}
#[cfg(not(windows))]
pub fn reveal(_: &str, _: bool, _: &mut u8) -> bool {
    true
}
