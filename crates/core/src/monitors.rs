//! Monitor enumeration shared by engine and UI, so both use the same ids.
//! Coordinates are physical pixels (both processes are per-monitor DPI aware
//! through winit).

use serde::{Deserialize, Serialize};
use windows::Win32::Foundation::{LPARAM, RECT};
use windows::Win32::Graphics::Gdi::{
    DISPLAY_DEVICEW, EnumDisplayDevicesW, EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR,
    MONITORINFO, MONITORINFOEXW,
};
use windows::core::{BOOL, PCWSTR};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MonitorInfo {
    /// Device name, e.g. `\\.\DISPLAY1`.
    pub id: String,
    /// Friendly adapter/monitor name.
    pub name: String,
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub primary: bool,
}

impl MonitorInfo {
    pub fn short_name(&self) -> String {
        let n = self.id.trim_start_matches(r"\\.\").replace("DISPLAY", "Monitor ");
        if self.primary { format!("{n} (Haupt)") } else { n }
    }
}

const MONITORINFOF_PRIMARY: u32 = 1;

unsafe extern "system" fn enum_proc(hmon: HMONITOR, _hdc: HDC, _rect: *mut RECT, data: LPARAM) -> BOOL {
    let list = unsafe { &mut *(data.0 as *mut Vec<MonitorInfo>) };
    let mut info = MONITORINFOEXW::default();
    info.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;
    if unsafe { GetMonitorInfoW(hmon, &mut info as *mut MONITORINFOEXW as *mut MONITORINFO) }.as_bool() {
        let len = info.szDevice.iter().position(|&c| c == 0).unwrap_or(info.szDevice.len());
        let id = String::from_utf16_lossy(&info.szDevice[..len]);
        let r = info.monitorInfo.rcMonitor;
        let mut dd = DISPLAY_DEVICEW { cb: std::mem::size_of::<DISPLAY_DEVICEW>() as u32, ..Default::default() };
        let name = if unsafe { EnumDisplayDevicesW(PCWSTR(info.szDevice.as_ptr()), 0, &mut dd, 0) }.as_bool() {
            let l = dd.DeviceString.iter().position(|&c| c == 0).unwrap_or(dd.DeviceString.len());
            String::from_utf16_lossy(&dd.DeviceString[..l])
        } else {
            id.clone()
        };
        list.push(MonitorInfo {
            id,
            name,
            x: r.left,
            y: r.top,
            width: r.right - r.left,
            height: r.bottom - r.top,
            primary: info.monitorInfo.dwFlags & MONITORINFOF_PRIMARY != 0,
        });
    }
    BOOL(1)
}

/// All active monitors, primary first, then left to right.
pub fn enumerate() -> Vec<MonitorInfo> {
    let mut list: Vec<MonitorInfo> = Vec::new();
    unsafe {
        let _ = EnumDisplayMonitors(None, None, Some(enum_proc), LPARAM(&mut list as *mut _ as isize));
    }
    list.sort_by_key(|m| (!m.primary, m.x, m.y));
    list
}

/// Bounding box of all monitors: (x, y, width, height).
pub fn virtual_bounds(monitors: &[MonitorInfo]) -> (i32, i32, i32, i32) {
    if monitors.is_empty() {
        return (0, 0, 1920, 1080);
    }
    let l = monitors.iter().map(|m| m.x).min().unwrap();
    let t = monitors.iter().map(|m| m.y).min().unwrap();
    let r = monitors.iter().map(|m| m.x + m.width).max().unwrap();
    let b = monitors.iter().map(|m| m.y + m.height).max().unwrap();
    (l, t, r - l, b - t)
}
