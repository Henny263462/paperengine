//! External stores: the Wallpaper Engine Steam Workshop and Wallhaven.
//!
//! Searching works for everyone. Workshop files come from Steam itself (the
//! client, or SteamCMD logged in with the user's own account), so they need
//! Wallpaper Engine in that account. Wallhaven images are downloaded
//! directly. Everything goes through the import scan before use.

pub mod http;
pub mod steamcmd;
mod wallhaven;
mod workshop;

use std::collections::HashSet;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Store {
    Workshop,
    Wallhaven,
}

impl Store {
    pub const ALL: [Store; 2] = [Store::Workshop, Store::Wallhaven];
    pub const LABELS: [&'static str; 2] = ["Steam Workshop", "Wallhaven"];
}

pub const SORTS: [&str; 3] = ["Beliebt", "Neu", "Bestbewertet"];

/// One search result.
#[derive(Clone, Debug)]
pub struct Item {
    /// Unique per store, also the thumbnail key.
    pub key: String,
    pub title: String,
    pub author: String,
    pub meta: String,
    pub thumb: String,
    pub page_url: String,
    pub get: Get,
}

/// How an item gets onto the disk.
#[derive(Clone, Debug)]
pub enum Get {
    /// Steam Workshop item id.
    Workshop(u64),
    /// A file to download and import.
    File { url: String, name: String },
}

#[derive(Clone, Debug)]
pub struct Query {
    pub store: Store,
    pub text: String,
    /// Index into [`SORTS`].
    pub sort: usize,
    pub page: u32,
    pub sfw: bool,
}

pub struct Page {
    pub items: Vec<Item>,
    pub more: bool,
}

pub fn search(q: &Query) -> anyhow::Result<Page> {
    match q.store {
        Store::Workshop => workshop::search(q),
        Store::Wallhaven => wallhaven::search(q),
    }
}

/// What the stores page shows and is waiting for.
#[derive(Default)]
pub struct View {
    pub store: usize,
    pub text: String,
    pub sort: usize,
    pub items: Vec<Item>,
    pub page: u32,
    pub more: bool,
    pub loading: bool,
    pub error: Option<String>,
    /// Bumped per new search, so late answers to old ones are dropped.
    pub generation: u64,
    /// Keys of items being downloaded.
    pub busy: HashSet<String>,
    /// The query of the shown results, to search again when it changes.
    pub shown: Option<(usize, String, usize)>,
    /// When the search text last changed, for searching as you type.
    pub typed_at: Option<std::time::Instant>,
}

impl View {
    pub fn store(&self) -> Store {
        Store::ALL.get(self.store).copied().unwrap_or(Store::Workshop)
    }
}
