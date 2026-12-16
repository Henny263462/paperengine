//! Pause policy, config/monitor polling, status reporting and tray actions.

use paperengine_core::config::Config;
use paperengine_core::monitors;
use paperengine_core::status::{EngineStatus, MonitorStatus};
use paperengine_core::{paths, util};
use winit::event_loop::ActiveEventLoop;

use crate::{Engine, policy, tray};

impl Engine {
    pub(crate) fn apply_policy(&mut self) {
        let own: Vec<isize> = self.slots.iter().map(|s| s.hwnd).collect();
        let reasons = policy::evaluate(&self.config.performance, self.config.paused, &self.monitors, &own);
        for slot in &mut self.slots {
            let reason = if slot.key == "span" {
                // Span: paused only if every monitor is paused.
                if reasons.values().all(|r| r.is_some()) { reasons.values().flatten().next().cloned() } else { None }
            } else {
                reasons.get(&slot.key).cloned().flatten()
            };
            if reason != slot.pause_reason {
                if let Some(r) = &reason {
                    log::info!("{}: paused ({r})", slot.key);
                }
                Self::set_slot_paused(slot, reason);
            }
        }
    }

    pub(crate) fn poll_files(&mut self, el: &ActiveEventLoop) {
        if paths::quit_flag_path().exists() {
            let _ = std::fs::remove_file(paths::quit_flag_path());
            log::info!("quit requested by UI");
            el.exit();
            return;
        }
        let mtime = util::file_mtime(&paths::config_path());
        let mut dirty = false;
        if mtime != self.config_mtime {
            self.config_mtime = mtime;
            let new = Config::load();
            if new != self.config {
                self.config = new;
                if let Some(t) = &self.tray {
                    t.set_paused(self.config.paused);
                }
                dirty = true;
            }
        }
        let mons = monitors::enumerate();
        if mons != self.monitors {
            log::info!("monitor layout changed");
            self.monitors = mons;
            dirty = true;
        }
        // Explorer restarted: our parent is gone, rebuild everything.
        if self.desktop.is_some_and(|d| !d.is_valid()) {
            log::warn!("desktop window vanished (Explorer restart), re-attaching");
            self.slots.clear();
            self.desktop = None;
            dirty = true;
        }
        if dirty {
            self.reconcile(el);
        }
        self.apply_policy();
    }

    pub(crate) fn write_status(&mut self) {
        let mut st = EngineStatus {
            pid: std::process::id(),
            heartbeat: paperengine_core::status::now_secs(),
            desktop_mode: self.desktop.map(|d| d.mode_name().to_string()).unwrap_or_else(|| "none".into()),
            gpu: self.gpu.as_ref().map(|g| g.name.clone()).unwrap_or_default(),
            audio_active: self.audio.is_some(),
            ..Default::default()
        };
        for s in &mut self.slots {
            s.fps = s.frames as f32;
            s.frames = 0;
            let keys: Vec<String> = if s.key == "span" { self.monitors.iter().map(|m| m.id.clone()).collect() } else { vec![s.key.clone()] };
            for k in keys {
                st.monitors.push(MonitorStatus {
                    monitor_id: k,
                    wallpaper: s.wallpaper_id.clone(),
                    paused: s.pause_reason.is_some(),
                    pause_reason: s.pause_reason.clone(),
                    fps: s.fps,
                    error: s.error.clone(),
                });
            }
        }
        if let Err(e) = st.write() {
            log::warn!("status write failed: {e}");
        }
    }

    pub(crate) fn handle_tray(&mut self, el: &ActiveEventLoop) {
        let Some(tray) = &self.tray else { return };
        for a in tray.poll() {
            match a {
                tray::TrayAction::OpenUi => {
                    let ui = std::env::current_exe().unwrap_or_default().with_file_name("paperengine.exe");
                    if let Err(e) = std::process::Command::new(&ui).spawn() {
                        log::error!("open UI {}: {e}", ui.display());
                    }
                }
                tray::TrayAction::TogglePause => {
                    self.config.paused = !self.config.paused;
                    let _ = self.config.save();
                    self.config_mtime = util::file_mtime(&paths::config_path());
                    self.apply_policy();
                }
                tray::TrayAction::Quit => el.exit(),
            }
        }
    }
}
