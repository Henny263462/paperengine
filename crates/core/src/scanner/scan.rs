//! Folder fingerprinting and the scan itself.

use std::collections::{BTreeMap, BTreeSet};
use std::io::Read;
use std::path::Path;

use sha2::{Digest, Sha256};

use super::amsi::amsi_scan;
use super::defender::defender_scan;
use super::rules::{EXECUTABLE_EXTS, WEB_TEXT_EXTS, has_unicode_trick, is_pe, magic_matches, obfuscation_re, url_host_re, web_rules};
use super::{EngineResult, Finding, ScanOptions, ScanReport, Severity, Verdict};
use crate::model::{Wallpaper, WallpaperKind};
use crate::util;

/// Cheap fingerprint of a folder: relative paths, sizes and mtimes.
pub fn fingerprint(root: &Path) -> String {
    let mut h = Sha256::new();
    let mut entries: Vec<(String, u64, u64)> = walkdir::WalkDir::new(root)
        .follow_links(false)
        .into_iter()
        .filter_map(|e| e.ok())
        .filter(|e| !e.file_type().is_dir())
        .map(|e| {
            let rel = e.path().strip_prefix(root).unwrap_or(e.path()).to_string_lossy().into_owned();
            let md = e.metadata().ok();
            let size = md.as_ref().map(|m| m.len()).unwrap_or(0);
            let mtime = md
                .and_then(|m| m.modified().ok())
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|d| d.as_secs())
                .unwrap_or(0);
            (rel, size, mtime)
        })
        .collect();
    entries.sort();
    for (p, s, m) in entries {
        h.update(p.as_bytes());
        h.update(s.to_le_bytes());
        h.update(m.to_le_bytes());
    }
    h.update(b"rules-v1");
    h.finalize().iter().take(16).map(|b| format!("{b:02x}")).collect()
}

/// Scan a folder (or the folder of a single file). `kind` tunes the rules:
/// executables are expected (but never run) for `Application`.
pub fn scan_path(id: &str, root: &Path, kind: Option<WallpaperKind>, opts: ScanOptions) -> ScanReport {
    let mut findings = Vec::new();
    let mut files = 0u32;
    let mut bytes = 0u64;
    let mut hosts = BTreeSet::new();
    let mut amsi_result = if opts.use_amsi { EngineResult::Clean } else { EngineResult::NotRun };
    let is_app = kind == Some(WallpaperKind::Application);

    if !root.exists() {
        return ScanReport {
            wallpaper_id: id.into(),
            verdict: Verdict::Error,
            findings: vec![Finding { severity: Severity::Warning, file: String::new(), message: "Ordner existiert nicht".into() }],
            defender: EngineResult::NotRun,
            amsi: EngineResult::NotRun,
            fingerprint: String::new(),
            scanned_at: crate::status::now_secs(),
            files: 0,
            bytes: 0,
            network_hosts: Vec::new(),
        };
    }

    for entry in walkdir::WalkDir::new(root).follow_links(false).max_depth(32) {
        let entry = match entry {
            Ok(e) => e,
            Err(e) => {
                findings.push(Finding { severity: Severity::Info, file: String::new(), message: format!("Nicht lesbar: {e}") });
                continue;
            }
        };
        let path = entry.path();
        let rel = path.strip_prefix(root).unwrap_or(path).to_string_lossy().into_owned();
        let name = entry.file_name().to_string_lossy().into_owned();
        if has_unicode_trick(&name) {
            findings.push(Finding { severity: Severity::Danger, file: rel.clone(), message: "Dateiname mit verstecktem Unicode-Steuerzeichen (Endungs-Tarnung)".into() });
        }
        if entry.path_is_symlink() {
            findings.push(Finding { severity: Severity::Warning, file: rel, message: "Symbolischer Link (kann auf Dateien außerhalb zeigen)".into() });
            continue;
        }
        if entry.file_type().is_dir() {
            continue;
        }
        files += 1;
        let len = entry.metadata().map(|m| m.len()).unwrap_or(0);
        bytes += len;
        let ext = util::lower_ext(path);

        let mut head = [0u8; 4096];
        let n = std::fs::File::open(path).and_then(|mut f| f.read(&mut head)).unwrap_or(0);
        let head = &head[..n];

        if EXECUTABLE_EXTS.contains(&ext.as_str()) {
            if is_app && matches!(ext.as_str(), "exe" | "dll") {
                findings.push(Finding { severity: Severity::Warning, file: rel.clone(), message: "Programmdatei: Programm-Wallpaper werden nie ausgeführt".into() });
            } else {
                findings.push(Finding { severity: Severity::Warning, file: rel.clone(), message: format!("Ausführbare Datei (.{ext}) in einem Wallpaper") });
            }
        } else if is_pe(head) {
            findings.push(Finding { severity: Severity::Danger, file: rel.clone(), message: format!("Getarnte Windows-Programmdatei (als .{ext})") });
        } else if magic_matches(&ext, head) == Some(false) && n >= 12 {
            findings.push(Finding { severity: Severity::Warning, file: rel.clone(), message: format!("Inhalt passt nicht zur Endung .{ext}") });
        }

        if WEB_TEXT_EXTS.contains(&ext.as_str()) && len <= 8 * 1024 * 1024 {
            if let Ok(data) = std::fs::read(path) {
                let text = String::from_utf8_lossy(&data);
                let mut seen: BTreeMap<&str, ()> = BTreeMap::new();
                for rule in web_rules() {
                    if rule.re.is_match(&text) && seen.insert(rule.message, ()).is_none() {
                        findings.push(Finding { severity: rule.severity, file: rel.clone(), message: rule.message.into() });
                    }
                }
                if obfuscation_re().is_match(&text) {
                    findings.push(Finding { severity: Severity::Info, file: rel.clone(), message: "Sehr lange kodierte Daten (evtl. verschleierter Code)".into() });
                }
                for cap in url_host_re().captures_iter(&text) {
                    hosts.insert(cap[1].to_ascii_lowercase());
                }
                if opts.use_amsi && matches!(ext.as_str(), "html" | "htm" | "js" | "mjs" | "cjs" | "svg" | "xhtml") {
                    match amsi_scan(&data, &rel) {
                        Ok(true) => {
                            findings.push(Finding { severity: Severity::Danger, file: rel.clone(), message: "Vom Virenschutz (AMSI) als schädlich erkannt".into() });
                            amsi_result = EngineResult::Threat(rel.clone());
                        }
                        Ok(false) => {}
                        Err(e) => {
                            if amsi_result == EngineResult::Clean {
                                amsi_result = EngineResult::Unavailable(e);
                            }
                        }
                    }
                }
            }
        }
    }

    if !hosts.is_empty() {
        findings.push(Finding {
            severity: Severity::Info,
            file: String::new(),
            message: format!("Möchte Internetadressen kontaktieren: {}", hosts.iter().take(6).cloned().collect::<Vec<_>>().join(", ")),
        });
    }
    if bytes > 2 * 1024 * 1024 * 1024 {
        findings.push(Finding { severity: Severity::Info, file: String::new(), message: format!("Sehr groß ({})", util::human_size(bytes)) });
    }

    let defender = if opts.use_defender { defender_scan(root) } else { EngineResult::NotRun };
    if let EngineResult::Threat(t) = &defender {
        findings.push(Finding { severity: Severity::Danger, file: String::new(), message: format!("Microsoft Defender: {t}") });
    }

    let worst = findings.iter().map(|f| f.severity).max();
    let verdict = match worst {
        Some(Severity::Danger) => Verdict::Malicious,
        Some(Severity::Warning) => Verdict::Suspicious,
        _ => Verdict::Clean,
    };
    findings.sort_by(|a, b| b.severity.cmp(&a.severity));

    ScanReport {
        wallpaper_id: id.into(),
        verdict,
        findings,
        defender,
        amsi: amsi_result,
        fingerprint: fingerprint(root),
        scanned_at: crate::status::now_secs(),
        files,
        bytes,
        network_hosts: hosts.into_iter().collect(),
    }
}

pub fn scan_wallpaper(w: &Wallpaper, opts: ScanOptions) -> ScanReport {
    scan_path(&w.id, &w.root, Some(w.kind), opts)
}
