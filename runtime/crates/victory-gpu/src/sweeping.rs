//! The once-a-second sweep (`crate::host`'s `sweep`) in bounded steps.
//!
//! From trustno1-coder/VIctory-NVIDIA PR #3858 (duckey-dev, head
//! 063d3d94e9), re-implemented on this tree. Upstream (RX 7900 XTX +
//! Ryzen 7 7800X3D, Series X native 1440p, 4-minute scripted walk, on a
//! branch with other PRs): frames over 100 ms ~25 a run -> 0-2; the
//! texture sweep (`crate::resource::let_go_idle`) took 55-81 ms a sweep
//! while the card was at its room line (it walked and sorted all
//! 46,000-77,000 textures under the table's lock on the submitting thread),
//! 7-10 ms settled. No FPS figure.
//!
//! What is here needs no device: a walk over part of a table from where the
//! last one stopped, under a count and a clock ([`walk`]); the extra parts
//! of a sweep run in turn ([`in_turn`]); the time each part took, for the
//! frame-rate report ([`line`]).
//!
//! Switches (all opt-in here: a bounded sweep lets go of fewer idle host
//! copies a second over the card's line, which can change the room left for
//! new textures; upstream they are on unless `=0`):
//! `VICTORY_SWEEP_BOUNDED=1` (the texture sweep's walk over the line in
//! windows, under the clock), `VICTORY_SWEEP_SPREAD=1` (the windows and
//! staging buffers' sweep and the slot eviction in turn, while the budget
//! lasts). Number: `VICTORY_SWEEP_BUDGET_MS` (3; 1 to 1,000).
#![cfg_attr(not(windows), allow(dead_code))]

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

/// Entries a bounded walk looks at, at most, in one sweep: as the part of
/// the table the sweep looks at while textures are kept for minutes.
pub(crate) const PART: usize = 8192;

/// A walk reads the clock every this many entries: a look at an entry is
/// tens of nanoseconds, the clock 25.
pub(crate) const CLOCK_EVERY: usize = 64;

/// How long a copy found still held (by a slot, a list) or written by the
/// host is passed over by the bounded sweep before it is looked at again.
pub(crate) const HELD_MS: u64 = 5_000;

/// Whether the texture sweep's walks over the card's line are bounded
/// (`VICTORY_SWEEP_BOUNDED=1`; off: all of the table, sorted, as before).
pub(crate) fn bounded() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("VICTORY_SWEEP_BOUNDED").is_some_and(|v| v == "1"))
}

/// Whether the sweep's extra parts run in turn while its budget lasts
/// (`VICTORY_SWEEP_SPREAD=1`; off: all at every sweep, as before).
pub(crate) fn spread() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("VICTORY_SWEEP_SPREAD").is_some_and(|v| v == "1"))
}

/// Where a [`walk`] stopped.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Walked {
    /// Entries looked at.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) looked: usize,
    /// The key to go on from at the next walk (0 once the end was reached).
    pub(crate) resume: usize,
    /// The walk reached the table's end: the next starts at its beginning.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) wrapped: bool,
    /// The walk stopped as its time was up.
    pub(crate) timed_out: bool,
}

/// Walks `keys` (a table's keys in order, from where the last walk stopped)
/// and gives each to `visit`, at most `most` of them, until `out_of_time`
/// says so (asked every [`CLOCK_EVERY`] entries, never before the first).
pub(crate) fn walk(
    keys: impl IntoIterator<Item = usize>,
    most: usize,
    mut out_of_time: impl FnMut() -> bool,
    mut visit: impl FnMut(usize),
) -> Walked {
    let mut w = Walked {
        looked: 0,
        resume: 0,
        wrapped: false,
        timed_out: false,
    };
    for key in keys {
        if w.looked >= most {
            w.resume = key;
            return w;
        }
        if w.looked > 0 && w.looked.is_multiple_of(CLOCK_EVERY) && out_of_time() {
            w.resume = key;
            w.timed_out = true;
            return w;
        }
        w.looked += 1;
        visit(key);
    }
    w.wrapped = true;
    w
}

/// Runs the `parts` extra parts of a sweep in turn, from `start`: `run(part)`
/// says whether that part did work; once one has, the next runs only while
/// `more()` (time left). Returns the part the next sweep starts from: the
/// first not run, or with all run the one after `start`. So with each part
/// costly, one a sweep and each at least every `parts` sweeps; with each
/// cheap, all at every sweep, as before.
pub(crate) fn in_turn(
    start: usize,
    parts: usize,
    mut more: impl FnMut() -> bool,
    mut run: impl FnMut(usize) -> bool,
) -> usize {
    if parts == 0 {
        return 0;
    }
    let mut worked = false;
    for i in 0..parts {
        let part = (start + i) % parts;
        if worked && !more() {
            return part;
        }
        worked |= run(part);
    }
    (start + 1) % parts
}

/// The parts of a sweep, timed apart.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Part {
    /// What comes first: residency, spare trims, the pool's room.
    Light,
    /// The pipeline library's trim.
    Pipeline,
    /// Copies of windows of title memory (`crate::shadow::let_go_idle`).
    Shadow,
    /// Staging buffers of textures (`crate::texture::let_go_idle`).
    Staging,
    /// Host copies of textures the title fills (`crate::resource::let_go_idle`).
    Resource,
    /// The slot eviction (`VICTORY_SLOT_EVICT=1`).
    SlotEvict,
    /// The sweep as a whole.
    Whole,
}

const PARTS: usize = 7;
const NAMES: [&str; PARTS] = [
    "first",
    "pipelines",
    "windows",
    "staging",
    "textures",
    "slot eviction",
    "whole",
];

/// Per part since the last line: calls, microseconds in all, the longest,
/// walks stopped at the time budget.
static TOOK: [[AtomicU64; 4]; PARTS] = [const { [const { AtomicU64::new(0) }; 4] }; PARTS];

/// A walk of the sweep running now stopped at its budget.
static HIT: AtomicBool = AtomicBool::new(false);

/// `part` ran from `since` to now.
pub(crate) fn took(part: Part, since: std::time::Instant) {
    let us = since.elapsed().as_micros() as u64;
    let row = &TOOK[part as usize];
    row[0].fetch_add(1, Relaxed);
    row[1].fetch_add(us, Relaxed);
    row[2].fetch_max(us, Relaxed);
}

/// A walk of `part` stopped as its time was up.
pub(crate) fn hit_budget(part: Part) {
    TOOK[part as usize][3].fetch_add(1, Relaxed);
    HIT.store(true, Relaxed);
}

/// The sweep that began at `since` ends: timed as a whole, and counted as
/// one that hit its budget if a walk of it did.
pub(crate) fn swept(since: std::time::Instant) {
    took(Part::Whole, since);
    if HIT.swap(false, Relaxed) {
        TOOK[Part::Whole as usize][3].fetch_add(1, Relaxed);
    }
}

/// The line's text from the counts since the last (`[calls, us, longest us,
/// stopped]` per [`Part`]); `None` when no sweep ran.
fn text(took: [[u64; 4]; PARTS], budget_ms: u64) -> Option<String> {
    let whole = took[Part::Whole as usize];
    if whole[0] == 0 {
        return None;
    }
    let ms = |us: u64| us as f64 / 1e3;
    let parts: Vec<String> = (0..PARTS - 1)
        .filter(|&i| took[i][0] > 0)
        .map(|i| {
            let [calls, us, longest, stopped] = took[i];
            let stopped = if stopped > 0 {
                format!(", {stopped} stopped at the budget")
            } else {
                String::new()
            };
            format!(
                "{} {calls}x longest {:.1} all {:.1}{stopped}",
                NAMES[i],
                ms(longest),
                ms(us)
            )
        })
        .collect();
    Some(format!(
        "the sweep since the last line: {} sweeps, the longest {:.1} ms, {:.1} ms in all, {} with a walk stopped at the time \
         budget ({budget_ms} ms, VICTORY_SWEEP_BUDGET_MS; bounded {}, spread {}); by part (ms): {}",
        whole[0],
        ms(whole[2]),
        ms(whole[1]),
        whole[3],
        u8::from(bounded()),
        u8::from(spread()),
        parts.join("; ")
    ))
}

/// For the frame-rate report: the time of each part of the sweep since the
/// last line.
pub(crate) fn line() {
    let took = TOOK
        .each_ref()
        .map(|row| row.each_ref().map(|n| n.swap(0, Relaxed)));
    if let Some(text) = text(took, budget_ms()) {
        tracing::info!("{text}");
    }
}

/// `VICTORY_SWEEP_BUDGET_MS` (3; 1 to 1,000): the time a bounded walk of
/// the sweep may take.
pub(crate) fn budget_ms() -> u64 {
    static MS: std::sync::OnceLock<u64> = std::sync::OnceLock::new();
    *MS.get_or_init(|| budget_from(std::env::var("VICTORY_SWEEP_BUDGET_MS").ok().as_deref()))
}

fn budget_from(value: Option<&str>) -> u64 {
    value
        .and_then(|v| v.trim().parse().ok())
        .unwrap_or(3u64)
        .clamp(1, 1000)
}

/// [`budget_ms`] as a duration.
pub(crate) fn budget() -> std::time::Duration {
    std::time::Duration::from_millis(budget_ms())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_walk_stops_at_its_count_and_goes_on_from_there() {
        let keys: Vec<usize> = (10..30).collect();
        let mut seen = Vec::new();
        let w = walk(keys.iter().copied(), 5, || false, |k| seen.push(k));
        assert_eq!(seen, vec![10, 11, 12, 13, 14]);
        assert_eq!(
            (w.looked, w.resume, w.wrapped, w.timed_out),
            (5, 15, false, false)
        );
        let w = walk(
            keys.iter().copied().filter(|&k| k >= w.resume),
            100,
            || false,
            |_| {},
        );
        assert_eq!((w.looked, w.resume, w.wrapped), (15, 0, true));
    }

    #[test]
    fn a_walk_reads_the_clock_every_so_often_and_never_before_the_first() {
        let mut asked = 0;
        let w = walk(
            0..1000usize,
            usize::MAX,
            || {
                asked += 1;
                true
            },
            |_| {},
        );
        assert_eq!(asked, 1);
        assert_eq!(
            (w.looked, w.resume, w.timed_out, w.wrapped),
            (CLOCK_EVERY, CLOCK_EVERY, true, false)
        );
        let w = walk(0..1usize, usize::MAX, || true, |_| {});
        assert_eq!((w.looked, w.wrapped, w.timed_out), (1, true, false));
    }

    #[test]
    fn parts_in_turn_run_all_while_cheap_and_one_while_costly() {
        // Cheap: all run, the next sweep starts one further on.
        let mut ran = Vec::new();
        let next = in_turn(
            0,
            2,
            || true,
            |p| {
                ran.push(p);
                true
            },
        );
        assert_eq!((ran, next), (vec![0, 1], 1));
        // Out of time after the first that worked: one a sweep, in turn.
        let mut ran = Vec::new();
        let next = in_turn(
            1,
            2,
            || false,
            |p| {
                ran.push(p);
                true
            },
        );
        assert_eq!((ran, next), (vec![1], 0));
        // A part with nothing to do does not use up the turn.
        let mut ran = Vec::new();
        let next = in_turn(
            0,
            2,
            || false,
            |p| {
                ran.push(p);
                p == 1
            },
        );
        assert_eq!((ran, next), (vec![0, 1], 1));
        assert_eq!(in_turn(0, 0, || true, |_| true), 0);
    }

    #[test]
    fn the_budget_is_three_ms_unless_set_and_clamped() {
        assert_eq!(budget_from(None), 3);
        assert_eq!(budget_from(Some("x")), 3);
        assert_eq!(budget_from(Some("0")), 1);
        assert_eq!(budget_from(Some(" 8 ")), 8);
        assert_eq!(budget_from(Some("99999")), 1000);
    }

    #[test]
    fn the_line_names_the_parts_that_ran() {
        let mut took = [[0u64; 4]; PARTS];
        assert!(text(took, 3).is_none());
        took[Part::Whole as usize] = [2, 9000, 6000, 1];
        took[Part::Resource as usize] = [2, 5000, 4000, 1];
        let line = text(took, 3).unwrap();
        assert!(line.contains("2 sweeps"), "{line}");
        assert!(
            line.contains("textures 2x longest 4.0 all 5.0, 1 stopped at the budget"),
            "{line}"
        );
        assert!(!line.contains("windows"), "{line}");
    }
}
