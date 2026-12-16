//! PaperEngine core: shared data model, configuration, library discovery
//! (local, Steam Workshop, Lively), the security scanner and import logic.
//!
//! Both the renderer daemon (`paperengine-engine`) and the UI depend on this
//! crate. The two processes talk to each other only through files in
//! [`paths::data_dir`]: `config.json` (UI -> engine), `status.json`
//! (engine -> UI) and `scan_cache.json` (shared).

pub mod builtin;
pub mod config;
pub mod import;
pub mod library;
pub mod lively;
pub mod model;
pub mod monitors;
pub mod paths;
pub mod scanner;
pub mod status;
pub mod steam;
pub mod util;
pub mod we_project;

pub use config::Config;
pub use model::{Source, Wallpaper, WallpaperKind};
