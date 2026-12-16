//! Per-wallpaper report cache, keyed by wallpaper id and validated against
//! the folder fingerprint.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::{ScanReport, fingerprint};
use crate::model::Wallpaper;
use crate::{paths, util};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ScanCache {
    pub reports: BTreeMap<String, ScanReport>,
}

impl ScanCache {
    pub fn load() -> ScanCache {
        std::fs::read(paths::scan_cache_path())
            .ok()
            .and_then(|d| serde_json::from_slice(&d).ok())
            .unwrap_or_default()
    }

    pub fn save(&self) -> anyhow::Result<()> {
        util::write_json_atomic(&paths::scan_cache_path(), self)
    }

    /// A cached report that still matches the files on disk.
    pub fn valid_report(&self, w: &Wallpaper) -> Option<&ScanReport> {
        let r = self.reports.get(&w.id)?;
        (r.fingerprint == fingerprint(&w.root)).then_some(r)
    }

    pub fn insert(&mut self, r: ScanReport) {
        self.reports.insert(r.wallpaper_id.clone(), r);
    }
}

/// Load the cache, insert one report and save (merging with whatever the
/// other process wrote meanwhile).
pub fn store_report(r: ScanReport) {
    let mut cache = ScanCache::load();
    cache.insert(r);
    if let Err(e) = cache.save() {
        log::warn!("scan cache save failed: {e}");
    }
}
