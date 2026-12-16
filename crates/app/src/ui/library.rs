//! Library page: search, filters and the wallpaper grid.

use std::collections::HashSet;

use paperengine_core::model::Source;
use paperengine_core::scanner::Verdict;
use paperengine_core::{Wallpaper, WallpaperKind, util};
use rust_glass::prelude::*;

use super::kit;
use crate::state::{Modal, State};

/// Corner radius of wallpaper pictures.
pub const PIC_R: f32 = 10.0;

pub const KIND_FILTERS: [&str; 6] = ["Alle", "Favoriten", "Bilder", "Videos", "Web", "Shader"];
pub const SOURCE_FILTERS: [&str; 6] = ["Alle Quellen", "Integriert", "Eigene", "Steam Workshop", "Lively", "Ordner"];

fn matches(s: &State, w: &Wallpaper) -> bool {
    if s.config.security.hide_mature && w.content_rating.eq_ignore_ascii_case("mature") {
        return false;
    }
    let kind_ok = match s.kind_filter {
        1 => s.is_favorite(&w.id),
        2 => matches!(w.kind, WallpaperKind::Image | WallpaperKind::Gif),
        3 => w.kind == WallpaperKind::Video,
        4 => matches!(w.kind, WallpaperKind::Web | WallpaperKind::Url | WallpaperKind::Scene),
        5 => w.kind == WallpaperKind::Shader,
        _ => true,
    };
    let source_ok = match s.source_filter {
        1 => matches!(w.source, Source::Builtin),
        2 => matches!(w.source, Source::Local),
        3 => matches!(w.source, Source::SteamWorkshop { .. }),
        4 => matches!(w.source, Source::Lively),
        5 => matches!(w.source, Source::Folder),
        _ => true,
    };
    let q = s.search.trim().to_lowercase();
    let search_ok = q.is_empty()
        || w.title.to_lowercase().contains(&q)
        || w.author.to_lowercase().contains(&q)
        || w.tags.iter().any(|t| t.to_lowercase().contains(&q));
    kind_ok && source_ok && search_ok
}

pub fn add_menu(ui: &mut Ui, s: &mut State) {
    let mut action = None;
    let r = MenuButton::new("Hinzufügen").icon(Icon::Plus).menu_width(250.0).show(ui, |ui| {
        if ui.add(MenuItem::new("Dateien …").icon(Icon::Photo)).clicked() {
            action = Some(0);
        }
        if ui.add(MenuItem::new("Ordner …").icon(Icon::Folder)).clicked() {
            action = Some(1);
        }
        ui.separator();
        if ui.add(MenuItem::new("Webseite (URL) …").icon(Icon::Link)).clicked() {
            action = Some(2);
        }
        if ui.add(MenuItem::new("Shader-Code …").icon(Icon::Sliders)).clicked() {
            action = Some(3);
        }
    });
    let Some(a) = action else { return };
    ui.ctx.set_popup(r.id, false);
    match a {
        0 => {
            let files = rfd::FileDialog::new()
                .set_title("Wallpaper importieren")
                .add_filter(
                    "Wallpaper",
                    &["png", "jpg", "jpeg", "webp", "bmp", "gif", "mp4", "webm", "mkv", "mov", "html", "htm", "wgsl", "glsl", "frag", "zip"],
                )
                .add_filter("Alle Dateien", &["*"])
                .pick_files();
            for f in files.unwrap_or_default() {
                s.import(f);
            }
        }
        1 => {
            if let Some(d) = rfd::FileDialog::new().set_title("Wallpaper-Ordner importieren").pick_folder() {
                s.import(d);
            }
        }
        2 => s.open_modal(Modal::Url { url: String::new(), title: String::new() }),
        _ => s.open_modal(Modal::Shader { title: String::new(), code: String::new(), lang: 0 }),
    }
}

pub fn page(ui: &mut Ui, s: &mut State) {
    let visible: Vec<usize> = (0..s.library.len()).filter(|&i| matches(s, &s.library[i])).collect();
    let sub = if s.jobs.library_loading && s.library.is_empty() {
        "Wird geladen …".to_string()
    } else if visible.len() == s.library.len() {
        format!("{} Wallpaper", s.library.len())
    } else {
        format!("{} von {} Wallpapern", visible.len(), s.library.len())
    };
    let tools_w = 230.0 + 10.0 + kit::button_width(ui.ctx, "Hinzufügen", true);
    kit::header(ui, "Bibliothek", &sub, tools_w, |ui| {
        ui.add(TextEdit::new(&mut s.search).search().hint("Suchen").width(230.0));
        add_menu(ui, s);
    });
    ui.space(6.0);
    let w = ui.available_width();
    let row = Rect::from_min_size(ui.next_pos(), vec2(w, 36.0));
    ui.allocate(vec2(w, 36.0));
    ui.row_in_rect("filters", row, |ui| {
        ui.add(Segmented::new(&mut s.kind_filter, &KIND_FILTERS).fit());
    });
    ui.in_rect("source", Rect { min: vec2(row.max.x - 190.0, row.min.y), max: row.max }, |ui| {
        ComboBox::new(&mut s.source_filter, &SOURCE_FILTERS).width(190.0).show(ui);
    });
    ui.space(10.0);

    if visible.is_empty() {
        let r = ui.allocate(vec2(w, 220.0));
        ui.in_rect("empty", r.shrink(30.0), |ui| {
            ui.align = Align::Center;
            if s.jobs.library_loading {
                ui.add(Spinner::new().size(28.0));
                ui.secondary("Bibliothek wird geladen …");
            } else {
                let c = ui.surface.secondary_color();
                let mut p = ui.painter();
                p.icon(vec2(r.center().x, r.min.y + 70.0), 40.0, Icon::Photo, c);
                ui.space(70.0);
                ui.subheading("Keine Wallpaper gefunden");
                ui.secondary("Ziehe Bilder, Videos, HTML-Seiten oder ZIP-Archive in das Fenster.");
            }
        });
        return;
    }

    let gap = 18.0;
    let cols = ((w + gap) / (232.0 + gap)).floor().max(1.0) as usize;
    let tw = (w - gap * (cols as f32 - 1.0)) / cols as f32;
    let ih = (tw * 9.0 / 16.0).round();
    let th = ih + 50.0;
    let rows = visible.len().div_ceil(cols);
    let active = s.active_ids();
    ui.spacing = gap;
    ScrollArea::new().id("grid").fade(14.0, 22.0).insets(4.0, 18.0).show_rows(ui, th, rows, |ui, range| {
        for r in range {
            let rr = ui.allocate(vec2(w, th));
            for c in 0..cols {
                let Some(&i) = visible.get(r * cols + c) else { break };
                let tile = Rect::from_min_size(vec2(rr.min.x + c as f32 * (tw + gap), rr.min.y), vec2(tw, th));
                let w = s.library[i].clone();
                tile_ui(ui, s, &w, tile, ih, &active);
            }
        }
    });
}

fn tile_ui(ui: &mut Ui, s: &mut State, w: &Wallpaper, r: Rect, ih: f32, active: &HashSet<String>) {
    let id = Id::new(("tile", &w.id));
    let resp = ui.interact(id, r, Sense::Click);
    if resp.hovered {
        ui.ctx.cursor = rust_glass::context::Cursor::Pointer;
    }
    let hov = ui.ctx.animate_bool(id.with("h"), resp.hovered, Tuning::SNAP);
    let sel = s.selected.as_deref() == Some(w.id.as_str());
    let seln = ui.ctx.animate_bool(id.with("s"), sel, Tuning::SNAP);
    let img = Rect::from_min_size(r.min, vec2(r.width(), ih)).translate(vec2(0.0, -2.0 * hov));
    let accent = ui.ctx.theme.accent;
    {
        let mut p = ui.painter();
        p.shadow(img.translate(vec2(0.0, 6.0 + 2.0 * hov)), PIC_R, 16.0 + 6.0 * hov, Color::black(0.28 + 0.12 * hov));
        if seln > 0.01 {
            p.stroke(img.expand(4.0), PIC_R + 4.0, 2.0, accent.alpha(seln));
        }
    }
    kit::picture(ui, s, &w.id, img, PIC_R);
    ui.painter().stroke(img, PIC_R, 1.0, Color::white(0.10 + 0.10 * hov));
    let is_active = active.contains(&w.id);
    {
        let mut p = ui.painter();
        let scanning = s.scanning.contains(&w.id);
        let v = s.verdict(&w.id);
        let app = w.kind == WallpaperKind::Application;
        if scanning || app || matches!(v, Some(Verdict::Suspicious | Verdict::Malicious | Verdict::Error)) {
            let (icon, color, _) = kit::verdict_style(v, scanning);
            let (icon, color) = if app { (Icon::Warning, Color::RED) } else { (icon, color) };
            let c = vec2(img.max.x - 19.0, img.min.y + 19.0);
            p.fill(Rect::from_center_size(c, Vec2::splat(24.0)), 6.0, Color::black(0.55));
            p.icon(c, 14.0, icon, color);
        }
        if s.is_favorite(&w.id) {
            let c = vec2(img.max.x - 19.0, img.max.y - 19.0);
            p.fill(Rect::from_center_size(c, Vec2::splat(24.0)), 6.0, Color::black(0.45));
            p.icon(c, 13.0, Icon::Heart, Color::PINK);
        }
    }
    let title = kit::ellipsize(ui.ctx, &w.title, 14.0, Weight::Semibold, r.width() - 6.0);
    // In use: said in the meta line, in green, instead of a badge on the picture.
    let lead = if is_active { "Aktiv" } else { "" };
    let lead_w = if is_active { ui.ctx.measure("Aktiv · ", 12.0, Weight::Semibold).x } else { 0.0 };
    let meta = format!("{} · {}", w.kind.label(), w.source.label());
    let meta = kit::ellipsize(ui.ctx, &meta, 12.0, Weight::Regular, r.width() - 6.0 - lead_w);
    let tl = ui.layout_text(&title, &TextStyle::new(14.0).weight(Weight::Semibold));
    let ll = ui.layout_text(&format!("{lead} · "), &TextStyle::new(12.0).weight(Weight::Semibold));
    let ml = ui.layout_text(&meta, &TextStyle::new(12.0));
    let (tc, sc) = (ui.surface.text_color(), ui.surface.secondary_color());
    let green = if ui.surface.darkness() > 0.5 { Color::hex(0x4CD964) } else { Color::hex(0x1E8E3E) };
    let mut p = ui.painter();
    p.text(vec2(r.min.x + 3.0, img.max.y + 10.0 + 2.0 * hov), &tl, if sel { accent.lerp(tc, 0.25) } else { tc });
    let my = img.max.y + 12.0 + tl.size.y + 2.0 * hov;
    if is_active {
        p.text(vec2(r.min.x + 3.0, my), &ll, green);
    }
    p.text(vec2(r.min.x + 3.0 + lead_w, my), &ml, sc);

    if resp.clicked() {
        s.selected = Some(w.id.clone());
    }
    if resp.double_clicked {
        s.selected = Some(w.id.clone());
        s.apply(&w.id);
    }
    let menu_id = resp.id.with("ctx");
    let mut close = false;
    context_menu(ui.ctx, &resp, 230.0, |ui| {
        if ui.add(MenuItem::new("Anwenden").icon(Icon::Check)).clicked() {
            s.selected = Some(w.id.clone());
            s.apply(&w.id);
            close = true;
        }
        let fav = s.is_favorite(&w.id);
        if ui.add(MenuItem::new(if fav { "Aus Favoriten entfernen" } else { "Zu Favoriten" }).icon(Icon::Heart)).clicked() {
            s.toggle_favorite(&w.id);
            close = true;
        }
        if w.is_scannable() && ui.add(MenuItem::new("Erneut prüfen").icon(Icon::Search)).clicked() {
            s.scan(&w.id, true);
            close = true;
        }
        if !w.root.as_os_str().is_empty() && ui.add(MenuItem::new("Im Explorer zeigen").icon(Icon::Folder)).clicked() {
            util::reveal(&w.root);
            close = true;
        }
        if w.is_deletable() {
            ui.separator();
            if ui.add(MenuItem::new("Löschen …").icon(Icon::Trash).destructive()).clicked() {
                s.open_modal(Modal::Delete { id: w.id.clone(), title: w.title.clone() });
                close = true;
            }
        }
    });
    if close {
        ui.ctx.set_popup(menu_id, false);
    }
}
