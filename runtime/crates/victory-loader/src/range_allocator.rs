//! The title's 16-bit-indexed range allocator (`VICTORY_RANGE_ALLOCATOR_FIX`, on; `0` leaves
//! the title as it is): two changes at load for the long-session hang and the -1 link crash.
//!
//! What the title does (game_scarlett_master.exe 1.0.2.1, image offsets; the array at
//! +0x908f020):
//!
//! - +0xbc0380 (a slot's ensure/resize) looks at a slot's A and B sizes without holding the
//!   allocator's recursive lock (+0x76b8e70, taken by +0x4b40 and released by +0x4d9dab0), then
//!   calls +0xbc04d0/+0xbc0530 and +0xbc05b0/+0xbc0670, which each take and release the lock
//!   around themselves, and tail-calls +0xbc0750 (which also reads the slot before locking). Two
//!   threads on the same slot can both find it too small and write over a live node, which
//!   breaks the doubly linked lists into a cycle (the hang that ends at the watchdog,
//!   +0x2215c35) or a dangling -1 link. Here +0xbc0380 is entered through a function of ours
//!   that holds that lock (recursive, so the calls inside take it again as before) across the
//!   whole of it.
//! - +0xad52d0 (`is_free_node`, called twice at +0xad5174 and +0xad5182) returns true for
//!   `cx >= [+0x908f02e]`, `cx != [+0x908f030]` and `cx != [+0x908f032]`, so 0xffff (-1, no
//!   node) passes. Its `je` (0x74) at +0xad52e2 becomes `jbe` (0x76): an index at or past
//!   `[+0x908f030]` is not free.
//!
//! From vMohammad24's VIctory-xmem PR #466 (a8df01c, GPL-3.0), written again here around our
//! own patching. Only for the retail executable whose hash the caller checked, and each place
//! is checked against its bytes besides; a place whose bytes differ is left alone and said so.

/// Image offsets of what is changed and used.
#[derive(Debug, Clone, Copy)]
pub struct Layout {
    /// The slot's ensure/resize, whose first [`PROLOGUE`] bytes are moved out for the jump.
    pub ensure: usize,
    /// The allocator's recursive lock.
    pub lock_object: usize,
    /// Takes the lock (`rcx`: the lock).
    pub lock: usize,
    /// Releases it.
    pub unlock: usize,
    /// `cmp word ptr [rip+..], cx ; je` inside `is_free_node`: the [`SENTINEL_CMP`] bytes.
    pub sentinel_cmp: usize,
}

/// game_scarlett_master.exe 1.0.2.1.
pub const RETAIL: Layout = Layout {
    ensure: 0xbc_0380,
    lock_object: 0x76b_8e70,
    lock: 0x4b40,
    unlock: 0x4d9_dab0,
    sentinel_cmp: 0xad_52db,
};

/// The first bytes of +0xbc0380 (nothing RIP-relative among them, so they run as well
/// elsewhere): `push rsi ; push rdi ; push rbp ; push rbx ; sub rsp, 28h ;
/// mov ebp, [r8+4] ; mov rdi, r8`.
pub const PROLOGUE: [u8; 15] = [
    0x56, 0x57, 0x55, 0x53, 0x48, 0x83, 0xec, 0x28, 0x41, 0x8b, 0x68, 0x04, 0x4c, 0x89, 0xc7,
];

/// `cmp word ptr [rip+85b9d4eh], cx ; je +0ah` at +0xad52db.
pub const SENTINEL_CMP: [u8; 9] = [0x66, 0x39, 0x0d, 0x4e, 0x9d, 0x5b, 0x08, 0x74, 0x0a];
/// Where in it the `je` is, and what it becomes (`jbe`).
const JE_AT: usize = 7;
#[cfg(test)]
const JE: u8 = 0x74;
#[cfg_attr(not(windows), allow(dead_code))]
const JBE: u8 = 0x76;

/// Whether the fix is asked for (on unless `VICTORY_RANGE_ALLOCATOR_FIX=0`).
#[must_use]
pub fn asked() -> bool {
    asked_of(std::env::var("VICTORY_RANGE_ALLOCATOR_FIX").ok().as_deref())
}

fn asked_of(value: Option<&str>) -> bool {
    value.is_none_or(|v| v.trim() != "0")
}

/// `jmp qword ptr [rip+0]` and the address: 14 bytes, reaching anywhere.
#[cfg_attr(not(windows), allow(dead_code))]
fn jump_to(to: usize) -> [u8; 14] {
    let mut jump = [0xff, 0x25, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
    jump[6..].copy_from_slice(&(to as u64).to_le_bytes());
    jump
}

/// What goes over the prologue: a jump to `to`, the rest `nop`s (nothing jumps into it).
#[cfg_attr(not(windows), allow(dead_code))]
fn hook_to(to: usize) -> [u8; PROLOGUE.len()] {
    let mut hook = [0x90; PROLOGUE.len()];
    hook[..14].copy_from_slice(&jump_to(to));
    hook
}

/// The trampoline that runs the title's function as it was: its prologue, then a jump to what
/// follows it (`back`).
#[cfg_attr(not(windows), allow(dead_code))]
fn trampoline(back: usize) -> Vec<u8> {
    let mut code = PROLOGUE.to_vec();
    code.extend(jump_to(back));
    code
}

/// What became of each change.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Patched {
    Done,
    /// Its bytes are not the ones expected (another build?): left alone.
    Differs,
    Failed(&'static str),
}

/// The two changes: the lock held across the ensure, and the sentinel check.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Applied {
    pub locked: Patched,
    pub sentinel: Patched,
}

#[cfg(windows)]
mod hook {
    use std::sync::atomic::{AtomicUsize, Ordering};

    /// Absolute addresses, set once before the hook is written.
    pub(super) static LOCK_OBJECT: AtomicUsize = AtomicUsize::new(0);
    pub(super) static LOCK: AtomicUsize = AtomicUsize::new(0);
    pub(super) static UNLOCK: AtomicUsize = AtomicUsize::new(0);
    pub(super) static ORIGINAL: AtomicUsize = AtomicUsize::new(0);

    type Ensure = unsafe extern "system" fn(usize, usize, usize, usize) -> usize;
    type Lock = unsafe extern "system" fn(usize);

    /// The title's ensure, entered with its lock held. All four register arguments are passed
    /// on as they came (it reads three), and what it returns in `rax` comes back.
    pub(super) unsafe extern "system" fn ensure_locked(
        this: usize,
        size: usize,
        slot: usize,
        fourth: usize,
    ) -> usize {
        // SAFETY: the addresses were set (and the title's checked) before the hook was written;
        // the lock is recursive and the title's own calls inside take it again.
        unsafe {
            let lock: Lock = std::mem::transmute(LOCK.load(Ordering::Acquire));
            let unlock: Lock = std::mem::transmute(UNLOCK.load(Ordering::Acquire));
            let original: Ensure = std::mem::transmute(ORIGINAL.load(Ordering::Acquire));
            let object = LOCK_OBJECT.load(Ordering::Acquire);
            lock(object);
            let done = original(this, size, slot, fourth);
            unlock(object);
            done
        }
    }
}

/// Writes `bytes` at `at` (code of the image), made writable for it and put back.
///
/// # Safety
/// `at..at + bytes.len()` is mapped code that no thread runs yet.
#[cfg(windows)]
unsafe fn write_code(at: usize, bytes: &[u8]) -> Result<(), &'static str> {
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

/// Whether `len` bytes at image offset `at` lie inside an image of `size` bytes.
#[cfg_attr(not(windows), allow(dead_code))]
fn inside(at: usize, len: usize, size: usize) -> bool {
    at.checked_add(len).is_some_and(|end| end <= size)
}

/// # Safety
/// As [`apply`].
#[cfg(windows)]
unsafe fn hold_the_lock(base: usize, size: usize, layout: &Layout) -> Patched {
    use std::sync::atomic::Ordering;
    use windows_sys::Win32::System::Memory::{
        MEM_COMMIT, MEM_RELEASE, MEM_RESERVE, PAGE_EXECUTE_READ, PAGE_READWRITE, VirtualAlloc,
        VirtualFree, VirtualProtect,
    };
    if !inside(layout.ensure, PROLOGUE.len(), size)
        || !inside(layout.lock_object, 8, size)
        || !inside(layout.lock, 1, size)
        || !inside(layout.unlock, 1, size)
    {
        return Patched::Failed("outside the image");
    }
    let at = base + layout.ensure;
    // SAFETY: inside the mapped image (checked above).
    let there = unsafe { std::slice::from_raw_parts(at as *const u8, PROLOGUE.len()) };
    if there != PROLOGUE {
        return Patched::Differs;
    }
    let code = trampoline(at + PROLOGUE.len());
    // SAFETY: a fresh page of our own, written, then made executable and read-only.
    let place = unsafe {
        let place = VirtualAlloc(
            std::ptr::null(),
            code.len(),
            MEM_COMMIT | MEM_RESERVE,
            PAGE_READWRITE,
        )
        .cast::<u8>();
        if place.is_null() {
            return Patched::Failed("no memory for the trampoline");
        }
        std::ptr::copy_nonoverlapping(code.as_ptr(), place, code.len());
        let mut old = 0;
        if VirtualProtect(place.cast(), code.len(), PAGE_EXECUTE_READ, &mut old) == 0 {
            VirtualFree(place.cast(), 0, MEM_RELEASE);
            return Patched::Failed("Windows would not make the trampoline executable");
        }
        place as usize
    };
    hook::LOCK_OBJECT.store(base + layout.lock_object, Ordering::Release);
    hook::LOCK.store(base + layout.lock, Ordering::Release);
    hook::UNLOCK.store(base + layout.unlock, Ordering::Release);
    hook::ORIGINAL.store(place, Ordering::Release);
    let to = hook::ensure_locked as unsafe extern "system" fn(usize, usize, usize, usize) -> usize;
    // SAFETY: the checked prologue, which no thread runs yet.
    match unsafe { write_code(at, &hook_to(to as usize)) } {
        Ok(()) => Patched::Done,
        Err(why) => Patched::Failed(why),
    }
}

/// # Safety
/// As [`apply`].
#[cfg(windows)]
unsafe fn sentinel_check(base: usize, size: usize, layout: &Layout) -> Patched {
    if !inside(layout.sentinel_cmp, SENTINEL_CMP.len(), size) {
        return Patched::Failed("outside the image");
    }
    let at = base + layout.sentinel_cmp;
    // SAFETY: inside the mapped image (checked above).
    let there = unsafe { std::slice::from_raw_parts(at as *const u8, SENTINEL_CMP.len()) };
    if there != SENTINEL_CMP {
        return Patched::Differs;
    }
    // SAFETY: the checked `je`, which no thread runs yet.
    match unsafe { write_code(at + JE_AT, &[JBE]) } {
        Ok(()) => Patched::Done,
        Err(why) => Patched::Failed(why),
    }
}

/// Makes both changes in the image of `size` bytes at `base`, each on its own (a place whose
/// bytes differ is left alone); what became of each, said in the log too.
///
/// # Safety
/// The image is the retail executable of version 1.0.2.1 (for [`RETAIL`]), stays mapped, and
/// no thread runs its code yet. Called once.
#[cfg(windows)]
pub unsafe fn apply(base: usize, size: usize, layout: &Layout) -> Applied {
    // SAFETY: the caller's promise.
    let applied = unsafe {
        Applied {
            locked: hold_the_lock(base, size, layout),
            sentinel: sentinel_check(base, size, layout),
        }
    };
    for (what, at, done) in [
        (
            "the slot ensure runs under the allocator's lock",
            layout.ensure,
            applied.locked,
        ),
        (
            "is_free_node takes no index at or past its first sentinel",
            layout.sentinel_cmp + JE_AT,
            applied.sentinel,
        ),
    ] {
        let site = format_args!("{at:#x}");
        match done {
            Patched::Done => {
                tracing::info!(%site, "range allocator: {what} (VICTORY_RANGE_ALLOCATOR_FIX)");
            }
            Patched::Differs => tracing::warn!(
                %site,
                "range allocator: not changed, the title's bytes there are not the ones expected (another build?)"
            ),
            Patched::Failed(why) => {
                tracing::warn!(%site, why, "range allocator: not changed");
            }
        }
    }
    applied
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_switch_is_on_unless_it_is_0() {
        assert!(asked_of(None));
        assert!(asked_of(Some("1")));
        assert!(asked_of(Some("")));
        assert!(!asked_of(Some("0")));
        assert!(!asked_of(Some(" 0 ")));
    }

    /// Only the `je` changes, to `jbe`, with the same displacement.
    #[test]
    fn the_sentinel_check_only_changes_je_to_jbe() {
        assert_eq!(SENTINEL_CMP[JE_AT], JE);
        assert_eq!(JBE, JE + 2);
        // `66 39 0d`: cmp word ptr [rip+disp32], cx.
        assert_eq!(&SENTINEL_CMP[..3], &[0x66, 0x39, 0x0d]);
    }

    #[test]
    fn the_jump_reaches_anywhere_and_the_rest_is_nops() {
        let to = 0x0000_7ff6_1234_5678usize;
        let hook = hook_to(to);
        assert_eq!(&hook[..6], &[0xff, 0x25, 0, 0, 0, 0]);
        assert_eq!(&hook[6..14], &(to as u64).to_le_bytes());
        assert_eq!(hook[14..], [0x90]);
        let code = trampoline(0x1234);
        assert_eq!(&code[..PROLOGUE.len()], &PROLOGUE);
        assert_eq!(&code[PROLOGUE.len()..], &jump_to(0x1234));
    }

    #[test]
    fn places_outside_the_image_are_refused() {
        assert!(inside(0x10, 0x10, 0x20));
        assert!(!inside(0x11, 0x10, 0x20));
        assert!(!inside(usize::MAX, 2, usize::MAX));
    }

    /// End to end in memory of our own laid out as the title is: a function with the title's
    /// prologue, a lock and an unlock that count, and a sentinel check. Through the hook the
    /// function sees its arguments, runs with the lock taken once and gives back what it
    /// returns; the lock is released after it. Bytes that differ are left alone.
    #[cfg(windows)]
    #[test]
    fn the_ensure_runs_under_the_lock_and_the_sentinel_check_changes() {
        use windows_sys::Win32::System::Memory::{
            MEM_COMMIT, MEM_RELEASE, MEM_RESERVE, PAGE_EXECUTE_READWRITE, VirtualAlloc, VirtualFree,
        };
        let layout = Layout {
            ensure: 0x0,
            lock_object: 0x300,
            lock: 0x100,
            unlock: 0x200,
            sentinel_cmp: 0x400,
        };
        // SAFETY: memory of our own, written and run inside it.
        unsafe {
            let base = VirtualAlloc(
                std::ptr::null(),
                0x1000,
                MEM_COMMIT | MEM_RESERVE,
                PAGE_EXECUTE_READWRITE,
            ) as *mut u8;
            assert!(!base.is_null());
            let put = |at: usize, bytes: &[u8]| {
                std::ptr::copy_nonoverlapping(bytes.as_ptr(), base.add(at), bytes.len());
            };
            // The prologue, then: mov eax, [rcx] (the lock's count, `this` being the lock
            // here) ; add eax, [rdi+4] (the slot's word) ; the epilogue.
            let mut ensure = PROLOGUE.to_vec();
            ensure.extend([0x8b, 0x01, 0x03, 0x47, 0x04]);
            ensure.extend([0x48, 0x83, 0xc4, 0x28, 0x5b, 0x5d, 0x5f, 0x5e, 0xc3]);
            put(layout.ensure, &ensure);
            put(layout.lock, &[0x83, 0x01, 0x01, 0xc3]); // add dword [rcx], 1 ; ret
            put(layout.unlock, &[0x83, 0x01, 0x10, 0xc3]); // add dword [rcx], 16 ; ret
            put(layout.sentinel_cmp, &SENTINEL_CMP);
            let applied = apply(base as usize, 0x1000, &layout);
            assert_eq!(
                applied,
                Applied {
                    locked: Patched::Done,
                    sentinel: Patched::Done
                }
            );
            let slot: [u32; 2] = [0, 0x100];
            let call: unsafe extern "system" fn(usize, u32, usize) -> u32 =
                std::mem::transmute(base.add(layout.ensure));
            let lock = base.add(layout.lock_object) as usize;
            // The lock was taken once when the function read it; released after.
            assert_eq!(call(lock, 7, slot.as_ptr() as usize), 0x101);
            assert_eq!(base.add(layout.lock_object).cast::<u32>().read(), 0x11);
            let mut fixed = SENTINEL_CMP;
            fixed[JE_AT] = JBE;
            assert_eq!(
                std::slice::from_raw_parts(base.add(layout.sentinel_cmp), fixed.len()),
                fixed
            );
            // Once changed, the bytes are no longer the expected ones: nothing more is done.
            let again = apply(base as usize, 0x1000, &layout);
            assert_eq!(again.locked, Patched::Differs);
            assert_eq!(again.sentinel, Patched::Differs);
            assert_eq!(call(lock, 7, slot.as_ptr() as usize), 0x12 + 0x100);
            assert_eq!(base.add(layout.lock_object).cast::<u32>().read(), 0x22);
            VirtualFree(base.cast(), 0, MEM_RELEASE);
        }
    }
}
