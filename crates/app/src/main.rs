#![windows_subsystem = "windows"]

mod icon;
mod images;
mod jobs;
mod logger;
mod preview;
mod state;
mod stores;
mod ui;
mod wake;
mod window;

/// See-through window with the system's frosted backdrop (glass themes).
/// `PE_OPAQUE=1` turns it off.
pub static TRANSPARENT: std::sync::LazyLock<bool> =
    std::sync::LazyLock::new(|| !std::env::var_os("PE_OPAQUE").is_some_and(|v| v != "0"));

use rust_glass::{Options, WindowIcon};

fn shots(dir: &std::path::Path) -> Result<(), String> {
    use paperengine_core::config::Theme;
    use rust_glass::App;
    let _ = std::fs::create_dir_all(dir);
    let (w, h) = (1360u32, 860u32);
    let mut app = ui::PaperApp::new();
    let mut hl = rust_glass::headless::Headless::new(w, h, 1.0)?;
    app.stage(Theme::GlassDark, 0, None);
    app.setup(&mut hl.ctx);
    for _ in 0..200 {
        hl.step(&mut app, 1.0 / 60.0, &[]);
        std::thread::sleep(std::time::Duration::from_millis(30));
        if !app.busy() && hl.ctx.frame > 30 {
            break;
        }
    }
    let sel = std::env::var("PE_SHOT_SELECT").ok();
    let pages: Vec<usize> = std::env::var("PE_SHOT_PAGES").ok().map(|v| v.split(',').filter_map(|x| x.parse().ok()).collect()).unwrap_or_else(|| (0..4).collect());
    let themes: Vec<Theme> = match std::env::var("PE_SHOT_THEMES").ok().as_deref() {
        Some("all") => vec![Theme::GlassDark, Theme::GlassLight, Theme::MatteBlack, Theme::MatteWhite],
        _ => vec![Theme::GlassDark],
    };
    for t in themes {
        for &p in &pages {
            app.stage(t, p, if p == 0 { sel.as_deref() } else { None });
            for _ in 0..20 {
                hl.step(&mut app, 1.0 / 60.0, &[]);
                std::thread::sleep(std::time::Duration::from_millis(15));
            }
            // `PE_SHOT_CLICK=x,y` clicks there first, e.g. to open a menu.
            if let Some((x, y)) = std::env::var("PE_SHOT_CLICK").ok().and_then(|v| {
                let (x, y) = v.split_once(',')?;
                Some((x.parse::<f32>().ok()?, y.parse::<f32>().ok()?))
            }) {
                use rust_glass::input::Event;
                let at = rust_glass::vec2(x, y);
                hl.step(&mut app, 1.0 / 60.0, &[Event::PointerMoved(at), Event::PointerDown]);
                hl.step(&mut app, 1.0 / 60.0, &[Event::PointerUp]);
                for _ in 0..40 {
                    hl.step(&mut app, 1.0 / 60.0, &[]);
                }
            }
            hl.settle(&mut app, 2.0);
            let img = image::RgbaImage::from_raw(w, h, hl.pixels()).ok_or("pixels")?;
            let name = dir.join(format!("{t:?}-{p}.png"));
            img.save(&name).map_err(|e| e.to_string())?;
            println!("{}", name.display());
        }
    }
    Ok(())
}

/// Moves the pointer over the window headlessly and reports pixels that
/// flash for a single frame (A -> B -> A), which shows as flicker.
fn flicker(dir: &std::path::Path) -> Result<(), String> {
    use paperengine_core::config::Theme;
    use rust_glass::App;
    use rust_glass::input::Event;
    let _ = std::fs::create_dir_all(dir);
    let (w, h) = (1360u32, 860u32);
    let mut app = ui::PaperApp::new();
    let mut hl = rust_glass::headless::Headless::new(w, h, 1.0)?;
    if std::env::var_os("PE_FULL").is_some() {
        hl.set_full_redraw(true);
    }
    let page: usize = std::env::var("PE_SHOT_PAGES").ok().and_then(|v| v.parse().ok()).unwrap_or(0);
    app.stage(Theme::GlassDark, page, std::env::var("PE_SHOT_SELECT").ok().as_deref());
    app.setup(&mut hl.ctx);
    for _ in 0..200 {
        hl.step(&mut app, 1.0 / 60.0, &[]);
        std::thread::sleep(std::time::Duration::from_millis(30));
        if !app.busy() && hl.ctx.frame > 30 {
            break;
        }
    }
    hl.settle(&mut app, 2.0);
    let mut frames: Vec<Vec<u8>> = Vec::new();
    let n = 240;
    let mut worst = 0usize;
    for i in 0..n {
        let t = i as f32 / n as f32;
        let x = 40.0 + t * (w as f32 - 80.0);
        let y = 140.0 + (t * 25.0).sin().abs() * 600.0;
        hl.step(&mut app, 1.0 / 60.0, &[Event::PointerMoved(rust_glass::vec2(x, y))]);
        frames.push(hl.pixels());
        if frames.len() >= 3 {
            let (a, b, c) = (&frames[frames.len() - 3], &frames[frames.len() - 2], &frames[frames.len() - 1]);
            let mut count = 0usize;
            let (mut x0, mut y0, mut x1, mut y1) = (u32::MAX, u32::MAX, 0, 0);
            for px in 0..(w * h) as usize {
                let k = px * 4;
                let d = |p: &[u8], q: &[u8]| (0..3).map(|j| (p[k + j] as i32 - q[k + j] as i32).abs()).max().unwrap();
                if d(a, b) > 24 && d(b, c) > 24 && d(a, c) < 8 {
                    count += 1;
                    let (px_x, px_y) = (px as u32 % w, px as u32 / w);
                    x0 = x0.min(px_x);
                    y0 = y0.min(px_y);
                    x1 = x1.max(px_x);
                    y1 = y1.max(px_y);
                }
            }
            if count > 50 {
                println!("frame {}: {count} px flash in ({x0},{y0})-({x1},{y1}), pointer ({x:.0},{y:.0})", i - 1);
                if count > worst {
                    worst = count;
                    for (j, f) in frames[frames.len() - 3..].iter().enumerate() {
                        let img = image::RgbaImage::from_raw(w, h, f.clone()).ok_or("pixels")?;
                        img.save(dir.join(format!("flash-{j}.png"))).map_err(|e| e.to_string())?;
                    }
                }
            }
            frames.remove(0);
        }
    }
    println!("done, worst {worst}");
    Ok(())
}

fn main() {
    // rust-glass picks Vulkan first. On Intel Arc the Vulkan swapchain makes
    // the whole window blink when frames come in bursts (mouse moves), so
    // use DirectX 12 like the engine does. WGPU_BACKEND still overrides it.
    if std::env::var_os("WGPU_BACKEND").is_none() {
        // SAFETY: set before any other thread starts.
        unsafe { std::env::set_var("WGPU_BACKEND", "dx12") };
    }
    // A see-through window needs a DirectComposition swap chain.
    if *TRANSPARENT && std::env::var_os("WGPU_DX12_PRESENTATION_SYSTEM").is_none() {
        // SAFETY: set before any other thread starts.
        unsafe { std::env::set_var("WGPU_DX12_PRESENTATION_SYSTEM", "visual") };
    }
    logger::init();
    let args: Vec<String> = std::env::args().collect();
    if let Some(i) = args.iter().position(|a| a == "--flicker") {
        let dir = std::path::PathBuf::from(args.get(i + 1).cloned().unwrap_or_else(|| "flicker".into()));
        if let Err(e) = flicker(&dir) {
            eprintln!("{e}");
        }
        return;
    }
    if let Some(i) = args.iter().position(|a| a == "--shots") {
        let dir = std::path::PathBuf::from(args.get(i + 1).cloned().unwrap_or_else(|| "shots".into()));
        if let Err(e) = shots(&dir) {
            eprintln!("{e}");
        }
        return;
    }
    let options = Options {
        title: "PaperEngine".into(),
        size: (1360.0, 860.0),
        min_size: (1060.0, 660.0),
        icon: Some(WindowIcon { width: 256, height: 256, rgba: icon::rgba(256) }),
        title_bar_follows_theme: true,
        transparent: *TRANSPARENT,
        ..Default::default()
    };
    if let Err(e) = rust_glass::run(options, ui::PaperApp::new()) {
        let _ = rfd::MessageDialog::new()
            .set_title("PaperEngine")
            .set_description(format!("Die Oberfläche konnte nicht starten:\n{e}"))
            .set_level(rfd::MessageLevel::Error)
            .show();
    }
}
