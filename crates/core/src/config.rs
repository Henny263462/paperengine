use std::collections::BTreeMap;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::{paths, util};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Theme {
    #[default]
    GlassDark,
    GlassLight,
    MatteBlack,
    MatteWhite,
}

impl Theme {
    pub const ALL: [Theme; 4] = [Theme::GlassDark, Theme::GlassLight, Theme::MatteBlack, Theme::MatteWhite];

    pub fn label(self) -> &'static str {
        match self {
            Theme::GlassDark => "Liquid Glass Dunkel",
            Theme::GlassLight => "Liquid Glass Hell",
            Theme::MatteBlack => "Matt Schwarz",
            Theme::MatteWhite => "Matt Weiß",
        }
    }

    pub fn is_glass(self) -> bool {
        matches!(self, Theme::GlassDark | Theme::GlassLight)
    }

    pub fn is_dark(self) -> bool {
        matches!(self, Theme::GlassDark | Theme::MatteBlack)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum DisplayMode {
    /// Every monitor has its own wallpaper.
    #[default]
    PerMonitor,
    /// The primary monitor's wallpaper is shown on every monitor.
    Clone,
    /// One wallpaper stretched over the whole virtual desktop.
    Span,
}

impl DisplayMode {
    pub fn label(self) -> &'static str {
        match self {
            DisplayMode::PerMonitor => "Pro Monitor",
            DisplayMode::Clone => "Klonen",
            DisplayMode::Span => "Spannen",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum FitMode {
    /// Fill the screen, cropping (CSS object-fit: cover).
    #[default]
    Fill,
    /// Whole image visible, letterboxed (contain).
    Fit,
    /// Distort to the screen size.
    Stretch,
    /// Original size, centred.
    Center,
}

impl FitMode {
    pub const ALL: [FitMode; 4] = [FitMode::Fill, FitMode::Fit, FitMode::Stretch, FitMode::Center];
    pub fn label(self) -> &'static str {
        match self {
            FitMode::Fill => "Füllen",
            FitMode::Fit => "Einpassen",
            FitMode::Stretch => "Strecken",
            FitMode::Center => "Zentriert",
        }
    }
    pub fn css(self) -> &'static str {
        match self {
            FitMode::Fill => "cover",
            FitMode::Fit => "contain",
            FitMode::Stretch => "fill",
            FitMode::Center => "none",
        }
    }
}

/// What a monitor shows.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct MonitorAssignment {
    pub wallpaper: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Performance {
    /// Pause a monitor's wallpaper while a fullscreen app/game covers it.
    pub pause_on_fullscreen: bool,
    /// Pause while any maximized window covers the monitor.
    pub pause_on_maximized: bool,
    /// Pause everything while running on battery.
    pub pause_on_battery: bool,
    /// Frame cap for native (shader/GIF) wallpapers.
    pub fps_limit: u32,
    /// Global audio mute for video/web wallpapers.
    pub mute: bool,
    /// 0..=100.
    pub volume: u32,
    /// Feed system audio into audio-reactive wallpapers.
    pub audio_reactive: bool,
}

impl Default for Performance {
    fn default() -> Self {
        Self {
            pause_on_fullscreen: true,
            pause_on_maximized: false,
            pause_on_battery: true,
            fps_limit: 60,
            mute: false,
            volume: 50,
            audio_reactive: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Security {
    /// Scan new and changed wallpapers automatically.
    pub auto_scan: bool,
    /// Also run Microsoft Defender (MpCmdRun) on the files.
    pub use_defender: bool,
    /// Refuse to apply wallpapers rated "suspicious" (malicious ones are
    /// always refused).
    pub block_suspicious: bool,
    /// Web wallpapers may not reach the internet (CSP + navigation filter).
    pub web_network_sandbox: bool,
    /// Hide wallpapers rated Mature.
    pub hide_mature: bool,
}

impl Default for Security {
    fn default() -> Self {
        Self {
            auto_scan: true,
            use_defender: true,
            block_suspicious: true,
            web_network_sandbox: true,
            hide_mature: true,
        }
    }
}

/// Per-wallpaper user overrides.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WallpaperSettings {
    /// Playback speed multiplier (video, shader time, GIF).
    pub speed: Option<f32>,
    pub fit: Option<FitMode>,
    /// 0..=100, overrides global volume.
    pub volume: Option<u32>,
    /// Wallpaper Engine user properties: key -> value.
    pub properties: BTreeMap<String, serde_json::Value>,
    /// The user explicitly allowed a wallpaper rated suspicious.
    pub allow_suspicious: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub version: u32,
    pub theme: Theme,
    /// Accent colour (sRGB).
    pub accent: [u8; 3],
    pub display_mode: DisplayMode,
    /// Monitor id (device name like `\\.\DISPLAY1`) -> assignment.
    pub monitors: BTreeMap<String, MonitorAssignment>,
    /// Used for Clone and Span.
    pub shared: MonitorAssignment,
    pub default_fit: FitMode,
    pub performance: Performance,
    pub security: Security,
    pub extra_folders: Vec<PathBuf>,
    pub include_lively: bool,
    pub include_workshop: bool,
    pub autostart: bool,
    /// User-requested global pause.
    pub paused: bool,
    pub wallpaper_settings: BTreeMap<String, WallpaperSettings>,
    pub favorites: Vec<String>,
    /// Steam account name for SteamCMD downloads (never the password).
    pub steam_user: String,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            version: 1,
            theme: Theme::default(),
            accent: [120, 160, 255],
            display_mode: DisplayMode::default(),
            monitors: BTreeMap::new(),
            shared: MonitorAssignment::default(),
            default_fit: FitMode::Fill,
            performance: Performance::default(),
            security: Security::default(),
            extra_folders: Vec::new(),
            include_lively: true,
            include_workshop: true,
            autostart: false,
            paused: false,
            wallpaper_settings: BTreeMap::new(),
            favorites: Vec::new(),
            steam_user: String::new(),
        }
    }
}

impl Config {
    pub fn load() -> Config {
        match std::fs::read(paths::config_path()) {
            Ok(data) => serde_json::from_slice(&data).unwrap_or_else(|e| {
                log::warn!("config.json unreadable ({e}), using defaults");
                Config::default()
            }),
            Err(_) => Config::default(),
        }
    }

    pub fn save(&self) -> anyhow::Result<()> {
        util::write_json_atomic(&paths::config_path(), self)
    }

    pub fn settings_for(&self, wallpaper_id: &str) -> WallpaperSettings {
        self.wallpaper_settings.get(wallpaper_id).cloned().unwrap_or_default()
    }

    /// Assignment that applies to a monitor under the current display mode.
    pub fn assignment_for(&self, monitor_id: &str) -> MonitorAssignment {
        match self.display_mode {
            DisplayMode::PerMonitor => self.monitors.get(monitor_id).cloned().unwrap_or_default(),
            DisplayMode::Clone | DisplayMode::Span => self.shared.clone(),
        }
    }
}

/// Path of the renderer executable (`paperengine-engine.exe`), which sits
/// next to the UI executable.
pub fn engine_exe() -> std::path::PathBuf {
    let exe = std::env::current_exe().unwrap_or_default();
    exe.with_file_name("paperengine-engine.exe")
}

/// Register/unregister the engine in HKCU\...\Run.
pub fn set_autostart(enabled: bool) -> anyhow::Result<()> {
    use windows::Win32::System::Registry::*;
    use windows::core::PCWSTR;

    let key_path = util::wide(r"Software\Microsoft\Windows\CurrentVersion\Run");
    let name = util::wide("PaperEngine");
    unsafe {
        let mut hkey = HKEY::default();
        RegOpenKeyExW(HKEY_CURRENT_USER, PCWSTR(key_path.as_ptr()), Some(0), KEY_SET_VALUE, &mut hkey).ok()?;
        let result = if enabled {
            let cmd = format!("\"{}\"", engine_exe().display());
            let data = util::wide(&cmd);
            let bytes = std::slice::from_raw_parts(data.as_ptr() as *const u8, data.len() * 2);
            RegSetValueExW(hkey, PCWSTR(name.as_ptr()), Some(0), REG_SZ, Some(bytes)).ok()
        } else {
            let r = RegDeleteValueW(hkey, PCWSTR(name.as_ptr()));
            if r.is_err() && r != windows::Win32::Foundation::ERROR_FILE_NOT_FOUND { r.ok() } else { Ok(()) }
        };
        let _ = RegCloseKey(hkey);
        result?;
    }
    Ok(())
}
