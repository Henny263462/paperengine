use std::path::PathBuf;

/// `%APPDATA%\PaperEngine`, created on first use.
pub fn data_dir() -> PathBuf {
    let base = dirs::config_dir().unwrap_or_else(|| PathBuf::from("."));
    let dir = base.join("PaperEngine");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

fn sub(name: &str) -> PathBuf {
    let dir = data_dir().join(name);
    let _ = std::fs::create_dir_all(&dir);
    dir
}

/// Wallpapers imported by the user live here, one folder each.
pub fn library_dir() -> PathBuf {
    sub("library")
}

/// Staging area for imports that have not passed the scan yet.
pub fn staging_dir() -> PathBuf {
    sub("staging")
}

/// Imports that failed the scan are moved here instead of being deleted.
pub fn quarantine_dir() -> PathBuf {
    sub("quarantine")
}

/// SteamCMD, downloaded on demand for workshop items without the Steam client.
pub fn steamcmd_dir() -> PathBuf {
    sub("steamcmd")
}

pub fn cache_dir() -> PathBuf {
    sub("cache")
}

pub fn config_path() -> PathBuf {
    data_dir().join("config.json")
}

pub fn status_path() -> PathBuf {
    data_dir().join("status.json")
}

pub fn scan_cache_path() -> PathBuf {
    data_dir().join("scan_cache.json")
}

/// Written by the UI to ask the engine to quit; the engine deletes it.
pub fn quit_flag_path() -> PathBuf {
    data_dir().join("quit.flag")
}

pub fn log_path(name: &str) -> PathBuf {
    data_dir().join(format!("{name}.log"))
}
