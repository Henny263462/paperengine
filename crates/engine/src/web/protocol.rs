//! The `pe` custom protocol: serves wallpaper files with range support and
//! the CSP that keeps sandboxed wallpapers offline.

use std::borrow::Cow;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Component, Path, PathBuf};

use wry::http::{Request, Response, StatusCode, header};

use super::PLAYER_PATH;

const MAX_CHUNK: u64 = 8 * 1024 * 1024;

fn content_type(path: &Path) -> &'static str {
    match paperengine_core::util::lower_ext(path).as_str() {
        "html" | "htm" => "text/html; charset=utf-8",
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "json" => "application/json",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "svg" => "image/svg+xml",
        "bmp" => "image/bmp",
        "ico" => "image/x-icon",
        "mp4" | "m4v" => "video/mp4",
        "webm" => "video/webm",
        "mkv" => "video/x-matroska",
        "mov" => "video/quicktime",
        "ogv" => "video/ogg",
        "mp3" => "audio/mpeg",
        "ogg" => "audio/ogg",
        "wav" => "audio/wav",
        "woff" => "font/woff",
        "woff2" => "font/woff2",
        "ttf" => "font/ttf",
        "otf" => "font/otf",
        "wasm" => "application/wasm",
        "glsl" | "frag" | "vert" | "txt" => "text/plain; charset=utf-8",
        _ => "application/octet-stream",
    }
}

fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(v) = u8::from_str_radix(&s[i + 1..i + 3], 16) {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

pub(super) fn percent_encode_path(s: &str) -> String {
    s.split('/')
        .map(|seg| {
            seg.bytes()
                .map(|b| {
                    if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }
                })
                .collect::<String>()
        })
        .collect::<Vec<_>>()
        .join("/")
}

/// Map a request path to a file inside `root`, refusing traversal.
fn resolve(root: &Path, url_path: &str) -> Option<PathBuf> {
    let rel = percent_decode(url_path.trim_start_matches('/'));
    let rel = Path::new(&rel);
    if rel.components().any(|c| !matches!(c, Component::Normal(_))) {
        return None;
    }
    let full = root.join(rel);
    let canon = full.canonicalize().ok()?;
    let root_canon = root.canonicalize().ok()?;
    canon.starts_with(&root_canon).then_some(canon)
}

fn csp(sandbox: bool) -> &'static str {
    if sandbox {
        "default-src 'self' 'unsafe-inline' 'unsafe-eval' data: blob:; connect-src 'self' data: blob:; \
         img-src 'self' data: blob:; media-src 'self' data: blob:; font-src 'self' data:; frame-src 'self'; \
         worker-src 'self' blob:; form-action 'none'"
    } else {
        "default-src * 'unsafe-inline' 'unsafe-eval' data: blob:"
    }
}

pub(super) fn respond(root: &Path, player: &str, sandbox: bool, req: &Request<Vec<u8>>) -> Response<Cow<'static, [u8]>> {
    let path = req.uri().path();
    let base = |status: StatusCode| Response::builder().status(status).header(header::CONTENT_SECURITY_POLICY, csp(sandbox));
    if path == PLAYER_PATH {
        return base(StatusCode::OK)
            .header(header::CONTENT_TYPE, "text/html; charset=utf-8")
            .body(Cow::Owned(player.as_bytes().to_vec()))
            .unwrap();
    }
    let Some(file) = resolve(root, path) else {
        return base(StatusCode::NOT_FOUND).body(Cow::Borrowed(&b"not found"[..])).unwrap();
    };
    let Ok(mut f) = std::fs::File::open(&file) else {
        return base(StatusCode::NOT_FOUND).body(Cow::Borrowed(&b"not found"[..])).unwrap();
    };
    let len = f.metadata().map(|m| m.len()).unwrap_or(0);
    let ctype = content_type(&file);
    let range = req
        .headers()
        .get(header::RANGE)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("bytes="))
        .and_then(|v| {
            let (a, b) = v.split_once('-')?;
            let start: u64 = if a.is_empty() { len.saturating_sub(b.parse().ok()?) } else { a.parse().ok()? };
            let end: u64 = if a.is_empty() || b.is_empty() { len.saturating_sub(1) } else { b.parse().ok()? };
            Some((start, end.min(len.saturating_sub(1))))
        });
    let is_media = ctype.starts_with("video/") || ctype.starts_with("audio/");
    if let Some((start, end)) = range.or_else(|| (is_media && len > MAX_CHUNK).then_some((0, len - 1))) {
        if start >= len || start > end {
            return base(StatusCode::RANGE_NOT_SATISFIABLE)
                .header(header::CONTENT_RANGE, format!("bytes */{len}"))
                .body(Cow::Borrowed(&[][..]))
                .unwrap();
        }
        let end = end.min(start + MAX_CHUNK - 1);
        let mut buf = vec![0u8; (end - start + 1) as usize];
        if f.seek(SeekFrom::Start(start)).is_err() || f.read_exact(&mut buf).is_err() {
            return base(StatusCode::INTERNAL_SERVER_ERROR).body(Cow::Borrowed(&[][..])).unwrap();
        }
        return base(StatusCode::PARTIAL_CONTENT)
            .header(header::CONTENT_TYPE, ctype)
            .header(header::ACCEPT_RANGES, "bytes")
            .header(header::CONTENT_RANGE, format!("bytes {start}-{end}/{len}"))
            .header(header::CONTENT_LENGTH, buf.len().to_string())
            .body(Cow::Owned(buf))
            .unwrap();
    }
    let mut buf = Vec::with_capacity(len as usize);
    let _ = f.read_to_end(&mut buf);
    base(StatusCode::OK)
        .header(header::CONTENT_TYPE, ctype)
        .header(header::ACCEPT_RANGES, "bytes")
        .body(Cow::Owned(buf))
        .unwrap()
}
