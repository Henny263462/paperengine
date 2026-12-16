//! Application state and everything that is not drawing: config, engine
//! control, messages from worker threads.

use std::collections::{BTreeMap, HashSet};
use std::path::PathBuf;
use std::time::{Duration, Instant};

use paperengine_core::config::Config;
use paperengine_core::monitors::{self, MonitorInfo};
use paperengine_core::scanner::{self, ScanCache, ScanOptions, ScanReport, Verdict};
use paperengine_core::status::EngineStatus;
use paperengine_core::steam::SteamInfo;
use paperengine_core::Wallpaper;
use rust_glass::{Context, Icon};

use crate::images::Images;
use crate::jobs::Jobs;
use crate::wake::Wake;

mod engine;
mod pump;
mod stores;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Page {
    Library = 0,
    Monitors = 1,
    Stores = 2,
    Settings = 3,
}

impl Page {
    pub const ALL: [Page; 4] = [Page::Library, Page::Monitors, Page::Stores, Page::Settings];
    pub fn from_index(i: usize) -> Page {
        Page::ALL.get(i).copied().unwrap_or(Page::Library)
    }
}

pub enum Modal {
    Url { url: String, title: String },
    Shader { title: String, code: String, lang: usize },
    Delete { id: String, title: String },
    Allow { id: String, title: String },
}

pub struct State {
    pub config: Config,
    saved: Config,
    dirty_at: Option<Instant>,
    pub wake: Wake,
    pub nav: usize,
    pub library: Vec<Wallpaper>,
    pub reports: BTreeMap<String, ScanReport>,
    pub scanning: HashSet<String>,
    pub jobs: Jobs,
    pub images: Images,
    pub status: Option<EngineStatus>,
    status_at: Instant,
    pub monitors: Vec<MonitorInfo>,
    pub steam: Option<SteamInfo>,
    pub selected: Option<String>,
    pub search: String,
    pub kind_filter: usize,
    pub source_filter: usize,
    /// 0 = all monitors, i + 1 = monitor i.
    pub target: usize,
    pub sel_monitor: usize,
    pub modal: Option<Modal>,
    pub stores: crate::stores::View,
    /// Open tab of the settings page.
    pub settings_tab: usize,
    pub modal_open: bool,
    toasts: Vec<(Option<Icon>, String)>,
    auto_scan_done: bool,
    engine_started_at: Option<Instant>,
    restart_at: Option<Instant>,
    pub defender_available: bool,
    /// Screenshot mode: never write the config.
    pub readonly: bool,
}

impl State {
    pub fn new() -> State {
        let wake = Wake::default();
        let config = Config::load();
        let mut jobs = Jobs::new(wake.clone());
        jobs.load_library(&config);
        jobs.detect_steam();
        State {
            saved: config.clone(),
            config,
            dirty_at: None,
            images: Images::new(wake.clone()),
            wake,
            nav: 0,
            library: Vec::new(),
            reports: ScanCache::load().reports,
            scanning: HashSet::new(),
            jobs,
            status: EngineStatus::read(),
            status_at: Instant::now(),
            monitors: monitors::enumerate(),
            steam: None,
            selected: None,
            search: String::new(),
            kind_filter: 0,
            source_filter: 0,
            target: 0,
            sel_monitor: 0,
            modal: None,
            stores: Default::default(),
            settings_tab: 0,
            modal_open: false,
            toasts: Vec::new(),
            auto_scan_done: false,
            engine_started_at: None,
            restart_at: None,
            defender_available: scanner::find_mpcmdrun().is_some(),
            readonly: false,
        }
    }

    pub fn page(&self) -> Page {
        Page::from_index(self.nav)
    }

    pub fn go(&mut self, page: Page) {
        self.nav = page as usize;
    }

    pub fn toast(&mut self, icon: Icon, text: impl Into<String>) {
        self.toasts.push((Some(icon), text.into()));
    }

    pub fn open_modal(&mut self, m: Modal) {
        self.modal = Some(m);
        self.modal_open = true;
    }

    // ---------------------------------------------------------------- config

    pub fn changed(&mut self) {
        self.dirty_at = Some(Instant::now());
    }

    fn maybe_save(&mut self, ctx: &mut Context) {
        if self.config != self.saved && self.dirty_at.is_none() {
            self.dirty_at = Some(Instant::now());
        }
        let Some(t) = self.dirty_at else { return };
        if t.elapsed() >= Duration::from_millis(250) {
            if self.config != self.saved && !self.readonly {
                if let Err(e) = self.config.save() {
                    self.toast(Icon::Warning, format!("Einstellungen nicht gespeichert: {e}"));
                }
                self.saved = self.config.clone();
            }
            self.dirty_at = None;
        } else {
            ctx.request_repaint_after(Duration::from_millis(270));
        }
    }

    // --------------------------------------------------------------- library

    pub fn wallpaper(&self, id: &str) -> Option<&Wallpaper> {
        self.library.iter().find(|w| w.id == id)
    }

    pub fn report(&self, id: &str) -> Option<&ScanReport> {
        self.reports.get(id)
    }

    pub fn block_reason(&self, w: &Wallpaper) -> Option<String> {
        if self.scanning.contains(&w.id) {
            return Some("Wird gerade geprüft …".into());
        }
        scanner::block_reason(w, self.report(&w.id), &self.config)
    }

    pub fn verdict(&self, id: &str) -> Option<Verdict> {
        self.report(id).map(|r| r.verdict)
    }

    pub fn is_favorite(&self, id: &str) -> bool {
        self.config.favorites.iter().any(|f| f == id)
    }

    pub fn toggle_favorite(&mut self, id: &str) {
        if let Some(i) = self.config.favorites.iter().position(|f| f == id) {
            self.config.favorites.remove(i);
        } else {
            self.config.favorites.push(id.to_string());
        }
        self.changed();
    }

    pub fn reload_library(&mut self) {
        self.jobs.load_library(&self.config);
    }

    pub fn scan(&mut self, id: &str, force: bool) {
        if let Some(w) = self.wallpaper(id).cloned() {
            self.jobs.scan(w, ScanOptions::from_config(&self.config), force);
        }
    }

    pub fn scan_all(&mut self, force: bool) {
        let opts = ScanOptions::from_config(&self.config);
        for w in self.library.iter().filter(|w| w.is_scannable()) {
            self.jobs.scan(w.clone(), opts, force);
        }
    }

    pub fn import(&mut self, path: PathBuf) {
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        self.toast(Icon::Download, format!("„{name}“ wird importiert und geprüft …"));
        let cfg = self.config.clone();
        self.jobs.import(path, &cfg);
        self.go(Page::Library);
    }

    pub fn delete(&mut self, id: &str) {
        let title = self.wallpaper(id).map(|w| w.title.clone()).unwrap_or_default();
        match paperengine_core::import::delete_local(id) {
            Ok(()) => {
                self.config.favorites.retain(|f| f != id);
                self.config.wallpaper_settings.remove(id);
                for a in self.config.monitors.values_mut() {
                    if a.wallpaper.as_deref() == Some(id) {
                        a.wallpaper = None;
                    }
                }
                if self.config.shared.wallpaper.as_deref() == Some(id) {
                    self.config.shared.wallpaper = None;
                }
                self.changed();
                if self.selected.as_deref() == Some(id) {
                    self.selected = None;
                }
                self.library.retain(|w| w.id != id);
                self.toast(Icon::Trash, format!("„{title}“ gelöscht"));
            }
            Err(e) => self.toast(Icon::Warning, format!("Löschen fehlgeschlagen: {e:#}")),
        }
    }

}
