//! Steam detection: install path, library folders and the Wallpaper Engine
//! workshop content folders (app 431960).
//!
//! PaperEngine never downloads workshop content itself: Steam (or SteamCMD,
//! logged in with the user's own account) does that, which requires owning
//! Wallpaper Engine. We only read what Steam put on disk, and scan it before
//! use.

use std::path::{Path, PathBuf};

use windows::Win32::System::Registry::{HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ, RegGetValueW};
use windows::core::PCWSTR;

use crate::util::wide;

pub const WALLPAPER_ENGINE_APPID: u32 = 431960;

fn reg_string(root: HKEY, key: &str, value: &str) -> Option<String> {
    let k = wide(key);
    let v = wide(value);
    let mut buf = vec![0u16; 1024];
    let mut size = (buf.len() * 2) as u32;
    unsafe {
        RegGetValueW(
            root,
            PCWSTR(k.as_ptr()),
            PCWSTR(v.as_ptr()),
            RRF_RT_REG_SZ,
            None,
            Some(buf.as_mut_ptr() as *mut _),
            Some(&mut size),
        )
        .ok()
        .ok()?;
    }
    let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    Some(String::from_utf16_lossy(&buf[..len]))
}

/// Steam install folder, if Steam is installed.
pub fn steam_root() -> Option<PathBuf> {
    reg_string(HKEY_CURRENT_USER, r"Software\Valve\Steam", "SteamPath")
        .or_else(|| reg_string(HKEY_LOCAL_MACHINE, r"SOFTWARE\WOW6432Node\Valve\Steam", "InstallPath"))
        .map(PathBuf::from)
        .filter(|p| p.is_dir())
}

/// All Steam library folders (from `libraryfolders.vdf`).
pub fn library_folders() -> Vec<PathBuf> {
    let Some(root) = steam_root() else { return Vec::new() };
    let mut out = vec![root.clone()];
    if let Ok(vdf) = std::fs::read_to_string(root.join("steamapps").join("libraryfolders.vdf")) {
        let re = regex::Regex::new(r#""path"\s+"([^"]+)""#).unwrap();
        for cap in re.captures_iter(&vdf) {
            let p = PathBuf::from(cap[1].replace(r"\\", r"\"));
            if p.is_dir() && !out.iter().any(|o| same_path(o, &p)) {
                out.push(p);
            }
        }
    }
    out
}

fn same_path(a: &Path, b: &Path) -> bool {
    let norm = |p: &Path| p.to_string_lossy().to_ascii_lowercase().replace('/', "\\").trim_end_matches('\\').to_string();
    norm(a) == norm(b)
}

/// Workshop folder of PaperEngine's own SteamCMD.
pub fn steamcmd_content_dir() -> PathBuf {
    crate::paths::steamcmd_dir().join("steamapps").join("workshop").join("content").join(WALLPAPER_ENGINE_APPID.to_string())
}

/// Existing `steamapps/workshop/content/431960` folders, Steam's and
/// SteamCMD's.
pub fn workshop_content_dirs() -> Vec<PathBuf> {
    library_folders()
        .into_iter()
        .chain(std::iter::once(crate::paths::steamcmd_dir()))
        .map(|lib| lib.join("steamapps").join("workshop").join("content").join(WALLPAPER_ENGINE_APPID.to_string()))
        .filter(|p| p.is_dir())
        .collect()
}

/// Is Wallpaper Engine itself installed (i.e. owned) in any library?
pub fn wallpaper_engine_installed() -> bool {
    library_folders().iter().any(|lib| {
        lib.join("steamapps").join(format!("appmanifest_{WALLPAPER_ENGINE_APPID}.acf")).is_file()
    })
}

/// Open the Wallpaper Engine workshop in the Steam client (falls back to the
/// browser if Steam is missing).
pub fn open_workshop() {
    let url = if steam_root().is_some() {
        format!("steam://url/SteamWorkshopPage/{WALLPAPER_ENGINE_APPID}")
    } else {
        format!("https://steamcommunity.com/app/{WALLPAPER_ENGINE_APPID}/workshop/")
    };
    let _ = open::that_detached(url);
}

/// Open a single workshop item's page in Steam.
pub fn open_item(id: u64) {
    let url = if steam_root().is_some() {
        format!("steam://url/CommunityFilePage/{id}")
    } else {
        format!("https://steamcommunity.com/sharedfiles/filedetails/?id={id}")
    };
    let _ = open::that_detached(url);
}

/// Summary for the UI.
#[derive(Debug, Clone, Default)]
pub struct SteamInfo {
    pub steam_root: Option<PathBuf>,
    pub libraries: Vec<PathBuf>,
    pub workshop_dirs: Vec<PathBuf>,
    pub wallpaper_engine_installed: bool,
}

pub fn detect() -> SteamInfo {
    SteamInfo {
        steam_root: steam_root(),
        libraries: library_folders(),
        workshop_dirs: workshop_content_dirs(),
        wallpaper_engine_installed: wallpaper_engine_installed(),
    }
}
