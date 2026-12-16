//! Wallpaper discovery across all sources.

use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};

use crate::config::Config;
use crate::model::{LOCAL_MANIFEST, LocalManifest, Source, Wallpaper, WallpaperKind};
use crate::{builtin, lively, paths, steam, util, we_project};

pub fn builtin_wallpapers() -> Vec<Wallpaper> {
    builtin::PRESETS
        .iter()
        .map(|p| Wallpaper {
            id: format!("builtin:{}", p.name),
            title: p.title.to_string(),
            kind: WallpaperKind::Shader,
            source: Source::Builtin,
            root: PathBuf::new(),
            entry: p.name.to_string(),
            preview: None,
            description: p.description.to_string(),
            author: "PaperEngine".into(),
            tags: vec!["Shader".into()],
            content_rating: "Everyone".into(),
            properties: Vec::new(),
            size_bytes: 0,
        })
        .collect()
}

/// Load a folder that is a wallpaper on its own (any supported manifest).
pub fn load_folder(dir: &Path, source: Source, id: String) -> Option<Wallpaper> {
    if dir.join(LOCAL_MANIFEST).is_file() {
        let data = std::fs::read(dir.join(LOCAL_MANIFEST)).ok()?;
        let m: LocalManifest = serde_json::from_slice(&data).ok()?;
        return Some(Wallpaper {
            id,
            title: m.title,
            kind: m.kind,
            source,
            root: dir.to_path_buf(),
            entry: m.entry.clone(),
            preview: m.preview.map(|p| dir.join(p)).filter(|p| p.is_file()).or_else(|| {
                // Images preview themselves.
                matches!(m.kind, WallpaperKind::Image | WallpaperKind::Gif).then(|| dir.join(&m.entry))
            }),
            description: m.description,
            author: m.author,
            tags: m.tags,
            content_rating: "Everyone".into(),
            properties: Vec::new(),
            size_bytes: util::dir_size(dir),
        });
    }
    if dir.join(we_project::PROJECT_FILE).is_file() {
        return we_project::load(dir, source, id);
    }
    if dir.join(lively::INFO_FILE).is_file() {
        let mut w = lively::load(dir)?;
        w.id = id;
        w.source = source;
        return Some(w);
    }
    None
}

fn path_hash(p: &Path) -> String {
    let mut h = Sha256::new();
    h.update(p.to_string_lossy().to_ascii_lowercase().as_bytes());
    let d = h.finalize();
    d.iter().take(8).map(|b| format!("{b:02x}")).collect()
}

/// A loose media file in an extra folder.
fn load_loose_file(file: &Path) -> Option<Wallpaper> {
    let kind = WallpaperKind::from_extension(&util::lower_ext(file))?;
    let root = file.parent()?.to_path_buf();
    let name = file.file_name()?.to_string_lossy().into_owned();
    let title = file.file_stem()?.to_string_lossy().into_owned();
    Some(Wallpaper {
        id: format!("folder:{}", path_hash(file)),
        title,
        kind,
        source: Source::Folder,
        root,
        entry: name,
        preview: matches!(kind, WallpaperKind::Image | WallpaperKind::Gif).then(|| file.to_path_buf()),
        description: String::new(),
        author: String::new(),
        tags: Vec::new(),
        content_rating: "Everyone".into(),
        properties: Vec::new(),
        size_bytes: std::fs::metadata(file).map(|m| m.len()).unwrap_or(0),
    })
}

fn subdirs(dir: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(dir)
        .map(|rd| rd.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect())
        .unwrap_or_default();
    v.sort();
    v
}

pub fn local_wallpapers() -> Vec<Wallpaper> {
    subdirs(&paths::library_dir())
        .into_iter()
        .filter_map(|d| {
            let name = d.file_name()?.to_string_lossy().into_owned();
            load_folder(&d, Source::Local, format!("local:{name}"))
        })
        .collect()
}

pub fn workshop_wallpapers() -> Vec<Wallpaper> {
    let mut out = Vec::new();
    for content in steam::workshop_content_dirs() {
        for d in subdirs(&content) {
            let Some(id) = d.file_name().and_then(|n| n.to_str()).and_then(|n| n.parse::<u64>().ok()) else {
                continue;
            };
            if let Some(w) = we_project::load(&d, Source::SteamWorkshop { id }, format!("workshop:{id}")) {
                out.push(w);
            }
        }
    }
    out
}

pub fn lively_wallpapers() -> Vec<Wallpaper> {
    lively::library_dirs()
        .iter()
        .flat_map(|d| subdirs(d))
        .filter_map(|d| lively::load(&d))
        .collect()
}

pub fn folder_wallpapers(folder: &Path) -> Vec<Wallpaper> {
    let mut out = Vec::new();
    // The folder itself may be a single wallpaper.
    if let Some(w) = load_folder(folder, Source::Folder, format!("folder:{}", path_hash(folder))) {
        return vec![w];
    }
    let Ok(rd) = std::fs::read_dir(folder) else { return out };
    let mut entries: Vec<PathBuf> = rd.flatten().map(|e| e.path()).collect();
    entries.sort();
    for p in entries {
        if p.is_dir() {
            if let Some(w) = load_folder(&p, Source::Folder, format!("folder:{}", path_hash(&p))) {
                out.push(w);
            }
        } else if let Some(w) = load_loose_file(&p) {
            out.push(w);
        }
    }
    out
}

/// Everything PaperEngine can show, according to the config's source toggles.
pub fn discover(config: &Config) -> Vec<Wallpaper> {
    let mut all = builtin_wallpapers();
    all.extend(local_wallpapers());
    if config.include_workshop {
        all.extend(workshop_wallpapers());
    }
    if config.include_lively {
        all.extend(lively_wallpapers());
    }
    for f in &config.extra_folders {
        all.extend(folder_wallpapers(f));
    }
    // Deduplicate by id, first wins.
    let mut seen = std::collections::HashSet::new();
    all.retain(|w| seen.insert(w.id.clone()));
    all
}

/// Resolve one wallpaper id without discovering everything (used by the
/// engine). Falls back to a full discovery for folder ids.
pub fn resolve(id: &str, config: &Config) -> Option<Wallpaper> {
    let (prefix, rest) = id.split_once(':')?;
    match prefix {
        "builtin" => builtin_wallpapers().into_iter().find(|w| w.id == id),
        "local" => load_folder(&paths::library_dir().join(rest), Source::Local, id.to_string()),
        "workshop" => {
            let wid: u64 = rest.parse().ok()?;
            steam::workshop_content_dirs()
                .into_iter()
                .map(|c| c.join(rest))
                .find(|d| d.is_dir())
                .and_then(|d| we_project::load(&d, Source::SteamWorkshop { id: wid }, id.to_string()))
        }
        "lively" => lively::library_dirs().into_iter().map(|d| d.join(rest)).find(|d| d.is_dir()).and_then(|d| lively::load(&d)),
        _ => discover(config).into_iter().find(|w| w.id == id),
    }
}
