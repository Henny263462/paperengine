//! Minimal file logger: warnings and errors go to `ui.log` in the data folder.

use std::io::Write;
use std::sync::Mutex;

struct FileLog(Mutex<std::fs::File>);

impl log::Log for FileLog {
    fn enabled(&self, m: &log::Metadata) -> bool {
        m.level() <= log::Level::Warn && !m.target().starts_with("naga")
    }
    fn log(&self, r: &log::Record) {
        if self.enabled(r.metadata()) {
            if let Ok(mut f) = self.0.lock() {
                let t = paperengine_core::status::now_secs();
                let _ = writeln!(f, "{t} {} {}: {}", r.level(), r.target(), r.args());
            }
        }
    }
    fn flush(&self) {}
}

pub fn init() {
    let path = paperengine_core::paths::log_path("ui");
    if let Ok(f) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
        if log::set_boxed_logger(Box::new(FileLog(Mutex::new(f)))).is_ok() {
            log::set_max_level(log::LevelFilter::Warn);
        }
    }
}
