//! A card the layer cannot run on (no mesh shaders at shader model 6.6, or
//! no D3D12 enhanced barriers: AMD RX 5000 / RDNA1 and older) ends the run
//! with a plain message in Spanish and English and exit code
//! [`EXIT_GPU_UNSUPPORTED`], instead of a crash or a black screen later.
//! Only in a run of the title (`arm`, called by `bogdy run --execute`);
//! the tools that make a device for themselves get the error as before.
//! `BOGDY_ALLOW_UNSUPPORTED_GPU=1` goes on regardless (for testing).

use std::sync::atomic::{AtomicBool, Ordering};

/// The process exit code of a run ended for an unsupported card ("N", 78).
pub const EXIT_GPU_UNSUPPORTED: i32 = 78;

static ARMED: AtomicBool = AtomicBool::new(false);

/// The title is about to run: an unsupported card ends the run ([`check`]).
pub fn arm() {
    ARMED.store(true, Ordering::Relaxed);
}

/// The message, Spanish first then English.
pub(crate) fn message(why: &str) -> String {
    format!(
        "Tu GPU no es compatible con BY BOGDY 6 PC EDITION.\n\
         Mínimo: AMD Radeon RX 6000 (RDNA2) o equivalente (NVIDIA RTX 20 / Intel Arc).\n\
         Las AMD RX 5000 (RDNA1) y anteriores no están soportadas.\n\
         Motivo: {why}\n\n\
         Your GPU is not supported by BY BOGDY 6 PC EDITION.\n\
         Minimum: AMD Radeon RX 6000 (RDNA2) or equivalent (NVIDIA RTX 20 / Intel Arc).\n\
         AMD RX 5000 (RDNA1) and older are not supported.\n\
         Reason: {why}"
    )
}

/// The card lacks what the layer needs (`why`, in English): in a run of
/// the title, says so in a message box and ends the process with
/// [`EXIT_GPU_UNSUPPORTED`]. Otherwise only logged.
pub(crate) fn check(why: &str) {
    tracing::error!(why, "host GPU not supported (minimum RDNA2 / RX 6000)");
    if !ARMED.load(Ordering::Relaxed)
        || std::env::var("BOGDY_ALLOW_UNSUPPORTED_GPU").is_ok_and(|v| v.trim() == "1")
    {
        return;
    }
    let text: Vec<u16> = message(why).encode_utf16().chain([0]).collect();
    let caption: Vec<u16> = "BY BOGDY 6 PC EDITION - GPU no compatible / GPU not supported".encode_utf16().chain([0]).collect();
    use windows::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MB_OK, MB_SETFOREGROUND, MB_TOPMOST, MessageBoxW};
    // SAFETY: null-terminated texts that outlive the call; no owner window.
    unsafe {
        MessageBoxW(
            None,
            windows::core::PCWSTR(text.as_ptr()),
            windows::core::PCWSTR(caption.as_ptr()),
            MB_OK | MB_ICONERROR | MB_TOPMOST | MB_SETFOREGROUND,
        )
    };
    std::process::exit(EXIT_GPU_UNSUPPORTED);
}

#[cfg(test)]
mod tests {
    #[test]
    fn message_is_in_both_languages_with_the_reason() {
        let m = super::message("no mesh shaders");
        assert!(m.contains("Tu GPU no es compatible") && m.contains("Your GPU is not supported"));
        assert!(m.contains("RX 5000") && m.matches("no mesh shaders").count() == 2);
    }
}
