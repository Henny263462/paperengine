//! Settings-style rows: a title with a short description on the left, the
//! control on the right, grouped on a quiet card with hairlines between.

use rust_glass::prelude::*;

/// Corner radius of cards and groups.
pub const CARD_R: f32 = 10.0;

#[derive(Clone, Copy, Default)]
struct Width(f32);

#[derive(Clone, Copy, Default)]
struct GroupTop(f32);

fn group_key() -> Id {
    Id::new("rows-group-top")
}

/// Section heading above a group.
pub fn heading(ui: &mut Ui, title: &str) {
    ui.space(10.0);
    let c = ui.surface.text_color();
    ui.styled_text(title, TextStyle::new(15.0).weight(Weight::Semibold), c);
    ui.space(2.0);
}

/// Card fill for the current surface.
pub fn card_fill(ui: &Ui) -> Color {
    if ui.surface.darkness() > 0.5 { Color::white(0.055) } else { Color::white(0.62) }
}

/// Card outline for the current surface.
pub fn card_edge(ui: &Ui) -> Color {
    if ui.surface.darkness() > 0.5 { Color::white(0.07) } else { Color::black(0.07) }
}

/// A card holding rows. Rows inside get hairlines between them.
pub fn group<R>(ui: &mut Ui, f: impl FnOnce(&mut Ui) -> R) -> R {
    let id = ui.next_id();
    let w = ui.available_width();
    let start = ui.next_pos();
    let h: Option<Width> = ui.ctx.try_get(id);
    if h.is_none() {
        ui.ctx.request_relayout();
    }
    let h = h.map_or(0.0, |h| h.0);
    let r = Rect::from_min_size(start, vec2(w, h));
    let (fill, edge) = (card_fill(ui), card_edge(ui));
    let mut p = ui.painter();
    p.fill(r, CARD_R, fill);
    p.stroke(r, CARD_R, 1.0, edge);
    let inner = Rect { min: start + vec2(18.0, 0.0), max: vec2(start.x + w - 18.0, ui.max_rect.max.y) };
    ui.ctx.set(group_key(), GroupTop(start.y));
    let (out, used) = ui.in_rect_sized(id, inner, |ui| {
        ui.spacing = 0.0;
        f(ui)
    });
    let total = used.y;
    if (total - h).abs() > 0.5 {
        ui.ctx.set(id, Width(total));
        ui.ctx.request_relayout();
    }
    ui.allocate(vec2(w, total));
    out
}

/// A row with a title, an optional description and controls on the right.
pub fn setting(ui: &mut Ui, title: &str, desc: &str, trailing: impl FnOnce(&mut Ui)) {
    let id = ui.next_id();
    let w = ui.available_width();
    let prev: Option<Width> = ui.ctx.try_get(id);
    if prev.is_none() {
        ui.ctx.request_relayout();
    }
    // Until the controls have been measured once, give them plenty of room;
    // controls with a set width keep it either way.
    let tw = prev.map_or(w * 0.55, |p| p.0);
    let text_w = (w - tw - 28.0).max(180.0);
    let tl = ui.layout_text(title, &TextStyle::new(14.0).weight(Weight::Medium));
    let dl = (!desc.is_empty()).then(|| ui.layout_text(desc, &TextStyle::new(12.5).wrap(text_w)));
    let text_h = tl.size.y + dl.as_ref().map_or(0.0, |d| d.size.y + 3.0);
    let h = (text_h + 26.0).max(56.0);
    let r = ui.allocate(vec2(w, h));
    let top: GroupTop = ui.ctx.get(group_key());
    let (tc, sc, sep) = (ui.surface.text_color(), ui.surface.secondary_color(), ui.surface.separator_color());
    let mut p = ui.painter();
    if r.min.y - top.0 > 1.0 {
        p.fill(Rect { min: vec2(r.min.x, r.min.y - 0.5), max: vec2(r.max.x, r.min.y + 0.5) }, 0.0, sep);
    }
    let y = r.center().y - text_h * 0.5;
    p.text(vec2(r.min.x, y), &tl, tc);
    if let Some(d) = &dl {
        p.text(vec2(r.min.x, y + tl.size.y + 3.0), d, sc);
    }
    let ch = 34.0;
    let tr = Rect { min: vec2((r.max.x - tw).max(r.min.x + text_w), r.center().y - ch * 0.5), max: vec2(r.max.x, r.center().y + ch * 0.5) };
    let (_, used) = ui.row_sized(id.with("trailing"), tr, |ui| {
        ui.spacing = 10.0;
        trailing(ui)
    });
    if (used.x - tw).abs() > 0.5 {
        ui.ctx.set(id, Width(used.x));
        ui.ctx.request_relayout();
    }
}

/// A row that is only text: a title and a description, nothing to change.
pub fn info(ui: &mut Ui, title: &str, desc: &str) {
    setting(ui, title, desc, |_| {});
}

/// A small status dot followed by text, for inline states.
pub fn status(ui: &mut Ui, color: Color, text: &str) {
    let l = ui.layout_text(text, &TextStyle::new(13.0));
    let r = ui.allocate(vec2(l.size.x + 14.0, 20.0));
    let sc = ui.surface.secondary_color();
    let mut p = ui.painter();
    p.fill(Rect::from_center_size(vec2(r.min.x + 3.5, r.center().y), Vec2::splat(7.0)), Corner::Capsule, color);
    p.text(vec2(r.min.x + 14.0, r.center().y - l.size.y * 0.5), &l, sc);
}
