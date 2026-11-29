//! `VICTORY_BVH_TITLE_WRITES=1` (a CPU-only counter, off by default;
//! an internal review of 2026-11-28, T3b/T3c,
//! mechanisms 3 and 4). Nothing it does changes what reaches the card.
//!
//! - **GPU-timeline title writes** (mechanism 3): the title's bottom-of-pipe
//!   values (`write32`, `write64`: stored when the list has run) and
//!   `CopyMemoryToMemoryX` (done on the CPU at the submission, or on the card
//!   into a title buffer's copy, `place_copy`) write title memory. A page of
//!   an arena does not see that until it is taken again, and one with the
//!   builder-wrote mark never. Each write is noted where it is recorded and
//!   looked at once a frame against the arenas' pages: how many land in one,
//!   in one the builder wrote, inside a structure known (`known`); and the
//!   copies' sources likewise (a copy out of an arena's page reads title
//!   memory, which has none of what the builder made on the card).
//! - **Writes the builder-wrote mark leaves out** (mechanism 4): when
//!   [`Memory::bring`] or `land` leaves a written page alone for the mark,
//!   what title memory has there is compared with what the arena took (once
//!   per new content of the page: the same bytes seen again are not counted
//!   again; the mark keeps the page from being taken, so the write watch
//!   says it is written every frame from then on): the runs of dwords that
//!   differ, inside a structure the builder writes, or outside any (title
//!   data in a structure's page, lost: that review's F5).
//!
//! Every five seconds a line of each, with up to [`EXAMPLES`] address ranges.

use std::collections::HashMap;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

use super::*;

pub(crate) fn on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        let on = std::env::var_os("VICTORY_BVH_TITLE_WRITES").is_some_and(|v| v == "1");
        if on {
            tracing::info!(
                "VICTORY_BVH_TITLE_WRITES=1: the title's GPU-timeline writes into arena pages, and the writes the builder-wrote mark leaves out, are counted (CPU only)"
            );
        }
        on
    })
}

/// What wrote title memory.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum What {
    /// `write32`, `write64` of a value; of a timestamp.
    Value32,
    Value64,
    Stamp,
    /// `CopyMemoryToMemoryX` done on the CPU at the submission: its
    /// destination, its source.
    CopyTo,
    CopyFrom,
    /// The same done on the card into a title buffer's copy (`place_copy`).
    PlacedTo,
    PlacedFrom,
}

const WHATS: [What; 7] = [
    What::Value32,
    What::Value64,
    What::Stamp,
    What::CopyTo,
    What::CopyFrom,
    What::PlacedTo,
    What::PlacedFrom,
];

impl What {
    fn name(self) -> &'static str {
        match self {
            What::Value32 => "write32",
            What::Value64 => "write64",
            What::Stamp => "timestamps",
            What::CopyTo => "copies (CPU) to",
            What::CopyFrom => "copies (CPU) from",
            What::PlacedTo => "copies (card) to",
            What::PlacedFrom => "copies (card) from",
        }
    }
}

/// Writes noted since the last frame (address, bytes, what), at most
/// [`NOTED_MOST`]; and those past it.
static NOTED: Mutex<Vec<(u64, u64, What)>> = Mutex::new(Vec::new());
static OVER: AtomicU64 = AtomicU64::new(0);
const NOTED_MOST: usize = 1 << 16;
/// Address ranges given in a line, of each kind.
const EXAMPLES: usize = 12;
/// Seconds between report lines.
const EVERY: f64 = 5.0;
/// Dwords apart that are one run.
const RUN_GAP: usize = 16;

/// The title writes `len` bytes at `at` on its GPU's timeline (`crate::list`).
pub(crate) fn note(at: u64, len: u64, what: What) {
    if !on() || at == 0 || len == 0 {
        return;
    }
    let mut noted = NOTED.lock().unwrap_or_else(|e| e.into_inner());
    if noted.len() < NOTED_MOST {
        noted.push((at, len, what));
    } else {
        OVER.fetch_add(1, Relaxed);
    }
}

#[derive(Default)]
pub(super) struct TitleWrites {
    tally: Tally,
    /// By page left alone for the mark: a hash of what title memory had
    /// there when last compared.
    seen: HashMap<u64, u64>,
}

#[derive(Default)]
struct Tally {
    from: Option<std::time::Instant>,
    /// By [`WHATS`]: noted; landing in an arena's page (bytes); in one with
    /// the builder-wrote mark; inside a structure known.
    noted: [u64; WHATS.len()],
    arena: [u64; WHATS.len()],
    arena_bytes: [u64; WHATS.len()],
    marked: [u64; WHATS.len()],
    structure: [u64; WHATS.len()],
    over: u64,
    examples: Vec<String>,
    /// Pages left alone for the mark (merges, young takes), of them with
    /// new content; runs of changed dwords and bytes inside a structure the
    /// builder writes and outside any.
    dropped: [u64; 2],
    fresh: u64,
    inside: (u64, u64),
    outside: (u64, u64),
    dropped_examples: Vec<String>,
}

impl Memory {
    /// Once a frame: the writes noted since the last, against the arenas'
    /// pages; and the line.
    pub(super) fn title_writes_frame(&mut self) {
        if !on() {
            return;
        }
        let noted = std::mem::take(&mut *NOTED.lock().unwrap_or_else(|e| e.into_inner()));
        let frame = self.frame;
        for (at, len, what) in noted {
            let w = what as usize;
            self.title_writes.tally.noted[w] += 1;
            let (mut bytes, mut marked) = (0u64, false);
            for page in at / PAGE..=(at + len - 1) / PAGE {
                if let Some(held) = self.pages.get(&page) {
                    let from = at.max(page * PAGE);
                    bytes += (at + len).min((page + 1) * PAGE) - from;
                    marked |= held.wrote;
                }
            }
            if bytes == 0 {
                continue;
            }
            let inside = self.known.structure_over(at, at + len, frame);
            let t = &mut self.title_writes.tally;
            t.arena[w] += 1;
            t.arena_bytes[w] += bytes;
            t.marked[w] += u64::from(marked);
            t.structure[w] += u64::from(inside);
            if t.examples.len() < EXAMPLES {
                t.examples.push(format!(
                    "{} {at:#x}+{len:#x}{}{}",
                    what.name(),
                    if marked { " builder-wrote" } else { "" },
                    if inside { " in a structure" } else { "" }
                ));
            }
        }
        self.title_writes.tally.over += OVER.swap(0, Relaxed);
        self.report_title_writes();
    }

    /// [`Memory::bring`] (`young`: `land`'s take of a young page) left
    /// `page` alone for the builder-wrote mark: what title memory has there
    /// against what its arena's page took.
    pub(super) fn dropped_write(&mut self, page: u64, young: bool) {
        if !on() {
            return;
        }
        let Some(held) = self.pages.get(&page) else {
            return;
        };
        let at = held.at;
        self.title_writes.tally.dropped[usize::from(young)] += 1;
        let mut title = vec![0u8; PAGE as usize];
        crate::host::copy_mapped(
            title.as_mut_ptr(),
            (page * PAGE) as usize as *const u8,
            title.len(),
            false,
        );
        let hash = u64::from_le_bytes(
            blake3::hash(&title).as_bytes()[..8]
                .try_into()
                .unwrap_or_default(),
        );
        if self.title_writes.seen.insert(page, hash) == Some(hash) {
            return;
        }
        self.title_writes.tally.fresh += 1;
        // SAFETY: a page of an arena of ours, under the mutex.
        let ours = unsafe { std::slice::from_raw_parts(at as *const u8, PAGE as usize) };
        let frame = self.frame;
        for (from, to) in changed_runs(&title, ours) {
            let (start, end) = (page * PAGE + from as u64, page * PAGE + to as u64);
            let inside = self.known.structure_over(start, end, frame);
            let t = &mut self.title_writes.tally;
            let sum = if inside {
                &mut t.inside
            } else {
                &mut t.outside
            };
            sum.0 += 1;
            sum.1 += (to - from) as u64;
            if t.dropped_examples.len() < EXAMPLES {
                t.dropped_examples.push(format!(
                    "{start:#x}+{:#x}{}{}",
                    to - from,
                    if inside {
                        " in a structure"
                    } else {
                        " outside"
                    },
                    if young { " (young)" } else { "" }
                ));
            }
        }
    }

    fn report_title_writes(&mut self) {
        let now = std::time::Instant::now();
        let since = *self.title_writes.tally.from.get_or_insert(now);
        let seconds = now.duration_since(since).as_secs_f64();
        if seconds < EVERY {
            return;
        }
        let t = std::mem::take(&mut self.title_writes.tally);
        self.title_writes.tally.from = Some(now);
        if self.title_writes.seen.len() > MOST {
            self.title_writes
                .seen
                .retain(|page, _| self.pages.contains_key(page));
        }
        let kinds: Vec<String> = WHATS
            .iter()
            .map(|&w| {
                let i = w as usize;
                format!(
                    "{} {} (into arena pages {}, {} bytes; builder-wrote {}; in a structure {})",
                    w.name(),
                    t.noted[i],
                    t.arena[i],
                    t.arena_bytes[i],
                    t.marked[i],
                    t.structure[i]
                )
            })
            .collect();
        tracing::info!(
            "bvh title writes (VICTORY_BVH_TITLE_WRITES) in the last {seconds:.1} s: GPU-timeline writes {}; not noted (over {NOTED_MOST} a frame) {}; \
             into arena pages, e.g.: [{}]",
            kinds.join(", "),
            t.over,
            t.examples.join(", ")
        );
        tracing::info!(
            "bvh title writes (VICTORY_BVH_TITLE_WRITES) in the last {seconds:.1} s: left out for the builder-wrote mark: merges {}, young takes {}; \
             of them with new title bytes {}; runs of dwords that differ from the arena's (since the page was taken) inside a structure the builder \
             writes {} ({} bytes), outside any (title data lost under the mark) {} ({} bytes), e.g.: [{}]",
            t.dropped[0],
            t.dropped[1],
            t.fresh,
            t.inside.0,
            t.inside.1,
            t.outside.0,
            t.outside.1,
            t.dropped_examples.join(", ")
        );
    }
}

/// The byte ranges where `a` and `b` (as long) differ by dword, runs fewer
/// than [`RUN_GAP`] dwords apart joined.
fn changed_runs(a: &[u8], b: &[u8]) -> Vec<(usize, usize)> {
    let mut runs: Vec<(usize, usize)> = Vec::new();
    for (i, (x, y)) in a.chunks_exact(4).zip(b.chunks_exact(4)).enumerate() {
        if x == y {
            continue;
        }
        let (from, to) = (i * 4, i * 4 + 4);
        match runs.last_mut() {
            Some(last) if from <= last.1 + RUN_GAP * 4 => last.1 = to,
            _ => runs.push((from, to)),
        }
    }
    runs
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runs_of_changed_dwords_join_when_close() {
        let a = vec![0u8; 1024];
        let mut b = a.clone();
        assert!(changed_runs(&a, &b).is_empty());
        b[8] = 1; // dword 2
        b[20] = 1; // dword 5: within RUN_GAP of dword 2
        b[800] = 1; // dword 200: a run of its own
        assert_eq!(changed_runs(&a, &b), vec![(8, 24), (800, 804)]);
    }
}
