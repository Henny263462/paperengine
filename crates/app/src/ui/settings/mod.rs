//! Settings: tabs on the left, the open tab's rows on the right.

mod general;
mod security;
mod system;

use rust_glass::prelude::*;

use crate::state::State;

const TABS: [(Icon, &str); 7] = [
    (Icon::Palette, "Darstellung"),
    (Icon::Play, "Wiedergabe"),
    (Icon::Volume, "Ton"),
    (Icon::Eye, "Sicherheit"),
    (Icon::Folder, "Quellen"),
    (Icon::Sliders, "System"),
    (Icon::Info, "Über"),
];

const TABS_W: f32 = 196.0;
/// One scroll position per tab.
const SCROLL_IDS: [&str; 7] = ["set-0", "set-1", "set-2", "set-3", "set-4", "set-5", "set-6"];

pub fn page(ui: &mut Ui, s: &mut State) {
    let area = ui.available();
    let tabs = Rect { min: area.min + vec2(0.0, 4.0), max: vec2(area.min.x + TABS_W, area.max.y) };
    let body = Rect { min: vec2(tabs.max.x + 28.0, area.min.y), max: area.max };
    ui.in_rect("settings-tabs", tabs, |ui| {
        let sc = ui.surface.secondary_color();
        ui.styled_text("Einstellungen", TextStyle::new(12.0).weight(Weight::Semibold), sc);
        ui.space(4.0);
        nav_list(ui, &mut s.settings_tab, &TABS);
    });
    // A hairline between tabs and content.
    let sep = ui.surface.separator_color();
    ui.painter().fill(
        Rect { min: vec2(tabs.max.x + 13.5, area.min.y), max: vec2(tabs.max.x + 14.5, area.max.y) },
        0.0,
        sep,
    );
    let before = s.config.clone();
    let tab = s.settings_tab.min(TABS.len() - 1);
    ui.in_rect(("settings-body", tab), body, |ui| {
        let tc = ui.surface.text_color();
        ui.styled_text(TABS[tab].1, TextStyle::new(24.0).weight(Weight::Bold), tc);
        ui.space(2.0);
        ScrollArea::new().id(SCROLL_IDS[tab]).fade(12.0, 18.0).insets(0.0, 16.0).show(ui, |ui| match tab {
            0 => general::appearance(ui, s),
            1 => general::playback(ui, s),
            2 => general::sound(ui, s),
            3 => security::tab(ui, s),
            4 => system::sources(ui, s),
            5 => system::system(ui, s),
            _ => system::about(ui, s),
        });
    });
    if s.config != before {
        s.changed();
    }
}
