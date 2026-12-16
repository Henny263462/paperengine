//! Small drawing helpers shared by the pages.

use paperengine_core::WallpaperKind;
use paperengine_core::scanner::Verdict;
use rust_glass::prelude::*;

use crate::state::State;

/// UV rectangle that crops an image of `img` size to cover `target`.
pub fn cover_uv(img: Vec2, target: Vec2) -> Rect {
    let ia = img.x / img.y.max(1.0);
    let ta = target.x / target.y.max(1.0);
    if ia > ta {
        let w = ta / ia;
        rect((1.0 - w) * 0.5, 0.0, w, 1.0)
    } else {
        let h = ia / ta;
        rect(0.0, (1.0 - h) * 0.5, 1.0, h)
    }
}

/// Shortens `text` with an ellipsis so it fits in `max_w`.
pub fn ellipsize(ctx: &mut Context, text: &str, size: f32, weight: Weight, max_w: f32) -> String {
    if ctx.measure(text, size, weight).x <= max_w {
        return text.to_string();
    }
    let chars: Vec<char> = text.chars().collect();
    let (mut lo, mut hi) = (0usize, chars.len());
    while lo < hi {
        let mid = (lo + hi).div_ceil(2);
        let s: String = chars[..mid].iter().collect::<String>() + "…";
        if ctx.measure(&s, size, weight).x <= max_w { lo = mid } else { hi = mid - 1 }
    }
    chars[..lo].iter().collect::<String>().trim_end().to_string() + "…"
}

pub fn kind_icon(kind: WallpaperKind) -> Icon {
    match kind {
        WallpaperKind::Image => Icon::Photo,
        WallpaperKind::Gif => Icon::Photo,
        WallpaperKind::Video => Icon::Play,
        WallpaperKind::Web => Icon::Grid,
        WallpaperKind::Url => Icon::Link,
        WallpaperKind::Shader => Icon::Sliders,
        WallpaperKind::Scene => Icon::Layers,
        WallpaperKind::Application => Icon::Warning,
    }
}

/// Icon, color and label for the security state of a wallpaper.
pub fn verdict_style(v: Option<Verdict>, scanning: bool) -> (Icon, Color, &'static str) {
    if scanning {
        return (Icon::Search, Color::BLUE, "Wird geprüft");
    }
    match v {
        Some(Verdict::Clean) => (Icon::Check, Color::GREEN, "Sauber"),
        Some(Verdict::Suspicious) => (Icon::Warning, Color::ORANGE, "Verdächtig"),
        Some(Verdict::Malicious) => (Icon::Warning, Color::RED, "Gefährlich"),
        Some(Verdict::Error) => (Icon::Info, Color::YELLOW, "Prüfung fehlgeschlagen"),
        None => (Icon::Info, Color::gray(0.6), "Nicht geprüft"),
    }
}

fn hash(s: &str) -> u32 {
    s.bytes().fold(2166136261u32, |h, b| (h ^ b as u32).wrapping_mul(16777619))
}

/// Colorful stand-in for a wallpaper without a preview.
pub fn placeholder(p: &mut rust_glass::Painter<'_>, r: Rect, corner: impl Into<Corner>, seed: &str, icon: Icon) {
    let h = hash(seed);
    let hue = (h % 360) as f32 / 360.0;
    let a = Color::from_hsv(hue, 0.55, 0.78);
    let b = Color::from_hsv((hue + 0.18) % 1.0, 0.65, 0.42);
    p.gradient(r, corner, a, b, vec2(0.6, 1.0));
    p.icon(r.center(), (r.height() * 0.28).clamp(16.0, 56.0), icon, Color::white(0.85));
}

/// A wallpaper picture: preview image cropped to `r`, or a placeholder.
pub fn picture(ui: &mut Ui, s: &mut State, id: &str, r: Rect, corner: f32) {
    let thumb = thumb(s, id);
    let kind = s.wallpaper(id).map(|w| w.kind).unwrap_or(WallpaperKind::Image);
    let mut p = ui.painter();
    match thumb {
        Some((img, size)) => p.image(r, corner, img, cover_uv(size, r.size()), Color::WHITE),
        None => placeholder(&mut p, r, corner, id, kind_icon(kind)),
    }
}

pub fn thumb(s: &mut State, id: &str) -> Option<(ImageId, Vec2)> {
    let State { library, images, .. } = s;
    let w = library.iter().find(|w| w.id == id)?;
    images.thumb(w)
}

/// Small label on a dark plate, for use over pictures.
pub fn badge(ui: &mut Ui, at: Vec2, text: &str, dot: Option<Color>) -> Rect {
    let l = ui.layout_text(text, &TextStyle::new(11.5).weight(Weight::Medium));
    let dw = if dot.is_some() { 11.0 } else { 0.0 };
    let r = Rect::from_min_size(at, vec2(l.size.x + 14.0 + dw, 21.0));
    let mut p = ui.painter();
    p.fill(r, 5.0, Color::black(0.62));
    if let Some(c) = dot {
        p.fill(Rect::from_center_size(vec2(r.min.x + 10.5, r.center().y), Vec2::splat(6.0)), Corner::Capsule, c);
    }
    p.text(vec2(r.min.x + 7.0 + dw, r.center().y - l.size.y * 0.5), &l, Color::white(0.92));
    r
}

/// Natural width of a fitted segmented control.
pub fn seg_width(ctx: &mut Context, labels: &[&str]) -> f32 {
    labels.iter().map(|l| ctx.measure(l, 12.8, Weight::Semibold).x + 36.0).sum::<f32>() + 2.0
}

/// Width of a button with an optional icon.
pub fn button_width(ctx: &mut Context, label: &str, icon: bool) -> f32 {
    ctx.measure(label, 14.0, Weight::Semibold).x + 32.0 + if icon { 24.0 } else { 0.0 }
}

/// Page title with a subtitle, and controls `tools_w` wide at the trailing end.
pub fn header(ui: &mut Ui, title: &str, subtitle: &str, tools_w: f32, trailing: impl FnOnce(&mut Ui)) {
    let w = ui.available_width();
    let r = ui.allocate(vec2(w, 58.0));
    let tl = ui.layout_text(title, &TextStyle::new(28.0).weight(Weight::Bold));
    let sl = ui.layout_text(subtitle, &TextStyle::new(13.0));
    let (tc, sc) = (ui.surface.text_color(), ui.surface.secondary_color());
    let mut p = ui.painter();
    p.text(vec2(r.min.x + 2.0, r.min.y), &tl, tc);
    p.text(vec2(r.min.x + 3.0, r.min.y + tl.size.y + 1.0), &sl, sc);
    let tools = Rect { min: vec2((r.max.x - tools_w).max(r.min.x), r.center().y - 20.0), max: vec2(r.max.x, r.center().y + 20.0) };
    ui.row_in_rect("header-tools", tools, trailing);
}

/// Title above a group of rows.
pub fn group_title(ui: &mut Ui, title: &str) {
    ui.space(6.0);
    let c = ui.surface.secondary_color();
    ui.styled_text(&title.to_uppercase(), TextStyle::new(11.5).weight(Weight::Semibold), c);
}

/// A rounded group of rows on a soft fill, like a grouped list.
pub fn group<R>(ui: &mut Ui, f: impl FnOnce(&mut Ui) -> R) -> R {
    let id = ui.next_id();
    let w = ui.available_width();
    let start = ui.next_pos();
    #[derive(Clone, Copy, Default)]
    struct H(f32);
    let h: Option<H> = ui.ctx.try_get(id);
    if h.is_none() {
        ui.ctx.request_relayout();
    }
    let h = h.map_or(0.0, |h| h.0);
    let r = Rect::from_min_size(start, vec2(w, h));
    let fill = if ui.surface.darkness() > 0.5 { Color::white(0.07) } else { Color::white(0.55) };
    ui.painter().fill(r, super::rows::CARD_R, fill);
    let inner = Rect { min: start + vec2(16.0, 10.0), max: vec2(start.x + w - 16.0, ui.max_rect.max.y) };
    let (out, used) = ui.in_rect_sized(id, inner, f);
    let total = used.y + 20.0;
    if (total - h).abs() > 0.5 {
        ui.ctx.set(id, H(total));
        ui.ctx.request_relayout();
    }
    ui.allocate(vec2(w, total));
    out
}

pub fn accent(rgb: [u8; 3]) -> Color {
    Color::rgb(rgb[0] as f32 / 255.0, rgb[1] as f32 / 255.0, rgb[2] as f32 / 255.0)
}
