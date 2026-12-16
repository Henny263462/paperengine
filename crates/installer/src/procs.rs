//! Stops PaperEngine processes that run from the install folder, so their
//! files can be replaced or removed. Processes elsewhere (a development
//! build, say) are not touched.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM, WPARAM};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::Threading::{
    OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE, PROCESS_TERMINATE,
    QueryFullProcessImageNameW, TerminateProcess, WaitForSingleObject,
};
use windows::Win32::UI::WindowsAndMessaging::{EnumWindows, GetWindowThreadProcessId, PostMessageW, WM_CLOSE};
use windows::core::{BOOL, PWSTR};

use crate::log;
use crate::target::ENGINE_EXE;

fn image_path(pid: u32) -> Option<PathBuf> {
    // SAFETY: the handle is closed before returning; the buffer outlives the call.
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = [0u16; 1024];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len).is_ok();
        let _ = CloseHandle(h);
        ok.then(|| PathBuf::from(String::from_utf16_lossy(&buf[..len as usize])))
    }
}

/// Processes whose executable lies inside `dir`, except this one.
pub fn running_in(dir: &Path) -> Vec<(u32, PathBuf)> {
    let me = std::process::id();
    let mut out = Vec::new();
    // SAFETY: standard Toolhelp walk; the snapshot handle is closed at the end.
    unsafe {
        let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return out };
        let mut e = PROCESSENTRY32W { dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut more = Process32FirstW(snap, &mut e).is_ok();
        while more {
            let pid = e.th32ProcessID;
            if pid != me && pid != 0
                && let Some(path) = image_path(pid)
                && crate::win::inside(&path, dir)
            {
                out.push((pid, path));
            }
            more = Process32NextW(snap, &mut e).is_ok();
        }
        let _ = CloseHandle(snap);
    }
    out
}

fn wait_until_gone(dir: &Path, timeout: Duration, only: impl Fn(&Path) -> bool) -> Vec<(u32, PathBuf)> {
    let start = Instant::now();
    loop {
        let left: Vec<_> = running_in(dir).into_iter().filter(|(_, p)| only(p)).collect();
        if left.is_empty() || start.elapsed() >= timeout {
            return left;
        }
        std::thread::sleep(Duration::from_millis(150));
    }
}

unsafe extern "system" fn close_windows_of(hwnd: HWND, lparam: LPARAM) -> BOOL {
    // SAFETY: lparam is the &Vec<u32> passed by `ask_to_close`, alive for the call.
    let pids = unsafe { &*(lparam.0 as *const Vec<u32>) };
    let mut pid = 0u32;
    unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
    if pids.contains(&pid) {
        let _ = unsafe { PostMessageW(Some(hwnd), WM_CLOSE, WPARAM(0), LPARAM(0)) };
    }
    BOOL(1)
}

fn ask_to_close(pids: &[u32]) {
    let pids = pids.to_vec();
    // SAFETY: the callback only reads `pids` during EnumWindows.
    unsafe {
        let _ = EnumWindows(Some(close_windows_of), LPARAM(&pids as *const Vec<u32> as isize));
    }
}

fn terminate(pid: u32) {
    // SAFETY: handle closed after use.
    unsafe {
        if let Ok(h) = OpenProcess(PROCESS_TERMINATE | PROCESS_SYNCHRONIZE, false, pid) {
            let _ = TerminateProcess(h, 1);
            let _ = WaitForSingleObject(h, 3000);
            let _ = CloseHandle(h);
        }
    }
}

fn is_engine(p: &Path) -> bool {
    p.file_name().is_some_and(|n| n.eq_ignore_ascii_case(ENGINE_EXE))
}

/// Stops everything running from `dir`: the engine through its quit flag,
/// windows with `WM_CLOSE`, and whatever is left by terminating it.
pub fn stop_in(dir: &Path, quit_flag: &Path) -> Result<(), String> {
    let running = running_in(dir);
    if running.is_empty() {
        return Ok(());
    }
    for (pid, p) in &running {
        log::info(&format!("stopping {} (pid {pid})", p.display()));
    }

    if running.iter().any(|(_, p)| is_engine(p)) {
        // The engine polls this file and quits cleanly, restoring the
        // desktop wallpaper.
        let wrote = quit_flag.parent().is_some_and(|d| std::fs::create_dir_all(d).is_ok())
            && std::fs::write(quit_flag, b"quit").is_ok();
        if wrote {
            wait_until_gone(dir, Duration::from_secs(4), is_engine);
            let _ = std::fs::remove_file(quit_flag);
        }
    }

    let left = running_in(dir);
    if !left.is_empty() {
        ask_to_close(&left.iter().map(|(pid, _)| *pid).collect::<Vec<_>>());
        wait_until_gone(dir, Duration::from_secs(2), |_| true);
    }
    for (pid, p) in running_in(dir) {
        log::info(&format!("terminating {} (pid {pid})", p.display()));
        terminate(pid);
    }

    let left = wait_until_gone(dir, Duration::from_secs(2), |_| true);
    if left.is_empty() {
        Ok(())
    } else {
        let names: Vec<String> =
            left.iter().map(|(_, p)| p.file_name().unwrap_or_default().to_string_lossy().into_owned()).collect();
        Err(format!("{} läuft noch und lässt sich nicht beenden.", names.join(", ")))
    }
}
