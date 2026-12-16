//! AMSI: hands HTML/JS content to the Windows Antimalware Scan Interface.

use std::sync::OnceLock;

use crate::util;

struct Amsi {
    ctx: windows::Win32::System::Antimalware::HAMSICONTEXT,
}

unsafe impl Send for Amsi {}
unsafe impl Sync for Amsi {}

fn amsi() -> Option<&'static Amsi> {
    static AMSI: OnceLock<Option<Amsi>> = OnceLock::new();
    AMSI.get_or_init(|| unsafe {
        use windows::Win32::System::Antimalware::AmsiInitialize;
        let name = util::wide("PaperEngine");
        AmsiInitialize(windows::core::PCWSTR(name.as_ptr())).ok().map(|ctx| Amsi { ctx })
    })
    .as_ref()
}

/// Returns Ok(true) if AMSI flags the content.
pub(super) fn amsi_scan(content: &[u8], name: &str) -> Result<bool, String> {
    use windows::Win32::System::Antimalware::AmsiScanBuffer;
    let Some(a) = amsi() else { return Err("AMSI nicht initialisiert".into()) };
    let wname = util::wide(name);
    let r = unsafe {
        AmsiScanBuffer(a.ctx, content.as_ptr() as *const _, content.len() as u32, windows::core::PCWSTR(wname.as_ptr()), None)
    }
    .map_err(|e| e.message().to_string())?;
    // AMSI_RESULT_DETECTED = 32768; 0x4000..0x4FFF = blocked by admin.
    Ok(r.0 >= 32768 || (0x4000..=0x4FFF).contains(&r.0))
}
