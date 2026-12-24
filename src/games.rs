//! Reconnaît le programme au premier plan, pour lancer la playlist d'un jeu et laisser la place aux jeux.
//! Rien n'est lu dans le jeu : seulement le nom de son fichier, comme dans le Gestionnaire des tâches.
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Un jeu et sa playlist. `playlist` est vide tant qu'elle n'est pas choisie.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Game {
    /// Nom du fichier, en minuscules.
    pub exe: String,
    pub name: String,
    pub playlist: String,
}
pub struct Front {
    pub pid: u32,
    pub path: PathBuf,
    pub full: bool,
    /// Lancé il y a moins de dix minutes : ce n'est pas un jeu retrouvé en rouvrant Waves.
    pub fresh: bool,
}
impl Front {
    pub fn exe(&self) -> String {
        file(&self.path)
    }
}
pub fn file(p: &Path) -> String {
    p.file_name().unwrap_or_default().to_string_lossy().to_lowercase()
}
/// Programmes souvent en plein écran qui ne sont pas des jeux : on ne les propose pas.
pub fn is_tool(exe: &str) -> bool {
    const TOOLS: [&str; 24] = ["chrome", "msedge", "firefox", "opera", "brave", "vivaldi", "vlc", "mpc-hc64", "mpv", "discord", "obs64", "explorer", "powerpnt", "wavesmusic", "waves", "spotify", "applicationframehost", "mstsc", "claude", "steam", "steamwebhelper", "epicgameslauncher", "photos", "snippingtool"];
    TOOLS.contains(&exe.trim_end_matches(".exe"))
}

/// La fenêtre couvre-t-elle tout son écran ? Ni le bureau, ni une fenêtre simplement agrandie, ni Waves.
#[cfg(windows)]
pub fn fills(w: isize) -> bool {
    use windows_sys::Win32::{Foundation::*, Graphics::Gdi::*, System::Threading::GetCurrentProcessId, UI::WindowsAndMessaging::*};
    // SAFETY : chaque structure est à nous et sa taille est donnée ; une fenêtre disparue fait échouer l'appel.
    unsafe {
        let w = w as HWND;
        let (mut r, mut pid, mut name) = (RECT { left: 0, top: 0, right: 0, bottom: 0 }, 0, [0u16; 64]);
        let mut m: MONITORINFO = std::mem::zeroed();
        m.cbSize = size_of::<MONITORINFO>() as u32;
        if w.is_null() || IsWindowVisible(w) == 0 || IsIconic(w) != 0 || GetWindowRect(w, &mut r) == 0 || GetMonitorInfoW(MonitorFromWindow(w, MONITOR_DEFAULTTONEAREST), &mut m) == 0 {
            return false;
        }
        GetWindowThreadProcessId(w, &mut pid);
        let n = GetClassNameW(w, name.as_mut_ptr(), 64).max(0) as usize;
        let desk = ["Progman", "WorkerW", "Shell_TrayWnd", "XamlExplorerHostIslandWindow"].contains(&String::from_utf16_lossy(&name[..n]).as_str());
        // Quand la barre des tâches se cache, une fenêtre agrandie couvre l'écran elle aussi.
        let framed = IsZoomed(w) != 0 && GetWindowLongW(w, GWL_STYLE) as u32 & WS_CAPTION == WS_CAPTION;
        let s = m.rcMonitor;
        pid != GetCurrentProcessId() && !desk && !framed && r.left <= s.left && r.top <= s.top && r.right >= s.right && r.bottom >= s.bottom
    }
}
/// Fenêtre au premier plan. Les essais en désignent une dans un fichier.
#[cfg(windows)]
pub fn foreground() -> isize {
    #[cfg(feature = "capture")]
    if let Some(p) = std::env::var_os("WAVES_JEU") {
        return std::fs::read_to_string(p).ok().and_then(|t| t.trim().parse().ok()).unwrap_or(0);
    }
    // SAFETY : appel sans paramètre.
    unsafe { windows_sys::Win32::UI::WindowsAndMessaging::GetForegroundWindow() as isize }
}
#[cfg(windows)]
pub fn front() -> Option<Front> {
    use windows_sys::Win32::{Foundation::*, System::{SystemInformation::GetSystemTimeAsFileTime, Threading::*}, UI::WindowsAndMessaging::*};
    let w = foreground();
    let mut pid = 0;
    // SAFETY : une fenêtre disparue rend zéro ; la poignée du processus est rendue.
    unsafe {
        GetWindowThreadProcessId(w as _, &mut pid);
        let h = if pid == 0 || pid == GetCurrentProcessId() { return None } else { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
        if h.is_null() {
            return None;
        }
        let zero = FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 };
        let (mut born, mut a, mut b, mut c, mut now) = (zero, zero, zero, zero, zero);
        let known = GetProcessTimes(h, &mut born, &mut a, &mut b, &mut c) != 0;
        CloseHandle(h);
        GetSystemTimeAsFileTime(&mut now);
        let secs = |t: FILETIME| ((t.dwHighDateTime as u64) << 32 | t.dwLowDateTime as u64) / 10_000_000;
        let path = crate::player_app::path_of(pid);
        (!path.as_os_str().is_empty()).then(|| Front { pid, path, full: fills(w), fresh: known && secs(now).saturating_sub(secs(born)) < 600 })
    }
}
#[cfg(not(windows))]
pub fn front() -> Option<Front> {
    None
}

/// Le nom que le programme se donne, comme dans le Gestionnaire des tâches ; sinon celui de son fichier.
pub fn title(p: &Path) -> String {
    let own = described(p).map(|t| t.trim().to_owned()).filter(|t| t.chars().filter(|c| c.is_alphanumeric()).count() > 1 && t.chars().count() < 60);
    own.unwrap_or_else(|| {
        let stem = p.file_stem().unwrap_or_default().to_string_lossy();
        // Les jeux Unreal s'appellent « Nom-Win64-Shipping ».
        stem.split("-Win64").next().unwrap_or(&stem).replace(['_', '-'], " ").trim().to_owned()
    })
}
#[cfg(windows)]
fn described(p: &Path) -> Option<String> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::*;
    let name: Vec<u16> = p.as_os_str().encode_wide().chain([0]).collect();
    let wide = |t: &str| t.encode_utf16().chain([0]).collect::<Vec<u16>>();
    // SAFETY : les textes sont terminés par zéro, et chaque lecture reste dans la taille annoncée par Windows.
    unsafe {
        let n = GetFileVersionInfoSizeW(name.as_ptr(), std::ptr::null_mut());
        if n == 0 {
            return None;
        }
        let mut data = vec![0u8; n as usize];
        if GetFileVersionInfoW(name.as_ptr(), 0, n, data.as_mut_ptr().cast()) == 0 {
            return None;
        }
        let ask = |key: &str| {
            let (mut at, mut len) = (std::ptr::null_mut(), 0);
            (VerQueryValueW(data.as_ptr().cast(), wide(key).as_ptr(), &mut at, &mut len) != 0 && len > 0 && !at.is_null()).then_some((at.cast::<u16>().cast_const(), len as usize))
        };
        let (lang, _) = ask(r"\VarFileInfo\Translation").filter(|(_, n)| *n >= 4)?;
        let (a, b) = (lang.read_unaligned(), lang.add(1).read_unaligned());
        ["ProductName", "FileDescription"].iter().find_map(|k| {
            let (t, n) = ask(&format!(r"\StringFileInfo\{a:04x}{b:04x}\{k}"))?;
            let t = String::from_utf16_lossy(std::slice::from_raw_parts(t, n));
            let t = t.trim_end_matches('\0').trim().to_owned();
            (!t.is_empty()).then_some(t)
        })
    }
}
#[cfg(not(windows))]
fn described(_: &Path) -> Option<String> {
    None
}

/// Retient quel jeu vient de s'ouvrir, pour ne lancer sa musique qu'une fois par partie.
#[derive(Default)]
pub struct Watch {
    done: Vec<u32>,
}
impl Watch {
    /// Le jeu dont la playlist doit partir maintenant.
    pub fn started<'a>(&mut self, f: &Front, games: &'a [Game]) -> Option<&'a Game> {
        let exe = f.exe();
        let g = games.iter().find(|g| g.exe == exe && !g.playlist.is_empty())?;
        if self.done.contains(&f.pid) {
            return None;
        }
        self.done.push(f.pid);
        self.done.drain(..self.done.len().saturating_sub(40));
        f.fresh.then_some(g)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn front(exe: &str, pid: u32, fresh: bool) -> Front {
        Front { pid, path: format!(r"D:\Jeux\{exe}").into(), full: true, fresh }
    }
    #[test]
    fn une_fois_par_partie() {
        let g = |exe: &str, p: &str| Game { exe: exe.into(), name: exe.into(), playlist: p.into() };
        let games = [g("calme.exe", "p1"), g("sans.exe", "")];
        let mut w = Watch::default();
        assert_eq!(w.started(&front("Calme.exe", 5, true), &games).map(|g| g.playlist.as_str()), Some("p1"));
        assert!(w.started(&front("Calme.exe", 5, true), &games).is_none(), "revenir dans la partie ne relance rien");
        assert!(w.started(&front("Calme.exe", 6, true), &games).is_some(), "une nouvelle partie, si");
        assert!(w.started(&front("Calme.exe", 7, false), &games).is_none(), "ni un jeu déjà ouvert depuis longtemps");
        assert!(w.started(&front("Sans.exe", 8, true), &games).is_none() && w.started(&front("Autre.exe", 9, true), &games).is_none());
    }
    #[test]
    fn noms_lisibles() {
        assert_eq!(title(Path::new(r"D:\n-existe-pas\Super_Jeu-Win64-Shipping.exe")), "Super Jeu");
        assert!(is_tool("chrome.exe") && !is_tool("calme.exe"));
        #[cfg(windows)]
        assert!(title(Path::new(r"C:\Windows\System32\notepad.exe")).contains("Windows"));
    }
}
