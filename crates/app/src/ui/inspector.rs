//! The inspector: preview, apply, per-wallpaper look, properties, security.

use paperengine_core::config::{DisplayMode, FitMode};
use paperengine_core::model::PropertyKind;
use paperengine_core::{Wallpaper, WallpaperKind, steam, util};
use rust_glass::prelude::*;

use super::kit;
use super::inspector_extra::{properties, security, strip_tags};
use crate::state::{Modal, Page, State};

const FITS: [FitMode; 4] = [FitMode::Fill, FitMode::Fit, FitMode::Stretch, FitMode::Center];

pub fn inspector(ctx: &mut Context, s: &mut State, rect: Rect, k: f32) {
    let Some(w) = s.selected.clone().and_then(|id| s.wallpaper(&id).cloned()) else { return };
    let _ = k;
    Panel::new("inspector", rect).corner(super::SHEET_R).padding(16.0).show(ctx, |ui| {
        let width = ui.available_width();
        // Top row: label and close button.
        let top = ui.allocate(vec2(width, 30.0));
        let l = ui.layout_text("Details", &TextStyle::new(13.0).weight(Weight::Semibold));
        let sc = ui.surface.secondary_color();
        ui.painter().text(vec2(top.min.x + 2.0, top.center().y - l.size.y * 0.5), &l, sc);
        ui.in_rect("close", Rect::from_min_size(vec2(top.max.x - 30.0, top.min.y), Vec2::splat(30.0)), |ui| {
            if ui.add(Button::icon_only(Icon::Close).small()).clicked() {
                s.selected = None;
            }
        });
        ui.space(4.0);
        ScrollArea::new().id("inspector").fade(10.0, 16.0).insets(2.0, 10.0).show(ui, |ui| inspector_body(ui, s, &w));
    });
}

fn inspector_body(ui: &mut Ui, s: &mut State, w: &Wallpaper) {
    let width = ui.available_width();
    let pic = ui.allocate(vec2(width, (width * 9.0 / 16.0).round()));
    ui.painter().shadow(pic.translate(vec2(0.0, 5.0)), super::library::PIC_R, 14.0, Color::black(0.3));
    kit::picture(ui, s, &w.id, pic, super::library::PIC_R);
    ui.painter().stroke(pic, super::library::PIC_R, 1.0, Color::white(0.12));
    ui.space(4.0);
    let tc = ui.surface.text_color();
    ui.styled_text(&w.title, TextStyle::new(20.0).weight(Weight::Bold).wrap(width), tc);
    let mut meta = vec![w.kind.label().to_string(), w.source.label().to_string()];
    if w.size_bytes > 0 {
        meta.push(util::human_size(w.size_bytes));
    }
    if !w.author.is_empty() {
        meta.push(format!("von {}", w.author));
    }
    let sc = ui.surface.secondary_color();
    ui.styled_text(&meta.join(" · "), TextStyle::new(12.5).wrap(width), sc);
    let desc = strip_tags(&w.description);
    if !desc.is_empty() {
        let short: String = desc.chars().take(320).collect();
        let short = if desc.chars().count() > 320 { format!("{short} …") } else { short };
        ui.styled_text(&short, TextStyle::new(13.0).wrap(width), sc);
    }
    ui.space(6.0);

    // Apply.
    let blocked = s.block_reason(w);
    if s.config.display_mode == DisplayMode::PerMonitor && s.monitors.len() > 1 {
        let labels: Vec<String> = std::iter::once("Alle".to_string())
            .chain(s.monitors.iter().enumerate().map(|(i, _)| format!("Monitor {}", i + 1)))
            .collect();
        let refs: Vec<&str> = labels.iter().map(String::as_str).collect();
        if s.target > s.monitors.len() {
            s.target = 0;
        }
        ui.add(Segmented::new(&mut s.target, &refs).width(width));
    }
    let apply = ui.add_enabled(blocked.is_none(), |ui| ui.add(Button::new("Anwenden").icon(Icon::Check).prominent().large().width(width)));
    if apply.clicked() {
        s.apply(&w.id);
    }
    if let Some(why) = &blocked {
        ui.styled_text(why, TextStyle::new(12.5).wrap(width), Color::ORANGE);
    }
    ui.horizontal(|ui| {
        let fav = s.is_favorite(&w.id);
        if ui.add(Button::icon_only(Icon::Heart).selected(fav)).on_hover_text(ui, "Favorit").clicked() {
            s.toggle_favorite(&w.id);
        }
        if !w.root.as_os_str().is_empty() && ui.add(Button::icon_only(Icon::Folder)).on_hover_text(ui, "Im Explorer zeigen").clicked() {
            util::reveal(&w.root);
        }
        if let Some(wid) = w.workshop_id() {
            if ui.add(Button::icon_only(Icon::Link)).on_hover_text(ui, "Im Steam Workshop öffnen").clicked() {
                steam::open_item(wid);
            }
        }
        if w.is_scannable() && ui.add(Button::icon_only(Icon::Search)).on_hover_text(ui, "Erneut prüfen").clicked() {
            s.scan(&w.id, true);
        }
        if s.page() == Page::Library && w.is_deletable() && ui.add(Button::icon_only(Icon::Trash)).on_hover_text(ui, "Löschen").clicked() {
            s.open_modal(Modal::Delete { id: w.id.clone(), title: w.title.clone() });
        }
    });

    appearance(ui, s, w);
    if w.properties.iter().any(|p| !matches!(p.kind, PropertyKind::Label)) {
        properties(ui, s, w);
    }
    security(ui, s, w);
}

fn appearance(ui: &mut Ui, s: &mut State, w: &Wallpaper) {
    let mut st = s.config.settings_for(&w.id);
    let before = st.clone();
    let has_fit = matches!(w.kind, WallpaperKind::Image | WallpaperKind::Gif | WallpaperKind::Video);
    let has_speed = matches!(w.kind, WallpaperKind::Video | WallpaperKind::Gif | WallpaperKind::Shader);
    let has_volume = matches!(w.kind, WallpaperKind::Video | WallpaperKind::Web | WallpaperKind::Url);
    if !(has_fit || has_speed || has_volume) {
        return;
    }
    kit::group_title(ui, "Darstellung");
    kit::group(ui, |ui| {
        if has_fit {
            let default = s.config.default_fit;
            let first = format!("Standard ({})", default.label());
            let labels: Vec<String> = std::iter::once(first).chain(FITS.iter().map(|f| f.label().to_string())).collect();
            let refs: Vec<&str> = labels.iter().map(String::as_str).collect();
            let mut i = st.fit.and_then(|f| FITS.iter().position(|x| *x == f)).map_or(0, |i| i + 1);
            SettingsRow::new("Anpassung").show(ui, |ui| {
                if ComboBox::new(&mut i, &refs).width(170.0).show(ui) {
                    st.fit = if i == 0 { None } else { Some(FITS[i - 1]) };
                }
            });
        }
        if has_speed {
            let mut v = st.speed.unwrap_or(1.0);
            SettingsRow::new("Tempo").show(ui, |ui| {
                ui.styled_text(&format!("{v:.2}×"), TextStyle::new(12.5), ui.surface.secondary_color());
                if ui.add(Slider::new(&mut v, 0.25..=3.0).step(0.05).width(130.0)).changed() {
                    st.speed = if (v - 1.0).abs() < 0.001 { None } else { Some(v) };
                }
            });
        }
        if has_volume {
            let global = s.config.performance.volume;
            let mut v = st.volume.unwrap_or(global) as f32;
            SettingsRow::new("Lautstärke").show(ui, |ui| {
                ui.styled_text(&format!("{v:.0} %"), TextStyle::new(12.5), ui.surface.secondary_color());
                if ui.add(Slider::new(&mut v, 0.0..=100.0).step(1.0).width(130.0)).changed() {
                    st.volume = Some(v.round() as u32);
                }
            });
        }
    });
    if st != before {
        s.config.wallpaper_settings.insert(w.id.clone(), st);
        s.changed();
    }
}
