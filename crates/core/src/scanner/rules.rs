//! Static rules: executable extensions, web script patterns, file magic and
//! Unicode filename tricks.

use std::sync::OnceLock;

use regex::Regex;

use super::Severity;

pub(super) const EXECUTABLE_EXTS: &[&str] = &[
    "exe", "dll", "scr", "com", "pif", "bat", "cmd", "ps1", "psm1", "psd1", "vbs", "vbe", "jse", "wsf", "wsh",
    "msi", "msp", "mst", "lnk", "hta", "jar", "reg", "cpl", "sys", "drv", "ocx", "appx", "msix", "appinstaller",
    "application", "gadget", "sct", "inf", "chm", "scf", "xll", "py", "pyw",
];

pub(super) const WEB_TEXT_EXTS: &[&str] = &["html", "htm", "js", "mjs", "cjs", "json", "svg", "css", "xhtml"];

pub(super) struct Rule {
    pub(super) severity: Severity,
    pub(super) re: Regex,
    pub(super) message: &'static str,
}

pub(super) fn web_rules() -> &'static [Rule] {
    static RULES: OnceLock<Vec<Rule>> = OnceLock::new();
    RULES.get_or_init(|| {
        let r = |severity, pat: &str, message| Rule { severity, re: Regex::new(pat).unwrap(), message };
        vec![
            r(Severity::Danger, r"(?i)coin-?hive|cryptonight|crypto-?loot|webminepool|deepminer|minero\.cc|jsecoin|coinimp|monerominer|webmine\.(cz|pro)|stratum\+(tcp|ssl)", "Krypto-Miner-Code gefunden"),
            r(Severity::Danger, r#"(?i)require\s*\(\s*['"](child_process|fs|net|os)['"]\s*\)"#, "Versucht Node.js-Systemzugriff (child_process/fs)"),
            r(Severity::Danger, r"(?i)ActiveXObject|WScript\.Shell|Shell\.Application|Scripting\.FileSystemObject", "Nutzt Windows-Skript-Hosts (ActiveX/WScript)"),
            r(Severity::Danger, r"(?i)powershell(\.exe)?\s+-(e|enc|encodedcommand|nop|w\s+hidden)|cmd(\.exe)?\s+/c\s", "Enthält Kommandozeilen-Aufrufe (PowerShell/cmd)"),
            r(Severity::Warning, r"(?i)eval\s*\(\s*(atob|unescape|decodeURIComponent|String\.fromCharCode)\s*\(", "Führt verschleierten Code aus (eval + Dekodierung)"),
            r(Severity::Warning, r"(?i)new\s+Function\s*\(\s*(atob|unescape)\s*\(", "Erzeugt Funktionen aus verschleiertem Text"),
            r(Severity::Warning, r"(?i)document\.write\s*\(\s*unescape\s*\(", "Schreibt verschleiertes HTML (document.write + unescape)"),
            r(Severity::Warning, r#"(?i)\.download\s*=|window\.open\s*\(\s*['"]https?:"#, "Löst Downloads oder Pop-ups aus"),
            r(Severity::Warning, r#"(?i)(window\.)?location(\.href)?\s*=\s*['"]https?:"#, "Leitet auf eine externe Seite um"),
            r(Severity::Info, r"(?i)navigator\.sendBeacon|document\.cookie", "Liest Cookies oder sendet Tracking-Beacons"),
            r(Severity::Info, r"(?i)new\s+WebSocket\s*\(", "Öffnet WebSocket-Verbindungen"),
        ]
    })
}

pub(super) fn url_host_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r#"(?i)(?:src\s*=\s*|href\s*=\s*|fetch\s*\(\s*|WebSocket\s*\(\s*|url\s*\(\s*|\.open\s*\(\s*['"][A-Z]+['"]\s*,\s*|import\s+|from\s+)['"]?(?:https?|wss?)://([a-z0-9][a-z0-9.\-]*)"#).unwrap()
    })
}

pub(super) fn obfuscation_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"(\\x[0-9a-fA-F]{2}){400,}|[A-Za-z0-9+/]{20000,}={0,2}").unwrap())
}

/// Does the file look like a Windows PE executable?
pub(super) fn is_pe(head: &[u8]) -> bool {
    if head.len() < 64 || &head[..2] != b"MZ" {
        return false;
    }
    let off = u32::from_le_bytes([head[60], head[61], head[62], head[63]]) as usize;
    off + 4 <= head.len() && &head[off..off + 4] == b"PE\0\0" || off >= head.len()
}

pub(super) fn magic_matches(ext: &str, head: &[u8]) -> Option<bool> {
    let starts = |s: &[u8]| head.starts_with(s);
    Some(match ext {
        "png" => starts(b"\x89PNG"),
        "jpg" | "jpeg" => starts(b"\xFF\xD8"),
        "gif" => starts(b"GIF8"),
        "bmp" => starts(b"BM"),
        "webp" => head.len() >= 12 && &head[0..4] == b"RIFF" && &head[8..12] == b"WEBP",
        "mp4" | "m4v" | "mov" => head.len() >= 12 && &head[4..8] == b"ftyp",
        "webm" | "mkv" => starts(b"\x1A\x45\xDF\xA3"),
        "ogv" | "ogg" => starts(b"OggS"),
        _ => return None,
    })
}

pub(super) fn has_unicode_trick(name: &str) -> bool {
    name.chars().any(|c| matches!(c, '\u{202E}' | '\u{202D}' | '\u{200F}' | '\u{2066}'..='\u{2069}'))
}
