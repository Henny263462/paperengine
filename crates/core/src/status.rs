//! Engine -> UI status, written to `status.json` about once a second.

use serde::{Deserialize, Serialize};

use crate::{paths, util};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MonitorStatus {
    pub monitor_id: String,
    pub wallpaper: Option<String>,
    pub paused: bool,
    /// Why it is paused (fullscreen app, battery, user, ...).
    pub pause_reason: Option<String>,
    pub fps: f32,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EngineStatus {
    pub pid: u32,
    /// Unix seconds; the UI treats the engine as dead if this is stale.
    pub heartbeat: u64,
    pub monitors: Vec<MonitorStatus>,
    /// "raised" (Windows 11 24H2+ desktop) or "classic" WorkerW mode.
    pub desktop_mode: String,
    pub gpu: String,
    pub audio_active: bool,
    pub last_error: Option<String>,
}

pub fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

impl EngineStatus {
    pub fn write(&self) -> anyhow::Result<()> {
        util::write_json_atomic(&paths::status_path(), self)
    }

    pub fn read() -> Option<EngineStatus> {
        let data = std::fs::read(paths::status_path()).ok()?;
        serde_json::from_slice(&data).ok()
    }

    /// The engine is alive if its heartbeat is recent.
    pub fn is_alive(&self) -> bool {
        now_secs().saturating_sub(self.heartbeat) <= 4
    }
}
