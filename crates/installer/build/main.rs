//! Build script of the installer:
//! - packs the payload executables from `PE_PAYLOAD_DIR` into one zstd
//!   stream (`payload.bin`) that `src/payload.rs` embeds,
//! - rasterises `assets/icon.svg` into the exe icon and the window icon,
//! - compiles the Windows resources (icon, `asInvoker` manifest, version).

mod icon;
mod payload;

use std::path::{Path, PathBuf};

fn main() {
    let manifest_dir = PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let root = manifest_dir.join("..").join("..");
    let out = PathBuf::from(std::env::var_os("OUT_DIR").expect("OUT_DIR"));

    println!("cargo:rerun-if-changed=build");
    println!("cargo:rerun-if-changed=res");

    payload::pack(&root, &out);

    let svg = root.join("assets").join("icon.svg");
    println!("cargo:rerun-if-changed={}", svg.display());
    let ico = icon::render(&svg, &out);

    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        resources(&manifest_dir, &out, &ico);
    }
}

/// Forward slashes keep `rc.exe` from reading backslashes as escapes.
fn rc_path(p: &Path) -> String {
    p.display().to_string().replace('\\', "/")
}

fn resources(manifest_dir: &Path, out: &Path, ico: &Path) {
    let version = std::env::var("CARGO_PKG_VERSION").unwrap_or_else(|_| "0.0.0".into());
    let nums: Vec<u16> = version
        .split(['.', '-', '+'])
        .take(3)
        .map(|p| p.parse().unwrap_or(0))
        .chain(std::iter::repeat(0))
        .take(4)
        .collect();
    let comma = format!("{},{},{},{}", nums[0], nums[1], nums[2], nums[3]);
    let manifest = manifest_dir.join("res").join("installer.manifest");
    let rc = format!(
        r#"#pragma code_page(65001)
1 ICON "{ico}"
1 24 "{manifest}"
1 VERSIONINFO
FILEVERSION {comma}
PRODUCTVERSION {comma}
FILEOS 0x40004
FILETYPE 0x1
BEGIN
  BLOCK "StringFileInfo"
  BEGIN
    BLOCK "040704b0"
    BEGIN
      VALUE "CompanyName", "PaperEngine"
      VALUE "FileDescription", "PaperEngine Setup"
      VALUE "FileVersion", "{version}"
      VALUE "InternalName", "PaperEngine-Setup"
      VALUE "OriginalFilename", "PaperEngine-Setup.exe"
      VALUE "ProductName", "PaperEngine"
      VALUE "ProductVersion", "{version}"
    END
  END
  BLOCK "VarFileInfo"
  BEGIN
    VALUE "Translation", 0x0407, 1200
  END
END
"#,
        ico = rc_path(ico),
        manifest = rc_path(&manifest),
    );
    let rc_file = out.join("installer.rc");
    std::fs::write(&rc_file, rc).expect("write installer.rc");
    embed_resource::compile(&rc_file, embed_resource::NONE).manifest_required().expect("compile resources");
}
