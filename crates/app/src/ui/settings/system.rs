//! Library sources, system integration and the about tab.

use paperengine_core::{config, paths, util};
use rust_glass::prelude::*;

use crate::state::State;
use crate::ui::{kit, rows};

pub fn sources(ui: &mut Ui, s: &mut State) {
    let mut changed = false;
    rows::heading(ui, "Andere Programme");
    rows::group(ui, |ui| {
        let steam = match &s.steam {
            None => "Steam wird gesucht …".to_string(),
            Some(i) if i.steam_root.is_none() => "Steam ist nicht installiert. Downloads über SteamCMD landen trotzdem hier.".into(),
            Some(i) => format!("{} Workshop-Ordner gefunden.", i.workshop_dirs.len()),
        };
        rows::setting(ui, "Wallpaper-Engine-Workshop", &steam, |ui| {
            changed |= ui.add(Toggle::new(&mut s.config.include_workshop)).changed();
        });
        rows::setting(ui, "Lively-Bibliothek", "Wallpaper, die in Lively Wallpaper installiert sind.", |ui| {
            changed |= ui.add(Toggle::new(&mut s.config.include_lively)).changed();
        });
    });

    rows::heading(ui, "Eigene Ordner");
    rows::group(ui, |ui| {
        let mut remove = None;
        let w = ui.available_width();
        for (i, f) in s.config.extra_folders.iter().enumerate() {
            let name = f.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            let full = kit::ellipsize(ui.ctx, &f.display().to_string(), 12.5, Weight::Regular, w - 180.0);
            rows::setting(ui, &name, &full, |ui| {
                if ui.add(Button::new("Entfernen").small()).clicked() {
                    remove = Some(i);
                }
            });
        }
        if let Some(i) = remove {
            s.config.extra_folders.remove(i);
            changed = true;
        }
        let desc = if s.config.extra_folders.is_empty() {
            "Ordner mit Bildern, Videos oder Wallpaper-Projekten. Sie bleiben, wo sie sind."
        } else {
            "Weitere Ordner werden genauso gelesen und geprüft."
        };
        rows::setting(ui, "Ordner hinzufügen", desc, |ui| {
            if ui.add(Button::new("Auswählen …").small()).clicked() {
                if let Some(d) = rfd::FileDialog::new().set_title("Wallpaper-Ordner hinzufügen").pick_folder() {
                    if !s.config.extra_folders.contains(&d) {
                        s.config.extra_folders.push(d);
                        changed = true;
                    }
                }
            }
        });
    });
    if changed {
        s.changed();
        s.reload_library();
    }
}

pub fn system(ui: &mut Ui, s: &mut State) {
    rows::heading(ui, "Start");
    rows::group(ui, |ui| {
        let mut auto = s.config.autostart;
        rows::setting(ui, "Mit Windows starten", "Startet die Engine nach der Anmeldung, ohne Fenster.", |ui| {
            if ui.add(Toggle::new(&mut auto)).changed() {
                match config::set_autostart(auto) {
                    Ok(()) => s.config.autostart = auto,
                    Err(e) => s.toast(Icon::Warning, format!("Autostart nicht gesetzt: {e:#}")),
                }
            }
        });
    });

    rows::heading(ui, "Engine");
    rows::group(ui, |ui| {
        let alive = s.engine_alive();
        let desc = match s.status.as_ref().filter(|_| alive) {
            Some(st) => format!("{} · {}", st.gpu, st.desktop_mode),
            None => "Ohne Engine werden keine Wallpaper angezeigt.".into(),
        };
        let w = ui.available_width();
        let desc = kit::ellipsize(ui.ctx, &desc, 12.5, Weight::Regular, w - 260.0);
        rows::setting(ui, if alive { "Läuft" } else { "Gestoppt" }, &desc, |ui| {
            if alive {
                if ui.add(Button::new("Neu starten").small()).clicked() {
                    s.restart_engine();
                }
                if ui.add(Button::new("Beenden").small()).clicked() {
                    s.stop_engine();
                }
            } else if ui.add(Button::new("Starten").small()).clicked() {
                s.start_engine();
            }
        });
        rows::setting(ui, "Daten und Protokolle", "Einstellungen, Bibliothek und Logs liegen in %APPDATA%\\PaperEngine.", |ui| {
            if ui.add(Button::new("Ordner").small()).clicked() {
                util::reveal(&paths::data_dir());
            }
            if ui.add(Button::new("Engine-Log").small()).clicked() {
                let _ = open::that(paths::log_path("engine"));
            }
        });
    });
}

pub fn about(ui: &mut Ui, _s: &mut State) {
    rows::heading(ui, "PaperEngine");
    rows::group(ui, |ui| {
        rows::info(ui, &format!("Version {}", env!("CARGO_PKG_VERSION")), "Live-Wallpaper für Windows, komplett in Rust. Open Source unter der MIT-Lizenz.");
        rows::info(
            ui,
            "Formate",
            "Bilder, GIFs, Videos, Webseiten, HTML- und Shader-Wallpaper. Liest Wallpaper-Engine- (Web, Video) und Lively-Inhalte.",
        );
        rows::info(ui, "Oberfläche", "rust-glass, gezeichnet mit wgpu über DirectX 12.");
    });
}
