//! Removing PaperEngine: processes, files, shortcuts, uninstall entry, the
//! Run value and, if asked, the user data.

use std::os::windows::process::CommandExt;
use std::path::Path;
use std::sync::atomic::Ordering;

use crate::shortcut::{self, Com};
use crate::target::{Target, UNINSTALLER};
use crate::task::Reporter;
use crate::{install, log, payload, procs, reg, win};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub fn run(t: &Target, keep_data: bool, rep: &Reporter) -> Result<(), String> {
    let _com = Com::init();
    rep.step(0.05, "Laufende Programme werden beendet …");
    procs::stop_in(&t.dir, &t.quit_flag())?;

    rep.step(0.30, "Verknüpfungen werden entfernt …");
    let mut problems = Vec::new();
    for lnk in [&t.start_lnk, &t.desktop_lnk] {
        if let Err(e) = shortcut::remove_if_ours(lnk, &t.dir) {
            problems.push(e);
        }
    }

    rep.step(0.45, "Autostart wird entfernt …");
    if t.autostart_is_ours() {
        match reg::Key::create(reg::RUN_KEY).and_then(|k| k.delete_value(reg::RUN_VALUE)) {
            Ok(()) => {
                if keep_data {
                    install::patch_config(t, false);
                }
            }
            Err(e) => problems.push(e),
        }
    }
    if t.registered_here()
        && let Err(e) = reg::delete_tree(reg::UNINSTALL_KEY)
    {
        problems.push(e);
    }

    rep.step(0.60, "Programmdateien werden entfernt …");
    problems.extend(remove_files(&t.dir));

    if !keep_data && t.data_dir.exists() {
        rep.step(0.80, "Eigene Daten werden entfernt …");
        if let Err(e) = std::fs::remove_dir_all(&t.data_dir) {
            problems.push(format!("{}: {e}", t.data_dir.display()));
        }
    }

    // The uninstaller cannot delete itself while it runs.
    let me = std::env::current_exe().unwrap_or_default();
    if win::inside(&me, &t.dir) {
        crate::SELF_DELETE.store(true, Ordering::SeqCst);
    } else {
        let _ = std::fs::remove_file(t.uninstaller());
        let _ = std::fs::remove_dir(&t.dir);
    }

    rep.step(1.0, "Fertig");
    for p in &problems {
        log::info(&format!("uninstall problem: {p}"));
    }
    match problems.first() {
        None => Ok(()),
        Some(first) => Err(format!("PaperEngine wurde nicht vollständig entfernt: {first}")),
    }
}

/// Deletes the files the installer put into `dir` and leftovers of
/// interrupted upgrades. Anything else in the folder stays, and so does the
/// folder unless it ends up empty.
fn remove_files(dir: &Path) -> Vec<String> {
    let mut problems = Vec::new();
    let me = std::env::current_exe().unwrap_or_default();
    for name in payload::FILES.iter().copied().chain([UNINSTALLER]) {
        for suffix in ["", ".new", ".old"] {
            let p = dir.join(format!("{name}{suffix}"));
            if !p.exists() || win::same_path(&p, &me) {
                continue;
            }
            // Leftover .new/.old files are best effort.
            if let Err(e) = std::fs::remove_file(&p)
                && suffix.is_empty()
            {
                problems.push(format!("{}: {e}", p.display()));
            }
        }
    }
    problems
}

/// After this process ends, a hidden `cmd` deletes `uninstall.exe` and the
/// install folder if it is empty by then.
pub fn delete_self_later() {
    let Ok(me) = std::env::current_exe() else { return };
    let Some(dir) = me.parent() else { return };
    // `ping` waits about two seconds; `rmdir` without /s only removes an
    // empty folder, so nothing the user put there is lost.
    let script = format!(
        "ping -n 3 127.0.0.1 >nul & del /f /q \"{}\" & rmdir \"{}\"",
        me.display(),
        dir.display()
    );
    log::info(&format!("self delete: {script}"));
    let result = std::process::Command::new("cmd.exe")
        .raw_arg(format!("/d /s /c \"{script}\""))
        .current_dir(std::env::temp_dir())
        .creation_flags(CREATE_NO_WINDOW)
        .spawn();
    if let Err(e) = result {
        log::info(&format!("self delete failed: {e}"));
    }
}
