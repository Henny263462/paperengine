//! Dialogs: add URL, add shader, confirmations.

use rust_glass::prelude::*;

use crate::state::{Modal, State};

pub fn show(ctx: &mut Context, s: &mut State) {
    let Some(mut m) = s.modal.take() else { return };
    let mut open = s.modal_open;
    let mut done = false;
    let mut cancel = false;
    match &mut m {
        Modal::Url { url, title } => {
            modal(ctx, Id::new("url-modal"), &mut open, 440.0, |ui| {
                ui.subheading("Webseite als Wallpaper");
                ui.secondary("Die Seite läuft in einer abgeschotteten WebView.");
                ui.space(4.0);
                let w = ui.available_width();
                ui.add(TextEdit::new(url).hint("https://…").icon(Icon::Link).width(w));
                ui.add(TextEdit::new(title).hint("Name (optional)").width(w));
                ui.space(4.0);
                buttons(ui, "Hinzufügen", !url.trim().is_empty(), &mut done, &mut cancel);
            });
            if done {
                let t = if title.trim().is_empty() { url.trim().to_string() } else { title.trim().to_string() };
                s.jobs.import_url(url.trim().to_string(), t);
            }
        }
        Modal::Shader { title, code, lang } => {
            modal(ctx, Id::new("shader-modal"), &mut open, 620.0, |ui| {
                ui.subheading("Shader-Wallpaper");
                ui.secondary("WGSL mit fs_main oder Shadertoy-GLSL mit mainImage. Der Code wird vor dem Start geprüft.");
                ui.space(4.0);
                let w = ui.available_width();
                ui.horizontal(|ui| {
                    ui.add(TextEdit::new(title).hint("Name").width(w - 250.0));
                    ui.add(Segmented::new(lang, &["WGSL", "Shadertoy GLSL"]).width(240.0));
                });
                let hint = if *lang == 0 { "@fragment fn fs_main(@builtin(position) p: vec4<f32>) -> @location(0) vec4<f32> { … }" } else { "void mainImage(out vec4 fragColor, in vec2 fragCoord) { … }" };
                ui.add(TextEdit::new(code).hint(hint).rows(14).width(w));
                buttons(ui, "Erstellen", !code.trim().is_empty(), &mut done, &mut cancel);
            });
            if done {
                let t = if title.trim().is_empty() { "Eigener Shader".to_string() } else { title.trim().to_string() };
                s.jobs.import_shader(t, code.clone(), *lang == 1);
            }
        }
        Modal::Delete { id, title } => {
            let msg = format!("„{title}“ wird von der Festplatte entfernt.");
            if alert(ctx, Id::new("delete-alert"), &mut open, "Wallpaper löschen?", &msg, &["Abbrechen", "Löschen"]) == Some(1) {
                let id = id.clone();
                s.delete(&id);
            }
        }
        Modal::Allow { id, title } => {
            let msg = format!("„{title}“ hat verdächtige Stellen. Erlaube es nur, wenn du der Quelle vertraust.");
            if alert(ctx, Id::new("allow-alert"), &mut open, "Trotzdem erlauben?", &msg, &["Abbrechen", "Erlauben"]) == Some(1) {
                s.config.wallpaper_settings.entry(id.clone()).or_default().allow_suspicious = true;
                s.changed();
            }
        }
    }
    if done || cancel {
        open = false;
    }
    s.modal_open = open;
    // Kept after closing so the dialog can animate out; the next one replaces it.
    if s.modal.is_none() {
        s.modal = Some(m);
    }
}

fn buttons(ui: &mut Ui, ok: &str, enabled: bool, done: &mut bool, cancel: &mut bool) {
    let w = ui.available_width();
    let bw = (w - 10.0) / 2.0;
    ui.horizontal(|ui| {
        if ui.add(Button::new("Abbrechen").width(bw)).clicked() {
            *cancel = true;
        }
        if ui.add_enabled(enabled, |ui| ui.add(Button::new(ok).prominent().width(bw))).clicked() {
            *done = true;
        }
    });
}
