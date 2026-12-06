//! PIX on Windows (`BOGDY_PIX=1`): Microsoft's capture libraries loaded
//! before the host device is made.
//!
//! PIX takes a GPU capture (a frame's D3D12 calls, each timed when it is
//! replayed) or a timing capture of a program it launched, or of one that
//! loaded `WinPixGpuCapturer.dll` and `WinPixTimingCapturer.dll` itself
//! before its first D3D12 call: PIX then attaches to the running process.
//! They are loaded from the newest version folder of PIX's installation
//! (`%ProgramFiles%\Microsoft PIX\<version>`), as Microsoft's
//! `PIXLoadLatestWinPixGpuCapturerLibrary` does. Nothing is loaded without
//! the switch: the capturer hooks the device's calls.

use std::os::windows::ffi::OsStrExt;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};

/// Whether the GPU capture library is in this process. The host then takes
/// only compiled pipelines that were made with it there, and without it
/// only those made without (`crate::pipeline`, the blobs' folder).
static CAPTURING: AtomicBool = AtomicBool::new(false);

/// Whether PIX's GPU capture library was loaded ([`load`]).
pub(crate) fn capturing() -> bool {
    CAPTURING.load(Ordering::Relaxed)
}

use windows_sys::Win32::System::LibraryLoader::LoadLibraryW;

/// The newest version folder of PIX's installation.
fn installed() -> Option<PathBuf> {
    let root = PathBuf::from(std::env::var_os("ProgramFiles")?).join("Microsoft PIX");
    std::fs::read_dir(root)
        .ok()?
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| p.join("WinPixGpuCapturer.dll").is_file())
        .max()
}

/// Loads the capture libraries if the switch is set; says which, or why not.
pub(crate) fn load() {
    if std::env::var_os("BOGDY_PIX").is_none() {
        return;
    }
    let Some(folder) = installed() else {
        tracing::warn!("PIX (BOGDY_PIX): no WinPixGpuCapturer.dll under %ProgramFiles%\\Microsoft PIX; not loaded");
        return;
    };
    for name in ["WinPixGpuCapturer.dll", "WinPixTimingCapturer.dll"] {
        let path = folder.join(name);
        let wide: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
        // SAFETY: a null-terminated path.
        let module = unsafe { LoadLibraryW(wide.as_ptr()) };
        if module.is_null() {
            let error = std::io::Error::last_os_error();
            tracing::warn!(path = %path.display(), %error, "PIX (BOGDY_PIX): a capture library did not load");
        } else {
            if name == "WinPixGpuCapturer.dll" {
                CAPTURING.store(true, Ordering::Relaxed);
            }
            tracing::debug!(path = %path.display(), "PIX (BOGDY_PIX): capture library loaded; PIX can attach to the process");
        }
    }
}

/// Whether the host lists carry begin/end events around each stretch of
/// one kind of work (`crate::cardzones::mark`, a pass of the title's, or
/// a list of the layer's own): with device-removed data on
/// (`BOGDY_D3D12_DRED`), whose breadcrumbs then name the pass a hung
/// submission was in, with PIX's capture library loaded, or with
/// `BOGDY_PIX_EVENTS=1`. `BOGDY_PIX_EVENTS=0` keeps them off in every case.
/// Radeon GPU Detective reads these push/pop events and not single
/// markers. Off, a list records nothing more and the check is one load.
pub(crate) fn events_on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| {
        let switch = std::env::var("BOGDY_PIX_EVENTS").ok();
        match switch.as_deref() {
            Some("0") => false,
            Some(v) if !v.is_empty() => true,
            _ => crate::host::dred_on() || capturing() || launched_by_pix(),
        }
    })
}

/// The text of an event as PIX's unversioned UTF-16 event data (metadata
/// 0, a null-terminated wide string), as `SetMarker` takes it too.
fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

/// Begins an event named `text` in the open list `list` ([`events_on`]).
pub(crate) fn begin(list: &windows::Win32::Graphics::Direct3D12::ID3D12GraphicsCommandList, text: &str) {
    let text = wide(text);
    // SAFETY: an open list; the data is copied when recorded.
    unsafe { list.BeginEvent(0, Some(text.as_ptr().cast()), 2 * text.len() as u32) };
}

/// Ends the innermost event [`begin`] began in the open list `list`.
pub(crate) fn end(list: &windows::Win32::Graphics::Direct3D12::ID3D12GraphicsCommandList) {
    // SAFETY: an open list with an event begun.
    unsafe { list.EndEvent() };
}

#[cfg(test)]
mod tests {
    #[test]
    fn event_text_is_null_terminated_utf16() {
        let w = super::wide("pass é");
        assert_eq!(w.last(), Some(&0));
        assert_eq!(String::from_utf16(&w[..w.len() - 1]).unwrap(), "pass é");
    }
}

/// Whether PIX launched the process with its capture library already in it
/// (as `crate::host` checks before the device is made).
fn launched_by_pix() -> bool {
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    // SAFETY: a plain query of a loaded module by name.
    unsafe { GetModuleHandleW(windows::core::w!("WinPixGpuCapturer.dll")) }.is_ok()
}
