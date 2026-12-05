//! Even frame pacing at the host's Present: a frame cap on a high-resolution
//! waitable timer (`VICTORY_FPS_CAP=<n>`) and the swap chain's frame latency
//! (`VICTORY_FRAME_LATENCY=<n>`). Both off unless asked for.
//!
//! The title paces itself (`crate::frame`: its frame interval, the flip wait
//! before each present), but a CPU-bound frame of 33-42 ms lands wherever it
//! ends; on a 240 Hz screen that is 8 to 11 refreshes, uneven. A cap a little
//! under what the frame reaches (24 for 23-24 fps cutscenes, 20 for 17-18.5
//! fps in the world) makes every frame wait to the same tick. Values that
//! divide the refresh rate evenly (on 240 Hz: 20, 24, 30, 40) keep each frame
//! on screen for the same number of refreshes.
//!
//! A cap only for cutscenes (`VICTORY_CUTSCENE_FPS_CAP`) is not here: the
//! runtime has no cheap, reliable signal that the title is in one (Bink movies
//! are pre-rendered videos, not the in-engine cutscenes, and nothing in `hle`
//! or the frame pacing marks a cinematic or letterbox state).

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

/// `VICTORY_FPS_CAP=<n>`: frames a second at most (1-1000); 0, unset or not a
/// number: no cap. Read at the first present; the F1 menu changes it while
/// the game runs ([`set_cap`]).
pub(super) fn cap_interval() -> Option<Duration> {
    let nanos = match CAP_NANOS.load(Ordering::Relaxed) {
        CAP_UNREAD => {
            let interval = interval_of(std::env::var("VICTORY_FPS_CAP").ok().as_deref());
            if let Some(interval) = interval {
                tracing::info!(
                    fps = format_args!("{:.2}", 1.0 / interval.as_secs_f64()),
                    "frame cap on a high-resolution waitable timer at the host's Present (VICTORY_FPS_CAP)"
                );
            }
            let nanos = nanos_of(interval);
            // (A change by the menu in the meantime stays.)
            match CAP_NANOS.compare_exchange(
                CAP_UNREAD,
                nanos,
                Ordering::Relaxed,
                Ordering::Relaxed,
            ) {
                Ok(_) => nanos,
                Err(set) => set,
            }
        }
        nanos => nanos,
    };
    (nanos != 0).then(|| Duration::from_nanos(nanos))
}

/// The cap as [`CAP_NANOS`] keeps it: the interval in nanoseconds, 0 without one.
fn nanos_of(interval: Option<Duration>) -> u64 {
    interval.map_or(0, |i| {
        u64::try_from(i.as_nanos())
            .unwrap_or(u64::MAX - 1)
            .clamp(1, u64::MAX - 1)
    })
}

/// The cap changed while the game runs (the F1 menu's FPS LIMIT line): `value` as
/// `VICTORY_FPS_CAP` is read, from the next present on. The cadence starts again.
pub(super) fn set_cap(value: &str) {
    let interval = interval_of(Some(value));
    CAP_NANOS.store(nanos_of(interval), Ordering::Relaxed);
    *LAST.lock().unwrap_or_else(|e| e.into_inner()) = None;
    tracing::info!(
        fps = interval.map(|i| (1.0 / i.as_secs_f64()).round()),
        "frame cap changed in the settings menu (none: no cap)"
    );
}

/// Not read yet ([`cap_interval`]).
const CAP_UNREAD: u64 = u64::MAX;
/// The cap's interval in nanoseconds; 0: no cap.
static CAP_NANOS: AtomicU64 = AtomicU64::new(CAP_UNREAD);

fn interval_of(value: Option<&str>) -> Option<Duration> {
    let fps: f64 = value?.trim().parse().ok()?;
    (fps.is_finite() && (1.0..=1000.0).contains(&fps)).then(|| Duration::from_secs_f64(1.0 / fps))
}

/// When the frame after one shown at `last` (its tick) may be shown, `now`
/// being now: one `interval` after that tick, or now if that is more than an
/// interval behind (a long frame: the cadence starts again from it rather
/// than letting the next frames go at once to catch up).
fn next_tick(last: Option<Instant>, now: Instant, interval: Duration) -> Instant {
    match last {
        Some(last) => {
            let due = last + interval;
            if now > due + interval { now } else { due }
        }
        None => now,
    }
}

/// The tick of the frame last let through.
static LAST: Mutex<Option<Instant>> = Mutex::new(None);

/// Waits, before the host's Present, until this frame's tick of
/// [`cap_interval`]; nothing without a cap.
pub(super) fn before_present() {
    let Some(interval) = cap_interval() else {
        return;
    };
    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    let tick = next_tick(*last, Instant::now(), interval);
    wait_until(tick);
    *last = Some(tick);
}

/// Sleeps on a high-resolution waitable timer to about half a millisecond
/// before `tick`, then yields to it.
fn wait_until(tick: Instant) {
    const SPIN: Duration = Duration::from_micros(500);
    let left = tick.saturating_duration_since(Instant::now());
    if left > SPIN {
        let sleep = left - SPIN;
        if !timer_sleep(sleep) {
            std::thread::sleep(sleep);
        }
    }
    while Instant::now() < tick {
        std::thread::yield_now();
    }
}

/// A waitable timer of this process, high-resolution where Windows has them
/// (Windows 10 1803 and later), else a plain one; `None` if none was made.
fn timer() -> Option<usize> {
    use windows_sys::Win32::System::Threading::{
        CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, CreateWaitableTimerExW, TIMER_ALL_ACCESS,
    };
    static TIMER: OnceLock<Option<usize>> = OnceLock::new();
    *TIMER.get_or_init(|| {
        // SAFETY: plain object creation, no name or attributes.
        let made = |flags| unsafe {
            CreateWaitableTimerExW(std::ptr::null(), std::ptr::null(), flags, TIMER_ALL_ACCESS)
        };
        let high = made(CREATE_WAITABLE_TIMER_HIGH_RESOLUTION);
        let (handle, high) = if high.is_null() {
            (made(0), false)
        } else {
            (high, true)
        };
        tracing::info!(
            high_resolution = high,
            made = !handle.is_null(),
            "frame cap timer"
        );
        (!handle.is_null()).then_some(handle as usize)
    })
}

/// Sleeps `for_` on [`timer`]; whether it could.
fn timer_sleep(for_: Duration) -> bool {
    use windows_sys::Win32::Foundation::WAIT_OBJECT_0;
    use windows_sys::Win32::System::Threading::{SetWaitableTimer, WaitForSingleObject};
    let Some(timer) = timer() else {
        return false;
    };
    let timer = timer as windows_sys::Win32::Foundation::HANDLE;
    // Relative, in 100 ns units.
    let due = -i64::try_from(for_.as_nanos() / 100)
        .unwrap_or(i64::MAX)
        .max(1);
    // SAFETY: our timer, a due time on the stack, no completion routine.
    unsafe {
        SetWaitableTimer(timer, &due, 0, None, std::ptr::null(), 0) != 0
            && WaitForSingleObject(
                timer,
                u32::try_from(for_.as_millis() + 50).unwrap_or(u32::MAX),
            ) == WAIT_OBJECT_0
    }
}

/// `VICTORY_FRAME_LATENCY=<n>` (1-16): the swap chain is made with a frame
/// latency waitable object and `SetMaximumFrameLatency(n)`, and each Present
/// first waits for it. Unset: as before (no waitable object; DXGI's default of
/// three frames queued). Not for FidelityFX's frame interpolation swap chain,
/// which paces its own presents.
pub(super) fn frame_latency() -> Option<u32> {
    static LATENCY: OnceLock<Option<u32>> = OnceLock::new();
    *LATENCY.get_or_init(|| latency_of(std::env::var("VICTORY_FRAME_LATENCY").ok().as_deref()))
}

fn latency_of(value: Option<&str>) -> Option<u32> {
    value?.trim().parse().ok().filter(|n| (1..=16).contains(n))
}

/// Whether failed Presents are made up for (`VICTORY_LATENCY_OWED=0`: not,
/// as before). From the beta13 audit F3 (VIctory-AMD): the latency object
/// is a semaphore the swap chain releases once for each frame it finishes;
/// a wait takes one count, and a Present that fails queues no frame and
/// never gives it back. Each such count lost cut the latency by a frame
/// until the waits ran into their quarter-second timeout.
fn owe_waits() -> bool {
    crate::toggled!("VICTORY_LATENCY_OWED")
}

/// Whether the latency object is waited for before this Present: not while
/// a failed Present owes a wait (`owed`, one fewer of them then).
pub(super) fn owed_wait(owed: &mut u32) -> bool {
    if *owed > 0 && owe_waits() {
        *owed -= 1;
        return false;
    }
    true
}

/// After a Present: `taken`, a wait took a count before it; `queued`, the
/// Present (or its retry) succeeded. A count taken for no frame is owed.
pub(super) fn present_done(owed: &mut u32, taken: bool, queued: bool) {
    if taken && !queued && owe_waits() {
        // (At most the deepest latency asked for.)
        *owed = (*owed + 1).min(16);
    }
}

/// Waits for the swap chain's frame latency object (`handle`, from
/// [`frame_latency`]) before a Present, a quarter of a second at most.
/// Whether it was signalled (a count taken).
pub(super) fn wait_latency(handle: usize) -> bool {
    use windows_sys::Win32::Foundation::{WAIT_OBJECT_0, WAIT_TIMEOUT};
    use windows_sys::Win32::System::Threading::WaitForSingleObjectEx;
    // SAFETY: the swap chain's own waitable object, alive with it.
    let waited =
        unsafe { WaitForSingleObjectEx(handle as windows_sys::Win32::Foundation::HANDLE, 250, 1) };
    if waited == WAIT_TIMEOUT {
        static ONCE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
        if !ONCE.swap(true, std::sync::atomic::Ordering::Relaxed) {
            tracing::warn!(
                "the swap chain's frame latency object was not signalled in 250 ms (logged once)"
            );
        }
    }
    waited == WAIT_OBJECT_0
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A Present that fails after a wait took a count skips the next wait;
    /// one that succeeds, or failed without a count taken, owes nothing.
    #[test]
    fn a_failed_present_owes_one_wait() {
        let mut owed = 0;
        present_done(&mut owed, true, true);
        assert_eq!(owed, 0);
        present_done(&mut owed, false, false);
        assert_eq!(owed, 0);
        present_done(&mut owed, true, false);
        assert_eq!(owed, 1);
        assert!(!owed_wait(&mut owed));
        assert_eq!(owed, 0);
        assert!(owed_wait(&mut owed));
        for _ in 0..40 {
            present_done(&mut owed, true, false);
        }
        assert_eq!(owed, 16);
    }

    #[test]
    fn the_cap_is_read_as_frames_a_second() {
        assert_eq!(interval_of(None), None);
        assert_eq!(interval_of(Some("0")), None);
        assert_eq!(interval_of(Some("")), None);
        assert_eq!(interval_of(Some("abc")), None);
        assert_eq!(interval_of(Some("-24")), None);
        assert_eq!(interval_of(Some("5000")), None);
        assert_eq!(
            interval_of(Some("24")),
            Some(Duration::from_secs_f64(1.0 / 24.0))
        );
        assert_eq!(
            interval_of(Some(" 30 ")),
            Some(Duration::from_secs_f64(1.0 / 30.0))
        );
    }

    #[test]
    fn the_menu_changes_the_cap_while_the_game_runs() {
        set_cap("30");
        assert_eq!(
            cap_interval(),
            Some(Duration::from_nanos(nanos_of(interval_of(Some("30")))))
        );
        set_cap("");
        assert_eq!(cap_interval(), None);
        set_cap("60");
        assert_eq!(
            cap_interval().map(|i| (1.0 / i.as_secs_f64()).round()),
            Some(60.0)
        );
        set_cap("0");
        assert_eq!(cap_interval(), None);
        assert_eq!(nanos_of(None), 0);
        assert_eq!(nanos_of(Some(Duration::from_nanos(0))), 1);
    }

    #[test]
    fn ticks_keep_an_even_cadence_and_start_again_after_a_long_frame() {
        let interval = Duration::from_millis(40);
        let t0 = Instant::now();
        // The first frame goes at once.
        assert_eq!(next_tick(None, t0, interval), t0);
        // A quick frame waits for its tick.
        assert_eq!(
            next_tick(Some(t0), t0 + Duration::from_millis(10), interval),
            t0 + interval
        );
        // A little late: still on the cadence (no wait, the next tick is kept).
        assert_eq!(
            next_tick(Some(t0), t0 + Duration::from_millis(60), interval),
            t0 + interval
        );
        // More than an interval behind: from now.
        let late = t0 + Duration::from_millis(200);
        assert_eq!(next_tick(Some(t0), late, interval), late);
    }

    #[test]
    fn the_frame_latency_is_one_to_sixteen() {
        assert_eq!(latency_of(None), None);
        assert_eq!(latency_of(Some("0")), None);
        assert_eq!(latency_of(Some("2")), Some(2));
        assert_eq!(latency_of(Some(" 3")), Some(3));
        assert_eq!(latency_of(Some("17")), None);
        assert_eq!(latency_of(Some("x")), None);
    }

    #[test]
    fn a_wait_ends_at_its_tick() {
        let tick = Instant::now() + Duration::from_millis(3);
        wait_until(tick);
        assert!(Instant::now() >= tick);
    }
}
