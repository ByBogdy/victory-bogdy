//! `BOGDY_COLD_SKIP` (V2.1, off by default): a host copy's refresh walk
//! (`crate::shadow` `Shadow::copy_stale`) passes over 2 MiB chunks of title
//! memory with no write noted since a walk found every page of the chunk
//! fresh, with no look at each page.
//!
//! The write journal (`crate::watch`) gives each chunk a mark, the count of
//! notes at its last page noted written; the journal never forgets a write
//! and a page's noted asking only grows, so a page found fresh (copied at
//! or after its last noted write) stays fresh until a new note marks its
//! chunk. A copy keeps, per chunk, the mark it saw + 1 when a walk covered
//! the whole chunk and left every page fresh: a later walk whose mark for
//! the chunk is below that skips it. The marks are read under the journal's
//! lock with the writes the walk is given, so the two agree.
//!
//! Port of skuza-oss/vodka `crates/larp-gpu/src/shadow/cold_skip.rs`
//! (7bb2154, v0.3.2; `LARP_COLD_SKIP`), GPL-3.0; `alt` kept as the A/B aid.
//! Written for our journal (one map, no sub-page bits). Not in
//! diagnostics builds (their walk says why each page is copied).
#![cfg_attr(feature = "diagnostics", allow(dead_code))]

use std::ops::Range;
use std::sync::atomic::{AtomicU64, AtomicU8, Ordering};

use crate::watch::PAGE;

/// Pages (64 KiB) of a chunk: 2 MiB.
pub(crate) const CHUNK_PAGES: usize = 32;

/// 0 off, 1 on, 2 alternating every 20 s (`BOGDY_COLD_SKIP=alt`).
fn mode() -> u8 {
    static MODE: std::sync::OnceLock<u8> = std::sync::OnceLock::new();
    *MODE.get_or_init(|| {
        let asked = std::env::var("BOGDY_COLD_SKIP").ok();
        let mode = match asked.as_deref().map(|v| v.trim().to_ascii_lowercase()).as_deref() {
            Some("1" | "on" | "true") => 1,
            Some("alt") => 2,
            _ => 0,
        };
        tracing::info!(
            mode = ["off", "on", "alt"][usize::from(mode)],
            "refreshes pass over 2 MiB chunks with no write since a walk found them fresh (BOGDY_COLD_SKIP)"
        );
        crate::v12::note("COLD_SKIP", ["off", "on", "alt"][usize::from(mode)]);
        mode
    })
}

/// Whether the journal keeps chunk marks (any mode but off).
pub(crate) fn marking() -> bool {
    mode() != 0
}

/// Whether this walk skips cold chunks (`alt`: every other 20 s).
pub(crate) fn on() -> bool {
    match mode() {
        0 => false,
        1 => true,
        _ => {
            static EPOCH: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
            let on = (EPOCH.get_or_init(std::time::Instant::now).elapsed().as_secs() / 20).is_multiple_of(2);
            static LAST: AtomicU8 = AtomicU8::new(2);
            if LAST.swap(u8::from(on), Ordering::Relaxed) != u8::from(on) {
                tracing::info!(on, "BOGDY_COLD_SKIP=alt: refreshes pass over cold chunks from now");
            }
            on
        }
    }
}

thread_local! {
    /// The chunk marks of the last journal answer this thread took
    /// (`crate::watch::writes_into`), in chunk order.
    static MARKS: std::cell::RefCell<Vec<(usize, u64)>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Under the journal's lock, with the writes of pages `[first, last)`
/// taken: the marks of their chunks, for this thread's next walk.
pub(crate) fn take_marks(marks: &std::collections::BTreeMap<usize, u64>, first: usize, last: usize) {
    MARKS.with_borrow_mut(|m| {
        m.clear();
        m.extend(marks.range(first / CHUNK_PAGES..last.div_ceil(CHUNK_PAGES)).map(|(&c, &n)| (c, n)));
    });
}

/// `f` of this thread's marks ([`take_marks`]).
pub(crate) fn with_marks<R>(f: impl FnOnce(&[(usize, u64)]) -> R) -> R {
    MARKS.with_borrow(|m| f(m))
}

/// Pages looked at and pages passed over since the last line.
static PAGES: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];

/// Counts a walk; a line every 10 s at most.
fn counted(walked: usize, passed: usize) {
    PAGES[0].fetch_add(walked as u64, Ordering::Relaxed);
    PAGES[1].fetch_add(passed as u64, Ordering::Relaxed);
    static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    static SAID: AtomicU64 = AtomicU64::new(0);
    let tens = START.get_or_init(std::time::Instant::now).elapsed().as_secs() / 10;
    if SAID.load(Ordering::Relaxed) < tens && SAID.swap(tens, Ordering::Relaxed) < tens {
        let [w, p] = PAGES.each_ref().map(|n| n.swap(0, Ordering::Relaxed));
        tracing::info!(
            walked = w,
            passed = p,
            passed_pct = format_args!("{:.1}", p as f64 * 100.0 / (w + p).max(1) as f64),
            "BOGDY_COLD_SKIP: 64 KiB pages of refresh walks in the last 10 s"
        );
    }
}

/// Whether a page copied at asking `taken` is fresh for its last write `write`.
fn fresh(taken: u64, write: u64) -> bool {
    taken != 0 && write <= taken
}

/// The parts of chunks that `[first, last]` (pages) crosses, in order.
fn spans(first: usize, last: usize) -> impl Iterator<Item = Range<usize>> {
    (first / CHUNK_PAGES..=last / CHUNK_PAGES)
        .map(move |chunk| (chunk * CHUNK_PAGES).max(first)..((chunk + 1) * CHUNK_PAGES).min(last + 1))
}

/// A copy's chunks: per chunk from its first page's, the mark it saw + 1
/// when a walk left it all fresh (0: never).
struct Chunks<'a> {
    pages: Range<usize>,
    verified: &'a mut Vec<u64>,
    marks: &'a [(usize, u64)],
}

impl<'a> Chunks<'a> {
    fn new(verified: &'a mut Vec<u64>, pages: Range<usize>, marks: &'a [(usize, u64)]) -> Self {
        let count = pages.end.div_ceil(CHUNK_PAGES).saturating_sub(pages.start / CHUNK_PAGES);
        verified.resize(count, 0);
        Chunks { pages, verified, marks }
    }

    /// The chunk of `page`, as a place in `verified`, and its mark.
    fn of(&self, page: usize) -> (usize, u64) {
        let chunk = page / CHUNK_PAGES;
        let mark = self.marks.binary_search_by_key(&chunk, |m| m.0).map_or(0, |i| self.marks[i].1);
        (chunk - self.pages.start / CHUNK_PAGES, mark)
    }

    fn unchanged(&self, span: &Range<usize>) -> bool {
        let (at, mark) = self.of(span.start);
        self.verified.get(at).is_some_and(|&v| v != 0 && mark < v)
    }

    /// A walk of `span` left it all fresh (`all_fresh`): the chunk is
    /// verified if the span is all of it that is in the copy.
    fn walked(&mut self, span: &Range<usize>, all_fresh: bool) {
        let chunk = span.start / CHUNK_PAGES;
        let whole = span.start <= (chunk * CHUNK_PAGES).max(self.pages.start)
            && span.end >= ((chunk + 1) * CHUNK_PAGES).min(self.pages.end);
        if all_fresh && whole {
            let (at, mark) = self.of(span.start);
            if let Some(v) = self.verified.get_mut(at) {
                *v = mark + 1;
            }
        }
    }
}

/// The walk of `Shadow::copy_stale` over `[from, to)` of the copy of
/// `[start, start + len)` (`copied`: per page the asking it was copied
/// after; `written`: last writes by page, in page order, for the pages of
/// `[from, to)`; `now`: this asking), into `runs` (byte ranges to copy, in
/// order). With `chunks` (`verified`, marks), cold chunks are passed over.
/// The runs and the pages noted copied are those of the walk without.
#[allow(clippy::too_many_arguments)]
pub(crate) fn plan(
    start: usize,
    len: usize,
    copied: &mut [u64],
    chunks: Option<(&mut Vec<u64>, &[(usize, u64)])>,
    (from, to): (usize, usize),
    now: u64,
    written: &[(usize, u64)],
    runs: &mut Vec<(usize, usize)>,
) {
    let base = start / PAGE;
    let end = start + len;
    let counting = chunks.is_some();
    let mut chunks = chunks.map(|(v, marks)| Chunks::new(v, base..base + copied.len(), marks));
    let mut writes = written.iter().peekable();
    let mut run: Option<usize> = None;
    let (mut walked, mut passed) = (0, 0);
    let last = (to - 1) / PAGE;
    for span in spans(from / PAGE, last) {
        if chunks.as_ref().is_some_and(|c| c.unchanged(&span)) {
            if let Some(first) = run.take() {
                runs.push(((first * PAGE).max(from), (span.start * PAGE).min(to)));
            }
            passed += span.len();
            continue;
        }
        walked += span.len();
        let mut all_fresh = true;
        for page in span.clone() {
            while writes.peek().is_some_and(|w| w.0 < page) {
                writes.next();
            }
            let write = match writes.peek() {
                Some(&&(p, w)) if p == page => {
                    writes.next();
                    w
                }
                _ => 0,
            };
            let at = &mut copied[page - base];
            if *at == 0 || write > *at {
                // A page only partly in the range is copied in part: it
                // stays stale for the rest.
                if (page * PAGE).max(start) >= from && ((page + 1) * PAGE).min(end) <= to {
                    *at = now;
                }
                run.get_or_insert(page);
            } else if let Some(first) = run.take() {
                runs.push(((first * PAGE).max(from), (page * PAGE).min(to)));
            }
            all_fresh &= fresh(*at, write);
        }
        if let Some(c) = chunks.as_mut() {
            c.walked(&span, all_fresh);
        }
    }
    if let Some(first) = run {
        runs.push(((first * PAGE).max(from), ((last + 1) * PAGE).min(to)));
    }
    if counting {
        counted(walked, passed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    /// A small LCG: the same sequence on every run.
    struct Lcg(u64);
    impl Lcg {
        fn next(&mut self, n: u64) -> u64 {
            self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
            (self.0 >> 33) % n
        }
    }

    // The journal as `crate::watch` keeps it with marks.
    #[derive(Default)]
    struct Journal {
        asked: u64,
        notes: u64,
        written: BTreeMap<usize, u64>,
        marks: BTreeMap<usize, u64>,
    }

    impl Journal {
        fn write(&mut self, page: usize) {
            self.asked += 1;
            self.notes += 1;
            self.written.insert(page, self.asked);
            self.marks.insert(page / CHUNK_PAGES, self.notes);
        }
    }

    // Over 20k random writes and refreshes of random ranges, the walk with
    // cold chunks passed over copies exactly what the walk without does,
    // and leaves the same pages noted copied.
    #[test]
    fn should_copy_the_same_as_the_full_walk() {
        let pages = 5 * CHUNK_PAGES + 7;
        // The copy starts mid-chunk, at page 40.
        let start = 40 * PAGE;
        let len = pages * PAGE - 1000;
        let mut rng = Lcg(0x5eed);
        let mut journal = Journal::default();
        let (mut plain, mut cold) = (vec![0u64; pages], vec![0u64; pages]);
        let mut verified = Vec::new();
        let (mut passed_any, mut runs_a, mut runs_b) = (false, Vec::new(), Vec::new());
        for _ in 0..20_000 {
            if rng.next(3) == 0 {
                journal.write(40 + rng.next(pages as u64) as usize);
                continue;
            }
            let a = start + rng.next(len as u64) as usize;
            let b = (a + 1 + rng.next((start + len - a) as u64) as usize).min(start + len);
            let (from, to) = if rng.next(4) == 0 { (start, start + len) } else { (a, b) };
            journal.asked += 1;
            let now = journal.asked;
            let written: Vec<(usize, u64)> =
                journal.written.range(from / PAGE..to.div_ceil(PAGE)).map(|(&p, &w)| (p, w)).collect();
            let marks: Vec<(usize, u64)> = journal
                .marks
                .range(from / PAGE / CHUNK_PAGES..to.div_ceil(PAGE).div_ceil(CHUNK_PAGES))
                .map(|(&c, &n)| (c, n))
                .collect();
            runs_a.clear();
            runs_b.clear();
            plan(start, len, &mut plain, None, (from, to), now, &written, &mut runs_a);
            let before = verified.clone();
            plan(start, len, &mut cold, Some((&mut verified, &marks)), (from, to), now, &written, &mut runs_b);
            passed_any |= before.iter().any(|&v| v != 0);
            assert_eq!(runs_a, runs_b, "runs of [{from:#x}, {to:#x})");
            assert_eq!(plain, cold, "pages noted copied");
        }
        assert!(passed_any, "some chunk was verified and could be passed over");
    }

    #[test]
    fn should_pass_over_a_verified_chunk_until_it_is_written() {
        let mut copied = vec![0u64; CHUNK_PAGES];
        let mut verified = Vec::new();
        let mut runs = Vec::new();
        let whole = (0, CHUNK_PAGES * PAGE);
        plan(0, CHUNK_PAGES * PAGE, &mut copied, Some((&mut verified, &[])), whole, 1, &[], &mut runs);
        assert_eq!(runs, vec![whole], "first walk copies all");
        assert_eq!(verified, vec![1]);
        runs.clear();
        plan(0, CHUNK_PAGES * PAGE, &mut copied, Some((&mut verified, &[])), whole, 2, &[], &mut runs);
        assert!(runs.is_empty());
        // Page 3 written at asking 3, noted as the chunk's first mark.
        plan(0, CHUNK_PAGES * PAGE, &mut copied, Some((&mut verified, &[(0, 1)])), whole, 4, &[(3, 3)], &mut runs);
        assert_eq!(runs, vec![(3 * PAGE, 4 * PAGE)]);
        assert_eq!(verified, vec![2]);
    }
}
