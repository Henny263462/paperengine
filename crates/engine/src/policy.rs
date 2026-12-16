//! Auto-pause rules: fullscreen apps, maximized windows, battery.

use std::collections::HashMap;

use paperengine_core::config::Performance;
use paperengine_core::monitors::MonitorInfo;
use windows::Win32::Foundation::{HWND, LPARAM, RECT};
use windows::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute};
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::BOOL;

fn class_name(hwnd: HWND) -> String {
    let mut buf = [0u16; 128];
    let n = unsafe { GetClassNameW(hwnd, &mut buf) };
    String::from_utf16_lossy(&buf[..n.max(0) as usize])
}

fn is_shell(hwnd: HWND) -> bool {
    matches!(
        class_name(hwnd).as_str(),
        "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd" | "Windows.UI.Core.CoreWindow" | "XamlExplorerHostIslandWindow"
    )
}

fn is_cloaked(hwnd: HWND) -> bool {
    let mut cloaked: u32 = 0;
    unsafe { DwmGetWindowAttribute(hwnd, DWMWA_CLOAKED, &mut cloaked as *mut u32 as *mut _, 4) }.is_ok() && cloaked != 0
}

fn window_rect(hwnd: HWND) -> Option<RECT> {
    let mut r = RECT::default();
    unsafe { GetWindowRect(hwnd, &mut r) }.ok().map(|_| r)
}

fn monitor_of(r: &RECT, monitors: &[MonitorInfo]) -> Option<usize> {
    let cx = (r.left + r.right) / 2;
    let cy = (r.top + r.bottom) / 2;
    monitors.iter().position(|m| cx >= m.x && cx < m.x + m.width && cy >= m.y && cy < m.y + m.height)
}

fn covers(r: &RECT, m: &MonitorInfo) -> bool {
    r.left <= m.x && r.top <= m.y && r.right >= m.x + m.width && r.bottom >= m.y + m.height
}

pub fn on_battery() -> bool {
    let mut s = SYSTEM_POWER_STATUS::default();
    unsafe { GetSystemPowerStatus(&mut s) }.is_ok() && s.ACLineStatus == 0
}

struct EnumCtx<'a> {
    monitors: &'a [MonitorInfo],
    own: &'a [isize],
    maximized: Vec<bool>,
}

unsafe extern "system" fn enum_max(hwnd: HWND, data: LPARAM) -> BOOL {
    let ctx = unsafe { &mut *(data.0 as *mut EnumCtx) };
    unsafe {
        if IsWindowVisible(hwnd).as_bool() && IsZoomed(hwnd).as_bool() && !IsIconic(hwnd).as_bool() && !is_cloaked(hwnd) && !ctx.own.contains(&(hwnd.0 as isize)) && !is_shell(hwnd) {
            if let Some(i) = window_rect(hwnd).and_then(|r| monitor_of(&r, ctx.monitors)) {
                ctx.maximized[i] = true;
            }
        }
    }
    BOOL(1)
}

/// Pause reason per monitor id (None = may play).
pub fn evaluate(perf: &Performance, user_paused: bool, monitors: &[MonitorInfo], own: &[isize]) -> HashMap<String, Option<String>> {
    let mut out: HashMap<String, Option<String>> = monitors.iter().map(|m| (m.id.clone(), None)).collect();
    let global = if user_paused {
        Some("Pausiert".to_string())
    } else if perf.pause_on_battery && on_battery() {
        Some("Akkubetrieb".to_string())
    } else {
        None
    };
    if let Some(g) = global {
        for v in out.values_mut() {
            *v = Some(g.clone());
        }
        return out;
    }
    if perf.pause_on_fullscreen {
        let fg = unsafe { GetForegroundWindow() };
        if !fg.is_invalid() && !is_shell(fg) && !own.contains(&(fg.0 as isize)) {
            if let Some(r) = window_rect(fg) {
                if let Some(i) = monitor_of(&r, monitors) {
                    if covers(&r, &monitors[i]) {
                        out.insert(monitors[i].id.clone(), Some("Vollbild-Anwendung".into()));
                    }
                }
            }
        }
    }
    if perf.pause_on_maximized {
        let mut ctx = EnumCtx { monitors, own, maximized: vec![false; monitors.len()] };
        unsafe {
            let _ = EnumWindows(Some(enum_max), LPARAM(&mut ctx as *mut _ as isize));
        }
        for (i, m) in monitors.iter().enumerate() {
            if ctx.maximized[i] && out[&m.id].is_none() {
                out.insert(m.id.clone(), Some("Maximiertes Fenster".into()));
            }
        }
    }
    out
}

/// Normalised cursor position (0..1) inside a screen rect.
pub fn cursor_in(x: i32, y: i32, w: i32, h: i32) -> [f32; 2] {
    let mut p = windows::Win32::Foundation::POINT::default();
    unsafe {
        let _ = GetCursorPos(&mut p);
    }
    [((p.x - x) as f32 / w.max(1) as f32).clamp(0.0, 1.0), ((p.y - y) as f32 / h.max(1) as f32).clamp(0.0, 1.0)]
}
