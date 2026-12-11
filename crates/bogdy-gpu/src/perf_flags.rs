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

/// `var` unset or set to anything but `0`/`off`/`false`/`no` keeps an optimization on (the
/// default-on counterpart of [`env_bool`]); `=0` turns it off for A/B runs.
#[inline]
pub(crate) fn env_default_on(cell: &OnceLock<bool>, var: &str, label: &str) -> bool {
    *cell.get_or_init(|| {
        let on = !env_off(var);
        tracing::info!(on, "perf: {label} ({var})");
        on
    })
}

/// `BOGDY_HEAP_PASS_FAST` (on by default, `0` off): the heap pass (`crate::draw`) finds the
/// watches a change meets through a sorted index instead of a scan of all of them, and keeps the
/// list of copy spans between passes (larp #1718).
#[inline]
pub(crate) fn heap_pass_fast() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    env_default_on(&ON, "BOGDY_HEAP_PASS_FAST", "heap pass indexed watch scan")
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

/// `BOGDY_OPT_VIEW_MIRROR` (on by default, `0` off): `note_buffer` skips write-combined BAR
/// writes of a view mirror that already holds the same bytes.
#[inline]
pub(crate) fn opt_view_mirror() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    env_default_on(&ON, "BOGDY_OPT_VIEW_MIRROR", "descriptor view mirror fast path")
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

/// `BOGDY_OPT_COPY_BATCH` (on by default, `0` off): copy runs are batched into one list with
/// one enhanced barrier.
#[inline]
pub(crate) fn opt_copy_batch() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    env_default_on(&ON, "BOGDY_OPT_COPY_BATCH", "copy-upload batching & coalescing")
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
pub fn opt_fence_wait() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    env_bool(&ON, "BOGDY_OPT_FENCE_WAIT", "title fence wait")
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
