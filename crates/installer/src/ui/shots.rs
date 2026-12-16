//! Development: renders every page headlessly to PNG (`--shots <dir>`,
//! needs `--features shots`). Nothing is installed.

use std::path::Path;

use rust_glass::App;

use super::{Mode, Page, SIZE, SetupApp};
use crate::target::{Existing, Target};
use crate::task::Reporter;

/// Name, mode, page, existing install, job result.
type Case = (&'static str, Mode, Page, bool, Option<Result<(), String>>);

fn target(existing: bool) -> Target {
    let mut t = crate::target::resolve();
    t.existing = existing.then(|| Existing { version: "0.0.9".into(), desktop: true, autostart: true });
    t
}

fn save(path: &Path, w: u32, h: u32, rgba: &[u8]) -> Result<(), String> {
    let file = std::fs::File::create(path).map_err(|e| e.to_string())?;
    let mut enc = png::Encoder::new(std::io::BufWriter::new(file), w, h);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    let mut wr = enc.write_header().map_err(|e| e.to_string())?;
    wr.write_image_data(rgba).map_err(|e| e.to_string())
}

pub fn render(dir: &Path) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let scale = 1.5;
    let (w, h) = ((SIZE.0 * scale) as u32, (SIZE.1 * scale) as u32);
    let mut hl = rust_glass::headless::Headless::new(w, h, scale)?;
    let cases: [Case; 8] = [
        ("1-welcome", Mode::Install, Page::Welcome, false, None),
        ("2-upgrade", Mode::Install, Page::Welcome, true, None),
        ("3-working", Mode::Install, Page::Working, false, None),
        ("4-done", Mode::Install, Page::Done, false, Some(Ok(()))),
        ("5-failed", Mode::Install, Page::Done, false, Some(Err("C:\\…\\paperengine.exe ist in Benutzung und kann nicht ersetzt werden.".into()))),
        ("6-uninstall", Mode::Uninstall, Page::Welcome, true, None),
        ("7-removing", Mode::Uninstall, Page::Working, true, None),
        ("8-removed", Mode::Uninstall, Page::Done, true, Some(Ok(()))),
    ];
    for dark in [false, true] {
        for (name, mode, page, existing, done) in &cases {
            let mut app = SetupApp::new(*mode, target(*existing));
            app.dark = dark;
            app.page = *page;
            if *page != Page::Welcome {
                let rep = Reporter::silent();
                rep.step(0.62, if *mode == Mode::Install { "Dateien werden kopiert …" } else { "Programmdateien werden entfernt …" });
                if let Some(d) = done {
                    rep.finish(d.clone());
                }
                app.job = Some(rep);
            }
            app.setup(&mut hl.ctx);
            for _ in 0..30 {
                hl.step(&mut app, 1.0 / 60.0, &[]);
            }
            hl.settle(&mut app, 2.0);
            let file = dir.join(format!("{name}-{}.png", if dark { "dark" } else { "light" }));
            save(&file, w, h, &hl.pixels())?;
            println!("{}", file.display());
        }
    }
    Ok(())
}
