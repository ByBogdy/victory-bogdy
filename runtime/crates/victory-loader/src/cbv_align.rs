//! The title's constant buffers placed at 256 bytes (`VICTORY_CBV_ALIGN=1`, experimental, off
//! unless set; only with `VICTORY_HEAP_TWIN=1`).
//!
//! The console places constant buffers at 16 bytes, the PC at 256. A view of a constant buffer at
//! 16 bytes cannot be a host view of the same memory, so every draw's table that holds one is made
//! afresh with its constants copied to aligned upload memory. Here the places in the title's code
//! that give its pool allocator their alignment are changed before any of its code runs, so that
//! its constant buffers start on 256 bytes, and `victory-gpu` binds those in the graphics heap's
//! twin where the title wrote them (`heap_twin`). A buffer then takes up to 240 bytes more of its
//! pool.
//!
//! From TrustNo1/Darner 8dcd50b (`darner-loader`'s `cbv_align`, `darner-game`'s places for version
//! 1.0.2.1), GPL-3.0; its level 1 only: level 2 (the per-view block and the material heap) is not
//! here, its author saw runs end by it. The places are for the retail executable of version
//! 1.0.2.1 alone, whose hash the caller checked, and each is checked against its bytes besides.

/// `mov r8d, 16`: the alignment the title asks with.
const MOV_16: [u8; 6] = [0x41, 0xb8, 0x10, 0, 0, 0];
/// `mov r8d, 256`.
const MOV_256: [u8; 6] = [0x41, 0xb8, 0, 1, 0, 0];

/// The places (image offsets): graphics constants copied, written by a callback and copied in their
/// second form, then compute constants the same three ways.
pub const SITES: [usize; 6] = [
    0x3_78dd, 0x248_d6ed, 0x4d9_f530, 0x4_c11d, 0x248_d79d, 0x4ee_ccd0,
];

/// Changes the places of `sites` in the image of `size` bytes at `base`, all or none: one that is
/// not as expected means another build. How many were changed.
///
/// # Safety
/// The image stays mapped, and no thread runs its code yet.
#[cfg(windows)]
pub unsafe fn apply(base: usize, size: usize, sites: &[usize]) -> usize {
    use windows_sys::Win32::System::Diagnostics::Debug::FlushInstructionCache;
    use windows_sys::Win32::System::Memory::{PAGE_EXECUTE_READWRITE, VirtualProtect};
    use windows_sys::Win32::System::Threading::GetCurrentProcess;
    let len = MOV_16.len();
    let there = |at: usize| {
        at.checked_add(len).is_some_and(|end| end <= size)
            // SAFETY: inside the mapped image (checked above), by the caller.
            && unsafe { std::slice::from_raw_parts((base + at) as *const u8, len) } == MOV_16
    };
    if let Some(other) = sites.iter().find(|&&at| !there(at)) {
        tracing::warn!(
            place = format_args!("{other:#x}"),
            "constant buffer alignment: the title's bytes are not the ones expected, all left as they are (VICTORY_CBV_ALIGN)"
        );
        return 0;
    }
    let mut done = 0;
    for &at in sites {
        let at = base + at;
        let mut old = 0;
        // SAFETY: the checked bytes, made writable for this and put back; nothing runs them yet.
        unsafe {
            if VirtualProtect(at as *const _, len, PAGE_EXECUTE_READWRITE, &mut old) == 0 {
                tracing::warn!(
                    "constant buffer alignment: Windows would not make a place writable"
                );
                continue;
            }
            std::ptr::copy_nonoverlapping(MOV_256.as_ptr(), at as *mut u8, len);
            VirtualProtect(at as *const _, len, old, &mut old);
            FlushInstructionCache(GetCurrentProcess(), at as *const _, len);
        }
        done += 1;
    }
    tracing::info!(
        done,
        of = sites.len(),
        "the title's constant buffers at 256 bytes (VICTORY_CBV_ALIGN)"
    );
    done
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    fn image(puts: &[(usize, [u8; 6])]) -> Vec<u8> {
        let mut image = vec![0u8; 0x100];
        for (at, bytes) in puts {
            image[*at..at + 6].copy_from_slice(bytes);
        }
        image
    }

    #[test]
    fn should_change_every_place_when_all_are_as_expected() {
        let mut im = image(&[(0x10, MOV_16), (0x30, MOV_16)]);
        // SAFETY: our own buffer, which nothing runs.
        let done = unsafe { apply(im.as_mut_ptr() as usize, im.len(), &[0x10, 0x30]) };
        assert_eq!(done, 2);
        assert_eq!(&im[0x10..0x16], MOV_256);
        assert_eq!(&im[0x30..0x36], MOV_256);
    }

    #[test]
    fn should_change_nothing_when_one_place_differs_or_lies_outside() {
        let mut im = image(&[(0x10, MOV_16), (0x30, MOV_256)]);
        let before = im.clone();
        for sites in [&[0x10, 0x30][..], &[0x10, 0xfe], &[0x10, usize::MAX]] {
            // SAFETY: as above.
            let done = unsafe { apply(im.as_mut_ptr() as usize, im.len(), sites) };
            assert_eq!(done, 0);
            assert_eq!(im, before);
        }
    }
}
