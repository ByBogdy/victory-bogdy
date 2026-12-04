//! Which title memory the title wrote since a host copy took it (decision
//! 0007, "Copies of title memory"). The runtime reserves title GPU memory
//! with write watching (`victory-hle` xmem), so the kernel keeps a dirty bit
//! per 4 KiB page; asking for a range's written pages also clears them. Host
//! copies of the same memory can overlap (nested buffers, textures in
//! buffers), so what one asks is kept here for the others: a journal of
//! each page's last write, numbered by the asking.
//!
//! Physical-page views (xmem's sections) cannot be write-watched. There a
//! copy leaves each 64 KiB block it took read-only, and our vectored handler
//! takes the first write to it: it notes the block as written and gives the
//! write access back. The runtime tells us when it maps or unmaps views
//! ([`title_memory_remapped`]), which resets their protection. Blocks found
//! wholly uncommitted are skipped while they remain so; one query can
//! confirm a whole region, including ordinary reservations between views.
//!
//! The title shows one physical page at several addresses, and writes it
//! through one while the card reads it at another. So a block is clean, and
//! known by its bit, only while every view of its page is read-only
//! ([`cover`]): a write through any of them faults, opens them all and takes
//! clean and bit from all of them ([`open`]). A view mapped anew of a page
//! that is guarded elsewhere has the others looked at again
//! ([`views_mapped`]). What we write ourselves is told at one address and
//! counts at all ([`writing`], [`landed_beside`], [`wrote`]). Not so for a
//! page shown in more than [`MANY_VIEWS`] places (what the title shows where
//! it has nothing). `VICTORY_VIEW_GUARD=0`: each address for itself, as
//! before.

use std::collections::{BTreeMap, BTreeSet};
use std::ops::{Bound, RangeBounds};
use std::sync::{Condvar, Mutex, RwLock};

/// The unit tracked and copied: 64 KiB, the console's page (the kernel's
/// 4 KiB pages fold into it). Finer units made the checks of the world's
/// big buffers cost more than the copies they saved.
pub(crate) const PAGE: usize = 64 << 10;
/// The kernel's page, the unit of its answers.
const KERNEL_PAGE: usize = 4096;

/// The parts of a page.
const PARTS: usize = PAGE / KERNEL_PAGE;
/// All of them.
const WHOLE: u16 = u16::MAX;

/// Whether the parts of a page that the kernel names are kept, and a refresh
/// copies those (`VICTORY_PAGE_PARTS=0`: the 64 KiB page, as before).
///
/// The kernel says which 4 KiB pages were written, and a copy took the 64 KiB
/// around each: 29 MB a frame written so were most of 114 MB copied, and as
/// much sent up and hashed again on the card (session play-1125-0203, run
/// cpu-2). What is checked is as before, a page.
fn parts_on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("VICTORY_PAGE_PARTS").is_none_or(|v| v != "0"))
}

impl Journal {
    /// Page `page` was found written by asking `now`: the parts in `parts`
    /// (a bit each). The asking that found it written before (0: none).
    fn note(&mut self, page: usize, parts: u16, now: u64) -> u64 {
        if mirror_kept() {
            MIRROR.raise(page, now);
        }
        let before = self.written.insert(page, now).unwrap_or(0);
        if parts == WHOLE || !parts_on() {
            self.parts.remove(&page);
            return before;
        }
        let all = self.parts.entry(page).or_insert([before; PARTS]);
        for (k, at) in all.iter_mut().enumerate() {
            if parts >> k & 1 != 0 {
                *at = now;
            }
        }
        before
    }

    /// The parts of `page` written by an asking after `taken`.
    fn parts_since(&self, page: usize, taken: u64) -> u16 {
        match self.parts.get(&page) {
            Some(all) => all
                .iter()
                .enumerate()
                .filter(|(_, at)| **at > taken)
                .fold(0, |m, (k, _)| m | 1 << k),
            None => WHOLE,
        }
    }
}

/// Of the pages of a copy that were written after it took them (page number,
/// the asking it took the page at): the parts to take again, a bit for each
/// 4 KiB, in the same order.
pub(crate) fn parts_written(pages: &[(usize, u64)]) -> Vec<u16> {
    let j = journal();
    pages
        .iter()
        .map(|&(page, taken)| j.parts_since(page, taken))
        .collect()
}

/// Numbers the askings; 0 is "never". Counted up with the journal held
/// (shared will do: what notes an answer holds it alone).
static ASKED: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

fn next_asking() -> u64 {
    ASKED.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1
}

/// `VICTORY_JOURNAL_MIRROR=1` (off by default): [`nothing_new`], asked
/// some 6,000-7,000 times a frame by the submitting thread and the threads
/// beside it (run 20261204-190533: "6004 of them known to copy nothing" of
/// 6856 refreshes), answers without the journal's lock: from a copy of each
/// page's last asking kept in atomics ([`MIRROR`]) and this thread's copy of
/// the ranges the submission's asking holds, renewed when they change
/// ([`AHEAD_GEN`]). Idea from readmet3xt-lab/foxhound PR #527
/// (`VICTORY_JOURNAL_MIRROR`, GPL-3.0-or-later); own code, our journal's
/// names.
///
/// Why the answer is never "nothing new" where the journal would say a page
/// was written: every note into the journal raises the page's atomic first,
/// under the journal's lock, and nothing lowers it (the journal forgets no
/// page). A page read later than the journal would have been read holds the
/// same number or a newer one. The ranges asked ahead are this thread's copy
/// of them as some note left them, and the answer is thrown away (the
/// journal asked under its lock) if they changed while it was looked at.
/// Ranges of more than [`MIRROR_MOST`] pages are asked of the journal: the
/// atomics are looked at page by page, the journal only at written pages.
fn mirror_on() -> bool {
    #[cfg(test)]
    if MIRROR_IN_TEST.get() {
        return true;
    }
    mirror_switch()
}

/// The switch itself, read once and never turned while the title runs (no
/// `VICTORY_AB` turns: the atomics must hold every note from the start).
fn mirror_switch() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("VICTORY_JOURNAL_MIRROR").is_some_and(|v| v == "1"))
}

/// Whether notes raise the atomics ([`MIRROR`]): from the start with the
/// switch, so that they hold everything.
fn mirror_kept() -> bool {
    #[cfg(test)]
    if MIRROR_KEPT_IN_TEST.load(std::sync::atomic::Ordering::Acquire) {
        return true;
    }
    mirror_switch()
}

#[cfg(test)]
thread_local! {
    /// [`mirror_on`], for this thread.
    static MIRROR_IN_TEST: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}
/// [`mirror_kept`] in tests: on for good once a test of it starts (pages
/// noted before were never the ones it looks at).
#[cfg(test)]
static MIRROR_KEPT_IN_TEST: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

/// The most pages [`nothing_new`] looks at in the atomics.
const MIRROR_MOST: usize = 256;

/// Each 64 KiB page's last asking, as in the journal's `written` (0: never
/// noted), in pieces of [`PageNumbers::PAGES`] made when first noted.
struct PageNumbers(
    [std::sync::atomic::AtomicPtr<std::sync::atomic::AtomicU64>; PageNumbers::PIECES],
);

impl PageNumbers {
    /// Pages a piece (1 GiB of address space, 128 KiB of numbers).
    const PAGES: usize = 1 << 14;
    /// Pieces: the 128 TiB of a process's address space.
    const PIECES: usize = 1 << 17;

    const fn new() -> PageNumbers {
        PageNumbers(
            [const { std::sync::atomic::AtomicPtr::new(std::ptr::null_mut()) }; Self::PIECES],
        )
    }

    /// Whether `page` (and all below it) is kept here.
    fn holds(page: usize) -> bool {
        page < Self::PAGES * Self::PIECES
    }

    fn piece(&self, piece: usize) -> Option<&[std::sync::atomic::AtomicU64]> {
        let at = self
            .0
            .get(piece)?
            .load(std::sync::atomic::Ordering::Acquire);
        // SAFETY: a piece once put in is never freed and has `PAGES` numbers.
        (!at.is_null()).then(|| unsafe { std::slice::from_raw_parts(at, Self::PAGES) })
    }

    fn piece_made(&self, piece: usize) -> Option<&[std::sync::atomic::AtomicU64]> {
        use std::sync::atomic::Ordering::{AcqRel, Acquire};
        if let Some(p) = self.piece(piece) {
            return Some(p);
        }
        let slot = self.0.get(piece)?;
        let made: Box<[std::sync::atomic::AtomicU64]> = (0..Self::PAGES)
            .map(|_| std::sync::atomic::AtomicU64::new(0))
            .collect();
        let made = Box::into_raw(made) as *mut std::sync::atomic::AtomicU64;
        if let Err(other) = slot.compare_exchange(std::ptr::null_mut(), made, AcqRel, Acquire) {
            // SAFETY: ours, never shared: put back as the box it was.
            drop(unsafe { Box::from_raw(std::ptr::slice_from_raw_parts_mut(made, Self::PAGES)) });
            // SAFETY: as in `piece`.
            return Some(unsafe { std::slice::from_raw_parts(other, Self::PAGES) });
        }
        self.piece(piece)
    }

    /// `page` was noted by asking `now`.
    fn raise(&self, page: usize, now: u64) {
        if let Some(p) = self.piece_made(page / Self::PAGES) {
            p[page % Self::PAGES].fetch_max(now, std::sync::atomic::Ordering::Release);
        }
    }

    /// `page`'s last asking (0: never noted).
    fn get(&self, page: usize) -> u64 {
        self.piece(page / Self::PAGES).map_or(0, |p| {
            p[page % Self::PAGES].load(std::sync::atomic::Ordering::Acquire)
        })
    }
}

/// The journal's pages' last askings, for reads without its lock
/// ([`mirror_on`]).
static MIRROR: PageNumbers = PageNumbers::new();

/// Counted up, under the journal's lock, whenever the ranges asked ahead
/// change ([`ahead_moved`]).
static AHEAD_GEN: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// The ranges asked ahead changed (the caller holds the journal to note).
fn ahead_moved() {
    AHEAD_GEN.fetch_add(1, std::sync::atomic::Ordering::Release);
}

thread_local! {
    /// This thread's copy of the ranges asked ahead, and the
    /// [`AHEAD_GEN`] they are of.
    static AHEAD_SEEN: std::cell::RefCell<(u64, Vec<(usize, usize)>)> =
        const { std::cell::RefCell::new((u64::MAX, Vec::new())) };
}

/// [`nothing_new`] without the journal's lock ([`mirror_on`]); `None`: ask
/// the journal.
fn nothing_new_mirrored(
    known: bool,
    first: usize,
    last: usize,
    base: usize,
    copied: &[u64],
    ranged: u64,
) -> Option<bool> {
    use std::sync::atomic::Ordering::Acquire;
    if last - first > MIRROR_MOST || !PageNumbers::holds(last) {
        return None;
    }
    let (generation, covered) = AHEAD_SEEN.with(|seen| {
        let mut seen = seen.borrow_mut();
        if seen.0 != AHEAD_GEN.load(Acquire) {
            let j = journal();
            // (Read under the lock: no note moves it meanwhile.)
            seen.0 = AHEAD_GEN.load(Acquire);
            seen.1.clone_from(&j.ahead);
        }
        (seen.0, seen.1.iter().any(|&(a, b)| a <= first && last <= b))
    });
    if !known && !covered {
        return Some(false);
    }
    let Some(taken) = first
        .checked_sub(base)
        .and_then(|from| copied.get(from..last - base))
    else {
        return Some(false);
    };
    if ranged == 0 && taken.iter().any(|&at| at == 0) {
        return Some(false);
    }
    let all = (first..last).all(|page| MIRROR.get(page) <= taken[page - first].max(ranged));
    (AHEAD_GEN.load(Acquire) == generation).then_some(all)
}

/// A title-memory range whose changed pages another subsystem needs to read.
pub(crate) struct Tracked {
    start: usize,
    end: usize,
    seen: Mutex<BTreeMap<usize, u64>>,
}

/// Tracks a runtime GPU-memory range, including physical-page views when
/// `views` is true. Other process memory is not tracked.
pub(crate) fn track(start: usize, len: usize, views: bool) -> Option<Tracked> {
    let end = start.checked_add(len)?;
    if len == 0 || writes(start, end, views).is_none() {
        return None;
    }
    Some(Tracked {
        start,
        end,
        seen: Mutex::default(),
    })
}

struct Journal {
    /// Page number → the asking that last found it written.
    written: BTreeMap<usize, u64>,
    /// The same for each of a page's sixteen parts ([`KERNEL_PAGE`]), where
    /// the parts are known ([`parts_on`]); a page that is not here was
    /// written whole, as far as anyone knows.
    parts: std::collections::HashMap<usize, [u64; PARTS], std::hash::BuildHasherDefault<PageHash>>,
    /// Page ranges asked ahead for a submission's refreshes ([`ask_ahead`])
    /// and the asking that did: `writes` answers for a range inside one
    /// from the journal, without another kernel call.
    ahead: Vec<(usize, usize)>,
    ahead_asked: u64,
    /// The ahead asking stands for a whole submission ([`ask_once`]): no
    /// other ahead asking is made, and `ahead` stays, until
    /// [`ask_once_end`].
    kept: bool,
}

/// Read by many threads at once (a submission's refreshes run on several),
/// written only to note an answer: the kernel is asked, and view memory
/// guarded, with the range held in [`ASKING`] and not under this lock. Under
/// one lock for all of it those threads ran one at a time: 22 of 96 looks at
/// the submitting thread, and one in six of those at the six threads beside
/// it, found it waiting for that lock (run pooloff1).
static JOURNAL: RwLock<Journal> = RwLock::new(Journal {
    written: BTreeMap::new(),
    parts: std::collections::HashMap::with_hasher(std::hash::BuildHasherDefault::new()),
    ahead: Vec::new(),
    ahead_asked: 0,
    kept: false,
});

fn journal() -> std::sync::RwLockReadGuard<'static, Journal> {
    if let Ok(j) = JOURNAL.try_read() {
        return j;
    }
    waited(1, || JOURNAL.read().unwrap_or_else(|e| e.into_inner()))
}

fn journal_mut() -> std::sync::RwLockWriteGuard<'static, Journal> {
    if let Ok(j) = JOURNAL.try_write() {
        return j;
    }
    waited(2, || JOURNAL.write().unwrap_or_else(|e| e.into_inner()))
}

/// Since the last line: waits and nanoseconds of waiting, of all threads, for
/// the ranges held ([`ASKING`]), the journal to read it, the journal to note
/// in it, and the guards (faults of the title's among them).
#[cfg(feature = "diagnostics")]
static WAITS: [[std::sync::atomic::AtomicU64; 2]; 4] =
    [const { [const { std::sync::atomic::AtomicU64::new(0) }; 2] }; 4];

#[cfg(feature = "diagnostics")]
fn waited<T>(what: usize, f: impl FnOnce() -> T) -> T {
    use std::sync::atomic::Ordering::Relaxed;
    let began = std::time::Instant::now();
    let got = f();
    WAITS[what][0].fetch_add(1, Relaxed);
    WAITS[what][1].fetch_add(began.elapsed().as_nanos() as u64, Relaxed);
    got
}

#[cfg(not(feature = "diagnostics"))]
fn waited<T>(_: usize, f: impl FnOnce() -> T) -> T {
    f()
}

/// [`WAITS`], taken, for the log: per frame.
#[cfg(feature = "diagnostics")]
pub(crate) fn lock_waits(frames: f64) -> String {
    let of = |what: usize| {
        let [n, ns] = [0, 1].map(|i| WAITS[what][i].swap(0, std::sync::atomic::Ordering::Relaxed));
        format!(
            "{:.0} {:.2} ms",
            n as f64 / frames,
            ns as f64 / 1e6 / frames
        )
    };
    let [locked, waiting, holding, unlocked, opening, fell] = std::array::from_fn(|i| {
        FAULTS[i].swap(0, std::sync::atomic::Ordering::Relaxed) as f64 / frames
    });
    format!(
        "ranges held {}, journal read {}, journal noted in {}, guards {}; write faults opened under the guards' lock {locked:.0} \
         ({:.2} ms waiting for it, {:.2} ms holding it), without it {unlocked:.0} ({:.2} ms), going the locked way after all \
         {fell:.0} (VICTORY_FAULT_UNLOCKED)",
        of(0),
        of(1),
        of(2),
        of(3),
        waiting / 1e6,
        holding / 1e6,
        opening / 1e6
    )
}

/// The page ranges some thread is asking about: asking forgets what it
/// answers, so until the answer is in the journal no other thread may ask
/// about any of the same pages (it would be told they were not written).
/// Taken before the journal's lock, never under it.
static ASKING: (Mutex<Vec<(usize, usize)>>, Condvar) = (Mutex::new(Vec::new()), Condvar::new());

/// Pages `[first, last)` held in [`ASKING`] until dropped.
struct Asking(usize, usize);

#[cfg(debug_assertions)]
thread_local! {
    /// Debug builds: this thread holds everything ([`Asking::hold_all`]), so
    /// any hold it asks for again would wait for itself forever.
    static HOLDS_ALL: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

impl Asking {
    fn hold(first: usize, last: usize) -> Asking {
        #[cfg(debug_assertions)]
        assert!(
            !HOLDS_ALL.get(),
            "a thread that holds every asking asked for a hold again (it would wait for itself)"
        );
        let mut held = ASKING.0.lock().unwrap_or_else(|e| e.into_inner());
        if held.iter().any(|&(a, b)| a < last && first < b) {
            held = waited(0, || {
                let mut held = held;
                while held.iter().any(|&(a, b)| a < last && first < b) {
                    held = ASKING.1.wait(held).unwrap_or_else(|e| e.into_inner());
                }
                held
            });
        }
        held.push((first, last));
        Asking(first, last)
    }

    /// Everything: an asking for a whole submission.
    fn hold_all() -> Asking {
        let all = Asking::hold(0, usize::MAX);
        #[cfg(debug_assertions)]
        HOLDS_ALL.set(true);
        all
    }
}

impl Drop for Asking {
    fn drop(&mut self) {
        #[cfg(debug_assertions)]
        if (self.0, self.1) == (0, usize::MAX) {
            HOLDS_ALL.set(false);
        }
        let mut held = ASKING.0.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(i) = held.iter().position(|&r| r == (self.0, self.1)) {
            held.swap_remove(i);
        }
        drop(held);
        ASKING.1.notify_all();
    }
}

thread_local! {
    /// Room for the kernel's answer.
    static FOUND: std::cell::RefCell<Vec<usize>> = const { std::cell::RefCell::new(Vec::new()) };
}

// From trustno1-coder/VIctory-NVIDIA #2834 (101Leafy, 897b0f92): ranges the
// kernel refused are not asked about again for a while
// (`VICTORY_REFUSED_KEEP=0`: every asking goes to the kernel, as before).
// Measured there: 65.5 refused askings a frame -> 19.6, 2.57 ms -> 0.40 ms of
// kernel calls a frame, the picture unchanged.
thread_local! {
    /// Ranges (first page, past the last) the kernel refused this thread,
    /// the [`refusals_stand`] they stand under, and how many of the ranges
    /// in [`GIVEN`] it has looked at.
    static REFUSED: std::cell::RefCell<(u64, u64, std::collections::HashSet<(usize, usize)>)> =
        std::cell::RefCell::new((u64::MAX, 0, Default::default()));
}

/// Memory the title was given near a refused range (pages, first and past
/// the last), the last [`GIVEN_KEPT`] of it, and how many were ever put in.
static GIVEN: Mutex<(u64, std::collections::VecDeque<(usize, usize)>)> =
    Mutex::new((0, std::collections::VecDeque::new()));
/// [`GIVEN`]'s count, read with no lock.
static GIVEN_TOLD: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
const GIVEN_KEPT: usize = 256;

/// The MiB of address space a refused range touched, hashed to one bit
/// each: memory given anywhere else is not put in [`GIVEN`].
static NEAR: [std::sync::atomic::AtomicU64; 128] =
    [const { std::sync::atomic::AtomicU64::new(0) }; 128];

/// The bits of [`NEAR`] for the MiB of `[at, end)`, `f` called on each
/// (word, bit) until it says to stop; all of them past 8,192 MiB.
fn near_bits(at: usize, end: usize, mut f: impl FnMut(usize, u64) -> bool) {
    let (from, to) = (at >> 20, end.saturating_sub(1).max(at) >> 20);
    if to - from >= 8192 {
        for word in 0..NEAR.len() {
            if !f(word, u64::MAX) {
                return;
            }
        }
        return;
    }
    for mib in from..=to {
        let hash = (mib as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 51;
        if !f(hash as usize / 64, 1 << (hash % 64)) {
            return;
        }
    }
}

/// Whether a range the kernel refused is left unasked for a while
/// (`VICTORY_REFUSED_KEEP=0`: every asking goes to the kernel, as before).
fn keep_refusals() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("VICTORY_REFUSED_KEEP").is_none_or(|v| v != "0"))
}

/// What a refusal stands under: the 64 frames it was made in. Inside that
/// it stands until the title is given memory over it ([`refusals_given`]):
/// only memory allocated write-watched turns a refusal into an answer.
/// Freed memory, and views mapped or unmapped, stay refused. A refusal kept
/// by mistake costs time, not correctness: the range is guarded, as any
/// range the kernel refuses, and the asking after finds every page written
/// since. Every 64 frames all are asked again.
fn refusals_stand() -> u64 {
    crate::frame::current() / 64
}

/// The title was given memory at `[at, at + len)`: refusals of ranges that
/// overlap it are asked again.
fn refusals_given(at: usize, len: usize) {
    use std::sync::atomic::Ordering::{Relaxed, Release};
    if len == 0 || !keep_refusals() {
        return;
    }
    let mut near = false;
    near_bits(at, at.saturating_add(len), |word, bit| {
        near = NEAR[word].load(Relaxed) & bit != 0;
        !near
    });
    if !near {
        return;
    }
    let mut g = GIVEN.lock().unwrap_or_else(|e| e.into_inner());
    g.1.push_back((at / PAGE, at.saturating_add(len).div_ceil(PAGE)));
    if g.1.len() > GIVEN_KEPT {
        g.1.pop_front();
    }
    g.0 += 1;
    GIVEN_TOLD.store(g.0, Release);
}

/// This thread's refusals as they stand now: all gone with a new
/// [`refusals_stand`], those the title was given memory over since gone.
fn refusals<T>(f: impl FnOnce(&mut std::collections::HashSet<(usize, usize)>) -> T) -> T {
    refusals_at(refusals_stand(), f)
}

/// [`refusals`] under `stand` (for tests).
fn refusals_at<T>(
    stand: u64,
    f: impl FnOnce(&mut std::collections::HashSet<(usize, usize)>) -> T,
) -> T {
    use std::sync::atomic::Ordering::Acquire;
    REFUSED.with(|r| {
        let mut r = r.borrow_mut();
        let (at, seen, ranges) = &mut *r;
        if *at != stand {
            *at = stand;
            *seen = GIVEN_TOLD.load(Acquire);
            ranges.clear();
        } else if GIVEN_TOLD.load(Acquire) != *seen {
            let g = GIVEN.lock().unwrap_or_else(|e| e.into_inner());
            let new = (g.0 - *seen) as usize;
            if new > g.1.len() {
                ranges.clear();
            } else {
                for &(a, b) in g.1.iter().skip(g.1.len() - new) {
                    ranges.retain(|&(first, last)| b <= first || last <= a);
                }
            }
            *seen = g.0;
        }
        f(ranges)
    })
}

/// A refusal of `[first, last)` noted ([`kernel_written`]).
fn refused(first: usize, last: usize) {
    near_bits(first * PAGE, last * PAGE, |word, bit| {
        NEAR[word].fetch_or(bit, std::sync::atomic::Ordering::Relaxed);
        true
    });
    refusals(|r| r.insert((first, last)));
}

/// The pages of `[first, last)` the kernel says were written since it was
/// last asked, in order, each once, with their written parts; `None` if the range is not write-watched
/// memory of one reservation. The caller holds the range ([`Asking`]).
fn kernel_written(first: usize, last: usize) -> Option<Vec<(usize, u16)>> {
    use windows_sys::Win32::System::Memory::GetWriteWatch;
    const WRITE_WATCH_FLAG_RESET: u32 = 1;
    if keep_refusals() && refusals(|r| r.contains(&(first, last))) {
        return None;
    }
    FOUND.with(|found| {
        let mut found = found.borrow_mut();
        let mut count = (last - first) * PAGE / KERNEL_PAGE;
        if found.len() < count {
            found.resize(count, 0);
        }
        let mut granularity = 0;
        #[cfg(feature = "diagnostics")]
        let started = std::time::Instant::now();
        // SAFETY: the answer buffer holds `count` entries.
        let failed = unsafe {
            GetWriteWatch(
                WRITE_WATCH_FLAG_RESET,
                (first * PAGE) as *const _,
                (last - first) * PAGE,
                found.as_mut_ptr().cast(),
                &mut count,
                &mut granularity,
            )
        } != 0;
        #[cfg(feature = "diagnostics")]
        {
            tally(10, u64::from(failed));
            tally(11, started.elapsed().as_nanos() as u64);
        }
        if failed {
            if keep_refusals() {
                refused(first, last);
            }
            return None;
        }
        #[cfg(feature = "diagnostics")]
        {
            tally(12, count as u64);
            use crate::copystat::{C, add};
            add(C::Watches, 1);
            add(C::WatchUs, started.elapsed().as_micros() as u64);
            slow(started.elapsed().as_micros() as u64);
            tally(0, 1);
            tally(1, ((last - first) * (PAGE >> 10)) as u64);
        }
        let mut pages: Vec<(usize, u16)> = Vec::new();
        for &at in &found[..count] {
            let (page, part) = (at / PAGE, 1u16 << (at % PAGE / KERNEL_PAGE));
            match pages.last_mut() {
                Some((last, parts)) if *last == page => *parts |= part,
                _ => pages.push((page, part)),
            }
        }
        Some(pages)
    })
}

/// Ranges of one submission closer than this are asked about together:
/// walking the pages between them costs less than another kernel call (a
/// call that resets written pages costs 30-70 microseconds whatever the
/// range). `VICTORY_ASK_GAP_KB=<n>` (0 to 65,536; after elaboratecl/
/// VIctory-AMD-4K c825a488, whose default is 256 KiB: larger gaps sweep
/// unrelated hot title pages into the reset, and the title's threads take
/// the page faults) sets it; unset: 8 MiB, as before.
const AHEAD_GAP: usize = (8 << 20) / PAGE;
fn ahead_gap() -> usize {
    static GAP: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
    *GAP.get_or_init(|| ask_gap_pages(std::env::var("VICTORY_ASK_GAP_KB").ok().as_deref()))
}

/// [`ahead_gap`] from the switch's text, in pages.
fn ask_gap_pages(text: Option<&str>) -> usize {
    text.and_then(|v| v.trim().parse::<usize>().ok())
        .map_or(AHEAD_GAP, |kb| (kb.min(64 << 10) << 10) / PAGE)
}
/// The most one asking covers (its answer needs 8 bytes per 4 KiB page).
const AHEAD_MAX: usize = (1 << 30) / PAGE;

/// Asks the kernel about many ranges `(start, end)` at once, before the
/// [`writes`] of each: ranges close together are one asking, and `writes`
/// then answers from the journal until [`ask_ahead_done`]. The world's
/// submissions refresh thousands of host copies (6,664 askings a frame,
/// 456 ms, in run 14). Ranges that are not write-watched, or lie alone, are
/// left to `writes`.
pub(crate) fn ask_ahead(ranges: &[(usize, usize)]) {
    ask_ahead_held(ranges, false, None);
}

/// `VICTORY_ASK_HOLD_RUNS=1` (off by default): a submission's asking
/// ([`ask_once`], [`ask_more`], [`ask_ahead`]) holds in [`ASKING`] only the
/// page spans it asks the kernel about (its ranges joined across the gaps it
/// asks over), not everything ([`Asking::hold_all`]).
///
/// Why: with everything held the submission's asking waited for every other
/// thread's asking of any memory to end first, and they for it: the heap
/// twin's pass over its whole heap (one hold of ~174 MB for 1.5-2 ms, 6.2
/// a frame), the heaps' records begun at the same moment by every submission
/// (`crate::descriptor`, 6.9 ms of asking a frame), the texture pass. Run
/// 20261204-190533 (b21j): 9.2 ms a frame of the submitting thread "asking
/// the write watch" for 22.6 askings.
///
/// What is the same: no two threads ask about the same page at once, and an
/// answer is in the journal before its pages are let go, as before; the
/// spans held are the very runs asked (gaps between ranges included), taken
/// all or none ([`Askings`]) before the first of them is asked and held
/// until both parts are noted, as `hold_all` was. Memory outside them was
/// never asked by this asking, so whoever asks it meanwhile is not told a
/// page is clean that this asking reset. Own code.
fn hold_runs() -> bool {
    #[cfg(test)]
    if HOLD_RUNS_IN_TEST.get() {
        return true;
    }
    crate::asked_for!("VICTORY_ASK_HOLD_RUNS")
}

#[cfg(test)]
thread_local! {
    /// [`hold_runs`], for this thread.
    static HOLD_RUNS_IN_TEST: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Of `pieces` (page ranges, sorted), the groups asked together, as index
/// ranges `(i, k)`: pieces closer than [`ahead_gap`], at most
/// [`AHEAD_MAX`] pages from the first's start to the last's end. With
/// `within` (held spans, in order, apart): a group never runs from one span
/// into another.
fn ask_groups(pieces: &[(usize, usize)], within: Option<&[(usize, usize)]>) -> Vec<(usize, usize)> {
    let span_of =
        |first: usize| within.map(|spans| spans.partition_point(|&(_, end)| end <= first));
    let mut groups = Vec::new();
    let mut i = 0;
    while i < pieces.len() {
        let first = pieces[i].0;
        let mut last = pieces[i].1;
        let span = span_of(first);
        let mut k = i + 1;
        while k < pieces.len()
            && pieces[k].0 <= last + ahead_gap()
            && last.max(pieces[k].1) - first <= AHEAD_MAX
            && span_of(pieces[k].0) == span
        {
            last = last.max(pieces[k].1);
            k += 1;
        }
        groups.push((i, k));
        i = k;
    }
    groups
}

/// The page ranges of `ranges` a submission's asking asks the kernel about
/// (not view memory known by its bits), sorted.
fn ask_pieces(ranges: &[(usize, usize)]) -> Vec<(usize, usize)> {
    let mut pieces: Vec<(usize, usize)> = ranges
        .iter()
        // Not view memory known by its bits: the kernel would refuse the
        // asking (and, asked together with others, theirs).
        .filter(|r| r.0 < r.1 && !published(r.0, r.1))
        .map(|&(start, end)| (start / PAGE, end.div_ceil(PAGE)))
        .collect();
    pieces.sort_unstable();
    pieces
}

/// The spans of page groups of `pieces` (sorted), merged: what an asking of
/// them holds with [`hold_runs`].
fn group_spans(pieces: &[(usize, usize)]) -> Vec<(usize, usize)> {
    merged(
        ask_groups(pieces, None)
            .into_iter()
            .map(|(i, k)| {
                let last = pieces[i..k]
                    .iter()
                    .map(|p| p.1)
                    .max()
                    .unwrap_or(pieces[i].0);
                (pieces[i].0, last)
            })
            .collect(),
    )
}

/// Whether pages `[first, last)` lie in one of `spans` (in order, apart).
fn inside_spans(spans: &[(usize, usize)], first: usize, last: usize) -> bool {
    let i = spans.partition_point(|&(_, end)| end <= first);
    spans.get(i).is_some_and(|&(a, b)| a <= first && last <= b)
}

/// [`ask_ahead`]; `held`: the caller holds everything ([`Asking::hold_all`])
/// or, with `within`, those spans ([`hold_runs`]): only pieces inside them
/// are asked, and no group runs from one into another.
fn ask_ahead_held(ranges: &[(usize, usize)], held: bool, within: Option<&[(usize, usize)]>) {
    // The submission's one asking stands ([`ask_once`]): what it does not hold is left to
    // `writes`. Looked at first: a frame flushes some 70 times with it standing, and the
    // pieces below would be filtered, gathered and sorted for nothing (no side effects).
    if journal().kept {
        return;
    }
    let mut pieces = ask_pieces(ranges);
    if let Some(spans) = within {
        pieces.retain(|&(first, last)| inside_spans(spans, first, last));
    }
    if pieces.len() < 2 {
        return;
    }
    let groups = ask_groups(&pieces, within);
    // (Read once: `VICTORY_AB` may turn it between two reads.)
    let runs_only = hold_runs();
    let _all = (!held && !runs_only).then(Asking::hold_all);
    let _runs = (!held && runs_only).then(|| Askings::hold(group_spans(&pieces)));
    let (mut asked, mut written) = (Vec::new(), Vec::new());
    for (i, k) in groups {
        ask_run(&pieces[i..k], &mut asked, &mut written);
    }
    note_hot(&written);
    let mut j = journal_mut();
    j.ahead_asked = next_asking();
    j.ahead = asked;
    let now = j.ahead_asked;
    for (page, parts) in written {
        j.note(page, parts, now);
    }
    ahead_moved();
}

/// Since the last frame line: the kernel askings that took a millisecond
/// or more, their microseconds, and the longest asking's. An asking walks
/// page tables, some ten microseconds for most ranges; in run 75 the 2,644
/// askings of a frame took 219 ms in the lines where the pass over the
/// heap's views ran long, 25-50 ms in the others. These numbers say
/// whether a few askings wait for something or all of them are slow.
#[cfg(feature = "diagnostics")]
static SLOW: [std::sync::atomic::AtomicU64; 3] =
    [const { std::sync::atomic::AtomicU64::new(0) }; 3];

#[cfg(feature = "diagnostics")]
fn slow(us: u64) {
    use std::sync::atomic::Ordering::Relaxed;
    if us >= 1000 {
        SLOW[0].fetch_add(1, Relaxed);
        SLOW[1].fetch_add(us, Relaxed);
    }
    SLOW[2].fetch_max(us, Relaxed);
}

/// [`SLOW`], taken.
#[cfg(feature = "diagnostics")]
pub(crate) fn slow_asks() -> [u64; 3] {
    [0, 1, 2].map(|i| SLOW[i].swap(0, std::sync::atomic::Ordering::Relaxed))
}

/// Whether a thread asks, between a submission's askings, about the memory
/// they found written (`VICTORY_ASK_EARLY=<ms>` between its rounds; off
/// unless given: in run cpu-2 the submissions' own askings were none the
/// cheaper for its 650 a frame, 12 to 18 ms where 9 were).
///
/// An asking's cost is the pages it finds written and resets, some 1.4
/// microseconds each, and the title writes 7,000 a frame: the first
/// submission that refreshes its 174 MB heap stood 8 to 10 ms in one call
/// (session play-1125-0203). Asked a little at a time while the title
/// records, the same pages are in the journal when the submission comes, and
/// its own asking finds those written since.
///
/// Nothing is seen later than before: a page goes into the journal as found
/// written by an asking of its own number, as from any thread that asks, and
/// the submission still asks for itself. A page the title writes again after
/// such a round faults once more.
fn early() -> Option<std::time::Duration> {
    static EVERY: std::sync::OnceLock<Option<std::time::Duration>> = std::sync::OnceLock::new();
    *EVERY.get_or_init(|| {
        let ms = match std::env::var("VICTORY_ASK_EARLY") {
            Ok(v) => v.trim().parse::<f64>().unwrap_or(2.0),
            Err(_) => 0.0,
        };
        std::time::Duration::try_from_secs_f64(ms / 1000.0)
            .ok()
            .filter(|d| !d.is_zero())
    })
}

/// The pieces of memory (by [`EARLY_PIECE`] pages) that submissions' askings
/// found written lately: how many pages each, halved every round of 64.
static HOT: Mutex<BTreeMap<usize, u32>> = Mutex::new(BTreeMap::new());
/// The pieces asked in a round, at most.
const EARLY_MOST: usize = 24;
/// The pages of a piece: 2 MiB.
const EARLY_PIECE: usize = (2 << 20) / PAGE;
/// Told when a submission asked.
static HOT_MOVED: Condvar = Condvar::new();

/// Since the last frame line: pieces asked early, the microseconds of it.
static EARLY: [std::sync::atomic::AtomicU64; 2] =
    [const { std::sync::atomic::AtomicU64::new(0) }; 2];

/// [`EARLY`], taken.
#[cfg(feature = "diagnostics")]
pub(crate) fn early_asks() -> [u64; 2] {
    [0, 1].map(|i| EARLY[i].swap(0, std::sync::atomic::Ordering::Relaxed))
}

/// A submission's asking found `written` (pages).
fn note_hot(written: &[(usize, u16)]) {
    let Some(every) = early() else {
        return;
    };
    let mut hot = HOT.lock().unwrap_or_else(|e| e.into_inner());
    for (page, _) in written {
        let n = hot.entry(page / EARLY_PIECE).or_default();
        *n = (*n + 1).min(1 << 10);
    }
    HOT_MOVED.notify_one();
    drop(hot);
    static STARTED: std::sync::Once = std::sync::Once::new();
    STARTED.call_once(|| {
        let _ = std::thread::Builder::new()
            .name("victory-ask-early".into())
            .spawn(move || ask_early(every));
    });
}

fn ask_early(every: std::time::Duration) {
    use std::sync::atomic::Ordering::Relaxed;
    // So many rounds without a submission's asking: wait for one.
    const IDLE: u32 = 100;
    let mut round = 0u32;
    let mut idle = 0;
    let mut last = 0u64;
    loop {
        std::thread::sleep(every);
        let pieces: Vec<usize> = {
            let mut hot = HOT.lock().unwrap_or_else(|e| e.into_inner());
            let now = ASKED.load(Relaxed);
            idle = if now == last { idle + 1 } else { 0 };
            while idle > IDLE {
                hot = HOT_MOVED.wait(hot).unwrap_or_else(|e| e.into_inner());
                idle = 0;
            }
            round += 1;
            if round % 64 == 0 {
                hot.retain(|_, n| {
                    *n /= 2;
                    *n > 0
                });
            }
            // The most written: a piece with a few pages is as dear to ask as
            // one with many.
            let mut most: Vec<(u32, usize)> = hot
                .iter()
                .filter(|h| *h.1 >= 16)
                .map(|(&p, &n)| (n, p))
                .collect();
            most.sort_unstable_by(|a, b| b.cmp(a));
            most.into_iter().take(EARLY_MOST).map(|(_, p)| p).collect()
        };
        let began = std::time::Instant::now();
        let mut asked = 0;
        for piece in pieces {
            // (A submission's asking stands: what it holds is answered from
            // the journal, and costs nothing here.)
            if published(piece * EARLY_PIECE * PAGE, (piece + 1) * EARLY_PIECE * PAGE) {
                continue;
            }
            asked += 1;
            let _ = writes(
                piece * EARLY_PIECE * PAGE,
                (piece + 1) * EARLY_PIECE * PAGE,
                false,
            );
        }
        EARLY[0].fetch_add(asked, Relaxed);
        EARLY[1].fetch_add(began.elapsed().as_micros() as u64, Relaxed);
        last = ASKED.load(Relaxed);
    }
}

/// The submission's refreshes are done: `writes` asks the kernel again.
pub(crate) fn ask_ahead_done() {
    let mut j = journal_mut();
    if !j.kept {
        j.ahead.clear();
        ahead_moved();
    }
}

/// Whether a submission asks the kernel once, before its first refresh,
/// about every range its lists refresh (`VICTORY_ASK_ONCE=1`; off by
/// default).
///
/// A submission's refreshes are done in groups, between the title's own
/// buffer copies (each copy flushes the refreshes recorded before it), and
/// every group asked the kernel again: 2,644 askings a frame, 70 a
/// submission. With the switch the journal answers all of them from one
/// asking made when the submission starts.
///
/// What changes: memory the title's other threads write while the
/// submission is being prepared is seen by the next submission's asking,
/// not by this one's later groups. What this submission's lists read was
/// written before they were submitted, so before the asking. Our own
/// writes into title memory while preparing are told to the journal
/// ([`wrote`]) or end the asking ([`ask_once_end`]).
pub(crate) fn once() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    // On by default since run 81 (with card buffers: 375-450 ms a frame
    // against 573-647, the picture unchanged over four minutes);
    // `VICTORY_ASK_ONCE=0` asks per range, as before.
    *ON.get_or_init(|| std::env::var_os("VICTORY_ASK_ONCE").is_none_or(|v| v != "0"))
}

/// With [`once`]: asks about `ranges` (everything a submission's lists
/// refresh) as [`ask_ahead`] does, and lets that asking stand until
/// [`ask_once_end`].
pub(crate) fn ask_once(ranges: &[(usize, usize)]) {
    if !once() {
        return;
    }
    ask_once_end();
    // With [`hold_runs`]: both parts under one hold of the spans they ask
    // (all or none), not of everything.
    if hold_runs() {
        let spans = group_spans(&ask_pieces(ranges));
        let _runs = Askings::hold(spans.clone());
        ask_ahead_held(ranges, true, Some(&spans));
        ask_rest(ranges, true, Some(&spans));
        return;
    }
    // Both parts under one hold of everything (taken here, before the
    // journal's lock as always): a second hold waited for the other
    // threads' askings again, about 0.5 ms a time (edckis/VIopus e000e02,
    // run fills-ab3), and no other asking now comes between the parts.
    let _all = Asking::hold_all();
    ask_ahead_held(ranges, true, None);
    ask_rest(ranges, true, None);
}

/// [`ask_once`] after its [`ask_ahead`]: what that left to `writes`, and the
/// asking stands. `held`: the caller holds everything, or with `within`
/// those spans ([`hold_runs`]; ranges outside them are left to `writes`).
fn ask_rest(ranges: &[(usize, usize)], held: bool, within: Option<&[(usize, usize)]>) {
    let _all = (!held).then(Asking::hold_all);
    let mut ahead = {
        let mut j = journal_mut();
        // (Holding only some spans, others ask beside this: the ranges of
        // the asking that stands stay answered from the journal meanwhile.)
        if within.is_some() {
            j.ahead.clone()
        } else {
            ahead_moved();
            std::mem::take(&mut j.ahead)
        }
    };
    // `ask_ahead` leaves a range that lies alone to `writes`, which asks
    // once per flush: with one asking for the submission that was every
    // such range asked again at each of its 70 flushes (run 76: 2,300
    // askings a frame with the switch on, as without it). They are asked
    // here, once; what is not write-watched stays with `writes`.
    let mut written = Vec::new();
    for &(start, end) in ranges {
        if start >= end || published(start, end) {
            continue;
        }
        let (first, last) = (start / PAGE, end.div_ceil(PAGE));
        if within.is_some_and(|spans| !inside_spans(spans, first, last)) {
            continue;
        }
        if !ahead.iter().any(|&(a, b)| a <= first && last <= b)
            && let Some(pages) = kernel_written(first, last)
        {
            written.extend(pages);
            ahead.push((first, last));
        }
    }
    note_hot(&written);
    let mut j = journal_mut();
    // A number of its own, and the one this asking stands under: between
    // the two parts another thread may have asked about a range of the
    // second, copied it, and the title written it since. Under the first
    // part's number that write was older than the copy, and never copied.
    let now = next_asking();
    j.ahead_asked = now;
    for (page, parts) in written {
        j.note(page, parts, now);
    }
    j.kept = !ahead.is_empty();
    j.ahead = ahead;
    ahead_moved();
}

/// `VICTORY_ASK_FIRST=1` (off by default; with [`once`]): a submission's one
/// asking is begun as soon as the submission has the lock, on a thread kept
/// for it ([`ask_first`]), beside the planning of the steps done on the card
/// and the look at the flights in the air; the submission waits for it where
/// it asked before, and asks for more there if it has to ([`ask_more`]).
///
/// From readmet3xt-lab/foxhound 1af17ab (port of VIctory-NVIDIA edbf86e8,
/// GPL-3.0-or-later). Why: the asking is the kernel resetting the pages
/// found written, 4 to 5 ms a frame on the thread a frame waits for, and it
/// reads nothing the steps before it make. What changes: the asking is made a
/// few hundred microseconds earlier; memory the title's other threads write
/// in that time is seen by the next submission's asking, as what they write
/// while the refreshes run is today. After a wait for flights (what they
/// landed is title memory written) the asking is made again, whole.
pub(crate) fn first() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| once() && std::env::var_os("VICTORY_ASK_FIRST").is_some_and(|v| v == "1"))
}

/// A submission's one asking, begun by [`ask_first`]: whether it is made.
pub(crate) struct AskedFirst(std::sync::Arc<(Mutex<bool>, Condvar)>);

impl AskedFirst {
    /// Until that asking is made (or has given up: [`ask_more`] finds out).
    pub(crate) fn wait(self) {
        let done = &*self.0;
        let mut made = done.0.lock().unwrap_or_else(|e| e.into_inner());
        while !*made {
            made = done.1.wait(made).unwrap_or_else(|e| e.into_inner());
        }
    }
}

/// From readmet3xt-lab/foxhound PR #93 (78ae384, GPL-3.0-or-later): the
/// priority of the thread kept for [`ask_first`] (`VICTORY_ASK_PRIORITY=<n>`,
/// -2 to 2; 2, the highest, by default; `ab`: 2 and the helper priority by
/// turns every 20 seconds, said in the log). Upstream (RTX 4070, 5600X) the
/// thread was woken ~150 us after its job was sent, 2.5-3.0 ms a frame; at the
/// highest priority 0.3 ms queued and the frame median ~1.3 ms less.
fn ask_thread_priority() {
    use std::cell::Cell;
    use windows_sys::Win32::System::Threading::{GetCurrentThread, SetThreadPriority};
    if std::thread::current().name() != Some("victory-ask") {
        return;
    }
    static MODE: std::sync::OnceLock<Option<i32>> = std::sync::OnceLock::new();
    // Some(n): that; None: by turns.
    let mode = *MODE
        .get_or_init(|| parse_ask_priority(std::env::var("VICTORY_ASK_PRIORITY").ok().as_deref()));
    if mode.is_none() {
        static SAID: std::sync::Once = std::sync::Once::new();
        SAID.call_once(|| tracing::info!("the asking thread at the highest priority by turns, 20 seconds each (VICTORY_ASK_PRIORITY=ab)"));
    }
    thread_local! {
        static SET: Cell<Option<i32>> = const { Cell::new(None) };
    }
    let want = match mode {
        Some(p) => p,
        None => {
            let unix_ms = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_millis() as u64);
            let on = (unix_ms / 20_000).is_multiple_of(2);
            if SET.get().is_none_or(|p| (p == 2) != on) {
                tracing::info!(
                    "ask-priority switch {unix_ms} {}",
                    if on { "on" } else { "off" }
                );
            }
            if on { 2 } else { helper_priority() }
        }
    };
    if SET.get() != Some(want) {
        // SAFETY: this thread's own priority.
        unsafe { SetThreadPriority(GetCurrentThread(), want) };
        SET.set(Some(want));
    }
}

/// `VICTORY_ASK_PRIORITY` (foxhound PR #93): `None` for `ab`, else -2..=2 (2
/// when unset or not a number).
fn parse_ask_priority(v: Option<&str>) -> Option<i32> {
    match v.map(str::trim) {
        Some("ab") => None,
        Some(v) => Some(v.parse::<i32>().map_or(2, |p| p.clamp(-2, 2))),
        None => Some(2),
    }
}

/// The priority the asking thread is made at: `VICTORY_HELPER_PRIORITY`, else
/// above normal (the submitting thread waits for it).
fn helper_priority() -> i32 {
    std::env::var("VICTORY_HELPER_PRIORITY")
        .ok()
        .and_then(|v| v.trim().parse::<i32>().ok())
        .map_or(1, |p| p.clamp(-2, 2))
}

/// [`ask_once`] of `ranges`, begun on the thread kept for it ([`first`]);
/// here and now if there is no such thread.
pub(crate) fn ask_first(ranges: Vec<(usize, usize)>) -> AskedFirst {
    type Job = Box<dyn FnOnce() + Send>;
    static THREAD: std::sync::OnceLock<Option<Mutex<std::sync::mpsc::Sender<Job>>>> =
        std::sync::OnceLock::new();
    let done = std::sync::Arc::new((Mutex::new(false), Condvar::new()));
    let told = done.clone();
    let job: Job = Box::new(move || {
        ask_thread_priority();
        // (However it ends, the submission that waits goes on: where no
        // asking stands it makes its own.)
        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| ask_once(&ranges)));
        *told.0.lock().unwrap_or_else(|e| e.into_inner()) = true;
        told.1.notify_all();
    });
    let thread = THREAD.get_or_init(|| {
        let (send, jobs) = std::sync::mpsc::channel::<Job>();
        std::thread::Builder::new()
            .name("victory-ask".into())
            .spawn(move || {
                crate::cores::keep_helper_on_fast_cores("victory-ask");
                use windows_sys::Win32::System::Threading::{GetCurrentThread, SetThreadPriority};
                // SAFETY: this thread's own priority.
                unsafe { SetThreadPriority(GetCurrentThread(), helper_priority()) };
                jobs.into_iter().for_each(|job| job())
            })
            .ok()
            .map(|_| Mutex::new(send))
    });
    match thread {
        Some(send) => {
            if let Err(job) = send.lock().unwrap_or_else(|e| e.into_inner()).send(job) {
                (job.0)();
            }
        }
        None => job(),
    }
    AskedFirst(done)
}

/// After [`ask_first`] was waited for: asks about what of `ranges` the
/// asking that stands does not hold, and it stands on; all of them, as
/// [`ask_once`] does, if none stands. Whether anything was asked.
pub(crate) fn ask_more(ranges: &[(usize, usize)]) -> bool {
    if !once() {
        return false;
    }
    let held = {
        let j = journal();
        j.kept.then(|| j.ahead.clone())
    };
    let Some(held) = held else {
        ask_once(ranges);
        return true;
    };
    // (Outside the journal's lock: `published` has locks of its own.)
    let all_held = ranges.iter().all(|&(start, end)| {
        let (first, last) = (start / PAGE, end.div_ceil(PAGE));
        start >= end || published(start, end) || held.iter().any(|&(a, b)| a <= first && last <= b)
    });
    if all_held {
        return false;
    }
    if hold_runs() {
        // Only what the asking that stands does not hold, each range by
        // itself as `ask_rest` asks it.
        let spans = merged(
            ranges
                .iter()
                .filter(|&&(start, end)| start < end && !published(start, end))
                .map(|&(start, end)| (start / PAGE, end.div_ceil(PAGE)))
                .filter(|&(first, last)| !held.iter().any(|&(a, b)| a <= first && last <= b))
                .collect(),
        );
        let _runs = Askings::hold(spans.clone());
        ask_rest(ranges, true, Some(&spans));
        return true;
    }
    ask_rest(ranges, false, None);
    true
}

/// The submission's one asking stands no longer: its refreshes are done,
/// or title memory was written in a way the journal was not told.
pub(crate) fn ask_once_end() {
    let mut j = journal_mut();
    if j.kept {
        j.kept = false;
        j.ahead.clear();
        ahead_moved();
    }
}

/// We wrote title memory `[at, at + len)` while a submission's one asking
/// stands (the title's buffer copies, done at submission): its pages count
/// as written after that asking, so the refreshes that follow copy them.
pub(crate) fn wrote(at: usize, len: usize) {
    let mut j = journal_mut();
    if !j.kept || len == 0 {
        return;
    }
    let now = next_asking();
    // What is copied from now on counts as copied after these writes (fork
    // PR 410): answers older than the writes in them made every refresh
    // until the next asking copy the pages again.
    j.ahead_asked = now;
    let parts = parts_of_bytes(at, len);
    let parts_at = |page: usize| {
        if note_parts() {
            parts
                .iter()
                .find(|&&(p, _)| p == page)
                .map_or(WHOLE, |&(_, m)| m)
        } else {
            WHOLE
        }
    };
    for page in at / PAGE..at.saturating_add(len).div_ceil(PAGE) {
        j.note(page, parts_at(page), now);
    }
    for (block, others) in elsewhere(at, len) {
        let parts = parts_at(block / PAGE);
        for other in others {
            j.note(other / PAGE, parts, now);
        }
    }
}

/// Whether what we write into title memory ourselves ([`wrote`]) and what
/// lands through another view of its pages ([`landed_beside`]) is noted in
/// the journal by its 4 KiB parts at every view of the page, so the
/// refreshes that follow copy those parts and not the whole 64 KiB page
/// (`VICTORY_NOTE_PARTS=1`; off: whole pages, as before). The kernel's
/// answers were noted by their parts already (`VICTORY_PAGE_PARTS`).
fn note_parts() -> bool {
    #[cfg(test)]
    if NOTE_PARTS_IN_TEST.get() {
        return true;
    }
    crate::asked_for!("VICTORY_NOTE_PARTS")
}

#[cfg(test)]
thread_local! {
    /// [`note_parts`], for this thread.
    static NOTE_PARTS_IN_TEST: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// The 64 KiB pages of `[at, at + len)` and, of each, the 4 KiB parts the
/// bytes touch (a bit each), in page order.
fn parts_of_bytes(at: usize, len: usize) -> Vec<(usize, u16)> {
    let mut out: Vec<(usize, u16)> = Vec::new();
    if len == 0 {
        return out;
    }
    let end = at.saturating_add(len);
    let mut part = at / KERNEL_PAGE;
    let last = (end - 1) / KERNEL_PAGE;
    while part <= last {
        let (page, bit) = (part / PARTS, 1u16 << (part % PARTS));
        match out.last_mut() {
            Some((p, m)) if *p == page => *m |= bit,
            _ => out.push((page, bit)),
        }
        part += 1;
    }
    out
}

/// Other block addresses (`PAGE` bytes each) the title shows the pages of
/// `[at, at + len)` at, whatever `VICTORY_VIEW_GUARD` says; `None` if one of
/// them is shown in very many views (from trustno1-coder/VIctory-NVIDIA
/// #3109, for `VICTORY_SCOPED_WRITES`).
pub(crate) fn elsewhere_blocks(at: usize, len: usize) -> Option<Vec<usize>> {
    if len == 0 {
        return Some(Vec::new());
    }
    crate::inplace::shown_elsewhere_all(at / BLOCK * BLOCK, at.saturating_add(len))
}

/// The blocks of `[at, at + len)` whose pages the title shows at other
/// addresses too, and there.
fn elsewhere(at: usize, len: usize) -> Vec<(usize, Vec<usize>)> {
    if !view_guard() || len == 0 {
        return Vec::new();
    }
    crate::inplace::shown_elsewhere(at / BLOCK * BLOCK, at.saturating_add(len))
}

/// One kernel asking for `pieces` (page ranges in order); by halves if it
/// fails, as a run across two reservations or into memory that is not
/// write-watched does. A piece alone is left to [`writes`]. Adds what was
/// asked to `asked` and the pages found written to `written`.
fn ask_run(
    pieces: &[(usize, usize)],
    asked: &mut Vec<(usize, usize)>,
    written: &mut Vec<(usize, u16)>,
) {
    if pieces.len() < 2 {
        return;
    }
    let first = pieces[0].0;
    let last = pieces.iter().map(|p| p.1).max().unwrap_or(first);
    if let Some(pages) = kernel_written(first, last) {
        written.extend(pages);
        asked.push((first, last));
        return;
    }
    let (a, b) = pieces.split_at(pieces.len() / 2);
    ask_run(a, asked, written);
    ask_run(b, asked, written);
}

/// What [`writes`] would say of `[start, end)` from the journal alone, if
/// the range lies in one asked ahead ([`ask_ahead`], [`ask_once`]): the
/// pages written since tracking began and the asking that last found each
/// written, with the number of the asking that stands (as [`writes`] gives
/// it). `None` if the kernel would have to be asked.
pub(crate) fn asked(start: usize, end: usize) -> Option<(u64, Vec<(usize, u64)>)> {
    let (first, last) = (start / PAGE, end.div_ceil(PAGE));
    let j = journal();
    j.ahead
        .iter()
        .any(|&(a, b)| a <= first && last <= b)
        .then(|| {
            (
                j.ahead_asked,
                j.written
                    .range(first..last)
                    .map(|(&p, &w)| (p, w))
                    .collect(),
            )
        })
}

/// [`writes`], only the pages written after asking `after` (the graphics
/// heap's twin, `crate::heap_twin`).
pub(crate) fn writes_after(
    start: usize,
    end: usize,
    guarded: bool,
    after: u64,
) -> Option<(u64, Vec<(usize, u64)>)> {
    let (now, mut pages) = writes(start, end, guarded)?;
    pages.retain(|&(_, written)| written > after);
    Some((now, pages))
}

/// Whether the kernel watches the writes of `[start, end)` (or, `guarded`,
/// they can be tracked by guards).
pub(crate) fn can_track(start: usize, end: usize, guarded: bool) -> bool {
    writes(start, end, guarded).is_some()
}

/// The pages of `[start, end)` (whole pages) as last written, for pages
/// written since tracking began: `(page number, asking)` in page order, and
/// this asking's number, which is higher than any in the list but those the
/// kernel just reported. `None` if the memory is not write-watched (nor,
/// with `guarded`, view memory, which is then guarded).
pub(crate) fn writes(start: usize, end: usize, guarded: bool) -> Option<(u64, Vec<(usize, u64)>)> {
    // Guarding asks Windows about the pages and protects them: a lazy view
    // is none to it yet. (Not so a view in the books alone, which is
    // guarded there: [`use_soft_views`].)
    if guarded && soft().is_none() {
        materialize(start, end.saturating_sub(start));
    }
    let (first, last) = (start / PAGE, end.div_ceil(PAGE));
    let of = |j: &Journal| -> Vec<(usize, u64)> {
        j.written
            .range(first..last)
            .map(|(&p, &w)| (p, w))
            .collect()
    };
    // Asked ahead with the submission's other ranges: the journal has it.
    let ahead = |j: &Journal| {
        j.ahead
            .iter()
            .any(|&(a, b)| a <= first && last <= b)
            .then(|| (j.ahead_asked, of(j)))
    };
    if let Some(known) = ahead(&journal()) {
        return Some(known);
    }
    // Read-only since an asking noted it: the bits first, then the journal.
    if guarded && published(start, end) {
        #[cfg(feature = "diagnostics")]
        {
            tally(2, 1);
            crate::faultbook::note(crate::faultbook::What::Known, first, last, 0);
        }
        let j = journal();
        return Some((next_asking(), of(&j)));
    }
    // From trustno1-coder/VIctory-NVIDIA #2745 (b36fff9e): asked unguarded,
    // view memory read-only by our hand keeps no written pages: the kernel
    // refuses the asking, and the answer is `None` without it. Textures in
    // view memory ask so before asking guarded (361 refused askings a frame
    // upstream). `VICTORY_UNGUARDED_VIEW_SKIP=0`: asked as before.
    if !guarded && light() && unguarded_view_skip() && PROTECTED.any(first, last) {
        return None;
    }
    // Asked, and the answer noted, with the range held: nothing else asks
    // about any of it in between.
    let _range = Asking::hold(first, last);
    if let Some(known) = ahead(&journal()) {
        return Some(known);
    }
    let mut guards_asked = false;
    // (View memory read-only by our hand: the kernel would refuse.)
    let refused = guarded && light() && PROTECTED.any(first, last);
    let pages = match if refused {
        None
    } else {
        kernel_written(first, last)
    } {
        Some(pages) => pages,
        None => {
            guards_asked = true;
            if !guarded {
                return None;
            }
            #[cfg(feature = "diagnostics")]
            let guarding = std::time::Instant::now();
            let written = guard_parts(first * PAGE, last * PAGE);
            #[cfg(feature = "diagnostics")]
            {
                use crate::copystat::{C, add};
                let us = guarding.elapsed().as_micros() as u64;
                add(C::GuardUs, us);
                if written.is_some() {
                    add(C::Watches, 1);
                    add(C::WatchUs, us);
                    slow(us);
                }
            }
            written?
        }
    };
    if pages.is_empty() {
        // Nothing to note: the others may go on reading.
        let j = journal();
        return Some((next_asking(), of(&j)));
    }
    let answer = {
        let mut j = journal_mut();
        let now = next_asking();
        for &(page, parts) in &pages {
            j.note(page, parts, now);
        }
        (now, of(&j))
    };
    // Noted: what the guards made clean of it is known by its bits from
    // now on. (The range is still held: no other asking of any of it came
    // between.)
    if guards_asked && light() {
        publish(&pages.iter().map(|p| p.0).collect::<Vec<_>>());
    }
    Some(answer)
}

/// Whether [`writes`] answers an unguarded asking about guarded view memory
/// without the kernel (`VICTORY_UNGUARDED_VIEW_SKIP=0`: it asks, and is
/// refused, as before). The same answer either way: such memory is not
/// write-watched.
fn unguarded_view_skip() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("VICTORY_UNGUARDED_VIEW_SKIP").is_none_or(|v| v != "0"))
}

/// Whether a fault on a block another thread is opening waits with
/// [`wait_open_done`] (`VICTORY_OPEN_WAIT_FAST=1`; off by default: the
/// clock-read spin of 100 us, as before).
fn open_wait_fast() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("VICTORY_OPEN_WAIT_FAST").is_some_and(|v| v == "1"))
}

/// How [`wait_open_done`] ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum OpenWait {
    /// The opening thread's change of protection is done.
    Done,
    /// The block is no longer being opened, and not marked done.
    Cleared,
    /// Still opening after the longest wait.
    TimedOut,
}

/// Rounds of 64 pauses before the clock is first read.
const OPEN_FAST_SPINS: usize = 8;
/// The longest wait, in microseconds.
const OPEN_LONGEST_US: u128 = 2_000;

/// Waits for another thread's opening of a block (`OPENING`, then
/// `OPEN_DONE`): a short spin with no clock read, then the processor given
/// up between looks for up to [`OPEN_LONGEST_US`]. (From
/// trustno1-coder/VIctory-NVIDIA #2814, 789d1ed0.)
fn wait_open_done(is_opening: impl FnMut() -> bool, is_done: impl FnMut() -> bool) -> OpenWait {
    wait_open_done_with(OPEN_FAST_SPINS, OPEN_LONGEST_US, is_opening, is_done)
}

fn wait_open_done_with(
    fast_spins: usize,
    longest_us: u128,
    mut is_opening: impl FnMut() -> bool,
    mut is_done: impl FnMut() -> bool,
) -> OpenWait {
    if !is_opening() {
        return OpenWait::Cleared;
    }
    if is_done() {
        return OpenWait::Done;
    }
    for _ in 0..fast_spins {
        for _ in 0..64 {
            std::hint::spin_loop();
        }
        if !is_opening() {
            return OpenWait::Cleared;
        }
        if is_done() {
            return OpenWait::Done;
        }
    }
    let began = std::time::Instant::now();
    loop {
        if !is_opening() {
            return OpenWait::Cleared;
        }
        if is_done() {
            return OpenWait::Done;
        }
        if began.elapsed().as_micros() >= longest_us {
            return OpenWait::TimedOut;
        }
        std::thread::yield_now();
    }
}

/// The journal, the views and the guards are the process's: the tests that
/// use them run one at a time (beta13 H4; see `tests::serial`).
/// Reentrant on its thread: a test that runs other tests' bodies
/// (`bits_and_holes_with_faults_that_take_no_lock`) holds it once.
#[cfg(test)]
struct TestSerial(Option<std::sync::MutexGuard<'static, ()>>);
#[cfg(test)]
thread_local! {
    static TEST_SERIAL_HELD: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}
#[cfg(test)]
impl Drop for TestSerial {
    fn drop(&mut self) {
        if self.0.take().is_some() {
            TEST_SERIAL_HELD.set(false);
        }
    }
}
#[cfg(test)]
fn test_serial() -> TestSerial {
    static ONE_AT_A_TIME: std::sync::Mutex<()> = std::sync::Mutex::new(());
    if TEST_SERIAL_HELD.get() {
        return TestSerial(None);
    }
    let guard = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    TEST_SERIAL_HELD.set(true);
    TestSerial(Some(guard))
}
#[cfg(test)]
mod open_wait_tests {
    use super::{OpenWait, wait_open_done_with};

    #[test]
    fn wait_open_done_covers_immediate_fast_spin_yield_cleared_and_timeout() {
        assert_eq!(
            wait_open_done_with(8, 1_000, || false, || true),
            OpenWait::Cleared
        );
        assert_eq!(
            wait_open_done_with(8, 1_000, || true, || true),
            OpenWait::Done
        );
        let mut checks = 0usize;
        let res = wait_open_done_with(
            8,
            1_000,
            || true,
            || {
                checks += 1;
                checks >= 4
            },
        );
        assert_eq!(res, OpenWait::Done);
        let mut polls = 0usize;
        let res = wait_open_done_with(
            2,
            10_000,
            || true,
            || {
                polls += 1;
                polls >= 6
            },
        );
        assert_eq!(res, OpenWait::Done);
        let mut open_polls = 0usize;
        let res = wait_open_done_with(
            2,
            10_000,
            || {
                open_polls += 1;
                open_polls < 5
            },
            || false,
        );
        assert_eq!(res, OpenWait::Cleared);
        assert_eq!(
            wait_open_done_with(1, 500, || true, || false),
            OpenWait::TimedOut
        );
    }
}

/// Whether nothing of `[start, end)` was written that a copy with the notes
/// `copied` (the asking after which each page from page `base` on was taken)
/// and `ranged` (the asking after which a range that holds this one was
/// taken whole, or 0) does not hold, as [`writes`] would answer with nothing
/// asked: the submission's asking covers the range, or its blocks are known
/// by their bits. `false` if something would have to be asked.
pub(crate) fn nothing_new(
    start: usize,
    end: usize,
    base: usize,
    copied: &[u64],
    ranged: u64,
) -> bool {
    let (first, last) = (start / PAGE, end.div_ceil(PAGE));
    // The bits first, then the journal, as in `writes`.
    let known = published(start, end);
    #[cfg(feature = "diagnostics")]
    if known {
        crate::faultbook::note(crate::faultbook::What::Known, first, last, 1);
    }
    if mirror_on()
        && let Some(answer) = nothing_new_mirrored(known, first, last, base, copied, ranged)
    {
        return answer;
    }
    let j = journal();
    if !known && !j.ahead.iter().any(|&(a, b)| a <= first && last <= b) {
        return false;
    }
    let Some(taken) = first
        .checked_sub(base)
        .and_then(|from| copied.get(from..last - base))
    else {
        return false;
    };
    (ranged != 0 || taken.iter().all(|&at| at != 0))
        && j.written
            .range(first..last)
            .all(|(&page, &write)| write <= taken[page - first].max(ranged))
}

impl Tracked {
    /// Takes changed pages of `[from, to)`, cut to the tracked range. A
    /// partial page stays changed so a later take can read its other bytes.
    pub(crate) fn take(&self, from: usize, to: usize) -> Vec<(usize, usize)> {
        let (from, to) = (from.max(self.start), to.min(self.end));
        if from >= to {
            return Vec::new();
        }
        let Some((_, pages)) = writes(from, to, true) else {
            return Vec::new();
        };
        let mut seen = self.seen.lock().unwrap_or_else(|e| e.into_inner());
        let mut new: Vec<(usize, u64)> = Vec::new();
        for (page, write) in pages {
            let last = seen.get(&page).copied();
            if last.is_some_and(|last| last >= write)
                || (page * PAGE).max(from) >= ((page + 1) * PAGE).min(to)
            {
                continue;
            }
            // Keep partial pages dirty: the caller has not taken the rest.
            if (page * PAGE).max(self.start) >= from && ((page + 1) * PAGE).min(self.end) <= to {
                seen.insert(page, write);
            }
            new.push((page, last.unwrap_or(0)));
        }
        // Of a page taken before, the parts written since, where they are
        // known (`VICTORY_TAKE_PARTS=0`: the page).
        let parts = if crate::toggled!("VICTORY_TAKE_PARTS") {
            parts_written(&new)
        } else {
            vec![WHOLE; new.len()]
        };
        let mut ranges: Vec<(usize, usize)> = Vec::new();
        for (&(page, last), &parts) in new.iter().zip(&parts) {
            let mut parts = if last == 0 { WHOLE } else { parts };
            while parts != 0 {
                let first = parts.trailing_zeros() as usize;
                let past = first + (!(parts >> first)).trailing_zeros() as usize;
                parts &= if past >= PARTS { 0 } else { u16::MAX << past };
                let (start, end) = (
                    (page * PAGE + first * KERNEL_PAGE).max(from),
                    (page * PAGE + past.min(PARTS) * KERNEL_PAGE).min(to),
                );
                if start >= end {
                    continue;
                }
                match ranges.last_mut() {
                    Some((_, last)) if *last == start => *last = end,
                    _ => ranges.push((start, end)),
                }
            }
        }
        ranges
    }
}

/// Guarded blocks of view memory.
const BLOCK: usize = PAGE;

/// Whether the refreshes of host copies go the light way
/// (`VICTORY_LIGHT_REFRESH=0`: as before): view memory nothing wrote since
/// it was last asked about is known by its bits ([`PUBLISHED`]), a copy
/// nothing of whose range changed is told so before any thread is woken
/// for it (`crate::host`, `Shadow::nothing_new`), and the ends of a range,
/// pages the range holds in part, are not copied again at every refresh
/// (`Shadow::copy_stale`).
///
/// A frame asked about view memory some 1,500 times, for nearly all of it
/// to hear that nothing was written, on up to seven threads at once, each
/// asking under the guards' one lock and behind [`ASKING`]'s: 94 ms a frame
/// of all threads' time (run record-1), most of it waiting.
pub(crate) fn light() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("VICTORY_LIGHT_REFRESH").is_none_or(|v| v != "0"))
}

/// A bit per block of the address space, in pieces made when first needed
/// and never let go.
struct Bits([std::sync::atomic::AtomicPtr<BitsPiece>; Bits::PIECES]);

/// The bits of 4 GiB.
type BitsPiece = [std::sync::atomic::AtomicU64; Bits::WORDS];

impl Bits {
    const WORDS: usize = 1 << 10;
    /// 128 TiB, what a process has.
    const PIECES: usize = 1 << 15;

    const fn new() -> Bits {
        Bits([const { std::sync::atomic::AtomicPtr::new(std::ptr::null_mut()) }; Bits::PIECES])
    }

    fn piece(&self, word: usize) -> Option<&BitsPiece> {
        let piece = self
            .0
            .get(word / Bits::WORDS)?
            .load(std::sync::atomic::Ordering::Acquire);
        // SAFETY: null, or a piece made by `set`, which is never freed.
        unsafe { piece.as_ref() }
    }

    fn set(&self, block: usize) {
        self.swap_on(block);
    }

    /// Sets it; whether it was set already (so too of a block outside the
    /// address space, which has no bit).
    fn swap_on(&self, block: usize) -> bool {
        use std::sync::atomic::Ordering::{AcqRel, Acquire, SeqCst};
        let word = block / 64;
        let Some(place) = self.0.get(word / Bits::WORDS) else {
            return true;
        };
        if place.load(Acquire).is_null() {
            let piece: Box<BitsPiece> =
                Box::new([const { std::sync::atomic::AtomicU64::new(0) }; Bits::WORDS]);
            let piece = Box::into_raw(piece);
            if place
                .compare_exchange(std::ptr::null_mut(), piece, AcqRel, Acquire)
                .is_err()
            {
                // SAFETY: made just now, and another thread's is there.
                drop(unsafe { Box::from_raw(piece) });
            }
        }
        let bit = 1 << (block % 64);
        self.piece(word)
            .is_none_or(|piece| piece[word % Bits::WORDS].fetch_or(bit, SeqCst) & bit != 0)
    }

    /// Sixty-four of them.
    fn word(&self, word: usize) -> u64 {
        self.piece(word).map_or(0, |piece| {
            piece[word % Bits::WORDS].load(std::sync::atomic::Ordering::SeqCst)
        })
    }

    /// Whether it was set, and is no more.
    fn take(&self, block: usize) -> bool {
        self.any(block, block + 1) && {
            let (word, bit) = (block / 64, 1 << (block % 64));
            self.piece(word).is_some_and(|piece| {
                piece[word % Bits::WORDS].fetch_and(!bit, std::sync::atomic::Ordering::SeqCst) & bit
                    != 0
            })
        }
    }

    fn clear(&self, block: usize) {
        let word = block / 64;
        if let Some(piece) = self.piece(word) {
            // Ahead of the protection's change, and seen by whoever the
            // writer tells of its write.
            piece[word % Bits::WORDS]
                .fetch_and(!(1 << (block % 64)), std::sync::atomic::Ordering::SeqCst);
        }
    }

    /// Clears those of `[first, last)`.
    fn clear_all(&self, first: usize, last: usize) {
        // (No bit past the address space's end.)
        let last = last.min(Bits::PIECES * Bits::WORDS * 64);
        let mut block = first;
        while block < last {
            let word = block / 64;
            let until = ((word + 1) * 64).min(last);
            let mask = (u64::MAX >> (64 - (until - block))) << (block % 64);
            match self.piece(word) {
                Some(piece) => {
                    piece[word % Bits::WORDS].fetch_and(!mask, std::sync::atomic::Ordering::SeqCst);
                    block = until;
                }
                // None of the piece's.
                None => block = (word / Bits::WORDS + 1) * Bits::WORDS * 64,
            }
        }
    }

    /// Whether a bit of `[first, last)` is set.
    fn any(&self, first: usize, last: usize) -> bool {
        let mut block = first;
        while block < last {
            let word = block / 64;
            let until = ((word + 1) * 64).min(last);
            let mask = (u64::MAX >> (64 - (until - block))) << (block % 64);
            match self.piece(word) {
                Some(piece) => {
                    if piece[word % Bits::WORDS].load(std::sync::atomic::Ordering::SeqCst) & mask
                        != 0
                    {
                        return true;
                    }
                    block = until;
                }
                // None of the piece's.
                None => block = (word / Bits::WORDS + 1) * Bits::WORDS * 64,
            }
        }
        false
    }

    /// Whether the bits of all of `[first, last)` are set (not so of none).
    fn all(&self, first: usize, last: usize) -> bool {
        let mut block = first;
        while block < last {
            let word = block / 64;
            let until = ((word + 1) * 64).min(last);
            let mask = (u64::MAX >> (64 - (until - block))) << (block % 64);
            let Some(piece) = self.piece(word) else {
                return false;
            };
            if piece[word % Bits::WORDS].load(std::sync::atomic::Ordering::Acquire) & mask != mask {
                return false;
            }
            block = until;
        }
        first < last
    }
}

/// The blocks that are read-only by our hand, not written since, and of
/// which the journal holds every write from before that: for those, what
/// [`writes`] answers is in the journal, and neither the kernel, nor the
/// guards' lock, nor [`ASKING`] need be asked.
///
/// Why that is so: a block's bit is set under the guards' lock while the
/// block is clean, by the asking that made it clean, after that asking noted
/// in the journal what it found ([`publish`]). It is cleared under the same
/// lock, before the block becomes writable again ([`open`]) or is forgotten
/// ([`title_memory_remapped`]). So while the bit is set nothing can have
/// written the block through this address, and who sees the bit and looks
/// at the journal after that finds every earlier write in it. A write that
/// comes while the bit is looked at is no different from one that comes just
/// after an asking: the next asking finds the block open.
///
/// So too for the blocks of placeholders that were copied as zeros
/// (`Guards::held`): nothing can be there before the runtime maps it, and
/// it tells of that ([`title_memory_remapped`]) before the title is.
static PUBLISHED: Bits = Bits::new();

/// The blocks read-only by our hand, or about to be: set under the guards'
/// lock ahead of the protection, cleared under it when the block is open
/// again. Who finds none set has no guard to open and need not wait for the
/// lock ([`writing`]): some 700 pieces a frame are landed in memory that is
/// no view.
static PROTECTED: Bits = Bits::new();

/// The blocks the title's bytes were put in beside their guards
/// ([`put_beside`]) and that no asking has told as written since. Such a
/// block is as it was else: read-only, clean, and an asking that finds its
/// bit here takes the bit and tells it as written.
///
/// The bit is set when the bytes are in, at every view of the page, and
/// [`PUBLISHED`]'s is cleared after that. So an asking either finds the bit
/// or came before the title's thread went on from its write; and who takes
/// the bit reads the bytes after.
///
/// A write fault that opens a block without the guards' lock
/// ([`open_unlocked`]) sets it as well, for the block and for every other
/// view of its page, before the block can be written: those are told as
/// written by the next asking that finds them, as these are, whatever the
/// guards' notes of them still say. A change of what the address shows
/// ([`title_memory_remapped`], [`title_memory_unmapping`]) forgets the bit:
/// the block is told as written then anyway.
static BESIDE: Bits = Bits::new();

/// The blocks a write fault is opening, or has opened, without the guards'
/// lock ([`open_unlocked`]), until the next holder of the lock has brought
/// the guards' notes of them up to date ([`settle`]); the fault that sets a
/// block's bit owns it, and a fault that finds it set goes the locked way.
/// Such a block is told as written at every asking and left as it is: it is
/// not made read-only, nor noted clean or published, nor counted read-only
/// for another view of its page ([`protect_alias`]).
///
/// Why no write is missed: the fault sets this bit and [`BESIDE`]'s, and
/// clears [`PUBLISHED`]'s, all before the block is writable. Until the notes
/// are settled the guards may still have the block read-only and clean: who
/// relies on those notes under the lock (an asking, [`publish`], a guard of
/// another view) looks at this bit first, and who notes the block published
/// looks at it after, and takes the note back if it is set, as for
/// `BESIDE`. Whoever asks by the bits alone finds `PUBLISHED`'s cleared or
/// `BESIDE`'s set, as for bytes put in beside the guard. The fault is
/// settled under the lock by whoever takes it next, before anything else
/// (`guards`): a write the title makes after the fault, and before it asks
/// for anything to be taken, is in the guards' notes when the asking is.
static OPENING: Bits = Bits::new();

/// Of the blocks in [`OPENING`], those whose protection the fault has
/// changed: read-write from here until the fault is settled (nothing makes a
/// block of `OPENING` read-only). Set after the change, cleared by
/// [`settle`] before `OPENING`'s bit is.
///
/// For the other faults on the same block: they waited for it by asking
/// Windows whether the address was writable (`VirtualQuery`), which upstream
/// (readmet3xt-lab/foxhound 4349ab5) measured in a cutscene at 0.3 to 0.4 ms a
/// call on the title's threads, 35 to 46 calls a frame: the question waits
/// for the address space behind the opening fault's change of protection.
/// The bit answers it.
static OPEN_DONE: Bits = Bits::new();

/// Whether a write fault that waits for another's opening of its block, or
/// finds the block guarded no more, asks Windows whether the address is
/// writable before the write is made again (`VICTORY_FAULT_ASK=1`: as
/// before; off by default: [`OPEN_DONE`] and [`again`]).
fn fault_asks() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("VICTORY_FAULT_ASK").is_some_and(|v| v == "1"))
}

thread_local! {
    /// The address this thread's last write fault was sent back to without
    /// a question to Windows ([`again`]), how often in a row, and when last.
    static AGAIN: std::cell::Cell<(usize, u32, Option<std::time::Instant>)> =
        const { std::cell::Cell::new((0, 0, None)) };
}

/// Whether this thread's write to `at`, which faulted, is made again with no
/// question asked: the block is open by what our bits say, so the write goes
/// through. `most` times in a row for one address (each within a millisecond
/// of the one before); after that `false`, and the caller asks Windows, as
/// before: what is read-only for another reason than ours faults `most`
/// times more and is then looked at as it always was.
fn again(at: usize, most: u32) -> bool {
    const NEAR: std::time::Duration = std::time::Duration::from_millis(1);
    let now = std::time::Instant::now();
    let (last, times, when) = AGAIN.get();
    let times = if last == at && when.is_some_and(|when| now.duration_since(when) < NEAR) {
        times
    } else {
        0
    };
    if times >= most {
        AGAIN.set((at, times, Some(now)));
        return false;
    }
    AGAIN.set((at, times + 1, Some(now)));
    FAULTS_AGAIN.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    true
}

/// Since the last line of the log: write faults sent back by [`again`].
static FAULTS_AGAIN: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// [`FAULTS_AGAIN`], for a line of the log, which begins anew.
pub(crate) fn faults_again() -> u64 {
    FAULTS_AGAIN.swap(0, std::sync::atomic::Ordering::Relaxed)
}

/// The other views of the pages of the blocks in [`OPENING`]: written by way
/// of a view a fault opened, and read-only still. Told as written at every
/// asking, and not noted clean or published, until the fault is settled,
/// which takes their clean notes.
static TOLD: Bits = Bits::new();

/// The blocks in `Guards::aliased`, for a fault that takes no lock: one that
/// finds its block's bit here tells the other views of its page as written,
/// as [`open`] does; one that does not, opens its block alone. The bit is
/// set before [`protect_alias`] looks at [`OPENING`]'s, and a fault sets that
/// before it looks here: of a fault and a guard that counts the block
/// read-only for another view, one sees the other.
static ALIASED: Bits = Bits::new();

/// A block a write fault opened without the guards' lock, when, the other
/// views of its page it told as written ([`TOLD`]), and [`hot`] as the
/// faulting thread found it.
struct Opened {
    block: usize,
    at: std::time::Instant,
    others: Vec<usize>,
    hot: Option<std::time::Duration>,
}

/// Those whose notes are not settled yet ([`settle`]), and how many.
static OPENED: Mutex<Vec<Opened>> = Mutex::new(Vec::new());
static TO_SETTLE: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// Whether a write fault opens a guarded block without the guards' lock
/// (`VICTORY_FAULT_UNLOCKED=1`; off unless asked for, or flipped while the
/// title runs by `VICTORY_AB`).
///
/// Under the lock the title's threads waited for it more than they did
/// anything else in a fault: of 281 ms in the handler in 14 frames of play
/// (2,729 faults), 252 ms were waits for the guards' lock, up to 5 ms at a
/// time, most of them behind other faults that were waiting too, the rest
/// behind refreshes guarding; the faults themselves took 8 microseconds at
/// the median (timeline tl.190; tl.130 and tl2's tl.185 the same). Here the
/// fault changes the protection and the bits itself, and the guards' notes
/// of the block are brought up to date by the next holder of the lock
/// ([`settle`]); [`OPENING`] says why that misses nothing. A fault on a
/// block another thread is opening waits for that one (100 microseconds at
/// most), and one with every view of its page to open
/// (`VICTORY_OPEN_ONE_VIEW=0`) goes the locked way.
fn unlocked() -> bool {
    // Guards by the page keep every opening under the lock.
    if guard_pages() {
        return false;
    }
    #[cfg(test)]
    if UNLOCKED_IN_TEST.get() {
        return true;
    }
    crate::asked_for!("VICTORY_FAULT_UNLOCKED")
}

#[cfg(test)]
thread_local! {
    /// [`unlocked`], for this thread's faults.
    static UNLOCKED_IN_TEST: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Diagnostics, since the last line: write faults opened under the lock,
/// nanoseconds waiting for it, nanoseconds holding it; opened without it,
/// nanoseconds of that; and those that went the locked way after all.
#[cfg(feature = "diagnostics")]
static FAULTS: [std::sync::atomic::AtomicU64; 6] =
    [const { std::sync::atomic::AtomicU64::new(0) }; 6];

/// Opens guarded block `block` for a write fault without the guards' lock
/// ([`unlocked`]); whether it is writable now. `false`: the caller opens it
/// under the lock, as before, with nothing changed here but what that does
/// again (another thread is opening it, every view is to be opened, or its
/// protection could not be changed).
fn open_unlocked(block: usize) -> bool {
    use std::sync::atomic::Ordering::{Relaxed, SeqCst};
    use windows_sys::Win32::System::Memory::{PAGE_READONLY, PAGE_READWRITE, VirtualProtect};
    #[cfg(feature = "diagnostics")]
    let began = std::time::Instant::now();
    if OPENING.swap_on(block) {
        return false;
    }
    // (Looked at after the bit above is set: see `ALIASED`.)
    let others: Vec<usize> = if ALIASED.any(block, block + 1) {
        if !open_one_view() {
            // Nothing done yet: as if the bit had never been set.
            OPENING.clear(block);
            return false;
        }
        crate::inplace::pages_of(block * BLOCK)
            .into_iter()
            .map(|page| page / BLOCK)
            .filter(|&other| other != block)
            .collect()
    } else {
        Vec::new()
    };
    // All told as written before the first can be.
    for &other in &others {
        TOLD.set(other);
        BESIDE.set(other);
    }
    BESIDE.set(block);
    for &other in &others {
        PUBLISHED.clear(other);
    }
    PUBLISHED.clear(block);
    put_count(block).store(0, Relaxed);
    let at = std::time::Instant::now();
    let mut old = 0;
    // SAFETY: a block we made read-only.
    let mut done =
        unsafe { VirtualProtect((block * BLOCK) as *const _, BLOCK, PAGE_READWRITE, &mut old) }
            != 0;
    if done && !matches!(old, PAGE_READONLY | PAGE_READWRITE) {
        // Not what we left there (as in `unguard`): other memory's, which
        // keeps its protection.
        // SAFETY: as above.
        unsafe { VirtualProtect((block * BLOCK) as *const _, BLOCK, old, &mut old) };
        done = false;
    }
    if done {
        OPEN_DONE.set(block);
    }
    #[cfg(feature = "diagnostics")]
    let told = others.len();
    // After the protection: who settles it may let the block be guarded again.
    {
        let mut opened = OPENED.lock().unwrap_or_else(|e| e.into_inner());
        opened.push(Opened {
            block,
            at,
            others,
            hot: hot(),
        });
        TO_SETTLE.store(opened.len(), SeqCst);
    }
    #[cfg(feature = "diagnostics")]
    {
        tally(8, at.elapsed().as_nanos() as u64);
        if done {
            let ns = began.elapsed().as_nanos() as u64;
            FAULTS[3].fetch_add(1, Relaxed);
            FAULTS[4].fetch_add(ns, Relaxed);
            crate::faultbook::note(crate::faultbook::What::Unlocked, block, told, ns);
        }
    }
    done
}

/// Brings into the guards' notes the blocks faults opened without their lock
/// ([`open_unlocked`]): as [`open`] and [`unguard`] do for a block a write
/// fault opened, but for the protection, which is changed already. Done by
/// whoever takes the lock, before anything else ([`guards`]).
fn settle(g: &mut Guards) {
    use std::sync::atomic::Ordering::SeqCst;
    if TO_SETTLE.load(SeqCst) == 0 {
        return;
    }
    let opened = {
        let mut opened = OPENED.lock().unwrap_or_else(|e| e.into_inner());
        TO_SETTLE.store(0, SeqCst);
        std::mem::take(&mut *opened)
    };
    for Opened {
        block,
        at,
        mut others,
        hot,
    } in opened
    {
        if g.aliased.contains(block) {
            if others.is_empty() {
                // Guarded with its other views after the fault looked: they
                // were not clean then (one is made so only with every other
                // view read-only and none being opened), and are not now.
                others = crate::inplace::pages_of(block * BLOCK)
                    .into_iter()
                    .map(|page| page / BLOCK)
                    .filter(|&other| other != block)
                    .collect();
            }
            g.unalias(block);
        }
        for &other in &others {
            g.clean.remove(other);
            PUBLISHED.clear(other);
        }
        if g.protected.remove(block) {
            g.paged.remove(&block);
            g.clean.remove(block);
            PUBLISHED.clear(block);
            PROTECTED.clear(block);
        }
        g.opened_at(block, at, hot);
        // (Another fault may have told the same views: they are not clean
        // now, and its own block keeps them so, `protect_alias`.)
        for &other in &others {
            TOLD.clear(other);
        }
        OPEN_DONE.clear(block);
        OPENING.clear(block);
    }
}

/// Whether a block of `[first, last)` is being opened by a fault without the
/// guards' lock, or is another view of such a block's page, and the guards'
/// notes of it are not settled yet.
fn unsettled(first: usize, last: usize) -> bool {
    OPENING.any(first, last) || TOLD.any(first, last)
}

// Guards by the 4 KiB page. Idea (no code) from VIctory-SandBar e85017cf by
// way of readmet3xt-lab/foxhound 1940d6e, b1e11f8, 23a6057 and issue #532;
// written here for this module (see docs/PROVENANCE.md).

/// Whether a write fault on a guarded block opens only the 4 KiB page it
/// wrote (`VICTORY_GUARD_PAGES=1`; off unless asked for).
///
/// A fault opened the whole 64 KiB block, so the next asking told all of it
/// as written and the refresh copied all sixteen pages again, though the
/// title had written one or two (beta21 census: of 52-55 MB taken from title
/// memory a frame, 40-42 MB as it was). With this the fault opens its page
/// alone and notes it in `Guards::paged`; the block stays guarded for its
/// other pages and is not clean. The next asking ([`guard_locked`]) tells the
/// journal those pages alone ([`Journal::note`] with their parts), makes them
/// read-only again and the block clean. Everything of it happens under the
/// guards' lock, so faults that take no lock ([`unlocked`]) are not used
/// while it is on.
///
/// A block goes the whole way, as before, when: it is guarded together with
/// other views of its page; it was not clean when the first page was opened
/// (then something else made it so, and only the whole block can say what);
/// [`guard_pages_most`] of its pages are open already; or it was opened whole
/// within [`guard_pages_hot`].
fn guard_pages() -> bool {
    #[cfg(test)]
    if PAGES_IN_TEST.get() {
        return true;
    }
    crate::asked_for!("VICTORY_GUARD_PAGES")
}

/// How many pages of a block may be open alone between two askings; the
/// next fault opens the block whole (`VICTORY_GUARD_PAGES_MOST=<1..15>`, 4
/// unless set: what measured best on a 5800X in foxhound #532).
fn guard_pages_most() -> u32 {
    #[cfg(test)]
    {
        PAGES_MOST_IN_TEST.get()
    }
    #[cfg(not(test))]
    {
        static MOST: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
        *MOST.get_or_init(|| {
            parse_pages_most(std::env::var("VICTORY_GUARD_PAGES_MOST").ok().as_deref())
        })
    }
}

/// [`guard_pages_most`] from the variable's value.
fn parse_pages_most(v: Option<&str>) -> u32 {
    v.and_then(|v| v.trim().parse::<u32>().ok())
        .filter(|n| (1..PARTS as u32).contains(n))
        .unwrap_or(4)
}

/// How long a block opened whole by a fault keeps going the whole way at
/// its next faults (`VICTORY_GUARD_PAGES_HOT_MS=<ms>`, 100 unless set; 0:
/// never): a block the title fills every frame would otherwise pay
/// [`guard_pages_most`] page faults and then the whole one, every time.
fn guard_pages_hot() -> std::time::Duration {
    #[cfg(test)]
    {
        PAGES_HOT_IN_TEST.get()
    }
    #[cfg(not(test))]
    {
        static HOT: std::sync::OnceLock<std::time::Duration> = std::sync::OnceLock::new();
        *HOT.get_or_init(|| {
            parse_pages_hot(std::env::var("VICTORY_GUARD_PAGES_HOT_MS").ok().as_deref())
        })
    }
}

/// [`guard_pages_hot`] from the variable's value.
fn parse_pages_hot(v: Option<&str>) -> std::time::Duration {
    let ms = v
        .and_then(|v| v.trim().parse::<u64>().ok())
        .unwrap_or(100)
        .min(60_000);
    std::time::Duration::from_millis(ms)
}

#[cfg(test)]
thread_local! {
    /// [`guard_pages`], [`guard_pages_most`], [`guard_pages_hot`] for this
    /// thread's faults.
    static PAGES_IN_TEST: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static PAGES_MOST_IN_TEST: std::cell::Cell<u32> = const { std::cell::Cell::new(4) };
    static PAGES_HOT_IN_TEST: std::cell::Cell<std::time::Duration> =
        const { std::cell::Cell::new(std::time::Duration::ZERO) };
}

/// Since the last look: faults that opened one page, faults that opened a
/// block whole past [`guard_pages_most`], faults that went whole for a hot
/// block, pages an asking made read-only again (all with the switch on).
static PAGED_COUNTS: [std::sync::atomic::AtomicU64; 4] =
    [const { std::sync::atomic::AtomicU64::new(0) }; 4];

/// [`PAGED_COUNTS`], taken.
pub(crate) fn guard_pages_counts() -> [u64; 4] {
    std::array::from_fn(|i| PAGED_COUNTS[i].swap(0, std::sync::atomic::Ordering::Relaxed))
}

/// Once a frame with `VICTORY_GUARD_PAGES=1`: every five seconds or so, a
/// line of [`PAGED_COUNTS`].
fn say_guard_pages() {
    static LAST: Mutex<Option<std::time::Instant>> = Mutex::new(None);
    if !guard_pages() {
        return;
    }
    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    let now = std::time::Instant::now();
    let Some(before) = *last else {
        *last = Some(now);
        return;
    };
    let secs = now.duration_since(before).as_secs_f64();
    if secs < 5.0 {
        return;
    }
    *last = Some(now);
    let [one, most, hot, again] = guard_pages_counts();
    tracing::info!(
        "guards by the page: {:.0} faults/s opened one page, {:.0}/s opened whole past {} pages, {:.0}/s whole for hot blocks, {:.0} pages/s guarded again",
        one as f64 / secs,
        most as f64 / secs,
        guard_pages_most(),
        hot as f64 / secs,
        again as f64 / secs
    );
}

/// What a write fault at `at` does by the page ([`guard_pages`]), with the
/// guards' lock held: `true` if the 4 KiB page it wrote is writable now and
/// noted; `false` if the block is to go the whole way (nothing is changed
/// then that the whole way relies on).
fn open_page(g: &mut Guards, at: usize) -> bool {
    use std::sync::atomic::Ordering::Relaxed;
    use windows_sys::Win32::System::Memory::{PAGE_READONLY, PAGE_READWRITE, VirtualProtect};
    let block = at / BLOCK;
    if !g.protected.contains(block)
        || g.aliased.contains(block)
        || ALIASED.any(block, block + 1)
        || unsettled(block, block + 1)
        || g.left_alone(block)
    {
        return false;
    }
    let open = g.paged.get(&block).copied().unwrap_or(0);
    // Not clean for another reason than its open pages: only the whole
    // block can be told.
    if open == 0 && !g.clean.contains(block) {
        return false;
    }
    let part = (at % BLOCK) / KERNEL_PAGE;
    // Opened by another thread's fault while this one waited for the lock:
    // a page's bit is set only while it is writable by our hand.
    if open >> part & 1 != 0 {
        return true;
    }
    let hot = guard_pages_hot();
    if !hot.is_zero()
        && g.opened
            .get(&block)
            .is_some_and(|&(when, _)| when.elapsed() < hot)
    {
        PAGED_COUNTS[2].fetch_add(1, Relaxed);
        return false;
    }
    if open.count_ones() >= guard_pages_most() {
        PAGED_COUNTS[1].fetch_add(1, Relaxed);
        return false;
    }
    // Noted, and the block no longer clean nor known by its bit, before the
    // page can be written.
    g.paged.insert(block, open | 1 << part);
    g.clean.remove(block);
    PUBLISHED.clear(block);
    let page = block * BLOCK + part * KERNEL_PAGE;
    let mut old = 0;
    // SAFETY: a page of a block we made read-only; only its protection changes.
    let done =
        unsafe { VirtualProtect(page as *const _, KERNEL_PAGE, PAGE_READWRITE, &mut old) } != 0;
    if done && !matches!(old, PAGE_READONLY | PAGE_READWRITE) {
        // Not what we left there: as it was, and the whole way decides.
        // SAFETY: as above.
        unsafe { VirtualProtect(page as *const _, KERNEL_PAGE, old, &mut old) };
        return false;
    }
    if done {
        PAGED_COUNTS[0].fetch_add(1, Relaxed);
    }
    // (Failed: the note stays, which costs a copy at most; the whole way
    // opens the block and forgets it.)
    done
}

/// For an asking that found guarded `block` written, with the guards' lock
/// held: the pages faults opened alone, made read-only again; `None` if
/// there were none. If one cannot be made read-only the block is opened
/// whole (and goes the whole way from there): `Some(WHOLE)`.
fn guard_pages_again(g: &mut Guards, block: usize) -> Option<u16> {
    use windows_sys::Win32::System::Memory::{PAGE_READONLY, PAGE_READWRITE, VirtualProtect};
    let open = g.paged.remove(&block)?;
    let mut part = 0;
    while part < PARTS {
        if open >> part & 1 == 0 {
            part += 1;
            continue;
        }
        // A run of open pages, one change.
        let mut end = part + 1;
        while end < PARTS && open >> end & 1 != 0 {
            end += 1;
        }
        let mut old = 0;
        // SAFETY: pages of a block we guard, opened by our faults.
        let done = unsafe {
            VirtualProtect(
                (block * BLOCK + part * KERNEL_PAGE) as *const _,
                (end - part) * KERNEL_PAGE,
                PAGE_READONLY,
                &mut old,
            )
        } != 0;
        if !done || !matches!(old, PAGE_READONLY | PAGE_READWRITE) {
            // A page we cannot vouch for: the block is opened, and told
            // whole (now and at every asking until it is guarded again).
            unguard(g, &[block]);
            return Some(WHOLE);
        }
        PAGED_COUNTS[3].fetch_add((end - part) as u64, std::sync::atomic::Ordering::Relaxed);
        part = end;
    }
    Some(open)
}

/// How much was put into a block beside its guard since it was last told as
/// written (`crate::titlewrite::MOST`), by a few bits of its number.
static PUT: [std::sync::atomic::AtomicU32; 1 << 13] =
    [const { std::sync::atomic::AtomicU32::new(0) }; 1 << 13];

fn put_count(block: usize) -> &'static std::sync::atomic::AtomicU32 {
    &PUT[block % PUT.len()]
}

/// Whether [`put_beside`] put it there.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Beside {
    Done,
    /// The block has had its share.
    Full,
    /// Not guarded, or there is no other way to its page, or the runtime is
    /// changing a mapping.
    Cannot,
}

/// Whether a block of `[at, at + len)` is (or is about to be) read-only by
/// our hand. `len` is not 0.
#[inline]
pub(crate) fn guards_any(at: usize, len: usize) -> bool {
    PROTECTED.any(at / BLOCK, (at.saturating_add(len) - 1) / BLOCK + 1)
}

/// The title's bytes for a guarded block, put in by `put` at our own view of
/// the same page: it is given what to add to an address of the block (as by
/// `wrapping_add`). `weight`: how much of the block's share it is.
pub(crate) fn put_beside(block: usize, weight: u32, put: impl FnOnce(usize)) -> Beside {
    use std::sync::atomic::Ordering::Relaxed;
    // (Being opened by a fault that took no lock: guarded no more.)
    if !light()
        || !view_guard()
        || !PROTECTED.any(block, block + 1)
        || OPENING.any(block, block + 1)
    {
        return Beside::Cannot;
    }
    let count = put_count(block);
    if count.load(Relaxed) + weight > crate::titlewrite::MOST {
        return Beside::Full;
    }
    // No mapping changes until all is told: a view of the page that came
    // after the look at them would not be.
    let Some(_reading) = title_memory_reading_now() else {
        return Beside::Cannot;
    };
    let Some((page, shown)) = crate::inplace::beside_page(block * BLOCK) else {
        return Beside::Cannot;
    };
    put(page.wrapping_sub(block * BLOCK));
    count.fetch_add(weight, Relaxed);
    for view in shown.iter().filter(|&&view| view != 0) {
        BESIDE.set(view / BLOCK);
    }
    for view in shown.iter().filter(|&&view| view != 0) {
        PUBLISHED.clear(view / BLOCK);
    }
    Beside::Done
}

/// A faulting store of the title's leaves `block` as it is: whether it may be
/// left out (until that has been so often, since the block was taken, that
/// the faults cost more than opening it).
pub(crate) fn nothing_put(block: usize) -> bool {
    use std::sync::atomic::Ordering::Relaxed;
    let count = put_count(block);
    count.load(Relaxed) < crate::titlewrite::MOST
        && count.fetch_add(1, Relaxed) < crate::titlewrite::MOST
}

/// The title is about to write block by block around `at`: as by a fault,
/// and, where faults take no lock ([`unlocked`]), as a fault does, without
/// the guards' lock ([`open_unlocked`]; `VICTORY_COPY_OPEN_UNLOCKED=0`:
/// under it, as before).
///
/// From trustno1-coder/VIctory-NVIDIA #4027 (e5cefb5f): the title's copies
/// (`crate::titlewrite`, `VICTORY_COPY_BESIDE=1`) come here for a block that
/// has had its share of copies beside the guard. Under the lock, the title's
/// threads waited here more than anywhere else upstream (346 ms in 764 calls
/// over three frames, behind refreshes guarding; RTX 5080 + 9800X3D: frame
/// median 41.3-42.6 -> 40.0 ms; not measured on our PC). Only reached with
/// `VICTORY_COPY_BESIDE=1`, which our profile does not set.
pub(crate) fn opened_for_writing(at: usize) {
    if crate::toggled!("VICTORY_COPY_OPEN_UNLOCKED") && unlocked() {
        let block = at / BLOCK;
        // Not guarded now, or another thread is opening it, or it is to be
        // opened with every view of its page: the copy's write is left to
        // fault, and the handler does what it does for any write (waits for
        // the other opening, or opens it under the lock). Nothing is lost:
        // this only spares the lock where it can.
        if PROTECTED.any(block, block + 1) {
            open_unlocked(block);
        }
        return;
    }
    let mut g = guards();
    if open(&mut g, at, at + 1) != 0 {
        g.opened(at / BLOCK);
    }
}

/// An asking made blocks of `pages` clean and noted them in the journal.
fn publish(pages: &[usize]) {
    let g = guards();
    for &page in pages {
        if (g.clean.contains(page) || g.held.contains(page)) && !unsettled(page, page + 1) {
            PUBLISHED.set(page);
            // (Put there since, or opened by a fault since: whoever did
            // clears the bit after this is set, or its own bit is found
            // here.)
            if BESIDE.any(page, page + 1) || unsettled(page, page + 1) {
                PUBLISHED.clear(page);
            }
        }
    }
}

/// Whether placeholders are known for what they are (`VICTORY_KNOWN_HOLES=0`:
/// every hole is looked at at every asking, as before).
///
/// Most ranges asked about have holes, reservations the title maps its pages
/// into as it streams (231,000 regions, 1,125 of a frame's 1,530 asked view
/// ranges, run next1-1). Such a range was never known whole: each asking put
/// a question to Windows for each of its holes, under the guards' lock, and
/// 111 ms a frame of all threads' time went into waiting for that lock.
fn known_holes() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("VICTORY_KNOWN_HOLES").is_none_or(|v| v != "0") && light())
}

/// Whether `block` lies in a placeholder: a reservation in which pages come
/// to be only by mapping a view (or an allocation) in its place, which an
/// ordinary commit cannot do.
fn placeholder(block: usize) -> bool {
    /// `MEMORY_REGION_INFORMATION` (ntddk).
    #[repr(C)]
    #[derive(Default)]
    struct Region {
        allocation_base: usize,
        allocation_protect: u32,
        region_type: u32,
        region_size: usize,
        commit_size: usize,
        partition_id: usize,
        node_preference: usize,
    }
    #[link(name = "ntdll", kind = "raw-dylib")]
    unsafe extern "system" {
        fn NtQueryVirtualMemory(
            process: *mut std::ffi::c_void,
            at: *const std::ffi::c_void,
            class: u32,
            out: *mut std::ffi::c_void,
            len: usize,
            returned: *mut usize,
        ) -> i32;
    }
    // (Class 3 answers with the kind of memory in that word, not the flags.)
    const MEMORY_REGION_INFORMATION_EX: u32 = 7;
    const PLACEHOLDER_RESERVATION: u32 = 1 << 8;
    let mut region = Region::default();
    // SAFETY: the answer's room and its size.
    let status = unsafe {
        NtQueryVirtualMemory(
            windows_sys::Win32::System::Threading::GetCurrentProcess(),
            (block * BLOCK) as *const _,
            MEMORY_REGION_INFORMATION_EX,
            (&raw mut region).cast(),
            size_of::<Region>(),
            std::ptr::null_mut(),
        )
    };
    status >= 0 && region.region_type & PLACEHOLDER_RESERVATION != 0
}

/// The runtime gave the title memory at `[at, at + len)`, allocated or
/// committed: what was known of holes there is asked again.
pub fn title_memory_allocated(at: usize, len: usize) {
    refusals_given(at, len);
    if len == 0 || !known_holes() {
        return;
    }
    let mut g = guards();
    let blocks: Vec<usize> = g
        .held
        .range(at / BLOCK..at.saturating_add(len).div_ceil(BLOCK))
        .collect();
    for block in blocks {
        g.held.remove(block);
        PUBLISHED.clear(block);
    }
}

/// Once a frame: a hundredth of the known holes are looked at, in case one
/// was filled with nobody telling ([`title_memory_allocated`],
/// [`title_memory_remapped`]), which no title we know does.
pub(crate) fn look_at_holes() {
    const PARTS: usize = 100;
    say_guard_pages();
    if !known_holes() {
        return;
    }
    static FROM: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let blocks: Vec<usize> = {
        let g = guards();
        let from = FROM.load(std::sync::atomic::Ordering::Relaxed);
        let part: Vec<usize> = g
            .held
            .range(from..)
            .take(g.held.len() / PARTS + 1)
            .collect();
        FROM.store(
            part.last().map_or(0, |b| b + 1),
            std::sync::atomic::Ordering::Relaxed,
        );
        part
    };
    let mut until = 0;
    for block in blocks {
        if block >= until {
            until = uncommitted_end(block);
        }
        if block >= until {
            // (Or unmapped memory was mapped since the part was taken: told
            // already, and forgotten.)
            let mut g = guards();
            if g.held.remove(block) {
                PUBLISHED.clear(block);
                static SAID: std::sync::Once = std::sync::Once::new();
                SAID.call_once(|| {
                    tracing::warn!(
                        address = format_args!("{:#x}", block * BLOCK),
                        "a placeholder of the title's was filled with nobody telling (VICTORY_KNOWN_HOLES=0 asks every time)"
                    );
                });
            }
        }
    }
}

/// Whether a block of `[start, end)` is view memory read-only by our hand:
/// the kernel keeps no written pages of it and would refuse an asking.
pub(crate) fn guarded(start: usize, end: usize) -> bool {
    PROTECTED.any(start / BLOCK, end.div_ceil(BLOCK))
}

/// Whether nothing of `[start, end)` can have been written since an asking
/// noted it in the journal ([`PUBLISHED`]).
fn published(start: usize, end: usize) -> bool {
    let (first, last) = (start / BLOCK, end.div_ceil(BLOCK));
    // (In this order: who puts something in beside a guard sets the one bit,
    // then clears the other, which an asking that is publishing the block may
    // just be setting.)
    light() && PUBLISHED.all(first, last) && !BESIDE.any(first, last)
}

/// Since the last frame line: what asking about title memory was. Kernel
/// askings and the KiB they walked; view ranges answered by their bits, by
/// the guards whole clean, and block by block; blocks made read-only; blocks
/// opened by ourselves; nanoseconds waiting for the guards' lock and
/// nanoseconds of changing protections (all threads); questions to Windows
/// about holes; kernel askings refused; nanoseconds in kernel askings; the
/// 4 KiB pages they found written.
#[cfg(feature = "diagnostics")]
static ASKS: [std::sync::atomic::AtomicU64; 13] =
    [const { std::sync::atomic::AtomicU64::new(0) }; 13];

#[cfg(feature = "diagnostics")]
fn tally(what: usize, n: u64) {
    ASKS[what].fetch_add(n, std::sync::atomic::Ordering::Relaxed);
}

/// [`ASKS`], taken.
#[cfg(feature = "diagnostics")]
pub(crate) fn asks() -> [u64; 13] {
    std::array::from_fn(|i| ASKS[i].swap(0, std::sync::atomic::Ordering::Relaxed))
}

/// The guards' lock, the wait for it counted.
fn guards_timed() -> std::sync::MutexGuard<'static, Guards> {
    #[cfg(feature = "diagnostics")]
    let started = std::time::Instant::now();
    let g = guards();
    #[cfg(feature = "diagnostics")]
    tally(7, started.elapsed().as_nanos() as u64);
    g
}

/// A set of blocks, a bit each: a fault, or a look at a range of thousands of
/// blocks, is a few words of it and no walk through a tree of every guarded
/// block there is.
struct Blocks(BTreeMap<usize, Box<[u64; Blocks::WORDS]>>);

impl Blocks {
    /// The words of 4 GiB.
    const WORDS: usize = 1 << 10;
    const IN_PIECE: usize = Blocks::WORDS * 64;

    const fn new() -> Blocks {
        Blocks(BTreeMap::new())
    }

    fn word(&self, word: usize) -> u64 {
        self.0
            .get(&(word / Blocks::WORDS))
            .map_or(0, |piece| piece[word % Blocks::WORDS])
    }

    fn contains(&self, block: usize) -> bool {
        self.word(block / 64) >> (block % 64) & 1 != 0
    }

    /// Whether it was not there.
    fn insert(&mut self, block: usize) -> bool {
        let piece = self
            .0
            .entry(block / Blocks::IN_PIECE)
            .or_insert_with(|| Box::new([0; Blocks::WORDS]));
        let word = &mut piece[block % Blocks::IN_PIECE / 64];
        let was = *word;
        *word |= 1 << (block % 64);
        was != *word
    }

    /// Whether it was there.
    fn remove(&mut self, block: usize) -> bool {
        let Some(piece) = self.0.get_mut(&(block / Blocks::IN_PIECE)) else {
            return false;
        };
        let word = &mut piece[block % Blocks::IN_PIECE / 64];
        let was = *word;
        *word &= !(1 << (block % 64));
        was != *word
    }

    fn insert_all(&mut self, blocks: std::ops::Range<usize>) {
        for block in blocks {
            self.insert(block);
        }
    }

    /// Those of `range`, in order.
    fn range(&self, range: impl RangeBounds<usize>) -> impl Iterator<Item = usize> + '_ {
        let first = match range.start_bound() {
            Bound::Included(&first) => first,
            Bound::Excluded(&before) => before.saturating_add(1),
            Bound::Unbounded => 0,
        };
        // (Exclusive. No block's number is near the top.)
        let last = match range.end_bound() {
            Bound::Included(&last) => last.saturating_add(1),
            Bound::Excluded(&last) => last,
            Bound::Unbounded => usize::MAX,
        }
        .max(first);
        self.0
            .range(first / Blocks::IN_PIECE..=last / Blocks::IN_PIECE)
            .flat_map(move |(&piece, words)| {
                let base = piece * Blocks::IN_PIECE;
                let from = first.max(base) - base;
                let to = last.min(base + Blocks::IN_PIECE).saturating_sub(base);
                let words = if from < to {
                    &words[from / 64..to.div_ceil(64)]
                } else {
                    &[][..]
                };
                words.iter().enumerate().flat_map(move |(k, &bits)| {
                    let at = (from / 64 + k) * 64;
                    BitsOf(bits & in_word(at, from, to)).map(move |bit| base + at + bit)
                })
            })
    }

    fn len(&self) -> usize {
        self.0
            .values()
            .flat_map(|piece| piece.iter())
            .map(|word| word.count_ones() as usize)
            .sum()
    }
}

/// Of the 64 blocks from `at` on, those in `[from, to)`, a bit each.
fn in_word(at: usize, from: usize, to: usize) -> u64 {
    let low = from.saturating_sub(at).min(64);
    let high = to.saturating_sub(at).min(64);
    if low >= high {
        0
    } else {
        (u64::MAX >> (64 - (high - low))) << low
    }
}

/// The bits of a word that are set, by number.
struct BitsOf(u64);

impl Iterator for BitsOf {
    type Item = usize;
    fn next(&mut self) -> Option<usize> {
        let bit = (self.0 != 0).then(|| self.0.trailing_zeros() as usize)?;
        self.0 &= self.0 - 1;
        Some(bit)
    }
}

/// Whether a write fault opens the view that was written and leaves the
/// page's other views read-only, not clean any more
/// (`VICTORY_OPEN_ONE_VIEW=0`: opens them all, as before).
///
/// The others were opened (a change of protection each, under the guards'
/// lock, with other faults waiting) and made read-only again when the page
/// was next taken, though the title writes through one of them: 586 faults a
/// frame opened 880 blocks (run faults-1). A write through one left as it was
/// faults, and opens it.
fn open_one_view() -> bool {
    crate::toggled!("VICTORY_OPEN_ONE_VIEW")
}

/// How long a block the title has just opened by a write is left open by
/// those that take it (`VICTORY_GUARD_REST=<microseconds>`, 3,000 unless
/// given; `0`: not at all, as before; `VICTORY_GUARD_REST_AB=<a>:<b>`: a
/// and b microseconds by turns every 20 seconds, said in the log).
///
/// From readmet3xt-lab/foxhound PR #138 (5bd685e, GPL-3.0-or-later): upstream
/// lowered the default to 500 (frame median -1.0 ms in 31 of 41 neighbouring
/// 20 s windows, copies 62.9 -> 53.0 MB/frame; RTX 4070, 5600X). Not measured
/// on RDNA, so ours keeps 3,000: try `VICTORY_GUARD_REST=500` or
/// `VICTORY_GUARD_REST_AB=3000:500`.
///
/// 220 of a frame's 586 faults came within 3 ms after a refresh had taken the
/// block and made it read-only, while the title was still writing it, and
/// what a refresh takes is asked about again by the next within a millisecond
/// (run faults-1): made read-only, written, opened, up to a dozen times a
/// frame. A block that rests counts as written at each asking, so nothing is
/// missed; it is read-only at the first asking after its rest, which the
/// title's later writes are seen by.
fn rest() -> std::time::Duration {
    #[cfg(test)]
    {
        REST_IN_TEST.get()
    }
    #[cfg(not(test))]
    {
        // From foxhound PR #138: `VICTORY_GUARD_REST_AB=<a>:<b>` alternates every 20 s (on: b).
        static TURNS: std::sync::OnceLock<Option<(u64, u64)>> = std::sync::OnceLock::new();
        if let Some((a, b)) = *TURNS.get_or_init(|| {
            let turns = parse_rest_ab(&std::env::var("VICTORY_GUARD_REST_AB").ok()?)?;
            tracing::info!(
                a = turns.0,
                b = turns.1,
                "the rest of blocks just written by turns (VICTORY_GUARD_REST_AB)"
            );
            Some(turns)
        }) {
            static STATE: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(2);
            let unix_ms = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_millis() as u64);
            let on = (unix_ms / 20_000).is_multiple_of(2);
            if STATE.swap(u8::from(on), std::sync::atomic::Ordering::Relaxed) != u8::from(on) {
                tracing::info!(
                    "guard-rest switch {unix_ms} {}",
                    if on { "on" } else { "off" }
                );
            }
            return std::time::Duration::from_micros(if on { b } else { a });
        }
        static US: std::sync::OnceLock<u64> = std::sync::OnceLock::new();
        if !crate::toggled!("VICTORY_GUARD_REST") {
            return std::time::Duration::ZERO;
        }
        let us = *US.get_or_init(|| {
            std::env::var("VICTORY_GUARD_REST")
                .ok()
                .and_then(|v| v.trim().parse().ok())
                .filter(|us| *us > 1)
                .unwrap_or(3000)
        });
        std::time::Duration::from_micros(us)
    }
}

/// `<a>:<b>` microseconds for `VICTORY_GUARD_REST_AB` (foxhound PR #138).
fn parse_rest_ab(v: &str) -> Option<(u64, u64)> {
    let mut it = v.trim().split(':').map(|x| x.trim().parse::<u64>().ok());
    let (a, b) = (it.next()??, it.next()??);
    if it.next().is_some() {
        return None;
    }
    Some((a, b))
}

#[cfg(test)]
#[test]
fn rest_ab_parses_two_microsecond_values() {
    assert_eq!(parse_rest_ab("3000:500"), Some((3000, 500)));
    assert_eq!(parse_rest_ab(" 0 : 500 "), Some((0, 500)));
    assert_eq!(parse_rest_ab("500"), None);
    assert_eq!(parse_rest_ab("a:1"), None);
    assert_eq!(parse_rest_ab("1:2:3"), None);
}

#[cfg(test)]
thread_local! {
    /// [`rest`], for what this thread asks.
    static REST_IN_TEST: std::cell::Cell<std::time::Duration> = const { std::cell::Cell::new(std::time::Duration::ZERO) };
    /// [`hot`], for this thread's faults.
    static HOT_IN_TEST: std::cell::Cell<std::time::Duration> = const { std::cell::Cell::new(std::time::Duration::ZERO) };
}

/// How long a block the title writes again and again is left open
/// (`VICTORY_GUARD_HOT=<milliseconds>`; off unless given, 50 when only
/// `VICTORY_AB` names it, which turns it on and off): a block that a write
/// fault opens within that time after its last rest ended rests that long.
///
/// Nearly every block a frame makes read-only is written again and faults:
/// 321 to 1,017 blocks made read-only and 323 to 331 guard faults a frame
/// in play (logs coolfox-20261126-155824 and -172435), each fault a change
/// of protection on a title thread and each guarding one on ours, with the
/// guards' lock held. A block that rests counts as written at every asking,
/// as for [`rest`], so nothing is missed: it is copied at each refresh that
/// takes it while it rests, with no fault and no change of protection.
fn hot() -> Option<std::time::Duration> {
    #[cfg(test)]
    {
        let keep = HOT_IN_TEST.get();
        (!keep.is_zero()).then_some(keep)
    }
    #[cfg(not(test))]
    {
        static HOT: std::sync::OnceLock<(std::time::Duration, Option<u32>)> =
            std::sync::OnceLock::new();
        let &(keep, _bit) = HOT.get_or_init(|| {
            let ms = std::env::var("VICTORY_GUARD_HOT")
                .ok()
                .and_then(|v| v.trim().parse::<f64>().ok())
                .filter(|ms| *ms > 0.0);
            #[cfg(feature = "diagnostics")]
            let bit = crate::ab::bit("VICTORY_GUARD_HOT");
            #[cfg(not(feature = "diagnostics"))]
            let bit = None;
            let ms = ms.or(bit.map(|_| 50.0)).unwrap_or(0.0);
            (
                std::time::Duration::from_secs_f64(ms.min(1e6) / 1000.0),
                bit,
            )
        });
        #[cfg(feature = "diagnostics")]
        if _bit.is_some_and(|bit| !crate::ab::on(bit)) {
            return None;
        }
        (!keep.is_zero()).then_some(keep)
    }
}

struct Guards {
    /// Blocks we made read-only.
    protected: Blocks,
    /// Of those, the ones not written since a copy took them.
    clean: Blocks,
    /// Blocks already copied as zeros. While they remain wholly uncommitted,
    /// the copy can skip hundreds of MB of failing kernel reads per world frame.
    absent: Blocks,
    /// Of those, the ones in placeholders ([`known_holes`]).
    held: Blocks,
    /// Blocks that were absent and turned out to be other memory than views
    /// when something was there again: never guarded, copied every time.
    foreign: BTreeSet<usize>,
    /// Blocks (first, past the last) the kernel writes now
    /// ([`kernel_writing`]), and blocks the runtime has unmapped in a change
    /// not yet done ([`title_memory_unmapping`]). Not in the sets above, and
    /// left as they are by [`guard`], which reports them written.
    kernel: Vec<(usize, usize)>,
    changing: Vec<(usize, usize)>,
    /// Blocks whose page is shown at other addresses too and that were made
    /// read-only together with those (which are in it as well): what opens
    /// one opens them all. (A write's range can be huge, `fread`'s, so only
    /// these are looked up.)
    aliased: Blocks,
    /// Blocks opened by a write fault, when ([`rest`]), and how long they
    /// rest for being written again and again ([`hot`]; zero if not).
    opened: std::collections::HashMap<
        usize,
        (std::time::Instant, std::time::Duration),
        std::hash::BuildHasherDefault<PageHash>,
    >,
    /// Guarded blocks with 4 KiB pages a write fault opened alone
    /// ([`guard_pages`]): a bit a page. Such a block is guarded, not clean,
    /// and those pages are writable until an asking takes them
    /// ([`guard_pages_again`]). Gone with the guard, whatever takes it.
    paged: std::collections::HashMap<usize, u16, std::hash::BuildHasherDefault<PageHash>>,
}

impl Guards {
    fn left_alone(&self, block: usize) -> bool {
        self.kernel
            .iter()
            .chain(&self.changing)
            .any(|&(first, last)| (first..last).contains(&block))
    }

    /// Whether `block` is left open for now: the title has just written it.
    fn rests(&self, block: usize, rest: std::time::Duration) -> bool {
        self.opened
            .get(&block)
            .is_some_and(|&(at, hot)| at.elapsed() < rest.max(hot))
    }

    /// A write fault opened `block`.
    fn opened(&mut self, block: usize) {
        self.opened_at(block, std::time::Instant::now(), hot());
    }

    /// A write fault opened `block` at `at`; `hot`, as the faulting thread
    /// found [`hot`].
    fn opened_at(
        &mut self,
        block: usize,
        at: std::time::Instant,
        hot: Option<std::time::Duration>,
    ) {
        const MANY: usize = 1 << 13;
        if self.opened.len() >= MANY {
            self.opened.retain(|_, (at, hot)| {
                at.elapsed() < (*hot).max(std::time::Duration::from_millis(50))
            });
            if self.opened.len() >= MANY {
                self.opened.clear();
            }
        }
        put_count(block).store(0, std::sync::atomic::Ordering::Relaxed);
        // Opened again within that time after its last rest: it rests that
        // long now.
        let hot = hot
            .filter(|&keep| {
                self.opened.get(&block).is_some_and(|&(before, rested)| {
                    at.saturating_duration_since(before) < rested.max(rest()) + keep
                })
            })
            .unwrap_or_default();
        self.opened.insert(block, (at, hot));
    }

    /// `block`'s page is guarded together with its other views ([`ALIASED`]
    /// first).
    fn alias(&mut self, block: usize) {
        ALIASED.set(block);
        self.aliased.insert(block);
    }

    fn unalias(&mut self, block: usize) {
        if self.aliased.remove(block) {
            ALIASED.clear(block);
        }
    }
}

static GUARDS: Mutex<Guards> = Mutex::new(Guards {
    protected: Blocks::new(),
    clean: Blocks::new(),
    absent: Blocks::new(),
    held: Blocks::new(),
    foreign: BTreeSet::new(),
    kernel: Vec::new(),
    changing: Vec::new(),
    aliased: Blocks::new(),
    opened: std::collections::HashMap::with_hasher(std::hash::BuildHasherDefault::new()),
    paged: std::collections::HashMap::with_hasher(std::hash::BuildHasherDefault::new()),
});

/// The guards' lock, with what faults opened without it settled first
/// ([`settle`]).
fn guards() -> std::sync::MutexGuard<'static, Guards> {
    let mut g = match GUARDS.try_lock() {
        Ok(g) => g,
        // (Held by this, whoever panicked with it: not to be asked for again.)
        Err(std::sync::TryLockError::Poisoned(e)) => e.into_inner(),
        Err(std::sync::TryLockError::WouldBlock) => waited(3, || {
            spun().unwrap_or_else(|| GUARDS.lock().unwrap_or_else(|e| e.into_inner()))
        }),
    };
    settle(&mut g);
    g
}

// From trustno1-coder/VIctory-NVIDIA PR #3523 (lexical-scope): the guards'
// lock is tried again for a while before the thread sleeps for it.
/// How long a thread that finds the guards' lock held tries again before it
/// sleeps for it (`VICTORY_GUARD_SPIN=<microseconds>`, at most 1000; 0 or
/// unset: it sleeps at once, as before). Upstream: the lock is held ~11 us
/// at a time, over a thousand times a frame, by refreshes (RTX 3080 Ti, 24
/// logical processors): preparing 43.5 -> 38.0 / 53.0 -> 44.0 / 63.6 ->
/// 53.2 ms by draw bucket, one pair of runs. A waiter that sleeps is woken
/// through the scheduler, and threads that come meanwhile take the lock
/// ahead of it; one that tries again has it as the holder lets go. Opt-in:
/// on 6 cores / 12 threads a spinner takes time from its SMT sibling.
fn spin_us() -> u64 {
    static US: std::sync::OnceLock<u64> = std::sync::OnceLock::new();
    *US.get_or_init(|| spin_us_from(std::env::var("VICTORY_GUARD_SPIN").ok().as_deref()))
}

/// [`spin_us`] from the variable's value.
fn spin_us_from(value: Option<&str>) -> u64 {
    value
        .and_then(|v| v.trim().parse().ok())
        // 50 us by default since beta14 play tests (split-all); VICTORY_GUARD_SPIN=0: sleep at once.
        .unwrap_or(50u64)
        .min(1000)
}

/// The guards' lock, had by trying again for [`spin_us`]; `None` if it was
/// not let go in that time (or the switch is off).
fn spun() -> Option<std::sync::MutexGuard<'static, Guards>> {
    let us = spin_us();
    if us == 0 {
        return None;
    }
    let until = std::time::Instant::now() + std::time::Duration::from_micros(us);
    loop {
        for _ in 0..32 {
            std::hint::spin_loop();
        }
        match GUARDS.try_lock() {
            Ok(g) => return Some(g),
            Err(std::sync::TryLockError::Poisoned(e)) => return Some(e.into_inner()),
            Err(std::sync::TryLockError::WouldBlock) => {}
        }
        if std::time::Instant::now() >= until {
            return None;
        }
    }
}

#[cfg(test)]
#[test]
fn guard_spin_is_50_us_unless_set_and_capped() {
    assert_eq!(spin_us_from(None), 50);
    assert_eq!(spin_us_from(Some("x")), 50);
    assert_eq!(spin_us_from(Some("0")), 0);
    assert_eq!(spin_us_from(Some(" 50 ")), 50);
    assert_eq!(spin_us_from(Some("5000")), 1000);
}

/// The 4 KiB pages of title memory that what shaders wrote was put into,
/// and the frame it last was: in pieces made when first needed and never let
/// go. Some 20,000 pages a frame are noted by the relay and the landing
/// threads: in a map behind one lock that was 309 waits for it and 280 looks
/// at its table in the 40 s of a profile, as many as all else of the landings'
/// notes (run faults-5).
struct Landed([std::sync::atomic::AtomicPtr<LandedPiece>; Landed::PIECES]);

/// Of 256 MiB: the frame (its low 31 bits and one), 0 for never.
type LandedPiece = [std::sync::atomic::AtomicU32; Landed::PAGES];

impl Landed {
    const PAGES: usize = 1 << 16;
    /// 128 TiB, what a process has.
    const PIECES: usize = 1 << 19;

    fn stamp(frame: u64) -> u32 {
        (frame as u32 & 0x7fff_ffff) + 1
    }

    fn note(&self, page: usize, frame: u64) {
        use std::sync::atomic::Ordering::{AcqRel, Acquire, Relaxed};
        let Some(place) = self.0.get(page / Landed::PAGES) else {
            return;
        };
        let mut piece = place.load(Acquire);
        if piece.is_null() {
            let made: Box<LandedPiece> =
                Box::new([const { std::sync::atomic::AtomicU32::new(0) }; Landed::PAGES]);
            let made = Box::into_raw(made);
            piece = match place.compare_exchange(std::ptr::null_mut(), made, AcqRel, Acquire) {
                Ok(_) => made,
                Err(there) => {
                    // SAFETY: made just now, and another thread's is there.
                    drop(unsafe { Box::from_raw(made) });
                    there
                }
            };
        }
        // SAFETY: a piece, which is never freed.
        let at = unsafe { &(&*piece)[page % Landed::PAGES] };
        let stamp = Landed::stamp(frame);
        // (Most are noted several times a frame: no write then.)
        if at.load(Relaxed) != stamp {
            at.store(stamp, Relaxed);
        }
    }

    /// Whether `page` was noted in a frame from `since` on, up to `now`.
    fn since(&self, page: usize, since: u64, now: u64) -> bool {
        let Some(place) = self.0.get(page / Landed::PAGES) else {
            return false;
        };
        // SAFETY: null, or a piece, which is never freed.
        let Some(piece) = (unsafe { place.load(std::sync::atomic::Ordering::Acquire).as_ref() })
        else {
            return false;
        };
        let stamp = piece[page % Landed::PAGES].load(std::sync::atomic::Ordering::Relaxed);
        stamp != 0
            && u64::from(Landed::stamp(now).wrapping_sub(stamp) & 0x7fff_ffff)
                <= now.saturating_sub(since)
    }
}

static LANDED: Landed =
    Landed([const { std::sync::atomic::AtomicPtr::new(std::ptr::null_mut()) }; Landed::PIECES]);

/// A page's number, spread.
#[derive(Default)]
struct PageHash(u64);

impl std::hash::Hasher for PageHash {
    fn finish(&self) -> u64 {
        self.0
    }
    fn write(&mut self, bytes: &[u8]) {
        for &byte in bytes {
            self.write_u64(u64::from(byte));
        }
    }
    fn write_u64(&mut self, n: u64) {
        self.0 = (self.0 ^ n)
            .wrapping_mul(0x9e37_79b9_7f4a_7c15)
            .rotate_left(26)
            .wrapping_mul(0x9e37_79b9_7f4a_7c15);
    }
    fn write_usize(&mut self, n: usize) {
        self.write_u64(n as u64);
    }
}

/// What shaders wrote is about to go into title memory at `[at, at + len)`.
pub(crate) fn landing(at: usize, len: usize) {
    {
        let frame = crate::frame::current();
        let (first, last) = (at / KERNEL_PAGE, (at + len.max(1) - 1) / KERNEL_PAGE);
        (first..=last).for_each(|page| LANDED.note(page, frame));
        for (block, others) in elsewhere(at, len) {
            let block = block / KERNEL_PAGE;
            let here = first.max(block)..=last.min(block + BLOCK / KERNEL_PAGE - 1);
            for other in others {
                here.clone()
                    .for_each(|page| LANDED.note(page - block + other / KERNEL_PAGE, frame));
            }
        }
    }
    writing(at, len);
}

/// What shaders wrote went into title memory through another view of the
/// same pages (`crate::inplace::beside`): `pages` (of 4 KiB, by number)
/// hold some of it, all of them in `spans` (address, bytes).
///
/// Nothing faulted and no guard was opened. A guarded block stays read-only,
/// clean, and known by its bit ([`PUBLISHED`]), all of which say that the
/// title wrote nothing there: our write is an entry of the journal, which
/// every answer about the block comes from, the quick ones and the guards'
/// alike (a block whose guard is off they report anyway). So neither the
/// guards' lock nor a protection is touched here, or by the next refresh.
/// Noted after the bytes are in, never before: a copy that read the block
/// before they were did so with the number of an asking made before that,
/// which is under the one given here, and takes it again; noted before, a
/// copy could read the older bytes with a number above the note's.
///
/// Returns the note's number, and for each 64 KiB block noted the number of
/// the block's last write before (0: none is known).
pub(crate) fn landed_beside(pages: &[usize], spans: &[(usize, usize)]) -> (u64, Vec<(usize, u64)>) {
    let mut before = Vec::with_capacity(spans.len());
    let noted;
    // The same pages at other addresses: copies of the memory there have not
    // what was put in either.
    let elsewhere: Vec<(usize, Vec<usize>)> = spans
        .iter()
        .flat_map(|&(at, len)| elsewhere(at, len))
        .collect();
    {
        let frame = crate::frame::current();
        for &page in pages {
            LANDED.note(page, frame);
        }
        for (block, others) in &elsewhere {
            let first = block / KERNEL_PAGE;
            for &page in pages
                .iter()
                .filter(|&&page| (first..first + BLOCK / KERNEL_PAGE).contains(&page))
            {
                others
                    .iter()
                    .for_each(|other| LANDED.note(page - first + other / KERNEL_PAGE, frame));
            }
        }
    }
    {
        let mut j = journal_mut();
        let now = next_asking();
        noted = now;
        let mut blocks: Vec<(usize, u16)> = Vec::with_capacity(spans.len());
        for &page in pages {
            let (block, part) = (page / PARTS, 1u16 << (page % PARTS));
            match blocks.last_mut() {
                Some((last, parts)) if *last == block => *parts |= part,
                _ => blocks.push((block, part)),
            }
        }
        for &(block, parts) in &blocks {
            before.push((block, j.note(block, parts, now)));
        }
        for (at, others) in &elsewhere {
            // The same 4 KiB parts at the other views ([`note_parts`]):
            // views show whole 64 KiB pages, so a part is the same there.
            let parts = if note_parts() {
                blocks
                    .iter()
                    .find(|&&(block, _)| block == at / PAGE)
                    .map_or(WHOLE, |&(_, parts)| parts)
            } else {
                WHOLE
            };
            for other in others {
                j.note(other / PAGE, parts, now);
            }
        }
    }
    for &(at, len) in spans {
        // A placed texture there changes with no descriptor written.
        crate::descriptor::host::remapped(at, len);
    }
    for other in elsewhere.into_iter().flat_map(|(_, others)| others) {
        crate::descriptor::host::remapped(other, BLOCK);
    }
    (noted, before)
}

/// Whether every write of the title's to 64 KiB block `block` so far is in
/// the journal ([`PUBLISHED`]).
pub(crate) fn block_published(block: usize) -> bool {
    published(block * BLOCK, (block + 1) * BLOCK)
}

/// Whether shaders' writes went into a page of `[at, at + len)` in the last
/// `frames` frames.
pub(crate) fn landed_lately(at: usize, len: usize, frames: u64) -> bool {
    let now = crate::frame::current();
    (at / 4096..=(at + len.max(1) - 1) / 4096)
        .any(|page| LANDED.since(page, now.saturating_sub(frames), now))
}

/// Whether every block of `[at, at + len)` is view memory written since a
/// host copy last took it: guarded then, and the guard is off. (Written by
/// the title, or by us putting a flight's shader writes into it, if not
/// beside the guard, [`landed_beside`].) Not for
/// blocks no copy ever took, which were never guarded: the caller's range
/// lies in a copy a flight was given, which took all of it. (Nor for blocks
/// read-only by way of another view of their page: whether they were written
/// since is not known.)
pub(crate) fn written_since_taken(at: usize, len: usize) -> bool {
    if len == 0 {
        return false;
    }
    let g = guards();
    (at / BLOCK..=(at + len - 1) / BLOCK)
        .all(|b| !g.clean.contains(b) && !g.absent.contains(b) && !g.protected.contains(b))
}

/// For view memory: the pages of `[start, end)`'s blocks written since
/// they were last guarded (all of a block's pages), guarding them again
/// before the caller copies them. `None` if the memory is not a view.
#[cfg(test)]
fn guard(start: usize, end: usize) -> Option<Vec<usize>> {
    guard_parts(start, end).map(|written| written.into_iter().map(|w| w.0).collect())
}

/// [`guard`], with the parts of each block written: [`WHOLE`], or the
/// 4 KiB pages faults opened alone ([`guard_pages`]).
fn guard_parts(start: usize, end: usize) -> Option<Vec<(usize, u16)>> {
    // A range whose first block the guards hold already (read-only by our
    // hand, or noted absent) is a view: no question to Windows. The
    // question walks the page tables to the end of the pages that share the
    // first one's state, and a guarded view is one long run of read-only
    // pages: 0.6 ms for the title's 174 MB heap, 16 times a frame, and most
    // of the 68 ms a frame of "guards" (run 58).
    // `VICTORY_GUARD_ASK=1` asks every time, as before.
    static ASK: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    let (first, last) = (start / BLOCK, end.div_ceil(BLOCK));
    let known = !*ASK
        .get_or_init(|| std::env::var_os("VICTORY_GUARD_ASK").is_some_and(|v| v == "1"))
        && (PROTECTED.any(first, first + 1) || {
            let g = guards_timed();
            g.protected.contains(first) || g.absent.contains(first)
        });
    if !known && !is_view(start, end) {
        return None;
    }
    install();
    let (g, written) = guard_locked(guards_timed(), first, last);
    drop(g);
    Some(written)
}

/// [`guard`] of the blocks `[first, last)`, known to be view memory, with
/// the guards' lock `g` held on entry; the lock (taken anew) is handed back
/// with the blocks written. Its callers hold the range ([`Asking`]).
/// (Split out of [`guard`] for [`guard_ahead`], from
/// readmet3xt-lab/foxhound dd8c48ab; what it does is unchanged.)
fn guard_locked(
    g: std::sync::MutexGuard<'static, Guards>,
    first: usize,
    last: usize,
) -> (std::sync::MutexGuard<'static, Guards>, Vec<(usize, u16)>) {
    // The holes that an ordinary commit may have filled, with no word of the
    // runtime's. Windows is asked with the lock not held (the range is, no
    // other thread asks about it: `ASKING`); what the runtime tells meanwhile
    // takes the block out of the set, and it is looked at as any other.
    let unsure: Vec<usize> = {
        if g.clean.range(first..last).count() == last - first
            && !BESIDE.any(first, last)
            && !unsettled(first, last)
        {
            // Nothing written, mapped or new since the range was last taken.
            #[cfg(feature = "diagnostics")]
            tally(3, 1);
            return (g, Vec::new());
        }
        let unsure = g
            .absent
            .range(first..last)
            .filter(|block| !g.held.contains(*block))
            .collect();
        drop(g);
        unsure
    };
    let mut came: Vec<(usize, bool)> = Vec::new();
    let mut uncommitted_until = first;
    for block in unsure {
        // One question for the blocks of a region.
        if block >= uncommitted_until {
            uncommitted_until = uncommitted_end(block);
            #[cfg(feature = "diagnostics")]
            tally(9, 1);
        }
        if block >= uncommitted_until {
            // The hole may have been given up, and its address be the
            // title's heap's, or code's, now: not ours to guard.
            came.push((block, is_view(block * BLOCK, (block + 1) * BLOCK)));
        }
    }
    let rest = rest();
    let mut g = guards_timed();
    #[cfg(feature = "diagnostics")]
    tally(4, 1);
    // A large remap can return thousands of blocks. Updating these sets
    // does not change page protection, so release the guard between groups
    // to let faulting threads make progress. Adapted from VIctory-xmem
    // ba02ef7 (GPL-3.0-or-later).
    for (i, &(block, view)) in came.iter().enumerate() {
        if i != 0 && i % 256 == 0 {
            drop(g);
            g = guards_timed();
        }
        if g.absent.remove(block) && !view {
            g.foreign.insert(block);
        }
    }
    // The range's blocks that are neither clean nor known to be holes. A
    // frame asks about some 10 GB of view memory, 150,000 blocks, nearly all
    // clean.
    let mut written = Vec::new();
    for word in first / 64..last.div_ceil(64) {
        let known = (g.clean.word(word) & !BESIDE.word(word) | g.absent.word(word))
            & !OPENING.word(word)
            & !TOLD.word(word);
        written.extend(BitsOf(!known & in_word(word * 64, first, last)).map(|bit| word * 64 + bit));
    }
    let mut run: Option<(usize, usize)> = None;
    // The parts of each block told: whole, but for blocks whose only writes
    // were pages faults opened alone ([`guard_pages_again`]).
    let mut parts = vec![WHOLE; written.len()];
    for (i, &block) in written.iter().enumerate() {
        if let Some((from, to)) = run
            && to != block
        {
            protect(&mut g, from, to);
            run = None;
            // Faults of the title's wait for the lock: each block is done on
            // its own, and looked at anew below.
            drop(g);
            g = guards_timed();
        }
        // Opened by a fault that took no lock, or another view of such a
        // block's page, and not settled yet: told as written, and left as it
        // is (`OPENING`).
        if unsettled(block, block + 1) {
            if let Some((from, to)) = run.take() {
                protect(&mut g, from, to);
            }
            continue;
        }
        // Told as written by this, and read by the caller after.
        let beside = BESIDE.take(block);
        if beside {
            put_count(block).store(0, std::sync::atomic::Ordering::Relaxed);
        }
        // Pages opened alone: read-only again before the caller copies, and
        // told alone unless something else wrote the block too.
        if g.protected.contains(block)
            && let Some(open) = guard_pages_again(&mut g, block)
            && !beside
        {
            parts[i] = open;
        }
        if g.protected.contains(block) {
            // Read-only by way of another view of its page, or not clean
            // because one could not be made so. (Or clean, and bytes were put
            // in beside the guard: it stays.)
            if let Some((from, to)) = run.take() {
                protect(&mut g, from, to);
            }
            if g.clean.contains(block) {
                continue;
            }
            if cover(&mut g, block, block + 1) {
                g.clean.insert(block);
            }
        } else if !g.foreign.contains(&block) && !g.left_alone(block) && !g.rests(block, rest) {
            run = Some((run.map_or(block, |r| r.0), block + 1));
        } else if let Some((from, to)) = run.take() {
            protect(&mut g, from, to);
        }
    }
    if let Some((from, to)) = run {
        protect(&mut g, from, to);
    }
    #[cfg(feature = "diagnostics")]
    crate::faultbook::note(
        crate::faultbook::What::Asked,
        first,
        last,
        written.len() as u64,
    );
    (g, written.into_iter().zip(parts).collect())
}

/// Whether a submission guards the view memory its lists refresh in one go
/// on its thread, after its one asking ([`guard_ahead`]).
/// `VICTORY_GUARD_BATCH=0`: each refresh guards its own range, as before.
pub(crate) fn guard_batch() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("VICTORY_GUARD_BATCH").is_none_or(|v| v != "0"))
}

/// From readmet3xt-lab/foxhound dd8c48ab (= trustno1-coder/VIctory-NVIDIA
/// a6567e07, PR #80): guard a submission's view refreshes in one go.
///
/// For the ranges `(start, end)` a submission refreshes of copies of view
/// memory: what [`writes`] would guard range by range ([`guard`]) is
/// guarded here, all of it on this thread, its written pages noted in the
/// journal and its clean blocks published ([`publish`]), as each [`writes`]
/// of it would do. The refreshes then find those ranges published
/// ([`published`]) and read the journal without the guards' lock; a block
/// written after this (a fault, our own write, a remap) is not published,
/// and its range is guarded by its own [`writes`] as before.
///
/// Upstream (RTX 4070 + Ryzen 5 5600X, Series S): guards by refreshes 156
/// -> 60 a frame, 20 -> 7 ms of guarding and 5 -> 1 ms of publishing a
/// frame over all threads; guards-lock waits on the submitting thread 6.2 %
/// -> 2.6 % of its time. No FPS figure.
///
/// Nothing is seen later than before: each range is guarded as [`guard`]
/// guards it, with the range held ([`Askings`]) until its pages are noted
/// and published, as [`writes`] holds it.
pub(crate) fn guard_ahead(ranges: &[(usize, usize)]) {
    static ASK: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    if !guard_batch()
        || !light()
        || *ASK.get_or_init(|| std::env::var_os("VICTORY_GUARD_ASK").is_some_and(|v| v == "1"))
    {
        return;
    }
    let mut pieces: Vec<(usize, usize)> = ranges
        .iter()
        .filter(|r| r.0 < r.1 && !published(r.0, r.1))
        .map(|&(start, end)| (start / PAGE, end.div_ceil(PAGE)))
        .collect();
    {
        // What the kernel answered stands in the journal.
        let j = journal();
        pieces.retain(|&(first, last)| !j.ahead.iter().any(|&(a, b)| a <= first && last <= b));
    }
    if pieces.len() < 2 {
        return;
    }
    // As [`writes`]: a lazy view is none to Windows yet.
    if soft().is_none() {
        for &(first, last) in &pieces {
            materialize(first * PAGE, (last - first) * PAGE);
        }
    }
    install();
    {
        // View memory by the guards' own notes, as [`guard`] knows it
        // without asking Windows; the rest is left to `writes`.
        let g = guards_timed();
        pieces.retain(|&(first, _)| {
            PROTECTED.any(first, first + 1)
                || g.protected.contains(first)
                || g.absent.contains(first)
        });
    }
    if pieces.len() < 2 {
        return;
    }
    let blocks = merged(pieces);
    let _held = Askings::hold(blocks.clone());
    let mut written = Vec::new();
    let mut g = guards_timed();
    for &(first, last) in &blocks {
        let (back, w) = guard_locked(g, first, last);
        g = back;
        written.extend(w);
    }
    drop(g);
    if !written.is_empty() {
        let mut j = journal_mut();
        let now = next_asking();
        for &(page, parts) in &written {
            j.note(page, parts, now);
        }
        drop(j);
        publish(&written.iter().map(|w| w.0).collect::<Vec<_>>());
    }
}

/// Page ranges held in [`ASKING`] together until dropped: all of them or
/// none, so that two threads that each hold several never wait for each
/// other in a circle (from readmet3xt-lab/foxhound, for [`guard_ahead`]).
struct Askings(Vec<(usize, usize)>);

impl Askings {
    /// `ranges`: page ranges in order, none touching another ([`merged`]).
    fn hold(ranges: Vec<(usize, usize)>) -> Askings {
        #[cfg(debug_assertions)]
        assert!(
            !HOLDS_ALL.get(),
            "a thread that holds every asking asked for a hold again (it would wait for itself)"
        );
        let mut held = ASKING.0.lock().unwrap_or_else(|e| e.into_inner());
        if held.iter().any(|&(a, b)| overlaps(&ranges, a, b)) {
            held = waited(0, || {
                let mut held = held;
                while held.iter().any(|&(a, b)| overlaps(&ranges, a, b)) {
                    held = ASKING.1.wait(held).unwrap_or_else(|e| e.into_inner());
                }
                held
            });
        }
        held.extend_from_slice(&ranges);
        Askings(ranges)
    }
}

impl Drop for Askings {
    fn drop(&mut self) {
        let mut held = ASKING.0.lock().unwrap_or_else(|e| e.into_inner());
        for range in &self.0 {
            if let Some(i) = held.iter().position(|r| r == range) {
                held.swap_remove(i);
            }
        }
        drop(held);
        ASKING.1.notify_all();
    }
}

/// Whether `[a, b)` overlaps one of `ranges` (in order, none touching
/// another).
fn overlaps(ranges: &[(usize, usize)], a: usize, b: usize) -> bool {
    // The first that ends after `a`: it overlaps if it begins before `b`.
    let i = ranges.partition_point(|&(_, end)| end <= a);
    ranges.get(i).is_some_and(|&(start, _)| start < b)
}

/// `ranges` in order, those that overlap or touch made one, empty ones left
/// out.
fn merged(mut ranges: Vec<(usize, usize)>) -> Vec<(usize, usize)> {
    ranges.retain(|r| r.0 < r.1);
    ranges.sort_unstable();
    let mut out: Vec<(usize, usize)> = Vec::with_capacity(ranges.len());
    for (a, b) in ranges {
        match out.last_mut() {
            Some(last) if a <= last.1 => last.1 = last.1.max(b),
            _ => out.push((a, b)),
        }
    }
    out
}

#[cfg(test)]
mod guard_batch_tests {
    use super::{merged, overlaps};

    #[test]
    fn merged_joins_touching_and_overlapping_ranges() {
        assert_eq!(
            merged(vec![(5, 7), (1, 3), (3, 4), (6, 9), (10, 10), (12, 13)]),
            vec![(1, 4), (5, 9), (12, 13)]
        );
        assert!(merged(vec![(3, 3)]).is_empty());
    }

    #[test]
    fn overlaps_finds_only_true_overlaps() {
        let r = [(1, 4), (5, 9), (12, 13)];
        assert!(overlaps(&r, 0, 2));
        assert!(overlaps(&r, 8, 12));
        assert!(!overlaps(&r, 4, 5));
        assert!(!overlaps(&r, 9, 12));
        assert!(!overlaps(&r, 13, 100));
        assert!(overlaps(&r, 0, usize::MAX));
    }
}

/// Whether `[start, end)` is view memory. The title's views lie in
/// placeholders, mapped and unmapped block by block as it streams, so a
/// range can begin in a block that is not mapped right now: the first
/// pages of the range that are there decide. A range with nothing there
/// counts as a view (its blocks are noted absent, and looked at again when
/// the runtime maps them).
///
/// Looking at the first address only took such a range for "not a view":
/// its copy was marked not watched for good and copied whole at every
/// refresh, around its unmapped pages (run 54: 300 such ranges, 570 MB
/// copied a frame for them, 255 copies a frame reading around holes).
/// `VICTORY_GUARD_HOLES=0` looks at the first address only, as before.
fn is_view(start: usize, end: usize) -> bool {
    use windows_sys::Win32::System::Memory::{
        MEM_COMMIT, MEM_MAPPED, MEMORY_BASIC_INFORMATION, VirtualQuery,
    };
    static HOLES: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    let holes =
        *HOLES.get_or_init(|| std::env::var_os("VICTORY_GUARD_HOLES").is_none_or(|v| v != "0"));
    let mut at = start;
    loop {
        // SAFETY: plain data filled in by the query.
        let mut info: MEMORY_BASIC_INFORMATION = unsafe { std::mem::zeroed() };
        // SAFETY: a valid out pointer of the right size.
        let n = unsafe { VirtualQuery(at as *const _, &mut info, size_of_val(&info)) };
        if n == 0 {
            return false;
        }
        if info.Type == MEM_MAPPED {
            return true;
        }
        // Committed memory that is no view (the title's heaps, ours), or
        // the answer as it was before.
        if info.State == MEM_COMMIT || !holes {
            return false;
        }
        // A hole (a placeholder, or free): on to what follows it.
        let next = (info.BaseAddress as usize).saturating_add(info.RegionSize);
        if next <= at || next >= end {
            return true;
        }
        at = next;
    }
}

/// Makes blocks `[from, to)` read-only and notes them guarded and clean;
/// block by block if they span views, leaving out any that fail, and
/// noting those not committed (unmapped) absent. The same physical pages
/// at every other view of them are made read-only too: a write through
/// one of those is this memory written, and only a fault can say so.
/// `VICTORY_VIEW_GUARD=0` leaves the other views as they are, as before.
fn protect(g: &mut Guards, from: usize, to: usize) {
    #[cfg(feature = "diagnostics")]
    crate::faultbook::note(crate::faultbook::What::Taken, from, to, 0);
    protect_here(g, from, to);
    cover(g, from, to);
}

/// Views of one page past which its views are not guarded together.
pub(crate) const MANY_VIEWS: usize = 64;

/// Whether all the views of a guarded page are guarded together
/// (`VICTORY_VIEW_GUARD`).
fn view_guard() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("VICTORY_VIEW_GUARD").is_none_or(|v| v != "0"))
}

/// Diagnostics: blocks guarded together with their other views, blocks
/// opened because another view of theirs was written, and blocks opened
/// because a view of theirs was mapped; since the start.
#[cfg(feature = "diagnostics")]
pub(crate) static ALIASES: [std::sync::atomic::AtomicU64; 3] =
    [const { std::sync::atomic::AtomicU64::new(0) }; 3];

/// Of the blocks `[from, to)`, which are read-only by our hand where they
/// can be: every other view of their pages is made read-only too. Where one
/// cannot be (the kernel writes through it now, or the runtime is changing
/// it), a write through it would not be seen: that block is not clean, and
/// told as written at every asking, until it can. Whether all are covered.
fn cover(g: &mut Guards, from: usize, to: usize) -> bool {
    let mut all = true;
    for (page, others) in elsewhere(from * BLOCK, (to - from) * BLOCK) {
        let block = page / BLOCK;
        if !g.protected.contains(block) {
            continue; // not there, or not ours to guard
        }
        #[cfg(feature = "diagnostics")]
        ALIASES[0].fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        g.alias(block);
        let mut covered = true;
        for other in others {
            covered &= protect_alias(g, other / BLOCK);
        }
        if !covered {
            all = false;
            g.clean.remove(block);
        }
    }
    all
}

/// Makes `block` read-only: another view of a page a copy is about to take
/// through its own, so that a write through this one faults too. It is not
/// noted clean: the copies of title memory at this view have not taken the
/// page ([`guard`] tells such a block as written, then notes it clean).
/// One that is clean stays so: had the page been written since its copies
/// took it, [`open`] would have opened it. Whether it is read-only now.
fn protect_alias(g: &mut Guards, block: usize) -> bool {
    use windows_sys::Win32::System::Memory::{PAGE_READONLY, PAGE_READWRITE, VirtualProtect};
    g.alias(block);
    // (After its `ALIASED` bit: a fault that did not see that one is seen
    // here.) Being opened: writable, whatever the notes say.
    if OPENING.any(block, block + 1) {
        return false;
    }
    if g.protected.contains(block) {
        return true;
    }
    if g.left_alone(block) {
        return false;
    }
    // A view in the runtime's books alone ([`use_soft_views`]): nothing
    // writes through it before a fault makes it a mapping of the host's,
    // which opens it and every other view of its page
    // ([`title_memory_made_real`]). Guarded in the books, with no call to
    // the host, which has a placeholder there and would refuse: then the
    // view guarded with it was never clean and copied again at every asking
    // (run xw-lazy, `VICTORY_LAZY_VIEWS=1`: 2.4 to 3.4 GB of copies a frame,
    // 2 fps).
    if soft_block(block) {
        PROTECTED.set(block);
        g.protected.insert(block);
        SOFT_GUARDS[1].fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        return true;
    }
    if g.rests(block, rest()) {
        return false;
    }
    // Ahead of the protection.
    PROTECTED.set(block);
    let mut old = 0;
    #[cfg(feature = "diagnostics")]
    let started = std::time::Instant::now();
    // SAFETY: title view memory; only its protection changes.
    let done =
        unsafe { VirtualProtect((block * BLOCK) as *const _, BLOCK, PAGE_READONLY, &mut old) } != 0;
    #[cfg(feature = "diagnostics")]
    {
        tally(5, 1);
        tally(8, started.elapsed().as_nanos() as u64);
    }
    if done && matches!(old, PAGE_READWRITE | PAGE_READONLY) {
        g.protected.insert(block);
        #[cfg(feature = "diagnostics")]
        crate::faultbook::note(crate::faultbook::What::Alias, block, 0, 0);
        return true;
    }
    if done {
        // Not for us to guard: as it was.
        // SAFETY: as above.
        unsafe { VirtualProtect((block * BLOCK) as *const _, BLOCK, old, &mut old) };
    }
    PROTECTED.clear(block);
    false
}

/// [`protect`] for one range, without the other views of its pages.
fn protect_here(g: &mut Guards, from: usize, to: usize) {
    use windows_sys::Win32::System::Memory::{PAGE_READONLY, PAGE_READWRITE, VirtualProtect};
    let set = |from: usize, to: usize| {
        let mut old = 0;
        #[cfg(feature = "diagnostics")]
        let started = std::time::Instant::now();
        // SAFETY: title view memory; only its protection changes.
        let mut done = unsafe {
            VirtualProtect(
                (from * BLOCK) as *const _,
                (to - from) * BLOCK,
                PAGE_READONLY,
                &mut old,
            ) != 0
        };
        if done && !matches!(old, PAGE_READWRITE | PAGE_READONLY) {
            // What is there is not for us to guard (code, or memory the
            // title protects itself): as it was.
            // SAFETY: as above.
            unsafe {
                VirtualProtect(
                    (from * BLOCK) as *const _,
                    (to - from) * BLOCK,
                    old,
                    &mut old,
                )
            };
            done = false;
        }
        #[cfg(feature = "diagnostics")]
        {
            tally(5, (to - from) as u64);
            tally(8, started.elapsed().as_nanos() as u64);
        }
        done
    };
    let note = |g: &mut Guards, from: usize, to: usize| {
        if !g.paged.is_empty() {
            (from..to).for_each(|block| {
                g.paged.remove(&block);
            });
        }
        g.protected.insert_all(from..to);
        g.clean.insert_all(from..to);
    };
    // Ahead of the protection (`PROTECTED`).
    (from..to).for_each(|block| PROTECTED.set(block));
    // Views in the runtime's books alone ([`use_soft_views`]) are guarded
    // there: the host has a placeholder at their addresses, would refuse,
    // and the block would count as not there. Nothing writes through one
    // before a fault makes it real, which opens it
    // ([`title_memory_made_real`]).
    let soft = soft_runs(from * BLOCK, (to - from) * BLOCK);
    let in_books = |block: usize| {
        soft.iter()
            .any(|&(at, n)| at <= block * BLOCK && (block + 1) * BLOCK <= at + n)
    };
    if soft.is_empty() && set(from, to) {
        note(g, from, to);
        return;
    }
    let mut uncommitted_until = from;
    for block in from..to {
        if in_books(block) {
            note(g, block, block + 1);
            SOFT_GUARDS[0].fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            continue;
        }
        // (Not one question a block of a region that is not there.)
        if block >= uncommitted_until && set(block, block + 1) {
            note(g, block, block + 1);
            continue;
        }
        PROTECTED.clear(block);
        if block >= uncommitted_until {
            uncommitted_until = uncommitted_end(block);
            #[cfg(feature = "diagnostics")]
            tally(9, 1);
        }
        if block < uncommitted_until {
            g.absent.insert(block);
            if known_holes() && placeholder(block) {
                g.held.insert(block);
            }
        }
    }
}

/// The end (exclusive) of the whole uncommitted blocks starting at `block`.
fn uncommitted_end(block: usize) -> usize {
    use windows_sys::Win32::System::Memory::{
        MEM_FREE, MEM_RESERVE, MEMORY_BASIC_INFORMATION, VirtualQuery,
    };
    // SAFETY: plain data filled in by the query.
    let mut info: MEMORY_BASIC_INFORMATION = unsafe { std::mem::zeroed() };
    // SAFETY: a valid out pointer of the right size.
    let n = unsafe { VirtualQuery((block * BLOCK) as *const _, &mut info, size_of_val(&info)) };
    if n != 0 && matches!(info.State, MEM_RESERVE | MEM_FREE) {
        (info.BaseAddress as usize).saturating_add(info.RegionSize) / BLOCK
    } else {
        block
    }
}

/// Gives write access back to the guarded blocks of `[start, end)` and
/// notes them written; how many there were. The same physical pages at
/// every other view of them are written by that too (the write that faulted,
/// or is ours, `crate::host::copy_mapped`, goes through one view): they are
/// clean no longer, whether they are opened as well ([`open_one_view`]) or
/// not.
fn open(g: &mut Guards, start: usize, end: usize) -> usize {
    let (first, last) = (start / BLOCK, end.div_ceil(BLOCK));
    if first >= last {
        return 0;
    }
    let mut blocks: Vec<usize> = g.protected.range(first..last).collect();
    let here = blocks.len();
    let aliased: Vec<usize> = g.aliased.range(first..last).collect();
    if !aliased.is_empty() {
        let one = open_one_view();
        for block in aliased {
            g.unalias(block);
            for other in crate::inplace::pages_of(block * BLOCK) {
                let other = other / BLOCK;
                if one {
                    // Before the first can be written.
                    g.clean.remove(other);
                    PUBLISHED.clear(other);
                    continue;
                }
                g.unalias(other);
                if !(first..last).contains(&other) && g.protected.contains(other) {
                    blocks.push(other);
                }
            }
        }
        #[cfg(feature = "diagnostics")]
        ALIASES[1].fetch_add(
            (blocks.len() - here) as u64,
            std::sync::atomic::Ordering::Relaxed,
        );
    }
    unguard(g, &blocks);
    here
}

/// Gives write access back to `blocks`, guarded ones.
fn unguard(g: &mut Guards, blocks: &[usize]) {
    use windows_sys::Win32::System::Memory::{PAGE_READONLY, PAGE_READWRITE, VirtualProtect};
    #[cfg(feature = "diagnostics")]
    let started = std::time::Instant::now();
    // All of them before the first can be written: a write through one is a
    // write of the others' bytes.
    for &block in blocks {
        g.protected.remove(block);
        g.paged.remove(&block);
        g.clean.remove(block);
        PUBLISHED.clear(block);
    }
    for &block in blocks {
        let mut old = 0;
        // SAFETY: a block we made read-only.
        unsafe {
            if VirtualProtect((block * BLOCK) as *const _, BLOCK, PAGE_READWRITE, &mut old) != 0
                && !matches!(old, PAGE_READONLY | PAGE_READWRITE)
            {
                // Not what we left there: the address is other memory's
                // (code's, say), which keeps its protection.
                VirtualProtect((block * BLOCK) as *const _, BLOCK, old, &mut old);
            }
        }
        PROTECTED.clear(block);
    }
    #[cfg(feature = "diagnostics")]
    if !blocks.is_empty() {
        tally(8, started.elapsed().as_nanos() as u64);
    }
}

/// Before our own write into title memory `[at, at + len)` through the
/// kernel (which does not fault into our handler): opens its guarded blocks.
/// The runtime calls it (as `kernel_will_write`) before the title's kernel
/// reads into its own memory.
pub fn writing(at: usize, len: usize) {
    // The length is the title's (`fread`'s size times count, saturated).
    let last = at.saturating_add(len).div_ceil(BLOCK);
    if !light() || PROTECTED.any(at / BLOCK, last) {
        let mut g = guards_timed();
        let opened = open(&mut g, at, at.saturating_add(len));
        #[cfg(feature = "diagnostics")]
        {
            tally(6, opened as u64);
            crate::faultbook::note(
                crate::faultbook::What::Ours,
                at / BLOCK,
                last,
                opened as u64,
            );
        }
        let _ = opened;
    }
    // A placed texture there changes with no descriptor written.
    crate::descriptor::host::remapped(at, len);
}

/// The kernel writes title memory `[at, at + len)` until what this returns
/// is dropped ([`kernel_writing`]).
pub struct KernelWrite(usize, usize);

/// The runtime is about to have the kernel write title memory
/// `[at, at + len)` (a file read): its guarded blocks are opened, as by
/// [`writing`], and no refresh guards them again before what this returns is
/// dropped, at the end of that call. One that did would make the kernel's
/// write fail (the kernel does not fault into our handler): a read cut
/// short, which the title takes for what the file holds.
pub fn kernel_writing(at: usize, len: usize) -> KernelWrite {
    // The kernel's write does not fault into the handler.
    materialize(at, len);
    let (first, last) = (at / BLOCK, at.saturating_add(len).div_ceil(BLOCK));
    {
        let mut g = guards_timed();
        open(&mut g, at, at.saturating_add(len));
        if len != 0 {
            // Nothing known of them stands while they are left alone.
            let absent: Vec<usize> = g.absent.range(first..last).collect();
            for block in absent {
                g.absent.remove(block);
                if g.held.remove(block) {
                    PUBLISHED.clear(block);
                }
            }
            g.kernel.push((first, last));
        }
    }
    crate::descriptor::host::remapped(at, len);
    KernelWrite(first, if len == 0 { first } else { last })
}

impl Drop for KernelWrite {
    fn drop(&mut self) {
        if self.0 == self.1 {
            return;
        }
        let mut g = guards();
        if let Some(i) = g.kernel.iter().position(|&r| r == (self.0, self.1)) {
            g.kernel.swap_remove(i);
        }
    }
}

/// What `VICTORY_PAGE_WRITES` asks to be done with a write the guards do
/// not see once its bytes are there ([`title_memory_written`]), as bits:
/// 1, the guarded blocks under it are opened and count as written (host
/// copies of buffers and textures read through tables take them again);
/// 2, the placed textures picked by index that lie under it are due again;
/// 4, both also for reads to plain addresses when they have finished.
/// Unset or `guards`: bit 1 alone. `0`: nothing, counted only (the default
/// until run 199). `1`: bits 1 and 2. `slots`: bit 2 alone. `all`:
/// everything.
/// (Bit 1 by default: in every run 10,000 to 50,000 guarded blocks of host
/// copies lay under such writes and kept the bytes from before; runs 197
/// and 198 opened them, 9,766 and 10,796 blocks, with nothing worse for
/// it. Bit 2 makes texture slots due and is the one that flooded the
/// queue in an earlier form: still asked for by name.)
pub(crate) fn page_writes() -> u8 {
    static MODE: std::sync::OnceLock<u8> = std::sync::OnceLock::new();
    *MODE.get_or_init(|| {
        match std::env::var("VICTORY_PAGE_WRITES")
            .as_deref()
            .map(str::trim)
        {
            Ok("0") => 0,
            Ok("1") => 3,
            Ok("slots") => 2,
            Ok("all") => 7,
            _ => 1,
        }
    })
}

/// Since the start: writes into physical pages through the runtime's own
/// views that landed at addresses the title has mapped (one for each run
/// of addresses); their bytes; guarded blocks that lay under them (host
/// copies that would otherwise keep the bytes from before); reads to
/// plain addresses that finished.
pub(crate) static WRITTEN: [std::sync::atomic::AtomicU64; 4] =
    [const { std::sync::atomic::AtomicU64::new(0) }; 4];

/// The bytes of a write the guards do not see are there: title memory
/// `[at, at + len)`. `pages`: DirectStorage wrote them into physical pages
/// through a view of the runtime's own, and this is an address where the
/// title has those pages mapped (no title address faulted, nothing was
/// mapped or unmapped; the shortcut this file's header names). Otherwise a
/// read to a plain address has finished, of which [`writing`] was told
/// before it began.
///
/// Upstream's c75fdba does the same for its trackers (its `Writing` marks
/// the pages once more when dropped; page destinations are reported at
/// each address showing them). Here it is counted always and acted on as
/// [`page_writes`] says. Called without the runtime's page-table lock;
/// takes the guards' lock, then, alone, the lock of the ranges kept for
/// the texture pass.
pub fn title_memory_written(at: usize, len: usize, pages: bool) {
    use std::sync::atomic::Ordering::Relaxed;
    if len == 0 {
        return;
    }
    let mode = page_writes();
    let end = at.saturating_add(len);
    if pages {
        WRITTEN[0].fetch_add(1, Relaxed);
        WRITTEN[1].fetch_add(len as u64, Relaxed);
    } else {
        WRITTEN[3].fetch_add(1, Relaxed);
        if mode & 4 == 0 {
            return;
        }
    }
    {
        let mut g = guards();
        let guarded = g.protected.range(at / BLOCK..end.div_ceil(BLOCK)).count() as u64;
        if pages {
            WRITTEN[2].fetch_add(guarded, Relaxed);
        }
        if mode & 1 != 0 && guarded != 0 {
            open(&mut g, at, end);
        }
    }
    // A placed texture there changed with no descriptor written.
    crate::descriptor::host::page_written(at, len);
}

/// The runtime mapped a view of the physical bytes `[offset, offset + len)`
/// of `section` (`crate::inplace::title_memory_view`): the view is
/// writable, so the same bytes guarded at another view must be checked
/// again - and are, the pages noted written, which also has the next check
/// guard the new view ([`cover`]).
pub(crate) fn views_mapped(section: usize, offset: u64, len: usize) {
    if !view_guard() {
        return;
    }
    let ranges = crate::inplace::views_of_section(section, offset, len);
    // (A block is noted in `PROTECTED` ahead of the look at its page's views
    // that did not find this one yet.)
    if !ranges
        .iter()
        .any(|&(at, n)| PROTECTED.any(at / BLOCK, (at + n).div_ceil(BLOCK)))
    {
        return;
    }
    // All of them, once one is guarded: another may have been made clean
    // since that look, relying on those that are opened here. And all
    // together: none may be writable while another is clean (who asks about
    // that one by its bits takes no lock).
    let mut g = guards();
    let blocks: Vec<usize> = ranges
        .iter()
        .flat_map(|&(at, n)| {
            g.protected
                .range(at / BLOCK..(at + n).div_ceil(BLOCK))
                .collect::<Vec<_>>()
        })
        .collect();
    #[cfg(feature = "diagnostics")]
    ALIASES[2].fetch_add(blocks.len() as u64, std::sync::atomic::Ordering::Relaxed);
    unguard(&mut g, &blocks);
}

/// The runtime is about to unmap a view of which it maps a part again at
/// once ([`title_memory_unmapping`] of all of it comes next): the title's
/// threads may write through that part before we are told of it
/// ([`views_mapped`]). What is guarded of its pages at other views is opened,
/// and not guarded again before the change is done ([`Remapping`]).
pub fn title_memory_splitting(at: usize, len: usize) {
    let others: Vec<usize> = elsewhere(at, len)
        .into_iter()
        .flat_map(|(_, others)| others)
        .collect();
    if others.is_empty() {
        return;
    }
    let mut g = guards();
    // (The view itself too: the part that stays is read-only until then. And
    // all of them told as written before the first is writable.)
    for &other in &others {
        g.clean.remove(other / BLOCK);
        PUBLISHED.clear(other / BLOCK);
    }
    open(&mut g, at, at.saturating_add(len));
    for other in others {
        open(&mut g, other, other + BLOCK);
        if CHANGING.get().0 {
            CHANGING.set((true, true));
            g.changing.push((other / BLOCK, other / BLOCK + 1));
        }
    }
}

/// Held shared by a read of title memory in place, and alone by the runtime
/// while it changes what title memory shows.
///
/// The runtime does not change a mapping in one step. To unmap one page of
/// a view it unmaps the whole view and maps what stays again
/// (`xmem.rs` `unmap`), and a view it maps is a reservation until the next
/// call commits it (`map`, then `commit`). For that moment pages the title
/// never gave up are "reserved, never committed", and a thread reading
/// them in place takes an access violation: run 71 in `Layout::detile`,
/// run 74 in the hash before it, both under `Staging::refresh_now`, which
/// had asked whether the texture was all mapped and been told yes. Asking
/// cannot help; not changing the mapping while such a read is under way
/// does.
static MAPPING: std::sync::RwLock<()> = std::sync::RwLock::new(());

/// What the runtime holds while it changes what title memory shows
/// ([`title_memory_remapping`]).
pub struct Remapping(#[allow(dead_code)] std::sync::RwLockWriteGuard<'static, ()>);

impl Drop for Remapping {
    fn drop(&mut self) {
        // The change is done: what is there now may be guarded.
        if CHANGING.replace((false, false)).1 {
            guards().changing.clear();
        }
        CHANGES.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    }
}

/// How often the runtime began or ended a change of what title memory
/// shows: odd while one is under way.
static CHANGES: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

thread_local! {
    /// This thread holds [`Remapping`]; and put blocks in
    /// [`Guards::changing`].
    static CHANGING: std::cell::Cell<(bool, bool)> = const { std::cell::Cell::new((false, false)) };
}

/// For [`again_after_change`]: to be asked before what may fail.
pub(crate) fn changes() -> u64 {
    CHANGES.load(std::sync::atomic::Ordering::SeqCst)
}

/// `f` failed to read or write title memory, at some time since [`changes`]
/// said `since`. If the runtime changed a mapping in that time, the pages
/// may have been away for that moment only ([`MAPPING`]): again, when the
/// change is done. Whether `f` did it.
pub(crate) fn again_after_change(since: u64, mut f: impl FnMut() -> bool) -> bool {
    let mut since = since;
    for _ in 0..4 {
        let now = change_done();
        if now == since {
            return false;
        }
        since = now;
        if f() {
            return true;
        }
    }
    false
}

/// Returns when the change of a mapping that is under way, if one is, is
/// over (or has been going on for 2 ms): pages it took away for its moment
/// are back. Another may have begun.
pub(crate) fn change_over() {
    let now = changes();
    if now.is_multiple_of(2) {
        return;
    }
    let started = std::time::Instant::now();
    while changes() == now && started.elapsed().as_millis() < 2 {
        for _ in 0..50 {
            std::hint::spin_loop();
        }
    }
}

/// [`changes`], when no change is under way (or one has been for a second).
fn change_done() -> u64 {
    let mut tries = 0;
    let mut started = None;
    loop {
        let now = changes();
        if now.is_multiple_of(2) {
            return now;
        }
        tries += 1;
        if tries < 100 {
            std::hint::spin_loop();
            continue;
        }
        if started
            .get_or_insert_with(std::time::Instant::now)
            .elapsed()
            .as_secs()
            >= 1
        {
            return now;
        }
        // SAFETY: gives the processor to another thread.
        unsafe { windows_sys::Win32::System::Threading::Sleep(u32::from(tries > 200)) };
    }
}

/// Faults of title threads that met a change of mapping and went on after
/// it ([`came_back`]).
static MET: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// A title thread's access to `at` (`write`: a write) faulted. Whether it
/// can be made now: if a change of mapping is under way, after it.
///
/// The console changes one page's mapping and no other's. Here the rest of
/// a view is unmapped and mapped again ([`MAPPING`]), and a title thread that
/// uses a page of it just then, which the title never gave up, faulted
/// ("reserved, never committed", or read-only for the moment between our
/// forgetting a guarded block and its unmapping). It waits here instead.
/// Memory that is not there with no change under way is not waited for,
/// unless page mappings made aside are on their way
/// (`VICTORY_PAGE_MAP_ASIDE`, from Biskwit/VIctory-reloaded ba4528a6):
/// after them.
fn came_back(at: usize, write: bool) -> bool {
    let there = || {
        if !write {
            return readable_view(at);
        }
        // (A refresh may have guarded the page that came back.)
        open(&mut guards(), at, at + 1) != 0 || writable(at)
    };
    let before = changes();
    if there() || again_after_change(before, there) || (crate::queue::maps_settled() && there()) {
        MET.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        return true;
    }
    false
}

/// Whether `at` is in a committed page of a view that can be read.
fn readable_view(at: usize) -> bool {
    use windows_sys::Win32::System::Memory::{
        MEM_COMMIT, MEM_MAPPED, MEMORY_BASIC_INFORMATION, PAGE_READONLY, PAGE_READWRITE,
        VirtualQuery,
    };
    // SAFETY: plain data filled in by the query.
    let mut info: MEMORY_BASIC_INFORMATION = unsafe { std::mem::zeroed() };
    // SAFETY: a valid out pointer of the right size.
    let n = unsafe { VirtualQuery(at as *const _, &mut info, size_of_val(&info)) };
    n != 0
        && info.State == MEM_COMMIT
        && info.Type == MEM_MAPPED
        && matches!(info.Protect, PAGE_READONLY | PAGE_READWRITE)
}

/// Title memory that could not be written with what was to go there (what a
/// shader wrote, a title's copy): counted, and said at the 1st, 2nd, 4th, 8th
/// and so on. A page the title unmapped loses nothing by it; a page that is
/// there does.
pub(crate) fn lost(what: &'static str, at: usize, len: usize) {
    static LOST: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = LOST.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
    if n.is_power_of_two() {
        let there = writable(at);
        tracing::warn!(
            n,
            what,
            at = format_args!("{at:#x}"),
            len,
            there,
            "title memory not written"
        );
    }
}

/// The runtime is about to map, unmap or move physical pages of title
/// memory: until what it returns is dropped, no read of title memory in
/// place is under way and none begins ([`title_memory_reading`]). Taken
/// around the whole change, the unmapping and the mapping again.
pub fn title_memory_remapping() -> Remapping {
    // For the title's own threads ([`came_back`]).
    install();
    let met = MET.load(std::sync::atomic::Ordering::Relaxed);
    if met != 0 {
        static SAID: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        if met >= 2 * SAID.load(std::sync::atomic::Ordering::Relaxed) {
            SAID.store(met, std::sync::atomic::Ordering::Relaxed);
            tracing::info!(
                met,
                "accesses of title threads that waited for a change of mapping"
            );
        }
    }
    let changing = MAPPING.write().unwrap_or_else(|e| e.into_inner());
    CHANGES.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    CHANGING.set((true, false));
    Remapping(changing)
}

/// What a read of title memory in place holds ([`title_memory_reading`]).
pub struct Reading(#[allow(dead_code)] std::sync::RwLockReadGuard<'static, ()>);

/// For reading title memory in place: until what it returns is dropped,
/// the runtime changes no mapping, so memory found mapped stays mapped.
/// Not to be taken twice by one thread, nor held across anything that
/// maps title memory.
pub fn title_memory_reading() -> Reading {
    Reading(MAPPING.read().unwrap_or_else(|e| e.into_inner()))
}

/// [`title_memory_reading`] if it can be had at once: `None` while the
/// runtime changes a mapping (or waits to), for a caller that has another
/// way to read and would rather not wait.
pub fn title_memory_reading_now() -> Option<Reading> {
    match MAPPING.try_read() {
        Ok(guard) => Some(Reading(guard)),
        Err(std::sync::TryLockError::Poisoned(e)) => Some(Reading(e.into_inner())),
        Err(std::sync::TryLockError::WouldBlock) => None,
    }
}

/// The runtime mapped title memory `[at, at + len)`: what it shows is new,
/// so it is no longer guarded (nor known unmapped), and read-write.
///
/// The view is there before we are told of it, and a copy's refresh on
/// another thread may have guarded its blocks in between (it finds blocks
/// it knew absent committed, and holds [`GUARDS`], which we wait for).
/// Forgetting such a block and leaving it read-only would make the title's
/// next write to it an access violation nobody takes (`on_write` finds it
/// neither guarded nor writable) and a kernel read into it fail, so the
/// write access is given back.
pub fn title_memory_remapped(at: usize, len: usize) {
    crate::texback::remapped(at, len);
    open(
        &mut title_memory_changed(at, len),
        at,
        at.saturating_add(len),
    );
}

/// Runs `f`, in which this thread changes many mappings of title memory
/// with [`Remapping`] held throughout (the runtime's page-mapping copies,
/// `VICTORY_MAP_ONCE=1`): what [`title_memory_remapped`] and
/// [`title_memory_unmapping`] note for the texture pass is recorded at its
/// end at once (`crate::descriptor::host::remapped_gathered`). Everything
/// else they do is done at once, as without it. From
/// trustno1-coder/VIctory-NVIDIA #3850 (281c6bae).
pub fn title_memory_notes_gathered<R>(f: impl FnOnce() -> R) -> R {
    crate::descriptor::host::remapped_gathered(f)
}

/// The runtime is about to unmap title memory `[at, at + len)`: it is
/// nothing of ours any more. Its protection goes with it. Until the change
/// is done ([`Remapping`]) no refresh guards what is there: one that did
/// before the unmapping would leave the address guarded, clean and known by
/// its bits ([`PUBLISHED`]) with no view behind it.
pub fn title_memory_unmapping(at: usize, len: usize) {
    crate::texback::remapped(at, len);
    let mut g = title_memory_changed(at, len);
    if CHANGING.get().0 && len != 0 {
        CHANGING.set((true, true));
        let (first, last) = (at / BLOCK, at.saturating_add(len).div_ceil(BLOCK));
        match g.changing.last_mut() {
            Some(before) if before.1 == first => before.1 = last,
            _ => g.changing.push((first, last)),
        }
    }
    let blocks: Vec<usize> = g
        .protected
        .range(at / BLOCK..at.saturating_add(len).div_ceil(BLOCK))
        .collect();
    for block in blocks {
        g.protected.remove(block);
        g.paged.remove(&block);
        g.clean.remove(block);
        PUBLISHED.clear(block);
        PROTECTED.clear(block);
    }
}

/// The title is about to free or decommit memory of its own,
/// `[at, at + len)`, or with no length the whole allocation at `at`: what
/// was noted of its blocks (guarded, clean, absent) would be taken for true
/// of the next memory at the address.
pub fn title_memory_freed(at: usize, len: usize) {
    let ro_len = if len != 0 {
        len
    } else if crate::shadow::has_gpu_readonly_from(at) {
        allocation_end(at, at).saturating_sub(at)
    } else {
        0
    };
    crate::shadow::write_combined_freed(at, len);
    crate::shadow::gpu_readonly_freed(at, ro_len);
    let mut g = guards();
    let first = at / BLOCK;
    let noted = [
        g.protected.range(first..).next(),
        g.absent.range(first..).next(),
        g.foreign.range(first..).next().copied(),
    ];
    let Some(noted) = noted.into_iter().flatten().min() else {
        return;
    };
    let end = if len != 0 {
        at.saturating_add(len).div_ceil(BLOCK)
    } else {
        allocation_end(at, noted * BLOCK).div_ceil(BLOCK)
    };
    if noted >= end {
        return;
    }
    let absent: Vec<usize> = g.absent.range(first..end).collect();
    for block in absent {
        g.absent.remove(block);
        if g.held.remove(block) {
            PUBLISHED.clear(block);
        }
    }
    let foreign: Vec<usize> = g.foreign.range(first..end).copied().collect();
    for block in foreign {
        g.foreign.remove(&block);
    }
    // (Memory that is still a view is not freed by that call, which fails:
    // it must not stay read-only.)
    open(&mut g, at, end * BLOCK);
}

/// The end of the allocation at `at`, if `inside` lies in it; else `at`.
fn allocation_end(at: usize, inside: usize) -> usize {
    use windows_sys::Win32::System::Memory::{MEMORY_BASIC_INFORMATION, VirtualQuery};
    let ask = |address: usize| {
        // SAFETY: plain data filled in by the query.
        let mut info: MEMORY_BASIC_INFORMATION = unsafe { std::mem::zeroed() };
        // SAFETY: a valid out pointer of the right size.
        let n = unsafe { VirtualQuery(address as *const _, &mut info, size_of_val(&info)) };
        (n != 0 && info.AllocationBase as usize == at)
            .then(|| (info.BaseAddress as usize).saturating_add(info.RegionSize))
    };
    let mut end = at;
    let mut next = ask(inside.max(at));
    while let Some(to) = next {
        end = to;
        next = ask(to);
    }
    end
}

/// Tells what keeps track of what title memory shows; the guards, with no
/// block of the range known unmapped.
fn title_memory_changed(at: usize, len: usize) -> std::sync::MutexGuard<'static, Guards> {
    // A placed texture there arrives, goes or changes with no descriptor
    // written.
    crate::descriptor::host::remapped(at, len);
    // The views the runtime told us of there are no longer what it shows.
    crate::inplace::views_gone(at, len);
    // And nothing stays in place over it.
    crate::inplace::title_memory_freeing(at, len);
    let mut g = guards();
    let range = at / BLOCK..at.saturating_add(len).div_ceil(BLOCK);
    // Nothing of the range is known any more: told as written at the next
    // asking anyway. (A bit left would keep a hole mapped there from being
    // known by its bits.)
    BESIDE.clear_all(range.start, range.end);
    let absent: Vec<usize> = g.absent.range(range.clone()).collect();
    for block in absent {
        g.absent.remove(block);
        if g.held.remove(block) {
            PUBLISHED.clear(block);
        }
    }
    let foreign: Vec<usize> = g.foreign.range(range.clone()).copied().collect();
    for block in foreign {
        g.foreign.remove(&block);
    }
    let aliased: Vec<usize> = g.aliased.range(range.clone()).collect();
    for block in aliased {
        g.unalias(block);
    }
    // What the title wrote again and again there was another page ([`hot`]).
    if hot().is_some() || cfg!(test) {
        g.opened
            .retain(|block, (_, hot)| hot.is_zero() || !range.contains(block));
    }
    g
}

/// The runtime's way to make title memory it mapped only in its books
/// real (`xmem`, `VICTORY_LAZY_VIEWS=1`): `(address, bytes)` makes every
/// such view that overlaps the range a mapping of the host's, and says
/// whether there was one (and all of them could be made).
static LAZY_VIEWS: std::sync::OnceLock<fn(usize, usize) -> bool> = std::sync::OnceLock::new();

/// The runtime maps title memory lazily: views it tells of (as mapped, by
/// [`title_memory_remapped`] and `title_memory_view`) may be no mapping of
/// the host's until something touches them. `materialize` makes them one.
pub fn use_lazy_views(materialize: fn(usize, usize) -> bool) {
    let _ = LAZY_VIEWS.set(materialize);
}

/// Makes title memory `[at, at + len)` that the runtime mapped lazily a
/// mapping of the host's ([`use_lazy_views`]); whether any of it was lazy.
/// Called before every touch of title memory the fault handler below does
/// not see: reads and writes through the kernel, protection changes, and
/// questions to Windows about the pages. (A fault in title memory, the
/// title's or ours, comes to [`install`]'s handler, which asks first.)
pub(crate) fn materialize(at: usize, len: usize) -> bool {
    match soft() {
        Some(soft) => (soft.materialize)(at, len.max(1)),
        None => LAZY_VIEWS.get().is_some_and(|f| f(at, len.max(1))),
    }
}

/// What the runtime gives for the views it keeps in its books alone
/// (`xmem`, `VICTORY_SOFT_VIEWS`): title memory it tells of as mapped
/// ([`title_memory_remapped`], `title_memory_view`) where the host has a
/// placeholder and no view, until the title's CPU touches it.
///
/// With these the GPU side leaves such a view as it is where it can: it
/// reads its bytes from the pages ([`SoftViews::read`], `crate::host`'s
/// reads; a texture all or partly in such views is read through a copy),
/// takes it for committed (`crate::texture::committed`) and guards it in
/// the books ([`protect_here`], [`protect_alias`]: no protection change, no
/// question to the host). Whatever else touches one makes it a mapping of
/// the host's first: a fault, the title's or ours (the handler below), and
/// what that handler does not see ([`materialize`]: our writes through the
/// kernel, the kernel's writes the runtime announces).
pub struct SoftViews {
    /// `(address, bytes)`: makes every such view that overlaps the range a
    /// mapping of the host's; whether there was one and all could be made.
    pub materialize: fn(usize, usize) -> bool,
    /// The same for an access that faulted: `(address, the code's address)`.
    pub fault: fn(usize, usize) -> bool,
    /// `(address, to, bytes)`: if such a view holds `address`, copies its
    /// bytes from there on to `to`, to the view's end at most, and says
    /// `(true, bytes copied)`; else `(false, n)`: the next `n` bytes (up to
    /// `bytes`) are in no such view, and are read as other memory is.
    pub read: fn(usize, *mut u8, usize) -> (bool, usize),
    /// `(address, bytes)`: the parts of the range such views show, in
    /// order, those that touch as one: `(address, bytes)`.
    pub runs: fn(usize, usize) -> Vec<(usize, usize)>,
}

static SOFT_VIEWS: std::sync::OnceLock<SoftViews> = std::sync::OnceLock::new();

/// The runtime keeps views in its books alone ([`SoftViews`]).
pub fn use_soft_views(hooks: SoftViews) {
    let _ = SOFT_VIEWS.set(hooks);
}

pub(crate) fn soft() -> Option<&'static SoftViews> {
    SOFT_VIEWS.get()
}

/// The parts of `[at, at + len)` that views in the runtime's books alone
/// show ([`SoftViews::runs`]); none without such views.
pub(crate) fn soft_runs(at: usize, len: usize) -> Vec<(usize, usize)> {
    match soft() {
        Some(soft) if len != 0 => (soft.runs)(at, len),
        _ => Vec::new(),
    }
}

/// Whether a view in the runtime's books alone shows all of `block`.
fn soft_block(block: usize) -> bool {
    soft_runs(block * BLOCK, BLOCK) == [(block * BLOCK, BLOCK)]
}

/// Since the start: blocks of views in the runtime's books alone guarded
/// there ([`protect_here`]), and such blocks guarded there as another view
/// of a page that is guarded ([`protect_alias`]).
static SOFT_GUARDS: [std::sync::atomic::AtomicU64; 2] =
    [const { std::sync::atomic::AtomicU64::new(0) }; 2];

/// [`SOFT_GUARDS`], for the runtime's line about its views.
pub fn soft_view_guards() -> [u64; 2] {
    [0, 1].map(|i| SOFT_GUARDS[i].load(std::sync::atomic::Ordering::Relaxed))
}

/// The runtime made a view it had in its books alone a mapping of the
/// host's, read-write, at `[at, at + len)` ([`SoftViews`]): from now on the
/// title writes through it without a fault. What was guarded of it in the
/// books is opened, and with it every other view of its pages
/// ([`open`]): all of them count as written at the next asking. Called when
/// the view is there (as [`title_memory_remapped`] is), with the runtime's
/// lock on its views held.
pub fn title_memory_made_real(at: usize, len: usize) {
    if len == 0 {
        return;
    }
    let mut g = guards();
    open(&mut g, at, at.saturating_add(len));
}

/// Registers the handler that takes writes to guarded blocks, once, ahead
/// of the crash reporter's.
pub(crate) fn install() {
    use windows_sys::Win32::Foundation::{EXCEPTION_ACCESS_VIOLATION, NTSTATUS};
    use windows_sys::Win32::System::Diagnostics::Debug::{
        AddVectoredExceptionHandler, EXCEPTION_CONTINUE_EXECUTION, EXCEPTION_CONTINUE_SEARCH,
        EXCEPTION_POINTERS,
    };
    unsafe extern "system" fn on_write(info: *mut EXCEPTION_POINTERS) -> i32 {
        let _fault = crate::timeline::span("a fault looked at");
        // SAFETY: the system passes the exception being dispatched.
        let r = unsafe { &*(*info).ExceptionRecord };
        const READ: usize = 0;
        const WRITE: usize = 1;
        // A fault of our own copies (`crate::safecopy`): whatever it is, if
        // it is not a block we guard, the copy fails and goes on from there.
        let ours = crate::safecopy::failing_exit(r.ExceptionAddress as usize);
        // SAFETY: as above.
        let context = unsafe { (*info).ContextRecord };
        let fail = move |exit: usize| {
            // SAFETY: the context the system passes, to go on from.
            unsafe { (*context).Rip = exit as u64 };
            EXCEPTION_CONTINUE_EXECUTION
        };
        // Memory the runtime mapped lazily: mapped now, and the access is
        // made again (any access, the title's or ours).
        if r.ExceptionCode == EXCEPTION_ACCESS_VIOLATION as NTSTATUS
            && r.NumberParameters >= 2
            && match soft() {
                // (Counted by whose code it was: the title's own touch of a
                // view is what the books cannot spare it.)
                Some(soft) => (soft.fault)(r.ExceptionInformation[1], r.ExceptionAddress as usize),
                None => materialize(r.ExceptionInformation[1], 1),
            }
        {
            return EXCEPTION_CONTINUE_EXECUTION;
        }
        if r.ExceptionCode != EXCEPTION_ACCESS_VIOLATION as NTSTATUS
            || r.NumberParameters < 2
            || r.ExceptionInformation[0] != WRITE
        {
            return match ours {
                Some(exit) => fail(exit),
                None if r.ExceptionCode == EXCEPTION_ACCESS_VIOLATION as NTSTATUS
                    && r.NumberParameters >= 2
                    && r.ExceptionInformation[0] == READ
                    && came_back(r.ExceptionInformation[1], false) =>
                {
                    EXCEPTION_CONTINUE_EXECUTION
                }
                None => EXCEPTION_CONTINUE_SEARCH,
            };
        }
        let at = r.ExceptionInformation[1];
        let block = at / BLOCK;
        if ours.is_none()
            && PROTECTED.any(block, block + 1)
            // SAFETY: the context the system passes, to go on from.
            && crate::titlewrite::store(unsafe { &mut *context }, at)
        {
            return EXCEPTION_CONTINUE_EXECUTION;
        }
        if unlocked() && PROTECTED.any(block, block + 1) {
            if open_unlocked(block) {
                #[cfg(feature = "diagnostics")]
                {
                    crate::copystat::add(crate::copystat::C::GuardFaults, 1);
                    crate::faultbook::note(
                        crate::faultbook::What::Site,
                        r.ExceptionAddress as usize,
                        block,
                        0,
                    );
                }
                return EXCEPTION_CONTINUE_EXECUTION;
            }
            // Another thread is opening it so: writable once that one's
            // change of protection is done, which its bit says
            // (`OPEN_DONE`); no lock waited for, and Windows not asked
            // (`VICTORY_FAULT_ASK=1`: asked, for 100 microseconds at most,
            // as before).
            let began = std::time::Instant::now();
            if fault_asks() {
                while OPENING.any(block, block + 1) && began.elapsed().as_micros() < 100 {
                    if writable(at) {
                        #[cfg(feature = "diagnostics")]
                        crate::faultbook::note(
                            crate::faultbook::What::Open,
                            block,
                            began.elapsed().as_nanos() as usize,
                            0,
                        );
                        return EXCEPTION_CONTINUE_EXECUTION;
                    }
                    for _ in 0..64 {
                        std::hint::spin_loop();
                    }
                }
            } else {
                // The change itself took 0.6 to 0.75 ms where the address
                // space was busy (upstream's timelines): waited for that long
                // and a little more, the processor given up between looks
                // after the first 100 microseconds.
                const LONGEST: u128 = 2_000;
                const MOST: u32 = 8;
                // From trustno1-coder/VIctory-NVIDIA #2814 (789d1ed0): a
                // short spin with no clock read (8 x 64 pauses), then the
                // processor given up between looks for up to 2 ms
                // (`VICTORY_OPEN_WAIT_FAST=1`; off: as below).
                if open_wait_fast() {
                    if matches!(
                        wait_open_done(
                            || OPENING.any(block, block + 1),
                            || OPEN_DONE.any(block, block + 1),
                        ),
                        OpenWait::Done
                    ) && ours.is_none()
                        && again(at, MOST)
                    {
                        #[cfg(feature = "diagnostics")]
                        crate::faultbook::note(
                            crate::faultbook::What::Open,
                            block,
                            began.elapsed().as_nanos() as usize,
                            0,
                        );
                        return EXCEPTION_CONTINUE_EXECUTION;
                    }
                }
                // (The fast wait looked already: the loop below is skipped.)
                while !open_wait_fast() && OPENING.any(block, block + 1) {
                    if OPEN_DONE.any(block, block + 1) {
                        if ours.is_none() && again(at, MOST) {
                            #[cfg(feature = "diagnostics")]
                            crate::faultbook::note(
                                crate::faultbook::What::Open,
                                block,
                                began.elapsed().as_nanos() as usize,
                                0,
                            );
                            return EXCEPTION_CONTINUE_EXECUTION;
                        }
                        break;
                    }
                    let us = began.elapsed().as_micros();
                    if us >= LONGEST {
                        break;
                    }
                    if us < 100 {
                        for _ in 0..64 {
                            std::hint::spin_loop();
                        }
                    } else {
                        std::thread::yield_now();
                    }
                }
            }
            #[cfg(feature = "diagnostics")]
            FAULTS[5].fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        }
        // Another thread may have opened the block since this one faulted
        // (then nothing waits for the lock), and a copy may have guarded it
        // again since that (then it is ours again, not read-only for some
        // other reason).
        for n in 0..3 {
            // Guarded no more: opened, and settled, since this thread
            // faulted. The write is made again, once, before Windows is
            // asked (`VICTORY_FAULT_ASK=1`: asked first).
            if !PROTECTED.any(block, block + 1)
                && ((n == 0 && ours.is_none() && !fault_asks() && again(at, 1)) || writable(at))
            {
                #[cfg(feature = "diagnostics")]
                crate::faultbook::note(crate::faultbook::What::Open, block, 0, 0);
                return EXCEPTION_CONTINUE_EXECUTION;
            }
            #[cfg(feature = "diagnostics")]
            let began = std::time::Instant::now();
            // (Let go again before the next look: the runtime wants the
            // guards to end a change.)
            let mut g = guards();
            #[cfg(feature = "diagnostics")]
            let waited = began.elapsed();
            // By the page ([`guard_pages`]): the 4 KiB page alone, if the
            // block may go so.
            if guard_pages() && open_page(&mut g, at) {
                drop(g);
                #[cfg(feature = "diagnostics")]
                crate::copystat::add(crate::copystat::C::GuardFaults, 1);
                return EXCEPTION_CONTINUE_EXECUTION;
            }
            let opened = open(&mut g, at, at + 1);
            if opened != 0 {
                g.opened(block);
                drop(g);
                #[cfg(feature = "diagnostics")]
                {
                    crate::copystat::add(crate::copystat::C::GuardFaults, 1);
                    let ns = waited.as_nanos().min(u128::from(u32::MAX)) as usize;
                    let held = (began.elapsed() - waited).as_nanos() as u64;
                    FAULTS[0].fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    FAULTS[1].fetch_add(ns as u64, std::sync::atomic::Ordering::Relaxed);
                    FAULTS[2].fetch_add(held, std::sync::atomic::Ordering::Relaxed);
                    crate::faultbook::note(
                        crate::faultbook::What::Fault,
                        block,
                        opened << 32 | ns,
                        held,
                    );
                    crate::faultbook::note(
                        crate::faultbook::What::Site,
                        r.ExceptionAddress as usize,
                        block,
                        0,
                    );
                }
                return EXCEPTION_CONTINUE_EXECUTION;
            }
        }
        if writable(at) {
            return EXCEPTION_CONTINUE_EXECUTION;
        }
        match ours {
            Some(exit) => fail(exit),
            None if came_back(at, true) => EXCEPTION_CONTINUE_EXECUTION,
            None => EXCEPTION_CONTINUE_SEARCH,
        }
    }
    static ONCE: std::sync::Once = std::sync::Once::new();
    // SAFETY: the handler only touches our guard state and protections.
    ONCE.call_once(|| unsafe {
        AddVectoredExceptionHandler(1, Some(on_write));
    });
}

/// Whether `at` is committed read-write memory now.
fn writable(at: usize) -> bool {
    use windows_sys::Win32::System::Memory::{
        MEM_COMMIT, MEMORY_BASIC_INFORMATION, PAGE_READWRITE, VirtualQuery,
    };
    // SAFETY: plain data filled in by the query.
    let mut info: MEMORY_BASIC_INFORMATION = unsafe { std::mem::zeroed() };
    // SAFETY: a valid out pointer of the right size.
    let n = unsafe { VirtualQuery(at as *const _, &mut info, size_of_val(&info)) };
    n != 0 && info.State == MEM_COMMIT && info.Protect == PAGE_READWRITE
}

/// A runtime that keeps views in its books alone, for tests
/// ([`use_soft_views`]; one set of hooks for the whole test process).
#[cfg(test)]
pub(crate) mod test_books {
    /// What that runtime keeps in its books alone: address, bytes, and
    /// where their pages are (0: nowhere, never read); apart from each other.
    pub(crate) static IN_BOOKS: std::sync::Mutex<Vec<(usize, usize, usize)>> =
        std::sync::Mutex::new(Vec::new());

    /// Its hooks: the views are [`IN_BOOKS`], read from their pages; it
    /// makes none real itself.
    pub(crate) fn books() {
        super::use_soft_views(super::SoftViews {
            materialize: |_, _| false,
            fault: |_, _| false,
            read: |at, to, len| {
                let views = IN_BOOKS.lock().unwrap_or_else(|e| e.into_inner());
                let readable = |view: &&(usize, usize, usize)| {
                    view.2 != 0 && (view.0..view.0 + view.1).contains(&at)
                };
                if let Some(&(base, bytes, pages)) = views.iter().find(readable) {
                    let n = (base + bytes - at).min(len);
                    // SAFETY: the test's pages hold the view's bytes, and
                    // its `to` as many as it asked for.
                    unsafe {
                        std::ptr::copy_nonoverlapping((pages + (at - base)) as *const u8, to, n)
                    };
                    return (true, n);
                }
                let next = views
                    .iter()
                    .filter(|view| view.2 != 0)
                    .map(|view| view.0)
                    .filter(|&base| base > at)
                    .min();
                (false, next.map_or(len, |next| (next - at).min(len)))
            },
            runs: |at, len| {
                let views = IN_BOOKS.lock().unwrap_or_else(|e| e.into_inner());
                let mut runs: Vec<(usize, usize)> = views
                    .iter()
                    .map(|&(base, bytes, _)| (base.max(at), (base + bytes).min(at + len)))
                    .filter(|&(from, to)| from < to)
                    .map(|(from, to)| (from, to - from))
                    .collect();
                runs.sort_unstable();
                runs
            },
        });
    }
}

#[cfg(test)]
mod ask_gap_tests {
    use super::{AHEAD_GAP, PAGE, ask_gap_pages};

    /// `VICTORY_ASK_GAP_KB`: unset or unreadable, 8 MiB as before; else
    /// the kilobytes given, at most 64 MiB.
    #[test]
    fn the_ask_gap_keeps_8_mib_unless_set() {
        assert_eq!(ask_gap_pages(None), AHEAD_GAP);
        assert_eq!(AHEAD_GAP * PAGE, 8 << 20);
        assert_eq!(ask_gap_pages(Some("x")), AHEAD_GAP);
        assert_eq!(ask_gap_pages(Some("256")) * PAGE, 256 << 10);
        assert_eq!(ask_gap_pages(Some(" 0 ")), 0);
        assert_eq!(ask_gap_pages(Some("999999")) * PAGE, 64 << 20);
    }
}

#[cfg(test)]
mod refused_keep_tests {
    use super::*;

    /// A refusal stands within its 64 frames until memory is given over it,
    /// and a new stand forgets them all (VIctory-NVIDIA #2834).
    #[test]
    fn refusals_stand_until_memory_is_given_over_them() {
        // Far from anything other tests use.
        let base = 0x6f00_0000_0000usize / PAGE;
        let (a, b) = ((base, base + 4), (base + 100, base + 108));
        let stand = u64::MAX - 7;
        near_bits(a.0 * PAGE, b.1 * PAGE, |word, bit| {
            NEAR[word].fetch_or(bit, std::sync::atomic::Ordering::Relaxed);
            true
        });
        refusals_at(stand, |r| {
            r.insert(a);
            r.insert(b);
        });
        assert!(refusals_at(stand, |r| r.contains(&a) && r.contains(&b)));
        // Memory given over the second only.
        if keep_refusals() {
            refusals_given((base + 102) * PAGE, PAGE);
            assert!(refusals_at(stand, |r| r.contains(&a) && !r.contains(&b)));
        }
        // Another stand: all are asked again.
        assert!(refusals_at(stand + 1, |r| r.is_empty()));
    }

    #[test]
    fn near_bits_cover_every_mib_or_all_for_huge_ranges() {
        let mut n = 0;
        near_bits(0, 3 << 20, |_, _| {
            n += 1;
            true
        });
        assert_eq!(n, 3);
        let mut words = 0;
        near_bits(0, 9000usize << 20, |_, bit| {
            assert_eq!(bit, u64::MAX);
            words += 1;
            true
        });
        assert_eq!(words, NEAR.len());
    }
}

#[cfg(test)]
mod parts_tests {
    use super::*;

    #[test]
    fn the_parts_of_a_page_written_since_it_was_taken() {
        let mut j = Journal {
            written: BTreeMap::new(),
            parts: std::collections::HashMap::with_hasher(std::hash::BuildHasherDefault::new()),
            ahead: Vec::new(),
            ahead_asked: 0,
            kept: false,
        };
        assert_eq!(j.parts_since(7, 0), WHOLE);
        assert_eq!(j.note(7, WHOLE, 3), 0);
        // Parts 0 and 5 at 4, part 5 again at 6: at 2 the whole page is due.
        assert_eq!(j.note(7, 0b10_0001, 4), 3);
        assert_eq!(j.note(7, 0b10_0000, 6), 4);
        assert_eq!(j.parts_since(7, 2), WHOLE);
        assert_eq!(j.parts_since(7, 3), 0b10_0001);
        assert_eq!(j.parts_since(7, 4), 0b10_0000);
        assert_eq!(j.parts_since(7, 5), 0b10_0000);
        assert_eq!(j.parts_since(7, 6), 0);
        // Written whole: all of it, whoever took it before.
        assert_eq!(j.note(7, WHOLE, 8), 6);
        assert_eq!(j.parts_since(7, 7), WHOLE);
        // A page never written before: what was not named was never written.
        assert_eq!(j.note(9, 0b100, 9), 0);
        assert_eq!(j.parts_since(9, 5), 0b100);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows_sys::Win32::System::Memory::{
        MEM_COMMIT, MEM_RELEASE, MEM_RESERVE, PAGE_READWRITE, VirtualAlloc, VirtualFree,
    };
    const MEM_WRITE_WATCH: u32 = 0x20_0000;

    /// The journal, the views and the guards are the process's: these tests
    /// run one at a time (in parallel, `unmapped_blocks_are_reported_once_until_mapped`,
    /// `the_one_asking_holds_everything_once` and
    /// `what_the_kernel_writes_through_is_not_guarded_for_another_view` failed
    /// now and then; beta13 H4).
    fn serial() -> super::TestSerial {
        super::test_serial()
    }

    /// From foxhound 1af17ab: an asking begun on the thread kept for it is
    /// made when it has been waited for, and a range it did not hold is asked
    /// for afterwards.
    #[test]
    fn an_asking_begun_first_is_made_and_more_is_asked_for() {
        let _serial = serial();
        let fresh = || {
            // SAFETY: a fresh write-watched allocation, freed at the end.
            let p = unsafe {
                VirtualAlloc(
                    std::ptr::null(),
                    4 * PAGE,
                    MEM_RESERVE | MEM_COMMIT | MEM_WRITE_WATCH,
                    PAGE_READWRITE,
                )
            } as usize;
            assert_ne!(p, 0);
            p
        };
        let (p, q) = (fresh(), fresh());
        // SAFETY: committed pages of ours.
        unsafe { ((p + PAGE) as *mut u8).write_volatile(1) };
        ask_first(vec![(p, p + 4 * PAGE)]).wait();
        assert!(
            journal().written.contains_key(&(p / PAGE + 1)),
            "the first asking did not note the page written"
        );
        // SAFETY: committed pages of ours.
        unsafe { ((q + 2 * PAGE) as *mut u8).write_volatile(1) };
        assert!(
            ask_more(&[(p, p + 4 * PAGE), (q, q + 4 * PAGE)]),
            "a range nobody held was not asked about"
        );
        assert!(
            journal().written.contains_key(&(q / PAGE + 2)),
            "the asking for more did not note the page written"
        );
        ask_once_end();
        // An empty asking is waited for like any other.
        ask_first(Vec::new()).wait();
        ask_once_end();
        // SAFETY: our allocations.
        unsafe {
            VirtualFree(p as *mut _, 0, MEM_RELEASE);
            VirtualFree(q as *mut _, 0, MEM_RELEASE);
        }
    }

    #[test]
    fn ask_priority_parses_numbers_ab_and_unset() {
        assert_eq!(parse_ask_priority(None), Some(2));
        assert_eq!(parse_ask_priority(Some("ab")), None);
        assert_eq!(parse_ask_priority(Some(" -1 ")), Some(-1));
        assert_eq!(parse_ask_priority(Some("9")), Some(2));
        assert_eq!(parse_ask_priority(Some("x")), Some(2));
    }

    #[test]
    fn written_pages_are_reported_to_every_asker() {
        let _serial = serial();
        // SAFETY: a fresh write-watched allocation, freed at the end.
        let p = unsafe {
            VirtualAlloc(
                std::ptr::null(),
                4 * PAGE,
                MEM_RESERVE | MEM_COMMIT | MEM_WRITE_WATCH,
                PAGE_READWRITE,
            )
        } as usize;
        assert_ne!(p, 0);
        let (start, end) = (p, p + 4 * PAGE);
        // The journal may hold pages of another test's memory that was here.
        let (none, before) = writes(start, end, false).expect("watched");
        assert!(before.iter().all(|&(_, w)| w < none), "{before:?}");
        // SAFETY: committed pages of ours.
        unsafe { ((p + PAGE + 8) as *mut u8).write(1) };
        let (now, after) = writes(start, end, false).expect("watched");
        let new = |w: Vec<(usize, u64)>| w.into_iter().filter(|w| w.1 > none).collect::<Vec<_>>();
        assert_eq!(new(after), [(p / PAGE + 1, now)]);
        // Another asker after the kernel's bit was cleared still sees it.
        let (later, again) = writes(p + PAGE, p + 2 * PAGE, false).expect("watched");
        assert!(later > now);
        assert_eq!(new(again), [(p / PAGE + 1, now)]);
        let mut plain = vec![0u8; PAGE];
        assert!(
            writes(
                plain.as_mut_ptr() as usize,
                plain.as_ptr() as usize + PAGE,
                true
            )
            .is_none()
        );
        // SAFETY: our allocation.
        unsafe { VirtualFree(p as *mut _, 0, MEM_RELEASE) };
    }

    /// A kernel read into a guarded view block fails; opened first, it
    /// lands and the block counts as written.
    #[test]
    fn kernel_reads_into_guarded_blocks_after_opening() {
        let _serial = serial();
        use std::io::{Read, Seek, Write};
        use windows_sys::Win32::System::Memory::{
            CreateFileMappingW, FILE_MAP_WRITE, MapViewOfFile, UnmapViewOfFile,
        };
        // SAFETY: a pagefile section of two blocks, mapped read-write.
        let view = unsafe {
            let section = CreateFileMappingW(
                -1isize as _,
                std::ptr::null(),
                PAGE_READWRITE,
                0,
                (2 * BLOCK) as u32,
                std::ptr::null(),
            );
            assert!(!section.is_null());
            MapViewOfFile(section, FILE_MAP_WRITE, 0, 0, 2 * BLOCK).Value as usize
        };
        assert_ne!(view, 0);
        assert!(guard(view, view + 2 * BLOCK).is_some()); // now read-only
        let mut file = tempfile::tempfile().unwrap();
        file.write_all(b"from the disk").unwrap();
        // `ReadFile` inside: the kernel writes the view.
        let read = |file: &mut std::fs::File| {
            file.rewind().unwrap();
            // SAFETY: 13 bytes of our view, nothing else refers to them.
            let into = unsafe { std::slice::from_raw_parts_mut((view + 100) as *mut u8, 13) };
            file.read(into).is_ok_and(|n| n == 13)
        };
        assert!(
            !read(&mut file),
            "the kernel does not fault into our handler"
        );
        writing(view + 100, 13);
        assert!(read(&mut file));
        // SAFETY: the bytes just read.
        let landed = unsafe { std::slice::from_raw_parts((view + 100) as *const u8, 13) };
        assert_eq!(landed, b"from the disk");
        assert_eq!(
            guard(view, view + 2 * BLOCK),
            Some((view / PAGE..view / PAGE + 1).collect())
        );
        // Before the view goes, as the runtime does: the address may be
        // another test's the moment it is free.
        title_memory_unmapping(view, 2 * BLOCK);
        // SAFETY: our view.
        unsafe {
            UnmapViewOfFile(
                windows_sys::Win32::System::Memory::MEMORY_MAPPED_VIEW_ADDRESS {
                    Value: view as *mut _,
                },
            )
        };
    }

    /// A placeholder of `blocks` blocks, each its own.
    fn placeholder(blocks: usize) -> usize {
        use windows_sys::Win32::System::Memory::{
            MEM_PRESERVE_PLACEHOLDER, MEM_RESERVE_PLACEHOLDER, PAGE_NOACCESS, VirtualAlloc2,
        };
        use windows_sys::Win32::System::Threading::GetCurrentProcess;
        // SAFETY: a fresh placeholder, split.
        unsafe {
            let p = VirtualAlloc2(
                GetCurrentProcess(),
                std::ptr::null(),
                blocks * BLOCK,
                MEM_RESERVE | MEM_RESERVE_PLACEHOLDER,
                PAGE_NOACCESS,
                std::ptr::null_mut(),
                0,
            ) as usize;
            assert_ne!(p, 0);
            for block in 0..blocks - 1 {
                assert_ne!(
                    VirtualFree(
                        (p + block * BLOCK) as *mut _,
                        BLOCK,
                        MEM_RELEASE | MEM_PRESERVE_PLACEHOLDER
                    ),
                    0
                );
            }
            p
        }
    }

    /// Private memory of `protect` in place of the placeholder of one block.
    fn private_at(at: usize, protect: u32) {
        use windows_sys::Win32::System::Memory::{MEM_REPLACE_PLACEHOLDER, VirtualAlloc2};
        // SAFETY: our placeholder.
        let got = unsafe {
            VirtualAlloc2(
                windows_sys::Win32::System::Threading::GetCurrentProcess(),
                at as *const _,
                BLOCK,
                MEM_RESERVE | MEM_COMMIT | MEM_REPLACE_PLACEHOLDER,
                protect,
                std::ptr::null_mut(),
                0,
            )
        };
        assert_eq!(got as usize, at);
    }

    fn protection(at: usize) -> u32 {
        use windows_sys::Win32::System::Memory::{MEMORY_BASIC_INFORMATION, VirtualQuery};
        // SAFETY: plain data the query fills in.
        unsafe {
            let mut info: MEMORY_BASIC_INFORMATION = std::mem::zeroed();
            VirtualQuery(at as *const _, &mut info, size_of_val(&info));
            info.Protect
        }
    }

    /// A refresh between the opening of a kernel read's destination and the
    /// read itself leaves it open: the read lands, and is seen.
    #[test]
    fn a_refresh_leaves_open_what_the_kernel_is_writing() {
        let _serial = serial();
        use std::io::{Read, Seek, Write};
        use windows_sys::Win32::System::Memory::{
            CreateFileMappingW, FILE_MAP_WRITE, MapViewOfFile, UnmapViewOfFile,
        };
        // SAFETY: a pagefile section of two blocks, mapped read-write.
        let view = unsafe {
            let section = CreateFileMappingW(
                -1isize as _,
                std::ptr::null(),
                PAGE_READWRITE,
                0,
                (2 * BLOCK) as u32,
                std::ptr::null(),
            );
            assert!(!section.is_null());
            MapViewOfFile(section, FILE_MAP_WRITE, 0, 0, 2 * BLOCK)
        };
        let at = view.Value as usize;
        assert_ne!(at, 0);
        let pages = |block: usize| at / PAGE + block..at / PAGE + block + 1;
        assert!(writes(at, at + 2 * BLOCK, true).is_some());
        assert!(published(at, at + 2 * BLOCK) || !light());
        let mut file = tempfile::tempfile().unwrap();
        file.write_all(b"from the disk").unwrap();
        file.rewind().unwrap();
        let writing = kernel_writing(at + 100, 13);
        // The refresh: the block being written is new to it every time, and
        // stays open; the other is as it was.
        for _ in 0..2 {
            assert_eq!(guard(at, at + 2 * BLOCK), Some(pages(0).collect()));
            let (now, found) = writes(at, at + BLOCK, true).expect("a view");
            assert!(found.contains(&(at / PAGE, now)));
            assert!(writable(at) && !writable(at + BLOCK));
            assert!(!published(at, at + BLOCK));
        }
        // SAFETY: 13 bytes of our view, nothing else refers to them.
        let into = unsafe { std::slice::from_raw_parts_mut((at + 100) as *mut u8, 13) };
        assert_eq!(file.read(into).expect("the kernel's write lands"), 13);
        assert_eq!(into, b"from the disk");
        drop(writing);
        // Seen by the next refresh, and guarded again.
        assert_eq!(guard(at, at + 2 * BLOCK), Some(pages(0).collect()));
        assert!(!writable(at));
        assert_eq!(guard(at, at + 2 * BLOCK), Some(Vec::new()));
        title_memory_unmapping(at, 2 * BLOCK);
        // SAFETY: our view.
        unsafe { UnmapViewOfFile(view) };
    }

    /// A hole the kernel is to write is no known hole meanwhile, nor is one
    /// the runtime has begun to change; after that it is again.
    #[test]
    fn what_is_left_alone_is_no_known_hole() {
        let _serial = serial();
        let p = placeholder(3);
        let known = |block: usize| published(p + block * BLOCK, p + (block + 1) * BLOCK);
        let ask = || writes(p, p + 3 * BLOCK, true).expect("as a view");
        ask();
        let holes = known_holes();
        assert!((0..3).all(known) == holes);
        let writing = kernel_writing(p + BLOCK + 5, 100);
        for _ in 0..2 {
            assert!(known(0) == holes && !known(1) && known(2) == holes);
            let (now, written) = ask();
            assert!(written.contains(&(p / PAGE + 1, now)));
            assert!(written.iter().all(|w| w.0 == p / PAGE + 1 || w.1 < now));
        }
        assert!(!guards().held.contains(p / BLOCK + 1));
        drop(writing);
        ask();
        assert!((0..3).all(known) == holes);
        {
            let _changing = title_memory_remapping();
            title_memory_unmapping(p, BLOCK);
            ask();
            assert!(!known(0) && !guards().held.contains(p / BLOCK));
        }
        ask();
        assert!((0..3).all(known) == holes);
        title_memory_freed(p, BLOCK);
        assert!(!known(0) && !guards().held.contains(p / BLOCK));
        title_memory_unmapping(p, 3 * BLOCK);
        // SAFETY: our placeholders.
        unsafe {
            for block in 0..3 {
                VirtualFree((p + block * BLOCK) as *mut _, 0, MEM_RELEASE);
            }
        }
    }

    /// A refresh during a change of mapping guards nothing the runtime has
    /// begun to unmap: no note of it stays behind.
    #[test]
    fn nothing_is_guarded_between_our_forgetting_it_and_its_unmapping() {
        let _serial = serial();
        use windows_sys::Win32::System::Memory::{
            CreateFileMappingW, FILE_MAP_WRITE, MapViewOfFile, UnmapViewOfFile,
        };
        // SAFETY: a pagefile section of a block, mapped read-write.
        let view = unsafe {
            let section = CreateFileMappingW(
                -1isize as _,
                std::ptr::null(),
                PAGE_READWRITE,
                0,
                BLOCK as u32,
                std::ptr::null(),
            );
            assert!(!section.is_null());
            MapViewOfFile(section, FILE_MAP_WRITE, 0, 0, BLOCK)
        };
        let at = view.Value as usize;
        assert_ne!(at, 0);
        assert!(writes(at, at + BLOCK, true).is_some());
        let changing = title_memory_remapping();
        title_memory_unmapping(at, BLOCK);
        assert!(writes(at, at + BLOCK, true).is_some());
        {
            let g = guards();
            assert!(!g.protected.contains(at / BLOCK) && !g.clean.contains(at / BLOCK));
        }
        assert!(!published(at, at + BLOCK));
        // SAFETY: our view.
        unsafe { UnmapViewOfFile(view) };
        drop(changing);
        assert!(!guards().left_alone(at / BLOCK));
    }

    /// Memory at an address where blocks were guarded or absent is not
    /// taken for them: code stays code, private memory is not guarded.
    #[test]
    fn other_memory_at_a_guarded_address_keeps_its_protection() {
        let _serial = serial();
        use windows_sys::Win32::System::Memory::{
            CreateFileMappingW, MEM_PRESERVE_PLACEHOLDER, MEM_REPLACE_PLACEHOLDER, MapViewOfFile3,
            PAGE_EXECUTE_READ, PAGE_EXECUTE_READWRITE, UnmapViewOfFile2,
        };
        use windows_sys::Win32::System::Threading::GetCurrentProcess;
        let p = placeholder(3);
        // SAFETY: a section's block in place of the first placeholder.
        let view = unsafe {
            let section = CreateFileMappingW(
                -1isize as _,
                std::ptr::null(),
                PAGE_READWRITE,
                0,
                BLOCK as u32,
                std::ptr::null(),
            );
            assert!(!section.is_null());
            MapViewOfFile3(
                section,
                GetCurrentProcess(),
                p as *const _,
                0,
                BLOCK,
                MEM_REPLACE_PLACEHOLDER,
                PAGE_READWRITE,
                std::ptr::null_mut(),
                0,
            )
        };
        assert_eq!(view.Value as usize, p);
        // One block guarded, two absent.
        assert_eq!(guard(p, p + 3 * BLOCK).map(|w| w.len()), Some(3));
        // Not told of what comes: the view goes, code is there; and private
        // memory in the holes.
        // SAFETY: our view.
        assert_ne!(
            unsafe { UnmapViewOfFile2(GetCurrentProcess(), view, MEM_PRESERVE_PLACEHOLDER) },
            0
        );
        private_at(p, PAGE_EXECUTE_READ);
        private_at(p + BLOCK, PAGE_READWRITE);
        private_at(p + 2 * BLOCK, PAGE_EXECUTE_READWRITE);
        // (The runtime's allocations it tells of, or the holes stay known.)
        title_memory_allocated(p + BLOCK, 2 * BLOCK);
        let as_made = || {
            assert_eq!(protection(p), PAGE_EXECUTE_READ);
            assert_eq!(protection(p + BLOCK), PAGE_READWRITE);
            assert_eq!(protection(p + 2 * BLOCK), PAGE_EXECUTE_READWRITE);
        };
        let holes = [p / PAGE + 1, p / PAGE + 2];
        for _ in 0..2 {
            let written = guard(p, p + 3 * BLOCK).expect("as a view");
            assert!(
                holes.iter().all(|page| written.contains(page)),
                "copied every time"
            );
            as_made();
            let g = guards();
            assert!(
                holes
                    .iter()
                    .all(|&block| !g.held.contains(block) && !g.absent.contains(block))
            );
        }
        writing(p, BLOCK);
        as_made();
        title_memory_unmapping(p, 3 * BLOCK);
        // SAFETY: our allocations.
        unsafe {
            for block in 0..3 {
                VirtualFree((p + block * BLOCK) as *mut _, 0, MEM_RELEASE);
            }
        }
    }

    /// Memory the title frees leaves no note of its blocks, whether it names
    /// its length or the allocation.
    #[test]
    fn freed_memory_leaves_no_notes() {
        let _serial = serial();
        let p = placeholder(3);
        let noted = |block: usize| {
            let g = guards();
            let block = p / BLOCK + block;
            g.protected.contains(block) || g.clean.contains(block) || g.absent.contains(block)
        };
        assert!(guard(p, p + 3 * BLOCK).is_some());
        assert!(noted(0) && noted(1) && noted(2));
        // The middle allocation.
        title_memory_freed(p + BLOCK, 0);
        assert!(noted(0) && !noted(1) && noted(2));
        title_memory_freed(p, BLOCK);
        assert!(!noted(0) && noted(2));
        // Nothing noted there: nothing to do, and nothing beside it.
        title_memory_freed(p + BLOCK, 0);
        assert!(noted(2));
        title_memory_freed(p + 2 * BLOCK, 0);
        assert!(!noted(2));
        // SAFETY: our placeholders.
        unsafe {
            for block in 0..3 {
                VirtualFree((p + block * BLOCK) as *mut _, 0, MEM_RELEASE);
            }
        }
    }

    /// A write between another thread's asking about a range and the second
    /// part of a submission's one asking is later than what that thread
    /// copied.
    #[test]
    fn the_rest_of_the_one_asking_has_a_number_of_its_own() {
        let _serial = serial();
        // SAFETY: a fresh write-watched allocation, freed at the end.
        let p = unsafe {
            VirtualAlloc(
                std::ptr::null(),
                4 * PAGE,
                MEM_RESERVE | MEM_COMMIT | MEM_WRITE_WATCH,
                PAGE_READWRITE,
            )
        } as usize;
        assert_ne!(p, 0);
        // One range: `ask_ahead` leaves it.
        let ranges = [(p, p + 4 * PAGE)];
        ask_ahead(&ranges);
        let (copied, _) = writes(p, p + 4 * PAGE, false).expect("watched");
        // SAFETY: committed pages of ours.
        unsafe { ((p + PAGE) as *mut u8).write_volatile(1) };
        ask_rest(&ranges, false, None);
        let last = journal().written.get(&(p / PAGE + 1)).copied();
        ask_once_end();
        assert!(
            last.is_some_and(|last| last > copied),
            "{last:?} is not after {copied}"
        );
        // SAFETY: our allocation.
        unsafe { VirtualFree(p as *mut _, 0, MEM_RELEASE) };
    }

    /// A submission's one asking holds everything once for both its parts
    /// ([`ask_once`]): it finishes (neither part takes the hold again on
    /// this thread), and the journal answers every range from it, those
    /// asked together and one lying alone, with the pages written before.
    #[test]
    fn the_one_asking_holds_everything_once() {
        let _serial = serial();
        // SAFETY: fresh write-watched allocations, freed at the end.
        let alloc = |pages: usize| unsafe {
            VirtualAlloc(
                std::ptr::null(),
                pages * PAGE,
                MEM_RESERVE | MEM_COMMIT | MEM_WRITE_WATCH,
                PAGE_READWRITE,
            )
        } as usize;
        let (p, q) = (alloc(4), alloc(1));
        assert!(p != 0 && q != 0);
        let ranges = [(p, p + PAGE), (p + 2 * PAGE, p + 3 * PAGE), (q, q + PAGE)];
        for &(start, _) in &ranges {
            // SAFETY: committed pages of ours.
            unsafe { (start as *mut u8).write_volatile(1) };
        }
        let (done, finished) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            ask_once(&ranges);
            let _ = done.send(());
        });
        finished
            .recv_timeout(std::time::Duration::from_secs(10))
            .expect("the one asking finished");
        for &(start, end) in &ranges {
            let (_, written) = asked(start, end).expect("answered from the journal");
            assert!(
                written.iter().any(|&(page, _)| page == start / PAGE),
                "the write at {start:#x} is in the journal"
            );
        }
        ask_once_end();
        // SAFETY: our allocations.
        unsafe {
            VirtualFree(p as *mut _, 0, MEM_RELEASE);
            VirtualFree(q as *mut _, 0, MEM_RELEASE);
        }
    }

    /// The runtime maps a view and then tells us; a copy's refresh on another
    /// thread can guard it in between. Told, it is the title's to write: a
    /// block left read-only and forgotten would be an access violation in
    /// title code.
    #[test]
    fn a_block_guarded_before_we_were_told_of_its_view_can_be_written() {
        let _serial = serial();
        use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
        use windows_sys::Win32::System::Memory::{
            CreateFileMappingW, FILE_MAP_WRITE, MapViewOfFile, UnmapViewOfFile,
        };
        // SAFETY: a pagefile section of two blocks, mapped read-write; the
        // view holds it.
        let view = unsafe {
            let section = CreateFileMappingW(
                INVALID_HANDLE_VALUE,
                std::ptr::null(),
                PAGE_READWRITE,
                0,
                (2 * BLOCK) as u32,
                std::ptr::null(),
            );
            assert!(!section.is_null());
            let view = MapViewOfFile(section, FILE_MAP_WRITE, 0, 0, 2 * BLOCK);
            CloseHandle(section);
            view
        };
        let at = view.Value as usize;
        assert_ne!(at, 0);
        // The refresh, then the runtime's word.
        assert!(guard(at, at + 2 * BLOCK).is_some());
        assert!(!writable(at) && !writable(at + BLOCK));
        title_memory_remapped(at, 2 * BLOCK);
        assert!(writable(at) && writable(at + BLOCK));
        // SAFETY: inside the view; a fault would end the process.
        unsafe { ((at + 8) as *mut u8).write_volatile(1) };
        // Looked at again as new, and guarded again.
        assert_eq!(
            guard(at, at + 2 * BLOCK),
            Some((at / PAGE..at / PAGE + 2).collect())
        );
        assert!(!writable(at));
        title_memory_unmapping(at, 2 * BLOCK);
        // SAFETY: our view.
        unsafe { UnmapViewOfFile(view) };
    }

    #[test]
    fn writes_in_partly_committed_view_blocks_are_reported() {
        let _serial = serial();
        use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
        use windows_sys::Win32::System::Memory::{
            CreateFileMappingW, FILE_MAP_WRITE, MEMORY_MAPPED_VIEW_ADDRESS, MapViewOfFile,
            SEC_RESERVE, UnmapViewOfFile,
        };

        const SIZE: usize = 3 * BLOCK;
        struct View(MEMORY_MAPPED_VIEW_ADDRESS);
        impl Drop for View {
            fn drop(&mut self) {
                title_memory_unmapping(self.0.Value as usize, SIZE);
                // SAFETY: our view is still mapped.
                unsafe { UnmapViewOfFile(self.0) };
            }
        }
        // SAFETY: a new reserved pagefile section. The view holds its own
        // reference after we close the handle, including on assertion failure.
        let view = unsafe {
            let section = CreateFileMappingW(
                INVALID_HANDLE_VALUE,
                std::ptr::null(),
                PAGE_READWRITE | SEC_RESERVE,
                0,
                SIZE as u32,
                std::ptr::null(),
            );
            assert!(!section.is_null());
            let view = MapViewOfFile(section, FILE_MAP_WRITE, 0, 0, SIZE);
            CloseHandle(section);
            assert!(!view.Value.is_null());
            View(view)
        };
        let start = view.0.Value as usize;
        let commit = |at: usize, len| {
            // SAFETY: these pages belong to our reserved view.
            let committed = unsafe { VirtualAlloc(at as _, len, MEM_COMMIT, PAGE_READWRITE) };
            assert_eq!(committed as usize, at);
        };
        let early = start + BLOCK + 3 * KERNEL_PAGE;
        let late = start + 2 * BLOCK + 3 * KERNEL_PAGE;
        commit(start, BLOCK);
        commit(early, KERNEL_PAGE);
        let refresh = || guard(start, start + SIZE).unwrap();
        assert_eq!(refresh(), [start / PAGE, early / PAGE, late / PAGE]);
        // The last block is still entirely reserved.
        assert!(!refresh().contains(&(late / PAGE)));

        commit(late, KERNEL_PAGE); // Ordinary commit, without a runtime mapping notification.
        for at in [early, late] {
            assert!(writable(at));
            // SAFETY: each address is inside its committed read-write page.
            unsafe { (at as *mut u8).write_volatile(1) };
        }
        assert_eq!(refresh(), [early / PAGE, late / PAGE]);
    }

    /// Guarded view memory asked about unguarded is not write-watched: the
    /// answer is `None` (the kernel is not asked); asked guarded, it is
    /// answered as before. (From trustno1-coder/VIctory-NVIDIA #2745.)
    #[test]
    fn guarded_view_memory_asked_unguarded_asks_no_kernel() {
        let _serial = serial();
        use windows_sys::Win32::System::Memory::{
            CreateFileMappingW, FILE_MAP_WRITE, MEMORY_MAPPED_VIEW_ADDRESS, MapViewOfFile,
            UnmapViewOfFile,
        };
        const SIZE: usize = 2 * BLOCK;
        struct View(MEMORY_MAPPED_VIEW_ADDRESS);
        impl Drop for View {
            fn drop(&mut self) {
                title_memory_unmapping(self.0.Value as usize, SIZE);
                // SAFETY: our view is still mapped.
                unsafe { UnmapViewOfFile(self.0) };
            }
        }
        // SAFETY: a new committed pagefile section; the view keeps it after
        // the handle closes.
        let view = unsafe {
            let section = CreateFileMappingW(
                -1isize as _,
                std::ptr::null(),
                PAGE_READWRITE,
                0,
                SIZE as u32,
                std::ptr::null(),
            );
            assert!(!section.is_null());
            let view = MapViewOfFile(section, FILE_MAP_WRITE, 0, 0, SIZE);
            windows_sys::Win32::Foundation::CloseHandle(section);
            assert!(!view.Value.is_null());
            View(view)
        };
        let start = view.0.Value as usize;
        // Taken once: its blocks are read-only by our hand from here on.
        assert!(writes(start, start + SIZE, true).is_some());
        assert!(guarded(start, start + SIZE));
        assert!(
            writes(start, start + SIZE, false).is_none(),
            "not write-watched"
        );
        assert!(
            writes(start, start + SIZE, true).is_some(),
            "guarded, as before"
        );
        drop(view);
    }

    /// A range of view memory whose first block is not mapped is a view
    /// all the same: its blocks are reported once, then the ones written
    /// or mapped since.
    #[test]
    fn a_range_that_begins_in_an_unmapped_block_is_guarded() {
        let _serial = serial();
        use windows_sys::Win32::System::Memory::{
            CreateFileMappingW, MEM_PRESERVE_PLACEHOLDER, MEM_REPLACE_PLACEHOLDER,
            MEM_RESERVE_PLACEHOLDER, MapViewOfFile3, PAGE_NOACCESS, UnmapViewOfFile2,
            VirtualAlloc2,
        };
        use windows_sys::Win32::System::Threading::GetCurrentProcess;
        // SAFETY: a fresh placeholder of three blocks and a pagefile
        // section of three; the middle block is mapped first.
        let (p, section) = unsafe {
            let p = VirtualAlloc2(
                GetCurrentProcess(),
                std::ptr::null(),
                3 * BLOCK,
                MEM_RESERVE | MEM_RESERVE_PLACEHOLDER,
                PAGE_NOACCESS,
                std::ptr::null_mut(),
                0,
            ) as usize;
            assert_ne!(p, 0);
            let section = CreateFileMappingW(
                -1isize as _,
                std::ptr::null(),
                PAGE_READWRITE,
                0,
                (3 * BLOCK) as u32,
                std::ptr::null(),
            );
            assert!(!section.is_null());
            (p, section)
        };
        let map = |block: usize| {
            // SAFETY: splits the placeholder at the block and maps the
            // section's block there.
            let view = unsafe {
                VirtualFree(
                    (p + block * BLOCK) as *mut _,
                    BLOCK,
                    MEM_RELEASE | MEM_PRESERVE_PLACEHOLDER,
                );
                MapViewOfFile3(
                    section,
                    GetCurrentProcess(),
                    (p + block * BLOCK) as *const _,
                    (block * BLOCK) as u64,
                    BLOCK,
                    MEM_REPLACE_PLACEHOLDER,
                    PAGE_READWRITE,
                    std::ptr::null_mut(),
                    0,
                )
            };
            assert_eq!(view.Value as usize, p + block * BLOCK);
            view
        };
        let pages = |block: usize| (p + block * BLOCK) / PAGE..(p + (block + 1) * BLOCK) / PAGE;
        let all: Vec<usize> = (0..3).flat_map(pages).collect();
        // Nothing mapped at all: a view with every block absent.
        assert!(is_view(p, p + 3 * BLOCK));
        let middle = map(1);
        title_memory_remapped(p + BLOCK, BLOCK);
        // The range begins in the placeholder, its middle block is a view.
        assert!(is_view(p, p + 3 * BLOCK));
        assert_eq!(guard(p, p + 3 * BLOCK), Some(all));
        assert_eq!(
            guard(p, p + 3 * BLOCK),
            Some(Vec::new()),
            "nothing written since"
        );
        // SAFETY: inside the mapped middle block.
        unsafe { ((p + BLOCK + 8) as *mut u8).write_volatile(1) };
        assert_eq!(guard(p, p + 3 * BLOCK), Some(pages(1).collect()));
        let first = map(0);
        title_memory_remapped(p, BLOCK);
        assert_eq!(guard(p, p + 3 * BLOCK), Some(pages(0).collect()));
        assert_eq!(guard(p, p + 3 * BLOCK), Some(Vec::new()));
        // Memory of ours that is no view stays none.
        let mut local = [0u8; 16];
        let at = local.as_mut_ptr() as usize;
        assert!(!is_view(at, at + local.len()));
        title_memory_unmapping(p, 3 * BLOCK);
        // SAFETY: our views and placeholder.
        unsafe {
            UnmapViewOfFile2(GetCurrentProcess(), first, MEM_PRESERVE_PLACEHOLDER);
            UnmapViewOfFile2(GetCurrentProcess(), middle, MEM_PRESERVE_PLACEHOLDER);
            for block in 0..3 {
                VirtualFree((p + block * BLOCK) as *mut _, 0, MEM_RELEASE);
            }
            windows_sys::Win32::Foundation::CloseHandle(section);
        }
    }

    /// Blocks of a placeholder between views are reported once, then not
    /// again (they cannot be guarded) until the runtime maps them.
    #[test]
    fn unmapped_blocks_are_reported_once_until_mapped() {
        let _serial = serial();
        use windows_sys::Win32::System::Memory::{
            CreateFileMappingW, MEM_PRESERVE_PLACEHOLDER, MEM_REPLACE_PLACEHOLDER,
            MEM_RESERVE_PLACEHOLDER, MapViewOfFile3, PAGE_NOACCESS, UnmapViewOfFile2,
            VirtualAlloc2,
        };
        use windows_sys::Win32::System::Threading::GetCurrentProcess;
        // SAFETY: a fresh placeholder of three blocks and a pagefile
        // section of two; block 0 shows the section's first block, as the
        // runtime maps physical pages.
        let (p, section) = unsafe {
            let p = VirtualAlloc2(
                GetCurrentProcess(),
                std::ptr::null(),
                3 * BLOCK,
                MEM_RESERVE | MEM_RESERVE_PLACEHOLDER,
                PAGE_NOACCESS,
                std::ptr::null_mut(),
                0,
            ) as usize;
            assert_ne!(p, 0);
            let section = CreateFileMappingW(
                -1isize as _,
                std::ptr::null(),
                PAGE_READWRITE,
                0,
                (2 * BLOCK) as u32,
                std::ptr::null(),
            );
            assert!(!section.is_null());
            (p, section)
        };
        let map = |block: usize| {
            // SAFETY: splits the placeholder at the block and maps the
            // section's block there.
            let view = unsafe {
                VirtualFree(
                    (p + block * BLOCK) as *mut _,
                    BLOCK,
                    MEM_RELEASE | MEM_PRESERVE_PLACEHOLDER,
                );
                MapViewOfFile3(
                    section,
                    GetCurrentProcess(),
                    (p + block * BLOCK) as *const _,
                    (block * BLOCK) as u64,
                    BLOCK,
                    MEM_REPLACE_PLACEHOLDER,
                    PAGE_READWRITE,
                    std::ptr::null_mut(),
                    0,
                )
            };
            assert_eq!(view.Value as usize, p + block * BLOCK);
            view
        };
        let first = map(0);
        let pages = |block: usize| (p + block * BLOCK) / PAGE..(p + (block + 1) * BLOCK) / PAGE;
        let all: Vec<usize> = (0..3).flat_map(pages).collect();
        assert_eq!(guard(p, p + 3 * BLOCK), Some(all));
        assert_eq!(
            guard(p, p + 3 * BLOCK),
            Some(Vec::new()),
            "nothing written since"
        );
        let second = map(1);
        title_memory_remapped(p + BLOCK, BLOCK);
        assert_eq!(guard(p, p + 3 * BLOCK), Some(pages(1).collect()));
        assert_eq!(guard(p, p + 3 * BLOCK), Some(Vec::new()));
        title_memory_unmapping(p, 3 * BLOCK);
        // SAFETY: our views and placeholder.
        unsafe {
            UnmapViewOfFile2(GetCurrentProcess(), first, MEM_PRESERVE_PLACEHOLDER);
            UnmapViewOfFile2(GetCurrentProcess(), second, MEM_PRESERVE_PLACEHOLDER);
            for block in 0..3 {
                VirtualFree((p + block * BLOCK) as *mut _, 0, MEM_RELEASE);
            }
            windows_sys::Win32::Foundation::CloseHandle(section);
        }
    }

    /// A pagefile section mapped twice: two views of the same physical
    /// pages, the second left for the test; the section handle, the two
    /// addresses.
    fn two_views(bytes: usize) -> (usize, usize, usize) {
        use windows_sys::Win32::Foundation::INVALID_HANDLE_VALUE;
        use windows_sys::Win32::System::Memory::{
            CreateFileMappingW, FILE_MAP_WRITE, MapViewOfFile,
        };
        // SAFETY: a fresh pagefile section, mapped twice; the views keep
        // the section alive and the handle is closed by the caller.
        unsafe {
            let section = CreateFileMappingW(
                INVALID_HANDLE_VALUE,
                std::ptr::null(),
                PAGE_READWRITE,
                0,
                bytes as u32,
                std::ptr::null(),
            );
            assert!(!section.is_null());
            let one = MapViewOfFile(section, FILE_MAP_WRITE, 0, 0, bytes).Value as usize;
            let two = MapViewOfFile(section, FILE_MAP_WRITE, 0, 0, bytes).Value as usize;
            assert_ne!(one, 0);
            assert_ne!(two, 0);
            crate::inplace::title_memory_view(one, bytes, section as usize, 0);
            crate::inplace::title_memory_view(two, bytes, section as usize, 0);
            (section as usize, one, two)
        }
    }

    /// The section of [`two_views`] is closed and its views unmapped; the
    /// guard is told they are gone first.
    fn drop_views(section: usize, views: &[usize], bytes: usize) {
        use windows_sys::Win32::Foundation::CloseHandle;
        use windows_sys::Win32::System::Memory::{MEMORY_MAPPED_VIEW_ADDRESS, UnmapViewOfFile};
        for &view in views {
            title_memory_remapped(view, bytes);
            // SAFETY: a view of the section mapped by `two_views`.
            unsafe {
                UnmapViewOfFile(MEMORY_MAPPED_VIEW_ADDRESS {
                    Value: view as *mut _,
                })
            };
        }
        // SAFETY: the section's last reference.
        unsafe { CloseHandle(section as *mut std::ffi::c_void) };
    }

    /// The title wrote the pages of a guarded texture through another view
    /// of them: the fault at that view is the guard's to see, and the
    /// guarded view's next check reports the pages written.
    #[test]
    fn a_write_through_another_view_is_reported_at_the_guarded_one() {
        let _serial = serial();
        const SIZE: usize = 2 * BLOCK;
        let (section, guarded, other) = two_views(SIZE);
        let pages = |block: usize| (guarded + block * BLOCK) / PAGE;
        // The first check takes it in (and every view of its pages).
        assert_eq!(
            guard(guarded, guarded + SIZE),
            Some(vec![pages(0), pages(1)])
        );
        assert_eq!(
            guard(guarded, guarded + SIZE),
            Some(Vec::new()),
            "nothing written yet"
        );
        // Writing through the other view faults into the handler, which
        // opens that view and the guarded one: the next check sees it.
        // SAFETY: the second view, read-write once the handler has opened it.
        unsafe { ((other + BLOCK + 8) as *mut u8).write(1) };
        assert_eq!(guard(guarded, guarded + SIZE), Some(vec![pages(1)]));
        assert_eq!(guard(guarded, guarded + SIZE), Some(Vec::new()));
        drop_views(section, &[guarded, other], SIZE);
    }

    /// A view of guarded pages is mapped anew: it is writable, so the
    /// guarded view checks its pages again (and guards the new view).
    #[test]
    fn a_view_mapped_beside_a_guarded_one_makes_it_check_again() {
        let _serial = serial();
        const SIZE: usize = 2 * BLOCK;
        let (section, guarded, other) = two_views(SIZE);
        let pages = |block: usize| (guarded + block * BLOCK) / PAGE;
        assert_eq!(
            guard(guarded, guarded + SIZE),
            Some(vec![pages(0), pages(1)])
        );
        assert_eq!(
            guard(guarded, guarded + SIZE),
            Some(Vec::new()),
            "nothing written yet"
        );
        title_memory_remapped(other, SIZE);
        crate::inplace::title_memory_view(other, SIZE, section, 0);
        assert_eq!(
            guard(guarded, guarded + SIZE),
            Some(vec![pages(0), pages(1)])
        );
        assert_eq!(guard(guarded, guarded + SIZE), Some(Vec::new()));
        drop_views(section, &[guarded, other], SIZE);
    }

    use super::test_books::{IN_BOOKS, books};

    /// A view the runtime keeps in its books alone (`VICTORY_SOFT_VIEWS`): a
    /// placeholder to the host. It is guarded in the books, on its own and
    /// as another view of a guarded page, so that both it and that view come
    /// clean; a write told of at it, or through the other view, is reported
    /// at both; and made a view of the host's, it and the other view count
    /// as written, and it is guarded as any view from then on.
    #[test]
    fn a_view_in_the_books_alone_is_guarded_there() {
        let _serial = serial();
        use windows_sys::Win32::System::Memory::{
            CreateFileMappingW, FILE_MAP_WRITE, MEM_REPLACE_PLACEHOLDER, MEM_RESERVE_PLACEHOLDER,
            MEMORY_MAPPED_VIEW_ADDRESS, MapViewOfFile, MapViewOfFile3, PAGE_NOACCESS,
            UnmapViewOfFile, VirtualAlloc2,
        };
        use windows_sys::Win32::System::Threading::GetCurrentProcess;
        const SIZE: usize = 2 * BLOCK;
        books();
        // SAFETY: a fresh placeholder of two blocks, and a pagefile section
        // of two with one view of the host's.
        let (soft, section, real) = unsafe {
            let soft = VirtualAlloc2(
                GetCurrentProcess(),
                std::ptr::null(),
                SIZE,
                MEM_RESERVE | MEM_RESERVE_PLACEHOLDER,
                PAGE_NOACCESS,
                std::ptr::null_mut(),
                0,
            ) as usize;
            assert_ne!(soft, 0);
            let section = CreateFileMappingW(
                -1isize as _,
                std::ptr::null(),
                PAGE_READWRITE,
                0,
                SIZE as u32,
                std::ptr::null(),
            );
            assert!(!section.is_null());
            let real = MapViewOfFile(section, FILE_MAP_WRITE, 0, 0, SIZE).Value as usize;
            assert_ne!(real, 0);
            (soft, section, real)
        };
        // As the runtime tells of them: the one in the books first known as
        // such, then told of as mapped.
        IN_BOOKS.lock().unwrap().push((soft, SIZE, 0));
        title_memory_remapped(soft, SIZE);
        crate::inplace::title_memory_view(soft, SIZE, section as usize, 0);
        title_memory_remapped(real, SIZE);
        crate::inplace::title_memory_view(real, SIZE, section as usize, 0);
        let blocks = |at: usize| vec![at / BLOCK, at / BLOCK + 1];
        let block = |at: usize, k: usize| vec![at / BLOCK + k];
        let none = Some(Vec::new());
        // Guarded in the books: told once, then clean, with the host never
        // asked to protect the placeholder (which it refuses).
        assert_eq!(guard(soft, soft + SIZE), Some(blocks(soft)));
        assert_eq!(guard(soft, soft + SIZE), none);
        assert!(
            guards()
                .absent
                .range(soft / BLOCK..soft / BLOCK + 2)
                .next()
                .is_none(),
            "there, as far as the title goes"
        );
        // The view of the host's comes clean beside it.
        assert_eq!(guard(real, real + SIZE), Some(blocks(real)));
        assert_eq!(guard(real, real + SIZE), none);
        assert_eq!(guard(soft, soft + SIZE), none);
        assert!(!writable(real));
        // A write through the view of the host's: reported at both.
        // SAFETY: the view, read-write once the handler has opened it.
        unsafe { ((real + BLOCK + 8) as *mut u8).write_volatile(1) };
        assert_eq!(guard(soft, soft + SIZE), Some(block(soft, 1)));
        assert_eq!(guard(real, real + SIZE), Some(block(real, 1)));
        assert_eq!(guard(soft, soft + SIZE), none);
        assert_eq!(guard(real, real + SIZE), none);
        // A write the runtime tells of at the view in its books (bytes
        // DirectStorage put into the pages): reported at both.
        writing(soft, BLOCK);
        assert_eq!(guard(real, real + SIZE), Some(block(real, 0)));
        assert_eq!(guard(soft, soft + SIZE), Some(block(soft, 0)));
        assert_eq!(guard(real, real + SIZE), none);
        assert_eq!(guard(soft, soft + SIZE), none);
        // The title's CPU touched it: the runtime maps it, read-write, and
        // tells. Both views count as written, whatever was written.
        // SAFETY: the placeholder takes a view of the section.
        let view = unsafe {
            MapViewOfFile3(
                section,
                GetCurrentProcess(),
                soft as *const _,
                0,
                SIZE,
                MEM_REPLACE_PLACEHOLDER,
                PAGE_READWRITE,
                std::ptr::null_mut(),
                0,
            )
        };
        assert_eq!(view.Value as usize, soft);
        IN_BOOKS.lock().unwrap().retain(|view| view.0 != soft);
        title_memory_made_real(soft, SIZE);
        assert!(writable(soft));
        assert_eq!(guard(real, real + SIZE), Some(blocks(real)));
        assert_eq!(guard(soft, soft + SIZE), Some(blocks(soft)));
        assert_eq!(guard(real, real + SIZE), none);
        // A view as any other now: read-only by our hand, and a write
        // through it faults and is reported at both.
        assert!(!writable(soft));
        // SAFETY: the view, read-write once the handler has opened it.
        unsafe { ((soft + 8) as *mut u8).write_volatile(2) };
        assert_eq!(guard(real, real + SIZE), Some(block(real, 0)));
        assert_eq!(guard(soft, soft + SIZE), Some(block(soft, 0)));
        // SAFETY: the bytes went into the section's page.
        assert_eq!(unsafe { ((real + 8) as *const u8).read_volatile() }, 2);
        for at in [soft, real] {
            title_memory_remapped(at, SIZE);
            // SAFETY: our views.
            unsafe {
                UnmapViewOfFile(MEMORY_MAPPED_VIEW_ADDRESS {
                    Value: at as *mut _,
                })
            };
        }
        // SAFETY: the section's last reference.
        unsafe { windows_sys::Win32::Foundation::CloseHandle(section) };
    }

    /// A write of the runtime's own, told at one view of the pages
    /// (`writing`): the other views' next checks report the pages written.
    #[test]
    fn a_write_told_at_one_view_is_reported_at_the_others() {
        let _serial = serial();
        const SIZE: usize = 2 * BLOCK;
        let (section, guarded, other) = two_views(SIZE);
        let pages = |block: usize| (guarded + block * BLOCK) / PAGE;
        assert_eq!(
            guard(guarded, guarded + SIZE),
            Some(vec![pages(0), pages(1)])
        );
        assert_eq!(
            guard(guarded, guarded + SIZE),
            Some(Vec::new()),
            "nothing written yet"
        );
        writing(other + BLOCK, BLOCK);
        assert_eq!(guard(guarded, guarded + SIZE), Some(vec![pages(1)]));
        assert_eq!(guard(guarded, guarded + SIZE), Some(Vec::new()));
        // Half a page and the next: both blocks, not just the first's.
        writing(other + BLOCK / 2, BLOCK);
        assert_eq!(
            guard(guarded, guarded + SIZE),
            Some(vec![pages(0), pages(1)])
        );
        drop_views(section, &[guarded, other], SIZE);
    }

    /// Both views of the pages are checked, each for a copy of its own
    /// (the title shows one physical page at several addresses, and each
    /// address has its host copy): a write through either is reported at
    /// both, whichever is checked first. Guarding the pages for the first
    /// view's check must not note the second view clean, or its copy would
    /// keep the bytes from before the write.
    #[test]
    fn a_write_is_reported_at_every_checked_view() {
        let _serial = serial();
        const SIZE: usize = 2 * BLOCK;
        let (section, one, two) = two_views(SIZE);
        let pages = |view: usize, block: usize| (view + block * BLOCK) / PAGE;
        assert_eq!(
            guard(one, one + SIZE),
            Some(vec![pages(one, 0), pages(one, 1)])
        );
        assert_eq!(
            guard(two, two + SIZE),
            Some(vec![pages(two, 0), pages(two, 1)]),
            "the second view's first check"
        );
        assert_eq!(
            guard(one, one + SIZE),
            Some(Vec::new()),
            "nothing written yet"
        );
        assert_eq!(
            guard(two, two + SIZE),
            Some(Vec::new()),
            "nothing written yet"
        );
        // SAFETY: the second view, read-write once the handler has opened it.
        unsafe { ((two + BLOCK + 8) as *mut u8).write(1) };
        assert_eq!(guard(one, one + SIZE), Some(vec![pages(one, 1)]));
        assert_eq!(
            guard(two, two + SIZE),
            Some(vec![pages(two, 1)]),
            "written through this view, checked second"
        );
        // SAFETY: the first view, as above.
        unsafe { ((one + 8) as *mut u8).write(1) };
        assert_eq!(guard(two, two + SIZE), Some(vec![pages(two, 0)]));
        assert_eq!(
            guard(one, one + SIZE),
            Some(vec![pages(one, 0)]),
            "written through this view, checked second"
        );
        assert_eq!(guard(one, one + SIZE), Some(Vec::new()));
        assert_eq!(guard(two, two + SIZE), Some(Vec::new()));
        drop_views(section, &[one, two], SIZE);
    }

    /// A write opens the view it goes through and no other: the others stay
    /// read-only, are told as written, and take writes of their own.
    #[test]
    fn a_write_opens_the_view_it_goes_through() {
        let _serial = serial();
        let (section, one, two) = two_views(BLOCK);
        let page = |view: usize| view / PAGE;
        for view in [one, two] {
            assert_eq!(guard(view, view + BLOCK), Some(vec![page(view)]));
        }
        // SAFETY (all): a view, opened by the handler.
        unsafe { ((two + 8) as *mut u8).write(1) };
        assert!(writable(two) && !writable(one));
        unsafe { ((one + 8) as *mut u8).write(1) };
        assert!(writable(two) && writable(one));
        assert_eq!(guard(one, one + BLOCK), Some(vec![page(one)]));
        assert_eq!(guard(two, two + BLOCK), Some(vec![page(two)]));
        // Written at the view that was left as it was, after the other.
        unsafe { ((two + 8) as *mut u8).write(1) };
        assert_eq!(
            guard(one, one + BLOCK),
            Some(vec![page(one)]),
            "not clean, though never opened"
        );
        assert!(!writable(two) && !writable(one));
        assert_eq!(guard(two, two + BLOCK), Some(vec![page(two)]));
        assert_eq!(guard(one, one + BLOCK), Some(Vec::new()));
        // Of a page that was told at one view, a kernel write to the other
        // finds it open.
        unsafe { ((two + 8) as *mut u8).write(1) };
        assert!(!writable(one));
        writing(one, 8);
        assert!(writable(one));
        drop_views(section, &[one, two], BLOCK);
    }

    /// A block the title has just written is not made read-only, and is told
    /// as written at each asking, at every view of it, until it has rested.
    #[test]
    fn a_block_just_written_rests() {
        let _serial = serial();
        let (section, one, two) = two_views(BLOCK);
        let page = one / PAGE;
        let rests = |rests: bool| {
            REST_IN_TEST.set(std::time::Duration::from_secs(if rests { 3600 } else { 0 }))
        };
        assert_eq!(guard(one, one + BLOCK), Some(vec![page]));
        assert_eq!(guard(one, one + BLOCK), Some(Vec::new()));
        rests(true);
        assert_eq!(
            guard(one, one + BLOCK),
            Some(Vec::new()),
            "nothing written: as it was"
        );
        // SAFETY (all): a view, opened by the handler.
        unsafe { ((two + 8) as *mut u8).write(1) };
        for _ in 0..3 {
            assert_eq!(guard(one, one + BLOCK), Some(vec![page]));
            assert!(writable(two), "no fault for the next write");
            assert!(
                writes(two, two + BLOCK, true).is_some()
                    && !published(two, two + BLOCK)
                    && !published(one, one + BLOCK)
            );
            unsafe { ((two + 8) as *mut u8).write(1) };
        }
        rests(false);
        assert_eq!(guard(one, one + BLOCK), Some(vec![page]));
        assert!(!writable(two) && !writable(one));
        assert_eq!(guard(one, one + BLOCK), Some(Vec::new()));
        drop_views(section, &[one, two], BLOCK);
    }

    /// A block written again soon after it rested ([`hot`]) rests longer: no
    /// fault for its writes meanwhile, told as written at each asking, at
    /// every view, and guarded again when that is over.
    #[test]
    fn a_block_written_again_and_again_rests_longer() {
        let _serial = serial();
        const KEEP: std::time::Duration = std::time::Duration::from_millis(300);
        let (section, one, two) = two_views(BLOCK);
        let page = |view: usize| view / PAGE;
        HOT_IN_TEST.set(KEEP);
        for view in [one, two, one, two] {
            assert!(writes(view, view + BLOCK, true).is_some());
        }
        assert_eq!(guard(one, one + BLOCK), Some(Vec::new()));
        // (Not opened lately as far as the guards know: another test's
        // memory may have been at the address.)
        guards().opened.remove(&(two / BLOCK));
        // SAFETY (all): a view, opened by the handler.
        unsafe { ((two + 8) as *mut u8).write(1) };
        // The first time: guarded again at the next asking (no rest here).
        assert_eq!(guard(two, two + BLOCK), Some(vec![page(two)]));
        assert!(!writable(two));
        // Written again: it rests.
        unsafe { ((two + 8) as *mut u8).write(2) };
        for _ in 0..3 {
            assert_eq!(guard(two, two + BLOCK), Some(vec![page(two)]));
            assert_eq!(
                guard(one, one + BLOCK),
                Some(vec![page(one)]),
                "the other view is not clean while it rests"
            );
            assert!(
                writable(two) && !writable(one),
                "no fault for the next write"
            );
            unsafe { ((two + 8) as *mut u8).write(3) };
        }
        std::thread::sleep(KEEP + std::time::Duration::from_millis(50));
        HOT_IN_TEST.set(std::time::Duration::ZERO);
        assert_eq!(guard(two, two + BLOCK), Some(vec![page(two)]));
        assert_eq!(guard(one, one + BLOCK), Some(vec![page(one)]));
        assert!(!writable(two) && !writable(one));
        assert_eq!(guard(two, two + BLOCK), Some(Vec::new()));
        assert_eq!(guard(one, one + BLOCK), Some(Vec::new()));
        drop_views(section, &[one, two], BLOCK);
    }

    /// What is put in beside a guard is told at every view, once, and the
    /// block stays read-only; until it has had its share.
    #[test]
    fn what_the_title_puts_in_beside_a_guard_is_told() {
        let _serial = serial();
        let (section, one, two) = two_views(BLOCK);
        crate::title_memory_section(section, BLOCK as u64, true);
        let page = |view: usize| view / PAGE;
        for view in [one, two] {
            assert_eq!(guard(view, view + BLOCK), Some(vec![page(view)]));
        }
        assert!(
            writes(one, one + BLOCK, true).is_some() && writes(two, two + BLOCK, true).is_some()
        );
        put_count(one / BLOCK).store(0, std::sync::atomic::Ordering::Relaxed);
        let put = |byte: u8| loop {
            // SAFETY: a byte of the section's only page.
            let done = put_beside(one / BLOCK, 1, |delta| unsafe {
                ((one + 100).wrapping_add(delta) as *mut u8).write(byte)
            });
            // (Other tests hold changes of mapping.)
            if done != Beside::Cannot {
                return done;
            }
        };
        for round in 1..4 {
            assert_eq!(put(round), Beside::Done);
            // SAFETY: the view the title reads it by.
            assert_eq!(unsafe { ((two + 100) as *const u8).read_volatile() }, round);
            assert!(
                !writable(one)
                    && !writable(two)
                    && !published(one, one + BLOCK)
                    && !published(two, two + BLOCK)
            );
            for view in [two, one] {
                assert_eq!(guard(view, view + BLOCK), Some(vec![page(view)]));
                assert_eq!(guard(view, view + BLOCK), Some(Vec::new()));
            }
        }
        for _ in 0..crate::titlewrite::MOST {
            assert_eq!(put(9), Beside::Done);
        }
        assert_eq!(put(9), Beside::Full);
        // A refresh between gives it its share again.
        assert_eq!(guard(one, one + BLOCK), Some(vec![page(one)]));
        assert_eq!(put(9), Beside::Done);
        // Opened by a fault, it is told by that.
        assert_eq!(guard(one, one + BLOCK), Some(vec![page(one)]));
        // SAFETY: a view, opened by the handler.
        unsafe { ((one + 8) as *mut u8).write(1) };
        assert_eq!(
            put_beside(one / BLOCK, 1, |_| panic!("it is not guarded")),
            Beside::Cannot
        );
        assert_eq!(guard(one, one + BLOCK), Some(vec![page(one)]));
        assert_eq!(guard(one, one + BLOCK), Some(Vec::new()));
        drop_views(section, &[one, two], BLOCK);
        crate::title_memory_section_gone(section);
    }

    /// Stores that fault, and copies, as the title makes them: what is there
    /// after, the block's guard and what the next asking says.
    #[test]
    fn stores_and_copies_of_the_title_leave_the_guard() {
        let _serial = serial();
        use std::sync::atomic::{AtomicU32, Ordering};
        unsafe extern "system-unwind" fn real(to: *mut u8, from: *const u8, n: usize) -> *mut u8 {
            // SAFETY: by the caller.
            unsafe { std::ptr::copy(from, to, n) };
            to
        }
        const SIZE: usize = 2 * BLOCK;
        let (section, one, two) = two_views(SIZE);
        crate::title_memory_section(section, SIZE as u64, true);
        let pages = |view: usize| vec![view / PAGE, view / PAGE + 1];
        assert_eq!(guard(one, one + SIZE), Some(pages(one)));
        assert_eq!(guard(two, two + SIZE), Some(pages(two)));
        let copy = crate::titlewrite::import("memcpy", real as *const () as usize);
        crate::titlewrite::ON_IN_TEST.set(true);
        let copy = if copy == real as *const () as usize {
            crate::titlewrite::copy_for_test(real as *const () as usize)
        } else {
            copy
        };
        // SAFETY: of that signature.
        let copy: unsafe extern "system-unwind" fn(*mut u8, *const u8, usize) -> *mut u8 =
            unsafe { std::mem::transmute(copy) };
        // No change of mapping meanwhile but the other tests' moments of it:
        // a store that meets one opens the block, as before.
        let mut kept = 0;
        let quiet = || {
            while title_memory_reading_now().is_none() {
                std::thread::sleep(std::time::Duration::from_millis(1));
            }
        };
        for round in 1..200u32 {
            quiet();
            // SAFETY (all): words of the view.
            unsafe { ((one + 64) as *mut u32).write_volatile(round) };
            let was = unsafe { AtomicU32::from_ptr((two + 64) as *mut u32) }
                .fetch_sub(1, Ordering::SeqCst);
            assert_eq!(
                (was, unsafe { ((one + 64) as *const u32).read_volatile() }),
                (round, round - 1)
            );
            let bytes = vec![round as u8; 3000 + round as usize];
            // Over the end of the first block.
            assert_eq!(
                unsafe { copy((one + BLOCK - 1000) as *mut u8, bytes.as_ptr(), bytes.len()) }
                    as usize,
                one + BLOCK - 1000
            );
            let there = unsafe {
                std::slice::from_raw_parts((two + BLOCK - 1000) as *const u8, bytes.len())
            };
            assert!(
                there == bytes
                    && unsafe {
                        ((two + BLOCK + 2000 + round as usize) as *const u8).read_volatile()
                    } != round as u8
            );
            kept += usize::from(!writable(one) && !writable(two));
            for view in [one, two] {
                assert_eq!(guard(view, view + SIZE), Some(pages(view)), "round {round}");
                assert_eq!(guard(view, view + SIZE), Some(Vec::new()), "round {round}");
            }
        }
        assert!(
            kept > 10,
            "the guard stayed {kept} times: {:?}",
            crate::titlewrite::DONE
        );
        // What is there already is not written: nothing to tell.
        for k in 0..10 {
            // SAFETY (all): as above.
            unsafe { ((one + 64) as *mut u32).write_volatile(198) };
            let same =
                unsafe { std::slice::from_raw_parts((one + BLOCK - 900) as *const u8, 1500) }
                    .to_vec();
            unsafe { copy((one + BLOCK - 900) as *mut u8, same.as_ptr(), same.len()) };
            assert!(!writable(one) && !writable(two), "{k}");
        }
        assert_eq!(guard(one, one + SIZE), Some(Vec::new()));
        // Many stores to a block: it is opened.
        quiet();
        for k in 0..20 {
            unsafe { ((one + 128 + k * 4) as *mut u32).write_volatile(7) };
        }
        assert!(writable(one));
        crate::titlewrite::ON_IN_TEST.set(false);
        drop_views(section, &[one, two], SIZE);
        crate::title_memory_section_gone(section);
    }

    /// Of a page taken before, what is taken again is the kernel's pages
    /// written since; where they are not known, all of it.
    #[test]
    fn what_is_taken_again_is_what_was_written() {
        let _serial = serial();
        // SAFETY: a fresh write-watched allocation, freed at the end.
        let p = unsafe {
            VirtualAlloc(
                std::ptr::null(),
                4 * PAGE,
                MEM_RESERVE | MEM_COMMIT | MEM_WRITE_WATCH,
                PAGE_READWRITE,
            )
        } as usize;
        assert_ne!(p, 0);
        let write = |at: usize| {
            // SAFETY: committed pages of ours.
            unsafe { ((p + at) as *mut u8).write_volatile(1) }
        };
        let tracked = track(p, 4 * PAGE, false).expect("watched");
        // (Other tests' memory was here.)
        (0..4).for_each(|page| write(page * PAGE + 5));
        assert_eq!(
            tracked.take(p, p + 4 * PAGE),
            [(p, p + 4 * PAGE)],
            "never taken"
        );
        assert!(tracked.take(p, p + 4 * PAGE).is_empty());
        write(PAGE + 5000);
        write(PAGE + 8192);
        write(PAGE + 65535);
        write(2 * PAGE);
        assert_eq!(
            tracked.take(p, p + 4 * PAGE),
            [
                (p + PAGE + 4096, p + PAGE + 3 * 4096),
                (p + 2 * PAGE - 4096, p + 2 * PAGE + 4096)
            ]
        );
        write(2 * PAGE + 70);
        // Two askings' writes are in what is taken after both.
        assert!(writes(p, p + 4 * PAGE, false).is_some());
        write(2 * PAGE + 9000);
        assert_eq!(
            tracked.take(p, p + 4 * PAGE),
            [
                (p + 2 * PAGE, p + 2 * PAGE + 4096),
                (p + 2 * PAGE + 8192, p + 2 * PAGE + 12288)
            ]
        );
        // SAFETY: our allocation.
        unsafe { VirtualFree(p as *mut _, 0, MEM_RELEASE) };
    }

    /// The frames pages were last landed in.
    #[test]
    fn landed_pages_are_known_by_their_frame() {
        let _serial = serial();
        static LANDED: Landed = Landed(
            [const { std::sync::atomic::AtomicPtr::new(std::ptr::null_mut()) }; Landed::PIECES],
        );
        let landed = &LANDED;
        for page in [
            0,
            5,
            Landed::PAGES - 1,
            Landed::PAGES,
            7 * Landed::PAGES + 3,
        ] {
            assert!(!landed.since(page, 0, 100));
            landed.note(page, 100);
            assert!(
                landed.since(page, 100, 100)
                    && landed.since(page, 0, 100)
                    && landed.since(page, 90, 110)
            );
            assert!(!landed.since(page, 101, 110));
            landed.note(page, 0x1_0000_0005);
            assert!(
                landed.since(page, 0x1_0000_0000, 0x1_0000_0007)
                    && !landed.since(page, 0x1_0000_0006, 0x1_0000_0007)
            );
            assert!(!landed.since(page + 1, 0, 0x1_0000_0007));
        }
        landed.note(usize::MAX / 4096, 1);
        assert!(!landed.since(usize::MAX / 4096, 0, 1));
    }

    /// The set of blocks against another of the same.
    #[test]
    fn blocks_are_a_set() {
        let _serial = serial();
        let (mut set, mut other) = (Blocks::new(), BTreeSet::new());
        let mut seed = 1u64;
        let mut next = |n: usize| {
            seed = seed
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            (seed >> 33) as usize % n
        };
        for round in 0..40_000 {
            // About the ends of pieces and words.
            let block = [0, 63, Blocks::IN_PIECE, 3 * Blocks::IN_PIECE - 70][next(4)] + next(140);
            if next(3) == 0 {
                assert_eq!(set.remove(block), other.remove(&block));
            } else {
                assert_eq!(set.insert(block), other.insert(block));
            }
            assert_eq!(set.contains(block), other.contains(&block));
            if round % 64 == 0 {
                let a = [0, 63, Blocks::IN_PIECE, 3 * Blocks::IN_PIECE - 70][next(4)] + next(140);
                let b = a + [next(10), next(300), 2 * Blocks::IN_PIECE + next(100)][next(3)];
                assert!(set.range(a..b).eq(other.range(a..b).copied()), "{a}..{b}");
                assert!(
                    set.range(a..).eq(other.range(a..).copied())
                        && set.range(..).eq(other.iter().copied())
                );
                assert!(set.range(a..=b).eq(other.range(a..=b).copied()));
                assert_eq!(set.len(), other.len());
            }
        }
        assert_eq!(
            set.range(5..usize::MAX).next(),
            other.range(5..).next().copied()
        );
    }

    /// What is known of a block by its bit is so at every view of its page:
    /// the write through one takes the bits of all.
    #[test]
    fn bits_go_at_every_view() {
        let _serial = serial();
        const SIZE: usize = 2 * BLOCK;
        let (section, one, two) = two_views(SIZE);
        let ask = |at: usize| writes(at, at + SIZE, true).expect("a view");
        for at in [one, two, one, two] {
            ask(at);
        }
        assert!(published(one, one + SIZE) && published(two, two + SIZE));
        let (before, _) = ask(two);
        // SAFETY: the first view, opened by the handler.
        unsafe { ((one + BLOCK + 8) as *mut u8).write(1) };
        assert!(
            published(one, one + BLOCK) && published(two, two + BLOCK),
            "the other block is as it was"
        );
        assert!(!published(one + BLOCK, one + SIZE) && !published(two + BLOCK, two + SIZE));
        let told = |at: usize| {
            ask(at)
                .1
                .iter()
                .find(|w| w.0 == (at + BLOCK) / PAGE)
                .map_or(0, |w| w.1)
        };
        assert!(told(two) > before && told(one) > before);
        drop_views(section, &[one, two], SIZE);
    }

    /// While the kernel writes through one view, the same page at another
    /// is told as written at every asking, and the first is not guarded.
    #[test]
    fn what_the_kernel_writes_through_is_not_guarded_for_another_view() {
        let _serial = serial();
        let (section, one, two) = two_views(BLOCK);
        let page = one / PAGE;
        assert_eq!(guard(one, one + BLOCK), Some(vec![page]));
        assert_eq!(guard(one, one + BLOCK), Some(Vec::new()));
        let writing = kernel_writing(two, 100);
        for _ in 0..3 {
            assert_eq!(
                guard(one, one + BLOCK),
                Some(vec![page]),
                "the kernel may be writing it"
            );
            assert!(writable(two));
        }
        assert!(!written_since_taken(one, 8), "by whom is not known");
        drop(writing);
        assert_eq!(guard(one, one + BLOCK), Some(vec![page]));
        assert!(!writable(two));
        assert_eq!(guard(one, one + BLOCK), Some(Vec::new()));
        // SAFETY: opened by the handler.
        unsafe { ((two + 8) as *mut u8).write(1) };
        assert_eq!(guard(one, one + BLOCK), Some(vec![page]));
        drop_views(section, &[one, two], BLOCK);
    }

    /// What shaders wrote, put in past the guards and told at one view, is
    /// told at the others, whose copies have not got it; and so is what we
    /// wrote while a submission's one asking stands.
    #[test]
    fn what_is_put_in_beside_the_guards_is_told_at_every_view() {
        let _serial = serial();
        let (section, one, two) = two_views(BLOCK);
        writes(two, two + BLOCK, true).expect("a view");
        let (before, _) = writes(two, two + BLOCK, true).expect("a view");
        assert!(published(two, two + BLOCK));
        landed_beside(&[one / 4096 + 3], &[(one + 3 * 4096, 16)]);
        let (_, told) = writes(two, two + BLOCK, true).expect("a view");
        assert!(
            told.iter().any(|w| w.0 == two / PAGE && w.1 > before),
            "{told:?} after {before}"
        );
        assert!(landed_lately(two + 3 * 4096, 16, 1) && !landed_lately(two + 4 * 4096, 16, 1));
        drop_views(section, &[one, two], BLOCK);
    }

    /// A view is cut in two by the runtime: until that is done, its pages
    /// count as written wherever else they are shown.
    #[test]
    fn a_view_being_split_leaves_its_pages_unguarded_elsewhere() {
        let _serial = serial();
        const SIZE: usize = 3 * BLOCK;
        let (section, one, two) = two_views(SIZE);
        let pages: Vec<usize> = (0..3).map(|k| one / PAGE + k).collect();
        assert_eq!(guard(one, one + SIZE), Some(pages.clone()));
        assert_eq!(guard(one, one + SIZE), Some(Vec::new()));
        let changing = title_memory_remapping();
        title_memory_splitting(two, SIZE);
        title_memory_unmapping(two, SIZE);
        for _ in 0..2 {
            assert_eq!(
                guard(one, one + SIZE),
                Some(pages.clone()),
                "written through the part that stays"
            );
        }
        // The first and last page stay mapped.
        for k in [0, 2] {
            title_memory_remapped(two + k * BLOCK, BLOCK);
            crate::inplace::title_memory_view(two + k * BLOCK, BLOCK, section, (k * BLOCK) as u64);
        }
        drop(changing);
        assert_eq!(guard(one, one + SIZE), Some(pages));
        assert_eq!(guard(one, one + SIZE), Some(Vec::new()));
        assert!(!writable(two) && writable(two + BLOCK) && !writable(two + 2 * BLOCK));
        drop_views(section, &[one, two], SIZE);
    }

    /// A page shown in more than `MANY_VIEWS` views is guarded at each by
    /// itself: the others stay writable, and nothing looks through them all.
    #[test]
    fn a_page_of_many_views_is_guarded_one_view_at_a_time() {
        let _serial = serial();
        let (section, one, two) = two_views(BLOCK);
        let filler = one + (1 << 45);
        for n in 0..MANY_VIEWS {
            crate::inplace::title_memory_view(filler + n * BLOCK, BLOCK, section, 0);
        }
        assert_eq!(guard(one, one + BLOCK), Some(vec![one / PAGE]));
        assert!(writable(two), "another view of it is left alone");
        // SAFETY: the guarded view, opened by the handler.
        unsafe { ((one + 8) as *mut u8).write(1) };
        assert_eq!(guard(one, one + BLOCK), Some(vec![one / PAGE]));
        title_memory_remapped(filler, MANY_VIEWS * BLOCK);
        drop_views(section, &[one, two], BLOCK);
    }

    /// A write or mapping that runs past the end of the address space (a
    /// title's `fread` with a huge count) covers up to the end; the sum used
    /// to overflow. Up there no test has guarded blocks.
    #[test]
    fn ranges_past_the_address_space_end_do_not_overflow() {
        let _serial = serial();
        let top = usize::MAX - 16;
        writing(top, PAGE);
        title_memory_remapped(top, usize::MAX);
    }

    /// The tests above whose writes fault, with faults that take no lock
    /// (`VICTORY_FAULT_UNLOCKED`): every asking says what it said. (Not
    /// `what_the_kernel_writes_through_is_not_guarded_for_another_view` nor
    /// `a_range_that_begins_in_an_unmapped_block_is_guarded`: run this late,
    /// while the tests of many askers change mappings, their first asking
    /// meets another test's change at an address used again now and then:
    /// 4 and 1 of 100 runs failed so, and with every fault under the lock
    /// 2 and 0.)
    #[test]
    fn faults_that_take_no_lock_tell_the_same() {
        let _serial = serial();
        UNLOCKED_IN_TEST.set(true);
        a_write_through_another_view_is_reported_at_the_guarded_one();
        a_write_is_reported_at_every_checked_view();
        a_write_opens_the_view_it_goes_through();
        a_block_just_written_rests();
        what_the_title_puts_in_beside_a_guard_is_told();
        stores_and_copies_of_the_title_leave_the_guard();
        bits_go_at_every_view();
        a_page_of_many_views_is_guarded_one_view_at_a_time();
        UNLOCKED_IN_TEST.set(false);
    }

    /// A fault that takes no lock opens the view it came through, and tells
    /// the page's other views as written: by their bits at once, and at
    /// every asking until the next holder of the guards' lock has settled
    /// it, which leaves no bit of it behind. Neither view is guarded again
    /// before that.
    #[test]
    fn a_fault_that_takes_no_lock_is_settled_by_the_next_holder() {
        let _serial = serial();
        let (section, one, two) = two_views(BLOCK);
        let block = |view: usize| view / BLOCK;
        for view in [one, two, one, two] {
            assert!(writes(view, view + BLOCK, true).is_some());
        }
        assert!(published(one, one + BLOCK) && published(two, two + BLOCK));
        UNLOCKED_IN_TEST.set(true);
        // SAFETY: a view, opened by the handler.
        unsafe { ((two + 8) as *mut u8).write(1) };
        UNLOCKED_IN_TEST.set(false);
        assert!(writable(two) && !writable(one));
        assert!(!published(one, one + BLOCK) && !published(two, two + BLOCK));
        {
            // Settled by whoever took the lock first: this, or another
            // test's thread.
            let g = guards();
            assert!(
                !unsettled(block(one), block(one) + 1) && !unsettled(block(two), block(two) + 1)
            );
            assert!(
                !g.protected.contains(block(two))
                    && !g.clean.contains(block(two))
                    && !g.clean.contains(block(one))
            );
            assert!(g.protected.contains(block(one)) && !PROTECTED.any(block(two), block(two) + 1));
        }
        assert_eq!(guard(one, one + BLOCK), Some(vec![block(one)]));
        assert_eq!(guard(two, two + BLOCK), Some(vec![block(two)]));
        assert!(!writable(two) && !writable(one));
        assert_eq!(guard(one, one + BLOCK), Some(Vec::new()));
        assert_eq!(guard(two, two + BLOCK), Some(Vec::new()));
        drop_views(section, &[one, two], BLOCK);
    }

    /// What the holders of the lock do with a block a fault is opening
    /// without it, before that is settled: it is told as written and left as
    /// it is, and another view of its page is not counted read-only for it,
    /// nor noted clean or published. Settled, all is as after a fault.
    #[test]
    fn an_unsettled_block_is_told_and_left_alone() {
        let _serial = serial();
        use std::sync::atomic::Ordering::SeqCst;
        let (section, one, two) = two_views(BLOCK);
        let block = |view: usize| view / BLOCK;
        assert_eq!(guard(one, one + BLOCK), Some(vec![block(one)]));
        assert_eq!(guard(two, two + BLOCK), Some(vec![block(two)]));
        // As the fault does it, up to where it changes the protection.
        assert!(!OPENING.swap_on(block(two)));
        for view in [one, two] {
            BESIDE.set(block(view));
            PUBLISHED.clear(block(view));
        }
        TOLD.set(block(one));
        for _ in 0..2 {
            assert_eq!(guard(one, one + BLOCK), Some(vec![block(one)]));
            assert_eq!(guard(two, two + BLOCK), Some(vec![block(two)]));
            assert!(writes(one, one + BLOCK, true).is_some() && !published(one, one + BLOCK));
            assert!(writes(two, two + BLOCK, true).is_some() && !published(two, two + BLOCK));
            assert!(!writable(two) && !writable(one), "nothing changed");
        }
        assert!(
            !protect_alias(&mut guards(), block(two)),
            "being opened: no guard for another view"
        );
        // The rest of the fault: the view is writable, and the next holder of
        // the lock settles it.
        let mut old = 0;
        // SAFETY: a block we made read-only.
        unsafe {
            windows_sys::Win32::System::Memory::VirtualProtect(
                two as *const _,
                BLOCK,
                PAGE_READWRITE,
                &mut old,
            )
        };
        {
            let mut opened = OPENED.lock().unwrap();
            opened.push(Opened {
                block: block(two),
                at: std::time::Instant::now(),
                others: vec![block(one)],
                hot: None,
            });
            TO_SETTLE.store(opened.len(), SeqCst);
        }
        assert_eq!(guard(one, one + BLOCK), Some(vec![block(one)]));
        assert!(!unsettled(block(one), block(one) + 1) && !unsettled(block(two), block(two) + 1));
        assert_eq!(guard(two, two + BLOCK), Some(vec![block(two)]));
        assert!(!writable(two) && !writable(one));
        assert_eq!(guard(one, one + BLOCK), Some(Vec::new()));
        assert_eq!(guard(two, two + BLOCK), Some(Vec::new()));
        drop_views(section, &[one, two], BLOCK);
    }

    /// Threads write the same guarded blocks at once, through both views of
    /// their pages, most with faults that take no lock: one opens a block, the
    /// others go on behind it, and the asking at each view after the writes
    /// tells them.
    #[test]
    fn faults_at_once_on_one_block_all_go_on() {
        let _serial = serial();
        const THREADS: usize = 8;
        const ROUNDS: usize = 100;
        let (section, one, two) = two_views(2 * BLOCK);
        let barrier = std::sync::Barrier::new(THREADS + 1);
        let mut missed = None;
        std::thread::scope(|s| {
            for t in 0..THREADS {
                let barrier = &barrier;
                s.spawn(move || {
                    UNLOCKED_IN_TEST.set(t % 4 != 3);
                    for round in 0..ROUNDS {
                        barrier.wait();
                        let view = if (round + t) % 3 == 0 { two } else { one };
                        // SAFETY: a word of a view, this thread's own.
                        unsafe {
                            ((view + round % 2 * BLOCK + t * 8) as *mut u64)
                                .write_volatile(round as u64)
                        };
                        barrier.wait();
                    }
                });
            }
            let mut last = [[0u64; 2]; 2];
            for round in 0..ROUNDS {
                barrier.wait();
                barrier.wait();
                let k = round % 2;
                for (v, view) in [one, two].into_iter().enumerate() {
                    let (now, written) = writes(view, view + 2 * BLOCK, true).expect("a view");
                    let number = written
                        .iter()
                        .find(|w| w.0 == view / PAGE + k)
                        .map_or(0, |w| w.1);
                    // (Not asserted here: the writers would wait at the
                    // barrier for good.)
                    if number <= last[v][k] && missed.is_none() {
                        missed = Some(format!(
                            "round {round}, view {v}: {number} is not after {}",
                            last[v][k]
                        ));
                    }
                    last[v] = [now; 2];
                }
            }
        });
        assert_eq!(missed, None);
        drop_views(section, &[one, two], 2 * BLOCK);
    }
}

/// Guards by the 4 KiB page ([`guard_pages`]).
#[cfg(test)]
mod guard_pages_tests {
    use super::*;
    use windows_sys::Win32::System::Memory::{
        CreateFileMappingW, FILE_MAP_WRITE, MEMORY_BASIC_INFORMATION, MEMORY_MAPPED_VIEW_ADDRESS,
        MapViewOfFile, PAGE_READONLY, PAGE_READWRITE, UnmapViewOfFile, VirtualQuery,
    };

    /// A pagefile section of `blocks` blocks mapped once, told to the
    /// runtime as title memory: (section, view).
    fn one_view(blocks: usize) -> (usize, usize) {
        // SAFETY: a fresh pagefile section, mapped read-write.
        unsafe {
            let section = CreateFileMappingW(
                -1isize as _,
                std::ptr::null(),
                PAGE_READWRITE,
                0,
                (blocks * BLOCK) as u32,
                std::ptr::null(),
            );
            assert!(!section.is_null());
            let view = MapViewOfFile(section, FILE_MAP_WRITE, 0, 0, blocks * BLOCK).Value as usize;
            assert!(view != 0 && view.is_multiple_of(BLOCK));
            title_memory_remapped(view, blocks * BLOCK);
            crate::inplace::title_memory_view(view, blocks * BLOCK, section as usize, 0);
            // (Another test's whole openings at this address would make
            // its blocks hot.)
            let range = view / BLOCK..view / BLOCK + blocks;
            guards().opened.retain(|block, _| !range.contains(block));
            (section as usize, view)
        }
    }

    /// Gone again, the guards told first.
    fn drop_view(section: usize, view: usize, blocks: usize) {
        {
            let _changing = title_memory_remapping();
            title_memory_unmapping(view, blocks * BLOCK);
            // SAFETY: the view of `one_view`.
            unsafe {
                UnmapViewOfFile(MEMORY_MAPPED_VIEW_ADDRESS {
                    Value: view as *mut _,
                })
            };
        }
        // SAFETY: the section's handle.
        unsafe { windows_sys::Win32::Foundation::CloseHandle(section as *mut _) };
    }

    fn protection(at: usize) -> u32 {
        // SAFETY: plain data the query fills in.
        unsafe {
            let mut info: MEMORY_BASIC_INFORMATION = std::mem::zeroed();
            VirtualQuery(at as *const _, &mut info, size_of_val(&info));
            info.Protect
        }
    }

    /// A write of the title's to 4 KiB page `part` of block `block`.
    fn write(view: usize, block: usize, part: usize, value: u64) {
        let at = view + block * BLOCK + part * KERNEL_PAGE + 16;
        // SAFETY: our view; the guard's fault makes it writable.
        unsafe { (at as *mut u64).write_volatile(value) };
    }

    /// This thread's faults by the page, with `most` pages and `hot`.
    fn by_pages(most: u32, hot: std::time::Duration) {
        PAGES_IN_TEST.set(true);
        PAGES_MOST_IN_TEST.set(most);
        PAGES_HOT_IN_TEST.set(hot);
    }

    fn off() {
        PAGES_IN_TEST.set(false);
        PAGES_MOST_IN_TEST.set(4);
        PAGES_HOT_IN_TEST.set(std::time::Duration::ZERO);
    }

    /// The parts of journal page `page` noted after asking `since`.
    fn parts_since(page: usize, since: u64) -> u16 {
        journal().parts_since(page, since)
    }

    #[test]
    fn pages_most_and_hot_parse_with_their_defaults() {
        assert_eq!(parse_pages_most(None), 4);
        assert_eq!(parse_pages_most(Some(" 8 ")), 8);
        assert_eq!(parse_pages_most(Some("0")), 4);
        assert_eq!(parse_pages_most(Some("16")), 4);
        assert_eq!(parse_pages_most(Some("x")), 4);
        assert_eq!(parse_pages_hot(None), std::time::Duration::from_millis(100));
        assert_eq!(parse_pages_hot(Some("0")), std::time::Duration::ZERO);
        assert_eq!(
            parse_pages_hot(Some("250")),
            std::time::Duration::from_millis(250)
        );
    }

    /// One page written: that page alone is opened, told and taken again;
    /// the block's other pages stay read-only throughout.
    #[test]
    fn a_single_page_write_copies_only_that_page() {
        let _serial = test_serial();
        let (section, view) = one_view(2);
        by_pages(4, std::time::Duration::ZERO);
        let tracked = track(view, 2 * BLOCK, true).expect("a view");
        // First take: everything, and the view is guarded.
        assert_eq!(
            tracked.take(view, view + 2 * BLOCK),
            [(view, view + 2 * BLOCK)]
        );
        assert_eq!(protection(view + 3 * KERNEL_PAGE), PAGE_READONLY);
        write(view, 0, 3, 7);
        assert_eq!(
            protection(view + 3 * KERNEL_PAGE),
            PAGE_READWRITE,
            "the page written is open"
        );
        assert_eq!(
            protection(view + 4 * KERNEL_PAGE),
            PAGE_READONLY,
            "its neighbour is not"
        );
        assert_eq!(
            protection(view + 2 * KERNEL_PAGE),
            PAGE_READONLY,
            "nor the one before"
        );
        assert!(
            !block_published(view / BLOCK),
            "a block with a page open is not known clean"
        );
        // The refresh takes that 4 KiB alone.
        assert_eq!(
            tracked.take(view, view + 2 * BLOCK),
            [(view + 3 * KERNEL_PAGE, view + 4 * KERNEL_PAGE)]
        );
        assert_eq!(
            protection(view + 3 * KERNEL_PAGE),
            PAGE_READONLY,
            "guarded again"
        );
        assert!(
            tracked.take(view, view + 2 * BLOCK).is_empty(),
            "nothing since"
        );
        // SAFETY: our view.
        assert_eq!(
            unsafe { ((view + 3 * KERNEL_PAGE + 16) as *const u64).read_volatile() },
            7
        );
        off();
        drop_view(section, view, 2);
    }

    /// Several pages of one block, and pages of two blocks, between two
    /// askings: all of them told, the rest not.
    #[test]
    fn several_pages_are_all_told() {
        let _serial = test_serial();
        let (section, view) = one_view(2);
        by_pages(4, std::time::Duration::ZERO);
        let (before, _) = writes(view, view + 2 * BLOCK, true).expect("a view");
        write(view, 0, 0, 1);
        write(view, 0, 15, 1);
        write(view, 0, 7, 1);
        write(view, 1, 9, 1);
        let (now, written) = writes(view, view + 2 * BLOCK, true).expect("a view");
        let new: Vec<usize> = written
            .iter()
            .filter(|w| w.1 > before)
            .map(|w| w.0)
            .collect();
        assert_eq!(new, [view / PAGE, view / PAGE + 1]);
        assert_eq!(parts_since(view / PAGE, before), 1 | 1 << 7 | 1 << 15);
        assert_eq!(parts_since(view / PAGE + 1, before), 1 << 9);
        for part in [0, 7, 15] {
            assert_eq!(protection(view + part * KERNEL_PAGE), PAGE_READONLY);
        }
        assert_eq!(protection(view + BLOCK + 9 * KERNEL_PAGE), PAGE_READONLY);
        // Asked again: nothing new.
        let (_, again) = writes(view, view + 2 * BLOCK, true).expect("a view");
        assert!(again.iter().all(|w| w.1 <= now));
        off();
        drop_view(section, view, 2);
    }

    /// Past the page limit the block opens whole and is told whole; while
    /// hot its next fault goes whole at once; once cool, by the page again.
    #[test]
    fn a_busy_block_opens_whole_and_stays_whole_while_hot() {
        let _serial = test_serial();
        let (section, view) = one_view(1);
        by_pages(2, std::time::Duration::from_millis(300));
        let (before, _) = writes(view, view + BLOCK, true).expect("a view");
        write(view, 0, 1, 1);
        write(view, 0, 2, 1);
        assert_eq!(
            protection(view + 5 * KERNEL_PAGE),
            PAGE_READONLY,
            "two pages alone"
        );
        write(view, 0, 5, 1);
        assert_eq!(
            protection(view + 11 * KERNEL_PAGE),
            PAGE_READWRITE,
            "a third opens it whole"
        );
        let (after, _) = writes(view, view + BLOCK, true).expect("a view");
        assert_eq!(parts_since(view / PAGE, before), WHOLE, "told whole");
        assert_eq!(protection(view + 11 * KERNEL_PAGE), PAGE_READONLY);
        // Hot: one write opens it whole.
        write(view, 0, 8, 1);
        assert_eq!(
            protection(view + 12 * KERNEL_PAGE),
            PAGE_READWRITE,
            "hot: whole at once"
        );
        let (cooled, _) = writes(view, view + BLOCK, true).expect("a view");
        assert_eq!(parts_since(view / PAGE, after), WHOLE);
        // Cool again (no hot window): one page.
        PAGES_HOT_IN_TEST.set(std::time::Duration::ZERO);
        write(view, 0, 4, 1);
        assert_eq!(protection(view + 12 * KERNEL_PAGE), PAGE_READONLY);
        writes(view, view + BLOCK, true).expect("a view");
        assert_eq!(parts_since(view / PAGE, cooled), 1 << 4);
        off();
        drop_view(section, view, 1);
    }

    /// Opened, told, guarded again, many times over: each round tells the
    /// one page written that round.
    #[test]
    fn pages_are_guarded_again_after_each_asking() {
        let _serial = test_serial();
        let (section, view) = one_view(1);
        by_pages(4, std::time::Duration::ZERO);
        let (mut last, _) = writes(view, view + BLOCK, true).expect("a view");
        for round in 0..48usize {
            let part = round * 7 % PARTS;
            write(view, 0, part, round as u64);
            let (now, _) = writes(view, view + BLOCK, true).expect("a view");
            assert_eq!(parts_since(view / PAGE, last), 1 << part, "round {round}");
            assert_eq!(
                protection(view + part * KERNEL_PAGE),
                PAGE_READONLY,
                "round {round}"
            );
            last = now;
        }
        off();
        drop_view(section, view, 1);
    }

    /// Our own writes (the kernel's, a remap) open the block whole: what a
    /// page note said is forgotten, and the block is told whole.
    #[test]
    fn a_whole_opening_forgets_the_page_notes() {
        let _serial = test_serial();
        let (section, view) = one_view(1);
        by_pages(4, std::time::Duration::ZERO);
        let (before, _) = writes(view, view + BLOCK, true).expect("a view");
        write(view, 0, 6, 1);
        writing(view + 9 * KERNEL_PAGE, 8);
        assert!(
            !guards().paged.contains_key(&(view / BLOCK)),
            "opened whole: no page note left"
        );
        assert_eq!(protection(view + 12 * KERNEL_PAGE), PAGE_READWRITE);
        let (now, _) = writes(view, view + BLOCK, true).expect("a view");
        assert_eq!(parts_since(view / PAGE, before), WHOLE);
        // And a page after that is a page again.
        write(view, 0, 2, 1);
        writes(view, view + BLOCK, true).expect("a view");
        assert_eq!(parts_since(view / PAGE, now), 1 << 2);
        off();
        drop_view(section, view, 1);
    }

    /// A page shown at two addresses goes the whole way: a write through
    /// one is told at the other, whole.
    #[test]
    fn a_page_of_two_views_goes_whole() {
        let _serial = test_serial();
        let (section, one) = one_view(1);
        // SAFETY: a second view of the same section.
        let two =
            unsafe { MapViewOfFile(section as _, FILE_MAP_WRITE, 0, 0, BLOCK).Value as usize };
        assert_ne!(two, 0);
        title_memory_remapped(two, BLOCK);
        crate::inplace::title_memory_view(two, BLOCK, section, 0);
        by_pages(4, std::time::Duration::ZERO);
        let (before, _) = writes(two, two + BLOCK, true).expect("a view");
        writes(one, one + BLOCK, true).expect("a view");
        write(one, 0, 3, 5);
        assert!(
            !guards().paged.contains_key(&(one / BLOCK)),
            "not by the page"
        );
        writes(two, two + BLOCK, true).expect("a view");
        assert_eq!(parts_since(two / PAGE, before), WHOLE);
        off();
        {
            let _changing = title_memory_remapping();
            title_memory_unmapping(two, BLOCK);
            // SAFETY: the second view.
            unsafe {
                UnmapViewOfFile(MEMORY_MAPPED_VIEW_ADDRESS {
                    Value: two as *mut _,
                })
            };
        }
        drop_view(section, one, 1);
    }

    /// Threads that write random pages of a few blocks (often the same page
    /// at once) and ask about them, some through batched guards and some
    /// after our own writes: whoever wrote a 4 KiB page before asking finds
    /// that page told after its own last asking of the block. A page note
    /// lost between a fault and an asking fails this.
    #[test]
    fn no_page_write_is_lost_between_askers() {
        let _serial = test_serial();
        const BLOCKS: usize = 3;
        const THREADS: usize = 8;
        let (section, view) = one_view(BLOCKS);
        writes(view, view + BLOCKS * BLOCK, true).expect("a view");
        let whole = std::sync::atomic::AtomicUsize::new(0);
        for (most, hot) in [(4, 0), (2, 1), (15, 0)] {
            std::thread::scope(|s| {
                for t in 0..THREADS {
                    let whole = &whole;
                    s.spawn(move || {
                        by_pages(most, std::time::Duration::from_millis(hot));
                        let mut last = [0u64; BLOCKS];
                        let mut seed = t as u64 * 7919 + 17;
                        let mut next = |n: usize| {
                            seed = seed
                                .wrapping_mul(6364136223846793005)
                                .wrapping_add(1442695040888963407);
                            (seed >> 33) as usize % n
                        };
                        for _ in 0..1500 {
                            let block = next(BLOCKS);
                            let part = next(PARTS);
                            let (from, to) = if next(2) == 0 {
                                (block, block + 1)
                            } else {
                                (0, BLOCKS)
                            };
                            let (start, end) = (view + from * BLOCK, view + to * BLOCK);
                            let word = view + block * BLOCK + part * KERNEL_PAGE + t * 8;
                            match next(8) {
                                0 => writing(word, 8),
                                1 => {
                                    // Nothing written: asked only.
                                    let (now, _) = writes(start, end, true).expect("a view");
                                    for l in &mut last[from..to] {
                                        *l = now;
                                    }
                                    continue;
                                }
                                _ => {}
                            }
                            // SAFETY: our view; racing writers do not matter.
                            unsafe { (word as *mut u64).write_volatile(t as u64) };
                            if next(3) == 0 {
                                let other = (block + 1) % BLOCKS;
                                guard_ahead(&[
                                    (start, end),
                                    (view + other * BLOCK, view + (other + 1) * BLOCK),
                                ]);
                            }
                            let (now, written) = writes(start, end, true).expect("a view");
                            let page = view / PAGE + block;
                            let number = written.iter().find(|w| w.0 == page).map_or(0, |w| w.1);
                            assert!(
                                number > last[block],
                                "block {block}: {number} is not after {}",
                                last[block]
                            );
                            let parts = parts_since(page, last[block]);
                            assert!(
                                parts >> part & 1 != 0,
                                "block {block} page {part}: told {parts:#06x} after {}",
                                last[block]
                            );
                            if parts == WHOLE {
                                whole.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                            }
                            for l in &mut last[from..to] {
                                *l = now;
                            }
                        }
                        off();
                    });
                }
            });
        }
        assert!(
            PAGED_COUNTS[0].load(std::sync::atomic::Ordering::Relaxed) > 0
                || whole.into_inner() > 0
        );
        drop_view(section, view, BLOCKS);
    }
}

/// Our own writes and landings noted by their 4 KiB parts ([`note_parts`]).
#[cfg(test)]
mod note_parts_tests {
    use super::*;
    use windows_sys::Win32::System::Memory::{
        CreateFileMappingW, FILE_MAP_WRITE, MEMORY_MAPPED_VIEW_ADDRESS, MapViewOfFile,
        PAGE_READWRITE, UnmapViewOfFile,
    };

    #[test]
    fn the_parts_of_bytes_are_the_4_kib_pages_they_touch() {
        let p = 0x7_0000_0000usize;
        assert!(parts_of_bytes(p, 0).is_empty());
        assert_eq!(parts_of_bytes(p + 5, 1), [(p / PAGE, 1)]);
        assert_eq!(parts_of_bytes(p + 4095, 2), [(p / PAGE, 0b11)]);
        assert_eq!(
            parts_of_bytes(p + 15 * KERNEL_PAGE, KERNEL_PAGE + 1),
            [(p / PAGE, 1 << 15), (p / PAGE + 1, 1)]
        );
        assert_eq!(
            parts_of_bytes(p, 2 * PAGE + 8),
            [(p / PAGE, WHOLE), (p / PAGE + 1, WHOLE), (p / PAGE + 2, 1)]
        );
    }

    /// A pagefile section of one block shown at two addresses, told to the
    /// runtime as title memory.
    fn two_views() -> (usize, usize, usize) {
        // SAFETY: a fresh section, mapped twice.
        unsafe {
            let section = CreateFileMappingW(
                -1isize as _,
                std::ptr::null(),
                PAGE_READWRITE,
                0,
                PAGE as u32,
                std::ptr::null(),
            );
            assert!(!section.is_null());
            let one = MapViewOfFile(section, FILE_MAP_WRITE, 0, 0, PAGE).Value as usize;
            let two = MapViewOfFile(section, FILE_MAP_WRITE, 0, 0, PAGE).Value as usize;
            assert!(one != 0 && two != 0);
            for at in [one, two] {
                title_memory_remapped(at, PAGE);
                crate::inplace::title_memory_view(at, PAGE, section as usize, 0);
            }
            (section as usize, one, two)
        }
    }

    fn drop_views(section: usize, views: [usize; 2]) {
        for at in views {
            let _changing = title_memory_remapping();
            title_memory_unmapping(at, PAGE);
            // SAFETY: our view.
            unsafe {
                UnmapViewOfFile(MEMORY_MAPPED_VIEW_ADDRESS {
                    Value: at as *mut _,
                })
            };
        }
        // SAFETY: the section's handle.
        unsafe { windows_sys::Win32::Foundation::CloseHandle(section as *mut _) };
    }

    /// What we write while a submission's asking stands: by its parts at
    /// both views with the switch, whole without it.
    #[test]
    fn our_writes_are_noted_by_their_parts_at_every_view() {
        let _serial = test_serial();
        let (section, one, two) = two_views();
        let kept = std::mem::replace(&mut journal_mut().kept, true);
        let before = ASKED.load(std::sync::atomic::Ordering::Relaxed);
        NOTE_PARTS_IN_TEST.set(true);
        wrote(one + 3 * KERNEL_PAGE + 100, 2 * KERNEL_PAGE);
        let parts = 1 << 3 | 1 << 4 | 1 << 5;
        assert_eq!(journal().parts_since(one / PAGE, before), parts);
        assert_eq!(journal().parts_since(two / PAGE, before), parts);
        NOTE_PARTS_IN_TEST.set(false);
        let mid = ASKED.load(std::sync::atomic::Ordering::Relaxed);
        wrote(one + 9 * KERNEL_PAGE, 8);
        assert_eq!(journal().parts_since(one / PAGE, mid), WHOLE);
        assert_eq!(journal().parts_since(two / PAGE, mid), WHOLE);
        journal_mut().kept = kept;
        drop_views(section, [one, two]);
    }

    /// What lands through one view is noted by its parts at the other too.
    #[test]
    fn a_landing_is_noted_by_its_parts_at_every_view() {
        let _serial = test_serial();
        let (section, one, two) = two_views();
        NOTE_PARTS_IN_TEST.set(true);
        let pages = [one / KERNEL_PAGE + 2, one / KERNEL_PAGE + 11];
        let (now, _) = landed_beside(&pages, &[(one + 2 * KERNEL_PAGE, 10 * KERNEL_PAGE)]);
        let parts = 1 << 2 | 1 << 11;
        assert_eq!(journal().parts_since(one / PAGE, now - 1), parts);
        assert_eq!(journal().parts_since(two / PAGE, now - 1), parts);
        NOTE_PARTS_IN_TEST.set(false);
        let (now, _) = landed_beside(&pages[..1], &[(one + 2 * KERNEL_PAGE, 8)]);
        assert_eq!(journal().parts_since(one / PAGE, now - 1), 1 << 2);
        assert_eq!(
            journal().parts_since(two / PAGE, now - 1),
            WHOLE,
            "as before"
        );
        drop_views(section, [one, two]);
    }
}
#[cfg(test)]
mod mapping_tests {
    use super::{title_memory_reading, title_memory_remapping};
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, mpsc};
    use std::time::Duration;

    /// A change of mapping waits for a read in place that is under way, and
    /// a read in place waits for a change of mapping.
    #[test]
    fn reads_in_place_and_remappings_wait_for_each_other() {
        let _serial = super::test_serial();
        // A reader holds; the change does not begin until it lets go.
        let changed = Arc::new(AtomicBool::new(false));
        let reading = title_memory_reading();
        let (began, wait) = mpsc::channel();
        let change = {
            let changed = changed.clone();
            std::thread::spawn(move || {
                began.send(()).unwrap();
                let _changing = title_memory_remapping();
                changed.store(true, Ordering::SeqCst);
            })
        };
        wait.recv().unwrap();
        std::thread::sleep(Duration::from_millis(100));
        assert!(
            !changed.load(Ordering::SeqCst),
            "the mapping changed under a read in place"
        );
        drop(reading);
        change.join().unwrap();
        assert!(changed.load(Ordering::SeqCst));
        // A change holds; the read does not begin until it is done.
        let read = Arc::new(AtomicBool::new(false));
        let changing = title_memory_remapping();
        let (began, wait) = mpsc::channel();
        let reader = {
            let read = read.clone();
            std::thread::spawn(move || {
                began.send(()).unwrap();
                let _reading = title_memory_reading();
                read.store(true, Ordering::SeqCst);
            })
        };
        wait.recv().unwrap();
        std::thread::sleep(Duration::from_millis(100));
        assert!(
            !read.load(Ordering::SeqCst),
            "a read in place began during a change of mapping"
        );
        drop(changing);
        reader.join().unwrap();
        assert!(read.load(Ordering::SeqCst));
    }
}

#[cfg(test)]
mod many_askers_tests {
    use super::{PAGE, writes};
    use windows_sys::Win32::System::Memory::*;

    /// Threads that write pages and ask about overlapping ranges at the same
    /// time: whoever wrote a page before asking is told of that write (by
    /// its own asking or by one that took the kernel's answer before it).
    #[test]
    fn no_write_is_lost_between_askers() {
        let _serial = super::test_serial();
        const MEM_WRITE_WATCH: u32 = 0x20_0000;
        const PAGES: usize = 48;
        const THREADS: usize = 8;
        // SAFETY: a reservation of our own, freed at the end.
        let at = unsafe {
            VirtualAlloc(
                std::ptr::null(),
                PAGES * PAGE,
                MEM_RESERVE | MEM_COMMIT | MEM_WRITE_WATCH,
                PAGE_READWRITE,
            )
        } as usize;
        assert!(at != 0 && at.is_multiple_of(PAGE));
        std::thread::scope(|s| {
            for t in 0..THREADS {
                s.spawn(move || {
                    let mut last = [0u64; PAGES];
                    let mut seed = t as u64 * 7919 + 1;
                    let mut next = |n: usize| {
                        seed = seed
                            .wrapping_mul(6364136223846793005)
                            .wrapping_add(1442695040888963407);
                        (seed >> 33) as usize % n
                    };
                    for _ in 0..4000 {
                        let page = next(PAGES);
                        let from = page - next(page.min(12) + 1);
                        let to = page + 1 + next((PAGES - page).min(12));
                        // SAFETY: committed memory of ours; what the racing
                        // writers leave in it does not matter.
                        unsafe { ((at + page * PAGE + t * 8) as *mut u64).write_volatile(1) };
                        let (now, written) =
                            writes(at + from * PAGE, at + to * PAGE, false).expect("write-watched");
                        let number = written
                            .iter()
                            .find(|w| w.0 == at / PAGE + page)
                            .map_or(0, |w| w.1);
                        assert!(
                            number > last[page],
                            "page {page}: {number} is not after {}",
                            last[page]
                        );
                        for l in &mut last[from..to] {
                            *l = now;
                        }
                    }
                });
            }
        });
        // SAFETY: the reservation made above.
        unsafe { VirtualFree(at as *mut _, 0, MEM_RELEASE) };
    }

    /// The same of view memory, which is guarded: what its bits answer
    /// misses no write either, however often blocks are opened and guarded
    /// again between.
    #[test]
    fn no_write_to_views_is_lost_between_askers() {
        let _serial = super::test_serial();
        writes_to_views_are_not_lost::<1>(0, 0);
    }

    /// The same with blocks that rest after a write ([`super::rest`]).
    #[test]
    fn no_write_to_resting_views_is_lost_between_askers() {
        let _serial = super::test_serial();
        writes_to_views_are_not_lost::<1>(50, 0);
        writes_to_views_are_not_lost::<3>(50, 0);
    }

    /// The same of pages shown at three addresses, each of which has copies
    /// of its own: a write through any of them, or put past the guards, is
    /// told at all. A fourth view comes and goes meanwhile, and is written
    /// too. (The first assertion fails within a few rounds if a guard holds
    /// for one address only, `VICTORY_VIEW_GUARD=0`.)
    #[test]
    fn no_write_through_another_view_is_lost_between_askers() {
        let _serial = super::test_serial();
        writes_to_views_are_not_lost::<3>(0, 0);
    }

    /// The same with write faults that take no lock (`VICTORY_FAULT_UNLOCKED`):
    /// on every thread, and on half of them while the others take it, of one
    /// view and of three, resting and not.
    #[test]
    fn no_write_is_lost_when_faults_take_no_lock() {
        let _serial = super::test_serial();
        const ALL: u32 = u32::MAX;
        const HALF: u32 = 0x5555_5555;
        writes_to_views_are_not_lost::<1>(0, ALL);
        writes_to_views_are_not_lost::<3>(0, ALL);
        writes_to_views_are_not_lost::<3>(0, HALF);
        writes_to_views_are_not_lost::<1>(50, HALF);
        writes_to_views_are_not_lost::<3>(50, ALL);
    }

    /// The same with batched guards ([`super::guard_ahead`], foxhound
    /// dd8c48ab) before half the askings: one view and three, resting and
    /// not, with faults that take no lock. (A batch that guards without
    /// noting its written pages in the journal fails this within a few
    /// rounds.)
    #[test]
    fn no_write_to_views_is_lost_with_batched_guards() {
        let _serial = super::test_serial();
        writes_to_views_are_not_lost_with::<1>(0, 0, true);
        writes_to_views_are_not_lost_with::<3>(0, 0, true);
        writes_to_views_are_not_lost_with::<1>(50, 0, true);
        writes_to_views_are_not_lost_with::<3>(0, u32::MAX, true);
    }

    /// `unlocked`: a bit for each writing thread whose faults take no lock;
    /// the one that maps a view and writes it has the top bit.
    fn writes_to_views_are_not_lost<const VIEWS: usize>(rest: u64, unlocked: u32) {
        writes_to_views_are_not_lost_with::<VIEWS>(rest, unlocked, false);
    }

    /// [`writes_to_views_are_not_lost`], and with `batched` half the askings
    /// after a write are preceded by a batch of guards
    /// ([`super::guard_ahead`]) of the range asked about and another.
    fn writes_to_views_are_not_lost_with<const VIEWS: usize>(
        rest: u64,
        unlocked: u32,
        batched: bool,
    ) {
        let rest = std::time::Duration::from_micros(rest);
        const PAGES: usize = 12;
        const THREADS: usize = 8;
        // SAFETY: views of a section of our own.
        let (section, all): (usize, [usize; VIEWS]) = unsafe {
            let section = CreateFileMappingW(
                -1isize as _,
                std::ptr::null(),
                PAGE_READWRITE,
                0,
                (PAGES * PAGE) as u32,
                std::ptr::null(),
            );
            crate::title_memory_section(section as usize, (PAGES * PAGE) as u64, true);
            let all = std::array::from_fn(|_| {
                let at = MapViewOfFile(section, FILE_MAP_WRITE, 0, 0, PAGES * PAGE).Value as usize;
                assert!(at != 0 && at.is_multiple_of(PAGE));
                super::title_memory_remapped(at, PAGES * PAGE);
                crate::title_memory_view(at, PAGES * PAGE, section as usize, 0);
                at
            });
            (section as usize, all)
        };
        let by_bits = std::sync::atomic::AtomicUsize::new(0);
        let past = std::sync::atomic::AtomicUsize::new(0);
        let title_beside = std::sync::atomic::AtomicUsize::new(0);
        std::thread::scope(|s| {
            if VIEWS > 1 {
                s.spawn(move || {
                    super::REST_IN_TEST.set(rest);
                    super::UNLOCKED_IN_TEST.set(unlocked >> 31 != 0);
                    let mut last = [0u64; VIEWS];
                    for round in 0..300usize {
                        let (page, asked) = (round * 5 % PAGES, round % VIEWS);
                        // SAFETY (all): a view of one page of the section,
                        // this thread's alone.
                        let one = unsafe {
                            MapViewOfFile(
                                section as _,
                                FILE_MAP_WRITE,
                                0,
                                (page * PAGE) as u32,
                                PAGE,
                            )
                            .Value as usize
                        };
                        assert_ne!(one, 0);
                        super::title_memory_remapped(one, PAGE);
                        crate::title_memory_view(one, PAGE, section, (page * PAGE) as u64);
                        unsafe { ((one + THREADS * 8) as *mut u64).write_volatile(round as u64) };
                        let (now, written) = writes(
                            all[asked] + page * PAGE,
                            all[asked] + (page + 1) * PAGE,
                            true,
                        )
                        .expect("a view");
                        let number = written.first().map_or(0, |w| w.1);
                        assert!(
                            number > last[asked],
                            "page {page}, through a new view: {number} is not after {}",
                            last[asked]
                        );
                        last[asked] = now.max(last[asked]);
                        {
                            let _changing = super::title_memory_remapping();
                            super::title_memory_unmapping(one, PAGE);
                            unsafe {
                                UnmapViewOfFile(MEMORY_MAPPED_VIEW_ADDRESS {
                                    Value: one as *mut _,
                                })
                            };
                        }
                        last = [last[asked]; VIEWS];
                    }
                });
            }
            for t in 0..THREADS {
                let (by_bits, past, title_beside) = (&by_bits, &past, &title_beside);
                s.spawn(move || {
                    super::REST_IN_TEST.set(rest);
                    super::UNLOCKED_IN_TEST.set(unlocked >> t & 1 != 0);
                    let mut last = [[0u64; PAGES]; VIEWS];
                    let mut seed = t as u64 * 7919 + 1;
                    let mut next = |n: usize| {
                        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                        (seed >> 33) as usize % n
                    };
                    for _ in 0..500 {
                        let page = next(PAGES);
                        let from = page - next(page.min(3) + 1);
                        let to = page + 1 + next((PAGES - page).min(3));
                        // Written through one view, asked about at another.
                        let (through, asked) = (all[next(VIEWS)], next(VIEWS));
                        #[allow(unused_assignments)]
                        let mut how = 0;
                        let (at, last) = (all[asked], &mut last[asked]);
                        if next(4) != 0 {
                            // As in the test above, or after a word of ours,
                            // or past the guard.
                            let word = through + page * PAGE + t * 8;
                            // SAFETY (both): as above.
                            // (Waited for: other tests hold changes of mapping.)
                            // (Some as a copy of the title's, or a store of it, does.)
                            if next(3) == 0
                                && super::put_beside(word / PAGE, 1, |delta| unsafe {
                                    (word.wrapping_add(delta) as *mut u64).write_volatile(3);
                                }) == super::Beside::Done
                            {
                                title_beside.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                                let (now, written) = writes(at + from * PAGE, at + to * PAGE, true).expect("a view");
                                let number = written.iter().find(|w| w.0 == at / PAGE + page).map_or(0, |w| w.1);
                                assert!(number > last[page], "page {page}, beside: {number} is not after {}", last[page]);
                                for l in &mut last[from..to] {
                                    *l = now;
                                }
                                continue;
                            }
                            let reading = (next(3) == 0).then(super::title_memory_reading);
                            how = usize::from(reading.is_some());
                            let beside = reading.as_ref().and_then(|_| crate::inplace::beside(word, 8));
                            if let Some(to) = beside {
                                unsafe { (to as *mut u64).write_volatile(2) };
                                super::landed_beside(&[word / 4096], &[(word, 8)]);
                                past.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                                assert_eq!(unsafe { (word as *const u64).read_volatile() }, 2, "put elsewhere");
                            } else {
                                how += 2;
                                if next(4) == 0 {
                                    super::writing(word, 8);
                                    how += 4;
                                }
                                unsafe { (word as *mut u64).write_volatile(1) };
                            }
                        } else {
                            // Nothing written: what is asked counts as before.
                            by_bits.fetch_add(
                                usize::from(super::published(at + from * PAGE, at + to * PAGE)),
                                std::sync::atomic::Ordering::Relaxed,
                            );
                            let (now, _) = writes(at + from * PAGE, at + to * PAGE, true).expect("a view");
                            for l in &mut last[from..to] {
                                *l = now;
                            }
                            continue;
                        }
                        if batched && next(2) == 0 {
                            // As a submission's one asking would: the range
                            // asked about, and another (of another view, or
                            // other pages of this one).
                            let other = if VIEWS > 1 {
                                (
                                    all[(asked + 1) % VIEWS] + from * PAGE,
                                    all[(asked + 1) % VIEWS] + to * PAGE,
                                )
                            } else {
                                let o = (page + PAGES / 2) % PAGES;
                                (at + o * PAGE, at + (o + 1) * PAGE)
                            };
                            super::guard_ahead(&[(at + from * PAGE, at + to * PAGE), other]);
                        }
                        let (now, written) = writes(at + from * PAGE, at + to * PAGE, true).expect("a view");
                        let number = written.iter().find(|w| w.0 == at / PAGE + page).map_or(0, |w| w.1);
                        assert!(
                            number > last[page],
                            "{VIEWS} views, page {page}, through {:x} ({how}), asked at {:x}: {number} is not after {}",
                            through / PAGE + page,
                            at / PAGE + page,
                            last[page]
                        );
                        for l in &mut last[from..to] {
                            *l = now;
                        }
                    }
                });
            }
        });
        assert!(by_bits.into_inner() > 0, "the bits answered none");
        assert!(past.into_inner() > 0, "nothing was put past the guards");
        assert!(
            title_beside.into_inner() > 0,
            "nothing of the title's was put in beside the guards"
        );
        // (The view stays: at its address other tests' memory would be told
        // of these writes.)
    }

    /// A range of a placeholder with views in it is known whole, its holes
    /// among it, until something is mapped into one, unmapped from it or
    /// allocated there. A hole that is no placeholder's is asked about.
    #[test]
    fn holes_are_known_until_the_runtime_tells() {
        let _serial = super::test_serial();
        use windows_sys::Win32::System::Threading::GetCurrentProcess;
        const BLOCKS: usize = 8;
        // SAFETY (all): a placeholder and a section of our own, which stay.
        let (at, section) = unsafe {
            let at = VirtualAlloc2(
                GetCurrentProcess(),
                std::ptr::null(),
                BLOCKS * PAGE,
                MEM_RESERVE | MEM_RESERVE_PLACEHOLDER,
                PAGE_NOACCESS,
                std::ptr::null_mut(),
                0,
            ) as usize;
            let section = CreateFileMappingW(
                -1isize as _,
                std::ptr::null(),
                PAGE_READWRITE,
                0,
                (BLOCKS * PAGE) as u32,
                std::ptr::null(),
            );
            (at, section)
        };
        let map = |block: usize| unsafe {
            let to = at + block * PAGE;
            VirtualFree(to as *mut _, PAGE, MEM_RELEASE | MEM_PRESERVE_PLACEHOLDER);
            let view = MapViewOfFile3(
                section,
                GetCurrentProcess(),
                to as *const _,
                (block * PAGE) as u64,
                PAGE,
                MEM_REPLACE_PLACEHOLDER,
                PAGE_READWRITE,
                std::ptr::null_mut(),
                0,
            );
            assert_eq!(view.Value as usize, to);
            super::title_memory_remapped(to, PAGE);
        };
        map(1);
        map(5);
        assert!(
            super::placeholder(at / PAGE)
                && super::placeholder(at / PAGE + 7)
                && !super::placeholder(at / PAGE + 5)
        );
        let end = at + BLOCKS * PAGE;
        let ask = |since: u64| -> (u64, Vec<usize>) {
            let (now, written) = writes(at, end, true).expect("a view");
            (
                now,
                written
                    .into_iter()
                    .filter(|w| w.1 > since)
                    .map(|w| w.0 - at / PAGE)
                    .collect(),
            )
        };
        let (first, all) = ask(0);
        assert_eq!(all, (0..BLOCKS).collect::<Vec<_>>());
        assert!(super::published(at, end), "with its holes");
        // Written; mapped into; unmapped.
        unsafe { ((at + 5 * PAGE) as *mut u8).write_volatile(1) };
        assert!(!super::published(at, end));
        let (second, all) = ask(first);
        assert_eq!(all, [5]);
        map(2);
        assert!(!super::published(at, end));
        let (third, all) = ask(second);
        assert_eq!(all, [2]);
        unsafe { ((at + 2 * PAGE) as *mut u8).write_volatile(1) };
        let (fourth, all) = ask(third);
        assert_eq!(all, [2]);
        super::title_memory_unmapping(at + 5 * PAGE, PAGE);
        unsafe {
            let view = MEMORY_MAPPED_VIEW_ADDRESS {
                Value: (at + 5 * PAGE) as *mut _,
            };
            UnmapViewOfFile2(GetCurrentProcess(), view, MEM_PRESERVE_PLACEHOLDER);
        }
        let (fifth, all) = ask(fourth);
        assert_eq!(all, [5]);
        assert!(super::published(at, end));
        // Told of memory there, though there is none: asked about again.
        super::title_memory_allocated(at, PAGE);
        assert!(!super::published(at, end));
        let (_, all) = ask(fifth);
        assert_eq!(all, []);
        // A reservation of the ordinary kind is no placeholder.
        let plain =
            unsafe { VirtualAlloc(std::ptr::null(), PAGE, MEM_RESERVE, PAGE_NOACCESS) } as usize;
        assert!(!super::placeholder(plain / PAGE));
        super::look_at_holes();
        assert!(!super::published(at, end), "block 0 stays asked about");
        assert!(
            super::published(at + PAGE, end),
            "the others are as they were"
        );
        super::title_memory_unmapping(at, BLOCKS * PAGE);
    }

    /// Pages mapped into a placeholder, written and unmapped again, each by a
    /// thread of its own as the runtime does it, while others ask about all
    /// of it: what was written, and that a page came or went, is told to
    /// whoever asks after it, and blocks are known by their bits meanwhile.
    #[test]
    fn no_mapping_is_lost_between_askers() {
        let _serial = super::test_serial();
        use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
        use windows_sys::Win32::System::Threading::GetCurrentProcess;
        const BLOCKS: usize = 12;
        // SAFETY (all): a placeholder and a section of our own, which stay.
        let (at, section) = unsafe {
            let at = VirtualAlloc2(
                GetCurrentProcess(),
                std::ptr::null(),
                BLOCKS * PAGE,
                MEM_RESERVE | MEM_RESERVE_PLACEHOLDER,
                PAGE_NOACCESS,
                std::ptr::null_mut(),
                0,
            ) as usize;
            for block in 0..BLOCKS - 1 {
                VirtualFree(
                    (at + block * PAGE) as *mut _,
                    PAGE,
                    MEM_RELEASE | MEM_PRESERVE_PLACEHOLDER,
                );
            }
            let section = CreateFileMappingW(
                -1isize as _,
                std::ptr::null(),
                PAGE_READWRITE,
                0,
                (BLOCKS * PAGE) as u32,
                std::ptr::null(),
            );
            (at, section as usize)
        };
        let end = at + BLOCKS * PAGE;
        let (stop, by_bits) = (AtomicBool::new(false), AtomicUsize::new(0));
        let number = |written: &[(usize, u64)], block: usize| {
            written
                .iter()
                .find(|w| w.0 == at / PAGE + block)
                .map_or(0, |w| w.1)
        };
        std::thread::scope(|s| {
            let mappers: Vec<_> = (0..4usize)
                .map(|t| {
                    let number = &number;
                    s.spawn(move || {
                        for round in 0..120 {
                            let block = t * 3 + round % 3;
                            let to = at + block * PAGE;
                            let (before, _) = writes(at, end, true).expect("a view");
                            unsafe {
                                let view = MapViewOfFile3(
                                    section as _,
                                    GetCurrentProcess(),
                                    to as *const _,
                                    (block * PAGE) as u64,
                                    PAGE,
                                    MEM_REPLACE_PLACEHOLDER,
                                    PAGE_READWRITE,
                                    std::ptr::null_mut(),
                                    0,
                                );
                                assert_eq!(view.Value as usize, to);
                                super::title_memory_remapped(to, PAGE);
                                (to as *mut u8).write_volatile(round as u8);
                            }
                            let (mapped, written) = writes(at, end, true).expect("a view");
                            assert!(
                                number(&written, block) > before,
                                "mapped and written: not told"
                            );
                            unsafe { ((to + 9) as *mut u8).write_volatile(round as u8) };
                            let (again, written) = writes(to, to + PAGE, true).expect("a view");
                            assert!(number(&written, block) > mapped, "written again: not told");
                            super::title_memory_unmapping(to, PAGE);
                            unsafe {
                                let view = MEMORY_MAPPED_VIEW_ADDRESS {
                                    Value: to as *mut _,
                                };
                                assert_ne!(
                                    UnmapViewOfFile2(
                                        GetCurrentProcess(),
                                        view,
                                        MEM_PRESERVE_PLACEHOLDER
                                    ),
                                    0
                                );
                            }
                            let _ = again;
                        }
                    })
                })
                .collect();
            for t in 0..3usize {
                let (stop, by_bits) = (&stop, &by_bits);
                s.spawn(move || {
                    let mut k = t;
                    while !stop.load(Ordering::Relaxed) {
                        k = (k * 5 + 3) % 64;
                        let (from, to) = (at + k % 6 * PAGE, end - k / 8 % 5 * PAGE);
                        by_bits
                            .fetch_add(usize::from(super::published(from, to)), Ordering::Relaxed);
                        assert!(writes(from, to, true).is_some());
                    }
                });
            }
            let failed = mappers
                .into_iter()
                .map(|m| m.join())
                .filter(Result::is_err)
                .count();
            stop.store(true, Ordering::Relaxed);
            assert_eq!(failed, 0);
        });
        assert!(by_bits.into_inner() > 0, "the bits answered none");
        // All unmapped: known whole, and nothing but holes.
        writes(at, end, true).expect("a view");
        assert!(super::published(at, end));
        super::title_memory_unmapping(at, BLOCKS * PAGE);
    }

    /// The two tests around, with write faults that take no lock.
    #[test]
    fn bits_and_holes_with_faults_that_take_no_lock() {
        let _serial = super::test_serial();
        super::UNLOCKED_IN_TEST.set(true);
        bits_go_with_the_guard();
        holes_are_known_until_the_runtime_tells();
        super::UNLOCKED_IN_TEST.set(false);
    }

    /// A block's bit goes with everything that makes it the title's to write,
    /// or forgets it.
    #[test]
    fn bits_go_with_the_guard() {
        let _serial = super::test_serial();
        // SAFETY: a view of a section of our own, which stays.
        let at = unsafe {
            let section = CreateFileMappingW(
                -1isize as _,
                std::ptr::null(),
                PAGE_READWRITE,
                0,
                (2 * PAGE) as u32,
                std::ptr::null(),
            );
            MapViewOfFile(section, FILE_MAP_WRITE, 0, 0, 2 * PAGE).Value as usize
        };
        let end = at + 2 * PAGE;
        let takes: [&dyn Fn(); 4] = [
            &|| super::title_memory_remapped(at, PAGE),
            // SAFETY: the view.
            &|| unsafe { ((at + 8) as *mut u8).write_volatile(1) },
            &|| super::writing(at, 1),
            // (Told again, as of a view mapped there next: it is read-only.)
            &|| {
                super::title_memory_unmapping(at, PAGE);
                assert!(!super::published(at, end), "forgotten");
                super::title_memory_remapped(at, PAGE);
                let mut old = 0;
                // SAFETY: the view.
                unsafe { VirtualProtect(at as *const _, PAGE, PAGE_READWRITE, &mut old) };
            },
        ];
        for (i, take) in takes.iter().enumerate() {
            writes(at, end, true).expect("a view");
            assert!(super::published(at, end), "{i}");
            take();
            assert!(!super::published(at, end), "{i}");
            assert!(super::published(at + PAGE, end), "{i}: the other block");
        }
        super::title_memory_unmapping(at, 2 * PAGE);
    }

    /// A range's bits are all of its blocks', whatever lies beside them.
    #[test]
    fn bits_of_ranges() {
        let _serial = super::test_serial();
        static BITS: super::Bits = super::Bits::new();
        let blocks = [
            0usize,
            1,
            63,
            64,
            65,
            127,
            128,
            200,
            65535,
            65536,
            65537,
            1 << 20,
            (1 << 31) - 1,
        ];
        for &b in &blocks {
            assert!(!BITS.all(b, b + 1));
            BITS.set(b);
            assert!(BITS.all(b, b + 1));
        }
        assert!(BITS.all(0, 2) && BITS.all(63, 66) && BITS.all(127, 129) && BITS.all(65535, 65538));
        assert!(!BITS.all(0, 3) && !BITS.all(62, 64) && !BITS.all(65534, 65536) && !BITS.all(5, 5));
        for b in 300..700 {
            BITS.set(b);
        }
        assert!(BITS.all(300, 700) && !BITS.all(299, 700) && !BITS.all(300, 701));
        BITS.clear(511);
        assert!(!BITS.all(300, 700) && BITS.all(300, 511) && BITS.all(512, 700));
        assert!(
            !BITS.all(1 << 40, (1 << 40) + 1),
            "outside the address space"
        );
        // Cleared by ranges, whatever lies beside them; to the end of all.
        BITS.clear_all(310, 400);
        assert!(
            !BITS.any(310, 400) && BITS.all(300, 310) && BITS.all(400, 511) && BITS.all(512, 700)
        );
        BITS.clear_all(65535, 65536);
        assert!(!BITS.any(65535, 65536) && BITS.all(65536, 65538));
        BITS.clear_all(0, usize::MAX);
        assert!(!BITS.any(0, 1 << 31));
        assert!(!BITS.swap_on(70) && BITS.swap_on(70) && BITS.all(70, 71));
    }
}

#[cfg(test)]
mod fault_ask_tests {
    use super::{Bits, again};

    /// A write sent back with no question is sent back `most` times in a
    /// row for one address, then asked about; another address starts anew.
    #[test]
    fn a_fault_is_sent_back_at_most_so_often_in_a_row() {
        let _serial = super::test_serial();
        let at = 0x7000_1234usize;
        for _ in 0..8 {
            assert!(again(at, 8));
        }
        assert!(!again(at, 8), "the ninth in a row is asked about");
        assert!(!again(at, 8));
        assert!(again(at + 8, 8), "another address starts anew");
        assert!(again(at, 1));
        assert!(!again(at, 1));
        // A millisecond later the address starts anew too.
        std::thread::sleep(std::time::Duration::from_millis(3));
        assert!(again(at, 1));
    }

    /// The bit that says a block's change of protection is done is set and
    /// cleared on its own, beside the opening bit (`settle` clears it first).
    #[test]
    fn the_open_done_bit_is_its_own() {
        let _serial = super::test_serial();
        static OPENING: Bits = Bits::new();
        static DONE: Bits = Bits::new();
        assert!(!OPENING.swap_on(42));
        assert!(OPENING.any(42, 43) && !DONE.any(42, 43));
        DONE.set(42);
        assert!(DONE.any(42, 43) && !DONE.any(41, 42) && !DONE.any(43, 44));
        DONE.clear(42);
        OPENING.clear(42);
        assert!(!DONE.any(0, 1 << 20) && !OPENING.any(0, 1 << 20));
    }
}

/// `VICTORY_ASK_HOLD_RUNS` and `VICTORY_JOURNAL_MIRROR`: randomized write
/// patterns in write-watched memory of our own, asked and "copied" the old
/// way and the new way side by side (beta21 ASK).
#[cfg(test)]
mod ask_cut_tests {
    use super::*;
    use std::collections::BTreeSet;
    use windows_sys::Win32::System::Memory::{
        MEM_COMMIT, MEM_RELEASE, MEM_RESERVE, PAGE_READWRITE, VirtualAlloc, VirtualFree,
    };
    const MEM_WRITE_WATCH: u32 = 0x20_0000;
    /// Pages of each allocation.
    const PAGES: usize = 40;

    struct Alloc(usize);
    impl Alloc {
        fn new(watched: bool) -> Alloc {
            let kind = MEM_RESERVE | MEM_COMMIT | if watched { MEM_WRITE_WATCH } else { 0 };
            // SAFETY: a fresh allocation, freed on drop.
            let p = unsafe { VirtualAlloc(std::ptr::null(), PAGES * PAGE, kind, PAGE_READWRITE) }
                as usize;
            assert_ne!(p, 0);
            Alloc(p)
        }
    }
    impl Drop for Alloc {
        fn drop(&mut self) {
            // SAFETY: ours.
            unsafe { VirtualFree(self.0 as *mut _, 0, MEM_RELEASE) };
        }
    }

    /// xorshift64*: the same patterns every run.
    struct Rng(u64);
    impl Rng {
        fn next(&mut self) -> u64 {
            self.0 ^= self.0 >> 12;
            self.0 ^= self.0 << 25;
            self.0 ^= self.0 >> 27;
            self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
        }
        fn below(&mut self, n: usize) -> usize {
            (self.next() % n as u64) as usize
        }
    }

    /// A host copy of bytes `[from, to)` of an allocation (offsets), with
    /// the asking it took each page after (0: never).
    struct Copy {
        from: usize,
        to: usize,
        taken: Vec<u64>,
    }

    /// One world: an allocation, its copies, and the pages that must be
    /// copied at their next refresh (offsets in pages).
    struct World {
        at: Alloc,
        other: Alloc,
        copies: Vec<Copy>,
        due: Vec<BTreeSet<usize>>,
    }

    fn world(spans: &[(usize, usize)]) -> World {
        World {
            at: Alloc::new(true),
            // Not write-watched: the kernel refuses its ranges, and those
            // asked together with them.
            other: Alloc::new(false),
            copies: spans
                .iter()
                .map(|&(from, to)| Copy {
                    from,
                    to,
                    taken: vec![0; PAGES],
                })
                .collect(),
            due: spans.iter().map(|_| BTreeSet::new()).collect(),
        }
    }

    impl World {
        fn ranges(&self, some: &[bool]) -> Vec<(usize, usize)> {
            let mut out: Vec<(usize, usize)> = self
                .copies
                .iter()
                .zip(some)
                .filter(|(_, on)| **on)
                .map(|(c, _)| (self.at.0 + c.from, self.at.0 + c.to))
                .collect();
            out.push((self.other.0 + PAGE, self.other.0 + 3 * PAGE));
            out
        }

        fn write(&mut self, at: usize) {
            // SAFETY: committed memory of ours.
            unsafe { ((self.at.0 + at) as *mut u8).write_volatile(at as u8 ^ 0x5a) };
            let page = at / PAGE;
            for (c, due) in self.copies.iter().zip(&mut self.due) {
                if c.from / PAGE <= page && page < c.to.div_ceil(PAGE) {
                    due.insert(page);
                }
            }
        }

        /// Refreshes every copy as a submission would: the pages written
        /// after they were taken. What each copied (page offsets).
        fn refresh(&mut self) -> Vec<BTreeSet<usize>> {
            let base = self.at.0 / PAGE;
            let mut all = Vec::new();
            for (c, due) in self.copies.iter_mut().zip(&mut self.due) {
                let (now, written) =
                    writes(self.at.0 + c.from, self.at.0 + c.to, false).expect("write-watched");
                let mut copied = BTreeSet::new();
                for page in (self.at.0 + c.from) / PAGE..(self.at.0 + c.to).div_ceil(PAGE) {
                    let w = written.iter().find(|p| p.0 == page).map_or(0, |p| p.1);
                    let k = page - base;
                    if c.taken[k] == 0 || w > c.taken[k] {
                        copied.insert(k);
                    }
                    c.taken[k] = now;
                }
                assert!(
                    due.is_subset(&copied),
                    "pages written were not copied: {:?} of {:?}",
                    due.difference(&copied).collect::<Vec<_>>(),
                    due
                );
                due.clear();
                all.push(copied);
            }
            all
        }
    }

    /// Byte spans of copies inside an allocation: overlapping, nested,
    /// alone, cut mid-page.
    fn spans(rng: &mut Rng) -> Vec<(usize, usize)> {
        (0..9)
            .map(|_| {
                let from = rng.below(PAGES * PAGE - PAGE);
                let len = 1 + rng.below((PAGES * PAGE - from).min(6 * PAGE));
                (from, from + len)
            })
            .collect()
    }

    /// A submission's rounds the old way (one hold of everything) and with
    /// `VICTORY_ASK_HOLD_RUNS`, on the same writes: the same pages copied,
    /// and none written and not copied.
    #[test]
    fn holding_the_runs_copies_what_holding_everything_did() {
        let _serial = test_serial();
        let mut rng = Rng(0x9e37_79b9_7f4a_7c15);
        let layout = spans(&mut rng);
        let (mut old, mut new) = (world(&layout), world(&layout));
        for round in 0..40 {
            let writes_now: Vec<usize> = (0..rng.below(24))
                .map(|_| rng.below(PAGES * PAGE))
                .collect();
            let late: Vec<usize> = (0..rng.below(4)).map(|_| rng.below(PAGES * PAGE)).collect();
            let some: Vec<bool> = (0..layout.len()).map(|_| rng.below(4) != 0).collect();
            let more = rng.below(2) == 0;
            let mut copied = Vec::new();
            let mut stood = Vec::new();
            for (w, runs) in [(&mut old, false), (&mut new, true)] {
                HOLD_RUNS_IN_TEST.set(runs);
                for &at in &writes_now {
                    w.write(at);
                }
                // As `ask_first` then `ask_more`: some ranges first, then all.
                let all = w.ranges(&[true; 9]);
                ask_once(&w.ranges(&some));
                if more {
                    ask_more(&all);
                } else {
                    ask_once(&all);
                }
                // Every copy's range answered from the journal, as before.
                stood.push(
                    all.iter()
                        .map(|&(start, end)| asked(start, end).is_some())
                        .collect::<Vec<_>>(),
                );
                // Written after the asking: copied at the next round's.
                let pending = std::mem::take(&mut w.due);
                w.due = pending.iter().map(|_| BTreeSet::new()).collect();
                for &at in &late {
                    w.write(at);
                }
                let late_due = std::mem::replace(&mut w.due, pending);
                copied.push(w.refresh());
                ask_once_end();
                w.due = late_due;
                HOLD_RUNS_IN_TEST.set(false);
            }
            assert_eq!(copied[0], copied[1], "round {round}: other pages copied");
            assert_eq!(stood[0], stood[1], "round {round}: other ranges asked");
            assert!(
                stood[1][..9].iter().all(|&s| s),
                "round {round}: a copy's range was not asked"
            );
        }
    }

    /// With `VICTORY_JOURNAL_MIRROR`, `nothing_new` says what the journal
    /// says, for random ranges and copies' notes, with the submission's
    /// asking standing and after it.
    #[test]
    fn the_mirror_answers_as_the_journal() {
        let _serial = test_serial();
        MIRROR_KEPT_IN_TEST.store(true, std::sync::atomic::Ordering::Release);
        let mut rng = Rng(0x0123_4567_89ab_cdef);
        let layout = spans(&mut rng);
        let mut w = world(&layout);
        let base = w.at.0 / PAGE;
        let (mut agreed, mut nothing) = (0, 0);
        for _ in 0..60 {
            for _ in 0..rng.below(12) {
                let at = rng.below(PAGES * PAGE);
                w.write(at);
            }
            let standing = rng.below(3) != 0;
            if standing {
                ask_once(&w.ranges(&[true; 9]));
            }
            for _ in 0..rng.below(3) {
                w.refresh();
            }
            for _ in 0..40 {
                let c = &w.copies[rng.below(w.copies.len())];
                let from = c.from + rng.below(c.to - c.from);
                let to = from + 1 + rng.below(c.to - from);
                let mut taken = c.taken.clone();
                if rng.below(4) == 0 {
                    let k = rng.below(PAGES);
                    taken[k] = taken[k].saturating_sub(rng.below(3) as u64);
                }
                let ranged = if rng.below(6) == 0 {
                    taken.iter().copied().max().unwrap_or(0)
                } else {
                    0
                };
                let (start, end) = (w.at.0 + from, w.at.0 + to);
                MIRROR_IN_TEST.set(false);
                let locked = nothing_new(start, end, base, &taken, ranged);
                MIRROR_IN_TEST.set(true);
                let mirrored = nothing_new(start, end, base, &taken, ranged);
                MIRROR_IN_TEST.set(false);
                assert_eq!(locked, mirrored, "{from:#x}..{to:#x}");
                agreed += 1;
                nothing += usize::from(locked);
            }
            if standing {
                ask_once_end();
            }
        }
        assert!(
            agreed > 0 && nothing > 0,
            "no range was found unchanged ({nothing} of {agreed})"
        );
    }

    /// The mirror's pieces: made at the first note, never lowered.
    #[test]
    fn page_numbers_rise_and_are_zero_where_never_noted() {
        static N: PageNumbers = PageNumbers::new();
        let far = (1usize << 31) - 1;
        assert!(PageNumbers::holds(far) && !PageNumbers::holds(far + 1));
        assert_eq!(N.get(5), 0);
        N.raise(5, 9);
        N.raise(5, 4);
        assert_eq!(N.get(5), 9);
        N.raise(far, 3);
        assert_eq!(N.get(far), 3);
        assert_eq!(N.get(far - 1), 0);
        assert_eq!(N.get(PageNumbers::PAGES + 5), 0);
    }

    /// With `VICTORY_ASK_HOLD_RUNS` a submission's asking does not wait for
    /// another thread's asking of memory it does not ask about; one of its
    /// own memory it still waits for.
    #[test]
    fn holding_the_runs_waits_only_for_the_same_pages() {
        let _serial = test_serial();
        let (mine, theirs) = (Alloc::new(true), Alloc::new(true));
        let (a, b) = (mine.0, theirs.0);
        let ask = move || {
            let (done, finished) = std::sync::mpsc::channel();
            std::thread::spawn(move || {
                HOLD_RUNS_IN_TEST.set(true);
                ask_once(&[(a, a + PAGE), (a + 3 * PAGE, a + 5 * PAGE)]);
                ask_once_end();
                let _ = done.send(());
            });
            finished
        };
        // Another thread asks about other memory, and takes its time.
        let other = Asking::hold(b / PAGE, b / PAGE + PAGES);
        ask()
            .recv_timeout(std::time::Duration::from_secs(10))
            .expect("the asking waited for memory it does not ask about");
        drop(other);
        // The same pages: waited for until let go.
        let same = Asking::hold(a / PAGE + 4, a / PAGE + 5);
        let finished = ask();
        assert!(
            finished
                .recv_timeout(std::time::Duration::from_millis(200))
                .is_err(),
            "the asking did not wait for its own pages"
        );
        drop(same);
        finished
            .recv_timeout(std::time::Duration::from_secs(10))
            .expect("the asking went on once they were let go");
        let _ = (&mine, &theirs);
    }

    /// The spans held are the groups asked, joined, and a group never runs
    /// from one held span into another.
    #[test]
    fn the_groups_stay_in_their_spans() {
        let gap = ahead_gap();
        let pieces = vec![
            (0, 2),
            (1, 3),
            (3 + gap, 4 + gap),
            (10 * gap + 50, 10 * gap + 51),
        ];
        let spans = group_spans(&pieces);
        assert_eq!(spans, vec![(0, 4 + gap), (10 * gap + 50, 10 * gap + 51)]);
        assert_eq!(ask_groups(&pieces, Some(&spans)), ask_groups(&pieces, None));
        // Two held spans side by side: not one group across them.
        let apart = [(0, 2), (2 + gap / 2, 3 + gap / 2)];
        let held = [(0, 2), (2 + gap / 2, 3 + gap / 2)];
        assert_eq!(ask_groups(&apart, None), vec![(0, 2)]);
        assert_eq!(ask_groups(&apart, Some(&held)), vec![(0, 1), (1, 2)]);
        assert!(inside_spans(&held, 0, 2) && !inside_spans(&held, 1, 3));
    }
}
