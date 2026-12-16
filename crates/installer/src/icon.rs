//! The app icon, rasterised from `assets/icon.svg` by the build script.

const ICONS: [(u32, &[u8]); 4] = [
    (64, include_bytes!(concat!(env!("OUT_DIR"), "/icon-64.rgba"))),
    (96, include_bytes!(concat!(env!("OUT_DIR"), "/icon-96.rgba"))),
    (128, include_bytes!(concat!(env!("OUT_DIR"), "/icon-128.rgba"))),
    (192, include_bytes!(concat!(env!("OUT_DIR"), "/icon-192.rgba"))),
];

/// The smallest icon at least `px` pixels wide, or the largest there is.
/// Returns its size and straight-alpha RGBA pixels.
pub fn at_least(px: f32) -> (u32, &'static [u8]) {
    ICONS.iter().copied().find(|(s, _)| *s as f32 >= px).unwrap_or(ICONS[ICONS.len() - 1])
}
