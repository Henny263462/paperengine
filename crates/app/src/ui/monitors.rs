//! Monitors page: the desktop layout with what runs where, display mode and
//! per-monitor assignment.

use paperengine_core::config::DisplayMode;
use paperengine_core::monitors;
use rust_glass::prelude::*;

use super::{kit, rows};
use crate::state::{Page, State};

const MODES: [DisplayMode; 3] = [DisplayMode::PerMonitor, DisplayMode::Clone, DisplayMode::Span];

pub fn page(ui: &mut Ui, s: &mut State) {
    let n = s.monitors.len();
    let sub = format!("{n} {} · {}", if n == 1 { "Monitor" } else { "Monitore" }, s.config.display_mode.label());
    const LABELS: [&str; 3] = ["Pro Monitor", "Klonen", "Spannen"];
    let sw = kit::seg_width(ui.ctx, &LABELS);
    kit::header(ui, "Monitore", &sub, sw, |ui| {
        let mut i = MODES.iter().position(|m| *m == s.config.display_mode).unwrap_or(0);
        if ui.add(Segmented::new(&mut i, &LABELS).width(sw)).changed() {
            s.config.display_mode = MODES[i];
            s.changed();
        }
    });
    ui.space(8.0);
    if s.sel_monitor >= n {
        s.sel_monitor = 0;
    }
    layout(ui, s);
    ui.space(6.0);
    ScrollArea::new().id("monitor-details").fade(12.0, 18.0).show(ui, |ui| details(ui, s));
}

fn layout(ui: &mut Ui, s: &mut State) {
    let w = ui.available_width();
    let canvas = ui.allocate(vec2(w, 290.0));
    let (fill, edge) = (super::rows::card_fill(ui), super::rows::card_edge(ui));
    let mut p = ui.painter();
    p.fill(canvas, super::rows::CARD_R, fill);
    p.stroke(canvas, super::rows::CARD_R, 1.0, edge);
    let (vx, vy, vw, vh) = monitors::virtual_bounds(&s.monitors);
    let inner = canvas.shrink(34.0);
    let scale = (inner.width() / vw as f32).min(inner.height() / vh as f32);
    let size = vec2(vw as f32 * scale, vh as f32 * scale);
    let origin = inner.center() - size * 0.5;
    let rect_of = |m: &monitors::MonitorInfo| {
        let gap = 5.0;
        Rect::from_min_size(
            origin + vec2((m.x - vx) as f32 * scale, (m.y - vy) as f32 * scale),
            vec2(m.width as f32 * scale, m.height as f32 * scale),
        )
        .shrink(gap)
    };
    let span = s.config.display_mode == DisplayMode::Span;
    let union = Rect::from_min_size(origin, size);
    let span_thumb = if span { s.config.shared.wallpaper.clone().and_then(|id| kit::thumb(s, &id)) } else { None };
    let accent = ui.ctx.theme.accent;
    for (i, m) in s.monitors.clone().iter().enumerate() {
        let r = rect_of(m);
        let id = Id::new(("monitor", &m.id));
        let resp = ui.interact(id, r, Sense::Click);
        if resp.clicked() {
            s.sel_monitor = i;
        }
        let hov = ui.ctx.animate_bool(id.with("h"), resp.hovered, Tuning::SNAP);
        let sel = ui.ctx.animate_bool(id.with("s"), s.sel_monitor == i, Tuning::SNAP);
        ui.painter().shadow(r.translate(vec2(0.0, 6.0)), 8.0, 18.0, Color::black(0.35));
        let shown = s.shown_on(&m.id);
        match (&span_thumb, shown) {
            (Some((img, isz)), _) => {
                let uv = kit::cover_uv(*isz, union.size());
                let fx = (r.min.x - union.min.x) / union.width();
                let fy = (r.min.y - union.min.y) / union.height();
                let sub = rect(
                    uv.min.x + uv.width() * fx,
                    uv.min.y + uv.height() * fy,
                    uv.width() * r.width() / union.width(),
                    uv.height() * r.height() / union.height(),
                );
                ui.painter().image(r, 8.0, *img, sub, Color::WHITE);
            }
            (None, Some(wid)) => kit::picture(ui, s, &wid, r, 8.0),
            (None, None) => {
                let mut p = ui.painter();
                p.fill(r, 8.0, Color::gray(0.16));
                p.icon(r.center(), 30.0, Icon::Window, Color::white(0.35));
            }
        }
        let mut p = ui.painter();
        p.stroke(r, 8.0, 1.0, Color::white(0.16 + 0.15 * hov));
        if sel > 0.01 {
            p.stroke(r.expand(4.0), 11.0, 2.0, accent.alpha(sel));
        }
        let label = format!("{}  {} × {}", i + 1, m.width, m.height);
        kit::badge(ui, vec2(r.min.x + 10.0, r.max.y - 32.0), &label, m.primary.then_some(accent));
    }
}

fn details(ui: &mut Ui, s: &mut State) {
    let Some(m) = s.monitors.get(s.sel_monitor).cloned() else {
        ui.secondary("Keine Monitore gefunden.");
        return;
    };
    let shared = s.config.display_mode != DisplayMode::PerMonitor;
    let title = if shared {
        format!("Alle Monitore ({})", s.config.display_mode.label())
    } else {
        format!("Monitor {}{}", s.sel_monitor + 1, if m.primary { " · Hauptmonitor" } else { "" })
    };
    rows::heading(ui, &title);
    rows::group(ui, |ui| {
        let res = format!("{} × {} · {}", m.width, m.height, m.id.trim_start_matches(r"\\.\"));
        rows::info(ui, "Auflösung", &res);
        let key = if s.config.display_mode == DisplayMode::Span { "span".to_string() } else { m.id.clone() };
        let st = s.status.as_ref().filter(|x| x.is_alive()).and_then(|x| x.monitors.iter().find(|ms| ms.monitor_id == key).cloned());
        let (txt, color) = match &st {
            None if !s.engine_alive() => ("Engine aus".to_string(), Color::gray(0.55)),
            None => ("Nichts zugewiesen".to_string(), Color::gray(0.55)),
            Some(ms) if ms.error.is_some() => (format!("Fehler: {}", ms.error.clone().unwrap_or_default()), Color::RED),
            Some(ms) if ms.paused => (format!("Pausiert{}", ms.pause_reason.as_ref().map(|r| format!(": {r}")).unwrap_or_default()), Color::ORANGE),
            Some(ms) => (format!("Läuft · {:.0} FPS", ms.fps), Color::GREEN),
        };
        let txt = kit::ellipsize(ui.ctx, &txt, 13.0, Weight::Regular, 320.0);
        rows::setting(ui, "Status", "", |ui| rows::status(ui, color, &txt));
        let shown = s.shown_on(&m.id);
        let title = shown.as_ref().and_then(|id| s.wallpaper(id)).map(|w| w.title.clone()).unwrap_or_else(|| "Keins".into());
        let w = ui.available_width();
        let title = kit::ellipsize(ui.ctx, &title, 12.5, Weight::Regular, w - 200.0);
        rows::setting(ui, "Wallpaper", &title, |ui| {
            if ui.add(Button::new("Ändern").small()).clicked() {
                s.target = if shared { 0 } else { s.sel_monitor + 1 };
                s.selected = shown.clone();
                s.go(Page::Library);
            }
        });
    });
    ui.space(4.0);
    ui.horizontal(|ui| {
        if ui.add(Button::new("Zuweisung entfernen").icon(Icon::Close)).clicked() {
            let a = s.assignment_mut(&m.id);
            a.wallpaper = None;
            s.changed();
        }
        if ui.add(Button::new("Monitore neu erkennen").icon(Icon::Search)).clicked() {
            s.monitors = monitors::enumerate();
        }
    });
}
