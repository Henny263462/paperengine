//! Values under HKEY_CURRENT_USER.

use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, WIN32_ERROR};
use windows::Win32::System::Registry::*;
use windows::core::PCWSTR;

use crate::win::wide;

pub const UNINSTALL_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\PaperEngine";
pub const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
/// Same name `paperengine_core::config::set_autostart` uses.
pub const RUN_VALUE: &str = "PaperEngine";

fn check(e: WIN32_ERROR, what: &str) -> Result<(), String> {
    if e.is_ok() { Ok(()) } else { Err(format!("{what}: {}", windows::core::Error::from(e.to_hresult()).message())) }
}

/// An open key, closed on drop.
pub struct Key(HKEY);

impl Drop for Key {
    fn drop(&mut self) {
        // SAFETY: the handle came from RegCreateKeyExW and is closed once.
        unsafe {
            let _ = RegCloseKey(self.0);
        }
    }
}

impl Key {
    /// Opens or creates `path` for writing.
    pub fn create(path: &str) -> Result<Key, String> {
        let p = wide(path);
        let mut h = HKEY::default();
        // SAFETY: valid NUL-terminated string and out pointer.
        let e = unsafe {
            RegCreateKeyExW(HKEY_CURRENT_USER, PCWSTR(p.as_ptr()), None, PCWSTR::null(), REG_OPTION_NON_VOLATILE, KEY_READ | KEY_WRITE, None, &mut h, None)
        };
        check(e, &format!("Registry key {path}"))?;
        Ok(Key(h))
    }

    pub fn set_sz(&self, name: &str, value: &str) -> Result<(), String> {
        let n = wide(name);
        let v = wide(value);
        // SAFETY: the byte view covers the UTF-16 buffer including its NUL.
        let bytes = unsafe { std::slice::from_raw_parts(v.as_ptr() as *const u8, v.len() * 2) };
        check(unsafe { RegSetValueExW(self.0, PCWSTR(n.as_ptr()), None, REG_SZ, Some(bytes)) }, name)
    }

    pub fn set_dword(&self, name: &str, value: u32) -> Result<(), String> {
        let n = wide(name);
        check(unsafe { RegSetValueExW(self.0, PCWSTR(n.as_ptr()), None, REG_DWORD, Some(&value.to_le_bytes())) }, name)
    }

    /// Deletes a value. A value that is not there is fine.
    pub fn delete_value(&self, name: &str) -> Result<(), String> {
        let n = wide(name);
        let e = unsafe { RegDeleteValueW(self.0, PCWSTR(n.as_ptr())) };
        if e == ERROR_FILE_NOT_FOUND { Ok(()) } else { check(e, name) }
    }
}

/// Reads a string value of `HKCU\path`.
pub fn get_sz(path: &str, name: &str) -> Option<String> {
    let p = wide(path);
    let n = wide(name);
    let mut len = 0u32;
    // SAFETY: first call asks for the size, second fills a buffer that big.
    unsafe {
        let flags = RRF_RT_REG_SZ | RRF_RT_REG_EXPAND_SZ | RRF_NOEXPAND;
        RegGetValueW(HKEY_CURRENT_USER, PCWSTR(p.as_ptr()), PCWSTR(n.as_ptr()), flags, None, None, Some(&mut len)).ok().ok()?;
        let mut buf = vec![0u16; (len as usize).div_ceil(2)];
        RegGetValueW(
            HKEY_CURRENT_USER,
            PCWSTR(p.as_ptr()),
            PCWSTR(n.as_ptr()),
            flags,
            None,
            Some(buf.as_mut_ptr() as *mut _),
            Some(&mut len),
        )
        .ok()
        .ok()?;
        let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        Some(String::from_utf16_lossy(&buf[..end]))
    }
}

/// Deletes `HKCU\path` with everything below it. A missing key is fine.
pub fn delete_tree(path: &str) -> Result<(), String> {
    let p = wide(path);
    let e = unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, PCWSTR(p.as_ptr())) };
    if e == ERROR_FILE_NOT_FOUND {
        return Ok(());
    }
    check(e, path)?;
    // RegDeleteTreeW empties the key; remove the key itself as well.
    let e = unsafe { RegDeleteKeyW(HKEY_CURRENT_USER, PCWSTR(p.as_ptr())) };
    if e == ERROR_FILE_NOT_FOUND { Ok(()) } else { check(e, path) }
}
