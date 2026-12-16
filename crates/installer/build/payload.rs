//! Packs the payload executables into `$OUT_DIR/payload.bin`.
//!
//! Layout (read by `src/payload.rs`):
//! - `b"PEP1"`, file count (`u32` LE), total size of all files (`u64` LE)
//! - one zstd frame holding, per file: name length (`u16` LE), UTF-8 name,
//!   size (`u64` LE), the bytes.

use std::io::Write;
use std::path::{Path, PathBuf};

/// Files the installer ships, in install order. Keep in sync with
/// `src/payload.rs`.
const FILES: [&str; 2] = ["paperengine.exe", "paperengine-engine.exe"];

fn payload_dir(root: &Path) -> PathBuf {
    match std::env::var_os("PE_PAYLOAD_DIR") {
        Some(d) if !d.is_empty() => {
            let d = PathBuf::from(d);
            if d.is_absolute() { d } else { root.join(d) }
        }
        _ => root.join("target").join("release"),
    }
}

pub fn pack(root: &Path, out: &Path) {
    println!("cargo:rerun-if-env-changed=PE_PAYLOAD_DIR");
    println!("cargo:rerun-if-env-changed=PE_REQUIRE_PAYLOAD");
    println!("cargo:rerun-if-env-changed=PE_ZSTD_LEVEL");
    let dir = payload_dir(root);
    let required = std::env::var_os("PE_REQUIRE_PAYLOAD").is_some_and(|v| v != "0");

    let mut files = Vec::new();
    let mut missing = Vec::new();
    for name in FILES {
        let path = dir.join(name);
        println!("cargo:rerun-if-changed={}", path.display());
        match std::fs::read(&path) {
            Ok(bytes) => files.push((name, bytes)),
            Err(_) => missing.push(path),
        }
    }

    let target = out.join("payload.bin");
    if !missing.is_empty() {
        let list: Vec<String> = missing.iter().map(|p| p.display().to_string()).collect();
        if required {
            panic!("payload files missing: {}", list.join(", "));
        }
        // A plain `cargo build` of the workspace should not fail just because
        // the release executables were not built first. The installer then
        // refuses to install and says so.
        println!("cargo:warning=installer payload missing ({}); building an installer without payload", list.join(", "));
        let mut data = b"PEP1".to_vec();
        data.extend_from_slice(&0u32.to_le_bytes());
        data.extend_from_slice(&0u64.to_le_bytes());
        std::fs::write(&target, data).expect("write payload.bin");
        return;
    }

    let total: u64 = files.iter().map(|(_, b)| b.len() as u64).sum();
    let level: i32 = std::env::var("PE_ZSTD_LEVEL").ok().and_then(|v| v.parse().ok()).unwrap_or(19);
    let mut data = b"PEP1".to_vec();
    data.extend_from_slice(&(files.len() as u32).to_le_bytes());
    data.extend_from_slice(&total.to_le_bytes());

    let mut enc = zstd::stream::Encoder::new(data, level).expect("zstd encoder");
    let threads = std::thread::available_parallelism().map(|n| n.get() as u32).unwrap_or(1);
    let _ = enc.multithread(threads);
    enc.include_checksum(true).expect("zstd checksum");
    for (name, bytes) in &files {
        enc.write_all(&(name.len() as u16).to_le_bytes()).unwrap();
        enc.write_all(name.as_bytes()).unwrap();
        enc.write_all(&(bytes.len() as u64).to_le_bytes()).unwrap();
        enc.write_all(bytes).unwrap();
    }
    let data = enc.finish().expect("zstd finish");
    std::fs::write(&target, &data).expect("write payload.bin");
    println!(
        "cargo:warning=installer payload from {}: {} files, {:.1} MB -> {:.1} MB",
        dir.display(),
        files.len(),
        total as f64 / 1e6,
        data.len() as f64 / 1e6
    );
}
