//! Installe un programme avec winget, l'installateur de Windows, sans ouvrir de fenêtre.
//! Toujours à la suite d'un clic qui annonce ce qui est installé et sous quelles conditions.
use std::process::{Command, Stdio};

pub const SPOTIFY: &str = "Spotify.Spotify";
pub const YTDLP: &str = "yt-dlp.yt-dlp";

/// Codes de winget qui veulent dire « déjà là » : rien à faire.
const ALREADY: [u32; 2] = [0x8A15_002B, 0x8A15_0061];

fn verdict(code: Option<i32>) -> Result<(), String> {
    match code.map(|c| c as u32) {
        Some(0) => Ok(()),
        Some(c) if ALREADY.contains(&c) => Ok(()),
        Some(0x8A15_0014) => Err("Ce programme est introuvable dans winget.".into()),
        Some(c @ (0x8A15_0008 | 0x8A15_0010 | 0x8A15_0011)) => Err(format!("Le téléchargement a échoué. Vérifie ta connexion Internet et réessaie. (code {c:08X})")),
        Some(c) => Err(format!("Windows n'a pas pu l'installer (code {c:08X}).")),
        None => Err("L'installation a été interrompue.".into()),
    }
}
/// Bloque jusqu'à la fin : à appeler dans une tâche.
pub fn install(id: &str) -> Result<(), String> {
    let mut c = Command::new("winget");
    c.args(["install", "--id", id, "-e", "--source", "winget", "--silent", "--accept-package-agreements", "--accept-source-agreements", "--disable-interactivity"]);
    let status = crate::soloist::hidden(&mut c).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status();
    verdict(status.map_err(|_| "winget, l'installateur de Windows, est introuvable sur ce PC.".to_string())?.code())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn codes_de_winget() {
        assert!(verdict(Some(0)).is_ok() && verdict(Some(0x8A15_002Bu32 as i32)).is_ok());
        assert!(verdict(Some(0x8A15_0014u32 as i32)).unwrap_err().contains("introuvable"));
        assert!(verdict(Some(5)).unwrap_err().contains("00000005") && verdict(None).is_err());
    }
    /// Cherche un programme qui n'existe pas : rien n'est installé.
    #[test]
    #[ignore = "utilise winget et Internet"]
    fn winget_repond() {
        let e = install("Waves.ProgrammeQuiNExistePas").unwrap_err();
        assert!(e.contains("introuvable dans winget"), "{e}");
    }
}
