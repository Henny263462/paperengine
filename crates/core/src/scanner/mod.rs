//! Security scanner for wallpapers ("auto virus scan").
//!
//! Three layers, all local, nothing is uploaded:
//! 1. Static rules: executables, disguised PE files, file-type mismatches,
//!    symlinks, Unicode tricks, crypto-miners and dangerous script APIs in
//!    web wallpapers.
//! 2. AMSI: every HTML/JS file is handed to the Windows Antimalware Scan
//!    Interface, i.e. to whatever antivirus is installed (Defender or a
//!    third-party AV that registered with AMSI).
//! 3. Microsoft Defender: `MpCmdRun.exe -Scan -ScanType 3` on the folder.
//!
//! Results are cached per wallpaper with a fingerprint of the file list, so
//! changed workshop items are re-scanned automatically.


mod amsi;
mod cache;
mod defender;
mod policy;
mod rules;
mod scan;

use serde::{Deserialize, Serialize};

use crate::config::Config;

pub use cache::{ScanCache, store_report};
pub use defender::{defender_scan, find_mpcmdrun};
pub use policy::{block_reason, check};
pub use scan::{fingerprint, scan_path, scan_wallpaper};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Severity {
    Info,
    Warning,
    Danger,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Verdict {
    Clean,
    Suspicious,
    Malicious,
    /// Scan could not complete (I/O error).
    Error,
}

impl Verdict {
    pub fn label(self) -> &'static str {
        match self {
            Verdict::Clean => "Sicher",
            Verdict::Suspicious => "Verdächtig",
            Verdict::Malicious => "Gefährlich",
            Verdict::Error => "Scan-Fehler",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Finding {
    pub severity: Severity,
    /// File relative to the wallpaper root ("" for the whole item).
    pub file: String,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "state", content = "detail")]
pub enum EngineResult {
    NotRun,
    Clean,
    Threat(String),
    Unavailable(String),
}

impl EngineResult {
    pub fn label(&self) -> String {
        match self {
            EngineResult::NotRun => "nicht ausgeführt".into(),
            EngineResult::Clean => "keine Bedrohung".into(),
            EngineResult::Threat(t) => format!("Bedrohung: {t}"),
            EngineResult::Unavailable(r) => format!("nicht verfügbar ({r})"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ScanReport {
    pub wallpaper_id: String,
    pub verdict: Verdict,
    pub findings: Vec<Finding>,
    pub defender: EngineResult,
    pub amsi: EngineResult,
    pub fingerprint: String,
    pub scanned_at: u64,
    pub files: u32,
    pub bytes: u64,
    /// Hosts the wallpaper wants to contact (blocked by the network sandbox).
    pub network_hosts: Vec<String>,
}

#[derive(Debug, Clone, Copy)]
pub struct ScanOptions {
    pub use_defender: bool,
    pub use_amsi: bool,
}

impl ScanOptions {
    pub fn from_config(c: &Config) -> Self {
        Self { use_defender: c.security.use_defender, use_amsi: true }
    }
}
