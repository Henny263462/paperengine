//! Title bar drawn by the app: icon and name on the left, window buttons in
//! the top right corner. The rest of the strip drags the window.

use rust_glass::prelude::*;

use super::TOP;
use crate::window;

const BTN: Vec2 = Vec2 { x: 46.0, y: 34.0 };

pub fn show(ctx: &mut Context, icon: Option<ImageId>, dark: bool) {
    let screen = ctx.screen;
    let strip = Rect::from_min_size(screen.min, vec2(screen.width(), TOP));
    let maximized = window::is_maximized();
    let fg = if dark { Color::WHITE } else { Color::black(0.86) };
    let buttons: Vec<Rect> = (0..3)
        .map(|i| Rect::from_min_size(vec2(screen.max.x - BTN.x * (3 - i) as f32, screen.min.y), BTN))
        .collect();
    window::set_regions(vec![strip], buttons.clone());

    region(ctx, "titlebar", strip, |ui| {
        let name = ui.layout_text("PaperEngine", &TextStyle::new(13.0).weight(Weight::Semibold));
        let mut p = ui.painter();
        let ir = Rect::from_min_size(vec2(strip.min.x + 20.0, strip.min.y + (TOP - 20.0) * 0.5), Vec2::splat(20.0));
        if let Some(icon) = icon {
            p.shadow(ir.translate(vec2(0.0, 1.5)), 6.0, 6.0, Color::black(0.22));
            p.image(ir, 0.0, icon, rect(0.0, 0.0, 1.0, 1.0), Color::WHITE);
        }
        p.text(vec2(ir.max.x + 9.0, ir.center().y - name.size.y * 0.5), &name, fg);

        for (i, r) in buttons.iter().enumerate() {
            let resp = ui.interact(Id::new(("winbtn", i)), *r, Sense::Click);
            let hover = ui.ctx.animate_bool(Id::new(("winbtn-h", i)), resp.hovered, Tuning::SNAP);
            let close = i == 2;
            let mut p = ui.painter();
            if hover > 0.0 {
                let bg = if close {
                    Color::hex(0xE81123).alpha(hover)
                } else if dark {
                    Color::white(0.10 * hover)
                } else {
                    Color::black(0.07 * hover)
                };
                p.fill(*r, 0.0, bg);
            }
            let c = if close && hover > 0.5 { Color::WHITE } else { fg };
            let m = r.center();
            match i {
                0 => p.fill(Rect::from_center_size(m, vec2(10.0, 1.0)), 0.0, c),
                1 if maximized => {
                    p.stroke(Rect::from_center_size(m + vec2(-1.0, 1.0), vec2(8.0, 8.0)), 1.5, 1.0, c);
                    p.stroke(Rect::from_min_size(m + vec2(-2.0, -5.0), vec2(7.0, 7.0)), 1.5, 1.0, c.alpha(0.8));
                }
                1 => p.stroke(Rect::from_center_size(m, vec2(10.0, 10.0)), 2.0, 1.0, c),
                _ => p.icon(m, 13.0, Icon::Close, c),
            }
            if resp.clicked {
                match i {
                    0 => window::minimize(),
                    1 => window::toggle_maximize(),
                    _ => window::close(),
                }
            }
        }
    });
}
