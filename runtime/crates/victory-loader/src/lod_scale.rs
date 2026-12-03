//! The title's world detail (`VICTORY_LOD_SCALE=<0.4 to 2>`; off unless set).
//!
//! The title scales the distance at which it draws its detailed models by a number of its own
//! (1.0 as it starts). A smaller one drops detail sooner: fewer draws to record, which is what
//! holds the frame rate back on a CPU-bound PC. The title writes its number again at boot, on
//! scene loads and on a change of its settings, so it is looked at once a second.
//!
//! The idea and the place of the number (image offset, version 1.0.2.1) are from eikkapine/jaxe
//! (amd, 3592b6a, GPL-3.0); written here. Only for the retail executable whose hash the caller
//! checked: on any other build the place would be something else.

/// Where the number is (f32, image offset in game_scarlett_master.exe 1.0.2.1).
#[cfg(windows)]
const AT: usize = 0xa15_e200;

/// What `VICTORY_LOD_SCALE` asks for, if it is in range.
#[must_use]
pub fn asked() -> Option<f32> {
    asked_of(std::env::var("VICTORY_LOD_SCALE").ok()?.as_str())
}

fn asked_of(text: &str) -> Option<f32> {
    let scale = text.trim().parse::<f32>().ok()?;
    (0.4..=2.0).contains(&scale).then_some(scale)
}

/// What to write over `now`: nothing until the title has set a number that can be a scale, and
/// nothing when it is `want` already.
#[cfg_attr(not(windows), allow(dead_code))]
fn next(now: f32, want: f32) -> Option<f32> {
    ((0.1..=8.0).contains(&now) && (now - want).abs() > 1e-4).then_some(want)
}

/// Holds the number at `want` for as long as the title runs.
///
/// The image of `size` bytes at `base` is the retail executable of version 1.0.2.1 and stays
/// mapped.
#[cfg(windows)]
pub fn hold(base: usize, size: usize, want: f32) {
    use windows_sys::Win32::System::Diagnostics::Debug::{ReadProcessMemory, WriteProcessMemory};
    use windows_sys::Win32::System::Threading::GetCurrentProcess;
    if base == 0 || AT + 4 > size {
        tracing::warn!("VICTORY_LOD_SCALE: not this image; left alone");
        return;
    }
    let at = (base + AT) as *mut core::ffi::c_void;
    let place = at as usize;
    let spawned = std::thread::Builder::new()
        .name("victory-lod".into())
        .spawn(move || {
            let mut told = false;
            loop {
                std::thread::sleep(std::time::Duration::from_secs(1));
                let mut bytes = [0u8; 4];
                // SAFETY: the kernel copies four bytes of the title's image, or fails.
                let read = unsafe {
                    ReadProcessMemory(
                        GetCurrentProcess(),
                        place as *const _,
                        bytes.as_mut_ptr().cast(),
                        4,
                        std::ptr::null_mut(),
                    )
                };
                let Some(value) = next(f32::from_le_bytes(bytes), want).filter(|_| read != 0)
                else {
                    continue;
                };
                // SAFETY: as above; a page that cannot be written makes the call fail.
                let done = unsafe {
                    WriteProcessMemory(
                        GetCurrentProcess(),
                        place as *const _,
                        value.to_le_bytes().as_ptr().cast(),
                        4,
                        std::ptr::null_mut(),
                    )
                };
                if done == 0 {
                    tracing::warn!("VICTORY_LOD_SCALE: the title's number cannot be written");
                    return;
                }
                if !told {
                    told = true;
                    tracing::info!(
                        "world detail scale {want} (the title had {}; VICTORY_LOD_SCALE)",
                        f32::from_le_bytes(bytes)
                    );
                }
            }
        });
    if spawned.is_err() {
        tracing::warn!("VICTORY_LOD_SCALE: no thread; left alone");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_take_only_scales_in_range_when_asked() {
        assert_eq!(asked_of("0.5"), Some(0.5));
        assert_eq!(asked_of(" 1.0 "), Some(1.0));
        for bad in ["0", "0.39", "3", "-1", "nan", "inf", "x", ""] {
            assert_eq!(asked_of(bad), None, "{bad}");
        }
    }

    #[test]
    fn should_write_only_over_a_number_of_the_title_when_it_differs() {
        assert_eq!(next(1.0, 0.5), Some(0.5));
        assert_eq!(next(0.5, 0.5), None);
        for not_a_scale in [0.0, f32::NAN, f32::INFINITY, -1.0, 1e9] {
            assert_eq!(next(not_a_scale, 0.5), None);
        }
    }
}
