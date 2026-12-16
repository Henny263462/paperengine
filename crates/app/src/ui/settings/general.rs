//! Appearance, playback and sound.

use paperengine_core::config::{FitMode, Theme};
use rust_glass::prelude::*;

use crate::state::State;
use crate::ui::{kit, rows};

const THEMES: [Theme; 4] = [Theme::GlassDark, Theme::GlassLight, Theme::MatteBlack, Theme::MatteWhite];
const ACCENTS: [[u8; 3]; 8] = [
    [10, 132, 255],
    [94, 92, 230],
    [191, 90, 242],
    [255, 55, 95],
    [255, 149, 0],
    [255, 204, 0],
    [52, 199, 89],
    [48, 176, 199],
];

pub fn appearance(ui: &mut Ui, s: &mut State) {
    rows::heading(ui, "Oberfläche");
    rows::group(ui, |ui| {
        let mut i = THEMES.iter().position(|t| *t == s.config.theme).unwrap_or(0);
        const LABELS: [&str; 4] = ["Glas dunkel", "Glas hell", "Matt schwarz", "Matt weiß"];
        let sw = kit::seg_width(ui.ctx, &LABELS);
        rows::setting(ui, "Stil", "Glas zeigt den Desktop durchscheinend, Matt ist ruhig und deckend.", |ui| {
            if ui.add(Segmented::new(&mut i, &LABELS).width(sw)).changed() {
                s.config.theme = THEMES[i];
            }
        });
        rows::setting(ui, "Akzentfarbe", "Für Auswahl, Schalter und wichtige Knöpfe.", |ui| {
            ui.spacing = 8.0;
            for a in ACCENTS {
                let r = ui.allocate_response(vec2(22.0, 22.0), Sense::Click);
                let c = kit::accent(a);
                let sel = s.config.accent == a;
                let hov = ui.ctx.animate_bool(r.id.with("h"), r.hovered, Tuning::SNAP);
                let tc = ui.surface.text_color();
                let mut p = ui.painter();
                p.fill(r.rect.shrink(1.0 - hov), 6.0, c);
                if sel {
                    p.stroke(r.rect.expand(3.0), 8.0, 1.5, tc.alpha(0.85));
                }
                if r.clicked() {
                    s.config.accent = a;
                }
            }
        });
    });
}

pub fn playback(ui: &mut Ui, s: &mut State) {
    rows::heading(ui, "Automatisch pausieren");
    rows::group(ui, |ui| {
        let perf = &mut s.config.performance;
        rows::setting(ui, "Bei Vollbild-Apps und Spielen", "Spart Leistung, solange ein Programm den Monitor ganz bedeckt.", |ui| {
            ui.add(Toggle::new(&mut perf.pause_on_fullscreen));
        });
        rows::setting(ui, "Bei maximierten Fenstern", "Pausiert auch, wenn ein normales Fenster den Monitor füllt.", |ui| {
            ui.add(Toggle::new(&mut perf.pause_on_maximized));
        });
        rows::setting(ui, "Im Akkubetrieb", "Hält Wallpaper an, sobald der Laptop nicht am Strom hängt.", |ui| {
            ui.add(Toggle::new(&mut perf.pause_on_battery));
        });
    });
    rows::heading(ui, "Darstellung");
    rows::group(ui, |ui| {
        let perf = &mut s.config.performance;
        let mut fps = perf.fps_limit as f32;
        rows::setting(ui, "Bildrate", "Obergrenze für animierte Wallpaper.", |ui| {
            ui.styled_text(&format!("{fps:.0} FPS"), TextStyle::new(12.5), ui.surface.secondary_color());
            if ui.add(Slider::new(&mut fps, 10.0..=240.0).step(5.0).width(200.0)).changed() {
                perf.fps_limit = fps.round() as u32;
            }
        });
        let labels: Vec<&str> = FitMode::ALL.iter().map(|f| f.label()).collect();
        let mut i = FitMode::ALL.iter().position(|f| *f == s.config.default_fit).unwrap_or(0);
        rows::setting(ui, "Bildanpassung", "Wie Bilder und Videos den Monitor füllen, wenn nichts anderes eingestellt ist.", |ui| {
            if ComboBox::new(&mut i, &labels).width(180.0).show(ui) {
                s.config.default_fit = FitMode::ALL[i];
            }
        });
    });
}

pub fn sound(ui: &mut Ui, s: &mut State) {
    rows::heading(ui, "Ausgabe");
    rows::group(ui, |ui| {
        let perf = &mut s.config.performance;
        rows::setting(ui, "Stumm", "Schaltet den Ton aller Wallpaper ab.", |ui| {
            ui.add(Toggle::new(&mut perf.mute));
        });
        let mut v = perf.volume as f32;
        rows::setting(ui, "Lautstärke", "Gilt für Videos und Web-Wallpaper ohne eigene Einstellung.", |ui| {
            ui.styled_text(&format!("{v:.0} %"), TextStyle::new(12.5), ui.surface.secondary_color());
            if ui.add(Slider::new(&mut v, 0.0..=100.0).step(1.0).width(200.0)).changed() {
                perf.volume = v.round() as u32;
            }
        });
    });
    rows::heading(ui, "Audio-Analyse");
    rows::group(ui, |ui| {
        let perf = &mut s.config.performance;
        rows::setting(
            ui,
            "Audio-reaktive Wallpaper",
            "Wallpaper bekommen das Spektrum der Systemwiedergabe. Es wird nichts aufgenommen oder gespeichert.",
            |ui| {
                ui.add(Toggle::new(&mut perf.audio_reactive));
            },
        );
    });
}
