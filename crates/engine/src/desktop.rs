//! Putting windows behind the desktop icons.
//!
//! Classic Windows 10/11: sending 0x052C to `Progman` spawns a `WorkerW`
//! window behind the one hosting `SHELLDLL_DefView` (the icons); wallpaper
//! windows become children of that WorkerW.
//!
//! Windows 11 24H2+ ("raised desktop"): `SHELLDLL_DefView` stays inside
//! `Progman` and the `WorkerW` becomes a child of `Progman`. Wallpaper
//! windows are made children of `Progman`, Z-ordered between the icon view
//! (above) and the WorkerW (below).

use windows::Win32::Foundation::{HWND, LPARAM, POINT, WPARAM};
use windows::Win32::Graphics::Gdi::ScreenToClient;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{BOOL, PCWSTR, w};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Raised,
    Classic,
}

#[derive(Debug, Clone, Copy)]
pub struct Desktop {
    pub mode: Mode,
    pub progman: HWND,
    pub defview: HWND,
    /// Classic: the parent. Raised: the WorkerW below our windows.
    pub workerw: HWND,
}

unsafe impl Send for Desktop {}

impl Desktop {
    pub fn parent(&self) -> HWND {
        match self.mode {
            Mode::Raised => self.progman,
            Mode::Classic => self.workerw,
        }
    }

    pub fn is_valid(&self) -> bool {
        unsafe { IsWindow(Some(self.parent())).as_bool() }
    }

    pub fn mode_name(&self) -> &'static str {
        match self.mode {
            Mode::Raised => "raised",
            Mode::Classic => "classic",
        }
    }
}

fn find_child(parent: Option<HWND>, after: Option<HWND>, class: PCWSTR) -> Option<HWND> {
    unsafe { FindWindowExW(parent, after, class, PCWSTR::null()) }.ok().filter(|h| !h.is_invalid())
}

unsafe extern "system" fn find_defview_host(hwnd: HWND, data: LPARAM) -> BOOL {
    let out = unsafe { &mut *(data.0 as *mut Option<HWND>) };
    if find_child(Some(hwnd), None, w!("SHELLDLL_DefView")).is_some() {
        *out = Some(hwnd);
        return BOOL(0);
    }
    BOOL(1)
}

/// Locate (and if needed spawn) the desktop windows.
pub fn locate() -> Option<Desktop> {
    unsafe {
        let progman = FindWindowW(w!("Progman"), PCWSTR::null()).ok().filter(|h| !h.is_invalid())?;
        // Ask Explorer to create the WorkerW. Both variants are used in the
        // wild; 0xD/0x1 is what newer builds need.
        let mut res = 0usize;
        let _ = SendMessageTimeoutW(progman, 0x052C, WPARAM(0xD), LPARAM(0x1), SMTO_NORMAL, 1000, Some(&mut res));
        let _ = SendMessageTimeoutW(progman, 0x052C, WPARAM(0), LPARAM(0), SMTO_NORMAL, 1000, Some(&mut res));

        if let (Some(defview), Some(workerw)) = (
            find_child(Some(progman), None, w!("SHELLDLL_DefView")),
            find_child(Some(progman), None, w!("WorkerW")),
        ) {
            return Some(Desktop { mode: Mode::Raised, progman, defview, workerw });
        }

        let mut host: Option<HWND> = None;
        let _ = EnumWindows(Some(find_defview_host), LPARAM(&mut host as *mut _ as isize));
        let host = host?;
        let defview = find_child(Some(host), None, w!("SHELLDLL_DefView"))?;
        let workerw = find_child(None, Some(host), w!("WorkerW"))?;
        Some(Desktop { mode: Mode::Classic, progman, defview, workerw })
    }
}

/// Re-parent `hwnd` into the desktop and place it at the screen rect.
pub fn attach(hwnd: HWND, desk: &Desktop, x: i32, y: i32, w: i32, h: i32) {
    unsafe {
        let style = GetWindowLongPtrW(hwnd, GWL_STYLE) as u32;
        let new_style = (style | WS_CHILD.0 | WS_VISIBLE.0 | WS_CLIPCHILDREN.0)
            & !(WS_POPUP.0 | WS_CAPTION.0 | WS_THICKFRAME.0 | WS_SYSMENU.0 | WS_MAXIMIZEBOX.0 | WS_MINIMIZEBOX.0);
        SetWindowLongPtrW(hwnd, GWL_STYLE, new_style as isize);
        let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32;
        let new_ex = (ex | WS_EX_NOACTIVATE.0 | WS_EX_TOOLWINDOW.0) & !(WS_EX_APPWINDOW.0);
        SetWindowLongPtrW(hwnd, GWL_EXSTYLE, new_ex as isize);

        let parent = desk.parent();
        let _ = SetParent(hwnd, Some(parent));
        place(hwnd, desk, x, y, w, h);
        let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
    }
}

/// Move/resize an attached window to a screen rect (converted to parent
/// client coordinates) and fix the Z order.
pub fn place(hwnd: HWND, desk: &Desktop, x: i32, y: i32, w: i32, h: i32) {
    unsafe {
        let mut pt = POINT { x, y };
        let _ = ScreenToClient(desk.parent(), &mut pt);
        match desk.mode {
            Mode::Raised => {
                // Below the icon view ...
                let _ = SetWindowPos(hwnd, Some(desk.defview), pt.x, pt.y, w, h, SWP_NOACTIVATE | SWP_SHOWWINDOW);
                // ... and the WorkerW (static wallpaper) below all of our
                // windows (with several monitors there are several of us).
                let _ = SetWindowPos(desk.workerw, Some(HWND_BOTTOM), 0, 0, 0, 0, SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE);
            }
            Mode::Classic => {
                let _ = SetWindowPos(hwnd, Some(HWND_TOP), pt.x, pt.y, w, h, SWP_NOACTIVATE | SWP_SHOWWINDOW);
            }
        }
    }
}

/// Force Explorer to repaint the normal wallpaper (after we exit).
pub fn refresh_wallpaper() {
    unsafe {
        let mut buf = [0u16; 520];
        if SystemParametersInfoW(SPI_GETDESKWALLPAPER, buf.len() as u32, Some(buf.as_mut_ptr() as *mut _), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0)).is_ok() {
            let _ = SystemParametersInfoW(SPI_SETDESKWALLPAPER, 0, Some(buf.as_mut_ptr() as *mut _), SPIF_SENDCHANGE);
        }
    }
}
