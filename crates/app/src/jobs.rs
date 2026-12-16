//! Background work: library discovery, the scan worker, imports and Steam
//! detection. Results come back to the UI thread as [`Msg`]s.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};

use paperengine_core::config::Config;
use paperengine_core::import::{self, ImportOutcome};
use paperengine_core::scanner::{self, ScanCache, ScanOptions, ScanReport};
use paperengine_core::steam::{self, SteamInfo};
use paperengine_core::{Wallpaper, library};

use crate::wake::Wake;

pub enum Msg {
    Library(Vec<Wallpaper>),
    ScanStarted(String),
    ScanDone(ScanReport),
    Import(Result<ImportOutcome, String>, String),
    Created(Result<String, String>, String),
    Steam(SteamInfo),
    /// Search results: generation, whether they extend the list, result.
    Store(u64, bool, Result<crate::stores::Page, String>),
    /// A store download finished: item key, title, error.
    StoreDone(String, String, Option<String>),
}

struct ScanJob {
    wallpaper: Wallpaper,
    opts: ScanOptions,
    force: bool,
}

pub struct Jobs {
    tx: Sender<Msg>,
    pub rx: Receiver<Msg>,
    scan_tx: Sender<ScanJob>,
    scan_pending: Arc<AtomicUsize>,
    scan_total: Arc<AtomicUsize>,
    pub busy_imports: usize,
    pub library_loading: bool,
    wake: Wake,
}

impl Jobs {
    pub fn new(wake: Wake) -> Jobs {
        let (tx, rx) = channel();
        let (scan_tx, scan_rx) = channel::<ScanJob>();
        let pending = Arc::new(AtomicUsize::new(0));
        let total = Arc::new(AtomicUsize::new(0));
        {
            let (tx, pending, total, wake) = (tx.clone(), pending.clone(), total.clone(), wake.clone());
            std::thread::Builder::new()
                .name("scan-worker".into())
                .spawn(move || {
                    while let Ok(job) = scan_rx.recv() {
                        let w = &job.wallpaper;
                        let cached = if job.force { None } else { ScanCache::load().valid_report(w).cloned() };
                        let report = match cached {
                            Some(r) => r,
                            None => {
                                let _ = tx.send(Msg::ScanStarted(w.id.clone()));
                                wake.wake();
                                let r = scanner::scan_wallpaper(w, job.opts);
                                scanner::store_report(r.clone());
                                r
                            }
                        };
                        let _ = tx.send(Msg::ScanDone(report));
                        if pending.fetch_sub(1, Ordering::SeqCst) <= 1 {
                            total.store(0, Ordering::SeqCst);
                        }
                        wake.wake();
                    }
                })
                .expect("spawn scan worker");
        }
        Jobs { tx, rx, scan_tx, scan_pending: pending, scan_total: total, busy_imports: 0, library_loading: false, wake }
    }

    pub fn scan(&self, w: Wallpaper, opts: ScanOptions, force: bool) {
        if !w.is_scannable() {
            return;
        }
        self.scan_pending.fetch_add(1, Ordering::SeqCst);
        self.scan_total.fetch_add(1, Ordering::SeqCst);
        let _ = self.scan_tx.send(ScanJob { wallpaper: w, opts, force });
    }

    /// (done, total) while scans are queued or running.
    pub fn scan_progress(&self) -> Option<(usize, usize)> {
        let pending = self.scan_pending.load(Ordering::SeqCst);
        let total = self.scan_total.load(Ordering::SeqCst);
        (pending > 0).then(|| (total.saturating_sub(pending), total.max(1)))
    }

    pub fn busy(&self) -> bool {
        self.scan_progress().is_some() || self.busy_imports > 0 || self.library_loading
    }

    pub fn load_library(&mut self, config: &Config) {
        if self.library_loading {
            return;
        }
        self.library_loading = true;
        let (tx, wake, config) = (self.tx.clone(), self.wake.clone(), config.clone());
        std::thread::spawn(move || {
            let _ = tx.send(Msg::Library(library::discover(&config)));
            wake.wake();
        });
    }

    pub fn detect_steam(&self) {
        let (tx, wake) = (self.tx.clone(), self.wake.clone());
        std::thread::spawn(move || {
            let _ = tx.send(Msg::Steam(steam::detect()));
            wake.wake();
        });
    }

    pub fn import(&mut self, path: PathBuf, config: &Config) {
        self.busy_imports += 1;
        let (tx, wake, config) = (self.tx.clone(), self.wake.clone(), config.clone());
        std::thread::spawn(move || {
            let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            let r = import::import_path(&path, &config).map_err(|e| format!("{e:#}"));
            let _ = tx.send(Msg::Import(r, name));
            wake.wake();
        });
    }

    pub fn store_search(&self, generation: u64, append: bool, q: crate::stores::Query) {
        let (tx, wake) = (self.tx.clone(), self.wake.clone());
        std::thread::spawn(move || {
            let r = crate::stores::search(&q).map_err(|e| format!("{e:#}"));
            let _ = tx.send(Msg::Store(generation, append, r));
            wake.wake();
        });
    }

    /// Fetches a store item. Files are imported (and scanned) like a drop;
    /// workshop items land in SteamCMD's workshop folder, which the library
    /// reads like Steam's.
    pub fn store_get(&mut self, item: crate::stores::Item, steam_user: String, config: &Config) {
        use crate::stores::Get;
        if matches!(item.get, Get::File { .. }) {
            self.busy_imports += 1;
        }
        let (tx, wake, config) = (self.tx.clone(), self.wake.clone(), config.clone());
        std::thread::spawn(move || {
            let err = match &item.get {
                Get::File { url, name } => {
                    let dir = paperengine_core::paths::cache_dir().join("downloads");
                    let path = dir.join(name);
                    let r = crate::stores::http::get_to_file(url, &path).and_then(|_| import::import_path(&path, &config));
                    let _ = std::fs::remove_file(&path);
                    // Reported like an import, which also ends the busy count.
                    let _ = tx.send(Msg::Import(r.map_err(|e| format!("{e:#}")), item.title.clone()));
                    None
                }
                Get::Workshop(id) => crate::stores::steamcmd::download(&steam_user, *id).err().map(|e| format!("{e:#}")),
            };
            let _ = tx.send(Msg::StoreDone(item.key.clone(), item.title.clone(), err));
            wake.wake();
        });
    }

    pub fn import_url(&self, url: String, title: String) {
        let r = import::import_url(&url, &title).map_err(|e| format!("{e:#}"));
        let _ = self.tx.send(Msg::Created(r, title));
    }

    pub fn import_shader(&self, title: String, code: String, glsl: bool) {
        let r = import::import_shader_code(&title, &code, glsl).map_err(|e| format!("{e:#}"));
        let _ = self.tx.send(Msg::Created(r, title));
    }
}
