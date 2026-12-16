//! The pages: Willkommen, progress, Fertig, for installing and removing.

use std::sync::atomic::Ordering;

use rust_glass::context::HostCommand;
use rust_glass::prelude::*;

use super::kit::{self, buttons, note, para, title};
use super::widgets;
use super::{Mode, Page, SetupApp};
use crate::{EXIT, VERSION};

pub fn show(app: &mut SetupApp, ctx: &mut Context) {
    let subtitle = match (&app.mode, &app.target.existing) {
        (Mode::Install, Some(e)) if !e.version.is_empty() && e.version != VERSION => {
            format!("Version {} → {VERSION}", e.version)
        }
        (Mode::Install, _) => format!("Version {VERSION}"),
        (Mode::Uninstall, Some(e)) if !e.version.is_empty() => format!("Version {}", e.version),
        (Mode::Uninstall, _) => "Deinstallation".to_string(),
    };
    let (body, footer) = kit::frame(ctx, app.dark, app.icon, &subtitle);
    match (app.mode, app.page) {
        (Mode::Install, Page::Welcome) => install_welcome(app, ctx, body, footer),
        (Mode::Uninstall, Page::Welcome) => uninstall_welcome(app, ctx, body, footer),
        (_, Page::Working) => working(app, ctx, body, footer),
        (Mode::Install, Page::Done) => install_done(app, ctx, body, footer),
        (Mode::Uninstall, Page::Done) => uninstall_done(app, ctx, body, footer),
    }
}

fn close(ctx: &mut Context) {
    ctx.host_commands.push(HostCommand::Close);
}

fn install_welcome(app: &mut SetupApp, ctx: &mut Context, body: Rect, footer: Rect) {
    let dark = app.dark;
    let upgrade = app.target.existing.is_some();
    region(ctx, "page", body, |ui| {
        ui.spacing = 8.0;
        if upgrade {
            title(ui, "Aktualisieren", dark);
            para(ui, "PaperEngine ist bereits installiert und wird aktualisiert. Deine Hintergründe und Einstellungen bleiben erhalten.", dark);
        } else {
            title(ui, "Willkommen", dark);
            para(ui, "PaperEngine wird für dein Benutzerkonto installiert. Administratorrechte sind dafür nicht nötig.", dark);
        }
        ui.space(10.0);
        ui.spacing = 4.0;
        widgets::checkbox(ui, &mut app.choices.desktop, "Desktop-Verknüpfung erstellen", dark);
        widgets::checkbox(ui, &mut app.choices.autostart, "Mit Windows starten", dark);
        ui.space(12.0);
        note(ui, &format!("Zielordner: {}", app.target.dir.display()), dark);
    });
    let primary = if upgrade { "Aktualisieren" } else { "Installieren" };
    match buttons(ctx, footer, &["Abbrechen", primary], true, true, dark) {
        Some(0) => {
            EXIT.store(2, Ordering::SeqCst);
            close(ctx);
        }
        Some(_) => app.start(ctx),
        None => {}
    }
}

fn uninstall_welcome(app: &mut SetupApp, ctx: &mut Context, body: Rect, footer: Rect) {
    let dark = app.dark;
    region(ctx, "page", body, |ui| {
        ui.spacing = 8.0;
        title(ui, "PaperEngine entfernen", dark);
        para(ui, "Programmdateien, Verknüpfungen und der Autostart-Eintrag werden entfernt.", dark);
        ui.space(10.0);
        ui.spacing = 4.0;
        widgets::checkbox(ui, &mut app.keep_data, "Eigene Daten behalten", dark);
        ui.space(4.0);
        ui.spacing = 2.0;
        let what = if app.keep_data { "bleiben erhalten" } else { "werden gelöscht" };
        note(ui, &format!("Bibliothek, Playlists und Einstellungen {what}:"), dark);
        note(ui, &app.target.data_dir.display().to_string(), dark);
    });
    match buttons(ctx, footer, &["Abbrechen", "Entfernen"], true, true, dark) {
        Some(0) => {
            EXIT.store(2, Ordering::SeqCst);
            close(ctx);
        }
        Some(_) => app.start(ctx),
        None => {}
    }
}

fn working(app: &mut SetupApp, ctx: &mut Context, body: Rect, footer: Rect) {
    let dark = app.dark;
    let status = app.job.as_ref().map(|j| j.snapshot()).unwrap_or_default();
    let heading = match app.mode {
        Mode::Install if app.target.existing.is_some() => "PaperEngine wird aktualisiert",
        Mode::Install => "PaperEngine wird installiert",
        Mode::Uninstall => "PaperEngine wird entfernt",
    };
    region(ctx, "page", body, |ui| {
        ui.spacing = 8.0;
        title(ui, heading, dark);
        para(ui, "Das dauert nur einen Moment.", dark);
        ui.space(18.0);
        widgets::progress(ui, status.fraction, dark);
        ui.space(2.0);
        let pct = format!("{:.0} %", status.fraction * 100.0);
        let pal = kit::palette(dark);
        let w = ui.available_width();
        let r = ui.allocate(vec2(w, 18.0));
        let left = ui.layout_text(&status.text, &TextStyle::new(12.5));
        let right = ui.layout_text(&pct, &TextStyle::new(12.5));
        let mut p = ui.painter();
        p.text(r.min, &left, pal.secondary);
        p.text(vec2(r.max.x - right.size.x, r.min.y), &right, pal.secondary);
    });
    buttons(ctx, footer, &["Abbrechen"], false, false, dark);
}

fn failure(app: &SetupApp) -> Option<String> {
    app.job.as_ref().and_then(|j| j.snapshot().done).and_then(Result::err)
}

fn show_failure(ui: &mut Ui, heading: &str, err: &str, dark: bool) {
    title(ui, heading, dark);
    para(ui, err, dark);
    ui.space(6.0);
    note(ui, &format!("Protokoll: {}", crate::log::path().display()), dark);
}

fn install_done(app: &mut SetupApp, ctx: &mut Context, body: Rect, footer: Rect) {
    let dark = app.dark;
    let err = failure(app);
    region(ctx, "page", body, |ui| {
        ui.spacing = 8.0;
        match &err {
            Some(e) => show_failure(ui, "Installation fehlgeschlagen", e, dark),
            None => {
                title(ui, "Fertig", dark);
                para(ui, "PaperEngine ist installiert. Du findest es jederzeit im Startmenü.", dark);
                ui.space(10.0);
                widgets::checkbox(ui, &mut app.launch, "PaperEngine starten", dark);
            }
        }
    });
    let label = if err.is_some() { "Schließen" } else { "Fertig" };
    if buttons(ctx, footer, &[label], true, true, dark).is_some() {
        if err.is_none() && app.launch {
            crate::install::launch(&app.target);
        }
        close(ctx);
    }
}

fn uninstall_done(app: &mut SetupApp, ctx: &mut Context, body: Rect, footer: Rect) {
    let dark = app.dark;
    let err = failure(app);
    let keep = app.keep_data;
    let data = app.target.data_dir.display().to_string();
    region(ctx, "page", body, |ui| {
        ui.spacing = 8.0;
        match &err {
            Some(e) => show_failure(ui, "Nicht alles wurde entfernt", e, dark),
            None => {
                title(ui, "PaperEngine wurde entfernt", dark);
                if keep {
                    para(ui, "Deine Bibliothek und Einstellungen sind noch da und werden bei einer neuen Installation wieder verwendet.", dark);
                    ui.space(6.0);
                    note(ui, &data, dark);
                } else {
                    para(ui, "Alle Programmdateien und deine eigenen Daten wurden gelöscht.", dark);
                }
            }
        }
    });
    if buttons(ctx, footer, &["Schließen"], true, true, dark).is_some() {
        close(ctx);
    }
}
