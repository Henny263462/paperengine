//! Layout and drawing helpers: a flat window with a header, the page and a
//! footer bar for the buttons.

use rust_glass::prelude::*;

/// Amber from the app icon.
pub const ACCENT: Color = Color::hex(0xD97706);
/// Edge length of the icon in the header, in points.
pub const ICON: f32 = 40.0;
pub const PAD: f32 = 28.0;
const HEADER: f32 = 92.0;
const FOOTER: f32 = 60.0;

pub struct Palette {
    pub bg: Color,
    pub footer: Color,
    pub line: Color,
    pub text: Color,
    pub secondary: Color,
}

pub fn palette(dark: bool) -> Palette {
    if dark {
        Palette {
            bg: Color::hex(0x202020),
            footer: Color::hex(0x1A1A1A),
            line: Color::white(0.08),
            text: Color::white(0.92),
            secondary: Color::white(0.58),
        }
    } else {
        Palette {
            bg: Color::hex(0xFBFBFA),
            footer: Color::hex(0xF1F1EF),
            line: Color::black(0.08),
            text: Color::black(0.86),
            secondary: Color::black(0.55),
        }
    }
}

/// Paints the window and the header. Returns the page and footer areas.
pub fn frame(ctx: &mut Context, dark: bool, icon: Option<ImageId>, subtitle: &str) -> (Rect, Rect) {
    let pal = palette(dark);
    let screen = ctx.screen;
    let footer = Rect { min: vec2(screen.min.x, screen.max.y - FOOTER), max: screen.max };
    let body = Rect { min: vec2(screen.min.x + PAD, screen.min.y + HEADER), max: vec2(screen.max.x - PAD, footer.min.y - 16.0) };
    ctx.clear_color = pal.bg;
    let mut p = ctx.background();
    p.fill(screen.expand(64.0), 0.0, pal.bg);
    p.fill(footer, 0.0, pal.footer);
    p.fill(Rect::from_min_size(footer.min, vec2(footer.width(), 1.0)), 0.0, pal.line);

    region(ctx, "header", Rect::from_min_size(screen.min, vec2(screen.width(), HEADER)), |ui| {
        let name = ui.layout_text("PaperEngine", &TextStyle::new(17.0).weight(Weight::Semibold));
        let sub = ui.layout_text(subtitle, &TextStyle::new(12.5));
        let ir = Rect::from_min_size(screen.min + vec2(PAD, PAD), Vec2::splat(ICON));
        let mut p = ui.painter();
        if let Some(icon) = icon {
            p.image(ir, 9.0, icon, rect(0.0, 0.0, 1.0, 1.0), Color::WHITE);
        }
        let x = ir.max.x + 14.0;
        let top = ir.center().y - (name.size.y + sub.size.y + 1.0) * 0.5;
        p.text(vec2(x, top), &name, pal.text);
        p.text(vec2(x, top + name.size.y + 1.0), &sub, pal.secondary);
    });
    (body, footer)
}

/// Page title.
pub fn title(ui: &mut Ui, text: &str, dark: bool) {
    ui.styled_text(text, TextStyle::new(20.0).weight(Weight::Semibold), palette(dark).text);
}

/// Body text that wraps at the width of the page.
pub fn para(ui: &mut Ui, text: &str, dark: bool) {
    let w = ui.available_width();
    ui.styled_text(text, TextStyle::new(14.0).wrap(w), palette(dark).secondary);
}

/// Small secondary text, shortened in the middle to fit on one line.
pub fn note(ui: &mut Ui, text: &str, dark: bool) {
    let w = ui.available_width();
    let s = middle_ellipsize(ui.ctx, text, 12.5, w);
    ui.styled_text(&s, TextStyle::new(12.5), palette(dark).secondary);
}

fn middle_ellipsize(ctx: &mut Context, text: &str, size: f32, max_w: f32) -> String {
    if ctx.measure(text, size, Weight::Regular).x <= max_w {
        return text.to_string();
    }
    let chars: Vec<char> = text.chars().collect();
    let cut = |keep: usize| -> String {
        let head = keep / 2;
        let tail = keep - head;
        chars[..head].iter().collect::<String>() + "…" + &chars[chars.len() - tail..].iter().collect::<String>()
    };
    let (mut lo, mut hi) = (0usize, chars.len());
    while lo < hi {
        let mid = (lo + hi).div_ceil(2);
        if ctx.measure(&cut(mid), size, Weight::Regular).x <= max_w { lo = mid } else { hi = mid - 1 }
    }
    cut(lo)
}

/// Buttons at the right end of the footer, in the order given. With
/// `primary`, the last one is the main action and Enter presses it; Escape
/// presses the first one when there are two. Returns the clicked index.
pub fn buttons(ctx: &mut Context, footer: Rect, labels: &[&str], primary: bool, enabled: bool, dark: bool) -> Option<usize> {
    use rust_glass::input::Key;
    let mut clicked = None;
    let widths: Vec<f32> =
        labels.iter().map(|l| (ctx.measure(l, 13.5, Weight::Semibold).x + 32.0).max(104.0)).collect();
    let gap = 8.0;
    let total: f32 = widths.iter().sum::<f32>() + gap * (labels.len().saturating_sub(1)) as f32;
    let h = 32.0;
    let mut x = footer.max.x - PAD - total;
    let y = footer.center().y - h * 0.5;
    region(ctx, "footer", footer, |ui| {
        ui.add_enabled(enabled, |ui| {
            for (i, (label, w)) in labels.iter().zip(&widths).enumerate() {
                let r = Rect::from_min_size(vec2(x, y), vec2(*w, h));
                let main = primary && i + 1 == labels.len();
                ui.in_rect(("btn", i), r, |ui| {
                    if super::widgets::button(ui, label, *w, main, dark).clicked() {
                        clicked = Some(i);
                    }
                });
                x += w + gap;
            }
        });
    });
    if enabled && clicked.is_none() {
        if primary && ctx.input.take_key(Key::Enter) {
            clicked = Some(labels.len() - 1);
        } else if labels.len() > 1 && ctx.input.take_key(Key::Escape) {
            clicked = Some(0);
        }
    }
    clicked
}
