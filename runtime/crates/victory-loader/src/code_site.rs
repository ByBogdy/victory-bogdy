//! A place in the title's code that is compared byte for byte before it is changed at load, and
//! what became of it. Shared by the switches of `detail`, `render_tiers` and `title_quality`.

/// A place: its image offset (game_scarlett_master.exe 1.0.2.1), what it is, and the bytes the
/// title has there. The replacement goes at the start and is never longer.
pub struct Site {
    pub at: usize,
    pub what: &'static str,
    pub bytes: &'static [u8],
}

/// What became of a place.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Patched {
    Done,
    /// Its bytes are not the ones expected (another build?): left alone.
    Differs,
    Failed(&'static str),
}

/// `rel32` of an instruction that ends at `end` and reaches `to`, if it reaches.
pub(crate) fn rel(end: usize, to: usize) -> Option<[u8; 4]> {
    Some(i32::try_from(to as i64 - end as i64).ok()?.to_le_bytes())
}

/// Whether `len` bytes at image offset `at` lie inside an image of `size` bytes.
pub(crate) fn inside(at: usize, len: usize, size: usize) -> bool {
    at.checked_add(len).is_some_and(|end| end <= size)
}

/// Whether the image of `size` bytes at `base` holds `bytes` at offset `at`.
///
/// # Safety
/// The image stays mapped.
#[cfg(windows)]
pub(crate) unsafe fn matches(
    base: usize,
    size: usize,
    at: usize,
    bytes: &[u8],
) -> Result<bool, &'static str> {
    if base == 0 || !inside(at, bytes.len(), size) {
        return Err("outside the image");
    }
    // SAFETY: inside the mapped image (checked above).
    let there = unsafe { std::slice::from_raw_parts((base + at) as *const u8, bytes.len()) };
    Ok(there == bytes)
}

/// Writes `bytes` at `at` (code of the image), made writable for it and put back.
///
/// # Safety
/// `at..at + bytes.len()` is mapped code that no thread runs yet.
#[cfg(windows)]
pub(crate) unsafe fn write_code(at: usize, bytes: &[u8]) -> Result<(), &'static str> {
    use windows_sys::Win32::System::Diagnostics::Debug::FlushInstructionCache;
    use windows_sys::Win32::System::Memory::{PAGE_EXECUTE_READWRITE, VirtualProtect};
    use windows_sys::Win32::System::Threading::GetCurrentProcess;
    let mut old = 0;
    // SAFETY: the caller's promise.
    unsafe {
        if VirtualProtect(
            at as *const _,
            bytes.len(),
            PAGE_EXECUTE_READWRITE,
            &mut old,
        ) == 0
        {
            return Err("Windows would not make it writable");
        }
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), at as *mut u8, bytes.len());
        VirtualProtect(at as *const _, bytes.len(), old, &mut old);
        FlushInstructionCache(GetCurrentProcess(), at as *const _, bytes.len());
    }
    Ok(())
}

/// Puts `code` at `site` in the image of `size` bytes at `base` if the title's bytes there are
/// the expected ones.
///
/// # Safety
/// The image stays mapped and no thread runs its code yet.
#[cfg(windows)]
pub(crate) unsafe fn patch(base: usize, size: usize, site: &Site, code: &[u8]) -> Patched {
    if code.len() > site.bytes.len() {
        return Patched::Failed("the replacement is longer than the place");
    }
    // SAFETY: the caller's promise.
    match unsafe { matches(base, size, site.at, site.bytes) } {
        Err(why) => return Patched::Failed(why),
        Ok(false) => return Patched::Differs,
        Ok(true) => {}
    }
    // SAFETY: the compared bytes, which no thread runs yet.
    match unsafe { write_code(base + site.at, code) } {
        Ok(()) => Patched::Done,
        Err(why) => Patched::Failed(why),
    }
}

/// One line in the log for what became of `site` for `switch` asking `value`.
pub(crate) fn say(switch: &str, site: &Site, value: &str, done: Patched) {
    let at = format_args!("{:#x}", site.at);
    match done {
        Patched::Done => {
            tracing::info!(%at, value, "{switch}: {} changed at title+{at}", site.what);
        }
        Patched::Differs => tracing::warn!(
            %at,
            "{switch}: {} left alone, the title's bytes there are not the ones expected (another build?)",
            site.what
        ),
        Patched::Failed(why) => {
            tracing::warn!(%at, why, "{switch}: {} left alone, not changed", site.what);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_reach_only_within_32_bits_when_asked_for_a_rel32() {
        assert_eq!(rel(0x1000, 0x1010), Some(0x10i32.to_le_bytes()));
        assert_eq!(rel(0x1010, 0x1000), Some((-0x10i32).to_le_bytes()));
        assert_eq!(rel(0, 1 << 40), None);
    }

    #[test]
    fn should_refuse_places_outside_the_image() {
        assert!(inside(0x10, 0x10, 0x20));
        assert!(!inside(0x11, 0x10, 0x20));
        assert!(!inside(usize::MAX, 2, usize::MAX));
    }

    #[cfg(windows)]
    #[test]
    fn should_patch_only_the_expected_bytes() {
        static SITE: Site = Site {
            at: 0x10,
            what: "test",
            bytes: &[1, 2, 3, 4],
        };
        let mut image = vec![0u8; 0x40];
        image[0x10..0x14].copy_from_slice(&[1, 2, 3, 4]);
        let base = image.as_mut_ptr() as usize;
        // SAFETY: our own buffer, which nothing runs.
        unsafe {
            assert_eq!(patch(base, image.len(), &SITE, &[9, 9]), Patched::Done);
            assert_eq!(patch(base, image.len(), &SITE, &[9, 9]), Patched::Differs);
            assert!(matches!(patch(base, 0x12, &SITE, &[9]), Patched::Failed(_)));
            assert!(matches!(
                patch(base, image.len(), &SITE, &[0; 5]),
                Patched::Failed(_)
            ));
        }
        assert_eq!(&image[0x10..0x14], &[9, 9, 3, 4]);
    }
}
