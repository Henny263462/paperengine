//! App icon drawn in code: rounded square, blue to pink gradient, a white "P".

fn smooth(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Signed distance to a rounded box centred at 0 with half size `b`.
fn sd_round_box(px: f32, py: f32, bx: f32, by: f32, r: f32) -> f32 {
    let qx = px.abs() - bx + r;
    let qy = py.abs() - by + r;
    let ox = qx.max(0.0);
    let oy = qy.max(0.0);
    (ox * ox + oy * oy).sqrt() + qx.max(qy).min(0.0) - r
}

pub fn rgba(size: u32) -> Vec<u8> {
    let s = size as f32;
    let aa = (s / 64.0).max(0.8);
    let mut out = vec![0u8; (size * size * 4) as usize];
    for y in 0..size {
        for x in 0..size {
            let u = (x as f32 + 0.5) / s;
            let v = (y as f32 + 0.5) / s;
            let px = (u - 0.5) * s;
            let py = (v - 0.5) * s;
            let d = sd_round_box(px, py, s * 0.47, s * 0.47, s * 0.22);
            let a = 1.0 - smooth(-aa, aa, d);
            let t = (u + v) * 0.5;
            let c0 = [90.0, 130.0, 255.0];
            let c1 = [255.0, 110.0, 200.0];
            let mut c = [0.0f32; 3];
            for i in 0..3 {
                c[i] = c0[i] + (c1[i] - c0[i]) * t;
            }
            let sheen = (1.0 - v * 1.8).max(0.0) * 0.35;
            for ch in &mut c {
                *ch += (255.0 - *ch) * sheen;
            }
            let stem = sd_round_box(px + s * 0.12, py, s * 0.07, s * 0.26, s * 0.03);
            let bx = px - s * 0.02;
            let by = py + s * 0.08;
            let ring = ((bx * bx + by * by).sqrt() - s * 0.15).abs() - s * 0.065;
            let ring = if px < -s * 0.1 { 1e3 } else { ring };
            let glyph = stem.min(ring);
            let g = 1.0 - smooth(-aa, aa, glyph);
            for ch in &mut c {
                *ch += (255.0 - *ch) * g;
            }
            let i = ((y * size + x) * 4) as usize;
            out[i] = c[0].clamp(0.0, 255.0) as u8;
            out[i + 1] = c[1].clamp(0.0, 255.0) as u8;
            out[i + 2] = c[2].clamp(0.0, 255.0) as u8;
            out[i + 3] = (a * 255.0) as u8;
        }
    }
    out
}
