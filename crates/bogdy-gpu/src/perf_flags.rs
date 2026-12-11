//! Switches for performance changes taken from larp (GPL-3.0): opt-in here until measured,
//! on by default (`0` off) once they are.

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

/// `BOGDY_SUBMIT153=1` (V2.1 fix, off by default): turns on the set of submission changes of
/// framepace PR #153 whose defaults it flipped, unmeasured on Radeon: HEAP_PASS_FAST,
/// OPT_VIEW_MIRROR, SKIP_EMPTY_LISTS, MIP_BATCH_BARRIERS, SENDPREP=auto, LATE_MOST 384, the
/// card-copy and mapped-window budgets from the card's budget, SETTLE_NARROW and PIECES_LAST.
/// Each one's own variable still wins. Off: the V2.1 behaviour before #153.
pub(crate) fn submit153() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        let on = std::env::var("BOGDY_SUBMIT153").is_ok_and(|v| matches!(v.trim(), "1" | "on"));
        tracing::info!(on, "perf: framepace PR #153 submission set (BOGDY_SUBMIT153)");
        on
    })
}

/// `var=1` on, `var=0` off; unset: [`submit153`] (the #153 set).
#[inline]
pub(crate) fn env_153(cell: &OnceLock<bool>, var: &str, label: &str) -> bool {
    *cell.get_or_init(|| {
        let on = if env_off(var) { false } else if std::env::var(var).is_ok_and(|v| !v.trim().is_empty()) { true } else { submit153() };
        tracing::info!(on, "perf: {label} ({var}; default BOGDY_SUBMIT153)");
        on
    })
}

/// `BOGDY_SETTLE_NARROW` (default [`submit153`]; framepace PR #153 a2dd29ff): the stale and
/// results settles wait only for the flights that overlap, and the submit lock is let go
/// before the LATE_MOST wait. Off: every flight settled, lock held, as before.
pub(crate) fn settle_narrow() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    env_153(&ON, "BOGDY_SETTLE_NARROW", "narrow settle waits, early submit-lock release")
}

/// `BOGDY_PIECES_LAST` (default [`submit153`]; framepace PR #153 54c9118a): the copy queue
/// sends taken/object/heap copies first and the reserved pieces last. Off: pieces first, as
/// before.
pub(crate) fn pieces_last() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    env_153(&ON, "BOGDY_PIECES_LAST", "copy queue: pieces sent last")
}

/// `BOGDY_HEAP_PASS_FAST` (default [`submit153`], `0` off): the heap pass (`crate::draw`) finds the
/// watches a change meets through a sorted index instead of a scan of all of them, and keeps the
/// list of copy spans between passes (larp #1718).
#[inline]
pub(crate) fn heap_pass_fast() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    env_153(&ON, "BOGDY_HEAP_PASS_FAST", "heap pass indexed watch scan")
}

/// `BOGDY_OVERLAY_OFF_PRESENT` (opt-in, `1`/`on`): the performance panel
/// is made and drawn into a picture on a thread of its own
/// (`crate::overlay::off_present`); the present takes the last finished
/// picture and never waits for one. Off, both run on the present (about
/// 15 ms at each refresh at 4K). For A/B runs.
#[inline]
pub(crate) fn overlay_off_present() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        let on = std::env::var("BOGDY_OVERLAY_OFF_PRESENT").is_ok_and(|v| matches!(v.trim(), "1" | "on"));
        tracing::info!(on, "perf: overlay: the panel made and drawn off the present (BOGDY_OVERLAY_OFF_PRESENT)");
        on
    })
}

/// `BOGDY_OPT_VIEW_MIRROR` (default [`submit153`], `0` off): `note_buffer` skips write-combined BAR
/// writes of a view mirror that already holds the same bytes.
#[inline]
pub(crate) fn opt_view_mirror() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    env_153(&ON, "BOGDY_OPT_VIEW_MIRROR", "descriptor view mirror fast path")
}

/// `BOGDY_UPLOAD_SINGLEFLIGHT` (`LARP_`, on by default since V1.4 FINAL, `0` off; larp #2578, measured on RX 9060 XT: frames over 100 ms 2-3 a run -> 0): of the threads that find
/// no upload arena with room (`texevents::upload_then`), one makes it and the others wait for it,
/// not each their own.
#[inline]
pub(crate) fn upload_singleflight() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| !env_off("BOGDY_UPLOAD_SINGLEFLIGHT"))
}

/// `BOGDY_UPLOAD_AHEAD` (`LARP_`, on by default since V1.4 FINAL, `0` off; larp #2578): the next upload arena of
/// `texevents` is made on a thread of its own when the current one is three quarters used, and a
/// heap of `crate::heaps` for upload memory is made ahead when no other has a 32 MiB piece free.
#[inline]
pub(crate) fn upload_ahead() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| !env_off("BOGDY_UPLOAD_AHEAD"))
}

/// `BOGDY_UPLOAD_PRERESERVE=N` (`LARP_`, off by default; larp #2578): N heaps of upload memory, 1
/// to 16 (`=1` is one heap, not "on"; `on`/`true` read as 6), made when the host starts, and
/// `put_back` never releases one while that leaves fewer than N.
#[inline]
pub(crate) fn upload_prereserve() -> usize {
    static N: OnceLock<usize> = OnceLock::new();
    *N.get_or_init(|| {
        let v = std::env::var("BOGDY_UPLOAD_PRERESERVE").unwrap_or_default();
        match v.trim().parse::<usize>() {
            Ok(n) => n.min(16),
            Err(_) if env_on("BOGDY_UPLOAD_PRERESERVE") => 6,
            Err(_) => 0,
        }
    })
}

/// `var` set to `0`, `off`, `false` or `no`.
pub(crate) fn env_off(var: &str) -> bool {
    std::env::var(var).is_ok_and(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "0" | "off" | "false" | "no"))
}

/// `BOGDY_MIPS_DEDUP=1` (off by default = V1.8; upstream pull request 5399):
/// a mip drain retires each upload buffer once (many uploads share one arena
/// buffer) under one lock of the retired list, and gathers the slots of all
/// its shown handles under one registry lock, each slot made again once.
pub(crate) fn mips_dedup() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        let on = env_on("BOGDY_MIPS_DEDUP");
        tracing::info!(on, "perf: mip drain retires unique upload buffers, slots in one batch (BOGDY_MIPS_DEDUP)");
        on
    })
}

/// `var` set to `1`, `on`, `true` or `yes` (larp's `switch::on` spelling).
pub(crate) fn env_on(var: &str) -> bool {
    std::env::var(var).is_ok_and(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "1" | "on" | "true" | "yes"))
}

/// `BOGDY_COALESCE_SENDS` (`LARP_COALESCE_SENDS`, larp #2581): pre-submission
/// `GRAPHICS` helper lists ride the submission's `ExecuteCommandLists` batch.
/// On by default since V1.4 FINAL (`0` off; measured upstream on a Ryzen 5 3600: ECL CPU -21 %,
/// idle bubble after uploads 1.88 -> 0 ms).
pub(crate) fn coalesce_sends() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        let on = !env_off("BOGDY_COALESCE_SENDS");
        tracing::info!(on, "perf: coalesce helper sends (BOGDY_COALESCE_SENDS)");
        on
    })
}

/// `BOGDY_OPT_COPY_BATCH=1` (opt-in, as before PR #153): copy runs are batched into one list with
/// one enhanced barrier.
#[inline]
pub(crate) fn opt_copy_batch() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    env_bool(&ON, "BOGDY_OPT_COPY_BATCH", "copy-upload batching & coalescing")
}

/// `BOGDY_SUBMIT_COALESCE` (on by default, `0` off; larp #3570): a released held part
/// (`crate::queue::release_held`) takes in the `Held::Run` parts behind it that stand only at waits
/// met already, as one host submission. Off, no part is joined to another (also the coalescing of
/// `BOGDY_OPT_RELEASE_HELD`).
pub(crate) fn submit_coalesce() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        let on = !env_off("BOGDY_SUBMIT_COALESCE");
        tracing::info!(on, "perf: coalesce held submissions (BOGDY_SUBMIT_COALESCE)");
        on
    })
}

/// `BOGDY_OPT_FENCE_WAIT=1` (`LARP_OPT_FENCE_WAIT`, larp #4477): the title's busy-wait fence wait
/// (+0x4FB0AD0) spins 64 times, then sleeps in `WaitOnAddress` (1 ms) until `fence::set` wakes it.
/// `BOGDY_CORE_WAITS=1` turns it on as well.
pub fn opt_fence_wait() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    env_bool(&ON, "BOGDY_OPT_FENCE_WAIT", "title fence wait") || core_waits()
}

/// `BOGDY_CORE_WAITS=1` (V2.1 core W2, off by default): the title's fence
/// wait registers the qword it sleeps on (`fence::waited_begin`), the
/// lists' landed value writes wake it (`fence::stored`), its safety-net
/// timeout adapts between 1 and 4 ms by the last 10 s of wakes against
/// timeouts, and it implies `BOGDY_OPT_FENCE_WAIT`.
pub fn core_waits() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        let on = env_on("BOGDY_CORE_WAITS");
        tracing::info!(on, "core: title fence waits woken by landed list writes too, 1-4 ms safety net (BOGDY_CORE_WAITS)");
        on
    })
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

/// `BOGDY_MIP_LOCK_SPLIT` (V2.1 test3, on by default, `0` off; larp #4448, 13d9b4f1, owsware): a
/// reader's image of a loaded level still in upload memory (`mips::level_image`) is copied out
/// with the global mip lock let go, the upload buffer kept alive by a clone of its own (an
/// immutable cut). Same bytes as before; only the lock is held shorter (larp: worst unrelated
/// lookup behind a 16 MiB unsent mip 326.9 ms -> 0.007 ms).
#[inline]
pub(crate) fn mip_lock_split() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        let on = crate::lean::on_off(bogdy_core::switches::var("BOGDY_MIP_LOCK_SPLIT").as_deref(), crate::vendor::not_nvidia());
        tracing::info!(on, "perf: mips: loaded levels' images copied from upload memory outside the mip lock (BOGDY_MIP_LOCK_SPLIT; larp #4448)");
        on
    })
}

/// `BOGDY_FILL_BATCH=1` (V2.1 test3, off by default; larp #5409, ce8bda10, SnakeD): a list's table
/// constant fills at its close are checked once over the span their sources lie in and copied
/// in place (`safecopy::copy_known`); a span that fails a check, or a fill that faults, goes the
/// per-fill way. Off: every fill through `copy_mapped` on its own, as before.
#[inline]
#[cfg_attr(feature = "diagnostics", allow(dead_code))]
pub(crate) fn fill_batch() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        let on = crate::lean::on_off(bogdy_core::switches::var("BOGDY_FILL_BATCH").as_deref(), false);
        tracing::info!(on, "perf: table constant fills at a list's close checked once per span (BOGDY_FILL_BATCH; larp #5409)");
        on
    })
}
