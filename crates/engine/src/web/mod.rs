//! WebView2 host (via wry) for video, GIF, HTML and URL wallpapers.
//!
//! Local files are served through the custom protocol `pe`
//! (`http://pe.localhost/...` on Windows) with range support for video and
//! an optional Content-Security-Policy that keeps web wallpapers offline.
//! A small init script provides the Wallpaper Engine / Lively JS APIs
//! (user properties, pause, audio listener).

mod page;
mod protocol;

use paperengine_core::config::FitMode;
use paperengine_core::model::{Wallpaper, WallpaperKind};
use winit::window::Window;
use wry::{NewWindowResponse, WebContext, WebView, WebViewBuilder};

use self::page::{init_script, player_html};
use self::protocol::{percent_encode_path, respond};

pub const ORIGIN: &str = "http://pe.localhost";
const PLAYER_PATH: &str = "/__pe/player.html";

pub struct WebOptions {
    pub fit: FitMode,
    pub muted: bool,
    pub volume: f32,
    pub speed: f32,
    pub sandbox: bool,
    pub fps: u32,
    /// Wallpaper Engine properties as `{ key: { value } }` JSON.
    pub properties: serde_json::Value,
}

pub struct WebWallpaper {
    pub webview: WebView,
    _context: Box<WebContext>,
    paused: bool,
}

impl WebWallpaper {
    pub fn new(window: &Window, w: &Wallpaper, o: WebOptions) -> anyhow::Result<WebWallpaper> {
        let data_dir = paperengine_core::paths::cache_dir().join("webview2");
        let mut context = Box::new(WebContext::new(Some(data_dir)));
        let is_url = w.kind == WallpaperKind::Url;
        let sandbox = o.sandbox && !is_url;
        let root = w.root.clone();
        let player = player_html(w.kind, &w.entry, &o);
        let url = match w.kind {
            WallpaperKind::Url => w.entry.clone(),
            WallpaperKind::Web => format!("{ORIGIN}/{}", percent_encode_path(&w.entry.replace('\\', "/"))),
            _ => format!("{ORIGIN}{PLAYER_PATH}"),
        };
        let size = window.inner_size();
        let builder = WebViewBuilder::new_with_web_context(&mut context)
            .with_url(url)
            .with_bounds(wry::Rect {
                position: wry::dpi::PhysicalPosition::new(0, 0).into(),
                size: wry::dpi::PhysicalSize::new(size.width, size.height).into(),
            })
            .with_background_color((0, 0, 0, 255))
            .with_autoplay(true)
            .with_devtools(false)
            .with_hotkeys_zoom(false)
            .with_clipboard(false)
            .with_focused(false)
            .with_initialization_script(init_script(&o))
            .with_asynchronous_custom_protocol("pe".into(), move |_id, req, responder| {
                let root = root.clone();
                let player = player.clone();
                std::thread::spawn(move || responder.respond(respond(&root, &player, sandbox, &req)));
            })
            .with_navigation_handler(move |url| {
                is_url || url.starts_with(ORIGIN) || url.starts_with("about:") || url.starts_with("data:") || url.starts_with("blob:")
            })
            .with_new_window_req_handler(|_, _| NewWindowResponse::Deny)
            .with_download_started_handler(|_, _| false);
        let webview = builder.build_as_child(window)?;
        Ok(WebWallpaper { webview, _context: context, paused: false })
    }

    pub fn resize(&self, w: u32, h: u32) {
        let _ = self.webview.set_bounds(wry::Rect {
            position: wry::dpi::PhysicalPosition::new(0, 0).into(),
            size: wry::dpi::PhysicalSize::new(w, h).into(),
        });
    }

    pub fn set_paused(&mut self, paused: bool) {
        if self.paused != paused {
            self.paused = paused;
            let _ = self.webview.evaluate_script(&format!("window.__pe_setPaused && window.__pe_setPaused({paused})"));
        }
    }

    /// Ask the page whether it registered an audio listener.
    pub fn poll_wants_audio(&mut self, flag: std::sync::Arc<std::sync::atomic::AtomicBool>) {
        let _ = self.webview.evaluate_script_with_callback("!!window.__pe_wantsAudio || typeof window.livelyAudioListener === 'function'", move |r| {
            flag.store(r.trim() == "true", std::sync::atomic::Ordering::Relaxed);
        });
    }

    /// Push 128 spectrum values (64 left + 64 right), Wallpaper Engine style.
    pub fn push_audio(&self, spectrum: &[f32]) {
        let mut js = String::with_capacity(1200);
        js.push_str("window.__pe_audio&&window.__pe_audio([");
        for (i, v) in spectrum.iter().enumerate() {
            if i > 0 {
                js.push(',');
            }
            js.push_str(&format!("{:.3}", v));
        }
        js.push_str("])");
        let _ = self.webview.evaluate_script(&js);
    }
}
