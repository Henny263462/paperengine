//! Microsoft Defender: `MpCmdRun.exe -Scan -ScanType 3` on a folder.

use std::io::Read;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use super::EngineResult;

pub fn find_mpcmdrun() -> Option<PathBuf> {
    let platform = PathBuf::from(r"C:\ProgramData\Microsoft\Windows Defender\Platform");
    if let Ok(rd) = std::fs::read_dir(&platform) {
        let mut versions: Vec<PathBuf> = rd.flatten().map(|e| e.path().join("MpCmdRun.exe")).filter(|p| p.is_file()).collect();
        versions.sort();
        if let Some(p) = versions.pop() {
            return Some(p);
        }
    }
    let pf = std::env::var("ProgramFiles").unwrap_or_else(|_| r"C:\Program Files".into());
    let p = PathBuf::from(pf).join("Windows Defender").join("MpCmdRun.exe");
    p.is_file().then_some(p)
}

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub fn defender_scan(path: &Path) -> EngineResult {
    let Some(exe) = find_mpcmdrun() else {
        return EngineResult::Unavailable("MpCmdRun.exe nicht gefunden".into());
    };
    let child = Command::new(exe)
        .args(["-Scan", "-ScanType", "3", "-File"])
        .arg(path)
        .arg("-DisableRemediation")
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .stdin(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .spawn();
    let mut child = match child {
        Ok(c) => c,
        Err(e) => return EngineResult::Unavailable(e.to_string()),
    };
    let mut stdout = child.stdout.take();
    let reader = std::thread::spawn(move || {
        let mut s = String::new();
        if let Some(out) = stdout.as_mut() {
            let _ = out.read_to_string(&mut s);
        }
        s
    });
    let deadline = Instant::now() + Duration::from_secs(300);
    let status = loop {
        match child.try_wait() {
            Ok(Some(s)) => break Some(s),
            Ok(None) if Instant::now() > deadline => {
                let _ = child.kill();
                break None;
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(100)),
            Err(_) => break None,
        }
    };
    let output = reader.join().unwrap_or_default();
    let Some(status) = status else {
        return EngineResult::Unavailable("Zeitüberschreitung".into());
    };
    match status.code() {
        Some(0) => EngineResult::Clean,
        Some(2) => {
            let threat = output
                .lines()
                .find_map(|l| l.trim().strip_prefix("Threat").map(|r| r.trim_start_matches([' ', ':']).trim().to_string()))
                .filter(|t| !t.is_empty())
                .unwrap_or_else(|| "unbekannte Bedrohung".into());
            EngineResult::Threat(threat)
        }
        Some(code) => EngineResult::Unavailable(format!("Defender-Code {code:#x}")),
        None => EngineResult::Unavailable("abgebrochen".into()),
    }
}
