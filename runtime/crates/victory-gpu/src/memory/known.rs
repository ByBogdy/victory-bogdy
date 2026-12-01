//! Ray tracing on (`VICTORY_BVH_BUILDER=1`): three switches against what the
//! two reviews of 2026-11-28 found (internal reviews, not published),
//! each off by default. With all three off nothing here runs and the module
//! does what it did before.
//!
//! - `VICTORY_BVH_ORDER=1` ([`order_after`]): after every dispatch of the
//!   structure builder, everything recorded so far is done and seen before
//!   what follows (the barrier `VICTORY_BVH_WATCH` puts around its copies,
//!   without the copies). Run 188 D, the one default-limit run with complete
//!   reflections, had it by way of the watcher. Without it, a UAV barrier
//!   takes that place ([`builder_barrier`], `VICTORY_BVH_BARRIER`, on unless
//!   `0`; from FiveNine/victory-proton ae1624b6).
//! - `VICTORY_BVH_KNOWN=1` ("serve only inside known structures"): a page a
//!   shader faulted on is served only when it lies in an extent of [`Known`]
//!   (views the builder was given to write, up to [`BUILT`] bytes from its
//!   other root views, the bottom levels LoadInstances' descriptions name,
//!   its arrays of descriptions, ReloadTriangles' and LoadTriangles' index
//!   and vertex buffers, packed structures the builder came to), without the
//!   bounds of `VICTORY_BVH_FAULTS` / `VICTORY_BVH_FAULTS_ALL` (still under
//!   [`MOST`]); any other is refused. Arms A to C (run 188) showed patches
//!   whoever was served pages of unknown title memory.
//! - `VICTORY_BVH_AHEAD=1` ("inputs up front"): at each LoadInstances
//!   dispatch its array and the whole extent of every bottom level it names,
//!   at each ReloadTriangles and LoadTriangles dispatch its index and vertex
//!   buffers (until now only 256 KiB of a root view, [`VIEW`], and nothing of
//!   the buffers a ReloadTriangles' descriptions name, came up front), are made
//!   ready (brought every frame they are named, not left to the sweep); a
//!   view the builder writes is made ready as far as its structure's size is
//!   known, else [`BUILT`] as before.
//! - With KNOWN or AHEAD on, the **builder wrote** mark ([`Memory::built`]):
//!   the pages of a structure the builder was given to write (as far as
//!   known) are taken from title memory once, when they come, and never
//!   again: not merged from title memory (by a dispatch's names, a fault, the
//!   sweep), not taken as young pages at a submission, and not given back by
//!   [`Memory::gone`]. (A packed structure's whole re-send at a submission,
//!   `land`, is not stopped: the title streamed a new structure there.)
//!
//! Sizes of structures, best first: a packed header (title memory's, or of
//! the packed structure the builder came to, [`packed_len`]); the size the
//! builder's own program stored for one that was then copied to a place of
//! that size (compaction: the copy's destination is that big, as
//! `VICTORY_BVH_TRACE` follows them); else a bound ([`BLAS`] for a bottom
//! level, [`BUILT`] for a view written) cut at the next structure known.
//! shortcut: the header the card has of a structure built at run time is not
//! read back (title memory under one is zero).
//!
//! Memory: at most [`EXTENTS_MOST`] extents and [`PAGES_MOST`] pages known
//! (pruned of those not named for [`AGE`] frames), [`ASKED_MOST`] sizes
//! waited for and [`SIZES_MOST`] known; the pages made ready count against
//! [`MOST`] like any other.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

use super::*;

/// The structure builder's ReloadTriangles (DexNom's name): for each leaf
/// of a packed ("dehydrated") bottom level, root view 4, it reads the
/// triangle's three vertices again from the geometry and stores them into
/// the leaf. Its code (`sh184/5062.txt`; its user data from `s[0:1]` on are
/// the root arguments from user-data word 16 on: root view `k` at byte
/// `8 k`, the constants, slot 8, at 0x40): the count at byte 12 of root view
/// 4, the leaves' offset at byte 52, leaf `i` 64 bytes at offset + 64 i, the
/// geometry's number in bits 8.. of its byte 48 and the triangle's in its
/// byte 52; the geometry descriptions 32 bytes each in root view 5 (its
/// shader resource of stride 32, [`Geometry`]).
pub(crate) const RELOAD_TRIANGLES: &str = "5062bc7a48e842f8";

/// The structure builder's LoadTriangles (DexNom's name): a bottom level's
/// triangles from its geometry, two a thread. Its code (`sh190/f6e4.txt`,
/// disassembled 2026-11-28): the vertex buffer root view 5, the index buffer
/// root view 6 ([`load_ranges`]); root constant 6 the vertex stride (low 15
/// bits), 7 a byte offset into 16-bit indices, 8 the triangles, bits 16 to 18
/// of 12 the index format (2: 32-bit, 12 bytes a triangle; 1: 16-bit, 6; 4:
/// the console's own, read through a table at the buffer's start; anything
/// else none: vertices 3 t to 3 t + 2).
pub(crate) const LOAD_TRIANGLES: &str = "f6e47efa50226beb";

/// What a builder program that reads geometry is given ([`known`]):
/// ReloadTriangles' packed structure and descriptions (root views 4 and 5);
/// LoadTriangles' vertex and index buffers (root views 5 and 6; 0: none)
/// and its root constants 6, 7, 8 and 12 ([`load_ranges`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Inputs {
    Reload {
        structure: u64,
        descriptions: u64,
    },
    Load {
        vertices: u64,
        indices: u64,
        words: [u32; 4],
    },
}

impl Inputs {
    /// A key for once per list.
    pub(super) fn key(self) -> u64 {
        match self {
            Inputs::Reload { descriptions, .. } => descriptions >> 4,
            Inputs::Load {
                vertices,
                indices,
                words,
            } => {
                (vertices >> 4)
                    ^ indices.rotate_left(23)
                    ^ u64::from(words[1]).rotate_left(40)
                    ^ u64::from(words[2]).rotate_left(8)
            }
        }
    }
}

/// Frames an extent counts as known after it was last named, and after which
/// its pages are noted again.
const AGE: u64 = 600;
const REFRESH: u64 = 64;
/// Extents and pages known, at most.
const EXTENTS_MOST: usize = 1 << 16;
const PAGES_MOST: usize = 1 << 19;
/// A bottom level of unknown size: so many bytes at most.
const BLAS: u64 = 1 << 20;
/// A vertex or index buffer of unknown length: so many bytes at most; and
/// the most taken for one at all.
const GEOMETRY: u64 = 1 << 20;
const GEOMETRY_MOST: u64 = 16 << 20;
/// Geometry descriptions read of one ReloadTriangles, at most.
const GEOMETRIES: usize = 64;
/// Sizes asked of the builder waited for, and sizes known, at most; frames a
/// size is waited for.
const ASKED_MOST: usize = 1024;
const SIZES_MOST: usize = 1 << 16;
const WAIT: u64 = 60;
/// LoadTriangles' index ranges whose greatest index is kept, at most.
const GREATEST_MOST: usize = 4096;
/// Seconds between report lines.
const EVERY: f64 = 5.0;

fn switch(cell: &OnceLock<bool>, name: &str, what: &str) -> bool {
    *cell.get_or_init(|| {
        let on = std::env::var_os(name).is_some_and(|v| v == "1");
        if on {
            tracing::info!("{name}=1: {what}");
        }
        on
    })
}

/// `VICTORY_BVH_ORDER=1`.
pub(super) fn order() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    switch(
        &ON,
        "VICTORY_BVH_ORDER",
        "after every dispatch of the structure builder, everything recorded so far is done and seen before what follows",
    )
}

/// `VICTORY_BVH_KNOWN=1`.
pub(super) fn known() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    switch(
        &ON,
        "VICTORY_BVH_KNOWN",
        "faulted pages are served only inside known structures and inputs, without the bounds on faults; others are refused",
    )
}

/// `VICTORY_BVH_AHEAD=1`.
pub(super) fn ahead() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    switch(
        &ON,
        "VICTORY_BVH_AHEAD",
        "the bottom levels LoadInstances names and ReloadTriangles' and LoadTriangles' geometry are made ready up front, views written as far as their structure's size is known",
    )
}

/// Whether the registry and the builder-wrote mark are kept (KNOWN or AHEAD).
pub(super) fn on() -> bool {
    known() || ahead()
}

/// Whether the structure builder's dispatches are kept apart by a UAV barrier
/// (`VICTORY_BVH_BARRIER=0`: not; unset: on whenever the builder runs, which
/// is the only time [`order_after`] is reached).
///
/// From FiveNine/victory-proton ae1624b6 (`VICTORY_BVH_BARRIER`, on there):
/// a stage of the builder reads what the stage before it stored (a header's
/// node count, counters in scratch memory) through raw views, and with no
/// barrier between them the card may run two stages at once. Without it the
/// stage that answers a structure's compacted size could read the header
/// before the build had stored its node count, and the clone sized by that
/// answer ran over the structures behind it: FiveNine's runs on an RX 9070 XT
/// (2026-11-28), clones longer than their target 165 of 1,543 -> 56 of 975,
/// the frame rate the same within run variance. VIctory-NVIDIA issue #2109
/// (an RX 9070 XT tester, 2026-11-29): this barrier with the geometry and
/// fault fixes made the main interior consistently clean. One barrier after
/// each builder dispatch also covers the first dispatch after the builder's.
/// `VICTORY_BVH_ORDER=1` (a full barrier there, aliasing as well) takes its
/// place when set.
///
/// `VICTORY_BVH_BARRIER=batch` ([`Barrier::Batch`], opt-in): the same barrier,
/// owed instead of recorded at once. It goes in just before the next thing
/// the list records (any title call that records, an indirect execution, the
/// list's close), so every command after the dispatch still finds the
/// builder's writes done and seen, exactly as with one barrier after each
/// dispatch. Where the title's own barrier comes next (a barrier on a buffer
/// or the enhanced barriers, both a UAV barrier on everything here), ours is
/// that one: no second barrier, and where the title's names only a texture
/// or transitions, ours joins the same `ResourceBarrier` call. The builder's
/// stages cannot be told apart safely by the views they name (they also
/// take title addresses in root constants, and hundreds of dispatches a
/// frame name the same views), so no two dispatches share one barrier
/// without the title's barrier between them.
pub(super) fn builder_barrier() -> Barrier {
    static MODE: OnceLock<Barrier> = OnceLock::new();
    *MODE.get_or_init(|| {
        let mode = parse_barrier(std::env::var("VICTORY_BVH_BARRIER").ok().as_deref());
        if builder_asked() {
            tracing::info!(
                ?mode,
                "ray tracing: a UAV barrier after each dispatch of the structure builder (VICTORY_BVH_BARRIER: 0 off, \
                 unset or 1 each, batch owed and merged into the title's barriers; from FiveNine/victory-proton ae1624b6)"
            );
        }
        mode
    })
}

/// What `VICTORY_BVH_BARRIER` says ([`builder_barrier`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Barrier {
    Off,
    /// Recorded after each dispatch (the default).
    Each,
    /// Owed after each dispatch, recorded before the next command or merged
    /// into the title's barrier.
    Batch,
}

fn parse_barrier(v: Option<&str>) -> Barrier {
    match v.map(str::trim) {
        Some("0") => Barrier::Off,
        Some(b) if b.eq_ignore_ascii_case("batch") => Barrier::Batch,
        _ => Barrier::Each,
    }
}

/// `VICTORY_BVH_BARRIER=batch` counts, since the last line: barriers owed,
/// recorded on their own, joined to a title barrier's call, covered by the
/// title's own UAV barrier.
static OWED: [AtomicU64; 4] = [const { AtomicU64::new(0) }; 4];

fn uav_barrier() -> D3D12_RESOURCE_BARRIER {
    D3D12_RESOURCE_BARRIER {
        Type: D3D12_RESOURCE_BARRIER_TYPE_UAV,
        Flags: D3D12_RESOURCE_BARRIER_FLAG_NONE,
        Anonymous: D3D12_RESOURCE_BARRIER_0 {
            UAV: std::mem::ManuallyDrop::new(D3D12_RESOURCE_UAV_BARRIER {
                pResource: std::mem::ManuallyDrop::new(None),
            }),
        },
    }
}

/// `VICTORY_BVH_BARRIER=batch`: the barrier owed behind the builder is
/// recorded on its own (something else is recorded next).
pub(crate) fn bvh_owed_recorded(list: &HostList) {
    OWED[1].fetch_add(1, Relaxed);
    // SAFETY: an open list (the owed mark is cleared at its reset); a
    // barrier that names no resource.
    unsafe { list.list.ResourceBarrier(&[uav_barrier()]) };
}

/// `VICTORY_BVH_BARRIER=batch`: the title records barriers next, `owed`
/// whether a barrier was owed behind the builder (taken off the list,
/// `HostList::take_bvh_owed`), `covers` whether the title's hold a UAV
/// barrier on everything. Whether a UAV barrier on everything is to be added
/// to the title's call.
pub(crate) fn bvh_owed_merged(owed: bool, covers: bool) -> bool {
    match (owed, covers) {
        (false, _) => false,
        (true, true) => {
            OWED[3].fetch_add(1, Relaxed);
            false
        }
        (true, false) => {
            OWED[2].fetch_add(1, Relaxed);
            true
        }
    }
}

/// Every five seconds or so (with `VICTORY_BVH_BARRIER=batch`), how the
/// barriers owed behind the builder went.
fn owed_line() {
    static LAST: AtomicU64 = AtomicU64::new(0);
    static FRAME: AtomicU64 = AtomicU64::new(0);
    static START: OnceLock<std::time::Instant> = OnceLock::new();
    let now = START
        .get_or_init(std::time::Instant::now)
        .elapsed()
        .as_millis() as u64;
    let last = LAST.load(Relaxed);
    if now < last + (EVERY * 1000.0) as u64
        || LAST.compare_exchange(last, now, Relaxed, Relaxed).is_err()
    {
        return;
    }
    let frame = crate::frame::current();
    let frames = frame.saturating_sub(FRAME.swap(frame, Relaxed)).max(1) as f64;
    let [owed, alone, joined, covered] = [0, 1, 2, 3].map(|i| OWED[i].swap(0, Relaxed));
    tracing::info!(
        "bvh barrier batch (VICTORY_BVH_BARRIER=batch) since the last line: {owed} builder dispatches ({:.0} a frame); \
         their barrier recorded on its own {alone}, joined to the title's barrier call {joined}, covered by the title's \
         own UAV barrier {covered} ({:.0} barriers a frame saved)",
        owed as f64 / frames,
        covered as f64 / frames
    );
}

/// A dispatch of the structure builder was just recorded in `list`:
/// `VICTORY_BVH_ORDER=1`, everything recorded so far is done, and seen,
/// before what follows (a line every five seconds says how many); else, with
/// [`builder_barrier`], a UAV barrier: the builder's writes are seen by what
/// follows (with `batch`, owed: [`Barrier::Batch`]).
pub(crate) fn order_after(list: &HostList) {
    if !order() {
        match builder_barrier() {
            Barrier::Off => {}
            Barrier::Each => {
                // SAFETY: an open list (a dispatch was just recorded in it);
                // a barrier that names no resource.
                unsafe { list.list.ResourceBarrier(&[uav_barrier()]) };
            }
            Barrier::Batch => {
                // (One owed at a time: a dispatch's title call recorded the
                // one before it.)
                list.owe_bvh();
                OWED[0].fetch_add(1, Relaxed);
                owed_line();
            }
        }
        return;
    }
    let Some(host) = host() else { return };
    // SAFETY: an open list: a dispatch was just recorded in it.
    unsafe { crate::host::wait_for_recorded(host, &list.list) };
    static N: AtomicU64 = AtomicU64::new(0);
    static LAST: AtomicU64 = AtomicU64::new(0);
    static FRAME: AtomicU64 = AtomicU64::new(0);
    static START: OnceLock<std::time::Instant> = OnceLock::new();
    N.fetch_add(1, Relaxed);
    let now = START
        .get_or_init(std::time::Instant::now)
        .elapsed()
        .as_millis() as u64;
    let last = LAST.load(Relaxed);
    if now >= last + (EVERY * 1000.0) as u64
        && LAST.compare_exchange(last, now, Relaxed, Relaxed).is_ok()
    {
        let frame = crate::frame::current();
        let frames = frame.saturating_sub(FRAME.swap(frame, Relaxed)).max(1);
        let n = N.swap(0, Relaxed);
        tracing::info!(
            "bvh order (VICTORY_BVH_ORDER): {n} full barriers after the builder's dispatches since the last line, {:.0} a frame",
            n as f64 / frames as f64
        );
    }
}

/// What an extent known is, the least first (a page in two is the greater).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(super) enum Kind {
    /// Up to [`BUILT`] bytes from a root view of the builder outside buffers
    /// (its inputs and scratch memory; 256 KiB of it made ready, [`VIEW`]),
    /// cut at the next structure.
    Named,
    /// ReloadTriangles' and LoadTriangles' vertex and index buffers, and
    /// ReloadTriangles' descriptions.
    Geometry,
    /// LoadInstances' array (of descriptions, or of pointers and the
    /// descriptions they point at).
    Instances,
    /// A view the builder was given to write.
    Built,
    /// A bottom level LoadInstances' descriptions name.
    Blas,
    /// A packed structure the builder came to.
    Packed,
}

const KINDS: [Kind; 6] = [
    Kind::Named,
    Kind::Geometry,
    Kind::Instances,
    Kind::Built,
    Kind::Blas,
    Kind::Packed,
];

impl Kind {
    fn name(self) -> &'static str {
        match self {
            Kind::Named => "root views",
            Kind::Geometry => "geometry",
            Kind::Instances => "instance arrays",
            Kind::Built => "views written",
            Kind::Blas => "bottom levels",
            Kind::Packed => "packed",
        }
    }

    /// A structure (a bound on the one before it), not an input.
    fn structure(self) -> bool {
        matches!(self, Kind::Built | Kind::Blas | Kind::Packed)
    }
}

struct Extent {
    len: u64,
    kind: Kind,
    /// Its length is known (else a bound).
    sized: bool,
    /// The frame it was last named in, and the one its pages were last noted.
    frame: u64,
    paged: Option<u64>,
}

/// Structures and inputs of the builder known by address.
#[derive(Default)]
pub(super) struct Known {
    extents: BTreeMap<u64, Extent>,
    /// By page: the greatest kind of extent it is in, and the frame noted.
    pages: HashMap<u64, (Kind, u64)>,
    pruned: Option<u64>,
    /// Sizes asked of the builder: the frame, where it stores it, the
    /// structure, what was there then.
    asked: Vec<(u64, u64, u64, u64)>,
    /// By structure, the size its program stored.
    sizes: HashMap<u64, u64>,
    /// LoadTriangles: by index range, its greatest index and the frame it
    /// was read.
    greatest: HashMap<(u64, u64), (Option<u64>, u64)>,
    pub(super) tally: Tally,
}

/// Since the last report line.
#[derive(Default)]
pub(super) struct Tally {
    from: Option<(std::time::Instant, u64)>,
    /// Faults: served by kind of extent, refused (outside), inside but given
    /// no place (`map` said no: the 3 GiB held, no arena, not the title's).
    served: [u64; KINDS.len()],
    refused: u64,
    unplaced: u64,
    /// Extents not noted for want of room.
    full: u64,
    /// Bottom levels named (each once a dispatch); by where the size came
    /// from: a packed header, the registry, a bound; packed in title memory
    /// but not come to by the builder yet (left out).
    blases: u64,
    sized_by: [u64; 3],
    not_come: u64,
    /// Geometry: ReloadTriangles dispatches, descriptions read, of them with
    /// the triangles bounded by their packed structure's size.
    reloads: u64,
    geometries: u64,
    bounded: u64,
    /// LoadTriangles dispatches.
    loads: u64,
    /// Views written made ready by the size known; sizes the builder stored.
    written_sized: u64,
    sizes_learned: u64,
    /// Pages that came for AHEAD.
    came: u64,
    /// The mark: pages marked, merges and young takes left out, pages kept
    /// from `gone`.
    marked: u64,
    pub(super) merges_kept: u64,
    pub(super) young_kept: u64,
    pub(super) gone_kept: u64,
}

impl Known {
    /// `[start, start + len)` is of `kind` (`sized`: the length is known,
    /// else a bound), named in `frame`. A known length replaces a bound; a
    /// bound only grows one.
    pub(super) fn note(&mut self, start: u64, len: u64, kind: Kind, sized: bool, frame: u64) {
        let len = len.clamp(1, PACKED);
        if !self.extents.contains_key(&start) && !self.room(frame) {
            self.tally.full += 1;
            return;
        }
        let e = self.extents.entry(start).or_insert(Extent {
            len,
            kind,
            sized,
            frame,
            paged: None,
        });
        let changed = if sized {
            let changed = !e.sized || e.len != len;
            (e.len, e.sized) = (len, true);
            changed
        } else if !e.sized && len > e.len {
            e.len = len;
            true
        } else {
            false
        };
        e.kind = e.kind.max(kind);
        e.frame = frame;
        if !changed && e.paged.is_some_and(|p| p + REFRESH > frame) {
            return;
        }
        e.paged = Some(frame);
        let (len, kind) = (e.len, e.kind);
        for page in start / PAGE..=(start + len - 1) / PAGE {
            let k = match self.pages.get(&page) {
                Some(&(k, f)) if f + AGE > frame => k.max(kind),
                _ => kind,
            };
            self.pages.insert(page, (k, frame));
        }
    }

    /// Room for another extent: those not named for [`AGE`] frames go first
    /// (once a frame at most).
    fn room(&mut self, frame: u64) -> bool {
        let fits = |k: &Known| k.extents.len() < EXTENTS_MOST && k.pages.len() < PAGES_MOST;
        if fits(self) {
            return true;
        }
        if self.pruned != Some(frame) {
            self.pruned = Some(frame);
            self.extents.retain(|_, e| e.frame + AGE > frame);
            self.pages.retain(|_, p| p.1 + AGE > frame);
        }
        fits(self)
    }

    /// The kind of extent `page` is in, if it is in one named lately.
    pub(super) fn kind_of(&self, page: u64, frame: u64) -> Option<Kind> {
        self.pages
            .get(&page)
            .filter(|p| p.1 + AGE > frame)
            .map(|p| p.0)
    }

    /// The length of the structure at `start`, if it is known.
    pub(super) fn size_of(&self, start: u64) -> Option<u64> {
        self.extents.get(&start).filter(|e| e.sized).map(|e| e.len)
    }

    /// `bound` bytes from `start`, cut at the next structure known.
    pub(super) fn capped(&self, start: u64, bound: u64, frame: u64) -> u64 {
        let bound = bound.max(1);
        let next = self
            .extents
            .range(start + 1..start.saturating_add(bound))
            .find(|(_, e)| e.kind.structure() && e.frame + AGE > frame)
            .map(|(&at, _)| at);
        next.map_or(bound, |at| bound.min(at - start))
    }

    /// (`VICTORY_BVH_TITLE_WRITES`.) Whether `[from, to)` overlaps a
    /// structure known (a view written, a bottom level, a packed one) named
    /// lately; of those starting up to [`PACKED`] before, the nearest 4,096.
    pub(super) fn structure_over(&self, from: u64, to: u64, frame: u64) -> bool {
        self.extents
            .range(from.saturating_sub(PACKED)..to)
            .rev()
            .take(4096)
            .any(|(&start, e)| start + e.len > from && e.kind.structure() && e.frame + AGE > frame)
    }

    /// The packed structure at `start` is gone ([`Memory::gone`]).
    pub(super) fn forget_packed(&mut self, start: u64, len: u64) {
        if self
            .extents
            .get(&start)
            .is_some_and(|e| e.kind == Kind::Packed)
        {
            self.extents.remove(&start);
        }
        for page in start / PAGE..=(start + len.max(1) - 1) / PAGE {
            if self.pages.get(&page).is_some_and(|p| p.0 == Kind::Packed) {
                self.pages.remove(&page);
            }
        }
    }

    /// The builder's program of a structure's size was given `structure`
    /// and stores its compacted size at `at`.
    fn asked(&mut self, frame: u64, at: u64, structure: u64) {
        if self.asked.len() >= ASKED_MOST {
            self.asked.remove(0);
        }
        self.asked.push((frame, at, structure, value(at)));
    }

    /// Sizes that came back to title memory since they were asked
    /// (`VICTORY_BVH_TRACE`'s rule: what is there changed); once a frame.
    fn look(&mut self, frame: u64) {
        let mut i = 0;
        while i < self.asked.len() {
            let (then, at, structure, was) = self.asked[i];
            let now = value(at);
            if now == was && frame <= then + WAIT {
                i += 1;
                continue;
            }
            if now != was && (64..=PACKED).contains(&now) {
                if self.sizes.len() >= SIZES_MOST {
                    self.sizes.clear();
                }
                self.sizes.insert(structure, now);
                self.tally.sizes_learned += 1;
            }
            self.asked.swap_remove(i);
        }
    }
}

/// Eight bytes of title memory.
fn value(at: u64) -> u64 {
    let mut b = [0u8; 8];
    crate::host::copy_mapped(b.as_mut_ptr(), at as *const u8, 8, false);
    u64::from_le_bytes(b)
}

/// The vertex formats ReloadTriangles reads (its code compares byte 28 of a
/// description with these DXGI formats: R32G32B32_FLOAT, R32G32_FLOAT,
/// R16G16B16A16_FLOAT, R16G16_FLOAT, R16G16B16A16_UNORM, R16G16_UNORM,
/// R16G16B16A16_SNORM, R16G16_SNORM, R10G10B10A2_UNORM, R8G8B8A8_UNORM,
/// R8G8B8A8_SNORM, R8G8_UNORM, R8G8_SNORM) and the index formats (byte 30:
/// R32_UINT, 12 bytes a triangle at byte 12 t; R16_UINT, 6 at 6 t; 53, the
/// console's own, read through a table at the buffer's start; anything else
/// none: vertices 3 t to 3 t + 2).
const VERTEX_FORMATS: [u16; 13] = [6, 16, 10, 34, 11, 35, 13, 37, 24, 28, 31, 49, 51];
const INDEX_FORMATS: [u16; 4] = [0, 42, 57, 53];

/// A geometry description ReloadTriangles reads (32 bytes, root view 5, by
/// the geometry's number): the vertex buffer's address at byte 0, the index
/// buffer's at 8, the vertex stride in the low 15 bits of byte 24, the vertex
/// format at 28, the index format at 30. No counts: those are the leaves'.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Geometry {
    vertices: u64,
    indices: u64,
    stride: u32,
    index_format: u16,
}

impl Geometry {
    fn of(d: &[u8]) -> Option<Geometry> {
        let q = |at: usize| u64::from_le_bytes(d[at..at + 8].try_into().unwrap_or_default());
        let h = |at: usize| u16::from_le_bytes(d[at..at + 2].try_into().unwrap_or_default());
        let (vertices, indices) = (q(0), q(8));
        let stride = u32::from_le_bytes(d[24..28].try_into().unwrap_or_default()) & 0x7FFF;
        let (vertex_format, index_format) = (h(28), h(30));
        let address = |a: u64| (1 << 32..1 << 40).contains(&a);
        let indexed = index_format != 0;
        (address(vertices)
            && stride > 0
            && VERTEX_FORMATS.contains(&vertex_format)
            && INDEX_FORMATS.contains(&index_format)
            && (!indexed || address(indices)))
        .then_some(Geometry {
            vertices,
            indices,
            stride,
            index_format,
        })
    }
}

/// The ranges of title memory ReloadTriangles reads of the geometry
/// descriptions `descriptions` (32 bytes each, up to the first that is not
/// one, at most [`GEOMETRIES`]), with `triangles` a bound on any triangle's
/// number (the packed structure's 64-byte nodes: a leaf is one); and how many
/// descriptions. A range ends where another buffer the descriptions name
/// starts (buffers do not overlap), at the latest [`GEOMETRY`] bytes on where
/// nothing bounds it, [`GEOMETRY_MOST`] where something does.
pub(super) fn geometry_ranges(
    descriptions: &[u8],
    triangles: Option<u64>,
) -> (Vec<(u64, u64)>, usize) {
    let all: Vec<Geometry> = descriptions
        .chunks_exact(32)
        .take(GEOMETRIES)
        .map_while(Geometry::of)
        .collect();
    let mut starts: Vec<u64> = all.iter().map(|g| g.vertices).collect();
    starts.extend(
        all.iter()
            .filter(|g| g.index_format != 0)
            .map(|g| g.indices),
    );
    let cap = |start: u64, len: u64| {
        let len = len.clamp(1, GEOMETRY_MOST);
        starts
            .iter()
            .filter(|&&s| s > start)
            .map(|&s| s - start)
            .min()
            .map_or(len, |gap| len.min(gap))
    };
    let mut ranges = Vec::new();
    for g in &all {
        let per = match g.index_format {
            42 => Some(12),
            57 => Some(6),
            _ => None,
        };
        if g.index_format != 0 {
            let len = per.zip(triangles).map_or(GEOMETRY, |(per, t)| per * t);
            ranges.push((g.indices, cap(g.indices, len)));
        }
        // Vertices: of 16-bit indices at most 65,536; without indices three
        // a triangle; else not known.
        let count = match g.index_format {
            57 => Some(1 << 16),
            0 => triangles.map(|t| 3 * t),
            _ => None,
        };
        let len = count.map_or(GEOMETRY, |n| n * u64::from(g.stride));
        ranges.push((g.vertices, cap(g.vertices, len)));
    }
    (ranges, all.len())
}

/// The ranges of title memory a LoadTriangles dispatch reads ([`LOAD_TRIANGLES`];
/// `words` its root constants 6, 7, 8 and 12): the index buffer's (exact, but for the
/// console's own format, [`GEOMETRY`]) and the vertex buffer's: of 16- and
/// 32-bit indices up to the greatest index `greatest` finds in the index
/// range (`(start, len, bytes an index)`; none: 65,536 vertices of 16-bit
/// ones, else [`GEOMETRY`] bytes), without indices three a triangle; cut where
/// the index buffer starts, [`GEOMETRY_MOST`] at most.
pub(super) fn load_ranges(
    vertices: u64,
    indices: u64,
    words: [u32; 4],
    greatest: impl FnOnce(u64, u64, u64) -> Option<u64>,
) -> Vec<(u64, u64)> {
    let [stride, offset, triangles, format] = words.map(u64::from);
    let (stride, format) = (stride & 0x7FFF, format >> 16 & 7);
    let address = |a: u64| (1 << 32..1 << 40).contains(&a);
    if triangles == 0 || stride == 0 || !address(vertices) {
        return Vec::new();
    }
    let mut ranges = Vec::new();
    // (Of 16-bit indices from the byte offset in constant 7.)
    let index = match format {
        2 => Some((indices, 12)),
        1 => Some((indices + offset, 6)),
        _ => None,
    };
    let mut count = (format != 4).then_some(3 * triangles);
    if let Some((start, per)) = index.filter(|_| address(indices)) {
        let len = (per * triangles).min(GEOMETRY_MOST);
        ranges.push((start, len));
        count = greatest(start, len, per / 3)
            .map(|g| g + 1)
            .or((per == 6).then_some(1 << 16));
    } else if format == 4 && address(indices) {
        ranges.push((indices, GEOMETRY));
    } else if matches!(format, 1 | 2) {
        // Indexed, without an index buffer: not known.
        count = None;
    }
    let mut len = count
        .map_or(GEOMETRY, |n| n * stride)
        .clamp(1, GEOMETRY_MOST);
    if indices > vertices && address(indices) {
        len = len.min(indices - vertices);
    }
    ranges.push((vertices, len));
    ranges
}

/// The greatest index of `bytes` (indices of `size` bytes, 2 or 4).
fn greatest_index(bytes: &[u8], size: u64) -> Option<u64> {
    match size {
        4 => bytes
            .chunks_exact(4)
            .map(|i| u64::from(u32::from_le_bytes(i.try_into().unwrap_or_default())))
            .max(),
        2 => bytes
            .chunks_exact(2)
            .map(|i| u64::from(u16::from_le_bytes(i.try_into().unwrap_or_default())))
            .max(),
        _ => None,
    }
}

/// The descriptions a LoadInstances dispatch reads (64 bytes each), as
/// title memory has them now: the array itself, or for an array of
/// pointers those at its first [`POINTED_MOST`] pointers; and the pointers.
pub(super) fn instance_descriptions(i: Instances) -> (Vec<u8>, Vec<u64>) {
    let len = i.bytes();
    let mut bytes = vec![0u8; len as usize];
    crate::host::copy_mapped(
        bytes.as_mut_ptr(),
        i.address as *const u8,
        len as usize,
        false,
    );
    if !i.pointers {
        return (bytes, Vec::new());
    }
    let mut descs = vec![0u8; bytes.len().min(POINTED_MOST * 8) * 8];
    let mut pointers = Vec::new();
    for (p, d) in bytes.chunks_exact(8).zip(descs.chunks_exact_mut(64)) {
        let at = u64::from_le_bytes(p.try_into().unwrap_or_default());
        if at != 0 {
            crate::host::copy_mapped(d.as_mut_ptr(), at as *const u8, 64, false);
            pointers.push(at);
        }
    }
    (descs, pointers)
}

impl Memory {
    /// Once a frame: sizes that came, and the report.
    pub(super) fn known_frame(&mut self) {
        self.known.look(self.frame);
        self.report_known();
    }

    /// A dispatch of the builder: its program of a structure's size (the
    /// compacted size, mode 1), or a copy to a place of the size it stored
    /// (32 threads, two views written: from, to; `VICTORY_BVH_TRACE`'s
    /// rule), whose destination is then known to be that big.
    pub(super) fn sizes_named(
        &mut self,
        written: &[u64],
        constants: &[u32],
        threads: Option<[u32; 3]>,
    ) {
        if asks_size(written, constants, threads)
            && let ([lo, hi, 1, ..], Some(&at)) = (constants, written.first())
        {
            self.known
                .asked(self.frame, at, u64::from(*lo) | u64::from(*hi) << 32);
        }
        if threads == Some([32, 1, 1])
            && let [from, to] = *written
            && [from, to]
                .iter()
                .all(|&a| a >= 1 << 32 && crate::shadow::in_buffer(a, 1).is_none())
            && let Some(&size) = self.known.sizes.get(&from)
        {
            self.known.note(to, size, Kind::Built, true, self.frame);
        }
    }

    /// How many bytes of a view the builder writes at `at` are made ready:
    /// with AHEAD the structure's size where it is known, else [`BUILT`].
    pub(super) fn written_len(&mut self, at: u64) -> u64 {
        match self.known.size_of(at).filter(|_| ahead()) {
            Some(len) => {
                self.known.tally.written_sized += 1;
                len
            }
            None => BUILT,
        }
    }

    /// A view the builder writes at `at`, `len` bytes of it made ready: it
    /// is known (its size, else [`BUILT`] cut at the next structure), and
    /// the pages of that held are marked as the builder's.
    pub(super) fn built(&mut self, at: u64, len: u64) {
        let (extent, sized) = match self.known.size_of(at) {
            Some(size) => (size, true),
            None => (self.known.capped(at, len, self.frame), false),
        };
        self.known.note(at, extent, Kind::Built, sized, self.frame);
        for page in at / PAGE..=(at + extent - 1) / PAGE {
            if let Some(held) = self.pages.get_mut(&page)
                && !held.wrote
            {
                held.wrote = true;
                self.known.tally.marked += 1;
            }
        }
    }

    /// A packed structure the builder came to (`len` bytes at `at`).
    pub(super) fn packed_known(&mut self, at: u64, len: u64) {
        self.known.note(at, len, Kind::Packed, true, self.frame);
    }

    /// The bytes of the bottom level at `at` (a packed header: 0; the
    /// registry: 1; a bound: 2), none while title memory has it packed and
    /// the builder has not come to it (its card copy is not unpacked yet).
    fn blas_len(&self, at: u64) -> Option<(u64, usize)> {
        if let Some(p) = self.packed.get(&at) {
            return Some((p.len, 0));
        }
        // (Before title memory is read: a compacted copy's size.)
        if let Some(len) = self.known.size_of(at) {
            return Some((len, 1));
        }
        if self.packed_at(at).is_some() {
            return None;
        }
        Some((self.known.capped(at, BLAS, self.frame), 2))
    }

    /// A LoadInstances dispatch: its array, and the bottom levels its
    /// descriptions name (the instance mask set, an address from 4 GiB on 256
    /// bytes), are known; with AHEAD made ready whole.
    pub(super) fn instances_named(&mut self, i: Instances) {
        let frame = self.frame;
        let (descs, pointers) = instance_descriptions(i);
        self.known
            .note(i.address, i.bytes(), Kind::Instances, true, frame);
        for &p in &pointers {
            self.known.note(p, 64, Kind::Instances, true, frame);
        }
        let mut seen = HashSet::new();
        let mut runs = Vec::new();
        for d in descs.chunks_exact(64) {
            let at = u64::from_le_bytes(d[56..64].try_into().unwrap_or_default());
            if d[51] == 0 || at & 0xFF != 0 || !(1 << 32..1 << 40).contains(&at) || !seen.insert(at)
            {
                continue;
            }
            self.known.tally.blases += 1;
            let Some((len, how)) = self.blas_len(at) else {
                self.known.tally.not_come += 1;
                continue;
            };
            self.known.tally.sized_by[how] += 1;
            self.known.note(at, len, Kind::Blas, how < 2, frame);
            runs.push((at / PAGE, (at + len - 1) / PAGE + 1));
        }
        if ahead() {
            self.ready_instances(i);
            self.known.tally.came += self.ready_runs(runs);
        }
    }

    /// A dispatch of a program that reads geometry ([`Inputs`]): the index
    /// and vertex buffers it reads are known; with AHEAD made ready.
    pub(super) fn inputs_named(&mut self, inputs: Inputs) {
        match inputs {
            Inputs::Reload {
                structure,
                descriptions,
            } => self.geometry_named(structure, descriptions),
            Inputs::Load {
                vertices,
                indices,
                words,
            } => {
                let frame = self.frame;
                let cache = &mut self.known.greatest;
                let ranges = load_ranges(vertices, indices, words, |start, len, size| {
                    if let Some(&(g, then)) = cache.get(&(start, len))
                        && then + AGE > frame
                    {
                        return g;
                    }
                    let mut bytes = vec![0u8; len as usize];
                    crate::host::copy_mapped(
                        bytes.as_mut_ptr(),
                        start as *const u8,
                        bytes.len(),
                        false,
                    );
                    let g = greatest_index(&bytes, size);
                    if cache.len() >= GREATEST_MOST {
                        cache.clear();
                    }
                    cache.insert((start, len), (g, frame));
                    g
                });
                self.known.tally.loads += 1;
                let mut runs = Vec::new();
                for &(start, len) in &ranges {
                    self.known.note(start, len, Kind::Geometry, false, frame);
                    runs.push((start / PAGE, (start + len - 1) / PAGE + 1));
                }
                if ahead() {
                    self.known.tally.came += self.ready_runs(runs);
                }
            }
        }
    }

    /// A root view of the builder outside buffers, not a packed structure:
    /// known up to [`BUILT`] bytes on, cut at the next structure.
    pub(super) fn view_named(&mut self, at: u64) {
        let len = self.known.capped(at, BUILT, self.frame);
        self.known.note(at, len, Kind::Named, false, self.frame);
    }

    /// A ReloadTriangles dispatch (`structure`: root view 4, the packed
    /// structure; `descriptions`: root view 5).
    fn geometry_named(&mut self, structure: u64, descriptions: u64) {
        let frame = self.frame;
        let mut bytes = vec![0u8; GEOMETRIES * 32];
        crate::host::copy_mapped(
            bytes.as_mut_ptr(),
            descriptions as *const u8,
            bytes.len(),
            false,
        );
        let nodes = self
            .packed
            .get(&structure)
            .map(|p| p.len)
            .or_else(|| self.packed_at(structure).map(|p| p.0));
        let (ranges, n) = geometry_ranges(&bytes, nodes.map(|len| len / 64));
        let t = &mut self.known.tally;
        t.reloads += 1;
        t.geometries += n as u64;
        if nodes.is_some() {
            t.bounded += n as u64;
        }
        if n > 0 {
            self.known
                .note(descriptions, n as u64 * 32, Kind::Geometry, true, frame);
        }
        let mut runs = Vec::new();
        for &(start, len) in &ranges {
            self.known.note(start, len, Kind::Geometry, false, frame);
            runs.push((start / PAGE, (start + len - 1) / PAGE + 1));
        }
        if ahead() {
            self.known.tally.came += self.ready_runs(runs);
        }
    }

    /// [`Memory::map`] of the pages of `runs` (first, end; joined where they
    /// touch), past any that is not the title's, and [`Memory::bring`] of
    /// those with a place: what the title wrote there since they were taken
    /// goes up. Stops once no page can be had (the 3 GiB held, no arena).
    /// How many pages came.
    fn ready_runs(&mut self, mut runs: Vec<(u64, u64)>) -> u64 {
        runs.sort_unstable();
        let mut joined: Vec<(u64, u64)> = Vec::new();
        for (first, end) in runs {
            match joined.last_mut() {
                Some(last) if first <= last.1 => last.1 = last.1.max(end),
                _ => joined.push((first, end)),
            }
        }
        let before = self.pages.len();
        'runs: for (first, end) in joined {
            let mut from = first;
            for page in first..end {
                self.why = None;
                if self.map(page) {
                    continue;
                }
                if from < page {
                    self.bring(from, page);
                }
                from = page + 1;
                if matches!(self.why, Some(Why::Most | Why::NoArena)) {
                    break 'runs;
                }
            }
            if from < end {
                self.bring(from, end);
            }
        }
        self.pages.len().saturating_sub(before) as u64
    }

    /// `VICTORY_BVH_KNOWN=1`: a page a shader faulted on, without a copy:
    /// served if it is in an extent known; whether it was.
    pub(super) fn serve_known(&mut self, page: u64) -> bool {
        let Some(kind) = self.known.kind_of(page, self.frame) else {
            self.known.tally.refused += 1;
            return false;
        };
        self.why = None;
        if !self.map(page) {
            self.known.tally.unplaced += 1;
            return false;
        }
        self.bring(page, page + 1);
        self.known.tally.served[kind as usize] += 1;
        true
    }

    /// Every five seconds or so, a line of what was known, served and made
    /// ready.
    fn report_known(&mut self) {
        let now = std::time::Instant::now();
        let (since, frame) = *self.known.tally.from.get_or_insert((now, self.frame));
        if now.duration_since(since).as_secs_f64() < EVERY {
            return;
        }
        let frames = self.frame.wrapping_sub(frame).max(1) as f64;
        let t = std::mem::take(&mut self.known.tally);
        let served: Vec<String> = KINDS
            .iter()
            .map(|k| format!("{} {}", k.name(), t.served[*k as usize]))
            .collect();
        tracing::info!(
            "bvh known (VICTORY_BVH_KNOWN {}, VICTORY_BVH_AHEAD {}) since the last line: faults served inside {} ({:.1} a frame), \
             refused outside {} ({:.1} a frame), inside but given no place {}; bottom levels named {} (size from a packed header {}, \
             the registry {}, a bound {}; packed and not come to yet, left out {}); ReloadTriangles {} with {} geometry descriptions \
             ({} bounded by their structure), LoadTriangles {}; views written made ready by their size {}; sizes the builder stored {}; pages that came \
             up front {}; builder-wrote pages marked {}, merges left out {}, young takes left out {}, kept from gone {}; known now {} \
             extents, {} pages, {} sizes ({} not noted for room)",
            u8::from(known()),
            u8::from(ahead()),
            served.join(", "),
            t.served.iter().sum::<u64>() as f64 / frames,
            t.refused,
            t.refused as f64 / frames,
            t.unplaced,
            t.blases,
            t.sized_by[0],
            t.sized_by[1],
            t.sized_by[2],
            t.not_come,
            t.reloads,
            t.geometries,
            t.bounded,
            t.loads,
            t.written_sized,
            t.sizes_learned,
            t.came,
            t.marked,
            t.merges_kept,
            t.young_kept,
            t.gone_kept,
            self.known.extents.len(),
            self.known.pages.len(),
            self.known.sizes.len(),
            t.full
        );
        self.known.tally.from = Some((now, self.frame));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn description(
        vertices: u64,
        indices: u64,
        stride: u32,
        vertex_format: u16,
        index_format: u16,
    ) -> [u8; 32] {
        let mut d = [0u8; 32];
        d[0..8].copy_from_slice(&vertices.to_le_bytes());
        d[8..16].copy_from_slice(&indices.to_le_bytes());
        d[24..28].copy_from_slice(&stride.to_le_bytes());
        d[28..30].copy_from_slice(&vertex_format.to_le_bytes());
        d[30..32].copy_from_slice(&index_format.to_le_bytes());
        d
    }

    #[test]
    fn geometry_descriptions_give_their_buffers() {
        // R32G32B32_FLOAT, stride 12 (with the flag in bit 15), R32_UINT
        // indices after the vertices; triangles bounded at 1,000.
        let mut d = description(0x5_0000_0000, 0x5_0010_0000, 12 | 0x8000, 6, 42).to_vec();
        // Then 16-bit indices, its vertices far away.
        d.extend(description(0x6_0000_0000, 0x5_0020_0000, 16, 10, 57));
        // Then one that is not a description: the list ends there.
        d.extend([0u8; 32]);
        d.extend(description(0x7_0000_0000, 0, 12, 6, 0));
        let (ranges, n) = geometry_ranges(&d, Some(1000));
        assert_eq!(n, 2);
        assert_eq!(
            ranges,
            vec![
                // Indices: 12 bytes a triangle; vertices: not known, a bound
                // cut where its own indices start.
                (0x5_0010_0000, 12_000),
                (0x5_0000_0000, 0x10_0000),
                // 16-bit: 6 a triangle; at most 65,536 vertices of 16 bytes,
                // cut at nothing (16 MiB at most).
                (0x5_0020_0000, 6000),
                (0x6_0000_0000, 1 << 20),
            ]
        );
        // Without a bound on triangles: GEOMETRY bytes each, cut by the next
        // buffer.
        let (ranges, _) = geometry_ranges(&d, None);
        assert_eq!(ranges[0], (0x5_0010_0000, GEOMETRY));
        assert_eq!(ranges[1], (0x5_0000_0000, 0x10_0000));
        // No indices: three vertices a triangle.
        let (ranges, n) = geometry_ranges(&description(0x7_0000_0000, 0, 12, 6, 0), Some(10));
        assert_eq!((ranges, n), (vec![(0x7_0000_0000, 360)], 1));
    }

    #[test]
    fn load_triangles_reads_its_buffers_by_its_constants() {
        let (vertices, indices) = (0x5_0000_0000, 0x5_0080_0000);
        let format = |f: u32| f << 16;
        // 32-bit indices, stride 12 (flag in bit 15, format in the high
        // half), 1,000 triangles: 12,000 bytes of indices; vertices up to
        // the greatest index found there.
        let mut asked = None;
        let r = load_ranges(
            vertices,
            indices,
            [12 | 0x8000 | 1 << 16, 0, 1000, format(2)],
            |s, l, b| {
                asked = Some((s, l, b));
                Some(4999)
            },
        );
        assert_eq!(asked, Some((indices, 12_000, 4)));
        assert_eq!(r, vec![(indices, 12_000), (vertices, 5000 * 12)]);
        // 16-bit from the byte offset in constant 7; none found: 65,536.
        let r = load_ranges(vertices, indices, [16, 64, 10, format(1)], |_, _, b| {
            assert_eq!(b, 2);
            None
        });
        assert_eq!(r, vec![(indices + 64, 60), (vertices, (1 << 16) * 16)]);
        // A greatest index past all reason: cut where the indices start.
        let r = load_ranges(vertices, indices, [16, 0, 10, format(2)], |_, _, _| {
            Some(u64::from(u32::MAX))
        });
        assert_eq!(r[1], (vertices, 0x80_0000));
        // No indices: three vertices a triangle; the index view not looked at.
        let r = load_ranges(
            vertices,
            0,
            [12, 0, 10, format(0)],
            |_, _, _| unreachable!(),
        );
        assert_eq!(r, vec![(vertices, 360)]);
        // The console's own: a bound on both.
        let r = load_ranges(
            vertices,
            indices,
            [12, 0, 10, format(4)],
            |_, _, _| unreachable!(),
        );
        assert_eq!(r, vec![(indices, GEOMETRY), (vertices, GEOMETRY)]);
        // Nothing to draw, no stride, no vertex buffer: nothing.
        assert!(load_ranges(vertices, indices, [12, 0, 0, format(2)], |_, _, _| None).is_empty());
        assert!(load_ranges(vertices, indices, [0, 0, 10, format(2)], |_, _, _| None).is_empty());
        assert!(load_ranges(0, indices, [12, 0, 10, format(2)], |_, _, _| None).is_empty());
        assert_eq!(greatest_index(&[1, 0, 9, 0, 3, 0], 2), Some(9));
        assert_eq!(
            greatest_index(&[1, 0, 0, 1, 3, 0, 0, 0], 4),
            Some(0x0100_0001)
        );
    }

    #[test]
    fn a_geometry_description_is_checked() {
        let ok = description(0x5_0000_0000, 0x5_0010_0000, 12, 6, 42);
        assert!(Geometry::of(&ok).is_some());
        // Below 4 GiB, no stride, an unknown vertex or index format, indexed
        // without an index buffer.
        assert!(Geometry::of(&description(0x5000_0000, 0x5_0010_0000, 12, 6, 42)).is_none());
        assert!(Geometry::of(&description(0x5_0000_0000, 0x5_0010_0000, 0x8000, 6, 42)).is_none());
        assert!(Geometry::of(&description(0x5_0000_0000, 0x5_0010_0000, 12, 2, 42)).is_none());
        assert!(Geometry::of(&description(0x5_0000_0000, 0x5_0010_0000, 12, 6, 41)).is_none());
        assert!(Geometry::of(&description(0x5_0000_0000, 0, 12, 6, 57)).is_none());
        // Not indexed: the index buffer is not looked at.
        assert!(Geometry::of(&description(0x5_0000_0000, 0, 12, 6, 0)).is_some());
    }

    #[test]
    fn extents_are_known_by_page_and_age() {
        let mut k = Known::default();
        let at = 0x5_0000_0100;
        k.note(at, 3 * PAGE, Kind::Built, false, 10);
        // Four pages (it starts 256 bytes into the first).
        for page in at / PAGE..at / PAGE + 4 {
            assert_eq!(k.kind_of(page, 10), Some(Kind::Built));
        }
        assert_eq!(k.kind_of(at / PAGE + 4, 10), None);
        assert_eq!(k.size_of(at), None);
        // A bottom level at the same place: the greater kind; a known size
        // replaces the bound.
        k.note(at, 64, Kind::Blas, true, 20);
        assert_eq!(k.size_of(at), Some(64));
        assert_eq!(k.kind_of(at / PAGE, 20), Some(Kind::Blas));
        // A smaller bound does not shrink a known size, nor does it grow it.
        k.note(at, 2 * PAGE, Kind::Built, false, 21);
        assert_eq!(k.size_of(at), Some(64));
        // Not named for AGE frames: not known.
        assert_eq!(k.kind_of(at / PAGE, 20 + AGE), None);
        // A bound is cut at the next structure, not at an input.
        k.note(at + 0x2_0000, 64, Kind::Geometry, false, 30);
        assert_eq!(k.capped(at, BLAS, 30), BLAS);
        k.note(at + 0x3_0000, 64, Kind::Blas, false, 30);
        assert_eq!(k.capped(at, BLAS, 30), 0x3_0000);
        assert_eq!(k.capped(at, BLAS, 30 + AGE), BLAS);
        // A packed structure gone: its own pages are forgotten.
        k.note(0x6_0000_0000, PAGE + 1, Kind::Packed, true, 40);
        k.forget_packed(0x6_0000_0000, PAGE + 1);
        assert_eq!(k.kind_of(0x6_0000_0000 / PAGE, 40), None);
        assert_eq!(k.kind_of(0x6_0000_0000 / PAGE + 1, 40), None);
    }

    #[test]
    fn the_builder_barrier_switch_is_read() {
        assert_eq!(parse_barrier(None), Barrier::Each);
        assert_eq!(parse_barrier(Some("1")), Barrier::Each);
        assert_eq!(parse_barrier(Some(" 0 ")), Barrier::Off);
        assert_eq!(parse_barrier(Some("batch")), Barrier::Batch);
        assert_eq!(parse_barrier(Some("Batch ")), Barrier::Batch);
        assert_eq!(parse_barrier(Some("yes")), Barrier::Each);
    }

    /// An owed barrier is added to the title's call unless the title's holds
    /// a UAV barrier on everything; none is added when nothing is owed.
    #[test]
    fn an_owed_barrier_joins_or_is_covered() {
        assert!(!bvh_owed_merged(false, false));
        assert!(!bvh_owed_merged(false, true));
        assert!(bvh_owed_merged(true, false));
        assert!(!bvh_owed_merged(true, true));
    }

    #[test]
    fn a_range_is_over_a_structure_not_an_input() {
        let mut k = Known::default();
        let at = 0x5_0000_0100;
        k.note(at, 0x2000, Kind::Built, true, 10);
        k.note(at + 0x10_0000, 0x1000, Kind::Geometry, false, 10);
        assert!(k.structure_over(at + 0x1000, at + 0x1010, 10));
        // Touching its start, its end; past it.
        assert!(k.structure_over(at - 4, at + 4, 10));
        assert!(!k.structure_over(at - 4, at, 10));
        assert!(!k.structure_over(at + 0x2000, at + 0x2010, 10));
        // Geometry is an input; an old structure is not known.
        assert!(!k.structure_over(at + 0x10_0000, at + 0x10_0010, 10));
        assert!(!k.structure_over(at + 0x1000, at + 0x1010, 10 + AGE));
    }
}
