//! PaperEngine Setup: a per-user installer that carries the UI and the
//! engine executables. The same exe, copied into the install folder as
//! `uninstall.exe`, removes PaperEngine again with `--uninstall`.
//!
//! Command line:
//! - `/S`: silent, no window. Exit code 0 on success.
//! - `/NoDesktop`, `/NoAutostart`: skip the desktop shortcut or autostart.
//! - `/Launch`: start PaperEngine after a silent install.
//! - `--uninstall`: remove PaperEngine (with `/S` silently, keeping the
//!   user data unless `--purge` is given).
//!
//! Hidden test overrides: `PE_INSTALL_DIR`, `PE_DATA_DIR`, `PE_SHORTCUT_DIR`.

#![windows_subsystem = "windows"]

mod args;
mod icon;
mod install;
mod log;
mod payload;
mod procs;
mod reg;
mod shortcut;
mod target;
mod task;
mod ui;
mod uninstall;
mod win;

use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};

/// Exit code of the process, set by whichever flow ran.
pub static EXIT: AtomicI32 = AtomicI32::new(0);
/// Set by an uninstall that ran from inside the install folder: the exe
/// deletes itself through a delayed `cmd` once the process ends.
pub static SELF_DELETE: AtomicBool = AtomicBool::new(false);

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

fn main() {
    let args = args::parse();
    log::info(&format!("PaperEngine Setup {VERSION}, args: {:?}", std::env::args().skip(1).collect::<Vec<_>>()));

    #[cfg(feature = "shots")]
    if let Some(dir) = &args.shots {
        if let Err(e) = ui::shots::render(dir) {
            log::info(&format!("shots failed: {e}"));
            EXIT.store(1, Ordering::SeqCst);
        }
        std::process::exit(EXIT.load(Ordering::SeqCst));
    }

    let target = target::resolve();
    log::info(&format!("install dir {}, data dir {}", target.dir.display(), target.data_dir.display()));

    if args.silent {
        let result = if args.uninstall {
            uninstall::run(&target, !args.purge, &task::Reporter::silent())
        } else {
            // Upgrades keep the user's earlier choices; the switches only turn things off.
            let d = install::Choices::defaults(&target);
            let choices = install::Choices { desktop: d.desktop && !args.no_desktop, autostart: d.autostart && !args.no_autostart };
            install::run(&target, &choices, &task::Reporter::silent())
        };
        match result {
            Ok(()) => {
                if args.launch && !args.uninstall {
                    install::launch(&target);
                }
            }
            Err(e) => {
                log::info(&format!("failed: {e}"));
                EXIT.store(1, Ordering::SeqCst);
            }
        }
    } else {
        ui::run(&args, target);
    }

    if SELF_DELETE.load(Ordering::SeqCst) {
        uninstall::delete_self_later();
    }
    std::process::exit(EXIT.load(Ordering::SeqCst));
}
