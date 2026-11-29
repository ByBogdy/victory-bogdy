//! `VICTORY_BVH_LATE=1` (diagnostic builds, off by default; CPU only, the
//! translation and the submissions are as without it): what the steps of a
//! submission store into arenas and the directory, and what the builder's
//! dispatches are given without a directory entry. Third review C, 1.1 and
//! next test 2: whether late landing happens at all, and how much.
//!
//! - **Stored at submissions**, by [`Memory::land`] (a packed structure's
//!   bytes, whole, and the pages `place` gives it; the young pages of
//!   anything else), `place` and `gone` (directory entries) and the re-takes
//!   of `VICTORY_BVH_INPUTS_AT_SUBMIT`: per kind (packed structure, directory
//!   entry, other) the stores, and the bytes the CPU side does not have right
//!   after them. With refreshes in front of the steps (`VICTORY_JOIN_PARTS`
//!   above 1, every test run) and without `VICTORY_MEMORY_LAND_SENT=1` those
//!   bytes miss their own submission and go up with the next one; without
//!   refreshes in front the refreshes after the steps take them.
//! - **Stores the builder would drop**, per dispatch as far as the CPU can
//!   tell: pages of a view it writes (and of a packed structure it unpacks)
//!   that have no entry, or a read-only one, after they were made ready at
//!   the recording; and entries given (or taken away) at a submission while
//!   refreshes run in front without `VICTORY_MEMORY_LAND_SENT`: the card's
//!   directory has them one submission late, so that submission's builder
//!   stores to those pages are dropped (or land in a place given back).
//!
//! One line every five seconds while on.

use super::*;

pub(super) fn on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| {
        let on = cfg!(feature = "diagnostics")
            && std::env::var_os("VICTORY_BVH_LATE").is_some_and(|v| v == "1");
        if on {
            tracing::info!(
                "VICTORY_BVH_LATE=1: what submissions store into arenas and the directory, counted"
            );
        }
        on
    })
}

/// What a store at a submission is of.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Kind {
    /// A packed structure's bytes (`land`, `place`).
    Packed = 0,
    /// A directory entry (`place`, `gone`).
    Entry = 1,
    /// Anything else (`land`'s young pages, the re-takes at submission).
    Other = 2,
}

const KINDS: [&str; 3] = ["packed structures", "directory entries", "other"];

/// Seconds between report lines.
const EVERY: f64 = 5.0;

/// Since the last line.
#[derive(Default)]
pub(super) struct Late {
    from: Option<std::time::Instant>,
    /// By [`Kind`]: stores at submissions, of them with bytes the CPU side
    /// lacked right after, and those bytes.
    stores: [u64; 3],
    stale: [u64; 3],
    bytes: [u64; 3],
    /// Pages of views the builder writes (or of packed structures it
    /// unpacks) made ready at the recording: looked at, without an entry,
    /// with a read-only entry.
    written: u64,
    no_entry: u64,
    read_only: u64,
    /// Entries given, and taken away, at submissions while refreshes run in
    /// front without `VICTORY_MEMORY_LAND_SENT`.
    placed_late: u64,
    gone_late: u64,
}

/// Bytes of `[from, to)` (addresses in `copy`'s memory) that the copy's CPU
/// side does not have: dwords that differ, four bytes each.
fn lacking(copy: &Shadow, from: usize, to: usize) -> u64 {
    let side = copy.card_data();
    let base = copy.span().0 as usize;
    if side.is_null() || from < base || from >= to {
        return 0;
    }
    // SAFETY: `[from, to)` lies in the copy's memory (an arena page or a
    // directory entry of ours) and the CPU side holds the same offsets; the
    // caller holds the mutex, and nothing refreshes the copy during a step.
    let (ours, side) = unsafe {
        (
            std::slice::from_raw_parts(from as *const u8, to - from),
            std::slice::from_raw_parts(side.add(from - base), to - from),
        )
    };
    differing(ours, side)
}

/// Bytes in dwords (and a last piece) that differ between `a` and `b`.
fn differing(a: &[u8], b: &[u8]) -> u64 {
    if a == b {
        return 0;
    }
    a.chunks(4)
        .zip(b.chunks(4))
        .filter(|(x, y)| x != y)
        .map(|(x, _)| x.len() as u64)
        .sum()
}

/// Whether what a submission's steps store misses that submission's sends.
fn misses() -> bool {
    crate::host::refreshes_in_front() && !super::land_sent::land_sent()
}

impl Late {
    /// A store at a submission of `kind` into `[from, to)` of `copy`'s
    /// memory, done.
    pub(super) fn stored(&mut self, kind: Kind, copy: &Shadow, from: usize, to: usize) {
        let k = kind as usize;
        self.stores[k] += 1;
        let bytes = lacking(copy, from, to);
        if bytes > 0 {
            self.stale[k] += 1;
            self.bytes[k] += bytes;
        }
    }

    /// An entry given (`placed`) or taken away at a submission.
    pub(super) fn entry_at_submission(&mut self, placed: bool) {
        if misses() {
            if placed {
                self.placed_late += 1;
            } else {
                self.gone_late += 1;
            }
        }
    }
}

impl Memory {
    /// (`VICTORY_BVH_LATE`.) After `[first, last]` (pages) of a view the
    /// builder writes was made ready at the recording: its pages without an
    /// entry, or with a read-only one (the builder's stores there dropped).
    pub(super) fn late_written(&mut self, first: u64, last: u64) {
        for page in first..=last.min(u64::from(MEMORY_PAGES) - 1) {
            self.late.written += 1;
            // SAFETY: an entry of the directory, under the mutex.
            let number = unsafe { self.entry(page).read() };
            if number & !MEMORY_READ_ONLY == 0 {
                self.late.no_entry += 1;
            } else if number & MEMORY_READ_ONLY != 0 {
                self.late.read_only += 1;
            }
        }
    }

    /// Every five seconds, with the switch: the line.
    pub(super) fn report_late(&mut self) {
        if !on() {
            return;
        }
        let now = std::time::Instant::now();
        let since = *self.late.from.get_or_insert(now);
        let seconds = now.duration_since(since).as_secs_f64();
        if seconds < EVERY {
            return;
        }
        let t = std::mem::take(&mut self.late);
        self.late.from = Some(now);
        let kinds: Vec<String> = (0..3)
            .map(|k| {
                format!(
                    "{} {} ({} with bytes the CPU side lacked, {} KB)",
                    KINDS[k],
                    t.stores[k],
                    t.stale[k],
                    t.bytes[k] >> 10
                )
            })
            .collect();
        tracing::info!(
            "bvh late (VICTORY_BVH_LATE) in the last {seconds:.1} s: refreshes in front of the steps {}, VICTORY_MEMORY_LAND_SENT {}, so stores at \
             submissions {}; stored at submissions: {}; pages of views the builder writes made ready {}, of them without a directory entry {}, \
             read-only {} (its stores there dropped); entries given at submissions that reach the card a submission late {}, taken away so {}",
            u8::from(crate::host::refreshes_in_front()),
            u8::from(super::land_sent::land_sent()),
            if misses() {
                "miss their own submission (go up with the next)"
            } else {
                "reach their own submission"
            },
            kinds.join(", "),
            t.written,
            t.no_entry,
            t.read_only,
            t.placed_late,
            t.gone_late
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bytes_are_counted_by_the_dwords_that_differ() {
        let a = [1u8, 2, 3, 4, 5, 6, 7, 8, 9, 10];
        let mut b = a;
        assert_eq!(differing(&a, &b), 0);
        b[1] = 0;
        assert_eq!(differing(&a, &b), 4);
        b[5] = 0;
        b[6] = 0;
        assert_eq!(differing(&a, &b), 8);
        // The last piece of two bytes.
        b[9] = 0;
        assert_eq!(differing(&a, &b), 10);
    }

    #[test]
    fn stores_count_by_kind() {
        let mut t = Late::default();
        assert_eq!(Kind::Packed as usize, 0);
        assert_eq!(KINDS[Kind::Entry as usize], "directory entries");
        t.stores[Kind::Other as usize] += 1;
        assert_eq!(t.stores, [0, 0, 1]);
    }
}
