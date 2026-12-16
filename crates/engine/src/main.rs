#![windows_subsystem = "windows"]
fn main() {
    if let Err(e) = paperengine_engine::run() {
        log::error!("engine failed: {e:?}");
    }
}
