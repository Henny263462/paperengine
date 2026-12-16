//! Policy: decides whether a wallpaper may be shown.

use super::{ScanCache, ScanOptions, ScanReport, Verdict, scan_wallpaper, store_report};
use crate::config::Config;
use crate::model::{Wallpaper, WallpaperKind};

/// Decide whether a wallpaper may be shown. Returns the reason if blocked.
pub fn block_reason(w: &Wallpaper, report: Option<&ScanReport>, config: &Config) -> Option<String> {
    if w.kind == WallpaperKind::Application {
        return Some("Programm-Wallpaper (.exe) werden aus Sicherheitsgründen nie ausgeführt.".into());
    }
    if !w.is_scannable() {
        return None;
    }
    let Some(r) = report else {
        return config.security.auto_scan.then(|| "Noch nicht gescannt.".into());
    };
    match r.verdict {
        Verdict::Malicious => Some(format!(
            "Gefährlich: {}",
            r.findings.first().map(|f| f.message.as_str()).unwrap_or("Bedrohung erkannt")
        )),
        Verdict::Suspicious if config.security.block_suspicious && !config.settings_for(&w.id).allow_suspicious => Some(format!(
            "Verdächtig: {} (in den Details freigeben)",
            r.findings.first().map(|f| f.message.as_str()).unwrap_or("Auffälligkeiten")
        )),
        _ => None,
    }
}

/// Use the cached report or scan now (blocking), then apply the policy.
/// Returns the report and the block reason.
pub fn check(w: &Wallpaper, config: &Config) -> (Option<ScanReport>, Option<String>) {
    if !w.is_scannable() {
        return (None, block_reason(w, None, config));
    }
    let cache = ScanCache::load();
    let report = match cache.valid_report(w) {
        Some(r) => Some(r.clone()),
        None if config.security.auto_scan => {
            let r = scan_wallpaper(w, ScanOptions::from_config(config));
            store_report(r.clone());
            Some(r)
        }
        None => None,
    };
    let reason = block_reason(w, report.as_ref(), config);
    (report, reason)
}
