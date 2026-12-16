//! Slot management: which windows exist, what they show, and applying the
//! results of worker-thread preparation.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

use paperengine_core::config::DisplayMode;
use paperengine_core::model::WallpaperKind;
use paperengine_core::monitors;
use windows::Win32::Foundation::HWND;
use winit::dpi::{PhysicalPosition, PhysicalSize};
use winit::event_loop::ActiveEventLoop;
use winit::platform::windows::WindowAttributesExtWindows;
use winit::window::Window;

use crate::desktop;
use crate::gpu::{Globals, NativeView, ShaderCode};
use crate::prepare::{JobResult, Prepared, prepare, settings_sig};
use crate::web::{WebOptions, WebWallpaper};
use crate::{Content, Engine, Rect, Slot, hwnd_of};

impl Engine {
    pub(crate) fn desired(&mut self) -> Vec<(String, Rect, Option<String>)> {
        let monitors = self.monitors.clone();
        match self.config.display_mode {
            DisplayMode::Span => {
                let shared = self.config.shared.clone();
                vec![("span".into(), monitors::virtual_bounds(&monitors), shared.wallpaper.clone())]
            }
            DisplayMode::Clone => {
                let shared = self.config.shared.clone();
                let id = shared.wallpaper.clone();
                monitors.iter().map(|m| (m.id.clone(), (m.x, m.y, m.width, m.height), id.clone())).collect()
            }
            DisplayMode::PerMonitor => monitors
                .iter()
                .map(|m| {
                    let a = self.config.assignment_for(&m.id);
                    (m.id.clone(), (m.x, m.y, m.width, m.height), a.wallpaper.clone())
                })
                .collect(),
        }
    }

    pub(crate) fn ensure_desktop(&mut self) -> Option<desktop::Desktop> {
        if self.desktop.as_ref().is_some_and(|d| d.is_valid()) {
            return self.desktop;
        }
        self.desktop = desktop::locate();
        match &self.desktop {
            Some(d) => log::info!("desktop located ({} mode)", d.mode_name()),
            None => log::error!("could not locate desktop windows (Explorer not running?)"),
        }
        self.desktop
    }

    pub(crate) fn reconcile(&mut self, el: &ActiveEventLoop) {
        let Some(desk) = self.ensure_desktop() else { return };
        let desired = self.desired();
        // Drop slots that are gone or empty.
        self.slots.retain(|s| desired.iter().any(|(k, _, id)| *k == s.key && id.is_some()));
        for (key, rect, id) in desired {
            let Some(id) = id else { continue };
            let sig = settings_sig(&self.config, &id);
            let idx = match self.slots.iter().position(|s| s.key == key) {
                Some(i) => i,
                None => {
                    let attrs = Window::default_attributes()
                        .with_title("PaperEngine Wallpaper")
                        .with_decorations(false)
                        .with_visible(false)
                        .with_resizable(false)
                        .with_skip_taskbar(true)
                        .with_position(PhysicalPosition::new(rect.0, rect.1))
                        .with_inner_size(PhysicalSize::new(rect.2 as u32, rect.3 as u32));
                    let window = match el.create_window(attrs) {
                        Ok(w) => Arc::new(w),
                        Err(e) => {
                            log::error!("create window: {e}");
                            continue;
                        }
                    };
                    let hwnd = hwnd_of(&window);
                    desktop::attach(HWND(hwnd as *mut _), &desk, rect.0, rect.1, rect.2, rect.3);
                    self.slots.push(Slot {
                        key: key.clone(),
                        rect,
                        window,
                        hwnd,
                        sig: String::new(),
                        wallpaper_id: None,
                        seq: 0,
                        content: Content::Empty,
                        pause_reason: None,
                        error: None,
                        time: 0.0,
                        speed: 1.0,
                        next_frame: Instant::now(),
                        frames: 0,
                        fps: 0.0,
                        web_audio: Arc::new(AtomicBool::new(false)),
                    });
                    self.slots.len() - 1
                }
            };
            let slot = &mut self.slots[idx];
            if slot.rect != rect {
                slot.rect = rect;
                desktop::place(HWND(slot.hwnd as *mut _), &desk, rect.0, rect.1, rect.2, rect.3);
            }
            if slot.sig != sig {
                slot.sig = sig;
                self.seq += 1;
                slot.seq = self.seq;
                let (tx, cfg, key, seq) = (self.jobs_tx.clone(), self.config.clone(), slot.key.clone(), self.seq);
                std::thread::spawn(move || {
                    let (wallpaper, result) = prepare(&id, &cfg);
                    let _ = tx.send(JobResult { slot: key, seq, wallpaper, result });
                });
            }
        }
    }

    pub(crate) fn apply_job(&mut self, job: JobResult) {
        let Some(idx) = self.slots.iter().position(|s| s.key == job.slot && s.seq == job.seq) else { return };
        let fit_default = self.config.default_fit;
        let perf = self.config.performance.clone();
        let sandbox = self.config.security.web_network_sandbox;
        let Some(w) = job.wallpaper else {
            let s = &mut self.slots[idx];
            s.error = job.result.err();
            return;
        };
        let settings = self.config.settings_for(&w.id);
        let prepared = match job.result {
            Ok(p) => p,
            Err(reason) => {
                log::warn!("{}: blocked/failed: {reason}", w.id);
                let s = &mut self.slots[idx];
                s.error = Some(reason);
                s.wallpaper_id = Some(w.id.clone());
                // Keep showing whatever was there before.
                return;
            }
        };
        if matches!(prepared, Prepared::Image(_) | Prepared::Shader(..)) && self.gpu().is_err() {
            self.slots[idx].error = Some("Keine GPU verfügbar".into());
            return;
        }
        let slot = &mut self.slots[idx];
        // Drop the old content first (a surface and a webview must not fight
        // over the same window).
        slot.content = Content::Empty;
        slot.error = None;
        slot.wallpaper_id = Some(w.id.clone());
        slot.time = 0.0;
        slot.speed = settings.speed.unwrap_or(1.0);
        slot.web_audio.store(false, Ordering::Relaxed);
        let fit = settings.fit.unwrap_or(fit_default);
        let gpu = self.gpu.as_ref();
        let content = match prepared {
            Prepared::Image(img) => NativeView::new_image(gpu.unwrap(), slot.window.clone(), img, fit).map(Content::Native),
            Prepared::Shader(src, glsl) => NativeView::new_shader(gpu.unwrap(), slot.window.clone(), ShaderCode::from_user(&src, glsl)).map(Content::Native),
            Prepared::Web => {
                // Merge WE property defaults with user overrides.
                let mut props = serde_json::Map::new();
                for p in &w.properties {
                    let v = settings.properties.get(&p.key).cloned().unwrap_or_else(|| p.value.clone());
                    props.insert(p.key.clone(), serde_json::json!({ "value": v }));
                }
                let mut web_w = w.clone();
                if w.kind == WallpaperKind::Scene {
                    if let Some(p) = &w.preview {
                        web_w.kind = WallpaperKind::Gif;
                        web_w.entry = p.strip_prefix(&w.root).unwrap_or(p).to_string_lossy().into_owned();
                    }
                }
                let opts = WebOptions {
                    fit,
                    muted: perf.mute,
                    volume: settings.volume.unwrap_or(perf.volume) as f32 / 100.0,
                    speed: slot.speed,
                    sandbox,
                    fps: perf.fps_limit,
                    properties: serde_json::Value::Object(props),
                };
                WebWallpaper::new(&slot.window, &web_w, opts).map(Content::Web)
            }
        };
        match content {
            Ok(mut c) => {
                if let (Content::Native(v), Some(g)) = (&mut c, self.gpu.as_ref()) {
                    let size = slot.window.inner_size();
                    v.resize(g, size.width, size.height);
                    v.render(g, Some(&Globals::zeroed_with(size.width, size.height)));
                }
                log::info!("{}: showing {} ({:?})", slot.key, w.id, w.kind);
                slot.content = c;
                slot.next_frame = Instant::now();
                // Re-apply pause state to the new content.
                let reason = slot.pause_reason.take();
                Self::set_slot_paused(slot, reason);
            }
            Err(e) => {
                log::error!("{}: {e:#}", w.id);
                slot.error = Some(format!("{e:#}"));
            }
        }
    }

    pub(crate) fn set_slot_paused(slot: &mut Slot, reason: Option<String>) {
        if let Content::Web(web) = &mut slot.content {
            web.set_paused(reason.is_some());
        }
        slot.pause_reason = reason;
    }
}
