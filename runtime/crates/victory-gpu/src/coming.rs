//! DirectStorage writes in flight into title memory, so that a texture upload
//! does not read (and keep) half-written bytes (`VICTORY_COMING_WAITS=1`; off).
//!
//! Adapted from ReTerryDavis/ReVIctory `cac3d3c7` (GPL-3.0-or-later), where
//! the same spans live in its soft-page table (`soft.rs`). This tree has no
//! soft-page table: the spans are kept here, told by `victory_hle`'s
//! DirectStorage page writes alone, and nothing is tracked with the switch off.
//!
//! Beta21 tune: the writes under way are kept as spans (one entry a write,
//! not one map entry a 4 KiB page), and the writes begun since a read was
//! marked are found exactly in a ring of the last [`RING`] spans begun, in
//! order. More than that since the mark (the ring wrapped) used to count as
//! a race, a false one under heavy streaming that threw the read away; now
//! the read is kept and the overflow counted ([`COMING_READ`]`[3]`).

use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};

/// The granule spans are kept in.
const PAGE: usize = 4096;

/// Spans begun that are kept for [`coming_since`].
const RING: usize = 4096;

struct State {
    /// Writes under way: `(first page, end page, id)`.
    active: Vec<(usize, usize, u64)>,
    /// The spans begun, `(first page, end page, seq)`, oldest overwritten
    /// first; `next` is the slot the next one takes.
    ring: Vec<(usize, usize, u64)>,
    next: usize,
}

static STATE: Mutex<State> = Mutex::new(State {
    active: Vec::new(),
    ring: Vec::new(),
    next: 0,
});
/// Writes under way (a fast "none" without the lock).
static IN_FLIGHT: AtomicUsize = AtomicUsize::new(0);
/// Writes begun since the start ([`coming_mark`]); changed under the lock.
static SEQ: AtomicU64 = AtomicU64::new(0);

/// Since the start, counted with the switch on only: texture reads that met
/// bytes coming in before they began (`[0]`), reads left for a later look
/// (`[1]`, both kinds), reads done and then thrown away because a write
/// raced them (`[2]`), and checks that could not tell because more writes
/// began during the read than the ring keeps (`[3]`: the read was kept).
pub(crate) static COMING_READ: [AtomicU64; 4] = [const { AtomicU64::new(0) }; 4];
/// Microseconds spent on reads thrown away ([`COMING_READ`]`[2]`).
pub(crate) static COMING_WASTED_US: AtomicU64 = AtomicU64::new(0);

/// Whether texture uploads wait for DirectStorage writes into their memory
/// (`VICTORY_COMING_WAITS=1`; off). ReVIctory ships it on. It may change
/// while the title runs (`VICTORY_AB`, diagnostics builds): a write marked
/// while on is unmarked when it ends whatever the switch is then.
pub fn coming_waits() -> bool {
    #[cfg(windows)]
    {
        crate::asked_for!("VICTORY_COMING_WAITS")
    }
    #[cfg(not(windows))]
    {
        false
    }
}

/// Bytes come into the spans it was made for until it is dropped
/// ([`title_memory_coming`]).
#[must_use]
pub struct Coming(Vec<u64>);

impl Drop for Coming {
    fn drop(&mut self) {
        if self.0.is_empty() {
            return;
        }
        let mut state = STATE.lock().unwrap_or_else(|e| e.into_inner());
        for id in &self.0 {
            if let Some(at) = state.active.iter().position(|a| a.2 == *id) {
                state.active.swap_remove(at);
            }
        }
        IN_FLIGHT.fetch_sub(1, Ordering::SeqCst);
    }
}

/// Bytes are about to be written into `ranges` (`(address, bytes)` of title
/// memory) until what is returned is dropped. Nothing is kept with
/// [`coming_waits`] off.
pub fn title_memory_coming(ranges: &[(usize, usize)]) -> Coming {
    if !coming_waits() {
        return Coming(Vec::new());
    }
    mark(ranges)
}

fn mark(ranges: &[(usize, usize)]) -> Coming {
    let spans: Vec<(usize, usize)> = ranges
        .iter()
        .filter(|r| r.1 > 0)
        .map(|&(at, len)| (at / PAGE, at.saturating_add(len).div_ceil(PAGE)))
        .collect();
    if spans.is_empty() {
        return Coming(Vec::new());
    }
    let mut ids = Vec::with_capacity(spans.len());
    let mut state = STATE.lock().unwrap_or_else(|e| e.into_inner());
    // One sequence number for the write, taken under the lock: the ring is
    // in order of it.
    let seq = SEQ.load(Ordering::SeqCst) + 1;
    for &(first, last) in &spans {
        // Ids of spans under way: the write's sequence and its span's index.
        let id = (seq << 16) | (ids.len() as u64 & 0xffff);
        state.active.push((first, last, id));
        ids.push(id);
        if state.ring.len() < RING {
            state.ring.push((first, last, seq));
        } else {
            let slot = state.next;
            state.ring[slot] = (first, last, seq);
        }
        state.next = (state.next + 1) % RING;
    }
    IN_FLIGHT.fetch_add(1, Ordering::SeqCst);
    SEQ.store(seq, Ordering::SeqCst);
    Coming(ids)
}

/// Whether bytes are coming into a page of `[start, end)` now.
pub(crate) fn coming(start: usize, end: usize) -> bool {
    if IN_FLIGHT.load(Ordering::SeqCst) == 0 {
        return false;
    }
    let (first, last) = (start / PAGE, end.div_ceil(PAGE));
    let state = STATE.lock().unwrap_or_else(|e| e.into_inner());
    state.active.iter().any(|&(f, l, _)| f < last && l > first)
}

/// Taken before a texture's memory is looked at ([`coming_now`]) and read:
/// the writes begun so far, and when (for the time a thrown-away read cost).
#[derive(Clone, Copy)]
pub(crate) struct Mark {
    seq: u64,
    at: Option<std::time::Instant>,
}

pub(crate) fn coming_mark() -> Mark {
    Mark {
        seq: SEQ.load(Ordering::SeqCst),
        at: coming_waits().then(std::time::Instant::now),
    }
}

/// What [`coming_since`] found.
#[derive(Debug, PartialEq, Eq)]
enum Since {
    Clear,
    Raced,
    /// More writes began than the ring keeps: not known.
    Overflow,
}

/// Whether bytes are coming into `[start, end)` now, or began coming into a
/// page of it after `before` ([`coming_mark`]).
fn coming_since(start: usize, end: usize, before: u64) -> Since {
    if IN_FLIGHT.load(Ordering::SeqCst) == 0 && SEQ.load(Ordering::SeqCst) == before {
        return Since::Clear;
    }
    let (first, last) = (start / PAGE, end.div_ceil(PAGE));
    let overlaps = |f: usize, l: usize| f < last && l > first;
    let state = STATE.lock().unwrap_or_else(|e| e.into_inner());
    if state.active.iter().any(|&(f, l, _)| overlaps(f, l)) {
        return Since::Raced;
    }
    // Newest first, while begun after the mark.
    let len = state.ring.len();
    for back in 1..=len {
        let (f, l, seq) = state.ring[(state.next + RING - back) % RING];
        if seq <= before {
            return Since::Clear;
        }
        if overlaps(f, l) {
            return Since::Raced;
        }
    }
    // Every kept span is newer than the mark: one older than those may
    // have touched it. Only a full ring can have lost one.
    if len == RING && SEQ.load(Ordering::SeqCst) > before {
        Since::Overflow
    } else {
        Since::Clear
    }
}

/// A texture's memory at `[start, end)`, read since `mark`, met bytes coming
/// in, or raced a write begun since: counted (with the time the read took),
/// and the caller leaves it for a later look. Not known (too many writes
/// since): kept, and counted.
pub(crate) fn raced(start: usize, end: usize, mark: Mark) -> bool {
    if !coming_waits() {
        return false;
    }
    match coming_since(start, end, mark.seq) {
        Since::Clear => false,
        Since::Overflow => {
            COMING_READ[3].fetch_add(1, Ordering::Relaxed);
            false
        }
        Since::Raced => {
            COMING_READ[1].fetch_add(1, Ordering::Relaxed);
            COMING_READ[2].fetch_add(1, Ordering::Relaxed);
            if let Some(at) = mark.at {
                COMING_WASTED_US.fetch_add(at.elapsed().as_micros() as u64, Ordering::Relaxed);
            }
            true
        }
    }
}

/// Whether a texture at `[start, end)` is left for later before it is read:
/// bytes are coming into it now.
pub(crate) fn coming_now(start: usize, end: usize) -> bool {
    if !coming_waits() || !coming(start, end) {
        return false;
    }
    COMING_READ[0].fetch_add(1, Ordering::Relaxed);
    COMING_READ[1].fetch_add(1, Ordering::Relaxed);
    true
}

/// The periodic line (`VICTORY_COMING_WAITS=1` only): totals since the last
/// one, reset.
pub(crate) fn line(frames: f64) {
    if !coming_waits() {
        return;
    }
    let [before, later, discarded, overflow] =
        [0, 1, 2, 3].map(|i| COMING_READ[i].swap(0, Ordering::Relaxed));
    let wasted = COMING_WASTED_US.swap(0, Ordering::Relaxed) as f64 / 1000.0;
    if later + overflow > 0 {
        tracing::info!(
            "texture reads and DirectStorage writes over {frames:.0} frames (VICTORY_COMING_WAITS): {later} left for a later look, \
             {before} of them met a write before reading, {discarded} raced one and were thrown away \
             ({wasted:.1} ms of reading, {:.2} ms a frame); {overflow} could not be told (too many writes \
             during the read) and were kept",
            wasted / frames.max(1.0)
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Distinct addresses per test: the tables are process-wide. Tests that
    // read the ring take turns (one of them wraps it).
    static RING_TURN: Mutex<()> = Mutex::new(());
    #[test]
    fn should_catch_in_flight_and_finished_overlapping_writes() {
        let _turn = RING_TURN.lock().unwrap_or_else(|e| e.into_inner());
        let base = 0x7_0000_0000usize;
        let other = 0x7_1000_0000usize;
        let before = SEQ.load(Ordering::SeqCst);
        assert!(!coming(base, base + PAGE));

        let guard = mark(&[(base, PAGE)]);
        assert!(coming(base, base + PAGE));
        assert_eq!(coming_since(base, base + PAGE, before), Since::Raced);
        assert!(!coming(other, other + PAGE));
        drop(guard);

        assert!(!coming(base, base + PAGE));
        assert_eq!(
            coming_since(base, base + PAGE, before),
            Since::Raced,
            "a write that finished during the read"
        );
        let after = SEQ.load(Ordering::SeqCst);
        assert_ne!(coming_since(base, base + PAGE, after), Since::Raced);
    }

    #[test]
    fn should_count_overlapping_writes_per_page() {
        let at = 0x7_2000_0000usize;
        let one = mark(&[(at + 100, 8)]);
        let two = mark(&[(at, 3 * PAGE)]);
        drop(one);
        assert!(coming(at, at + 1));
        assert!(coming(at + 2 * PAGE, at + 2 * PAGE + 1));
        drop(two);
        assert!(!coming(at, at + 3 * PAGE));
    }

    /// Many writes elsewhere during a read are no race (the old check took
    /// more than 64 for one), and a write to it among them is found.
    #[test]
    fn should_tell_exactly_past_many_writes_elsewhere() {
        let _turn = RING_TURN.lock().unwrap_or_else(|e| e.into_inner());
        let at = 0x7_4000_0000usize;
        let elsewhere = 0x7_5000_0000usize;
        let before = SEQ.load(Ordering::SeqCst);
        for n in 0..500 {
            drop(mark(&[(elsewhere + n * PAGE, PAGE)]));
        }
        assert_ne!(coming_since(at, at + PAGE, before), Since::Raced);
        drop(mark(&[(at + PAGE / 2, 16)]));
        for n in 0..500 {
            drop(mark(&[(elsewhere + n * PAGE, PAGE)]));
        }
        assert_eq!(coming_since(at, at + PAGE, before), Since::Raced);
    }

    /// More writes than the ring keeps: not known, and not a race.
    #[test]
    fn should_not_discard_when_the_ring_wrapped() {
        let _turn = RING_TURN.lock().unwrap_or_else(|e| e.into_inner());
        let at = 0x7_6000_0000usize;
        let elsewhere = 0x7_7000_0000usize;
        let before = SEQ.load(Ordering::SeqCst);
        for n in 0..RING + 10 {
            drop(mark(&[(elsewhere + (n % 64) * PAGE, PAGE)]));
        }
        // (Other tests may add writes meanwhile: none of them at `at`.)
        assert_eq!(coming_since(at, at + PAGE, before), Since::Overflow);
    }

    #[test]
    fn should_keep_nothing_with_the_switch_off() {
        if coming_waits() {
            return;
        }
        let at = 0x7_3000_0000usize;
        let mark_now = coming_mark();
        let guard = title_memory_coming(&[(at, PAGE)]);
        assert!(!coming(at, at + PAGE));
        assert!(!raced(at, at + PAGE, mark_now));
        drop(guard);
    }
}
