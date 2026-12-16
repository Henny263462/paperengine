//! Lively Wallpaper library support (`LivelyInfo.json`).

use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::model::{Source, Wallpaper, WallpaperKind};
use crate::util;

pub const INFO_FILE: &str = "LivelyInfo.json";

/// Default Lively library folders (store and installer builds).
pub fn library_dirs() -> Vec<PathBuf> {
    let mut out = Vec::new();
    if let Some(local) = dirs::data_local_dir() {
        out.push(local.join("Lively Wallpaper").join("Library").join("wallpapers"));
        let packages = local.join("Packages");
        if let Ok(rd) = std::fs::read_dir(&packages) {
            for e in rd.flatten() {
                if e.file_name().to_string_lossy().starts_with("12030rocksdanister.LivelyWallpaper") {
                    out.push(e.path().join("LocalCache").join("Local").join("Lively Wallpaper").join("Library").join("wallpapers"));
                }
            }
        }
    }
    out.into_iter().filter(|p| p.is_dir()).collect()
}

fn kind_from_lively(t: i64) -> Option<WallpaperKind> {
    // Lively's WallpaperType enum.
    Some(match t {
        0..=4 => WallpaperKind::Application,
        5 | 6 => WallpaperKind::Web,
        7 => WallpaperKind::Url,
        8 | 10 => WallpaperKind::Video,
        9 => WallpaperKind::Gif,
        11 | 12 => WallpaperKind::Image,
        _ => return None,
    })
}

pub fn load(dir: &Path) -> Option<Wallpaper> {
    let data = std::fs::read(dir.join(INFO_FILE)).ok()?;
    let data = data.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(&data);
    let json: Value = serde_json::from_slice(data).ok()?;
    let get = |k: &str| json.get(k).and_then(Value::as_str).unwrap_or("").to_string();
    let kind = kind_from_lively(json.get("Type").and_then(Value::as_i64).unwrap_or(-1))?;
    let file = get("FileName");
    let absolute = json.get("IsAbsolutePath").and_then(Value::as_bool).unwrap_or(false);
    let (root, entry) = if kind == WallpaperKind::Url {
        (PathBuf::new(), file)
    } else if absolute {
        let p = PathBuf::from(&file);
        let parent = p.parent().map(Path::to_path_buf).unwrap_or_default();
        let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        (parent, name)
    } else {
        (dir.to_path_buf(), file)
    };
    let preview = [get("Preview"), get("Thumbnail")]
        .into_iter()
        .filter(|s| !s.is_empty())
        .map(|p| if Path::new(&p).is_absolute() { PathBuf::from(p) } else { dir.join(p) })
        .find(|p| p.is_file());
    let folder = dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    Some(Wallpaper {
        id: format!("lively:{folder}"),
        title: if get("Title").is_empty() { folder.clone() } else { get("Title") },
        kind,
        source: Source::Lively,
        size_bytes: if root.as_os_str().is_empty() { 0 } else { util::dir_size(&root) },
        root,
        entry,
        preview,
        description: get("Desc"),
        author: get("Author"),
        tags: Vec::new(),
        content_rating: "Everyone".into(),
        properties: Vec::new(),
    })
}
