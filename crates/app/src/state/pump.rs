//! Messages from worker threads and the engine, handled once per frame.

use std::time::{Duration, Instant};

use paperengine_core::import::ImportOutcome;
use paperengine_core::monitors;
use paperengine_core::scanner::Verdict;
use paperengine_core::status::EngineStatus;
use rust_glass::{Context, Icon};

use super::State;
use crate::jobs::Msg;

impl State {
    pub fn pump(&mut self, ctx: &mut Context) {
        if let Some(w) = ctx.waker() {
            self.wake.set(w);
        }
        while let Ok(msg) = self.jobs.rx.try_recv() {
            match msg {
                Msg::Library(items) => {
                    self.jobs.library_loading = false;
                    self.library = items;
                    if self.config.security.auto_scan && !self.auto_scan_done {
                        self.auto_scan_done = true;
                        self.scan_all(false);
                    }
                }
                Msg::ScanStarted(id) => {
                    self.scanning.insert(id);
                }
                Msg::ScanDone(r) => {
                    self.scanning.remove(&r.wallpaper_id);
                    self.reports.insert(r.wallpaper_id.clone(), r);
                }
                Msg::Import(result, name) => {
                    self.jobs.busy_imports = self.jobs.busy_imports.saturating_sub(1);
                    match result {
                        Ok(ImportOutcome::Imported { id, report }) => {
                            let icon = if report.verdict == Verdict::Clean { Icon::Check } else { Icon::Warning };
                            self.toast(icon, format!("„{name}“ importiert · {}", report.verdict.label()));
                            self.reports.insert(id.clone(), report);
                            self.images.forget(ctx, &id);
                            self.selected = Some(id);
                            self.reload_library();
                        }
                        Ok(ImportOutcome::Quarantined { report, .. }) => {
                            let why = report.findings.first().map(|f| f.message.clone()).unwrap_or_default();
                            self.toast(Icon::Warning, format!("„{name}“ ist gefährlich und liegt jetzt in der Quarantäne. {why}"));
                        }
                        Err(e) => self.toast(Icon::Warning, format!("Import von „{name}“ fehlgeschlagen: {e}")),
                    }
                }
                Msg::Created(result, title) => match result {
                    Ok(id) => {
                        self.toast(Icon::Check, format!("„{title}“ hinzugefügt"));
                        self.selected = Some(id);
                        self.reload_library();
                    }
                    Err(e) => self.toast(Icon::Warning, e),
                },
                Msg::Steam(info) => self.steam = Some(info),
                Msg::Store(generation, append, result) => {
                    let v = &mut self.stores;
                    if generation == v.generation {
                        v.loading = false;
                        match result {
                            Ok(page) => {
                                if !append {
                                    v.items.clear();
                                }
                                v.items.extend(page.items);
                                v.more = page.more;
                                v.error = None;
                            }
                            Err(e) => v.error = Some(e),
                        }
                    }
                }
                Msg::StoreDone(key, title, err) => {
                    self.stores.busy.remove(&key);
                    match err {
                        Some(e) => self.toast(Icon::Warning, format!("„{title}“ nicht geladen: {e}")),
                        None if key.starts_with("workshop:") => {
                            self.toast(Icon::Check, format!("„{title}“ geladen, wird geprüft …"));
                            self.reload_library();
                            self.auto_scan_done = false;
                        }
                        None => {}
                    }
                }
            }
        }
        self.images.pump(ctx);
        if self.status_at.elapsed() >= Duration::from_millis(1000) {
            self.status = EngineStatus::read();
            self.status_at = Instant::now();
            if self.engine_alive() {
                self.engine_started_at = None;
            }
            let m = monitors::enumerate();
            if m.len() != self.monitors.len() || m.iter().zip(&self.monitors).any(|(a, b)| a.id != b.id || a.width != b.width) {
                self.monitors = m;
            }
        }
        if self.restart_at.is_some_and(|t| Instant::now() >= t) {
            self.restart_at = None;
            self.start_engine();
        } else if self.restart_at.is_some() {
            ctx.request_repaint_after(Duration::from_millis(300));
        }
        for (icon, text) in self.toasts.drain(..) {
            ctx.toast(icon, text);
        }
        self.maybe_save(ctx);
        ctx.request_repaint_after(Duration::from_millis(1000));
        if self.jobs.busy() || self.images.loading() {
            ctx.request_repaint_after(Duration::from_millis(200));
        }
    }
}
