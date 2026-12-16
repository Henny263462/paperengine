//! Workshop downloads without the Steam client, through Valve's SteamCMD.
//!
//! SteamCMD runs in its own console window. The user types their password
//! and Steam Guard code there, so PaperEngine never sees them. Steam only
//! hands out the files if the account owns Wallpaper Engine.

use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::Command;

use paperengine_core::{paths, steam};

const ZIP_URL: &str = "https://steamcdn-a.akamaihd.net/client/installer/steamcmd.zip";
const CREATE_NEW_CONSOLE: u32 = 0x0000_0010;

pub fn exe() -> PathBuf {
    paths::steamcmd_dir().join("steamcmd.exe")
}

/// Downloads and unpacks SteamCMD on first use.
fn ensure() -> anyhow::Result<PathBuf> {
    let exe = exe();
    if exe.is_file() {
        return Ok(exe);
    }
    let zip_path = paths::steamcmd_dir().join("steamcmd.zip");
    super::http::get_to_file(ZIP_URL, &zip_path)?;
    let mut zip = zip::ZipArchive::new(std::fs::File::open(&zip_path)?)?;
    let mut entry = zip.by_name("steamcmd.exe")?;
    let mut out = std::fs::File::create(&exe)?;
    std::io::copy(&mut entry, &mut out)?;
    drop(out);
    let _ = std::fs::remove_file(&zip_path);
    Ok(exe)
}

/// Downloads one workshop item and waits until SteamCMD exits. Returns the
/// item's folder.
pub fn download(user: &str, id: u64) -> anyhow::Result<PathBuf> {
    let user = user.trim();
    anyhow::ensure!(!user.is_empty(), "Kein Steam-Benutzername eingetragen");
    anyhow::ensure!(
        user.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-' || c == '.'),
        "Ungültiger Steam-Benutzername"
    );
    let exe = ensure()?;
    let status = Command::new(&exe)
        .current_dir(paths::steamcmd_dir())
        .args(["+login", user, "+workshop_download_item"])
        .arg(steam::WALLPAPER_ENGINE_APPID.to_string())
        .arg(id.to_string())
        .arg("+quit")
        .creation_flags(CREATE_NEW_CONSOLE)
        .status()?;
    let dir = steam::steamcmd_content_dir().join(id.to_string());
    if dir.is_dir() && std::fs::read_dir(&dir).is_ok_and(|mut d| d.next().is_some()) {
        return Ok(dir);
    }
    anyhow::bail!(
        "SteamCMD hat nichts geladen (Code {}). Steam liefert Workshop-Dateien nur an Konten, die Wallpaper Engine besitzen.",
        status.code().unwrap_or(-1)
    )
}
