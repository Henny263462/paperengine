//! Security: scan state, protection settings, flagged wallpapers.

use paperengine_core::{paths, scanner::Verdict, util};
use rust_glass::prelude::*;

use crate::state::{Page, State};
use crate::ui::{kit, rows};

pub fn tab(ui: &mut Ui, s: &mut State) {
    let scannable: Vec<String> = s.library.iter().filter(|w| w.is_scannable()).map(|w| w.id.clone()).collect();
    let mut counts = [0usize; 4];
    for id in &scannable {
        match s.verdict(id) {
            Some(Verdict::Clean) => counts[0] += 1,
            Some(Verdict::Suspicious) => counts[1] += 1,
            Some(Verdict::Malicious) => counts[2] += 1,
            _ => counts[3] += 1,
        }
    }
    let progress = s.jobs.scan_progress();
    rows::heading(ui, "Prüfung");
    rows::group(ui, |ui| {
        let summary = format!(
            "{} sauber · {} verdächtig · {} gefährlich · {} ungeprüft",
            counts[0], counts[1], counts[2], counts[3]
        );
        rows::setting(ui, "Wallpaper in der Bibliothek", &summary, |ui| {
            let busy = progress.is_some();
            if ui.add_enabled(!busy, |ui| ui.add(Button::new("Alles prüfen").small())).clicked() {
                s.scan_all(true);
            }
        });
        if let Some((done, total)) = progress {
            rows::setting(ui, &format!("Prüfe {done} von {total} …"), "", |ui| {
                ui.add(Spinner::new().size(16.0));
            });
        }
        rows::setting(ui, "Quarantäne", "Gefährliche Importe landen hier statt in der Bibliothek.", |ui| {
            if ui.add(Button::new("Öffnen").small()).clicked() {
                let _ = std::fs::create_dir_all(paths::quarantine_dir());
                util::reveal(&paths::quarantine_dir());
            }
        });
    });

    rows::heading(ui, "Schutz");
    let defender = s.defender_available;
    rows::group(ui, |ui| {
        let sec = &mut s.config.security;
        rows::setting(ui, "Automatisch prüfen", "Neue und geänderte Wallpaper werden vor der ersten Anzeige geprüft.", |ui| {
            ui.add(Toggle::new(&mut sec.auto_scan));
        });
        let desc = if defender {
            "Zusätzlich zur eigenen Prüfung scannt der Windows-Virenschutz jede Datei."
        } else {
            "Microsoft Defender wurde auf diesem PC nicht gefunden."
        };
        rows::setting(ui, "Microsoft Defender verwenden", desc, |ui| {
            ui.add_enabled(defender, |ui| ui.add(Toggle::new(&mut sec.use_defender)));
        });
        rows::setting(ui, "Verdächtige Wallpaper sperren", "Gefährliche bleiben immer gesperrt. Einzelne lassen sich in den Details freigeben.", |ui| {
            ui.add(Toggle::new(&mut sec.block_suspicious));
        });
        rows::setting(ui, "Web-Wallpaper ohne Internet", "HTML-Wallpaper dürfen nur ihre eigenen Dateien laden.", |ui| {
            ui.add(Toggle::new(&mut sec.web_network_sandbox));
        });
        rows::setting(ui, "Inhalte ab 18 ausblenden", "Gilt für die Bibliothek und die externen Stores.", |ui| {
            ui.add(Toggle::new(&mut sec.hide_mature));
        });
    });

    let flagged: Vec<(String, String, Verdict, String)> = s
        .library
        .iter()
        .filter_map(|w| {
            let r = s.report(&w.id)?;
            (r.verdict != Verdict::Clean).then(|| {
                let first = r.findings.first().map(|f| f.message.clone()).unwrap_or_else(|| r.defender.label());
                (w.id.clone(), w.title.clone(), r.verdict, first)
            })
        })
        .collect();
    rows::heading(ui, &format!("Auffällig ({})", flagged.len()));
    rows::group(ui, |ui| {
        if flagged.is_empty() {
            rows::info(ui, "Keine Funde", "Alle geprüften Wallpaper sind unauffällig.");
            return;
        }
        let w = ui.available_width();
        for (id, title, v, why) in flagged {
            let (_, color, label) = kit::verdict_style(Some(v), false);
            let t = kit::ellipsize(ui.ctx, &title, 14.0, Weight::Medium, w - 220.0);
            let why = kit::ellipsize(ui.ctx, &why, 12.5, Weight::Regular, w - 160.0);
            rows::setting(ui, &t, &why, |ui| {
                rows::status(ui, color, label);
                if ui.add(Button::new("Details").small()).clicked() {
                    s.selected = Some(id.clone());
                    s.go(Page::Library);
                }
            });
        }
    });
}
