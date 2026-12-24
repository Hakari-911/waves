//! Presse-papiers, lu seulement pendant une étape où Waves attend un Client ID ou une clé, et seulement
//! s'il vient de changer.

/// Une clé tient en un seul mot assez long. Ni adresse web, ni chemin, ni e-mail.
pub fn looks_like_key(t: &str) -> bool {
    let t = t.trim();
    if t.ends_with(".zip") || t.ends_with(".exe") {
        return false;
    }
    (20..=4096).contains(&t.len()) && t.chars().all(|c| c.is_ascii_graphic()) && !t.contains("://") && !t.contains(['\\', '@', '<', '>', '{', '}'])
}
/// Client ID d'une app Spotify : 32 chiffres hexadécimaux.
pub fn is_client_id(t: &str) -> bool {
    t.len() == 32 && t.chars().all(|c| c.is_ascii_hexdigit())
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Origin {
    /// Copié depuis le tableau de bord de Spotify.
    Dashboard,
    /// Copié depuis la page des apps de Discord.
    Discord,
    /// Copié depuis une autre page : ce n'est pas pour nous.
    Elsewhere,
    /// Le programme n'a pas dit d'où vient la copie.
    Unknown,
}
fn origin_of(url: &str) -> Origin {
    match url.trim_start_matches("https://") {
        u if u == url || u.is_empty() => if url.is_empty() { Origin::Unknown } else { Origin::Elsewhere },
        u if u.starts_with("developer.spotify.com/") && u.contains("/dashboard") => Origin::Dashboard,
        u if u.starts_with("discord.com/developers/") => Origin::Discord,
        _ => Origin::Elsewhere,
    }
}
/// Compteur de Windows : il change à chaque copie, sans dire ce qui a été copié.
#[cfg(windows)]
pub fn count() -> u32 {
    // SAFETY : appel sans paramètre.
    unsafe { windows_sys::Win32::System::DataExchange::GetClipboardSequenceNumber() }
}
/// Le texte copié et son origine. Rien s'il vient d'une autre page que `wanted`.
#[cfg(windows)]
pub fn read(wanted: Origin) -> Option<(String, Origin)> {
    use windows_sys::Win32::System::{DataExchange::*, Memory::*};
    let name = |t: &str| t.encode_utf16().chain([0]).collect::<Vec<u16>>();
    // SAFETY : les noms sont terminés par zéro. La mémoire appartient à Windows : elle est lue sous
    // verrou, dans la limite de sa taille, et le presse-papiers est refermé dans tous les cas.
    unsafe {
        // Les gestionnaires de mots de passe marquent ainsi ce qu'aucune app ne doit regarder.
        for private in ["ExcludeClipboardContentFromMonitorProcessing", "Clipboard Viewer Ignore"] {
            if IsClipboardFormatAvailable(RegisterClipboardFormatW(name(private).as_ptr())) != 0 {
                return None;
            }
        }
        // Chrome et Edge notent la page d'origine. Ailleurs, on ne lit même pas le texte.
        let page = RegisterClipboardFormatW(name("Chromium internal source URL").as_ptr());
        if OpenClipboard(std::ptr::null_mut()) == 0 {
            return None;
        }
        let bytes = |format: u32| {
            let h = GetClipboardData(format);
            let p = if h.is_null() { std::ptr::null() } else { GlobalLock(h).cast::<u8>().cast_const() };
            if p.is_null() {
                return None;
            }
            // Bien plus long qu'une clé ou une adresse : inutile de le garder en mémoire.
            let size = GlobalSize(h);
            let out = (size <= 20_000).then(|| std::slice::from_raw_parts(p, size).to_vec());
            GlobalUnlock(h);
            out
        };
        let from = bytes(page).map_or(Origin::Unknown, |b| origin_of(&String::from_utf8_lossy(&b.into_iter().filter(|c| *c != 0).collect::<Vec<_>>())));
        let text = if from != wanted && from != Origin::Unknown { None } else { bytes(UNICODE_TEXT) };
        CloseClipboard();
        let wide: Vec<u16> = text?.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|c| *c != 0).collect();
        Some((String::from_utf16_lossy(&wide).trim().to_owned(), from))
    }
}
#[cfg(windows)]
const UNICODE_TEXT: u32 = 13;
#[cfg(not(windows))]
pub fn count() -> u32 {
    0
}
#[cfg(not(windows))]
pub fn read(_: Origin) -> Option<(String, Origin)> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reconnait_une_cle() {
        assert!(looks_like_key("  aB3dE5fG7hJ9kL1mN3pQ5rS7\r\n") && looks_like_key(&"x1-_.".repeat(60)));
        for no in ["", "motdepasse12", "https://developer.spotify.com/dashboard/soloist", "une phrase copiée par hasard ici", "C:\\Users\\quelqu-un\\Documents", "quelqu-un.de-long@exemple.fr", "clé-avec-un-accent-dedans-1234", "soloist_release_windows_x86_64.zip"] {
            assert!(!looks_like_key(no), "{no}");
        }
    }
    #[test]
    fn origine_d_une_copie() {
        for (u, o) in [("https://developer.spotify.com/dashboard/0123", Origin::Dashboard), ("https://developer.spotify.com/personal/dashboard/soloist", Origin::Dashboard), ("https://developer.spotify.com/documentation/soloist", Origin::Elsewhere), ("https://exemple.fr/developer.spotify.com/dashboard", Origin::Elsewhere), ("http://developer.spotify.com/dashboard", Origin::Elsewhere), ("https://discord.com/developers/applications/1/information", Origin::Discord), ("https://discord.com/channels/1", Origin::Elsewhere), ("", Origin::Unknown)] {
            assert_eq!(origin_of(u), o, "{u}");
        }
        assert!(is_client_id("0123456789abcdef0123456789abcdef") && !is_client_id("0123456789abcdef") && !is_client_id("0123456789abcdef0123456789abcdeg"));
    }
    /// À lancer seul : le programme d'essai reçoit son propre presse-papiers, celui de l'utilisateur n'est pas touché.
    #[cfg(windows)]
    #[test]
    #[ignore = "change la station de fenêtres du programme d'essai"]
    fn lit_une_copie_recente() {
        use windows_sys::Win32::System::{DataExchange::*, Memory::*, StationsAndDesktops::*};
        let add = |name: &str, bytes: &[u8]| unsafe {
            let name: Vec<u16> = name.encode_utf16().chain([0]).collect();
            let h = GlobalAlloc(GMEM_MOVEABLE | GMEM_ZEROINIT, bytes.len() + 1);
            std::ptr::copy_nonoverlapping(bytes.as_ptr(), GlobalLock(h).cast(), bytes.len());
            GlobalUnlock(h);
            assert!(!SetClipboardData(RegisterClipboardFormatW(name.as_ptr()), h).is_null());
        };
        let copy = |t: &str, extra: &[(&str, &[u8])]| unsafe {
            let w: Vec<u16> = t.encode_utf16().chain([0]).collect();
            let h = GlobalAlloc(GMEM_MOVEABLE, w.len() * 2);
            std::ptr::copy_nonoverlapping(w.as_ptr(), GlobalLock(h).cast(), w.len());
            GlobalUnlock(h);
            assert!(OpenClipboard(std::ptr::null_mut()) != 0 && EmptyClipboard() != 0);
            assert!(!SetClipboardData(13, h).is_null());
            extra.iter().for_each(|(n, b)| add(n, b));
            CloseClipboard();
        };
        // SAFETY : station créée pour ce seul essai ; 0x37F donne tous les droits dessus.
        unsafe {
            let own = CreateWindowStationW(std::ptr::null(), 0, 0x37F, std::ptr::null());
            assert!(!own.is_null() && SetProcessWindowStation(own) != 0);
        }
        assert_eq!(read(Origin::Dashboard), None, "le presse-papiers séparé doit être vide");
        let before = count();
        let key = "aB3dE5fG7hJ9kL1mN3pQ5rS7é";
        copy(&format!(" {key}\r\n"), &[]);
        assert!(count() != before, "une copie doit se voir");
        assert_eq!(read(Origin::Dashboard), Some((key.into(), Origin::Unknown)));
        let page = "Chromium internal source URL";
        copy(key, &[(page, b"https://developer.spotify.com/dashboard/soloist")]);
        assert_eq!(read(Origin::Dashboard), Some((key.into(), Origin::Dashboard)));
        copy(key, &[(page, b"https://banque.exemple/compte")]);
        assert_eq!(read(Origin::Dashboard), None, "une copie faite sur un autre site n'est pas lue");
        copy(key, &[("ExcludeClipboardContentFromMonitorProcessing", b"1")]);
        assert_eq!(read(Origin::Dashboard), None, "ce qu'un gestionnaire de mots de passe protège n'est pas lu");
    }
}
