//! Installing and upgrading: stop what runs, unpack, shortcuts, uninstall
//! entry, autostart.

use std::path::Path;

use crate::reg::{self, Key};
use crate::shortcut::{self, Com};
use crate::target::Target;
use crate::task::Reporter;
use crate::{VERSION, payload, procs, win};

#[derive(Debug, Clone, Copy)]
pub struct Choices {
    pub desktop: bool,
    pub autostart: bool,
}

impl Choices {
    /// Fresh installs get both; upgrades keep what the user had.
    pub fn defaults(t: &Target) -> Choices {
        match &t.existing {
            Some(e) => Choices { desktop: e.desktop, autostart: e.autostart },
            None => Choices { desktop: true, autostart: true },
        }
    }
}

pub fn run(t: &Target, c: &Choices, rep: &Reporter) -> Result<(), String> {
    let _com = Com::init();
    rep.step(0.02, "Laufende Programme werden beendet …");
    procs::stop_in(&t.dir, &t.quit_flag())?;

    rep.step(0.05, "Dateien werden kopiert …");
    std::fs::create_dir_all(&t.dir).map_err(|e| format!("{}: {e}", t.dir.display()))?;
    payload::extract(&t.dir, |done, total| rep.fraction(0.05 + 0.80 * done as f32 / total.max(1) as f32))?;

    rep.step(0.87, "Deinstallation wird eingerichtet …");
    copy_self(t)?;

    rep.step(0.91, "Verknüpfungen werden erstellt …");
    shortcut::create(&t.start_lnk, &t.ui_exe(), &t.uninstaller(), "Animierte Hintergründe für den Desktop")?;
    if c.desktop {
        shortcut::create(&t.desktop_lnk, &t.ui_exe(), &t.uninstaller(), "Animierte Hintergründe für den Desktop")?;
    } else {
        shortcut::remove_if_ours(&t.desktop_lnk, &t.dir)?;
    }

    rep.step(0.96, "PaperEngine wird registriert …");
    register(t)?;
    set_autostart(t, c.autostart)?;

    rep.step(1.0, "Fertig");
    Ok(())
}

/// Starts the installed UI.
pub fn launch(t: &Target) {
    let mut cmd = std::process::Command::new(t.ui_exe());
    cmd.current_dir(&t.dir);
    if crate::ui::OWN_BACKEND.load(std::sync::atomic::Ordering::SeqCst) {
        cmd.env_remove("WGPU_BACKEND");
    }
    if let Err(e) = cmd.spawn() {
        crate::log::info(&format!("launch failed: {e}"));
    }
}

/// The running setup becomes `uninstall.exe`: it carries the same code.
fn copy_self(t: &Target) -> Result<(), String> {
    let me = std::env::current_exe().map_err(|e| e.to_string())?;
    let dst = t.uninstaller();
    if win::same_path(&me, &dst) {
        return Ok(());
    }
    let staged = t.dir.join("uninstall.exe.new");
    std::fs::copy(&me, &staged).map_err(|e| format!("{}: {e}", staged.display()))?;
    payload::replace(&staged, &dst)
}

fn dir_size_kb(dir: &Path) -> u32 {
    let bytes: u64 = std::fs::read_dir(dir)
        .map(|rd| rd.flatten().filter_map(|e| e.metadata().ok()).filter(|m| m.is_file()).map(|m| m.len()).sum())
        .unwrap_or(0);
    (bytes / 1024).min(u32::MAX as u64) as u32
}

/// Today as `YYYYMMDD` (UTC).
fn today() -> String {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let z = (secs / 86_400) as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}{m:02}{d:02}")
}

fn register(t: &Target) -> Result<(), String> {
    let un = t.uninstaller();
    let k = Key::create(reg::UNINSTALL_KEY)?;
    k.set_sz("DisplayName", "PaperEngine")?;
    k.set_sz("DisplayVersion", VERSION)?;
    k.set_sz("Publisher", "PaperEngine")?;
    k.set_sz("DisplayIcon", &format!("{},0", un.display()))?;
    k.set_sz("InstallLocation", &t.dir.display().to_string())?;
    k.set_sz("UninstallString", &format!("\"{}\" --uninstall", un.display()))?;
    k.set_sz("QuietUninstallString", &format!("\"{}\" --uninstall /S", un.display()))?;
    k.set_sz("InstallDate", &today())?;
    k.set_dword("EstimatedSize", dir_size_kb(&t.dir))?;
    k.set_dword("NoModify", 1)?;
    k.set_dword("NoRepair", 1)?;
    Ok(())
}

/// Writes or removes the Run value the same way the app's settings do, and
/// keeps `autostart` in `config.json` in step so the switch in the app
/// shows the truth.
pub fn set_autostart(t: &Target, on: bool) -> Result<(), String> {
    let run = Key::create(reg::RUN_KEY)?;
    if on {
        run.set_sz(reg::RUN_VALUE, &format!("\"{}\"", t.engine_exe().display()))?;
        patch_config(t, true);
    } else if t.autostart_is_ours() {
        run.delete_value(reg::RUN_VALUE)?;
        patch_config(t, false);
    }
    Ok(())
}

/// Sets `"autostart"` in `config.json`, leaving every other setting as is.
/// Without a config file only `true` needs writing: the app's default is off.
pub fn patch_config(t: &Target, on: bool) {
    let path = t.data_dir.join("config.json");
    let mut value = match std::fs::read(&path) {
        Ok(bytes) => match serde_json::from_slice::<serde_json::Value>(&bytes) {
            Ok(v) if v.is_object() => v,
            _ => return,
        },
        Err(_) if on => serde_json::json!({}),
        Err(_) => return,
    };
    if value.get("autostart").and_then(|v| v.as_bool()) == Some(on) {
        return;
    }
    value["autostart"] = serde_json::Value::Bool(on);
    let _ = std::fs::create_dir_all(&t.data_dir);
    let tmp = t.data_dir.join("config.json.setup");
    let ok = serde_json::to_vec_pretty(&value).ok().is_some_and(|b| std::fs::write(&tmp, b).is_ok())
        && std::fs::rename(&tmp, &path).is_ok();
    if !ok {
        let _ = std::fs::remove_file(&tmp);
        crate::log::info("could not update config.json");
    }
}
