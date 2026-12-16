//! Wallhaven: free still images over a public API, no account needed.

use super::http::{encode, get_text};
use super::{Get, Item, Page, Query};

pub fn search(q: &Query) -> anyhow::Result<Page> {
    let sorting = match q.sort {
        1 => "date_added",
        2 => "toplist",
        _ if !q.text.trim().is_empty() => "relevance",
        _ => "favorites",
    };
    // Purity 100 = only safe for work, 110 adds "sketchy".
    let purity = if q.sfw { "100" } else { "110" };
    let url = format!(
        "https://wallhaven.cc/api/v1/search?q={}&categories=111&purity={purity}&sorting={sorting}&atleast=1920x1080&page={}",
        encode(q.text.trim()),
        q.page.max(1)
    );
    let v: serde_json::Value = serde_json::from_str(&get_text(&url)?)?;
    let more = v["meta"]["current_page"].as_u64().unwrap_or(1) < v["meta"]["last_page"].as_u64().unwrap_or(1);
    let items = v["data"]
        .as_array()
        .map(|a| a.iter().filter_map(item).collect())
        .unwrap_or_default();
    Ok(Page { items, more })
}

fn item(v: &serde_json::Value) -> Option<Item> {
    let id = v["id"].as_str()?;
    let path = v["path"].as_str()?;
    let name = path.rsplit('/').next().unwrap_or("wallhaven.jpg").to_string();
    let res = v["resolution"].as_str().unwrap_or("").replace('x', " × ");
    let category = match v["category"].as_str().unwrap_or("") {
        "anime" => "Anime",
        "people" => "Menschen",
        _ => "Allgemein",
    };
    Some(Item {
        key: format!("wallhaven:{id}"),
        title: format!("Wallhaven {id}"),
        author: category.into(),
        meta: res,
        thumb: v["thumbs"]["large"].as_str().unwrap_or("").to_string(),
        page_url: v["url"].as_str().unwrap_or("").to_string(),
        get: Get::File { url: path.to_string(), name },
    })
}
