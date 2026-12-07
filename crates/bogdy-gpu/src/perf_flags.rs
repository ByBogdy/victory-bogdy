//! Switches for performance changes taken from larp (GPL-3.0), opt-in here until measured.

use std::sync::OnceLock;

/// `var=1` turns an optimization on. larp leaves these on by default; here they are opt-in until measured.
#[inline]
pub(crate) fn env_bool(cell: &OnceLock<bool>, var: &str, label: &str) -> bool {
    *cell.get_or_init(|| {
        let on = std::env::var(var).is_ok_and(|v| v.trim() == "1");
        tracing::info!(on, "perf: {label} ({var})");
        on
    })
}

/// `BOGDY_HEAP_PASS_FAST=1`: the heap pass (`crate::draw`) finds the watches a change meets
/// through a sorted index instead of a scan of all of them, and keeps the list of copy spans
/// between passes (larp #1718).
#[inline]
pub(crate) fn heap_pass_fast() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var("BOGDY_HEAP_PASS_FAST").is_ok_and(|v| v.trim() == "1"))
}

#[inline]
pub(crate) fn opt_view_mirror() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    env_bool(&ON, "BOGDY_OPT_VIEW_MIRROR", "descriptor view mirror fast path")
}

#[inline]
pub(crate) fn opt_copy_batch() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    env_bool(&ON, "BOGDY_OPT_COPY_BATCH", "copy-upload batching & coalescing")
}

#[inline]
pub(crate) fn opt_release_held() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    env_bool(
        &ON,
        "BOGDY_OPT_RELEASE_HELD",
        "non-blocking release_held + run coalescing + COM reaper",
    )
}
