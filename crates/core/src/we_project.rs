//! Wallpaper Engine `project.json` support (Steam Workshop items and
//! extracted Wallpaper Engine folders).

use std::path::Path;

use serde_json::Value;

use crate::model::{PropertyKind, Source, UserProperty, Wallpaper, WallpaperKind};
use crate::util;

pub const PROJECT_FILE: &str = "project.json";

fn strip_html(s: &str) -> String {
    let re = regex::Regex::new(r"<[^>]*>").unwrap();
    let s = re.replace_all(s, "");
    s.replace("&nbsp;", " ").replace("&amp;", "&").trim().to_string()
}

fn label_for(key: &str, text: &str) -> String {
    match text {
        "ui_browse_properties_scheme_color" => "Farbschema".into(),
        "" => key.to_string(),
        t if t.starts_with("ui_") => key.to_string(),
        t => strip_html(t),
    }
}

fn parse_properties(general: Option<&Value>) -> Vec<UserProperty> {
    let Some(props) = general.and_then(|g| g.get("properties")).and_then(|p| p.as_object()) else {
        return Vec::new();
    };
    let mut out: Vec<UserProperty> = props
        .iter()
        .map(|(key, p)| {
            let ty = p.get("type").and_then(Value::as_str).unwrap_or("").to_ascii_lowercase();
            let text = p.get("text").and_then(Value::as_str).unwrap_or("");
            let value = p.get("value").cloned().unwrap_or(Value::Null);
            let kind = match ty.as_str() {
                "bool" => PropertyKind::Bool,
                "slider" => {
                    let min = p.get("min").and_then(Value::as_f64).unwrap_or(0.0);
                    let max = p.get("max").and_then(Value::as_f64).unwrap_or(100.0);
                    let fraction = p.get("fraction").and_then(Value::as_bool).unwrap_or(false);
                    let step = p
                        .get("step")
                        .and_then(Value::as_f64)
                        .unwrap_or(if fraction { (max - min) / 100.0 } else { 1.0 });
                    PropertyKind::Slider { min, max, step }
                }
                "color" => PropertyKind::Color,
                "combo" => {
                    let options = p
                        .get("options")
                        .and_then(Value::as_array)
                        .map(|arr| {
                            arr.iter()
                                .map(|o| {
                                    let label = o.get("label").and_then(Value::as_str).unwrap_or("?");
                                    (strip_html(label), o.get("value").cloned().unwrap_or(Value::Null))
                                })
                                .collect()
                        })
                        .unwrap_or_default();
                    PropertyKind::Combo { options }
                }
                "textinput" => PropertyKind::Text,
                _ => PropertyKind::Label,
            };
            UserProperty {
                key: key.clone(),
                label: label_for(key, text),
                order: p.get("order").and_then(Value::as_i64).unwrap_or(0),
                kind,
                value,
            }
        })
        .collect();
    out.sort_by_key(|p| p.order);
    out
}

/// Parse a Wallpaper Engine project folder. `source` is either
/// `SteamWorkshop { id }` or `Folder`/`Local`.
pub fn load(dir: &Path, source: Source, id: String) -> Option<Wallpaper> {
    let data = std::fs::read(dir.join(PROJECT_FILE)).ok()?;
    // Some projects ship a UTF-8 BOM.
    let data = data.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(&data);
    let json: Value = serde_json::from_slice(data).ok()?;
    let ty = json.get("type").and_then(Value::as_str).unwrap_or("").to_ascii_lowercase();
    let file = json.get("file").and_then(Value::as_str).unwrap_or("").to_string();
    let kind = match ty.as_str() {
        "video" => WallpaperKind::Video,
        "web" => WallpaperKind::Web,
        "scene" => WallpaperKind::Scene,
        "application" => WallpaperKind::Application,
        _ => WallpaperKind::from_extension(&util::lower_ext(Path::new(&file)))?,
    };
    let title = json.get("title").and_then(Value::as_str).unwrap_or("Ohne Titel").to_string();
    let preview = json
        .get("preview")
        .and_then(Value::as_str)
        .map(|p| dir.join(p))
        .filter(|p| p.is_file());
    let tags = json
        .get("tags")
        .and_then(Value::as_array)
        .map(|a| a.iter().filter_map(|t| t.as_str().map(String::from)).collect())
        .unwrap_or_default();
    Some(Wallpaper {
        id,
        title: strip_html(&title),
        kind,
        source,
        root: dir.to_path_buf(),
        entry: file,
        preview,
        description: strip_html(json.get("description").and_then(Value::as_str).unwrap_or("")),
        author: String::new(),
        tags,
        content_rating: json.get("contentrating").and_then(Value::as_str).unwrap_or("Everyone").to_string(),
        properties: parse_properties(json.get("general")),
        size_bytes: util::dir_size(dir),
    })
}
