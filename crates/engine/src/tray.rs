//! Tray icon with a small menu.

use tray_icon::menu::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, MouseButton, TrayIcon, TrayIconBuilder, TrayIconEvent};

pub enum TrayAction {
    OpenUi,
    TogglePause,
    Quit,
}

pub struct Tray {
    _icon: TrayIcon,
    open: MenuItem,
    pause: CheckMenuItem,
    quit: MenuItem,
}

/// Rounded square with a blue→pink gradient and a white "P" (drawn in code).
pub fn icon_rgba(size: u32) -> Vec<u8> {
    let mut px = vec![0u8; (size * size * 4) as usize];
    let s = size as f32;
    let r = s * 0.24;
    for y in 0..size {
        for x in 0..size {
            let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
            // rounded-rect coverage
            let dx = (fx - s / 2.0).abs() - (s / 2.0 - r);
            let dy = (fy - s / 2.0).abs() - (s / 2.0 - r);
            let d = (dx.max(0.0).powi(2) + dy.max(0.0).powi(2)).sqrt() - r + dx.max(dy).min(0.0);
            let a = (0.5 - d).clamp(0.0, 1.0);
            let t = (fx + fy) / (2.0 * s);
            let (mut cr, mut cg, mut cb) = (90.0 + 165.0 * t, 120.0 - 10.0 * t, 255.0 - 55.0 * t);
            // letter P: stem + bowl
            let u = fx / s;
            let v = fy / s;
            let stem = (0.30..0.42).contains(&u) && (0.22..0.80).contains(&v);
            let bd = ((u - 0.50).powi(2) + (v - 0.40).powi(2)).sqrt();
            let bowl = u > 0.36 && bd < 0.19 && bd > 0.08;
            if stem || bowl {
                cr = 255.0;
                cg = 255.0;
                cb = 255.0;
            }
            let i = ((y * size + x) * 4) as usize;
            px[i] = cr as u8;
            px[i + 1] = cg as u8;
            px[i + 2] = cb as u8;
            px[i + 3] = (a * 255.0) as u8;
        }
    }
    px
}

impl Tray {
    pub fn new(paused: bool) -> anyhow::Result<Tray> {
        let open = MenuItem::new("PaperEngine öffnen", true, None);
        let pause = CheckMenuItem::new("Pausieren", true, paused, None);
        let quit = MenuItem::new("Engine beenden", true, None);
        let menu = Menu::new();
        menu.append_items(&[&open, &PredefinedMenuItem::separator(), &pause, &PredefinedMenuItem::separator(), &quit])?;
        let icon = Icon::from_rgba(icon_rgba(32), 32, 32)?;
        let tray = TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_tooltip("PaperEngine")
            .with_icon(icon)
            .with_menu_on_left_click(false)
            .build()?;
        Ok(Tray { _icon: tray, open, pause, quit })
    }

    pub fn set_paused(&self, paused: bool) {
        self.pause.set_checked(paused);
    }

    pub fn poll(&self) -> Vec<TrayAction> {
        let mut out = Vec::new();
        while let Ok(e) = MenuEvent::receiver().try_recv() {
            if e.id == *self.open.id() {
                out.push(TrayAction::OpenUi);
            } else if e.id == *self.pause.id() {
                out.push(TrayAction::TogglePause);
            } else if e.id == *self.quit.id() {
                out.push(TrayAction::Quit);
            }
        }
        while let Ok(e) = TrayIconEvent::receiver().try_recv() {
            if let TrayIconEvent::DoubleClick { button: MouseButton::Left, .. } | TrayIconEvent::Click { button: MouseButton::Left, button_state: tray_icon::MouseButtonState::Up, .. } = e {
                out.push(TrayAction::OpenUi);
            }
        }
        out
    }
}
