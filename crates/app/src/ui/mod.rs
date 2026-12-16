//! The window: the desktop wallpaper behind it, the title strip, a floating
//! glass sidebar, the page on a frosted sheet, and the inspector.

mod inspector;
mod inspector_extra;
mod kit;
mod library;
mod modals;
mod monitors;
mod rows;
mod settings;
mod sidebar;
mod stores;
mod titlebar;

use paperengine_core::config::Config;
use rust_glass::prelude::*;

use crate::state::{Page, State};

pub const M: f32 = 12.0;
pub const SIDEBAR_W: f32 = 236.0;
pub const INSPECTOR_W: f32 = 356.0;
pub const SHEET_R: f32 = 14.0;
/// Corner radius of buttons, fields, menus and list rows.
pub const CONTROL_R: f32 = 7.0;
/// Height of the title strip.
pub const TOP: f32 = 44.0;

pub struct PaperApp {
    s: State,
    icon: Option<ImageId>,
    /// Backdrop crossfade: current and previous wallpaper id, start time.
    bd: (Option<String>, Option<String>, f64),
}

impl PaperApp {
    pub fn new() -> PaperApp {
        PaperApp { s: State::new(), icon: None, bd: (None, None, 0.0) }
    }

    /// For screenshots: show a page in a theme without saving anything.
    pub fn stage(&mut self, theme: paperengine_core::config::Theme, page: usize, selected: Option<&str>) {
        self.s.readonly = true;
        self.s.config.theme = theme;
        self.s.nav = page;
        self.s.selected = selected.map(str::to_string);
        self.s.settings_tab = std::env::var("PE_SHOT_TAB").ok().and_then(|t| t.parse().ok()).unwrap_or(0);
    }

    pub fn busy(&self) -> bool {
        self.s.jobs.busy() || self.s.images.loading()
    }

    fn apply_theme(ctx: &mut Context, c: &Config) {
        let glass = c.theme.is_glass();
        let mut t = ctx.theme.clone();
        t.dark = c.theme.is_dark();
        t.accent = kit::accent(c.accent);
        t.reduce_transparency = !glass;
        t.adaptive = glass;
        t.title_size = 26.0;
        t.control_radius = CONTROL_R;
        if t != ctx.theme {
            ctx.theme = t;
            ctx.request_repaint();
        }
    }

    /// What is on the desktop behind the window: the wallpaper of the monitor
    /// under the window's middle, and the screen rectangle it fills, in
    /// window points. Drawing it there makes the window look see-through.
    fn desktop(&self, screen: Rect) -> (Option<String>, Option<Rect>) {
        let s = &self.s;
        let Some((ox, oy, scale)) = crate::window::placement() else {
            let id = s.monitors.first().and_then(|m| s.shown_on(&m.id));
            return (id.or_else(|| Some("builtin:liquid-glass".into())), None);
        };
        let cx = ox + (screen.width() * scale * 0.5) as i32;
        let cy = oy + (screen.height() * scale * 0.5) as i32;
        let inside = |m: &&paperengine_core::monitors::MonitorInfo| {
            cx >= m.x && cx < m.x + m.width && cy >= m.y && cy < m.y + m.height
        };
        let Some(m) = s.monitors.iter().find(inside).or_else(|| s.monitors.iter().find(|m| m.primary)).or(s.monitors.first())
        else {
            return (Some("builtin:liquid-glass".into()), None);
        };
        let (mut x0, mut y0, mut x1, mut y1) = (m.x, m.y, m.x + m.width, m.y + m.height);
        if s.config.display_mode == paperengine_core::config::DisplayMode::Span {
            for o in &s.monitors {
                x0 = x0.min(o.x);
                y0 = y0.min(o.y);
                x1 = x1.max(o.x + o.width);
                y1 = y1.max(o.y + o.height);
            }
        }
        let to_pt = |x: i32, o: i32| (x - o) as f32 / scale;
        let area = Rect { min: vec2(to_pt(x0, ox), to_pt(y0, oy)), max: vec2(to_pt(x1, ox), to_pt(y1, oy)) };
        let id = s.shown_on(&m.id).or_else(|| Some("builtin:liquid-glass".into()));
        (id, Some(area))
    }

    /// Draws the window background and, on it, the sidebar and the sheet as
    /// matching surfaces: frosted wallpaper in the glass themes.
    fn background(&mut self, ctx: &mut Context, panels: [Rect; 2]) {
        let screen = ctx.screen;
        let theme = self.s.config.theme;
        let dark = theme.is_dark();
        if !theme.is_glass() {
            let (bg, sh) = if dark { (Color::gray(0.035), Color::gray(0.085)) } else { (Color::gray(0.90), Color::gray(0.975)) };
            let mut p = ctx.background();
            p.fill(screen.expand(64.0), 0.0, bg);
            for r in panels {
                p.shadow(r.translate(vec2(0.0, 3.0)), SHEET_R, 18.0, Color::black(if dark { 0.5 } else { 0.10 }));
                p.fill(r, SHEET_R, sh);
                p.stroke(r, SHEET_R, 1.0, if dark { Color::white(0.06) } else { Color::black(0.06) });
            }
            return;
        }
        if crate::window::see_through() {
            // The system's frosted desktop shows through everywhere the page
            // does not draw; the sheet only dims it for legible text.
            let (dim, edge) = if dark { (Color::black(0.28), Color::white(0.10)) } else { (Color::white(0.40), Color::white(0.60)) };
            let mut p = ctx.background();
            for r in panels {
                p.fill(r, SHEET_R, dim);
                p.stroke(r, SHEET_R, 1.0, edge);
            }
            return;
        }
        let (want, area) = self.desktop(screen);
        // Without a position the wallpaper simply covers the window.
        let area = area.unwrap_or(screen);
        if want != self.bd.0 && want.as_deref().is_some_and(|id| kit::thumb(&mut self.s, id).is_some()) {
            self.bd = (want, self.bd.0.take(), ctx.time);
        }
        let k = ((ctx.time - self.bd.2) / 0.5).clamp(0.0, 1.0) as f32;
        let k = k * k * (3.0 - 2.0 * k);
        if k < 1.0 {
            ctx.request_repaint();
        }
        let cur_id = self.bd.0.clone();
        let prev_id = if k < 1.0 { self.bd.1.clone() } else { None };
        let cur = cur_id.as_ref().and_then(|id| kit::thumb(&mut self.s, id));
        let prev = prev_id.as_ref().and_then(|id| kit::thumb(&mut self.s, id));
        let cur_blur = cur_id.as_ref().and_then(|id| self.s.images.blurred(ctx, id));
        let prev_blur = prev_id.as_ref().and_then(|id| self.s.images.blurred(ctx, id));
        let accent = ctx.theme.accent;
        // The part of the image, cover-fitted to the monitor, that lies under
        // `r` (window points).
        let uv_of = |size: Vec2, r: Rect| {
            let uv = kit::cover_uv(size, area.size());
            let f = |v: f32, lo: f32, len: f32| ((v - lo) / len).clamp(0.0, 1.0);
            let (fx0, fx1) = (f(r.min.x, area.min.x, area.width()), f(r.max.x, area.min.x, area.width()));
            let (fy0, fy1) = (f(r.min.y, area.min.y, area.height()), f(r.max.y, area.min.y, area.height()));
            Rect {
                min: vec2(uv.min.x + uv.width() * fx0, uv.min.y + uv.height() * fy0),
                max: vec2(uv.min.x + uv.width() * fx1, uv.min.y + uv.height() * fy1),
            }
        };
        let mut p = ctx.background();
        if cur.is_none() && prev.is_none() {
            p.gradient(screen, 0.0, accent.lerp(Color::INDIGO, 0.5), Color::hex(0x1B1030), vec2(0.4, 1.0));
        }
        let fade = if prev.is_some() { k } else { 1.0 };
        if let Some((img, size)) = prev {
            p.image(screen, 0.0, img, uv_of(size, screen), Color::WHITE);
        }
        if let Some((img, size)) = cur {
            p.image(screen, 0.0, img, uv_of(size, screen), Color::WHITE.alpha(fade));
        }
        // Title text stays readable over any wallpaper.
        let strip = Rect::from_min_size(screen.min, vec2(screen.width(), TOP + 18.0));
        let scrim = if dark { Color::black(0.38) } else { Color::white(0.50) };
        p.gradient(strip, 0.0, scrim, scrim.alpha(0.0), vec2(0.0, 1.0));
        // The page sits on frosted, dimmed wallpaper so text stays readable.
        // The frost is a pre-blurred copy, so it costs nothing per frame.
        let (dim, edge) = if dark { (Color::black(0.50), Color::white(0.10)) } else { (Color::white(0.62), Color::white(0.55)) };
        for r in panels {
            if let Some((img, size)) = prev_blur.filter(|_| prev.is_some()) {
                p.image(r, SHEET_R, img, uv_of(size, r), Color::WHITE);
            }
            if let Some((img, size)) = cur_blur {
                p.image(r, SHEET_R, img, uv_of(size, r), Color::WHITE.alpha(fade));
            }
            p.fill(r, SHEET_R, dim);
            p.stroke(r, SHEET_R, 1.0, edge);
        }
    }
}

impl App for PaperApp {
    fn setup(&mut self, ctx: &mut Context) {
        Self::apply_theme(ctx, &self.s.config);
        self.icon = Some(ctx.add_image(128, 128, crate::icon::rgba(128)));
    }

    fn update(&mut self, ctx: &mut Context, _: &FrameInfo) {
        // Keep the full look; stepping quality up and down reads as flicker.
        ctx.quality = Quality::Full;
        self.s.pump(ctx);
        Self::apply_theme(ctx, &self.s.config);
        let see_through = self.s.config.theme.is_glass() && crate::window::see_through();
        ctx.clear_color = if see_through { Color::TRANSPARENT } else { Color::gray(0.5) };
        let screen = ctx.screen;
        let page = self.s.page();
        let show_inspector = page == Page::Library && self.s.selected.as_ref().is_some_and(|id| self.s.wallpaper(id).is_some());
        let k = ctx.animate_bool(Id::new("inspector-open"), show_inspector, Tuning::SMOOTH);
        let inspector_w = (INSPECTOR_W + M) * k;
        crate::window::set_waker(ctx.waker());
        let side = Rect::from_min_size(vec2(M, TOP), vec2(SIDEBAR_W, screen.height() - TOP - M));
        let sheet = Rect { min: vec2(side.max.x + M, TOP), max: vec2(screen.max.x - M - inspector_w, screen.max.y - M) };
        self.background(ctx, [side, sheet]);
        titlebar::show(ctx, self.icon, self.s.config.theme.is_dark());

        sidebar::show(ctx, &mut self.s, side);
        let body = sheet.shrink2(vec2(26.0, 20.0));
        region(ctx, ("page", page as usize), body, |ui| match page {
            Page::Library => library::page(ui, &mut self.s),
            Page::Monitors => monitors::page(ui, &mut self.s),
            Page::Stores => stores::page(ui, &mut self.s),
            Page::Settings => settings::page(ui, &mut self.s),
        });
        if k > 0.01 {
            let r = Rect::from_min_size(vec2(screen.max.x - M - INSPECTOR_W * k.max(0.0), TOP), vec2(INSPECTOR_W, screen.height() - TOP - M));
            let r = r.translate(vec2(INSPECTOR_W * (1.0 - k) * 0.0, 0.0));
            inspector::inspector(ctx, &mut self.s, r, k);
        }
        modals::show(ctx, &mut self.s);
    }

    fn window_created(&mut self, window: &rust_glass::winit::window::Window) {
        crate::window::attach(window);
    }

    fn file_dropped(&mut self, _ctx: &mut Context, path: &std::path::Path) {
        self.s.import(path.to_path_buf());
    }
}
