//! PaperEngine renderer daemon (`paperengine-engine.exe`).
//!
//! Runs in the tray, owns one window per monitor (or one spanning window)
//! parented behind the desktop icons, and renders wallpapers either natively
//! with wgpu (images, shaders) or through WebView2 (video, GIF, HTML, URL).
//! It follows `config.json` written by the UI and reports to `status.json`.

mod app;
mod audio;
mod control;
mod desktop;
mod gpu;
mod logger;
mod policy;
mod prepare;
mod render;
mod slots;
mod tray;
mod web;

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Instant, SystemTime};

use paperengine_core::config::Config;
use paperengine_core::monitors::{self, MonitorInfo};
use paperengine_core::{paths, util};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use winit::event_loop::EventLoop;
use winit::window::Window;

use crate::gpu::{Gpu, NativeView};
use crate::prepare::JobResult;
use crate::web::WebWallpaper;

type Rect = (i32, i32, i32, i32);

enum Content {
    Empty,
    Native(NativeView),
    Web(WebWallpaper),
}


struct Slot {
    key: String,
    rect: Rect,
    window: Arc<Window>,
    hwnd: isize,
    /// Wallpaper id + settings signature currently shown / being prepared.
    sig: String,
    wallpaper_id: Option<String>,
    seq: u64,
    content: Content,
    pause_reason: Option<String>,
    error: Option<String>,
    time: f32,
    speed: f32,
    next_frame: Instant,
    frames: u32,
    fps: f32,
    web_audio: Arc<AtomicBool>,
}

struct Engine {
    gpu: Option<Gpu>,
    desktop: Option<desktop::Desktop>,
    config: Config,
    config_mtime: Option<SystemTime>,
    monitors: Vec<MonitorInfo>,
    slots: Vec<Slot>,
    tray: Option<tray::Tray>,
    audio: Option<audio::AudioCapture>,
    audio_failed_at: Option<Instant>,
    spectrum: [f32; audio::BANDS * 2],
    level: f32,
    jobs_tx: Sender<JobResult>,
    jobs_rx: Receiver<JobResult>,
    seq: u64,
    next_poll: Instant,
    next_status: Instant,
    next_audio: Instant,
    next_audio_probe: Instant,
    last_tick: Instant,
    started: bool,
}

fn hwnd_of(window: &Window) -> isize {
    match window.window_handle().map(|h| h.as_raw()) {
        Ok(RawWindowHandle::Win32(h)) => h.hwnd.get(),
        _ => 0,
    }
}

impl Engine {
    fn new() -> Engine {
        let (jobs_tx, jobs_rx) = channel();
        let now = Instant::now();
        Engine {
            gpu: None,
            desktop: None,
            config: Config::load(),
            config_mtime: util::file_mtime(&paths::config_path()),
            monitors: monitors::enumerate(),
            slots: Vec::new(),
            tray: None,
            audio: None,
            audio_failed_at: None,
            spectrum: [0.0; audio::BANDS * 2],
            level: 0.0,
            jobs_tx,
            jobs_rx,
            seq: 0,
            next_poll: now,
            next_status: now,
            next_audio: now,
            next_audio_probe: now,
            last_tick: now,
            started: false,
        }
    }

    fn gpu(&mut self) -> anyhow::Result<&Gpu> {
        if self.gpu.is_none() {
            let g = Gpu::new()?;
            log::info!("GPU: {}", g.name);
            self.gpu = Some(g);
        }
        Ok(self.gpu.as_ref().unwrap())
    }
}

fn single_instance() -> bool {
    use windows::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError};
    use windows::Win32::System::Threading::CreateMutexW;
    unsafe {
        let name = util::wide("Local\\PaperEngineEngine");
        let h = CreateMutexW(None, true, windows::core::PCWSTR(name.as_ptr()));
        // Leak the handle on purpose: it lives as long as the process.
        h.is_ok() && GetLastError() != ERROR_ALREADY_EXISTS
    }
}

pub fn run() -> anyhow::Result<()> {
    logger::init();
    std::panic::set_hook(Box::new(|info| log::error!("panic: {info}")));
    if !single_instance() {
        log::info!("engine already running");
        return Ok(());
    }
    log::info!("engine starting (pid {})", std::process::id());
    let _ = PathBuf::new();
    let event_loop = EventLoop::new()?;
    let mut engine = Engine::new();
    event_loop.run_app(&mut engine)?;
    Ok(())
}
