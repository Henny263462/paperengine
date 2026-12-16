//! Floating sidebar: pages on top, settings and a one-line engine status at
//! the bottom.

use rust_glass::prelude::*;

use crate::state::{Page, State};

const NAV: [(Icon, &str); 3] = [(Icon::Grid, "Bibliothek"), (Icon::Window, "Monitore"), (Icon::Download, "Externe Stores")];
const BOTTOM: [(Icon, &str); 1] = [(Icon::Gear, "Einstellungen")];

pub fn show(ctx: &mut Context, s: &mut State, area: Rect) {
    // Drawn on the same frosted surface as the page (see `background`).
    region(ctx, "sidebar", area.shrink(12.0), |ui| {
        ui.space(2.0);
        let mut top = if s.nav < NAV.len() { s.nav } else { usize::MAX };
        if nav_list(ui, &mut top, &NAV) {
            s.nav = top;
        }

        let bottom = Rect { min: vec2(ui.max_rect.min.x, ui.max_rect.max.y - 88.0), max: ui.max_rect.max };
        ui.in_rect("bottom", bottom, |ui| {
            let sep = ui.surface.separator_color();
            let w = ui.available_width();
            let line = ui.allocate(vec2(w, 1.0));
            ui.painter().fill(Rect { min: vec2(line.min.x + 4.0, line.min.y), max: vec2(line.max.x - 4.0, line.min.y + 1.0) }, 0.0, sep);
            ui.space(4.0);
            let settings = Page::Settings as usize;
            let mut sel = if s.nav == settings { 0 } else { usize::MAX };
            if nav_list(ui, &mut sel, &BOTTOM) {
                s.nav = settings;
            }
            engine_line(ui, s);
        });
    });
}

/// Dot, state in a few words, and one action.
fn engine_line(ui: &mut Ui, s: &mut State) {
    let alive = s.engine_alive();
    let reason = s
        .status
        .as_ref()
        .filter(|_| alive)
        .and_then(|st| st.monitors.iter().find_map(|m| m.pause_reason.clone()));
    let fps = s.status.as_ref().filter(|_| alive).map(|st| st.monitors.iter().map(|m| m.fps).fold(0.0f32, f32::max));
    let (dot, text) = if s.engine_starting() {
        (Color::BLUE, "Startet …".to_string())
    } else if !alive {
        (Color::gray(0.5), "Engine aus".to_string())
    } else if s.config.paused {
        (Color::ORANGE, "Pausiert".to_string())
    } else if let Some(r) = reason {
        (Color::ORANGE, r)
    } else {
        (Color::GREEN, format!("Läuft · {:.0} FPS", fps.unwrap_or(0.0)))
    };
    let w = ui.available_width();
    let row = ui.allocate(vec2(w, 32.0));
    let action_w = if alive { 28.0 } else { super::kit::button_width(ui.ctx, "Starten", false) * 0.85 };
    let text = super::kit::ellipsize(ui.ctx, &text, 12.5, Weight::Medium, w - action_w - 36.0);
    let l = ui.layout_text(&text, &TextStyle::new(12.5).weight(Weight::Medium));
    let sc = ui.surface.secondary_color();
    let mut p = ui.painter();
    let c = vec2(row.min.x + 17.0, row.center().y);
    p.fill(Rect::from_center_size(c, Vec2::splat(7.0)), Corner::Capsule, dot);
    p.text(vec2(row.min.x + 32.0, c.y - l.size.y * 0.5), &l, sc);
    let ar = Rect { min: vec2(row.max.x - action_w, row.min.y + 2.0), max: vec2(row.max.x, row.max.y - 2.0) };
    ui.row_in_rect("engine-action", ar, |ui| {
        if !alive {
            if ui.add(Button::new("Starten").small().width(action_w)).clicked() {
                s.start_engine();
            }
            return;
        }
        let (icon, tip) = if s.config.paused { (Icon::Play, "Fortsetzen") } else { (Icon::Pause, "Pausieren") };
        if ui.add(Button::icon_only(icon).small().plain()).on_hover_text(ui, tip).clicked() {
            s.toggle_pause();
        }
    });
}
