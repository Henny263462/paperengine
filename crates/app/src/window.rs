//! Own title bar: the window has no system caption. The page draws the
//! window buttons, and a subclass tells Windows where the window can be
//! dragged and resized. Moving the window redraws it, so the wallpaper behind
//! the glass stays lined up with the desktop.

use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use std::sync::{Mutex, OnceLock};

use rust_glass::winit::platform::windows::WindowExtWindows;
use rust_glass::winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
use rust_glass::winit::window::Window;
use rust_glass::{Rect, Waker};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{
    DWMSBT_TRANSIENTWINDOW, DWMWA_SYSTEMBACKDROP_TYPE, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND,
    DwmExtendFrameIntoClientArea, DwmSetWindowAttribute,
};
use windows::Win32::UI::Controls::MARGINS;
use windows::Win32::Graphics::Gdi::{ClientToScreen, ScreenToClient};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::{
    GetClientRect, HTBOTTOM, HTBOTTOMLEFT, HTBOTTOMRIGHT, HTCAPTION, HTCLIENT, HTLEFT, HTRIGHT, HTTOP, HTTOPLEFT,
    HTTOPRIGHT, IsZoomed, PostMessageW, SW_MAXIMIZE, SW_MINIMIZE, SW_RESTORE, ShowWindow, WM_CLOSE, WM_MOVE,
    WM_NCHITTEST, WM_SIZE, WM_STYLECHANGING, GWL_STYLE, GetWindowLongW, SetWindowLongW, SetWindowPos, STYLESTRUCT,
    SWP_FRAMECHANGED, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SWP_NOACTIVATE, WS_SYSMENU,
};

static HWND_RAW: AtomicIsize = AtomicIsize::new(0);
/// The window is see-through with the system's frosted backdrop behind it.
static SEE_THROUGH: AtomicBool = AtomicBool::new(false);
static WAKER: OnceLock<Waker> = OnceLock::new();
/// Regions in points: where the window can be dragged, and the parts of them
/// that are buttons.
static REGIONS: Mutex<Regions> = Mutex::new(Regions { drag: Vec::new(), buttons: Vec::new() });

struct Regions {
    drag: Vec<Rect>,
    buttons: Vec<Rect>,
}

fn hwnd() -> Option<HWND> {
    match HWND_RAW.load(Ordering::Relaxed) {
        0 => None,
        h => Some(HWND(h as *mut _)),
    }
}

/// Removes the system title bar and installs the hit testing.
pub fn attach(window: &Window) {
    let Ok(handle) = window.window_handle() else { return };
    let RawWindowHandle::Win32(h) = handle.as_raw() else { return };
    let raw = h.hwnd.get();
    HWND_RAW.store(raw, Ordering::Relaxed);
    window.set_decorations(false);
    window.set_undecorated_shadow(true);
    let hwnd = HWND(raw as *mut _);
    unsafe {
        let pref = DWMWCP_ROUND;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            &pref as *const _ as *const _,
            std::mem::size_of_val(&pref) as u32,
        );
        let _ = SetWindowSubclass(hwnd, Some(subclass), 1, 0);
        // Frosted desktop behind the see-through parts (Acrylic). Needs
        // Windows 11 22H2; older systems keep the drawn background.
        if *crate::TRANSPARENT {
            let m = MARGINS { cxLeftWidth: -1, cxRightWidth: -1, cyTopHeight: -1, cyBottomHeight: -1 };
            let kind = DWMSBT_TRANSIENTWINDOW;
            let ok = DwmExtendFrameIntoClientArea(hwnd, &m).is_ok()
                && DwmSetWindowAttribute(
                    hwnd,
                    DWMWA_SYSTEMBACKDROP_TYPE,
                    &kind as *const _ as *const _,
                    std::mem::size_of_val(&kind) as u32,
                )
                .is_ok();
            SEE_THROUGH.store(ok, Ordering::Relaxed);
            if ok {
                // With the frame extended over the whole window, Windows
                // draws its own caption buttons over ours. They belong to the
                // system menu style, which the subclass keeps off.
                let style = GetWindowLongW(hwnd, GWL_STYLE) as u32 & !WS_SYSMENU.0;
                SetWindowLongW(hwnd, GWL_STYLE, style as i32);
                let _ = SetWindowPos(
                    hwnd,
                    None,
                    0,
                    0,
                    0,
                    0,
                    SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
                );
            } else {
                log::warn!("no system backdrop; the window stays opaque");
            }
        }
    }
}

/// The window shows the frosted desktop where nothing opaque is drawn.
pub fn see_through() -> bool {
    SEE_THROUGH.load(Ordering::Relaxed)
}

pub fn set_waker(w: Option<Waker>) {
    if let Some(w) = w {
        let _ = WAKER.set(w);
    }
}

/// Sets the drag regions and the buttons inside them for this frame.
pub fn set_regions(drag: Vec<Rect>, buttons: Vec<Rect>) {
    if let Ok(mut r) = REGIONS.lock() {
        r.drag = drag;
        r.buttons = buttons;
    }
}

/// Screen position of the client area in pixels, and pixels per point.
pub fn placement() -> Option<(i32, i32, f32)> {
    let hwnd = hwnd()?;
    let mut p = POINT::default();
    unsafe {
        if !ClientToScreen(hwnd, &mut p).as_bool() {
            return None;
        }
        Some((p.x, p.y, GetDpiForWindow(hwnd).max(96) as f32 / 96.0))
    }
}

pub fn is_maximized() -> bool {
    hwnd().is_some_and(|h| unsafe { IsZoomed(h).as_bool() })
}

pub fn minimize() {
    if let Some(h) = hwnd() {
        unsafe {
            let _ = ShowWindow(h, SW_MINIMIZE);
        }
    }
}

pub fn toggle_maximize() {
    if let Some(h) = hwnd() {
        unsafe {
            let _ = ShowWindow(h, if IsZoomed(h).as_bool() { SW_RESTORE } else { SW_MAXIMIZE });
        }
    }
}

pub fn close() {
    if let Some(h) = hwnd() {
        unsafe {
            let _ = PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0));
        }
    }
}

unsafe extern "system" fn subclass(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM, _id: usize, _data: usize) -> LRESULT {
    match msg {
        WM_NCHITTEST => LRESULT(hit_test(hwnd, lp) as isize),
        WM_STYLECHANGING if wp.0 as i32 == GWL_STYLE.0 && see_through() => {
            // winit sets the style again on many changes.
            let st = unsafe { &mut *(lp.0 as *mut STYLESTRUCT) };
            st.styleNew &= !WS_SYSMENU.0;
            unsafe { DefSubclassProc(hwnd, msg, wp, lp) }
        }
        WM_MOVE | WM_SIZE => {
            if let Some(w) = WAKER.get() {
                w.wake();
            }
            unsafe { DefSubclassProc(hwnd, msg, wp, lp) }
        }
        _ => unsafe { DefSubclassProc(hwnd, msg, wp, lp) },
    }
}

fn hit_test(hwnd: HWND, lp: LPARAM) -> u32 {
    let mut p = POINT { x: (lp.0 & 0xFFFF) as i16 as i32, y: ((lp.0 >> 16) & 0xFFFF) as i16 as i32 };
    let mut rc = RECT::default();
    let scale = unsafe {
        let _ = ScreenToClient(hwnd, &mut p);
        let _ = GetClientRect(hwnd, &mut rc);
        GetDpiForWindow(hwnd).max(96) as f32 / 96.0
    };
    if !unsafe { IsZoomed(hwnd).as_bool() } {
        let b = (6.0 * scale).round() as i32;
        let c = (14.0 * scale).round() as i32;
        let (l, r, t, bo) = (p.x < b, p.x >= rc.right - b, p.y < b, p.y >= rc.bottom - b);
        let (lc, rcn, tc, bc) = (p.x < c, p.x >= rc.right - c, p.y < c, p.y >= rc.bottom - c);
        let code = if (t && lc) || (l && tc) {
            HTTOPLEFT
        } else if (t && rcn) || (r && tc) {
            HTTOPRIGHT
        } else if (bo && lc) || (l && bc) {
            HTBOTTOMLEFT
        } else if (bo && rcn) || (r && bc) {
            HTBOTTOMRIGHT
        } else if l {
            HTLEFT
        } else if r {
            HTRIGHT
        } else if t {
            HTTOP
        } else if bo {
            HTBOTTOM
        } else {
            HTCLIENT
        };
        if code != HTCLIENT {
            return code;
        }
    }
    let pt = rust_glass::vec2(p.x as f32 / scale, p.y as f32 / scale);
    let Ok(r) = REGIONS.lock() else { return HTCLIENT };
    if r.buttons.iter().any(|b| b.contains(pt)) {
        return HTCLIENT;
    }
    if r.drag.iter().any(|d| d.contains(pt)) { HTCAPTION } else { HTCLIENT }
}
