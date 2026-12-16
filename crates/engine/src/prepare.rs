//! Wallpaper preparation on worker threads: resolve, scan and decode.

use paperengine_core::config::Config;
use paperengine_core::model::{Wallpaper, WallpaperKind};
use paperengine_core::{builtin, library, scanner, util};

/// What a worker thread prepared for a slot.
pub(crate) enum Prepared {
    Image(image::RgbaImage),
    Shader(String, bool),
    Web,
}

pub(crate) struct JobResult {
    pub(crate) slot: String,
    pub(crate) seq: u64,
    pub(crate) wallpaper: Option<Wallpaper>,
    pub(crate) result: Result<Prepared, String>,
}

pub(crate) fn settings_sig(config: &Config, id: &str) -> String {
    let s = config.settings_for(id);
    let p = &config.performance;
    format!(
        "{id}|{}|{}|{}|{}|{}|{}|{}",
        serde_json::to_string(&s).unwrap_or_default(),
        p.mute,
        p.volume,
        p.fps_limit,
        config.security.web_network_sandbox,
        serde_json::to_string(&config.default_fit).unwrap_or_default(),
        config.security.block_suspicious,
    )
}

/// Resolve, scan and decode a wallpaper on a worker thread.
pub(crate) fn prepare(id: &str, config: &Config) -> (Option<Wallpaper>, Result<Prepared, String>) {
    let Some(w) = library::resolve(id, config) else {
        return (None, Err(format!("Wallpaper {id} nicht gefunden")));
    };
    let (_report, block) = scanner::check(&w, config);
    if let Some(reason) = block {
        return (Some(w), Err(reason));
    }
    let result = match w.kind {
        WallpaperKind::Image => image::open(w.entry_path()).map(|i| Prepared::Image(i.to_rgba8())).map_err(|e| format!("Bild: {e}")),
        WallpaperKind::Shader => {
            if matches!(w.source, paperengine_core::Source::Builtin) {
                match builtin::find(&w.entry) {
                    Some(p) => Ok(Prepared::Shader(p.source.to_string(), false)),
                    None => Err("Unbekannter Shader".into()),
                }
            } else {
                let glsl = matches!(util::lower_ext(&w.entry_path()).as_str(), "glsl" | "frag");
                std::fs::read_to_string(w.entry_path()).map(|s| Prepared::Shader(s, glsl)).map_err(|e| format!("Shader: {e}"))
            }
        }
        WallpaperKind::Gif | WallpaperKind::Video | WallpaperKind::Web | WallpaperKind::Url => Ok(Prepared::Web),
        WallpaperKind::Scene => match &w.preview {
            Some(p) if util::lower_ext(p) == "gif" => Ok(Prepared::Web),
            Some(p) => image::open(p).map(|i| Prepared::Image(i.to_rgba8())).map_err(|e| format!("Vorschau: {e}")),
            None => Err("Szenen-Wallpaper ohne Vorschau werden noch nicht unterstützt".into()),
        },
        WallpaperKind::Application => Err("Programm-Wallpaper werden nie ausgeführt".into()),
    };
    (Some(w), result)
}
