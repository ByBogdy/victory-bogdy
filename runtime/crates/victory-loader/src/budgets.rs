//! Series S memory budgets as large as the other consoles'
//! (`VICTORY_SERIES_S_LARGER=1`, off without it).
//!
//! From ProjectLeonida/mandy `d3d12/crates/leonida-loader/src/hooks.rs`
//! (`SERIES_S_LARGER`, `SERIES_S_TARGET_POOL`, `SERIES_S_TRANSIENT_HEAP`):
//! the title (game_scarlett_master.exe 1.0.2.1, image offsets) sizes two of
//! its memory budgets per console:
//!
//! - its render-target pool: the third of nine pool sizes in a per-console
//!   table in `.rdata` (Series S row at +0x6186250, sizes from +8, so this
//!   one at +0x6186268), 1277 MiB on Series S and 2199 MiB on the others.
//!   The allocator made from it (`.data` +0x71c2808) hands out the render
//!   targets and treats a failed allocation as fatal;
//! - a heap counted in 64 KiB pages, `mov eax, 0x1290` (297 MiB) at
//!   +0x1d488ac on Series S, 0x2c60 (710 MiB) on the others; a resource
//!   larger than it stops the title at a breakpoint.
//!
//! Upstream gives both the other consoles' sizes when Series S renders above
//! its own 2/3 (at 1.0 the title stopped at start without them). Here it is
//! opt-in at any scale: neither budget is the texture streaming pool, so at
//! the Series S 2/3 the title already fits them; the switch only gives the
//! title's own allocators more room. Both are written or neither (a build
//! where one place differs keeps the console's pair), and nothing is kept of
//! the title's bytes: the expected bytes are made from the documented sizes.

/// One place: what it is, its image offset, the bytes that must be there and
/// the bytes written over them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Budget {
    pub what: &'static str,
    pub at: usize,
    pub expect: Vec<u8>,
    pub new: Vec<u8>,
}

/// 1 MiB.
const MIB: u64 = 1 << 20;

/// `mov eax, imm32`.
fn mov_eax(value: u32) -> Vec<u8> {
    let mut code = vec![0xb8];
    code.extend_from_slice(&value.to_le_bytes());
    code
}

/// The two places (1.0.2.1), Series S size first, the other consoles' after.
pub fn series_s_larger() -> [Budget; 2] {
    // From ProjectLeonida/mandy hooks.rs: the render-target pool, 1277 to 2199 MiB.
    let pool = Budget {
        what: "the render-target pool (1277 -> 2199 MiB)",
        at: 0x618_6268,
        expect: (1277 * MIB).to_le_bytes().to_vec(),
        new: (2199 * MIB).to_le_bytes().to_vec(),
    };
    // From ProjectLeonida/mandy hooks.rs: the 64 KiB-page heap, 297 to 710 MiB.
    let pages = |mib: u32| mib * 16;
    let heap = Budget {
        what: "the 64 KiB-page heap (297 -> 710 MiB)",
        at: 0x1d4_88ac,
        expect: mov_eax(pages(297)),
        new: mov_eax(pages(710)),
    };
    [pool, heap]
}

/// Whether `VICTORY_SERIES_S_LARGER`'s value asks for the larger budgets:
/// `1` (or `on`/`true`); anything else, or unset, leaves the console's own.
pub fn asked(value: Option<&str>) -> bool {
    value.is_some_and(|v| matches!(v.trim(), "1" | "on" | "true"))
}

/// What became of the pair.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// Both written.
    Done,
    /// A place's bytes are not the expected ones (another build): neither written.
    Differs(usize),
    /// A place lies outside the image or could not be made writable.
    Failed(&'static str),
}

/// Checks every place of `budgets` in the image of `size` bytes at `base`,
/// then writes all of them, or none if one is not as expected.
///
/// # Safety
/// The image stays mapped and no thread runs its code yet.
#[cfg(windows)]
pub unsafe fn apply(base: usize, size: usize, budgets: &[Budget]) -> Outcome {
    use windows_sys::Win32::System::Diagnostics::Debug::FlushInstructionCache;
    use windows_sys::Win32::System::Memory::{PAGE_EXECUTE_READWRITE, VirtualProtect};
    use windows_sys::Win32::System::Threading::GetCurrentProcess;
    for b in budgets {
        if b.expect.len() != b.new.len()
            || b.at
                .checked_add(b.expect.len())
                .is_none_or(|end| end > size)
        {
            return Outcome::Failed("outside the image");
        }
        // SAFETY: inside the mapped image (checked above).
        let there =
            unsafe { std::slice::from_raw_parts((base + b.at) as *const u8, b.expect.len()) };
        if there != b.expect.as_slice() {
            return Outcome::Differs(b.at);
        }
    }
    for b in budgets {
        let at = base + b.at;
        let len = b.new.len();
        let mut old = 0;
        // SAFETY: checked above; made writable for this and put back, and
        // nothing runs the image yet.
        unsafe {
            if VirtualProtect(at as *const _, len, PAGE_EXECUTE_READWRITE, &mut old) == 0 {
                return Outcome::Failed("Windows would not make it writable");
            }
            std::ptr::copy_nonoverlapping(b.new.as_ptr(), at as *mut u8, len);
            VirtualProtect(at as *const _, len, old, &mut old);
            FlushInstructionCache(GetCurrentProcess(), at as *const _, len);
        }
    }
    Outcome::Done
}

/// Applies the pair when the switch asks for it on Series S; says what
/// happened in the log and on the console.
///
/// # Safety
/// As [`apply`].
#[cfg(windows)]
pub unsafe fn apply_asked(base: usize, size: usize, series_s: bool) {
    if !asked(std::env::var("VICTORY_SERIES_S_LARGER").ok().as_deref()) {
        return;
    }
    if !series_s {
        println!("budgets: VICTORY_SERIES_S_LARGER=1 ignored (not the Series S profile)");
        return;
    }
    let budgets = series_s_larger();
    // SAFETY: forwarded from this function's contract.
    match unsafe { apply(base, size, &budgets) } {
        Outcome::Done => {
            for b in &budgets {
                tracing::info!(site = %format_args!("{:#x}", b.at), what = b.what, "budgets: Series S given the other consoles' size (VICTORY_SERIES_S_LARGER)");
            }
            println!(
                "budgets: Series S render-target pool 2199 MiB and 64 KiB-page heap 710 MiB (VICTORY_SERIES_S_LARGER)"
            );
        }
        Outcome::Differs(at) => {
            tracing::warn!(site = %format_args!("{at:#x}"), "budgets: not patched, the title's bytes there are not the ones expected (another build?)");
            println!("budgets: VICTORY_SERIES_S_LARGER not applied (another build of the title)");
        }
        Outcome::Failed(why) => {
            tracing::warn!(why, "budgets: not patched");
            println!("budgets: VICTORY_SERIES_S_LARGER not applied ({why})");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sizes_are_the_documented_ones() {
        let [pool, heap] = series_s_larger();
        // 1277 MiB = 0x4fd00000, 2199 MiB = 0x89700000 (8-byte sizes).
        assert_eq!(pool.expect, [0, 0, 0xd0, 0x4f, 0, 0, 0, 0]);
        assert_eq!(pool.new, [0, 0, 0x70, 0x89, 0, 0, 0, 0]);
        // mov eax, 0x1290 (297 MiB of 64 KiB) -> mov eax, 0x2c60 (710 MiB).
        assert_eq!(heap.expect, [0xb8, 0x90, 0x12, 0, 0]);
        assert_eq!(heap.new, [0xb8, 0x60, 0x2c, 0, 0]);
    }

    #[test]
    fn only_an_explicit_yes_asks() {
        assert!(asked(Some("1")));
        assert!(asked(Some(" on ")));
        assert!(!asked(Some("0")));
        assert!(!asked(Some("")));
        assert!(!asked(None));
    }

    #[cfg(windows)]
    #[test]
    fn both_places_or_neither() {
        use windows_sys::Win32::System::Memory::{
            MEM_COMMIT, MEM_RELEASE, MEM_RESERVE, PAGE_READWRITE, VirtualAlloc, VirtualFree,
        };
        let [pool, heap] = series_s_larger();
        let mine = |a: usize, b: usize| {
            [
                Budget {
                    at: a,
                    ..pool.clone()
                },
                Budget {
                    at: b,
                    ..heap.clone()
                },
            ]
        };
        // SAFETY: fresh memory of our own.
        unsafe {
            let place = VirtualAlloc(
                std::ptr::null(),
                0x1000,
                MEM_COMMIT | MEM_RESERVE,
                PAGE_READWRITE,
            ) as *mut u8;
            assert!(!place.is_null());
            let base = place as usize;
            let mem = std::slice::from_raw_parts_mut(place, 0x1000);
            mem[0x100..0x108].copy_from_slice(&pool.expect);
            mem[0x200..0x205].copy_from_slice(&heap.expect);
            // The second place differs: neither is written.
            mem[0x300..0x305].copy_from_slice(&[0xb8, 0x91, 0x12, 0, 0]);
            assert_eq!(
                apply(base, 0x1000, &mine(0x100, 0x300)),
                Outcome::Differs(0x300)
            );
            assert_eq!(mem[0x100..0x108], pool.expect[..]);
            // Outside the image.
            assert!(matches!(
                apply(base, 0x1000, &mine(0x100, 0xffe)),
                Outcome::Failed(_)
            ));
            // Both as expected: both written.
            assert_eq!(apply(base, 0x1000, &mine(0x100, 0x200)), Outcome::Done);
            assert_eq!(mem[0x100..0x108], pool.new[..]);
            assert_eq!(mem[0x200..0x205], heap.new[..]);
            VirtualFree(place.cast(), 0, MEM_RELEASE);
        }
    }
}
