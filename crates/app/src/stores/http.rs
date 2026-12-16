//! Small blocking HTTPS helpers on top of ureq.

use std::io::Write;
use std::path::Path;
use std::sync::LazyLock;
use std::time::Duration;

static AGENT: LazyLock<ureq::Agent> = LazyLock::new(|| {
    ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(60)))
        .user_agent(concat!("PaperEngine/", env!("CARGO_PKG_VERSION")))
        .build()
        .into()
});

/// Largest file we download: big videos and scenes stay with Steam.
const MAX_BYTES: u64 = 512 * 1024 * 1024;

pub fn get_text(url: &str) -> anyhow::Result<String> {
    let mut resp = AGENT.get(url).call()?;
    Ok(resp.body_mut().with_config().limit(32 * 1024 * 1024).read_to_string()?)
}

/// Downloads `url` to `dest` through a temporary file, so a broken download
/// never leaves a half file behind.
pub fn get_to_file(url: &str, dest: &Path) -> anyhow::Result<()> {
    let resp = AGENT.get(url).call()?;
    if let Some(dir) = dest.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = dest.with_extension("part");
    let mut reader = resp.into_body().into_reader();
    let mut file = std::fs::File::create(&tmp)?;
    let mut limited = std::io::Read::take(&mut reader, MAX_BYTES + 1);
    let n = std::io::copy(&mut limited, &mut file)?;
    file.flush()?;
    drop(file);
    if n > MAX_BYTES {
        let _ = std::fs::remove_file(&tmp);
        anyhow::bail!("Datei ist größer als {} MB", MAX_BYTES / 1024 / 1024);
    }
    std::fs::rename(&tmp, dest)?;
    Ok(())
}

/// Percent-encodes a query parameter.
pub fn encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(b as char),
            b' ' => out.push('+'),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}
