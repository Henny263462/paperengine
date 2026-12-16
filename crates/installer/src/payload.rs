//! The embedded program files (see `build/payload.rs` for the layout).

use std::io::{BufReader, Read, Write};
use std::path::Path;
use std::time::Duration;

static DATA: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/payload.bin"));
const HEADER: usize = 16;

/// Files the payload may contain. Keep in sync with `build/payload.rs`.
pub const FILES: [&str; 2] = [crate::target::UI_EXE, crate::target::ENGINE_EXE];

pub struct Info {
    pub count: u32,
    /// Uncompressed size of all files in bytes.
    pub total: u64,
}

pub fn info() -> Info {
    if DATA.len() < HEADER || &DATA[..4] != b"PEP1" {
        return Info { count: 0, total: 0 };
    }
    Info {
        count: u32::from_le_bytes(DATA[4..8].try_into().unwrap()),
        total: u64::from_le_bytes(DATA[8..16].try_into().unwrap()),
    }
}

fn read_exact<R: Read>(r: &mut R, n: usize) -> Result<Vec<u8>, String> {
    let mut buf = vec![0u8; n];
    r.read_exact(&mut buf).map_err(|e| format!("Setup-Daten beschädigt: {e}"))?;
    Ok(buf)
}

/// Unpacks every file into `dir`, calling `progress(done, total)` in bytes.
/// Each file is written next to its target first and then swapped in, so a
/// failed write never leaves half a program behind.
pub fn extract(dir: &Path, mut progress: impl FnMut(u64, u64)) -> Result<(), String> {
    let info = info();
    if info.count == 0 {
        return Err("Dieses Setup enthält keine Programmdateien. Bitte ein vollständiges Setup herunterladen.".into());
    }
    let mut dec = zstd::stream::read::Decoder::with_buffer(&DATA[HEADER..]).map_err(|e| e.to_string())?;
    let mut done = 0u64;
    let mut chunk = vec![0u8; 1 << 20];
    for _ in 0..info.count {
        let len = u16::from_le_bytes(read_exact(&mut dec, 2)?.try_into().unwrap()) as usize;
        let name = String::from_utf8(read_exact(&mut dec, len)?).map_err(|_| "Setup-Daten beschädigt.".to_string())?;
        if !FILES.contains(&name.as_str()) {
            return Err(format!("Unerwartete Datei im Setup: {name}"));
        }
        let mut size = u64::from_le_bytes(read_exact(&mut dec, 8)?.try_into().unwrap());
        let staged = dir.join(format!("{name}.new"));
        let file = std::fs::File::create(&staged).map_err(|e| format!("{}: {e}", staged.display()))?;
        let mut out = std::io::BufWriter::new(file);
        while size > 0 {
            let n = (size as usize).min(chunk.len());
            dec.read_exact(&mut chunk[..n]).map_err(|e| format!("Setup-Daten beschädigt: {e}"))?;
            out.write_all(&chunk[..n]).map_err(|e| format!("{}: {e}", staged.display()))?;
            size -= n as u64;
            done += n as u64;
            progress(done, info.total);
        }
        let file = out.into_inner().map_err(|e| format!("{}: {e}", staged.display()))?;
        file.sync_all().map_err(|e| format!("{}: {e}", staged.display()))?;
        drop(file);
        replace(&staged, &dir.join(&name))?;
    }
    // Reading past the last file makes zstd check the frame's checksum.
    let mut rest = Vec::new();
    BufReader::new(dec).read_to_end(&mut rest).map_err(|e| format!("Setup-Daten beschädigt: {e}"))?;
    Ok(())
}

/// Moves `staged` over `dst`. A file that is still open cannot be
/// overwritten but can be renamed, so as a fallback the old file is moved
/// aside to `<name>.old` and removed when possible.
pub fn replace(staged: &Path, dst: &Path) -> Result<(), String> {
    let mut old = dst.as_os_str().to_owned();
    old.push(".old");
    let old = std::path::PathBuf::from(old);
    let mut last = String::new();
    for _ in 0..20 {
        match std::fs::rename(staged, dst) {
            Ok(()) => {
                let _ = std::fs::remove_file(&old);
                return Ok(());
            }
            Err(e) => last = e.to_string(),
        }
        let _ = std::fs::remove_file(&old);
        if std::fs::rename(dst, &old).is_ok() {
            if std::fs::rename(staged, dst).is_ok() {
                let _ = std::fs::remove_file(&old);
                return Ok(());
            }
            let _ = std::fs::rename(&old, dst);
        }
        std::thread::sleep(Duration::from_millis(250));
    }
    let _ = std::fs::remove_file(staged);
    Err(format!("{} ist in Benutzung und kann nicht ersetzt werden ({last}).", dst.display()))
}
