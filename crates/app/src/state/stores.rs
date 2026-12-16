//! Searching and downloading from the external stores.

use rust_glass::Icon;

use super::State;
use crate::stores::{Get, Item, Query};

impl State {
    /// Starts a search for the current store, text and sort. With `more`
    /// the next page is added to the list.
    pub fn store_search(&mut self, more: bool) {
        let sfw = self.config.security.hide_mature;
        let v = &mut self.stores;
        v.generation += 1;
        v.page = if more { v.page + 1 } else { 1 };
        v.loading = true;
        v.error = None;
        if !more {
            v.items.clear();
            v.more = false;
        }
        v.shown = Some((v.store, v.text.trim().to_string(), v.sort));
        let q = Query { store: v.store(), text: v.text.clone(), sort: v.sort, page: v.page, sfw };
        self.jobs.store_search(v.generation, more, q);
    }

    /// Searches again when the store or sort changed since the last search.
    pub fn store_refresh(&mut self) {
        let v = &self.stores;
        let changed = v.shown.as_ref().is_none_or(|(s, _, o)| *s != v.store || *o != v.sort);
        if changed && !self.readonly_offline() {
            self.store_search(false);
        }
    }

    /// Screenshots stay offline.
    fn readonly_offline(&self) -> bool {
        self.readonly && std::env::var_os("PE_SHOT_ONLINE").is_none()
    }

    pub fn store_get(&mut self, item: &Item) {
        if self.stores.busy.contains(&item.key) {
            return;
        }
        if let Get::Workshop(id) = item.get {
            let installed = self.steam.as_ref().is_some_and(|s| s.wallpaper_engine_installed);
            if installed {
                // Steam downloads subscriptions itself; the library picks
                // them up from its workshop folder.
                paperengine_core::steam::open_item(id);
                self.toast(Icon::Link, "In Steam abonnieren, danach erscheint es in der Bibliothek.");
                return;
            }
            if self.config.steam_user.trim().is_empty() {
                self.toast(Icon::Info, "Trag zuerst deinen Steam-Benutzernamen ein.");
                return;
            }
            self.toast(Icon::Download, "SteamCMD öffnet sich. Melde dich dort mit deinem Steam-Konto an.");
        } else {
            self.toast(Icon::Download, format!("„{}“ wird geladen und geprüft …", item.title));
        }
        self.stores.busy.insert(item.key.clone());
        let cfg = self.config.clone();
        self.jobs.store_get(item.clone(), cfg.steam_user.clone(), &cfg);
    }
}
