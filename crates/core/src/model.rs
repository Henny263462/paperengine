use std::path::PathBuf;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WallpaperKind {
    /// Still image (png, jpg, webp, bmp).
    Image,
    /// Animated GIF.
    Gif,
    /// Video file (mp4, webm, mkv, ...). Played in the web backend.
    Video,
    /// Local HTML wallpaper (Wallpaper Engine "web", Lively web).
    Web,
    /// Remote web page (Lively "url").
    Url,
    /// Native GPU shader (WGSL, or Shadertoy-style GLSL).
    Shader,
    /// Wallpaper Engine scene (scene.pkg). Shown as its preview image.
    Scene,
    /// Executable wallpaper. Never run: blocked for security.
    Application,
}

impl WallpaperKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Image => "Bild",
            Self::Gif => "GIF",
            Self::Video => "Video",
            Self::Web => "Web",
            Self::Url => "URL",
            Self::Shader => "Shader",
            Self::Scene => "Szene",
            Self::Application => "Programm",
        }
    }

    pub const ALL: [WallpaperKind; 8] = [
        Self::Image,
        Self::Gif,
        Self::Video,
        Self::Web,
        Self::Url,
        Self::Shader,
        Self::Scene,
        Self::Application,
    ];

    /// Rendered by the web (WebView2) backend rather than natively by wgpu.
    pub fn uses_webview(self) -> bool {
        matches!(self, Self::Video | Self::Web | Self::Url)
    }

    pub fn from_extension(ext: &str) -> Option<Self> {
        Some(match ext {
            "png" | "jpg" | "jpeg" | "webp" | "bmp" => Self::Image,
            "gif" => Self::Gif,
            "mp4" | "webm" | "mkv" | "mov" | "m4v" | "avi" | "wmv" | "ogv" => Self::Video,
            "html" | "htm" => Self::Web,
            "wgsl" | "glsl" | "frag" => Self::Shader,
            _ => return None,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "type")]
pub enum Source {
    /// Ships with PaperEngine.
    Builtin,
    /// Imported by the user into the PaperEngine library.
    Local,
    /// Wallpaper Engine Steam Workshop item (app 431960).
    SteamWorkshop { id: u64 },
    /// Lively Wallpaper library item.
    Lively,
    /// Found in an extra folder the user added.
    Folder,
}

impl Source {
    pub fn label(&self) -> &'static str {
        match self {
            Source::Builtin => "Eingebaut",
            Source::Local => "Lokal",
            Source::SteamWorkshop { .. } => "Steam Workshop",
            Source::Lively => "Lively",
            Source::Folder => "Ordner",
        }
    }
}

/// A user-tweakable property (Wallpaper Engine `general.properties`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UserProperty {
    pub key: String,
    pub label: String,
    pub order: i64,
    pub kind: PropertyKind,
    /// Current default value as JSON (bool, number, string, "r g b" colour).
    pub value: serde_json::Value,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "type")]
pub enum PropertyKind {
    Bool,
    Slider { min: f64, max: f64, step: f64 },
    /// Wallpaper Engine colour: value is a string "r g b" with 0..1 floats.
    Color,
    Combo { options: Vec<(String, serde_json::Value)> },
    Text,
    /// Section headers and unsupported types: shown, not editable.
    Label,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Wallpaper {
    /// Stable id: `builtin:<name>`, `local:<uuid>`, `workshop:<id>`,
    /// `lively:<folder>`, `folder:<hash>`.
    pub id: String,
    pub title: String,
    pub kind: WallpaperKind,
    pub source: Source,
    /// Folder holding the wallpaper's files (empty for builtins and URLs).
    pub root: PathBuf,
    /// Main file, relative to `root`. For `Url` the URL itself, for builtin
    /// shaders the preset name.
    pub entry: String,
    /// Absolute path of the preview image, if any.
    pub preview: Option<PathBuf>,
    pub description: String,
    pub author: String,
    pub tags: Vec<String>,
    /// "Everyone", "Questionable", "Mature" (Wallpaper Engine).
    pub content_rating: String,
    pub properties: Vec<UserProperty>,
    pub size_bytes: u64,
}

impl Wallpaper {
    pub fn entry_path(&self) -> PathBuf {
        self.root.join(&self.entry)
    }

    /// Items with files on disk get scanned; builtins and URLs do not.
    pub fn is_scannable(&self) -> bool {
        !matches!(self.source, Source::Builtin) && !self.root.as_os_str().is_empty()
    }

    /// Only local imports can be deleted from inside PaperEngine; Steam and
    /// Lively own their folders.
    pub fn is_deletable(&self) -> bool {
        matches!(self.source, Source::Local)
    }

    pub fn workshop_id(&self) -> Option<u64> {
        match self.source {
            Source::SteamWorkshop { id } => Some(id),
            _ => None,
        }
    }
}

/// Manifest stored as `paperengine.json` in every local library folder.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LocalManifest {
    pub title: String,
    pub kind: WallpaperKind,
    pub entry: String,
    #[serde(default)]
    pub preview: Option<String>,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub imported_at: u64,
}

pub const LOCAL_MANIFEST: &str = "paperengine.json";
