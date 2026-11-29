//! `VICTORY_BVH_READY_SKIP=1` (off by default; third review C, 2.2 and fix
//! 2): [`Memory::ready`] gives a place to every page of its range that can
//! have one. Unset, it stops at the first page that cannot (not committed
//! yet, refused this frame, no arena, ...), and every page after that one is
//! left without a copy for the dispatch: the builder reads zeros there and
//! its stores are dropped, and with a page refused once refused for the
//! rest of the frame, so is the rest of the range for every later dispatch
//! of the frame. Streaming commits memory exactly around a level's arrival.
//!
//! Counted whatever the switch says (a few additions on the CPU), one line
//! every five seconds when a range stopped early: ranges asked of more than
//! one page, those that stopped before their end (of them inside a view the
//! builder writes), the pages after the stop (unset: left out; set: of them
//! given a place all the same, and still without one), and why the page
//! that stopped each range had none.

use super::*;

pub(super) fn on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| {
        let on = std::env::var_os("VICTORY_BVH_READY_SKIP").is_some_and(|v| v == "1");
        if on {
            tracing::info!(
                "VICTORY_BVH_READY_SKIP=1: a builder's range is made ready past a page that cannot be, not only up to it"
            );
        }
        on
    })
}

/// Seconds between report lines.
const EVERY: f64 = 5.0;

/// Since the last line.
#[derive(Default)]
pub(super) struct Tally {
    from: Option<std::time::Instant>,
    /// Ranges of more than one page asked; of them stopped before their end,
    /// and those inside a view the builder writes.
    ranges: u64,
    stopped: u64,
    stopped_written: u64,
    /// Pages after the stops; with the switch, of them given a place.
    after: u64,
    after_written: u64,
    mapped: u64,
    /// The page that stopped a range: why it had no place ([`Why::index`]).
    why: [u64; Why::ALL.len()],
}

impl Tally {
    /// A range `[first, last]` (pages) whose making ready stopped at `stop`
    /// (`last + 1`: it did not) for `why`; `written`: a view the builder
    /// writes.
    pub(super) fn range(
        &mut self,
        first: u64,
        last: u64,
        stop: u64,
        why: Option<Why>,
        written: bool,
    ) {
        if last <= first {
            return;
        }
        self.ranges += 1;
        if stop > last {
            return;
        }
        let after = last - stop;
        self.stopped += 1;
        self.after += after;
        if written {
            self.stopped_written += 1;
            self.after_written += after;
        }
        // (A path that says no without a reason would be a new one: counted
        // as no arena, the last.)
        self.why[why.unwrap_or(Why::NoArena).index()] += 1;
    }
}

impl Memory {
    /// Pages `(stop, last]` after a page `ready` could not map: given a place
    /// where one can be had (with the switch), and brought up by runs.
    pub(super) fn ready_past(&mut self, stop: u64, last: u64) {
        let mut run = None;
        for page in stop + 1..=last {
            if self.map(page) {
                self.ready_skip.mapped += 1;
                run = run.or(Some(page));
            } else if let Some(first) = run.take() {
                self.bring(first, page);
            }
        }
        if let Some(first) = run {
            self.bring(first, last + 1);
        }
    }

    /// Every five seconds, when a range stopped early: the line.
    pub(super) fn report_ready_skip(&mut self) {
        let now = std::time::Instant::now();
        let since = *self.ready_skip.from.get_or_insert(now);
        let seconds = now.duration_since(since).as_secs_f64();
        if seconds < EVERY {
            return;
        }
        let t = std::mem::take(&mut self.ready_skip);
        self.ready_skip.from = Some(now);
        if t.stopped == 0 {
            return;
        }
        let why: Vec<String> = Why::ALL
            .iter()
            .zip(t.why)
            .filter(|(_, n)| *n > 0)
            .map(|(w, n)| format!("{} {n}", w.name()))
            .collect();
        tracing::info!(
            "bvh ready skip (VICTORY_BVH_READY_SKIP {}) in the last {seconds:.1} s: ranges of more than one page made ready {}; stopped at a page \
             that could not be mapped {} (in views the builder writes {}); pages after the stop {} (in written views {}), {} ({} given a place past it, \
             {} still without one); why the stopping page had none: {}",
            u8::from(on()),
            t.ranges,
            t.stopped,
            t.stopped_written,
            t.after,
            t.after_written,
            if on() {
                "made ready past the stop"
            } else {
                "left without a copy"
            },
            t.mapped,
            t.after - t.mapped,
            why.join(", ")
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_range_that_stops_counts_what_comes_after() {
        let mut t = Tally::default();
        // One page: not a range; one that did not stop.
        t.range(5, 5, 5, Some(Why::NotCommitted), false);
        t.range(5, 8, 9, None, false);
        assert_eq!((t.ranges, t.stopped), (1, 0));
        // Stopped at its second page of four, in a written view; at its
        // first, for no reason told.
        t.range(10, 13, 11, Some(Why::NotCommitted), true);
        t.range(20, 21, 20, None, false);
        assert_eq!((t.ranges, t.stopped, t.stopped_written), (3, 2, 1));
        assert_eq!((t.after, t.after_written), (2 + 1, 2));
        assert_eq!(t.why[Why::NotCommitted.index()], 1);
        assert_eq!(t.why[Why::NoArena.index()], 1);
    }
}
