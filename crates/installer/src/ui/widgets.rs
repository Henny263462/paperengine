//! Flat controls for the setup window. rust-glass draws glass controls,
//! which suit the app over a wallpaper; a plain installer window reads
//! better with flat ones.

use rust_glass::accessibility::Role;
use rust_glass::context::Cursor;
use rust_glass::prelude::*;

use super::kit::{ACCENT, palette};

const RADIUS: f32 = 6.0;

/// A push button. `primary` fills it with the accent colour.
pub fn button(ui: &mut Ui, label: &str, width: f32, primary: bool, dark: bool) -> Response {
    let h = 32.0;
    let r = ui.allocate_response(vec2(width, h), Sense::Click);
    let enabled = ui.enabled;
    if enabled {
        ui.ctx.focusable(r.id);
    }
    if let Some(n) = ui.access(r.id, Role::Button, r.rect) {
        n.label(label);
    }
    if r.hovered && enabled {
        ui.ctx.cursor = Cursor::Pointer;
    }
    let hover = ui.ctx.animate_bool(r.id.with("hover"), r.hovered && enabled, Tuning::SNAP);
    let pal = palette(dark);
    let (fill, text) = if primary {
        let shade = if dark { Color::WHITE } else { Color::BLACK };
        (ACCENT.lerp(shade, 0.10 * hover + if r.held { 0.08 } else { 0.0 }), Color::WHITE)
    } else {
        let base = if dark { Color::white(0.07 + 0.05 * hover) } else { Color::white(1.0).lerp(Color::gray(0.94), hover) };
        (base, pal.text)
    };
    let alpha = if enabled { 1.0 } else { 0.45 };
    let l = ui.layout_text(label, &TextStyle::new(13.5).weight(Weight::Semibold));
    let mut p = ui.painter();
    p.fill(r.rect, RADIUS, fill.fade(alpha));
    if !primary {
        p.stroke(r.rect, RADIUS, 1.0, if dark { Color::white(0.10) } else { Color::black(0.14) }.fade(alpha));
    }
    p.text_centered(r.rect, &l, text.fade(alpha), 1.0);
    ui.focus_ring(r.id, r.rect, RADIUS);
    r
}

/// A square checkbox with a label.
pub fn checkbox(ui: &mut Ui, on: &mut bool, label: &str, dark: bool) -> Response {
    let b = 18.0;
    let l = ui.layout_text(label, &TextStyle::new(14.0));
    let mut r = ui.allocate_response(vec2(b + 10.0 + l.size.x, 30.0), Sense::Click);
    ui.ctx.focusable(r.id);
    if r.clicked {
        *on = !*on;
        r.changed = true;
    }
    if let Some(n) = ui.access(r.id, Role::CheckBox, r.rect) {
        n.label(label).toggled(*on);
    }
    if r.hovered {
        ui.ctx.cursor = Cursor::Pointer;
    }
    let t = ui.ctx.animate_bool(r.id.with("on"), *on, Tuning::SNAP);
    let pal = palette(dark);
    let bx = Rect::from_center_size(vec2(r.rect.min.x + b * 0.5, r.rect.center().y), Vec2::splat(b));
    let off = if dark { Color::white(0.06) } else { Color::WHITE };
    let edge = if dark { Color::white(0.28) } else { Color::black(0.32) };
    let mut p = ui.painter();
    p.fill(bx, 4.0, off.lerp(ACCENT, t));
    p.stroke(bx, 4.0, 1.0, edge.lerp(ACCENT, t));
    if t > 0.02 {
        let c = bx.center();
        let (p0, p1, p2) = (c + vec2(-4.2, 0.2), c + vec2(-1.3, 3.1), c + vec2(4.3, -3.2));
        p.line(p0, p1, 1.8, Color::white(t));
        p.line(p1, p2, 1.8, Color::white(t));
    }
    p.text(vec2(bx.max.x + 10.0, r.rect.center().y - l.size.y * 0.5), &l, pal.text);
    ui.focus_ring(r.id, bx, 4.0);
    r
}

/// A thin progress bar across the full width.
pub fn progress(ui: &mut Ui, value: f32, dark: bool) {
    let w = ui.available_width();
    let r = ui.allocate_response(vec2(w, 6.0), Sense::Hover);
    if let Some(n) = ui.access(r.id, Role::ProgressIndicator, r.rect) {
        n.numeric(value.clamp(0.0, 1.0) as f64, 0.0, 1.0, None);
    }
    let v = ui.ctx.animate(r.id, value.clamp(0.0, 1.0), Tuning::SMOOTH);
    let track = if dark { Color::white(0.10) } else { Color::black(0.08) };
    let mut p = ui.painter();
    p.fill(r.rect, 3.0, track);
    if v > 0.001 {
        let fw = (r.rect.width() * v).max(6.0);
        p.fill(Rect::from_min_size(r.rect.min, vec2(fw, r.rect.height())), 3.0, ACCENT);
    }
}
