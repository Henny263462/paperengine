//! Importing wallpapers into the PaperEngine library. Everything is staged,
//! scanned and only then moved into the library; dangerous imports go to
//! quarantine.

use std::io::Read;
use std::path::{Path, PathBuf};

use anyhow::{Context, bail};

use crate::config::Config;
use crate::model::{LOCAL_MANIFEST, LocalManifest, WallpaperKind};
use crate::scanner::{self, ScanOptions, ScanReport, Verdict};
use crate::{lively, paths, util, we_project};

const MAX_IMPORT_BYTES: u64 = 8 * 1024 * 1024 * 1024;
const MAX_ZIP_ENTRIES: usize = 50_000;
const MAX_ZIP_RATIO: u64 = 200;

#[derive(Debug, Clone)]
pub enum ImportOutcome {
    /// Imported as `local:<folder>`.
    Imported { id: String, report: ScanReport },
    /// Rated dangerous: moved to quarantine, not in the library.
    Quarantined { path: PathBuf, report: ScanReport },
}

fn new_folder_name() -> String {
    uuid::Uuid::new_v4().simple().to_string()[..12].to_string()
}

fn copy_dir(src: &Path, dst: &Path, budget: &mut u64) -> anyhow::Result<()> {
    std::fs::create_dir_all(dst)?;
    for entry in walkdir::WalkDir::new(src).follow_links(false) {
        let entry = entry?;
        if entry.path_is_symlink() {
            continue; // never follow links out of the folder
        }
        let rel = entry.path().strip_prefix(src)?;
        let target = dst.join(rel);
        if entry.file_type().is_dir() {
            std::fs::create_dir_all(&target)?;
        } else {
            let len = entry.metadata()?.len();
            if len > *budget {
                bail!("Import zu groß (max. {})", util::human_size(MAX_IMPORT_BYTES));
            }
            *budget -= len;
            std::fs::copy(entry.path(), &target)?;
        }
    }
    Ok(())
}

fn extract_zip(zip_path: &Path, dst: &Path) -> anyhow::Result<()> {
    let file = std::fs::File::open(zip_path)?;
    let compressed_total = file.metadata()?.len().max(1);
    let mut archive = zip::ZipArchive::new(file).context("Keine gültige ZIP-Datei")?;
    if archive.len() > MAX_ZIP_ENTRIES {
        bail!("ZIP enthält zu viele Dateien");
    }
    let mut total = 0u64;
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i)?;
        // Zip-slip protection: reject absolute paths and `..`.
        let Some(rel) = entry.enclosed_name() else {
            bail!("ZIP enthält unsicheren Pfad: {}", entry.name());
        };
        if entry.unix_mode().is_some_and(|m| m & 0o170000 == 0o120000) {
            continue; // symlink entry
        }
        let out = dst.join(rel);
        if entry.is_dir() {
            std::fs::create_dir_all(&out)?;
            continue;
        }
        total += entry.size();
        if total > MAX_IMPORT_BYTES || total / compressed_total > MAX_ZIP_RATIO {
            bail!("ZIP-Bombe erkannt (entpackt viel zu groß)");
        }
        if let Some(parent) = out.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let mut f = std::fs::File::create(&out)?;
        // Copy with a hard limit in case the header lies about the size.
        let declared = entry.size();
        let mut limited = (&mut entry).take(declared + 1);
        let written = std::io::copy(&mut limited, &mut f)?;
        if written > declared {
            bail!("ZIP-Eintrag größer als angegeben");
        }
    }
    Ok(())
}

/// If the staged folder contains exactly one sub-folder and nothing else,
/// use that (typical for zipped folders).
fn unwrap_single_dir(dir: &Path) -> PathBuf {
    let entries: Vec<PathBuf> = std::fs::read_dir(dir).map(|rd| rd.flatten().map(|e| e.path()).collect()).unwrap_or_default();
    if entries.len() == 1 && entries[0].is_dir() { unwrap_single_dir(&entries[0]) } else { dir.to_path_buf() }
}

fn has_known_manifest(dir: &Path) -> bool {
    dir.join(LOCAL_MANIFEST).is_file() || dir.join(we_project::PROJECT_FILE).is_file() || dir.join(lively::INFO_FILE).is_file()
}

/// Write `paperengine.json` for a folder without any manifest.
fn write_manifest(dir: &Path, title: &str) -> anyhow::Result<()> {
    let files: Vec<PathBuf> = walkdir::WalkDir::new(dir)
        .max_depth(2)
        .into_iter()
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().is_file())
        .map(|e| e.path().to_path_buf())
        .collect();
    let rel = |p: &Path| p.strip_prefix(dir).unwrap_or(p).to_string_lossy().replace('\\', "/");
    let by_kind = |k: WallpaperKind| files.iter().find(|f| WallpaperKind::from_extension(&util::lower_ext(f)) == Some(k));
    let index = files.iter().find(|f| {
        f.file_name().is_some_and(|n| n.eq_ignore_ascii_case("index.html")) && f.parent() == Some(dir)
    });
    let (kind, entry) = if let Some(i) = index {
        (WallpaperKind::Web, rel(i))
    } else if let Some(v) = by_kind(WallpaperKind::Video) {
        (WallpaperKind::Video, rel(v))
    } else if let Some(s) = by_kind(WallpaperKind::Shader) {
        (WallpaperKind::Shader, rel(s))
    } else if let Some(g) = by_kind(WallpaperKind::Gif) {
        (WallpaperKind::Gif, rel(g))
    } else if let Some(i) = by_kind(WallpaperKind::Image) {
        (WallpaperKind::Image, rel(i))
    } else if let Some(h) = by_kind(WallpaperKind::Web) {
        (WallpaperKind::Web, rel(h))
    } else {
        bail!("Kein unterstütztes Wallpaper gefunden (Bild, GIF, Video, HTML, WGSL/GLSL, ZIP)");
    };
    let preview = files
        .iter()
        .find(|f| {
            let n = f.file_stem().map(|s| s.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
            (n.starts_with("preview") || n.starts_with("thumbnail"))
                && matches!(WallpaperKind::from_extension(&util::lower_ext(f)), Some(WallpaperKind::Image | WallpaperKind::Gif))
        })
        .map(|f| rel(f));
    let manifest = LocalManifest {
        title: title.to_string(),
        kind,
        entry,
        preview,
        description: String::new(),
        author: String::new(),
        tags: Vec::new(),
        imported_at: crate::status::now_secs(),
    };
    util::write_json_atomic(&dir.join(LOCAL_MANIFEST), &manifest)
}

fn finish(staged_root: PathBuf, staged: PathBuf, config: &Config) -> anyhow::Result<ImportOutcome> {
    let opts = ScanOptions::from_config(config);
    let mut report = scanner::scan_path("pending", &staged, None, opts);
    let folder = new_folder_name();
    if report.verdict == Verdict::Malicious {
        let q = paths::quarantine_dir().join(&folder);
        std::fs::rename(&staged, &q).or_else(|_| copy_dir(&staged, &q, &mut u64::MAX.clone()))?;
        let _ = std::fs::remove_dir_all(&staged_root);
        return Ok(ImportOutcome::Quarantined { path: q, report });
    }
    let dst = paths::library_dir().join(&folder);
    if std::fs::rename(&staged, &dst).is_err() {
        copy_dir(&staged, &dst, &mut MAX_IMPORT_BYTES.clone())?;
    }
    let _ = std::fs::remove_dir_all(&staged_root);
    let id = format!("local:{folder}");
    report.wallpaper_id = id.clone();
    report.fingerprint = scanner::fingerprint(&dst);
    scanner::store_report(report.clone());
    Ok(ImportOutcome::Imported { id, report })
}

/// Import a file (image, gif, video, html, shader, zip) or a folder.
pub fn import_path(src: &Path, config: &Config) -> anyhow::Result<ImportOutcome> {
    let staged_root = paths::staging_dir().join(new_folder_name());
    std::fs::create_dir_all(&staged_root)?;
    let result = (|| {
        let title = src.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "Import".into());
        let mut budget = MAX_IMPORT_BYTES;
        if src.is_dir() {
            copy_dir(src, &staged_root, &mut budget)?;
        } else if util::lower_ext(src) == "zip" {
            extract_zip(src, &staged_root)?;
        } else {
            let ext = util::lower_ext(src);
            if WallpaperKind::from_extension(&ext).is_none() {
                bail!("Dateityp .{ext} wird nicht unterstützt");
            }
            let len = std::fs::metadata(src)?.len();
            if len > budget {
                bail!("Datei zu groß");
            }
            std::fs::copy(src, staged_root.join(src.file_name().unwrap()))?;
        }
        let staged = unwrap_single_dir(&staged_root);
        if !has_known_manifest(&staged) {
            write_manifest(&staged, &title)?;
        }
        finish(staged_root.clone(), staged, config)
    })();
    if result.is_err() {
        let _ = std::fs::remove_dir_all(&staged_root);
    }
    result
}

/// Create a URL wallpaper (a web page shown on the desktop).
pub fn import_url(url: &str, title: &str) -> anyhow::Result<String> {
    if !(url.starts_with("https://") || url.starts_with("http://")) {
        bail!("Nur http(s)-Adressen sind erlaubt");
    }
    let folder = new_folder_name();
    let dir = paths::library_dir().join(&folder);
    std::fs::create_dir_all(&dir)?;
    let manifest = LocalManifest {
        title: if title.trim().is_empty() { url.to_string() } else { title.to_string() },
        kind: WallpaperKind::Url,
        entry: url.to_string(),
        preview: None,
        description: url.to_string(),
        author: String::new(),
        tags: vec!["URL".into()],
        imported_at: crate::status::now_secs(),
    };
    util::write_json_atomic(&dir.join(LOCAL_MANIFEST), &manifest)?;
    Ok(format!("local:{folder}"))
}

/// Save shader source (WGSL `fs_main`, or Shadertoy GLSL `mainImage`) as a
/// new shader wallpaper.
pub fn import_shader_code(title: &str, code: &str, glsl: bool) -> anyhow::Result<String> {
    let folder = new_folder_name();
    let dir = paths::library_dir().join(&folder);
    std::fs::create_dir_all(&dir)?;
    let file = if glsl { "shader.glsl" } else { "shader.wgsl" };
    std::fs::write(dir.join(file), code)?;
    let manifest = LocalManifest {
        title: if title.trim().is_empty() { "Eigener Shader".into() } else { title.to_string() },
        kind: WallpaperKind::Shader,
        entry: file.into(),
        preview: None,
        description: if glsl { "Shadertoy-GLSL".into() } else { "WGSL".into() },
        author: String::new(),
        tags: vec!["Shader".into()],
        imported_at: crate::status::now_secs(),
    };
    util::write_json_atomic(&dir.join(LOCAL_MANIFEST), &manifest)?;
    Ok(format!("local:{folder}"))
}

/// Delete a local library item (only `local:` ids).
pub fn delete_local(id: &str) -> anyhow::Result<()> {
    let Some(folder) = id.strip_prefix("local:") else { bail!("Nur lokale Wallpaper können gelöscht werden") };
    if folder.is_empty() || folder.contains(['/', '\\', '.']) {
        bail!("Ungültige Id");
    }
    std::fs::remove_dir_all(paths::library_dir().join(folder))?;
    Ok(())
}
