//! Where things go: install folder, user data, shortcuts, and what an
//! existing install looks like.

use std::path::{Path, PathBuf};

use crate::{reg, shortcut, win};

pub const UI_EXE: &str = "paperengine.exe";
pub const ENGINE_EXE: &str = "paperengine-engine.exe";
pub const UNINSTALLER: &str = "uninstall.exe";
const LNK: &str = "PaperEngine.lnk";

/// An install found in the registry.
#[derive(Debug, Clone)]
pub struct Existing {
    pub version: String,
    /// A desktop shortcut into the install folder exists.
    pub desktop: bool,
    /// The Run value starts the engine of this install.
    pub autostart: bool,
}

#[derive(Debug, Clone)]
pub struct Target {
    pub dir: PathBuf,
    /// `%APPDATA%\PaperEngine`.
    pub data_dir: PathBuf,
    pub start_lnk: PathBuf,
    pub desktop_lnk: PathBuf,
    pub existing: Option<Existing>,
}

fn env_path(name: &str) -> Option<PathBuf> {
    let v = std::env::var(name).ok().filter(|v| !v.is_empty())?;
    Some(PathBuf::from(v.replace('/', "\\")))
}

pub fn resolve() -> Target {
    let registered = reg::get_sz(reg::UNINSTALL_KEY, "InstallLocation").map(PathBuf::from);
    let default_dir = win::known_folder(&win::FOLDERID_LocalAppData)
        .unwrap_or_else(|| PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default()))
        .join("Programs")
        .join("PaperEngine");
    // Upgrades go where the last install went.
    let dir = env_path("PE_INSTALL_DIR")
        .or_else(|| registered.clone().filter(|d| d.join(UI_EXE).exists()))
        .unwrap_or(default_dir);

    let data_dir = env_path("PE_DATA_DIR").unwrap_or_else(|| {
        win::known_folder(&win::FOLDERID_RoamingAppData)
            .unwrap_or_else(|| PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default()))
            .join("PaperEngine")
    });

    let (start_dir, desktop_dir) = match env_path("PE_SHORTCUT_DIR") {
        Some(d) => (d.join("Start Menu"), d.join("Desktop")),
        None => (
            win::known_folder(&win::FOLDERID_Programs).unwrap_or_default(),
            win::known_folder(&win::FOLDERID_Desktop).unwrap_or_default(),
        ),
    };

    let mut t = Target { dir, data_dir, start_lnk: start_dir.join(LNK), desktop_lnk: desktop_dir.join(LNK), existing: None };
    let ours = registered.as_deref().is_some_and(|r| win::same_path(r, &t.dir));
    if ours && t.ui_exe().exists() {
        let _com = shortcut::Com::init();
        t.existing = Some(Existing {
            version: reg::get_sz(reg::UNINSTALL_KEY, "DisplayVersion").unwrap_or_default(),
            desktop: shortcut::points_into(&t.desktop_lnk, &t.dir),
            autostart: t.autostart_is_ours(),
        });
    }
    t
}

impl Target {
    pub fn ui_exe(&self) -> PathBuf {
        self.dir.join(UI_EXE)
    }

    pub fn engine_exe(&self) -> PathBuf {
        self.dir.join(ENGINE_EXE)
    }

    pub fn uninstaller(&self) -> PathBuf {
        self.dir.join(UNINSTALLER)
    }

    pub fn quit_flag(&self) -> PathBuf {
        self.data_dir.join("quit.flag")
    }

    /// The Run value points at an exe inside the install folder. A Run
    /// value pointing elsewhere (say, a development build) is left alone.
    pub fn autostart_is_ours(&self) -> bool {
        reg::get_sz(reg::RUN_KEY, reg::RUN_VALUE).is_some_and(|cmd| win::inside(&win::command_path(&cmd), &self.dir))
    }

    /// The uninstall entry describes this install folder.
    pub fn registered_here(&self) -> bool {
        reg::get_sz(reg::UNINSTALL_KEY, "InstallLocation").is_some_and(|d| win::same_path(Path::new(&d), &self.dir))
    }
}
