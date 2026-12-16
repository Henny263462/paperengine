//! Minimal file logger (`%APPDATA%\PaperEngine\engine.log`).

use std::io::Write;
use std::sync::Mutex;

struct FileLogger {
    file: Mutex<std::fs::File>,
}

impl log::Log for FileLogger {
    fn enabled(&self, m: &log::Metadata) -> bool {
        m.level() <= log::Level::Info || m.target().starts_with("paperengine")
    }
    fn log(&self, r: &log::Record) {
        if !self.enabled(r.metadata()) {
            return;
        }
        // Silence chatty dependencies.
        let t = r.target();
        if r.level() > log::Level::Warn && !t.starts_with("paperengine") {
            return;
        }
        if let Ok(mut f) = self.file.lock() {
            let _ = writeln!(f, "[{}] {:5} {}: {}", paperengine_core::status::now_secs(), r.level(), t, r.args());
        }
    }
    fn flush(&self) {}
}

pub fn init() {
    let path = paperengine_core::paths::log_path("engine");
    // Keep the log small: truncate when > 2 MB.
    let too_big = std::fs::metadata(&path).map(|m| m.len() > 2 * 1024 * 1024).unwrap_or(false);
    let file = std::fs::OpenOptions::new().create(true).append(!too_big).write(true).truncate(too_big).open(&path);
    if let Ok(file) = file {
        let _ = log::set_boxed_logger(Box::new(FileLogger { file: Mutex::new(file) }));
        log::set_max_level(log::LevelFilter::Debug);
    }
}
