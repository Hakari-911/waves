//! L'app Spotify officielle comme lecteur de ce PC, et les mesures qui la comparent à Soloist.
use crate::model::Device;
use std::path::PathBuf;
use std::process::Command;
use std::time::Instant;

pub const DOWNLOAD_PAGE: &str = "https://www.spotify.com/download/windows/";
const APP: &str = "Spotify.exe";
const SOLOIST: &str = "soloist.exe";

pub fn find() -> Option<PathBuf> {
    let at = |var: &str, rest: &str| std::env::var_os(var).map(|d| PathBuf::from(d).join(rest));
    // Version du site, puis celle du Microsoft Store.
    let site = at("APPDATA", "Spotify\\Spotify.exe").filter(|p| p.is_file());
    // L'alias du Store est un lien spécial, que `is_file` ne sait pas suivre.
    site.or_else(|| at("LOCALAPPDATA", "Microsoft\\WindowsApps\\Spotify.exe").filter(|p| p.symlink_metadata().is_ok()))
}
/// Ouvre l'app, réduite ou non, sauf si elle tourne déjà.
pub fn open(small: bool) -> Result<(), String> {
    if !processes(APP).is_empty() {
        return Ok(());
    }
    let exe = find().ok_or("L'app Spotify n'est pas installée sur ce PC.")?;
    Command::new(exe).args(small.then_some("--minimized")).spawn().map(drop).map_err(|e| format!("L'app Spotify ne s'ouvre pas : {e}"))
}
/// L'app Spotify de ce PC parmi les appareils du compte : elle porte le nom de l'ordinateur.
pub fn pick<'a>(list: &'a [Device], pc: &str) -> Option<&'a Device> {
    let mut computers = list.iter().filter(|d| d.kind == "Computer" && d.name != crate::soloist::DEVICE_NAME && !d.name.starts_with("Web Player"));
    let named = computers.clone().find(|d| !pc.is_empty() && d.name.eq_ignore_ascii_case(pc));
    // Un autre nom reste possible ; s'il n'y a qu'un ordinateur, il n'y a pas de doute.
    named.or_else(|| computers.next().filter(|_| computers.next().is_none()))
}
pub fn pc_name() -> String {
    std::env::var("COMPUTERNAME").unwrap_or_default()
}

/// Ce que coûte un lecteur, tous ses processus réunis.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Usage {
    pub ram_mb: f32,
    /// Part de tout le processeur, en pour cent. Connue à partir de la deuxième mesure.
    pub cpu: Option<f32>,
}
#[derive(Clone, Copy, Debug, Default)]
pub struct Report {
    pub soloist: Option<Usage>,
    pub app: Option<Usage>,
    pub total_mb: f32,
    pub soloist_disk_mb: Option<f32>,
    pub app_disk_mb: Option<f32>,
}
#[derive(Default)]
pub struct Meter {
    last: Option<(Instant, [Option<f64>; 2])>,
    disk: Option<[Option<f32>; 2]>,
}
impl Meter {
    pub fn read(&mut self) -> Report {
        let now = Instant::now();
        let raw = [SOLOIST, APP].map(cost);
        let cores = std::thread::available_parallelism().map_or(1, |n| n.get()) as f64;
        let usage = |i: usize| {
            let (ram_mb, busy) = raw[i]?;
            let cpu = self.last.as_ref().and_then(|(at, old)| {
                let gone = now.duration_since(*at).as_secs_f64();
                // Un processus fermé entre-temps ferait un total négatif.
                (gone > 0.5).then_some(((busy - old[i]?) / gone / cores * 100.0).max(0.0) as f32)
            });
            Some(Usage { ram_mb, cpu })
        };
        let (soloist, app) = (usage(0), usage(1));
        self.last = Some((now, raw.map(|r| r.map(|x| x.1))));
        let [soloist_disk_mb, app_disk_mb] = *self.disk.get_or_insert_with(|| {
            let site = find().filter(|p| p.is_file()).and_then(|p| p.parent().map(folder));
            [crate::soloist::find(None).and_then(|p| std::fs::metadata(p).ok()).map(|m| mb(m.len() as f64)), site.map(|b| mb(b as f64))]
        });
        Report { soloist, app, total_mb: total(), soloist_disk_mb, app_disk_mb }
    }
}
fn mb(bytes: f64) -> f32 {
    (bytes / 1048576.0) as f32
}
fn folder(dir: &std::path::Path) -> u64 {
    std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| match e.metadata() {
        Ok(m) if m.is_dir() => folder(&e.path()),
        Ok(m) => m.len(),
        Err(_) => 0,
    }).sum()
}

#[cfg(windows)]
fn processes(name: &str) -> Vec<u32> {
    use windows_sys::Win32::{Foundation::*, System::Diagnostics::ToolHelp::*};
    let mut out = vec![];
    // SAFETY : la structure reçoit sa taille avant l'appel, et la poignée est rendue à la fin.
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap == INVALID_HANDLE_VALUE {
            return out;
        }
        let mut e: PROCESSENTRY32W = std::mem::zeroed();
        e.dwSize = size_of::<PROCESSENTRY32W>() as u32;
        let mut more = Process32FirstW(snap, &mut e);
        while more != 0 {
            let n = e.szExeFile.iter().position(|c| *c == 0).unwrap_or(e.szExeFile.len());
            if String::from_utf16_lossy(&e.szExeFile[..n]).eq_ignore_ascii_case(name) {
                out.push(e.th32ProcessID);
            }
            more = Process32NextW(snap, &mut e);
        }
        CloseHandle(snap);
    }
    out
}
/// Nom du programme d'un processus, en minuscules ; vide s'il ne se laisse pas lire.
pub fn exe_of(pid: u32) -> String {
    crate::games::file(&path_of(pid))
}
#[cfg(not(windows))]
pub fn path_of(_: u32) -> PathBuf {
    PathBuf::new()
}
#[cfg(windows)]
pub fn path_of(pid: u32) -> PathBuf {
    use windows_sys::Win32::{Foundation::*, System::Threading::*};
    let (mut buf, mut n) = ([0u16; 1024], 1024);
    // SAFETY : la taille donnée est celle du tampon, et la poignée est rendue.
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if h.is_null() {
            return PathBuf::new();
        }
        if QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, buf.as_mut_ptr(), &mut n) == 0 {
            n = 0;
        }
        CloseHandle(h);
    }
    String::from_utf16_lossy(&buf[..n as usize]).into()
}
/// Mémoire propre au programme (Mo) et temps de processeur (s). `None` : il ne tourne pas.
#[cfg(windows)]
fn cost(name: &str) -> Option<(f32, f64)> {
    use windows_sys::Win32::{Foundation::*, System::{ProcessStatus::*, Threading::*}};
    let (mut bytes, mut busy, mut seen) = (0.0, 0.0, false);
    for id in processes(name) {
        // SAFETY : chaque structure est à nous, sa taille est exacte, et la poignée est rendue.
        unsafe {
            let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, id);
            if h.is_null() {
                continue;
            }
            let mut m: PROCESS_MEMORY_COUNTERS_EX2 = std::mem::zeroed();
            let full = size_of::<PROCESS_MEMORY_COUNTERS_EX2>() as u32;
            let short = size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32;
            // La mémoire partagée entre processus compterait plusieurs fois ; les anciens Windows ne la séparent pas.
            if K32GetProcessMemoryInfo(h, (&raw mut m).cast(), full) != 0 {
                (bytes, seen) = (bytes + m.PrivateWorkingSetSize as f64, true);
            } else if K32GetProcessMemoryInfo(h, (&raw mut m).cast(), short) != 0 {
                (bytes, seen) = (bytes + m.PrivateUsage as f64, true);
            }
            let mut t: [FILETIME; 4] = std::mem::zeroed();
            let [a, b, kernel, user] = &mut t;
            if GetProcessTimes(h, a, b, kernel, user) != 0 {
                let s = |f: &FILETIME| ((f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64) as f64 / 1e7;
                busy += s(kernel) + s(user);
            }
            CloseHandle(h);
        }
    }
    seen.then_some((mb(bytes), busy))
}
#[cfg(windows)]
fn total() -> f32 {
    use windows_sys::Win32::System::SystemInformation::*;
    // SAFETY : la structure reçoit sa taille avant l'appel.
    unsafe {
        let mut m: MEMORYSTATUSEX = std::mem::zeroed();
        m.dwLength = size_of::<MEMORYSTATUSEX>() as u32;
        if GlobalMemoryStatusEx(&mut m) != 0 { mb(m.ullTotalPhys as f64) } else { 0.0 }
    }
}
#[cfg(not(windows))]
fn processes(_: &str) -> Vec<u32> {
    vec![]
}
#[cfg(not(windows))]
fn cost(_: &str) -> Option<(f32, f64)> {
    None
}
#[cfg(not(windows))]
fn total() -> f32 {
    0.0
}

#[cfg(test)]
mod tests {
    use super::*;
    fn d(name: &str, kind: &str) -> Device {
        Device { id: name.to_lowercase(), name: name.into(), kind: kind.into(), active: false }
    }
    #[test]
    fn reconnait_l_app_de_ce_pc() {
        let list = [d("Waves", "Computer"), d("Téléphone", "Smartphone"), d("Web Player (Chrome)", "Computer"), d("Portable", "Computer"), d("BUREAU-1", "Computer")];
        assert_eq!(pick(&list, "bureau-1").unwrap().name, "BUREAU-1");
        assert!(pick(&list, "inconnu").is_none(), "deux ordinateurs possibles : ne pas deviner");
        assert_eq!(pick(&list[..4], "inconnu").unwrap().name, "Portable");
        assert!(pick(&list[..3], "bureau-1").is_none(), "ni Soloist, ni un navigateur, ni un téléphone");
    }
    #[cfg(windows)]
    #[test]
    fn mesure_un_vrai_programme() {
        let me = std::env::current_exe().unwrap().file_name().unwrap().to_string_lossy().into_owned();
        assert!(processes(&me).contains(&std::process::id()));
        let (ram, busy) = cost(&me).unwrap();
        assert!((1.0..4000.0).contains(&ram) && busy >= 0.0, "{ram} Mo");
        assert!(total() > ram && cost("rien-de-tel.exe").is_none());
    }
}
