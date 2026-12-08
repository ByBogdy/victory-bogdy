//! The title's 16-bit-indexed range allocator (array at +0x908f020, slots at
//! +0x908eff0; retail 1.0.2.1 image offsets): two load-time fixes for the
//! long-session hang and the -1 link crash.
//!
//! Ported from lobomfz/VIctory-xmem PR #466 (GPL-3.0; fixes its #436 and
//! #142), re-done on our detour and patch helpers.
//!
//! - +0xbc0380 checks a slot's A/B sizes without holding the allocator's
//!   recursive lock (+0x76b8e70, taken via +0x4b40, released via
//!   +0x4d9dab0), then calls the slot free/alloc helpers that each lock on
//!   their own, and tail-calls +0xbc0750 (which also reads the slot before
//!   locking). Two workers on the same slot can both fail the size check and
//!   overwrite a live node, which turns the doubly linked lists into a cycle
//!   (the 30 s watchdog at +0x2215c35) or a dangling -1 link (0xc0000005 at
//!   +0xad533c / +0x2626911). The detour holds the lock across the whole call.
//! - +0xad52d0 (`is_free_node`) tests `cx >= [+0x908f02e]`, `cx != [+0x908f030]`
//!   and `cx != [+0x908f032]`, so 0xffff passes. `je` (0x74) at +0xad52e2
//!   becomes `jbe` (0x76): any index `>= [+0x908f030]` is not free.
//!
//! On by default (retail 1.0.2.1 only, bytes compared first);
//! `BOGDY_RANGE_ALLOC_FIX=0` leaves the title as it is.

use std::sync::atomic::{AtomicUsize, Ordering};

const RETAIL_BUILD: &str = "b99f876b74d4a77f03af5f878223b27bd647b5c35a79d5decd9f716504239e93";

/// `+0xbc0380`: the slot ensure/resize entry; 15 bytes of whole
/// instructions with no relative operand.
const SLOT_ENSURE: usize = 0xbc_0380;
const SLOT_ENSURE_ENTRY: [u8; 15] = [
    0x56, // push rsi
    0x57, // push rdi
    0x55, // push rbp
    0x53, // push rbx
    0x48, 0x83, 0xec, 0x28, // sub rsp, 0x28
    0x41, 0x8b, 0x68, 0x04, // mov ebp, [r8+4]
    0x4c, 0x89, 0xc7, // mov rdi, r8
];

/// The allocator's recursive `sysCriticalSectionToken` and its lock/unlock.
const LOCK_OBJ: usize = 0x76b_8e70;
const LOCK_FN: usize = 0x4b40;
const UNLOCK_FN: usize = 0x4d9_dab0;

/// `cmp word ptr [rip+0x85b9d4e], cx; je +0xa` inside `is_free_node`.
const IS_FREE_NODE: usize = 0xad_52db;
const IS_FREE_NODE_OLD: [u8; 9] = [0x66, 0x39, 0x0d, 0x4e, 0x9d, 0x5b, 0x08, 0x74, 0x0a];
const IS_FREE_NODE_NEW: [u8; 9] = [0x66, 0x39, 0x0d, 0x4e, 0x9d, 0x5b, 0x08, 0x76, 0x0a];

/// Four register arguments passed through untouched (the function reads
/// rcx, rdx and r8; r9 is kept as well, as the lock call clobbers it).
type SlotEnsure = unsafe extern "system" fn(usize, usize, usize, usize) -> usize;
type Lock = unsafe extern "system" fn(usize);

static BASE: AtomicUsize = AtomicUsize::new(0);
static ORIGINAL: AtomicUsize = AtomicUsize::new(0);

unsafe extern "system" fn slot_ensure_locked(a: usize, b: usize, c: usize, d: usize) -> usize {
    let base = BASE.load(Ordering::Relaxed);
    // SAFETY: BASE and ORIGINAL are set before the detour can be reached; the
    // addresses are of the retail image whose bytes were compared.
    unsafe {
        let lock: Lock = std::mem::transmute(base + LOCK_FN);
        let unlock: Lock = std::mem::transmute(base + UNLOCK_FN);
        let original: SlotEnsure = std::mem::transmute(ORIGINAL.load(Ordering::Acquire));
        lock(base + LOCK_OBJ);
        let ret = original(a, b, c, d);
        unlock(base + LOCK_OBJ);
        ret
    }
}

/// Whether the fix is asked for (`BOGDY_RANGE_ALLOC_FIX`, default on).
fn wanted() -> bool {
    !bogdy_core::switches::var("BOGDY_RANGE_ALLOC_FIX").is_some_and(|v| matches!(v.trim(), "0" | "off" | "false"))
}

/// Places both fixes on the retail 1.0.2.1 image mapped at `base`, before
/// any title code runs.
pub fn install(blake3_hex: &str, base: usize) {
    if !wanted() {
        tracing::info!("BOGDY_RANGE_ALLOC_FIX=0: the title's range allocator left as it is");
        return;
    }
    if blake3_hex != RETAIL_BUILD {
        tracing::info!("range allocator: not the retail 1.0.2.1 executable; left as it is");
        return;
    }
    BASE.store(base, Ordering::Relaxed);
    // SAFETY: the retail image (its hash) mapped at `base`; no title code runs
    // yet; the hook has the function's register signature and lives forever.
    match unsafe {
        bogdy_loader::detour(base + SLOT_ENSURE, &SLOT_ENSURE_ENTRY, &[], slot_ensure_locked as *const () as usize, &ORIGINAL)
    } {
        Ok(()) => tracing::info!("range allocator: slot ensure (title+{SLOT_ENSURE:#x}) runs under the allocator's lock"),
        Err(e) => tracing::warn!("range allocator: slot ensure not wrapped: {e}"),
    }
    // SAFETY: as above; the bytes are compared before they are written.
    match unsafe { bogdy_loader::patch(base + IS_FREE_NODE, &IS_FREE_NODE_OLD, &IS_FREE_NODE_NEW) } {
        Ok(()) => tracing::info!("range allocator: is_free_node refuses index 0xffff (title+{IS_FREE_NODE:#x})"),
        Err(e) => tracing::warn!("range allocator: is_free_node not patched: {e}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_change_only_je_to_jbe_when_patching_is_free_node() {
        assert_eq!(IS_FREE_NODE_OLD[..7], IS_FREE_NODE_NEW[..7]);
        assert_eq!((IS_FREE_NODE_OLD[7], IS_FREE_NODE_NEW[7]), (0x74, 0x76));
        assert_eq!(IS_FREE_NODE_OLD[8], IS_FREE_NODE_NEW[8]);
    }

    #[test]
    fn should_displace_whole_instructions_when_detouring_slot_ensure() {
        // push x4 (4) + sub rsp,0x28 (4) + mov ebp,[r8+4] (4) + mov rdi,r8 (3).
        assert_eq!(SLOT_ENSURE_ENTRY.len(), 15);
    }
}
