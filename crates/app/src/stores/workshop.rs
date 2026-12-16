//! Steam Workshop search for Wallpaper Engine (app 431960).
//!
//! The public browse page carries its results as JSON for the page script.
//! We read that instead of the markup, which is far less fragile.

use std::collections::HashMap;

use paperengine_core::steam::WALLPAPER_ENGINE_APPID;
use serde_json::Value;

use super::http::{encode, get_text};
use super::{Get, Item, Page, Query};

pub fn search(q: &Query) -> anyhow::Result<Page> {
    let text = q.text.trim();
    let sort = match q.sort {
        1 => "mostrecent",
        2 => "toprated",
        _ if !text.is_empty() => "textsearch",
        _ => "trend",
    };
    let url = format!(
        "https://steamcommunity.com/workshop/browse/?appid={WALLPAPER_ENGINE_APPID}&searchtext={}&browsesort={sort}&actualsort={sort}&section=readytouseitems&days=7&p={}",
        encode(text),
        q.page.max(1)
    );
    let html = get_text(&url)?;
    let data = embedded_results(&html).ok_or_else(|| anyhow::anyhow!("Steam hat keine lesbaren Ergebnisse geliefert"))?;
    let names: HashMap<String, String> = data["creator_player_link_details"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|c| {
            let p = &c["public_data"];
            Some((p["steamid"].as_str()?.to_string(), p["persona_name"].as_str()?.to_string()))
        })
        .collect();
    let more = data["current_page"].as_u64().unwrap_or(1) < data["total_pages"].as_u64().unwrap_or(1);
    let items = data["results"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|r| !q.sfw || !is_mature(r))
        .filter_map(|r| item(r, &names))
        .collect();
    Ok(Page { items, more })
}

fn is_mature(r: &Value) -> bool {
    tags(r).any(|t| t.eq_ignore_ascii_case("Mature") || t.eq_ignore_ascii_case("Questionable"))
}

fn tags(r: &Value) -> impl Iterator<Item = &str> {
    r["tags"].as_array().into_iter().flatten().filter_map(|t| t["tag"].as_str())
}

fn item(r: &Value, names: &HashMap<String, String>) -> Option<Item> {
    let id: u64 = r["publishedfileid"].as_str()?.parse().ok()?;
    let kind = tags(r).find(|t| matches!(*t, "Scene" | "Video" | "Web" | "Application")).unwrap_or("");
    let kind = match kind {
        "Scene" => "Szene",
        "Application" => "Programm",
        other => other,
    };
    let size = r["file_size"].as_str().and_then(|s| s.parse::<u64>().ok()).unwrap_or(0);
    let mut meta = vec![kind.to_string()];
    if size > 0 {
        meta.push(paperengine_core::util::human_size(size));
    }
    let preview = r["preview_url"].as_str().unwrap_or("");
    Some(Item {
        key: format!("workshop:{id}"),
        title: r["title"].as_str().unwrap_or("Ohne Titel").trim().to_string(),
        author: r["creator"].as_str().and_then(|c| names.get(c)).cloned().unwrap_or_default(),
        meta: meta.into_iter().filter(|m| !m.is_empty()).collect::<Vec<_>>().join(" · "),
        // Steam scales the preview for us; full previews can be large GIFs.
        thumb: if preview.is_empty() { String::new() } else { format!("{preview}?imw=480&imh=270&ima=fit&impolicy=Letterbox") },
        page_url: format!("https://steamcommunity.com/sharedfiles/filedetails/?id={id}"),
        get: Get::Workshop(id),
    })
}

/// Finds the JSON string that holds the results and decodes it.
fn embedded_results(html: &str) -> Option<Value> {
    let at = html.find(r#"\"results\":["#)?;
    // Walk back to the quote that opens the enclosing JS string literal.
    let bytes = html.as_bytes();
    let mut i = at;
    let start = loop {
        i = html[..i].rfind('"')?;
        let slashes = bytes[..i].iter().rev().take_while(|&&b| b == b'\\').count();
        if slashes % 2 == 0 {
            break i;
        }
    };
    let literal = serde_json::Deserializer::from_str(&html[start..]).into_iter::<String>().next()?.ok()?;
    let outer: Value = serde_json::from_str(&literal).ok()?;
    find_results(&outer).cloned()
}

fn find_results(v: &Value) -> Option<&Value> {
    match v {
        Value::Object(m) => {
            if m.get("results").is_some_and(Value::is_array) {
                return Some(v);
            }
            m.values().find_map(find_results)
        }
        Value::Array(a) => a.iter().find_map(find_results),
        _ => None,
    }
}
