//! `VICTORY_BVH_RECLAIM` (on; `=0` off): pages of the ray-tracing arenas are
//! given back instead of new ones reading zeros once the pages held are at
//! their bound ([`super::most`], `VICTORY_BVH_HELD_MB`).
//!
//! From monte-alt/vesper 23d3cc21 ("reclaim BVH VRAM"): a page is retired,
//! its directory entry emptied, and its place is free again after
//! [`QUARANTINE`] frames, so lists already on the card never read bytes of
//! another page through it. Here:
//!
//! - a page whose title memory is no longer committed is retired by the
//!   sweep ([`super::Memory::look_again`], at any count held): the title let
//!   that memory go, nothing of it is a structure any more (a shader that
//!   reads it again finds no copy, and the fault is turned down as for any
//!   memory that is not committed). Exact.
//! - `VICTORY_BVH_RECLAIM_COLD=1` (off): at the bound, pages no dispatch
//!   named for [`COLD`] frames too, the longest unnamed first, down to
//!   [`TARGET`] hundredths of it. Not exact: a ray may walk a page no
//!   dispatch names (rays are not seen on the CPU), and the builder's results
//!   are only on the card, so a page given back reads zeros until it is
//!   faulted in again from title memory. Opt-in, for tests.
//!
//! Never a page a packed structure has (its owners) or the builder was given
//! to write (`known`). Arenas themselves stay (their copies are numbered in
//! the directory and the view heaps); what is given back is a place for
//! another page, so the card's memory is not lowered, the bound is.
//! shortcut: places are made free again by frames, not by the card's fence.

/// Frames a place waits before it is given another page.
pub(super) const QUARANTINE: u64 = 4;
/// Frames without a dispatch naming a page after which it is cold.
pub(super) const COLD: u64 = 300;
/// Hundredths of the bound a reclaim at the bound goes down to.
pub(super) const TARGET: usize = 85;

pub(super) fn on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("VICTORY_BVH_RECLAIM").is_none_or(|v| v != "0"))
}

pub(super) fn cold() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("VICTORY_BVH_RECLAIM_COLD").is_some_and(|v| v == "1"))
}

/// Whether a page of `owners` packed structures, given to the builder to
/// write (`wrote`) or not, may be given back.
pub(super) fn may_retire(owners: u32, wrote: bool) -> bool {
    owners == 0 && !wrote
}

/// Whether a page last named in frame `used` is cold in frame `frame`.
pub(super) fn is_cold(frame: u64, used: u64) -> bool {
    frame.saturating_sub(used) >= COLD
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_pages_of_no_structure_and_not_written_are_given_back() {
        assert!(may_retire(0, false));
        assert!(!may_retire(1, false), "a packed structure has it");
        assert!(!may_retire(0, true), "the builder was given it to write");
    }

    #[test]
    fn a_page_is_cold_after_so_many_frames_unnamed() {
        assert!(!is_cold(1000, 1000));
        assert!(!is_cold(1000 + COLD - 1, 1000));
        assert!(is_cold(1000 + COLD, 1000));
        // Named "later" than now (the frame counter wrapped): not cold.
        assert!(!is_cold(5, 1000));
    }
}
