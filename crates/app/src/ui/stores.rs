//! External stores: search the Steam Workshop and Wallhaven, take items over.

use std::time::{Duration, Instant};

use rust_glass::prelude::*;

use super::{kit, rows};
use crate::state::State;
use crate::stores::{Get, Item, SORTS, Store};

pub fn page(ui: &mut Ui, s: &mut State) {
    let sw = kit::seg_width(ui.ctx, &Store::LABELS);
    kit::header(ui, "Externe Stores", "Wallpaper suchen und übernehmen. Alles wird vor der Nutzung geprüft.", 0.0, |_| {});
    ui.space(4.0);
    let w = ui.available_width();
    let bar = Rect::from_min_size(ui.next_pos(), vec2(w, 36.0));
    ui.allocate(vec2(w, 36.0));
    let mut search_now = false;
    ui.row_in_rect("store-bar", bar, |ui| {
        let before = s.stores.store;
        ui.add(Segmented::new(&mut s.stores.store, &Store::LABELS).width(sw));
        if s.stores.store != before {
            s.stores.items.clear();
        }
    });
    let right = Rect { min: vec2(bar.max.x - 240.0 - 10.0 - 160.0, bar.min.y), max: bar.max };
    ui.row_in_rect("store-search", right, |ui| {
        let r = ui.add(TextEdit::new(&mut s.stores.text).search().hint("Suchen").width(240.0));
        if r.changed {
            s.stores.typed_at = Some(Instant::now());
        }
        let shown_text = s.stores.shown.as_ref().map(|q| q.1.clone()).unwrap_or_default();
        if !r.focused && s.stores.typed_at.is_some() && s.stores.text.trim() != shown_text {
            search_now = true;
        }
        ComboBox::new(&mut s.stores.sort, &SORTS).width(160.0).show(ui);
    });
    if let Some(t) = s.stores.typed_at {
        if t.elapsed() >= Duration::from_millis(600) {
            search_now = true;
        } else {
            ui.ctx.request_repaint_after(Duration::from_millis(650) - t.elapsed());
        }
    }
    if search_now {
        s.stores.typed_at = None;
        s.store_search(false);
    } else {
        s.store_refresh();
    }
    ui.space(10.0);
    note(ui, s);
    ui.space(8.0);
    results(ui, s);
}

/// One quiet line about how items arrive, plus the Steam name if needed.
fn note(ui: &mut Ui, s: &mut State) {
    let w = ui.available_width();
    let row = Rect::from_min_size(ui.next_pos(), vec2(w, 34.0));
    ui.allocate(vec2(w, 34.0));
    let installed = s.steam.as_ref().is_some_and(|i| i.wallpaper_engine_installed);
    let (color, text) = match s.stores.store() {
        Store::Workshop if installed => (Color::GREEN, "Wallpaper Engine ist installiert. Abos lädt Steam, PaperEngine übernimmt sie von selbst."),
        Store::Workshop => (
            Color::ORANGE,
            "Ohne Steam-Client lädt SteamCMD mit deinem Konto. Steam liefert nur, wenn Wallpaper Engine im Konto ist.",
        ),
        Store::Wallhaven => (Color::BLUE, "Freie Bilder ohne Konto. Bei aktivem Jugendschutz nur jugendfreie Inhalte."),
    };
    let field = s.stores.store() == Store::Workshop && !installed;
    let text_w = if field { w - 230.0 } else { w };
    let text = kit::ellipsize(ui.ctx, text, 13.0, Weight::Regular, text_w - 20.0);
    ui.row_in_rect("store-note", Rect { min: row.min, max: vec2(row.min.x + text_w, row.max.y) }, |ui| {
        rows::status(ui, color, &text);
    });
    if field {
        let fr = Rect { min: vec2(row.max.x - 210.0, row.min.y), max: row.max };
        ui.row_in_rect("steam-user", fr, |ui| {
            if ui.add(TextEdit::new(&mut s.config.steam_user).hint("Steam-Benutzername").icon(Icon::User).width(210.0)).changed {
                s.changed();
            }
        });
    }
}

fn results(ui: &mut Ui, s: &mut State) {
    let w = ui.available_width();
    if s.stores.items.is_empty() {
        let r = ui.allocate(vec2(w, 200.0));
        ui.in_rect("store-empty", r.shrink(30.0), |ui| {
            ui.align = Align::Center;
            if s.stores.loading {
                ui.add(Spinner::new().size(26.0));
                ui.secondary("Wird geladen …");
            } else if let Some(e) = s.stores.error.clone() {
                ui.subheading("Keine Verbindung");
                let e = kit::ellipsize(ui.ctx, &e, 13.0, Weight::Regular, r.width() - 80.0);
                ui.secondary(&e);
                if ui.add(Button::new("Erneut versuchen").small()).clicked() {
                    s.store_search(false);
                }
            } else {
                ui.subheading("Nichts gefunden");
                ui.secondary("Versuch einen anderen Suchbegriff.");
            }
        });
        return;
    }
    let gap = 18.0;
    let cols = ((w + gap) / (232.0 + gap)).floor().max(1.0) as usize;
    let tw = (w - gap * (cols as f32 - 1.0)) / cols as f32;
    let ih = (tw * 9.0 / 16.0).round();
    let th = ih + 50.0;
    let items = s.stores.items.clone();
    ui.spacing = gap;
    ScrollArea::new().id(if s.stores.store == 0 { "store-grid-0" } else { "store-grid-1" }).fade(14.0, 22.0).insets(4.0, 18.0).show(ui, |ui| {
        for chunk in items.chunks(cols) {
            let rr = ui.allocate(vec2(w, th));
            for (c, item) in chunk.iter().enumerate() {
                let r = Rect::from_min_size(vec2(rr.min.x + c as f32 * (tw + gap), rr.min.y), vec2(tw, th));
                tile(ui, s, item, r, ih);
            }
        }
        footer(ui, s, w);
    });
}

fn footer(ui: &mut Ui, s: &mut State, w: f32) {
    let r = ui.allocate(vec2(w, 40.0));
    let bw = kit::button_width(ui.ctx, "Mehr laden", false);
    let br = Rect::from_center_size(r.center(), vec2(bw, 34.0));
    ui.row_in_rect("store-more", br, |ui| {
        if s.stores.loading {
            ui.add(Spinner::new().size(18.0));
        } else if s.stores.more && ui.add(Button::new("Mehr laden").small().width(bw)).clicked() {
            s.store_search(true);
        }
    });
}

fn tile(ui: &mut Ui, s: &mut State, item: &Item, r: Rect, ih: f32) {
    let id = Id::new(("store-tile", &item.key));
    let resp = ui.interact(id, r, Sense::Click);
    let hov = ui.ctx.animate_bool(id.with("h"), resp.hovered, Tuning::SNAP);
    let img = Rect::from_min_size(r.min, vec2(r.width(), ih));
    let thumb = s.images.remote(&item.key, &item.thumb);
    {
        let mut p = ui.painter();
        p.shadow(img.translate(vec2(0.0, 5.0)), 10.0, 14.0, Color::black(0.24 + 0.1 * hov));
        match thumb {
            Some((tex, size)) => p.image(img, 10.0, tex, kit::cover_uv(size, img.size()), Color::WHITE),
            None => p.fill(img, 10.0, Color::gray(0.18)),
        }
        p.stroke(img, 10.0, 1.0, Color::white(0.08 + 0.10 * hov));
    }
    let busy = s.stores.busy.contains(&item.key);
    let label = action_label(s, item);
    if busy || hov > 0.01 {
        let bw = kit::button_width(ui.ctx, label, true) * 0.86;
        let br = Rect::from_min_size(vec2(img.max.x - bw - 10.0, img.max.y - 40.0), vec2(bw, 30.0));
        ui.row_in_rect(("get", &item.key), br, |ui| {
            if busy {
                ui.add(Spinner::new().size(18.0));
            } else if ui.add(Button::new(label).icon(Icon::Download).small().clear().width(bw)).clicked() {
                s.store_get(item);
            }
        });
    }
    let title = kit::ellipsize(ui.ctx, &item.title, 14.0, Weight::Semibold, r.width() - 6.0);
    let meta = [item.author.as_str(), item.meta.as_str()].iter().filter(|t| !t.is_empty()).copied().collect::<Vec<_>>().join(" · ");
    let meta = kit::ellipsize(ui.ctx, &meta, 12.0, Weight::Regular, r.width() - 6.0);
    let tl = ui.layout_text(&title, &TextStyle::new(14.0).weight(Weight::Semibold));
    let ml = ui.layout_text(&meta, &TextStyle::new(12.0));
    let (tc, sc) = (ui.surface.text_color(), ui.surface.secondary_color());
    let mut p = ui.painter();
    p.text(vec2(r.min.x + 2.0, img.max.y + 10.0), &tl, tc);
    p.text(vec2(r.min.x + 2.0, img.max.y + 12.0 + tl.size.y), &ml, sc);
    if resp.double_clicked {
        s.store_get(item);
    }
    let menu_id = resp.id.with("ctx");
    let mut close = false;
    context_menu(ui.ctx, &resp, 220.0, |ui| {
        if ui.add(MenuItem::new(label).icon(Icon::Download)).clicked() {
            s.store_get(item);
            close = true;
        }
        if ui.add(MenuItem::new("Im Browser öffnen").icon(Icon::Link)).clicked() {
            let _ = open::that_detached(&item.page_url);
            close = true;
        }
    });
    if close {
        ui.ctx.set_popup(menu_id, false);
    }
}

fn action_label(s: &State, item: &Item) -> &'static str {
    match item.get {
        Get::Workshop(_) if s.steam.as_ref().is_some_and(|i| i.wallpaper_engine_installed) => "Abonnieren",
        _ => "Laden",
    }
}
