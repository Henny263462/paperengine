//! Command line. Switches are case-insensitive and may start with `/`, `-`
//! or `--`, so `/S`, `-s` and `--silent` are the same.

#[derive(Debug, Default, Clone)]
pub struct Args {
    pub silent: bool,
    pub uninstall: bool,
    pub no_desktop: bool,
    pub no_autostart: bool,
    pub launch: bool,
    /// Silent uninstall: also delete the user data.
    pub purge: bool,
    /// Development: render the pages to PNGs in this folder.
    #[allow(dead_code)]
    pub shots: Option<std::path::PathBuf>,
}

pub fn parse() -> Args {
    let mut a = Args::default();
    let mut it = std::env::args().skip(1);
    while let Some(arg) = it.next() {
        let key = arg.trim_start_matches(['/', '-']).to_ascii_lowercase();
        match key.as_str() {
            "s" | "silent" | "quiet" => a.silent = true,
            "uninstall" => a.uninstall = true,
            "nodesktop" | "no-desktop" => a.no_desktop = true,
            "noautostart" | "no-autostart" => a.no_autostart = true,
            "launch" => a.launch = true,
            "purge" => a.purge = true,
            "shots" => a.shots = it.next().map(Into::into),
            _ => crate::log::info(&format!("ignoring unknown argument {arg:?}")),
        }
    }
    a
}
