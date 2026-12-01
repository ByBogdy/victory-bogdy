//! `VICTORY_REFRESH_ADAPTIVE=1` (opt-in): how a host copy's refresh of
//! several scattered runs of title memory is copied, chosen by measurement.
//!
//! From Marvisak/VIctory PR #3916 (`shadow/policy.rs`, GPL-3.0-or-later;
//! merged in Jineggegg/VIctory #7): a refresh of many scattered changed runs
//! was copied one run at a time on the submitting thread. Upstream's policy
//! measures, per size class, what each way of copying took per byte, and
//! leaves the fixed copy only for a measured gain of at least 15 %; a way
//! that measures no better is not tried again for 64 refreshes of the class,
//! doubled each time in a row (up to 4096), and the fixed copy is measured
//! again every 32 refreshes of the class.
//!
//! Re-implemented on our `Shadow::take_all`, which already spreads refreshes
//! of 1 MiB or more over the kept threads: only the refreshes below that,
//! of two runs or more, reach the policy, and its only other way is
//! `Parallel` (the runs over at most `VICTORY_REFRESH_ADAPTIVE_THREADS`
//! threads, the caller included: 3 by default, 2 to 4, because on a 6-core
//! Zen 2 the kept threads compete with the list threads). Upstream's
//! `Merged` and `Whole` (reads through scratch across gaps) are not ported:
//! our refresh compares and sends per run, and bridging gaps would read
//! pages the watch never asked about. Every run is still taken exactly as
//! before, by the same code: only the threads that take them change.

use std::sync::Mutex;

/// How a refresh's runs are copied.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Way {
    /// One run after another on the calling thread, as before.
    Fixed,
    /// The runs spread over a few threads.
    Parallel,
}

/// Size classes: log2 of the bytes (up to 1 MiB) by log2 of the runs.
const BYTE_CLASSES: usize = 21;
const RUN_CLASSES: usize = 12;
/// The fixed copy is measured again after this many refreshes of a class.
const FIXED_AGAIN: u32 = 32;
/// A way that measured no better is left alone this many refreshes first.
const BACKOFF_FIRST: u32 = 64;
const BACKOFF_MOST: u32 = 4096;
/// Another way must measure at most this share of the fixed copy's cost.
const GAIN: f64 = 0.85;

/// What is known of one size class.
#[derive(Clone, Copy, Debug, Default)]
struct Class {
    /// Nanoseconds per byte of each way (smoothed), 0 if not measured.
    fixed: f64,
    parallel: f64,
    /// Fixed measurements so far, and refreshes since the last one.
    fixed_seen: u32,
    since_fixed: u32,
    /// Refreshes left before `Parallel` is tried again, and the next wait.
    wait: u32,
    backoff: u32,
}

/// The policy's state: one [`Class`] per size class.
pub(crate) struct Policy {
    classes: Vec<Class>,
}

impl Default for Policy {
    fn default() -> Self {
        Self {
            classes: vec![Class::default(); BYTE_CLASSES * RUN_CLASSES],
        }
    }
}

fn log2(n: usize) -> usize {
    (usize::BITS - n.max(1).leading_zeros() - 1) as usize
}

/// The class of a refresh of `bytes` in `runs` runs.
fn class_of(bytes: usize, runs: usize) -> usize {
    log2(bytes).min(BYTE_CLASSES - 1) * RUN_CLASSES + log2(runs).min(RUN_CLASSES - 1)
}

/// Refreshes the policy never sees: one run, or fewer than 8 KiB pages'
/// worth (32 KiB), copied exactly as before.
pub(crate) fn eligible(bytes: usize, runs: usize) -> bool {
    runs >= 2 && bytes >= 32 << 10
}

impl Policy {
    /// The way to copy a refresh of `bytes` in `runs` runs.
    pub(crate) fn choose(&mut self, bytes: usize, runs: usize) -> Way {
        let c = &mut self.classes[class_of(bytes, runs)];
        c.since_fixed = c.since_fixed.saturating_add(1);
        if c.fixed_seen < 2 || c.since_fixed > FIXED_AGAIN {
            return Way::Fixed;
        }
        if c.wait > 0 {
            c.wait -= 1;
            return Way::Fixed;
        }
        // Not measured yet (or its wait ran out): tried once, if there are
        // runs enough to spread.
        if c.parallel == 0.0 {
            return if runs >= 4 { Way::Parallel } else { Way::Fixed };
        }
        if c.parallel <= c.fixed * GAIN {
            Way::Parallel
        } else {
            Way::Fixed
        }
    }

    /// `way` took `nanos` for a refresh of `bytes` in `runs` runs.
    pub(crate) fn measured(&mut self, way: Way, bytes: usize, runs: usize, nanos: u64) {
        let c = &mut self.classes[class_of(bytes, runs)];
        let per = (nanos as f64 / bytes.max(1) as f64).clamp(1e-6, 1e6);
        let smooth = |old: f64| {
            if old == 0.0 {
                per
            } else {
                old * 0.75 + per * 0.25
            }
        };
        match way {
            Way::Fixed => {
                c.fixed = smooth(c.fixed);
                c.fixed_seen = c.fixed_seen.saturating_add(1);
                c.since_fixed = 0;
            }
            Way::Parallel => {
                c.parallel = smooth(c.parallel);
                if c.fixed > 0.0 && c.parallel > c.fixed * GAIN {
                    // No clear gain: left alone a while, longer each time.
                    c.backoff = if c.backoff == 0 {
                        BACKOFF_FIRST
                    } else {
                        (c.backoff * 2).min(BACKOFF_MOST)
                    };
                    c.wait = c.backoff;
                    c.parallel = 0.0;
                } else {
                    c.backoff = 0;
                }
            }
        }
    }
}

/// The process's policy.
pub(crate) static POLICY: Mutex<Option<Policy>> = Mutex::new(None);

/// Refreshes copied each way since the start (fixed, parallel).
pub(crate) static CHOSEN: [std::sync::atomic::AtomicU64; 2] =
    [const { std::sync::atomic::AtomicU64::new(0) }; 2];

/// `VICTORY_REFRESH_ADAPTIVE=1`.
pub(crate) fn on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| {
        let on = std::env::var_os("VICTORY_REFRESH_ADAPTIVE").is_some_and(|v| v == "1");
        if on {
            tracing::info!(
                threads = threads(),
                "VICTORY_REFRESH_ADAPTIVE=1: refreshes of several runs are spread over threads where measured cheaper (Marvisak #3916)"
            );
        }
        on
    })
}

/// `VICTORY_REFRESH_ADAPTIVE_THREADS=<n>`: the threads a parallel refresh
/// takes, the caller included (2 to 4; 3 if unset).
pub(crate) fn threads() -> usize {
    static N: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
    *N.get_or_init(|| {
        threads_from(
            std::env::var("VICTORY_REFRESH_ADAPTIVE_THREADS")
                .ok()
                .as_deref(),
        )
    })
}

fn threads_from(text: Option<&str>) -> usize {
    text.and_then(|v| v.trim().parse::<usize>().ok())
        .map_or(3, |n| n.clamp(2, 4))
}

/// The way for a refresh (the lock is never held across a copy).
pub(crate) fn choose(bytes: usize, runs: usize) -> Way {
    let way = POLICY
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get_or_insert_with(Policy::default)
        .choose(bytes, runs);
    CHOSEN[usize::from(way == Way::Parallel)].fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    way
}

/// Notes what a refresh took.
pub(crate) fn measured(way: Way, bytes: usize, runs: usize, nanos: u64) {
    POLICY
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get_or_insert_with(Policy::default)
        .measured(way, bytes, runs, nanos);
}

#[cfg(test)]
mod tests {
    use super::{BACKOFF_FIRST, FIXED_AGAIN, Policy, Way, eligible, threads_from};

    const BYTES: usize = 256 << 10;
    const RUNS: usize = 40;

    /// The fixed copy is measured twice before anything else is tried.
    #[test]
    fn fixed_is_measured_first() {
        let mut p = Policy::default();
        for _ in 0..2 {
            assert_eq!(p.choose(BYTES, RUNS), Way::Fixed);
            p.measured(Way::Fixed, BYTES, RUNS, 1_000_000);
        }
        assert_eq!(p.choose(BYTES, RUNS), Way::Parallel);
    }

    /// A clear measured gain is kept, and the fixed copy is still measured
    /// again every so often.
    #[test]
    fn a_measured_gain_is_kept() {
        let mut p = Policy::default();
        for _ in 0..2 {
            p.choose(BYTES, RUNS);
            p.measured(Way::Fixed, BYTES, RUNS, 1_000_000);
        }
        assert_eq!(p.choose(BYTES, RUNS), Way::Parallel);
        p.measured(Way::Parallel, BYTES, RUNS, 500_000);
        let mut fixed = 0;
        for _ in 0..200 {
            let way = p.choose(BYTES, RUNS);
            let took = if way == Way::Fixed {
                1_000_000
            } else {
                500_000
            };
            fixed += usize::from(way == Way::Fixed);
            p.measured(way, BYTES, RUNS, took);
        }
        assert!(
            fixed > 0 && fixed <= 200 / FIXED_AGAIN as usize + 1,
            "{fixed}"
        );
    }

    /// A small gain keeps the fixed copy, and a way that is no better is
    /// tried ever more rarely.
    #[test]
    fn no_clear_gain_backs_off() {
        let mut p = Policy::default();
        for _ in 0..2 {
            p.choose(BYTES, RUNS);
            p.measured(Way::Fixed, BYTES, RUNS, 1_000_000);
        }
        let mut tries = 0;
        for _ in 0..2000 {
            let way = p.choose(BYTES, RUNS);
            let took = if way == Way::Fixed {
                1_000_000
            } else {
                950_000
            };
            tries += usize::from(way == Way::Parallel);
            p.measured(way, BYTES, RUNS, took);
        }
        // 64, 128, 256, 512, 1024 refreshes apart: a handful of tries.
        assert!(tries <= 2000 / BACKOFF_FIRST as usize, "{tries}");
        assert!(tries >= 2, "{tries}");
    }

    /// Small refreshes and single runs never reach the policy; too few runs
    /// are not spread.
    #[test]
    fn small_refreshes_stay_fixed() {
        assert!(!eligible(1 << 20, 1));
        assert!(!eligible(16 << 10, 8));
        assert!(eligible(64 << 10, 2));
        let mut p = Policy::default();
        for _ in 0..2 {
            p.choose(BYTES, 2);
            p.measured(Way::Fixed, BYTES, 2, 1_000_000);
        }
        assert_eq!(p.choose(BYTES, 2), Way::Fixed);
    }

    /// Garbage timings stay finite.
    #[test]
    fn garbage_stays_finite() {
        let mut p = Policy::default();
        for i in 0..10_000u64 {
            let way = p.choose(BYTES, RUNS);
            p.measured(way, BYTES, RUNS, i.wrapping_mul(0x9E37_79B9_7F4A_7C15));
        }
        assert!(
            p.classes
                .iter()
                .all(|c| c.fixed.is_finite() && c.parallel.is_finite())
        );
    }

    #[test]
    fn threads_are_capped() {
        assert_eq!(threads_from(None), 3);
        assert_eq!(threads_from(Some("1")), 2);
        assert_eq!(threads_from(Some("12")), 4);
        assert_eq!(threads_from(Some("x")), 3);
    }
}
