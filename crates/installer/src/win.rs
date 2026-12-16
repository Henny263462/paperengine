//! Small Windows helpers: wide strings, known folders, path comparison.

use std::path::{Path, PathBuf};

use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::UI::Shell::{KF_FLAG_DEFAULT, SHGetKnownFolderPath};
use windows::core::GUID;

pub use windows::Win32::UI::Shell::{FOLDERID_Desktop, FOLDERID_LocalAppData, FOLDERID_Programs, FOLDERID_RoamingAppData};

/// NUL-terminated UTF-16.
pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub fn known_folder(id: &GUID) -> Option<PathBuf> {
    // SAFETY: the returned buffer is freed with CoTaskMemFree as documented.
    unsafe {
        let p = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None).ok()?;
        let s = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as *const _));
        s.map(PathBuf::from)
    }
}

/// Lower-case path with `\` separators and no trailing separator, for
/// comparing paths the way the file system does.
fn norm(p: &Path) -> String {
    let s = p.to_string_lossy().replace('/', "\\");
    let s = s.strip_prefix(r"\\?\").unwrap_or(&s).to_lowercase();
    s.trim_end_matches('\\').to_string()
}

pub fn same_path(a: &Path, b: &Path) -> bool {
    norm(a) == norm(b)
}

/// True if `path` is `dir` or lies somewhere below it.
pub fn inside(path: &Path, dir: &Path) -> bool {
    let (p, d) = (norm(path), norm(dir));
    !d.is_empty() && (p == d || p.starts_with(&format!("{d}\\")))
}

/// Path out of a command line such as `"C:\x\y.exe" --flag` or `C:\x\y.exe`.
pub fn command_path(cmd: &str) -> PathBuf {
    let cmd = cmd.trim();
    if let Some(rest) = cmd.strip_prefix('"') {
        PathBuf::from(rest.split('"').next().unwrap_or(""))
    } else {
        PathBuf::from(cmd.split(" -").next().unwrap_or(cmd).split(" /").next().unwrap_or(cmd).trim())
    }
}
