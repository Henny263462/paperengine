//! Rasterises `assets/icon.svg`: an `.ico` for the exe resource and raw RGBA
//! images (`icon-<size>.rgba`, straight alpha) for the window and the page.

use std::path::{Path, PathBuf};

use resvg::{tiny_skia, usvg};

/// Sizes inside the `.ico`.
const ICO_SIZES: [u32; 8] = [16, 20, 24, 32, 40, 48, 64, 256];
/// Raw sizes embedded for drawing at runtime. Keep in sync with `src/icon.rs`.
const RAW_SIZES: [u32; 4] = [64, 96, 128, 192];

fn rasterise(tree: &usvg::Tree, size: u32) -> tiny_skia::Pixmap {
    let mut pm = tiny_skia::Pixmap::new(size, size).expect("pixmap");
    let s = size as f32 / tree.size().width().max(tree.size().height());
    resvg::render(tree, tiny_skia::Transform::from_scale(s, s), &mut pm.as_mut());
    pm
}

pub fn render(svg: &Path, out: &Path) -> PathBuf {
    let data = std::fs::read(svg).unwrap_or_else(|e| panic!("read {}: {e}", svg.display()));
    let mut opt = usvg::Options::default();
    let db = opt.fontdb_mut();
    db.load_system_fonts();
    // The SVG asks for the system UI font; on Windows that is Segoe UI.
    db.set_sans_serif_family("Segoe UI");
    let tree = usvg::Tree::from_data(&data, &opt).expect("parse icon.svg");

    let mut pngs = Vec::new();
    for size in ICO_SIZES {
        let pm = rasterise(&tree, size);
        pngs.push((size, pm.encode_png().expect("encode png")));
    }
    let ico = out.join("icon.ico");
    std::fs::write(&ico, ico_bytes(&pngs)).expect("write icon.ico");

    for size in RAW_SIZES {
        let pm = rasterise(&tree, size);
        let mut rgba = Vec::with_capacity((size * size * 4) as usize);
        for px in pm.pixels() {
            let c = px.demultiply();
            rgba.extend_from_slice(&[c.red(), c.green(), c.blue(), c.alpha()]);
        }
        std::fs::write(out.join(format!("icon-{size}.rgba")), rgba).expect("write rgba icon");
    }
    ico
}

/// An `.ico` whose images are PNGs (supported since Windows Vista).
fn ico_bytes(images: &[(u32, Vec<u8>)]) -> Vec<u8> {
    let mut v = Vec::new();
    v.extend_from_slice(&0u16.to_le_bytes());
    v.extend_from_slice(&1u16.to_le_bytes());
    v.extend_from_slice(&(images.len() as u16).to_le_bytes());
    let mut offset = 6 + 16 * images.len() as u32;
    for (size, png) in images {
        let dim = if *size >= 256 { 0 } else { *size as u8 };
        v.extend_from_slice(&[dim, dim, 0, 0]);
        v.extend_from_slice(&1u16.to_le_bytes());
        v.extend_from_slice(&32u16.to_le_bytes());
        v.extend_from_slice(&(png.len() as u32).to_le_bytes());
        v.extend_from_slice(&offset.to_le_bytes());
        offset += png.len() as u32;
    }
    for (_, png) in images {
        v.extend_from_slice(png);
    }
    v
}
