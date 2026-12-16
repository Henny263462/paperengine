//! Inspector sections: wallpaper properties and the security report.

use paperengine_core::Wallpaper;
use paperengine_core::model::{PropertyKind, UserProperty};
use paperengine_core::scanner::{EngineResult, Severity, Verdict};
use paperengine_core::util;
use rust_glass::prelude::*;

use super::kit;
use crate::state::{Modal, State};

pub fn strip_tags(s: &str) -> String {
    let mut out = String::new();
    let mut in_tag = false;
    for c in s.chars() {
        match c {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => out.push(c),
            _ => {}
        }
    }
    out.replace("&nbsp;", " ").trim().to_string()
}

fn parse_color(v: &serde_json::Value) -> Color {
    let s = v.as_str().unwrap_or("1 1 1");
    let p: Vec<f32> = s.split_whitespace().filter_map(|x| x.parse().ok()).collect();
    if p.len() >= 3 {
        let k = if p.iter().any(|&x| x > 1.0) { 255.0 } else { 1.0 };
        Color::rgb(p[0] / k, p[1] / k, p[2] / k)
    } else {
        Color::WHITE
    }
}

fn value_f32(v: &serde_json::Value) -> f32 {
    v.as_f64().or_else(|| v.as_str().and_then(|s| s.parse().ok())).unwrap_or(0.0) as f32
}

fn value_bool(v: &serde_json::Value) -> bool {
    v.as_bool().unwrap_or_else(|| v.as_i64() == Some(1) || v.as_str() == Some("true"))
}

pub fn properties(ui: &mut Ui, s: &mut State, w: &Wallpaper) {
    let mut st = s.config.settings_for(&w.id);
    let mut changed = false;
    let mut props: Vec<&UserProperty> = w.properties.iter().collect();
    props.sort_by_key(|p| p.order);
    kit::group_title(ui, "Eigenschaften");
    kit::group(ui, |ui| {
        for p in props {
            let label = strip_tags(&p.label);
            let label = if label.is_empty() { p.key.clone() } else { label };
            let label = kit::ellipsize(ui.ctx, &label, 14.0, Weight::Regular, 150.0);
            let cur = st.properties.get(&p.key).cloned().unwrap_or_else(|| p.value.clone());
            match &p.kind {
                PropertyKind::Label => {
                    ui.caption(&label);
                }
                PropertyKind::Bool => {
                    let mut b = value_bool(&cur);
                    SettingsRow::new(&label).show(ui, |ui| {
                        if ui.add(Toggle::new(&mut b)).changed() {
                            st.properties.insert(p.key.clone(), serde_json::Value::Bool(b));
                            changed = true;
                        }
                    });
                }
                PropertyKind::Slider { min, max, step } => {
                    let mut v = value_f32(&cur);
                    SettingsRow::new(&label).show(ui, |ui| {
                        let txt = if *step >= 1.0 { format!("{v:.0}") } else { format!("{v:.2}") };
                        ui.styled_text(&txt, TextStyle::new(12.5), ui.surface.secondary_color());
                        let mut sl = Slider::new(&mut v, *min as f32..=*max as f32).width(120.0);
                        if *step > 0.0 {
                            sl = sl.step(*step as f32);
                        }
                        if ui.add(sl).changed() {
                            st.properties.insert(p.key.clone(), serde_json::json!(v));
                            changed = true;
                        }
                    });
                }
                PropertyKind::Color => {
                    let mut c = parse_color(&cur);
                    SettingsRow::new(&label).show(ui, |ui| {
                        if ui.color_picker(&mut c).changed() {
                            let v = format!("{:.4} {:.4} {:.4}", c.r, c.g, c.b);
                            st.properties.insert(p.key.clone(), serde_json::Value::String(v));
                            changed = true;
                        }
                    });
                }
                PropertyKind::Combo { options } => {
                    let labels: Vec<String> = options.iter().map(|(l, _)| strip_tags(l)).collect();
                    let refs: Vec<&str> = labels.iter().map(String::as_str).collect();
                    let mut i = options.iter().position(|(_, v)| *v == cur || v.to_string().trim_matches('"') == cur.to_string().trim_matches('"')).unwrap_or(0);
                    SettingsRow::new(&label).show(ui, |ui| {
                        if ComboBox::new(&mut i, &refs).width(150.0).show(ui) {
                            if let Some((_, v)) = options.get(i) {
                                st.properties.insert(p.key.clone(), v.clone());
                                changed = true;
                            }
                        }
                    });
                }
                PropertyKind::Text => {
                    let mut t = cur.as_str().unwrap_or_default().to_string();
                    SettingsRow::new(&label).show(ui, |ui| {
                        if ui.add(TextEdit::new(&mut t).width(160.0)).changed() {
                            st.properties.insert(p.key.clone(), serde_json::Value::String(t.clone()));
                            changed = true;
                        }
                    });
                }
            }
        }
    });
    if !st.properties.is_empty() && ui.add(Button::new("Eigenschaften zurücksetzen").plain().small()).clicked() {
        st.properties.clear();
        changed = true;
    }
    if changed {
        s.config.wallpaper_settings.insert(w.id.clone(), st);
        s.changed();
    }
}

pub fn security(ui: &mut Ui, s: &mut State, w: &Wallpaper) {
    kit::group_title(ui, "Sicherheit");
    let scanning = s.scanning.contains(&w.id);
    let report = s.report(&w.id).cloned();
    let width = ui.available_width();
    kit::group(ui, |ui| {
        if !w.is_scannable() {
            SettingsRow::new("Integriert, keine Prüfung nötig").icon(Icon::Check, Color::GREEN).show(ui, |_| {});
            return;
        }
        let (icon, color, label) = kit::verdict_style(report.as_ref().map(|r| r.verdict), scanning);
        SettingsRow::new(label).icon(icon, color).show(ui, |ui| {
            if scanning {
                ui.add(Spinner::new().size(16.0));
            } else if ui.add(Button::new("Prüfen").small()).clicked() {
                s.scan(&w.id, true);
            }
        });
        let Some(r) = report else { return };
        let sc = ui.surface.secondary_color();
        let line = |e: &EngineResult| match e {
            EngineResult::Threat(t) => format!("Bedrohung: {t}"),
            other => other.label(),
        };
        ui.styled_text(&format!("Microsoft Defender: {}", line(&r.defender)), TextStyle::new(12.5).wrap(width - 40.0), sc);
        ui.styled_text(&format!("AMSI: {}", line(&r.amsi)), TextStyle::new(12.5).wrap(width - 40.0), sc);
        ui.styled_text(&format!("{} Dateien · {}", r.files, util::human_size(r.bytes)), TextStyle::new(12.5), sc);
        if !r.network_hosts.is_empty() {
            let hosts = r.network_hosts.iter().take(4).cloned().collect::<Vec<_>>().join(", ");
            ui.styled_text(&format!("Netzwerkziele: {hosts}"), TextStyle::new(12.5).wrap(width - 40.0), sc);
        }
        for f in r.findings.iter().take(6) {
            let (c, i) = match f.severity {
                Severity::Danger => (Color::RED, Icon::Warning),
                Severity::Warning => (Color::ORANGE, Icon::Warning),
                Severity::Info => (sc, Icon::Info),
            };
            ui.horizontal(|ui| {
                let ir = ui.allocate(vec2(16.0, 16.0));
                ui.painter().icon(ir.center(), 14.0, i, c);
                let txt = if f.file.is_empty() { f.message.clone() } else { format!("{} ({})", f.message, f.file) };
                let txt = kit::ellipsize(ui.ctx, &txt, 12.5, Weight::Regular, width - 70.0);
                ui.styled_text(&txt, TextStyle::new(12.5), ui.surface.text_color());
            });
        }
        if r.findings.len() > 6 {
            ui.caption(&format!("… und {} weitere Hinweise", r.findings.len() - 6));
        }
        if r.verdict == Verdict::Suspicious {
            let mut allow = s.config.settings_for(&w.id).allow_suspicious;
            SettingsRow::new("Trotzdem erlauben").show(ui, |ui| {
                if ui.add(Toggle::new(&mut allow).tint(Color::ORANGE)).changed() {
                    if allow {
                        s.open_modal(Modal::Allow { id: w.id.clone(), title: w.title.clone() });
                    } else {
                        s.config.wallpaper_settings.entry(w.id.clone()).or_default().allow_suspicious = false;
                        s.changed();
                    }
                }
            });
        }
    });
}
