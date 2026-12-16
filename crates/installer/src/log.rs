//! Appends to `%TEMP%\PaperEngine-Setup.log`. The installer has no console,
//! so this is where silent runs and failures can be read back.

use std::io::Write;

pub fn path() -> std::path::PathBuf {
    std::env::temp_dir().join("PaperEngine-Setup.log")
}

pub fn info(msg: &str) {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let pid = std::process::id();
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(path()) {
        let _ = writeln!(f, "[{secs} {pid}] {msg}");
    }
}
