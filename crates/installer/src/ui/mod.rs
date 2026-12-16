//! The setup window: a small fixed-size window with a header, the page and
//! a footer with the buttons.

mod kit;
mod pages;
mod widgets;
#[cfg(feature = "shots")]
pub mod shots;

use std::sync::atomic::{AtomicBool, Ordering};

use rust_glass::prelude::*;
use rust_glass::{WindowIcon, winit};

use crate::args::Args;
use crate::install::Choices;
use crate::target::Target;
use crate::task::Reporter;
use crate::{EXIT, icon, log};

/// Set when this process chose the wgpu backend itself, so a launched
/// PaperEngine makes its own choice again.
pub static OWN_BACKEND: AtomicBool = AtomicBool::new(false);

pub const SIZE: (f32, f32) = (540.0, 400.0);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Install,
    Uninstall,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Welcome,
    Working,
    Done,
}

pub struct SetupApp {
    pub mode: Mode,
    pub page: Page,
    pub target: Target,
    pub choices: Choices,
    pub keep_data: bool,
    pub launch: bool,
    pub job: Option<Reporter>,
    pub icon: Option<ImageId>,
    pub dark: bool,
}

impl SetupApp {
    pub fn new(mode: Mode, target: Target) -> SetupApp {
        let choices = Choices::defaults(&target);
        SetupApp { mode, page: Page::Welcome, target, choices, keep_data: true, launch: true, job: None, icon: None, dark: system_dark() }
    }

    fn running(&self) -> bool {
        self.job.as_ref().is_some_and(|j| j.snapshot().done.is_none())
    }

    /// Starts the install or uninstall on a worker thread.
    pub fn start(&mut self, ctx: &mut Context) {
        let rep = Reporter::new(ctx.waker());
        let target = self.target.clone();
        match self.mode {
            Mode::Install => {
                let choices = self.choices;
                rep.spawn(move |r| crate::install::run(&target, &choices, r));
            }
            Mode::Uninstall => {
                let keep = self.keep_data;
                rep.spawn(move |r| crate::uninstall::run(&target, keep, r));
            }
        }
        self.job = Some(rep);
        self.page = Page::Working;
    }
}

/// Windows' "dark mode for apps" setting.
fn system_dark() -> bool {
    let key = r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";
    // Stored as a DWORD; the string reader cannot read it, so ask the API directly.
    use windows::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};
    let (k, v) = (crate::win::wide(key), crate::win::wide("AppsUseLightTheme"));
    let mut data = 1u32;
    let mut len = 4u32;
    // SAFETY: the out buffer is a u32 of the size given.
    let ok = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            windows::core::PCWSTR(k.as_ptr()),
            windows::core::PCWSTR(v.as_ptr()),
            RRF_RT_REG_DWORD,
            None,
            Some(&mut data as *mut u32 as *mut _),
            Some(&mut len),
        )
    }
    .is_ok();
    ok && data == 0
}

impl App for SetupApp {
    fn setup(&mut self, ctx: &mut Context) {
        let t = &mut ctx.theme;
        t.dark = self.dark;
        t.accent = kit::ACCENT;
        t.adaptive = false;
        t.reduce_transparency = true;
        t.control_radius = 6.0;
        let (size, rgba) = icon::at_least(kit::ICON * ctx.pixels_per_point);
        self.icon = Some(ctx.add_image(size, size, rgba.to_vec()));
    }

    fn update(&mut self, ctx: &mut Context, _: &FrameInfo) {
        if self.page == Page::Working
            && let Some(done) = self.job.as_ref().and_then(|j| j.snapshot().done)
        {
            EXIT.store(if done.is_ok() { 0 } else { 1 }, Ordering::SeqCst);
            self.page = Page::Done;
            ctx.request_relayout();
        }
        pages::show(self, ctx);
    }

    fn close_requested(&mut self, _ctx: &mut Context) -> bool {
        if self.running() {
            return false;
        }
        if self.page == Page::Welcome {
            EXIT.store(2, Ordering::SeqCst);
        }
        true
    }

    fn window_created(&mut self, window: &winit::window::Window) {
        window.set_resizable(false);
        window.set_enabled_buttons(winit::window::WindowButtons::CLOSE | winit::window::WindowButtons::MINIMIZE);
    }
}

pub fn run(args: &Args, target: Target) {
    // As in the app: DirectX 12 unless the user picked a backend.
    if std::env::var_os("WGPU_BACKEND").is_none() {
        // SAFETY: no other threads run yet.
        unsafe { std::env::set_var("WGPU_BACKEND", "dx12") };
        OWN_BACKEND.store(true, Ordering::SeqCst);
    }
    let mode = if args.uninstall { Mode::Uninstall } else { Mode::Install };
    let title = match mode {
        Mode::Install => "PaperEngine Setup",
        Mode::Uninstall => "PaperEngine entfernen",
    };
    let (px, rgba) = icon::at_least(64.0);
    let options = Options {
        title: title.into(),
        size: SIZE,
        min_size: SIZE,
        icon: Some(WindowIcon { width: px, height: px, rgba: rgba.to_vec() }),
        title_bar_follows_theme: true,
        ..Default::default()
    };
    let app = SetupApp::new(mode, target.clone());
    if let Err(e) = rust_glass::run(options, app) {
        log::info(&format!("window failed: {e}"));
        fallback(mode, &target);
    }
}

/// Without a working window (no GPU driver, remote session): ask with
/// message boxes and run the same steps.
fn fallback(mode: Mode, target: &Target) {
    use windows::Win32::UI::WindowsAndMessaging::{IDYES, MB_ICONINFORMATION, MB_YESNO, MessageBoxW};
    let ask = |text: &str| {
        let (t, c) = (crate::win::wide(text), crate::win::wide("PaperEngine Setup"));
        // SAFETY: valid NUL-terminated strings.
        unsafe { MessageBoxW(None, windows::core::PCWSTR(t.as_ptr()), windows::core::PCWSTR(c.as_ptr()), MB_YESNO | MB_ICONINFORMATION) == IDYES }
    };
    let result = match mode {
        Mode::Install => {
            if !ask("Das Setup-Fenster kann nicht angezeigt werden.\n\nPaperEngine jetzt installieren?") {
                EXIT.store(2, Ordering::SeqCst);
                return;
            }
            crate::install::run(target, &Choices::defaults(target), &Reporter::silent())
        }
        Mode::Uninstall => {
            if !ask("PaperEngine entfernen?") {
                EXIT.store(2, Ordering::SeqCst);
                return;
            }
            let keep = ask("Eigene Daten (Bibliothek und Einstellungen) behalten?");
            crate::uninstall::run(target, keep, &Reporter::silent())
        }
    };
    let text = match &result {
        Ok(()) if mode == Mode::Install => "PaperEngine wurde installiert.".to_string(),
        Ok(()) => "PaperEngine wurde entfernt.".to_string(),
        Err(e) => format!("Fehlgeschlagen:\n{e}"),
    };
    EXIT.store(if result.is_ok() { 0 } else { 1 }, Ordering::SeqCst);
    let (t, c) = (crate::win::wide(&text), crate::win::wide("PaperEngine Setup"));
    // SAFETY: valid NUL-terminated strings.
    unsafe {
        MessageBoxW(None, windows::core::PCWSTR(t.as_ptr()), windows::core::PCWSTR(c.as_ptr()), MB_ICONINFORMATION);
    }
}
