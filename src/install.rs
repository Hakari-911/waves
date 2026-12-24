//! Waves se range tout seul : au premier lancement, il se copie dans le dossier des programmes de
//! l'utilisateur, crée ses raccourcis, puis continue depuis là. Ouvrir une version plus récente, d'où
//! qu'elle vienne, remplace l'ancienne : c'est aussi ainsi que se pose une mise à jour.
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

pub const EXE: &str = "WavesMusic.exe";
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
/// Demande au Waves ouvert de se fermer.
pub const LEAVE_EVENT: &str = if cfg!(feature = "capture") { "Local\\WavesEssaiLaissePlace" } else { "Local\\WavesLaissePlace" };

/// Numéro de version, comparable. « v1.2 » vaut « 1.2.0 ».
pub fn number(t: &str) -> Option<[u32; 3]> {
    let mut n = [0; 3];
    let t = t.trim();
    let parts: Vec<&str> = t.strip_prefix('v').unwrap_or(t).split('.').collect();
    if parts.len() > 3 {
        return None;
    }
    for (i, p) in parts.iter().enumerate() {
        n[i] = p.parse().ok()?;
    }
    Some(n)
}
/// Les essais ont leur propre dossier, et n'installent rien sans lui.
fn essay(name: &str) -> Option<PathBuf> {
    if cfg!(any(test, feature = "capture")) { std::env::var_os(name).map(PathBuf::from) } else { None }
}
pub fn home() -> Option<PathBuf> {
    essay("WAVES_PROGRAMMES").or_else(|| (!cfg!(any(debug_assertions, feature = "capture"))).then(|| std::env::var_os("LOCALAPPDATA").map(|d| PathBuf::from(d).join("Programs").join("Waves")))?)
}
/// Waves tourne-t-il depuis sa place ?
pub fn settled() -> bool {
    static HERE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *HERE.get_or_init(|| {
        let me = std::env::current_exe().and_then(|p| p.canonicalize()).ok();
        me.is_some() && home().and_then(|h| h.join(EXE).canonicalize().ok()) == me
    })
}

#[derive(Debug, PartialEq)]
enum Plan {
    /// Le programme en place est le même, ou plus récent : on l'ouvre.
    Open,
    First,
    Replace,
}
fn plan(target: &Path, me: &Path) -> Plan {
    let Ok(old) = std::fs::metadata(target) else { return Plan::First };
    let there = target.parent().and_then(|d| std::fs::read_to_string(d.join("version.txt")).ok()).and_then(|t| number(&t));
    if there > number(VERSION) {
        return Plan::Open;
    }
    let same = std::fs::metadata(me).is_ok_and(|m| m.len() == old.len()) && matches!((std::fs::read(me), std::fs::read(target)), (Ok(a), Ok(b)) if a == b);
    if same { Plan::Open } else { Plan::Replace }
}
/// À appeler en tout premier. Vrai : une autre copie prend le relais, celle-ci doit se fermer.
pub fn settle(leave: impl Fn() -> bool) -> bool {
    let (Some(home), Ok(me)) = (home(), std::env::current_exe()) else { return false };
    if settled() {
        // Reste de la version précédente : Windows interdisait de l'effacer tant qu'elle tournait.
        let _ = std::fs::remove_file(home.join("ancien.exe"));
        return false;
    }
    let target = home.join(EXE);
    let what = plan(&target, &me);
    if what != Plan::Open {
        // Si l'ancien ne se ferme pas, la nouvelle copie ne ferait que le montrer : autant ne rien changer.
        if !leave() || put(&home, &me).is_err() {
            return false;
        }
    }
    let arg = match what { Plan::Open => None, Plan::First => Some("--installe"), Plan::Replace => Some("--a-jour") };
    if Command::new(&target).args(arg).spawn().is_err() {
        return false;
    }
    if what != Plan::Open {
        let _ = register(&home, what == Plan::First);
    }
    true
}
/// Copie à côté, puis échange : une coupure laisse toujours un Waves entier.
fn put(home: &Path, me: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(home)?;
    let (target, new, old) = (home.join(EXE), home.join("nouveau.exe"), home.join("ancien.exe"));
    std::fs::copy(me, &new)?;
    let _ = std::fs::remove_file(&old);
    if target.exists() {
        std::fs::rename(&target, &old)?;
    }
    if let Err(e) = std::fs::rename(&new, &target) {
        let _ = std::fs::rename(&old, &target);
        return Err(e);
    }
    let notes = me.with_file_name(crate::update::NOTES);
    if notes.is_file() {
        let _ = std::fs::copy(notes, home.join(crate::update::NOTES));
    }
    std::fs::write(home.join("version.txt"), VERSION)
}

/// Raccourcis (seulement la première fois : un raccourci effacé exprès ne revient pas) et ligne dans les
/// applications installées de Windows. Les chemins passent par l'environnement, jamais dans le texte du script.
const REGISTER: &str = r#"
$ErrorActionPreference='Stop'
$dirs = if($env:WAVES_RACCOURCIS){ "$env:WAVES_RACCOURCIS\menu","$env:WAVES_RACCOURCIS\bureau" } else { [Environment]::GetFolderPath('Programs'),[Environment]::GetFolderPath('Desktop') }
if($env:WAVES_PREMIER){ $sh=New-Object -ComObject WScript.Shell; foreach($d in $dirs){ $l=$sh.CreateShortcut("$d\Waves.lnk"); $l.TargetPath="$env:WAVES_ICI\WavesMusic.exe"; $l.WorkingDirectory=$env:WAVES_ICI; $l.Description='Waves'; $l.Save() } }
$k="HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\$env:WAVES_CLE"
$null=New-Item $k -Force
foreach($p in @{ DisplayName='Waves'; DisplayVersion=$env:WAVES_NUMERO; Publisher='Waves'; DisplayIcon="$env:WAVES_ICI\WavesMusic.exe"; InstallLocation=$env:WAVES_ICI; UninstallString="`"$env:WAVES_ICI\WavesMusic.exe`" --desinstaller" }.GetEnumerator()){ Set-ItemProperty $k $p.Key $p.Value }
foreach($n in 'NoModify','NoRepair'){ Set-ItemProperty $k $n 1 -Type DWord }
Set-ItemProperty $k EstimatedSize ([int]((Get-Item "$env:WAVES_ICI\WavesMusic.exe").Length/1KB)) -Type DWord
"#;
const FORGET: &str = r#"
$dirs = if($env:WAVES_RACCOURCIS){ "$env:WAVES_RACCOURCIS\menu","$env:WAVES_RACCOURCIS\bureau" } else { [Environment]::GetFolderPath('Programs'),[Environment]::GetFolderPath('Desktop') }
$sh=New-Object -ComObject WScript.Shell
foreach($d in $dirs){ $f="$d\Waves.lnk"; if((Test-Path $f) -and $sh.CreateShortcut($f).TargetPath -eq "$env:WAVES_ICI\WavesMusic.exe"){ Remove-Item $f -Force } }
Remove-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run' $env:WAVES_CLE -ErrorAction SilentlyContinue
Remove-Item "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\$env:WAVES_CLE" -Recurse -Force -ErrorAction SilentlyContinue
"#;
fn script(text: &str, home: &Path, first: bool) -> std::io::Result<bool> {
    let mut c = Command::new("powershell");
    c.args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", text]);
    c.env("WAVES_ICI", home).env("WAVES_NUMERO", VERSION).env("WAVES_CLE", key());
    match essay("WAVES_RACCOURCIS") { Some(d) => c.env("WAVES_RACCOURCIS", d), None => c.env_remove("WAVES_RACCOURCIS") };
    if first { c.env("WAVES_PREMIER", "1") } else { c.env_remove("WAVES_PREMIER") };
    crate::soloist::hidden(&mut c).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status().map(|s| s.success())
}
fn register(home: &Path, first: bool) -> std::io::Result<bool> {
    script(REGISTER, home, first)
}
fn key() -> &'static str {
    if essay("WAVES_PROGRAMMES").is_some() { "WavesEssai" } else { "Waves" }
}
/// Inscrit ou retire Waves des programmes lancés avec Windows. Le Gestionnaire des tâches garde le dernier mot.
pub fn startup(on: bool) -> bool {
    let Some(exe) = home().map(|h| h.join(EXE)).filter(|_| settled()) else { return false };
    let mut c = Command::new("reg");
    let run = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
    if on {
        c.args(["add", run, "/v", key(), "/t", "REG_SZ", "/f", "/d"]).arg(format!("\"{}\" --capsule", exe.display()));
    } else {
        c.args(["delete", run, "/v", key(), "/f"]);
    }
    crate::soloist::hidden(&mut c).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|s| s.success())
}
/// Retire le programme et ses raccourcis. Les réglages, eux, restent.
pub fn remove(leave: impl Fn() -> bool) {
    let Some(home) = home().filter(|_| settled()) else { return };
    leave();
    let _ = script(FORGET, &home, false);
    // Un programme ouvert ne peut pas s'effacer, mais il peut se déplacer : Windows videra ce dossier.
    let away = std::env::temp_dir().join(format!("waves-retire-{}.exe", std::process::id()));
    let _ = std::fs::rename(home.join(EXE), away);
    for f in ["version.txt", crate::update::NOTES, "ancien.exe", "nouveau.exe"] {
        let _ = std::fs::remove_file(home.join(f));
    }
    // Seulement s'il est vide : rien d'autre n'est effacé.
    let _ = std::fs::remove_dir(&home);
}

/// Un Waves est-il déjà ouvert ?
#[cfg(windows)]
pub fn open(mutex: &str) -> bool {
    use windows_sys::Win32::{Foundation::*, System::Threading::*};
    let name: Vec<u16> = mutex.encode_utf16().chain([0]).collect();
    // SAFETY : le nom est terminé par zéro, et la poignée est rendue aussitôt.
    unsafe {
        let m = OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, 0, name.as_ptr());
        if !m.is_null() {
            CloseHandle(m);
        }
        !m.is_null()
    }
}
#[cfg(not(windows))]
pub fn open(_: &str) -> bool {
    false
}
/// Demande au Waves ouvert de laisser la place, et attend qu'il l'ait fait. Vrai s'il n'y en a plus.
#[cfg(windows)]
pub fn make_room(mutex: &str) -> bool {
    use windows_sys::Win32::{Foundation::*, System::Threading::*};
    if !open(mutex) {
        return true;
    }
    let name: Vec<u16> = LEAVE_EVENT.encode_utf16().chain([0]).collect();
    // SAFETY : comme ci-dessus.
    unsafe {
        let e = OpenEventW(EVENT_MODIFY_STATE, 0, name.as_ptr());
        if e.is_null() {
            return false;
        }
        SetEvent(e);
        CloseHandle(e);
    }
    let until = Instant::now() + Duration::from_secs(8);
    while open(mutex) && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(60));
    }
    !open(mutex)
}
#[cfg(not(windows))]
pub fn make_room(_: &str) -> bool {
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn numeros_de_version() {
        assert_eq!((number("v1.2.3"), number("1.10"), number(" 2 \n")), (Some([1, 2, 3]), Some([1, 10, 0]), Some([2, 0, 0])));
        assert!(number("1.2.3.4").is_none() && number("v1.x").is_none() && number("").is_none() && number("vv1").is_none());
        assert!(number("1.10.0") > number("1.9.9") && number(VERSION).is_some());
    }
    #[test]
    fn pose_remplace_et_ne_recule_pas() {
        let dir = std::env::temp_dir().join(format!("waves-pose-{}", std::process::id()));
        let (home, from) = (dir.join("chez moi"), dir.join("reçu"));
        std::fs::create_dir_all(&from).unwrap();
        let (me, target) = (from.join("WavesMusic (1).exe"), home.join(EXE));
        std::fs::write(&me, "un").unwrap();
        assert_eq!(plan(&target, &me), Plan::First);
        put(&home, &me).unwrap();
        assert_eq!((std::fs::read_to_string(&target).unwrap().as_str(), plan(&target, &me)), ("un", Plan::Open));
        std::fs::write(&me, "deux").unwrap();
        std::fs::write(from.join(crate::update::NOTES), "mieux").unwrap();
        assert_eq!(plan(&target, &me), Plan::Replace);
        put(&home, &me).unwrap();
        put(&home, &me).unwrap();
        assert_eq!(std::fs::read_to_string(&target).unwrap(), "deux");
        assert_eq!(std::fs::read_to_string(home.join(crate::update::NOTES)).unwrap(), "mieux");
        // Un vieux fichier retrouvé dans les téléchargements ne remplace pas une version plus récente.
        std::fs::write(home.join("version.txt"), "999.0.0").unwrap();
        std::fs::write(&me, "vieux").unwrap();
        assert_eq!(plan(&target, &me), Plan::Open);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
