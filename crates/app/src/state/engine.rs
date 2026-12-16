//! Engine control: start, stop, pause, and what is shown where.

use std::collections::HashSet;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use paperengine_core::config::DisplayMode;
use paperengine_core::paths;
use rust_glass::Icon;

use super::State;

impl State {
    pub fn engine_alive(&self) -> bool {
        self.status.as_ref().is_some_and(|s| s.is_alive())
    }

    pub fn engine_starting(&self) -> bool {
        !self.engine_alive() && self.engine_started_at.is_some_and(|t| t.elapsed() < Duration::from_secs(8))
    }

    fn engine_candidates() -> Vec<PathBuf> {
        let mut v = vec![paperengine_core::config::engine_exe()];
        if let Ok(exe) = std::env::current_exe() {
            // Dev builds: target/<dir>/debug/paperengine.exe -> look in sibling target dirs.
            if let Some(target) = exe.parent().and_then(|p| p.parent()).and_then(|p| p.parent()) {
                for sub in ["debug", "release"] {
                    v.push(target.join(sub).join("paperengine-engine.exe"));
                }
                if let Ok(rd) = std::fs::read_dir(target) {
                    for e in rd.flatten() {
                        for sub in ["release", "debug"] {
                            v.push(e.path().join(sub).join("paperengine-engine.exe"));
                        }
                    }
                }
            }
        }
        v
    }

    pub fn start_engine(&mut self) {
        let _ = std::fs::remove_file(paths::quit_flag_path());
        let Some(exe) = Self::engine_candidates().into_iter().find(|p| p.is_file()) else {
            self.toast(Icon::Warning, "paperengine-engine.exe wurde nicht gefunden.");
            return;
        };
        match std::process::Command::new(&exe).spawn() {
            Ok(_) => {
                self.engine_started_at = Some(Instant::now());
                self.toast(Icon::Play, "Engine wird gestartet …");
            }
            Err(e) => self.toast(Icon::Warning, format!("Engine-Start fehlgeschlagen: {e}")),
        }
    }

    pub fn stop_engine(&mut self) {
        let _ = std::fs::write(paths::quit_flag_path(), b"quit");
        self.engine_started_at = None;
        self.toast(Icon::Pause, "Engine wird beendet …");
    }

    pub fn restart_engine(&mut self) {
        self.stop_engine();
        self.restart_at = Some(Instant::now() + Duration::from_millis(1500));
    }

    pub fn ensure_engine(&mut self) {
        if !self.engine_alive() && !self.engine_starting() {
            self.start_engine();
        }
    }

    pub fn toggle_pause(&mut self) {
        self.config.paused = !self.config.paused;
        self.changed();
    }

    /// Assigns a wallpaper to the monitors chosen in `self.target`.
    pub fn apply(&mut self, id: &str) {
        let title = self.wallpaper(id).map(|w| w.title.clone()).unwrap_or_default();
        if let Some(w) = self.wallpaper(id) {
            if let Some(why) = self.block_reason(w) {
                self.toast(Icon::Warning, format!("„{title}“ ist gesperrt: {why}"));
                return;
            }
        }
        match self.config.display_mode {
            DisplayMode::PerMonitor => {
                let ids: Vec<String> = match self.target {
                    0 => self.monitors.iter().map(|m| m.id.clone()).collect(),
                    i => self.monitors.get(i - 1).map(|m| vec![m.id.clone()]).unwrap_or_default(),
                };
                for mid in ids {
                    let a = self.config.monitors.entry(mid).or_default();
                    a.wallpaper = Some(id.to_string());
                }
            }
            DisplayMode::Clone | DisplayMode::Span => {
                self.config.shared.wallpaper = Some(id.to_string());
            }
        }
        self.config.paused = false;
        self.changed();
        self.toast(Icon::Check, format!("„{title}“ angewendet"));
        self.ensure_engine();
    }

    /// Wallpaper shown on a monitor right now (engine status first, then config).
    pub fn shown_on(&self, monitor_id: &str) -> Option<String> {
        let key = if self.config.display_mode == DisplayMode::Span { "span" } else { monitor_id };
        if let Some(s) = self.status.as_ref().filter(|s| s.is_alive()) {
            if let Some(m) = s.monitors.iter().find(|m| m.monitor_id == key || m.monitor_id == monitor_id) {
                if m.wallpaper.is_some() {
                    return m.wallpaper.clone();
                }
            }
        }
        self.assignment(monitor_id).wallpaper
    }

    /// The assignment edited for a monitor (shared one in clone/span mode).
    pub fn assignment(&self, monitor_id: &str) -> paperengine_core::config::MonitorAssignment {
        match self.config.display_mode {
            DisplayMode::PerMonitor => self.config.assignment_for(monitor_id),
            _ => self.config.shared.clone(),
        }
    }

    pub fn assignment_mut(&mut self, monitor_id: &str) -> &mut paperengine_core::config::MonitorAssignment {
        match self.config.display_mode {
            DisplayMode::PerMonitor => self.config.monitors.entry(monitor_id.to_string()).or_default(),
            _ => &mut self.config.shared,
        }
    }

    /// Ids of every wallpaper in use on some monitor.
    pub fn active_ids(&self) -> HashSet<String> {
        self.monitors.iter().filter_map(|m| self.shown_on(&m.id)).collect()
    }
}
