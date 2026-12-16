//! `.lnk` shortcuts through the shell's `IShellLinkW`.

use std::path::{Path, PathBuf};

use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize, IPersistFile, STGM_READ,
};
use windows::Win32::UI::Shell::{IShellLinkW, SLGP_RAWPATH, ShellLink};
use windows::core::{HSTRING, Interface};

/// COM for the current thread, released on drop.
pub struct Com(bool);

impl Com {
    pub fn init() -> Com {
        // SAFETY: balanced by CoUninitialize in Drop when it succeeded.
        Com(unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.is_ok())
    }
}

impl Drop for Com {
    fn drop(&mut self) {
        if self.0 {
            // SAFETY: matches the successful CoInitializeEx above.
            unsafe { CoUninitialize() };
        }
    }
}

fn err(what: &str, e: windows::core::Error) -> String {
    format!("{what}: {}", e.message())
}

/// Writes `lnk` pointing at `target`, with the icon taken from `icon`.
/// Needs [`Com`] on this thread.
pub fn create(lnk: &Path, target: &Path, icon: &Path, description: &str) -> Result<(), String> {
    if let Some(parent) = lnk.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
    }
    let what = format!("Verknüpfung {}", lnk.display());
    // SAFETY: plain COM calls on interfaces we own.
    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).map_err(|e| err(&what, e))?;
        link.SetPath(&HSTRING::from(target.as_os_str())).map_err(|e| err(&what, e))?;
        if let Some(dir) = target.parent() {
            link.SetWorkingDirectory(&HSTRING::from(dir.as_os_str())).map_err(|e| err(&what, e))?;
        }
        link.SetDescription(&HSTRING::from(description)).map_err(|e| err(&what, e))?;
        link.SetIconLocation(&HSTRING::from(icon.as_os_str()), 0).map_err(|e| err(&what, e))?;
        let file: IPersistFile = link.cast().map_err(|e| err(&what, e))?;
        file.Save(&HSTRING::from(lnk.as_os_str()), true).map_err(|e| err(&what, e))?;
    }
    Ok(())
}

/// Where `lnk` points, if it is a readable shortcut.
pub fn target_of(lnk: &Path) -> Option<PathBuf> {
    if !lnk.exists() {
        return None;
    }
    // SAFETY: plain COM calls; the buffer outlives GetPath.
    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
        let file: IPersistFile = link.cast().ok()?;
        file.Load(&HSTRING::from(lnk.as_os_str()), STGM_READ).ok()?;
        let mut buf = [0u16; 1024];
        link.GetPath(&mut buf, std::ptr::null_mut(), SLGP_RAWPATH.0 as u32).ok()?;
        let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        Some(PathBuf::from(String::from_utf16_lossy(&buf[..end])))
    }
}

pub fn points_into(lnk: &Path, dir: &Path) -> bool {
    target_of(lnk).is_some_and(|t| crate::win::inside(&t, dir))
}

/// Removes `lnk` if it points into `dir`. Shortcuts of the same name that
/// point elsewhere are not ours and stay.
pub fn remove_if_ours(lnk: &Path, dir: &Path) -> Result<(), String> {
    if points_into(lnk, dir) {
        std::fs::remove_file(lnk).map_err(|e| format!("{}: {e}", lnk.display()))?;
    }
    Ok(())
}
