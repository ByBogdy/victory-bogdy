//! Title memory by address, for translated shaders that read and write
//! through raw 40-bit addresses (`victory_shader::emit::SLOT_MEMORY`: the
//! console's ray-tracing structure builder and the programs that walk its
//! structures; the structures themselves lie in plain title memory, in no
//! buffer object).
//!
//! A 64 KiB page in a title buffer that holds all of it is in that buffer's
//! copy ([`crate::shadow`]), which every other access uses. A page outside
//! buffers has a page of its own in an **arena**: memory of ours with a copy
//! on the card ([`crate::shadow::by_address`]). The streamed structures lie
//! anywhere between other data (6.6 GB of title memory in 4 MiB windows, run
//! light-1; 8 GB in windows of 256 KiB, light-2), so a page is what is kept.
//!
//! This module keeps what a shader needs to find the pages:
//!
//! - the **directory**: per 64 KiB page of title address space the number
//!   of the copy that holds the page (0: none) and the page's byte offset
//!   in it; one for all lists, entries only ever go from empty to filled.
//!   The CPU writes it in memory of its own and shaders read a copy of that
//!   on the card, brought up to date as title memory is (over the bus, every
//!   step of every ray waited for it);
//! - per view heap a run of slots with a raw unordered access view of each
//!   numbered copy (slot 0 of the run: a null view, for pages without a
//!   copy);
//! - the **faults**: the page numbers shaders found empty, read back here
//!   once a frame, so the pages are there from the next frame on. A pointer a
//!   shader takes out of memory cannot be known before it runs.
//!
//! **A page that is not there when a shader touches it is a lost access**:
//! the read gives 0, the store is dropped, and the fault note only helps
//! the next frame. For the structure builder that is the same as a dropped
//! stage, so before one of its dispatches the host makes ready what it can
//! see the dispatch name:
//!
//! - 256 KiB from each root view outside buffers, and where title memory has a
//!   packed ("dehydrated") structure there, all of it: the title ships its
//!   structures packed, and the builder's rehydration stages unpack each in
//!   place once it is streamed in;
//! - 4 MiB from each unordered access view outside buffers (structures built);
//! - the page of each pair of root constants that is a title address and of
//!   each root constant that is one in 256-byte units;
//! - the first page of every structure a list's upload memory names
//!   (a top-level build's instances).
//!
//! Switches of [`known`] (off by default): `VICTORY_BVH_AHEAD=1` makes more
//! ready up front (whole bottom levels LoadInstances names, ReloadTriangles'
//! geometry, written views by their structure's size), `VICTORY_BVH_KNOWN=1`
//! serves faults only inside known structures, both mark the pages the
//! builder writes as its own; `VICTORY_BVH_ORDER=1` puts a full barrier after
//! every builder dispatch.
//!
//! With `VICTORY_RT_NATIVE=1` ([`calls`], off by default) the title's calls of
//! the builder name each structure's and scratch memory's exact extent: what
//! is made ready of a view is then as long as that, a fault inside one makes
//! all of it ready outside the bounds, and the registry of [`known`] has them
//! as sized structures; `VICTORY_RT_SIZES_CPU=1` answers the compacted sizes on
//! the CPU.
//!
//! **What comes back to title memory**: what the builder stores in title
//! buffers of at most [`BACK`] bytes it names (the sizes the title reads to
//! make a structure smaller). Structures and scratch memory stay on the card
//! (the first whole run of the builder wrote garbage over the title's
//! objects). So an arena's page is the only place a structure is whole, and
//! title memory must not go over it: of a page the title wrote only the
//! dwords that changed since they were last taken go up. A packed structure
//! goes up whole when the builder comes to it, whatever is known of it: the
//! same bytes streamed in again do not differ from those last taken, and the
//! card holds them unpacked (run light-3: a quarter of the structures
//! unpacked a second time, into garbage all over their neighbours).
//!
//! **Stores are bounded**: a structure the builder misreads makes it store
//! anywhere. Pages of title buffers take its stores only once one of its
//! dispatches was given that buffer as an unordered access view (its scratch
//! memory, its results); what else a store reaches is an arena's.
//!
//! A packed structure is gone when title memory has no header of it any more
//! (looked at over [`SWEEP`] frames); the pages it alone has are given back.
//!
//! shortcut: a page held for anything else is kept for the rest of the run.
//! shortcut: pages a list does not name are looked at again in turn, over
//! [`SWEEP`] frames.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use victory_shader::emit::{MEMORY_FAULTS, MEMORY_PAGES, MEMORY_READ_ONLY};
use windows::Win32::Graphics::Direct3D12::*;

use crate::descriptor::host::HostHeap;
use crate::host::{HostList, host};
use crate::shadow::Shadow;

/// Copies that can be numbered (the run of heap slots is one longer).
const COPIES: u32 = (1 << 12) - 1;
/// How far a copy's structured view lies past its raw view
/// (`VICTORY_MEMORY_UINT4`): just past the raw run.
const STRUCTURED: u32 = victory_shader::emit::MEMORY_STRUCTURED;
const _: () = assert!(STRUCTURED == COPIES + 1);
/// A directory page.
const PAGE: u64 = 1 << 16;
/// An arena's bytes.
const ARENA: u64 = 64 << 20;
/// What is compared at a time.
const PIECE: usize = 4096;
/// Pages held, at most (3 GiB).
const MOST: usize = 3 << 14;

/// Pages held at most: [`MOST`] (3 GiB), or fewer with
/// `VICTORY_BVH_HELD_MB=<n>` (256 to 3072 MiB; beta12 team d). With the
/// title's ray tracing on, the pages the builder's refits and the faults
/// take are kept for the run (the original tree's note: about 3 GiB in some
/// 19 minutes, never given back); on a 16 GB card already near its budget a
/// lower bound trades pages that read zeros (broken reflections) for card
/// memory. Unset: as before.
fn most() -> usize {
    static N: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
    *N.get_or_init(|| held_pages(std::env::var("VICTORY_BVH_HELD_MB").ok().as_deref()))
}

/// [`most`] of the switch's value.
fn held_pages(set: Option<&str>) -> usize {
    set.and_then(|v| v.trim().parse::<usize>().ok())
        .map_or(MOST, |mb| (mb.clamp(256, 3072) << 20) / PAGE as usize)
}
/// Pages of title memory with small title buffers in them, at most.
const WINDOWS: usize = 512;
/// The biggest packed structure taken for one.
const PACKED: u64 = 64 << 20;
/// For so many frames what a page holds may still be on its way.
const YOUNG: u64 = 4;
/// Free pages there are, at least, when a list is recorded.
const SPARE: usize = 1024;
/// A packed structure not named for so many frames is another one.
const AGAIN: u64 = 8;
/// From a root view; from one that is written (a structure being built).
const VIEW: u64 = 256 << 10;
const BUILT: u64 = 4 << 20;
/// The biggest title buffer whose builder results come back.
const BACK: u64 = 256 << 10;
/// Pages taken from the faults, of one frame and in all, at most: a ray in a
/// structure that is not right goes anywhere, and 2,048 a frame took all the
/// pages there are in the first seconds (run light-4).
const FAULTS: usize = 128;
const FAULTS_ALL: usize = 2048;

/// A bound on pages taken from the faults as a switch says it: a number
/// (0: none taken), else `unset`.
fn parse_bound(set: Option<&str>, unset: usize) -> usize {
    set.and_then(|v| v.trim().parse().ok()).unwrap_or(unset)
}

/// Pages taken from the faults in one frame (`VICTORY_BVH_FAULTS=<n>`;
/// unset: [`FAULTS`]).
fn faults_frame() -> usize {
    static N: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
    *N.get_or_init(|| parse_bound(std::env::var("VICTORY_BVH_FAULTS").ok().as_deref(), FAULTS))
}

/// Pages taken from the faults in all (`VICTORY_BVH_FAULTS_ALL=<n>`; unset:
/// [`FAULTS_ALL`]); port of avatarmanz b0ba5faa. With ray tracing the bound is
/// met in the first minute (one test run: at 63 s; another,
/// 2026-11-28: about 70 s, before the house), and from then on
/// 100-500 pages a frame that the walking programs touch have no copy. The
/// pages held stay bounded by [`MOST`] (3 GiB) whatever it says; with no
/// bound (one test run) every committed page got a copy, 110-730
/// pages a frame were still not the title's memory, and the 3 GiB were full
/// in four minutes.
fn faults_all() -> usize {
    static N: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
    *N.get_or_init(|| {
        parse_bound(
            std::env::var("VICTORY_BVH_FAULTS_ALL").ok().as_deref(),
            FAULTS_ALL,
        )
    })
}

/// Why a page a shader found without a copy has none after the faults were
/// read: the paths of [`Memory::possible`] and [`Memory::map`] that say no,
/// each its own (diagnostics count them, `gaps`).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub(crate) enum Why {
    /// Below 4 GiB: not memory the directory serves (an offset on a base
    /// that read 0, or a pointer of another kind).
    Low,
    /// At or past 128 GiB, the directory's end (a shader's address there
    /// reads the last entry, which stays empty).
    Past,
    /// Not committed (as far as the host can tell).
    NotCommitted,
    /// Committed, but not write-watched memory: not the title's GPU memory.
    NotWatched,
    /// In a title buffer that has no host copy.
    NoBufferCopy,
    /// No number left for another copy ([`COPIES`]).
    NoNumber,
    /// Its copy has no unordered-access flag.
    NotUnordered,
    /// A window of small title buffers could not be made.
    Window,
    /// The pages held are at [`MOST`] (3 GiB).
    Most,
    /// No arena could be had.
    NoArena,
}

/// The three kinds of gap.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[cfg_attr(not(feature = "diagnostics"), allow(dead_code))]
pub(crate) enum Gap {
    /// (a) title memory that would be served, left only by the bounds.
    Bounds,
    /// (b) title memory refused for another reason.
    Refused,
    /// (c) not the title's memory: stray pointers.
    NotTitle,
}

// (Told by diagnostic builds alone, `gaps`.)
#[cfg_attr(not(feature = "diagnostics"), allow(dead_code))]
impl Why {
    pub(crate) fn gap(self) -> Gap {
        match self {
            Why::Low | Why::Past | Why::NotCommitted | Why::NotWatched => Gap::NotTitle,
            _ => Gap::Refused,
        }
    }

    pub(crate) fn name(self) -> &'static str {
        match self {
            Why::Low => "below 4 GiB",
            Why::Past => "past 128 GiB",
            Why::NotCommitted => "not committed",
            Why::NotWatched => "not write-watched",
            Why::NoBufferCopy => "a title buffer without a copy",
            Why::NoNumber => "no number left",
            Why::NotUnordered => "copy without unordered access",
            Why::Window => "no window",
            Why::Most => "the 3 GiB held (MOST)",
            Why::NoArena => "no arena",
        }
    }

    pub(crate) const ALL: [Why; 10] = [
        Why::Low,
        Why::Past,
        Why::NotCommitted,
        Why::NotWatched,
        Why::NoBufferCopy,
        Why::NoNumber,
        Why::NotUnordered,
        Why::Window,
        Why::Most,
        Why::NoArena,
    ];

    pub(crate) fn index(self) -> usize {
        Why::ALL.iter().position(|&w| w == self).unwrap_or(0)
    }
}

/// Frames over which every page is looked at once.
const SWEEP: usize = 128;

// From BackseatDrivers-Unbound/VIctory-AMD-RT 9492b0dc (beta12 team d): the
// registry, the builder's calls, inputs ready ahead and land-sent of that
// tree, all off by default. Its diagnostic-build modules (`gaps`,
// `bvh_dump`, `bvh_watch`, `bvh_gaps`, which need its frame ring capture)
// are not ported, nor their hooks below.
mod known;
pub(crate) use known::{
    Inputs, LOAD_TRIANGLES, RELOAD_TRIANGLES, bvh_owed_merged, bvh_owed_recorded, order_after,
};
mod calls;
pub(crate) use calls::{absorb_answered, builder_asked, keep_answered};
mod at_submit;
mod land_sent;
pub(crate) use land_sent::{landed, landed_read};
mod late;
mod ready_skip;
mod title_writes;
// (`VICTORY_RT_POINTED`, `VICTORY_RT_INPUTS`.)
mod rt_inputs;
// From FiveNine/victory-proton ae1624b6: copies out of size slots once the
// list has run (`VICTORY_SLOT_COPY_LATE`).
mod slot_copy;
pub(crate) use slot_copy::is_size_slot;
// From FiveNine/victory-proton f7ace5b8: the leaf-unpacking stage's index and
// vertex buffers made ready first (`VICTORY_BVH_GEOMETRY`).
mod geometry;
// (`VICTORY_BVH_RECLAIM`, from monte-alt/vesper 23d3cc21.)
mod reclaim;
pub use calls::{
    size_answered, sizes_cpu, structure_copied, structure_copied_answered, structure_extent,
    structure_extent_from, structure_rehydrated,
};
pub use rt_inputs::{build_input, inputs_on, top_level_instances};
pub(crate) use title_writes::{What as TitleWrite, note as title_write};

/// The structure builder's LoadInstances (`XboxBvhBuilder.dll`; DexNom's
/// name): it reads a top level's 64-byte instance descriptions by address
/// and writes the level's 128-byte instance records (the structure's
/// address >> 8 at byte 60, the root node's pointer at 56), which the refit
/// (`5279ae36796c31fc`) reads the bottom levels at. Its root constants
/// ([`Instances::from_constants`]), from its code: 2 and 3 the
/// descriptions' address (`s[10:11]`), 6 how many (`s14`, the threads that
/// run), bit 4 of 8 CLEAR an array of pointers to them (`s16`: at 0xa4
/// `s_and_b32 s1, s16, 16; s_cmp_eq_u32 s1, 0; s_cbranch_scc0 0xd8`: with
/// the bit set the branch goes to 0xd8, 64-byte steps over the descriptions
/// themselves; with it clear the code falls through to 0xb8, 8-byte steps
/// and the pointer loaded at 0xcc). Read the other way round before
/// (64a32c3a to 020b88c6): every LoadInstances of runs 184 and 185 has the
/// bit set, and its descriptions decoded as pointers gave transform floats
/// (0x3f800000) where pointers should be.
pub(crate) const LOAD_INSTANCES: &str = "190fbf0ebe040169";

/// Descriptions of one array at most (a top level has up to 32,768).
const INSTANCES_MOST: u64 = 1 << 16;
/// Descriptions an array of pointers is followed to, at most.
const POINTED_MOST: usize = 4096;

/// The instance descriptions a LoadInstances dispatch reads.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Instances {
    pub(crate) address: u64,
    pub(crate) count: u32,
    pub(crate) pointers: bool,
}

impl Instances {
    /// From its root constants ([`LOAD_INSTANCES`]); none without an
    /// address or a count.
    pub(crate) fn from_constants(c: &[u32]) -> Option<Instances> {
        let (&low, &high, &count, &flags) = (c.get(2)?, c.get(3)?, c.get(6)?, c.get(8)?);
        let address = u64::from(low) | u64::from(high) << 32;
        (address != 0 && count != 0).then_some(Instances {
            address,
            count,
            pointers: flags & 16 == 0,
        })
    }

    /// The bytes of the array (descriptions, or pointers to them).
    fn bytes(self) -> u64 {
        u64::from(self.count).min(INSTANCES_MOST) * if self.pointers { 8 } else { 64 }
    }
}

/// `VICTORY_BVH_INSTANCE_ARRAYS=1` (off by default; only the structure
/// builder, `VICTORY_BVH_BUILDER=1`, has the dispatches): at a LoadInstances
/// dispatch the whole array of descriptions it reads is made ready (and,
/// for an array of pointers, the page of each description), and so taken
/// from title memory as it is now. Unset, only the page of its address is
/// (the root constants' pair): the descriptions after that 64 KiB page come
/// by faults a frame late, or not at all once the bounds are met, and a page
/// that came is taken from title memory again only by the sweep, once in
/// [`SWEEP`] frames, while the title writes its instances every frame.
fn instance_arrays() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("VICTORY_BVH_INSTANCE_ARRAYS").is_some_and(|v| v == "1"))
}

/// What a draw or dispatch does with title memory by address.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Use {
    Reads,
    /// Stores by address, as the structure builder; `back`: its results in
    /// small title buffers come back.
    Builds {
        back: bool,
    },
}

/// A page of title memory in an arena.
struct Held {
    /// Where in the arena's memory, and the arena's place in `copies`.
    at: usize,
    copy: usize,
    /// The write-watch asking after which it was last taken (0: never).
    taken: u64,
    /// The frame it was last looked at in, and the one it came in.
    looked: u64,
    born: u64,
    /// The last frame a dispatch named it ([`Memory::map`]; [`reclaim`]).
    used: u64,
    /// Packed structures that have bytes in it, and whether it is held for
    /// them alone.
    owners: u32,
    theirs: bool,
    /// (`VICTORY_BVH_KNOWN`, `VICTORY_BVH_AHEAD`.) The builder was given it
    /// to write: once taken, never taken from title memory again nor given
    /// back ([`known`]).
    wrote: bool,
}

/// A packed structure the builder came to.
struct Packed {
    /// The frame it last did.
    frame: u64,
    len: u64,
    /// Its first two dwords in title memory.
    header: u64,
    /// (`VICTORY_BVH_KEEP_UNPACKED`.) The write watch's asking when its
    /// bytes last went up whole, and a hash of them then.
    sent: u64,
    hash: u64,
}

struct Memory {
    /// The CPU's entries (number, offset), and the copy shaders read.
    directory: (*mut u32, Arc<Shadow>),
    faults: (ID3D12Resource, *mut u32, u64),
    /// Copy `n` is `copies[n - 1]`.
    copies: Vec<Arc<Shadow>>,
    /// Places of title buffers' copies among `copies`.
    numbers: HashMap<usize, usize>,
    /// Arenas: place in `copies`, address.
    arenas: Vec<(usize, usize)>,
    /// By title page.
    pages: HashMap<u64, Held>,
    /// Their numbers in the order they came, and where the sweep is.
    order: Vec<u64>,
    sweep: usize,
    /// Windows of title memory itself ([`Memory::map`]).
    windows: usize,
    /// Packed structures the builder came to: the frame it last did.
    packed: HashMap<u64, Packed>,
    /// Their addresses in the order they came, and where the sweep is.
    packed_order: Vec<u64>,
    packed_sweep: usize,
    /// Places of pages that are free: the copy, the address in the arena.
    free: Vec<(usize, usize)>,
    /// Places of pages given back by [`reclaim`], and the frame from which
    /// each is free: (frame, copy, address in the arena).
    retiring: std::collections::VecDeque<(u64, usize, usize)>,
    /// Copies of title buffers the builder may store in.
    open: std::collections::HashSet<usize>,
    /// Pages taken from faults.
    faulted: usize,
    /// Per host view heap (by address): the first slot of its run, and how
    /// many copies have their view there.
    heaps: HashMap<usize, (u32, u32)>,
    /// The frame the faults were last read in.
    frame: u64,
    /// Pages asked for this frame that are not the title's memory, and why.
    refused: HashMap<u64, Why>,
    /// Why the last [`Memory::map`] that said no did.
    why: Option<Why>,
    stats: Stats,
    /// (`VICTORY_BVH_KNOWN`, `VICTORY_BVH_AHEAD`.) Structures and inputs
    /// of the builder known by address.
    known: known::Known,
    #[cfg(feature = "diagnostics")]
    dump: dump::Dump,
    #[cfg(feature = "diagnostics")]
    trace: trace::Trace,
    /// Packed levels' whole sends since the last line ([`keep_unpacked`]).
    keep: Keep,
    /// (`VICTORY_BVH_INPUTS_AT_SUBMIT`.) The builder's named pages, taken
    /// again at submissions ([`at_submit`]).
    at_submit: at_submit::AtSubmit,
    /// (`VICTORY_BVH_TITLE_WRITES`.) ([`title_writes`].)
    title_writes: title_writes::TitleWrites,
    /// Ranges [`Memory::ready`] stopped early ([`ready_skip`]), and whether
    /// the range being made ready is a view the builder writes.
    ready_skip: ready_skip::Tally,
    readying_written: bool,
    /// (`VICTORY_SEAM_LOADS`.) Dword 0 of the faults buffer when last read.
    seam_last: u32,
    /// (`VICTORY_BVH_LATE`, [`late`].) What submissions store, and whether
    /// a submission's `land` is running.
    late: late::Late,
    landing: bool,
}

/// Packed levels sent whole since the last line: the first time (or with a
/// new header); again, because the bytes changed or title memory was written
/// again with the same bytes (`VICTORY_BVH_KEEP_UNPACKED=1`); again with the
/// switch off; not again (the switch).
#[derive(Default)]
struct Keep {
    from: Option<std::time::Instant>,
    first: u64,
    again: [u64; 2],
    again_off: u64,
    skipped: u64,
}

/// `VICTORY_BVH_KEEP_UNPACKED=1` (off by default): a packed ("dehydrated")
/// level whose bytes went up whole once is not sent whole again when the
/// builder comes to it after [`AGAIN`] frames, unless title memory has a new
/// stream of it: its bytes differ from those sent (a hash), or the write
/// watch saw its pages written since. Sent again, the packed bytes go over
/// what the builder unpacked on the card in place, and nothing unpacks them
/// a second time (the title rehydrates a level once, after it streamed it;
/// title memory keeps the packed bytes here, as the builder's results stay
/// on the card): the level is packed garbage for the walks until the title
/// streams it again. In run 204A 694 of 989 rehydrated levels had gone up
/// whole more than once (`VICTORY_BVH_GAPS`). A new stream is sent again as
/// before: the title rehydrates it again, and unpacking what the card had
/// unpacked already wrote garbage over the neighbours (run light-3).
/// shortcut: other data the title writes in a page the level shares counts
/// as a new stream (sent again, as with the switch off).
fn keep_unpacked() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| {
        let on = std::env::var_os("VICTORY_BVH_KEEP_UNPACKED").is_some_and(|v| v == "1");
        if on {
            tracing::info!(
                "VICTORY_BVH_KEEP_UNPACKED=1: a packed level the builder unpacked is sent whole again only for a new stream of it"
            );
        }
        on
    })
}

/// A hash of `len` bytes of title memory at `address`.
fn packed_hash(address: u64, len: u64) -> u64 {
    let mut bytes = vec![0u8; len as usize];
    crate::host::copy_mapped(bytes.as_mut_ptr(), address as *const u8, bytes.len(), false);
    let h = blake3::hash(&bytes);
    u64::from_le_bytes(h.as_bytes()[..8].try_into().unwrap_or_default())
}

/// Whether the write watch saw a page of `[address, address + len)` written
/// after its asking `sent` (0: never sent, or not known: yes).
fn title_wrote_since(address: u64, len: u64, sent: u64) -> bool {
    sent == 0
        || crate::watch::writes(address as usize, (address + len) as usize, true)
            .is_none_or(|(_, pages)| pages.iter().any(|&(_, asking)| asking > sent))
}

/// Since the last report.
#[derive(Default)]
struct Stats {
    from: Option<(std::time::Instant, u64)>,
    uses: [u64; 2],
    faults: u64,
    unknown: u64,
    back: u64,
    /// Pages looked at, bytes that changed, packed structures sent.
    looked: u64,
    changed: u64,
    packed: u64,
    packed_bytes: u64,
    gone: u64,
    /// Pages that came for an address in constants, a written view, another
    /// view, a structure named in upload memory.
    came: [u64; 4],
    micros: u64,
    /// Pages found without a copy that the bounds on pages taken from faults
    /// left so (b0ba5faa).
    left: u64,
    /// (`VICTORY_SEAM_LOADS`, diagnostic builds.) Accesses by title address
    /// that crossed a 64 KiB page.
    seams: u64,
    /// (`VICTORY_BVH_RECLAIM`.) Pages given back: their title memory went;
    /// cold (`VICTORY_BVH_RECLAIM_COLD`).
    reclaimed: [u64; 2],
}

// SAFETY: the mappings are of memory the struct owns; all access is under
// the mutex.
unsafe impl Send for Memory {}

static MEMORY: Mutex<Option<Memory>> = Mutex::new(None);

/// What a draw binds.
pub(crate) struct Ready {
    pub(crate) directory: u64,
    pub(crate) faults: u64,
    /// The view heap slot of the null view; copy `n`'s view is `n` further.
    pub(crate) base: u32,
}

impl Memory {
    fn new() -> Option<Memory> {
        let host = host()?;
        let bytes = u64::from(MEMORY_PAGES) * 8;
        // Zeroed, and watched for writes as the title's memory is.
        let entries = crate::upload::reserve(bytes as usize)?;
        let directory = crate::shadow::by_address(entries as u64, bytes)?;
        crate::host::name(&directory.buffer, || {
            "title memory by address: directory".into()
        });
        // (With `VICTORY_BVH_FAULT_SITES=1` a site record by place after the
        // page numbers, `gaps`.)
        let dwords = victory_shader::emit::fault_buffer_dwords();
        let (faults, data) = host.shared_buffer(u64::from(dwords) * 4)?;
        crate::host::name(&faults, || "title memory by address: faults".into());
        // SAFETY: a fresh mapping of at least that many bytes.
        unsafe { std::ptr::write_bytes(data, 0, dwords as usize * 4) };
        // SAFETY: a live buffer.
        let gpu = unsafe { faults.GetGPUVirtualAddress() };
        tracing::info!("title memory by address: a shader reads or writes through raw addresses");
        Some(Memory {
            directory: (entries as *mut u32, directory),
            faults: (faults, data.cast::<u32>(), gpu),
            copies: Vec::new(),
            numbers: HashMap::new(),
            arenas: Vec::new(),
            pages: HashMap::new(),
            order: Vec::new(),
            sweep: 0,
            windows: 0,
            packed: HashMap::new(),
            packed_order: Vec::new(),
            packed_sweep: 0,
            free: Vec::new(),
            retiring: Default::default(),
            open: Default::default(),
            faulted: 0,
            heaps: HashMap::new(),
            frame: u64::MAX,
            refused: Default::default(),
            why: None,
            stats: Stats::default(),
            known: Default::default(),
            #[cfg(feature = "diagnostics")]
            dump: Default::default(),
            #[cfg(feature = "diagnostics")]
            trace: Default::default(),
            keep: Default::default(),
            at_submit: Default::default(),
            title_writes: Default::default(),
            ready_skip: Default::default(),
            readying_written: false,
            seam_last: 0,
            late: Default::default(),
            landing: false,
        })
    }

    /// The directory's entry of `page`.
    fn entry(&self, page: u64) -> *mut u32 {
        debug_assert!(page < u64::from(MEMORY_PAGES));
        // SAFETY: inside the directory.
        unsafe { self.directory.0.add(page as usize * 2) }
    }

    /// The place in `copies` of the copy that holds `page`, if one does.
    fn copy_of(&self, page: u64) -> Option<usize> {
        if page >= u64::from(MEMORY_PAGES) {
            return None;
        }
        // SAFETY: an entry of the directory.
        ((unsafe { self.entry(page).read() } & !MEMORY_READ_ONLY) as usize).checked_sub(1)
    }

    /// Whether `page` can be given a place: in the directory, not turned down
    /// this frame, and the title's GPU memory. (A shader's pointer, or a
    /// constant taken for an address, may be anything.)
    fn possible(&mut self, page: u64) -> bool {
        // Not the last entry: addresses past the directory read it, and it
        // stays empty.
        if page < 0x1_0000 {
            self.why = Some(Why::Low);
            return false;
        }
        if page >= u64::from(MEMORY_PAGES) - 1 {
            self.why = Some(Why::Past);
            return false;
        }
        if let Some(&why) = self.refused.get(&page) {
            self.why = Some(why);
            return false;
        }
        let at = (page * PAGE) as usize;
        // (In this order, as before: the write watch is asked of committed
        // memory only.)
        let committed = crate::texture::committed(at as *const u8, PAGE as usize);
        let ours = committed && crate::watch::writes(at, at + PAGE as usize, true).is_some();
        if !ours {
            let why = if committed {
                Why::NotWatched
            } else {
                Why::NotCommitted
            };
            self.refused.insert(page, why);
            self.why = Some(why);
            self.stats.unknown += 1;
        }
        ours
    }

    /// Gives a copy a number, if one is left.
    fn number(&mut self, shadow: Arc<Shadow>) -> Option<usize> {
        let key = Arc::as_ptr(&shadow) as usize;
        if let Some(&n) = self.numbers.get(&key) {
            return Some(n);
        }
        if self.copies.len() >= COPIES as usize {
            static ONCE: std::sync::Once = std::sync::Once::new();
            ONCE.call_once(|| {
                tracing::warn!(
                    COPIES,
                    "title memory by address: no number left for another copy; its pages read zeros"
                )
            });
            self.why = Some(Why::NoNumber);
            return None;
        }
        // SAFETY: a live buffer.
        let flags = unsafe { shadow.buffer.GetDesc() }.Flags;
        if flags.0 & D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS.0 == 0 {
            self.why = Some(Why::NotUnordered);
            return None;
        }
        self.copies.push(shadow);
        let n = self.copies.len() - 1;
        self.numbers.insert(key, n);
        Some(n)
    }

    /// Gives `page` a place, if it has none and the memory is the title's;
    /// whether it has one then.
    fn map(&mut self, page: u64) -> bool {
        if self.copy_of(page).is_some() {
            if let Some(held) = self.pages.get_mut(&page) {
                held.used = self.frame;
            }
            return true;
        }
        if !self.possible(page) {
            return false;
        }
        let start = page * PAGE;
        if crate::shadow::in_buffer(start, PAGE).is_some() {
            let Some(shadow) = crate::shadow::find(start, PAGE) else {
                self.why = Some(Why::NoBufferCopy);
                return false;
            };
            let fresh = !self.numbers.contains_key(&(Arc::as_ptr(&shadow) as usize));
            let Some(n) = self.number(shadow.clone()) else {
                return false;
            };
            // Every page the copy holds whole, not only the one asked for.
            // shortcut: a page of a title buffer inside this one that has a
            // copy of its own is given this copy too.
            if fresh {
                let (first, len) = shadow.span();
                let mut at = first.next_multiple_of(PAGE);
                while at + PAGE <= first + len && at / PAGE < u64::from(MEMORY_PAGES) - 1 {
                    let entry = self.entry(at / PAGE);
                    // SAFETY: an entry of the directory.
                    if unsafe { entry.read() } == 0 {
                        close(entry, n, at - first);
                    }
                    at += PAGE;
                }
            }
            // SAFETY: as above.
            if unsafe { self.entry(page).read() } == 0 {
                close(self.entry(page), n, start - shadow.span().0);
            }
            return true;
        }
        // Small title buffers in it: what the builder stores in them comes
        // back, so title memory itself.
        if self.windows < WINDOWS && crate::shadow::small_buffer_in(start, PAGE, BACK) {
            let Some(shadow) = crate::shadow::by_address(start, PAGE) else {
                self.why = Some(Why::Window);
                return false;
            };
            // (`number` says why it has none.)
            if let Some(n) = self.number(shadow) {
                self.windows += 1;
                fill(self.entry(page), n, 0);
                return true;
            }
            return false;
        }
        if self.pages.len() >= most() && reclaim::on() && reclaim::cold() {
            self.reclaim_for_room();
        }
        if self.pages.len() >= most() {
            static ONCE: std::sync::Once = std::sync::Once::new();
            ONCE.call_once(|| {
                tracing::warn!(
                    most = most(),
                    "title memory by address: no more pages are taken; others read zeros"
                )
            });
            self.why = Some(Why::Most);
            return false;
        }
        if let Some((copy, at)) = self.free.pop() {
            self.hold(page, at, copy);
            return true;
        }
        if !self.another() {
            self.why = Some(Why::NoArena);
            return false;
        }
        let Some((copy, at)) = self.free.pop() else {
            self.why = Some(Why::NoArena);
            return false;
        };
        self.hold(page, at, copy);
        true
    }

    /// Another arena's pages.
    ///
    /// After one that could not be made, no other is tried before
    /// the next frame. `ready` asks for one at every dispatch of the builder
    /// while the spares are low (thousands a frame); once the reservation
    /// failed every ask searched the address range again under this lock,
    /// and frames took 30 s until the title's watchdog ended the run (RTX
    /// 4090, 11-27: 19 arenas for minutes, the recording threads 70 % in
    /// the kernel under `upload::reserve`). A reservation whose copy could
    /// not be made is given back, not left behind.
    fn another(&mut self) -> bool {
        use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
        static FAILED: AtomicU64 = AtomicU64::new(u64::MAX);
        static WHY: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];
        let frame = crate::frame::current();
        if FAILED.load(Relaxed) == frame {
            return false;
        }
        let arenas = self.arenas.len();
        let failed = |why: usize| {
            FAILED.store(frame, Relaxed);
            let n = WHY[why].fetch_add(1, Relaxed) + 1;
            if n.is_power_of_two() {
                tracing::warn!(
                    arenas,
                    times = n,
                    "title memory by address: no other arena ({}); none tried again this frame",
                    [
                        "the address range has no room for one",
                        "its copy could not be made"
                    ][why]
                );
            }
        };
        let Some(at) = crate::upload::reserve(ARENA as usize) else {
            failed(0);
            return false;
        };
        let Some(n) =
            crate::shadow::arena_by_address(at as u64, ARENA).and_then(|s| self.number(s))
        else {
            failed(1);
            // SAFETY: the reservation just made, which nothing else knows of.
            unsafe {
                windows_sys::Win32::System::Memory::VirtualFree(
                    at as *mut _,
                    0,
                    windows_sys::Win32::System::Memory::MEM_RELEASE,
                )
            };
            return false;
        };
        self.arenas.push((n, at));
        // The lowest first.
        self.free.extend(
            (0..(ARENA / PAGE) as usize)
                .rev()
                .map(|i| (n, at + i * PAGE as usize)),
        );
        true
    }

    /// `page` is held at `at` in the arena that is `copy`.
    fn hold(&mut self, page: u64, at: usize, copy: usize) {
        self.pages.insert(
            page,
            Held {
                at,
                copy,
                taken: 0,
                looked: u64::MAX,
                born: self.frame,
                used: self.frame,
                owners: 0,
                theirs: false,
                wrote: false,
            },
        );
        self.order.push(page);
        fill(
            self.entry(page),
            copy,
            at as u64 - self.copies[copy].span().0,
        );
    }

    /// (`VICTORY_BVH_RECLAIM`, [`reclaim`].) The places whose quarantine is
    /// over are free again.
    fn drain_retiring(&mut self) {
        while let Some(&(from, copy, at)) = self.retiring.front() {
            if from > self.frame {
                break;
            }
            self.retiring.pop_front();
            self.free.push((copy, at));
        }
    }

    /// (`VICTORY_BVH_RECLAIM`, [`reclaim`].) `page` is given back: its
    /// directory entry is emptied as [`Memory::gone`] does, and its place
    /// is free again after [`reclaim::QUARANTINE`] frames (lists already
    /// on the card may still read it).
    fn retire(&mut self, page: u64) {
        let Some(held) = self.pages.remove(&page) else {
            return;
        };
        // SAFETY: an entry of the directory, under the mutex.
        unsafe { self.entry(page).write_volatile(0) };
        if land_sent::land_sent() {
            let entry = self.entry(page) as usize;
            crate::watch::wrote(entry, 8);
            land_sent::note_landed(&self.directory.1, entry, entry + 8, 8);
        }
        if late::on() && self.landing {
            let entry = self.entry(page) as usize;
            self.late
                .stored(late::Kind::Entry, &self.directory.1, entry, entry + 8);
            self.late.entry_at_submission(false);
        }
        self.retiring.push_back((
            self.frame.saturating_add(reclaim::QUARANTINE),
            held.copy,
            held.at,
        ));
    }

    /// (`VICTORY_BVH_RECLAIM_COLD=1`, [`reclaim`].) At the bound of pages
    /// held: the pages no dispatch named for [`reclaim::COLD`] frames are
    /// given back, the longest unnamed first, down to [`reclaim::TARGET`]
    /// hundredths of the bound; only pages no packed structure has and the
    /// builder was not given to write. Once a frame at most, and after a look
    /// that gave none back not again for [`SWEEP`] frames. (Pages whose title
    /// memory went are given back by the sweep, [`Memory::look_again`].)
    fn reclaim_for_room(&mut self) {
        use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
        static NEXT: AtomicU64 = AtomicU64::new(0);
        self.drain_retiring();
        let (frame, cap) = (self.frame, most());
        if !reclaim::cold() || self.pages.len() < cap || NEXT.load(Relaxed) > frame {
            return;
        }
        let mut out: Vec<(u64, u64)> = self
            .pages
            .iter()
            .filter(|(_, held)| {
                reclaim::may_retire(held.owners, held.wrote) && reclaim::is_cold(frame, held.used)
            })
            .map(|(&page, held)| (held.used, page))
            .collect();
        out.sort_unstable();
        let target = cap / 100 * reclaim::TARGET;
        let mut freed = 0u64;
        for (_, page) in out {
            if self.pages.len() <= target {
                break;
            }
            self.retire(page);
            freed += 1;
        }
        self.stats.reclaimed[1] += freed;
        NEXT.store(
            if freed == 0 {
                frame.saturating_add(SWEEP as u64)
            } else {
                frame.saturating_add(1)
            },
            Relaxed,
        );
        if freed > 0 {
            tracing::info!(
                frame,
                freed,
                held = self.pages.len(),
                cap,
                "title memory by address: cold pages given back at the bound of pages held (VICTORY_BVH_RECLAIM_COLD=1)"
            );
        }
    }

    /// The packed structure at `address` is gone: the pages it alone had are
    /// given back.
    fn gone(&mut self, address: u64) {
        let Some(packed) = self.packed.remove(&address) else {
            return;
        };
        for page in address / PAGE..=(address + packed.len - 1) / PAGE {
            let Some(held) = self.pages.get_mut(&page) else {
                continue;
            };
            held.owners = held.owners.saturating_sub(1);
            if held.owners == 0 && held.theirs {
                // (The builder was given it to write for another structure:
                // kept, `known`.)
                if held.wrote {
                    self.known.tally.gone_kept += 1;
                    continue;
                }
                self.free.push((held.copy, held.at));
                self.pages.remove(&page);
                // SAFETY: an entry of the directory, under the mutex.
                unsafe { self.entry(page).write_volatile(0) };
                // At a submission the place may be given again by `place`
                // in the same `land`: the card's directory learns of the
                // zero with this submission (`VICTORY_MEMORY_LAND_SENT`,
                // ported from another private NVIDIA build). (Gone between submissions, the note costs the
                // next one a page's look.)
                if land_sent::land_sent() {
                    let entry = self.entry(page) as usize;
                    crate::watch::wrote(entry, 8);
                    land_sent::note_landed(&self.directory.1, entry, entry + 8, 8);
                }
                // (`VICTORY_BVH_LATE`.)
                if late::on() && self.landing {
                    let entry = self.entry(page) as usize;
                    self.late
                        .stored(late::Kind::Entry, &self.directory.1, entry, entry + 8);
                    self.late.entry_at_submission(false);
                }
            }
        }
        if known::on() {
            self.known.forget_packed(address, packed.len);
        }
        self.stats.gone += 1;
    }

    /// Whether the packed structure at `address` is still in title memory.
    fn there(&self, address: u64) -> bool {
        let mut header = [0u8; 8];
        crate::texture::committed(address as *const u8, 8) && {
            crate::host::copy_mapped(header.as_mut_ptr(), address as *const u8, 8, false);
            self.packed
                .get(&address)
                .is_some_and(|p| p.header == u64::from_le_bytes(header))
        }
    }

    /// Looks at some of the pages and packed structures again.
    fn look_again(&mut self) {
        self.watch_ctx("the sweep");
        let reclaiming = reclaim::on();
        if reclaiming {
            self.drain_retiring();
        }
        for _ in 0..self.order.len().div_ceil(SWEEP) {
            self.sweep = (self.sweep + 1) % self.order.len();
            let page = self.order[self.sweep];
            // (`VICTORY_BVH_RECLAIM`: a page whose title memory is no longer
            // committed is given back.)
            if reclaiming
                && self.pages.get(&page).is_some_and(|held| {
                    reclaim::may_retire(held.owners, held.wrote)
                        && !crate::texture::committed((page * PAGE) as *const u8, PAGE as usize)
                })
            {
                self.retire(page);
                self.stats.reclaimed[0] += 1;
            }
            if self.pages.contains_key(&page) {
                self.bring(page, page + 1);
            } else {
                self.order.swap_remove(self.sweep);
                if self.order.is_empty() {
                    break;
                }
            }
        }
        for _ in 0..self.packed_order.len().div_ceil(SWEEP) {
            self.packed_sweep = (self.packed_sweep + 1) % self.packed_order.len();
            let address = self.packed_order[self.packed_sweep];
            if !self.packed.contains_key(&address) {
                self.packed_order.swap_remove(self.packed_sweep);
                if self.packed_order.is_empty() {
                    break;
                }
            } else if !self.there(address) {
                self.gone(address);
            }
        }
        self.watch_ctx("");
    }

    /// A dispatch of the builder was given `address` to write: if it is in a
    /// title buffer's copy, stores by address reach that from here on.
    fn opens(&mut self, address: u64) {
        let Some(n) = self
            .map(address / PAGE)
            .then(|| self.copy_of(address / PAGE))
            .flatten()
        else {
            return;
        };
        if self.pages.contains_key(&(address / PAGE)) || !self.open.insert(n) {
            return;
        }
        // (Its pages hold what the CPU writes beside the builder's scratch.)
        self.copies[n].keep_stores();
        let (first, len) = self.copies[n].span();
        tracing::info!(
            start = format_args!("{first:#x}"),
            len,
            "title memory by address: the structure builder may store in a title buffer"
        );
        for page in first.div_ceil(PAGE)..(first + len) / PAGE {
            if self.copy_of(page) == Some(n) {
                fill(self.entry(page), n, page * PAGE - first);
            }
        }
    }

    /// [`Memory::map`] of the pages of `[address, address + len)`, up to the
    /// first that is not the title's (with `VICTORY_BVH_READY_SKIP=1` all
    /// that can be, [`ready_skip`]), and what the title wrote there since
    /// they were taken goes into the arenas.
    fn ready(&mut self, address: u64, len: u64) {
        let first = address / PAGE;
        let mut end = first;
        while end * PAGE < address + len && self.map(end) {
            end += 1;
        }
        self.bring(first, end);
        // (Counted whatever the switch says.)
        let last = (address + len.max(1) - 1) / PAGE;
        let why = if end <= last { self.why } else { None };
        self.ready_skip
            .range(first, last, end, why, self.readying_written);
        if end <= last && ready_skip::on() {
            self.ready_past(end, last);
        }
    }

    /// Takes the pages `[first, end)` that are in arenas from title memory
    /// where it wrote them.
    fn bring(&mut self, first: u64, end: u64) {
        // (`VICTORY_BVH_INPUTS_AT_SUBMIT`: a builder dispatch's, for its
        // list's submission, whether taken now or not.)
        if let Some(named) = &mut self.at_submit.collecting {
            named.extend((first..end).filter(|page| self.pages.contains_key(page)));
        }
        // Once a frame: the builder names the same pages list after list.
        let frame = self.frame;
        if !(first..end).any(|page| self.pages.get(&page).is_some_and(|h| h.looked != frame)) {
            return;
        }
        let started = std::time::Instant::now();
        let answer = crate::watch::writes((first * PAGE) as usize, (end * PAGE) as usize, true);
        // (`VICTORY_BVH_TITLE_WRITES`: pages left out for the mark.)
        let mut dropped = Vec::new();
        for page in first..end {
            let Some(held) = self.pages.get_mut(&page) else {
                continue;
            };
            if held.looked == frame {
                continue;
            }
            held.looked = frame;
            self.stats.looked += 1;
            let wrote = answer.as_ref().map(|(_, w)| {
                w.binary_search_by_key(&(page as usize), |w| w.0)
                    .map_or(0, |i| w[i].1)
            });
            let now = answer.as_ref().map_or(1, |a| a.0);
            let stale = held.taken == 0 || wrote.is_none_or(|w| w > held.taken);
            if !stale {
                continue;
            }
            // The builder's once taken (`known`).
            if held.wrote && held.taken != 0 {
                self.known.tally.merges_kept += 1;
                if title_writes::on() {
                    dropped.push(page);
                }
                continue;
            }
            let never = std::mem::replace(&mut held.taken, now.max(1)) == 0;
            let shadow = &self.copies[held.copy];
            let base = held.at - shadow.span().0 as usize;
            let mut title = [0u8; PIECE];
            for piece in (0..PAGE as usize).step_by(PIECE) {
                let from = (page * PAGE) as usize + piece;
                // (Pages that are not there read as zeros.)
                crate::host::copy_mapped(title.as_mut_ptr(), from as *const u8, PIECE, false);
                // SAFETY: a page of an arena of ours, under the mutex.
                let ours =
                    unsafe { std::slice::from_raw_parts_mut((held.at + piece) as *mut u8, PIECE) };
                self.stats.changed += merge(&title, ours, never) as u64 * 4;
            }
            if never {
                shadow.resend(base, base + PAGE as usize);
            }
        }
        self.stats.micros += started.elapsed().as_micros() as u64;
        for page in dropped {
            self.dropped_write(page, false);
        }
    }

    /// The bytes of a packed structure title memory has at `address` by now,
    /// and its first two dwords.
    fn packed_at(&self, address: u64) -> Option<(u64, u64)> {
        if address & 0xFF != 0 {
            return None;
        }
        let mut header = [0u8; 8];
        crate::host::copy_mapped(header.as_mut_ptr(), address as *const u8, 8, false);
        let header = u64::from_le_bytes(header);
        Some((packed_len(header)?, header))
    }

    /// At the submission of a list whose builder dispatch was given `address`
    /// outside buffers, in the order of its copies: what title memory has
    /// there now goes up. When the dispatch is recorded it may not be there
    /// yet: the title's queue waits for its streaming. (Nothing is asked of
    /// the write watch here: the submission's asking stands.)
    fn land(&mut self, address: u64) {
        self.watch_ctx("land, at a submission");
        self.landing = true;
        self.land_now(address);
        self.landing = false;
        self.watch_ctx("");
    }

    fn land_now(&mut self, address: u64) {
        let page = address / PAGE;
        if !crate::texture::committed((page * PAGE) as *const u8, PAGE as usize) {
            return;
        }
        let Some((len, header)) = self.packed_at(address) else {
            // Anything else: what came since its page was first taken.
            for page in page..=(address + VIEW - 1) / PAGE {
                match self.pages.get(&page) {
                    // The builder's (`known`).
                    Some(h) if h.born + YOUNG >= self.frame && h.wrote => {
                        self.known.tally.young_kept += 1;
                        self.dropped_write(page, true);
                    }
                    Some(h) if h.born + YOUNG >= self.frame => {
                        self.take(page, 0, PAGE as usize, false)
                    }
                    _ => {}
                }
            }
            return;
        };
        // (`VICTORY_BVH_KEEP_UNPACKED`.) A level sent before: whether title
        // memory has a new stream of it.
        let mut again = None;
        if let Some(known) = self.packed.get_mut(&address) {
            let soon = known.frame + AGAIN >= self.frame;
            known.frame = self.frame;
            if known.header == header && soon {
                return;
            }
            if known.header != header {
                self.gone(address);
            } else {
                again = Some((known.sent, known.hash));
            }
        }
        if let Some((sent, hash)) = again {
            if keep_unpacked() {
                let changed = packed_hash(address, len) != hash;
                let rewritten = !changed && title_wrote_since(address, len, sent);
                if !changed && !rewritten {
                    // The card holds it unpacked; its packed bytes again
                    // would undo that (nothing unpacks them a second time).
                    self.keep.skipped += 1;
                    return;
                }
                self.keep.again[usize::from(rewritten)] += 1;
            } else {
                self.keep.again_off += 1;
            }
        }
        let last = (address + len - 1) / PAGE;
        if !self.packed.contains_key(&address) {
            self.keep.first += 1;
            self.packed.insert(
                address,
                Packed {
                    frame: self.frame,
                    len,
                    header,
                    sent: 0,
                    hash: 0,
                },
            );
            self.packed_order.push(address);
            if known::on() {
                self.packed_known(address, len);
            }
            for page in page..=last {
                let new = self.copy_of(page).is_none();
                if new && !self.place(page) {
                    continue;
                }
                if let Some(held) = self.pages.get_mut(&page) {
                    held.owners += 1;
                    held.theirs |= new;
                }
            }
            self.stats.packed_bytes += len;
        }
        for page in page..=last {
            let from = address.max(page * PAGE) - page * PAGE;
            let to = (address + len).min((page + 1) * PAGE) - page * PAGE;
            self.take(page, from as usize, to as usize, true);
        }
        // (`VICTORY_BVH_KEEP_UNPACKED`: what was sent, and when.)
        if keep_unpacked() {
            let hash = packed_hash(address, len);
            let sent = crate::watch::writes(address as usize, (address + len) as usize, true)
                .map_or(0, |a| a.0);
            if let Some(known) = self.packed.get_mut(&address) {
                (known.hash, known.sent) = (hash, sent);
            }
        }
        self.stats.packed += 1;
    }

    /// (`VICTORY_BVH_KEEP_UNPACKED`.) Every five seconds, if anything was
    /// sent: the packed levels' whole sends.
    fn report_keep(&mut self) {
        let now = std::time::Instant::now();
        let since = *self.keep.from.get_or_insert(now);
        let seconds = now.duration_since(since).as_secs_f64();
        if seconds < 5.0 {
            return;
        }
        let k = std::mem::take(&mut self.keep);
        self.keep.from = Some(now);
        if k.first + k.again.iter().sum::<u64>() + k.again_off + k.skipped == 0 {
            return;
        }
        tracing::info!(
            "bvh keep unpacked (VICTORY_BVH_KEEP_UNPACKED {}) in the last {seconds:.1} s: packed levels sent whole the first time (or with a new header) {}; \
             sent whole again: bytes changed {}, title memory rewritten with the same bytes (a new stream) {}, with the switch off \
             (a gap of {AGAIN} frames alone) {}; not sent again, unpacked on the card and unchanged {}",
            u8::from(keep_unpacked()),
            k.first,
            k.again[0],
            k.again[1],
            k.again_off,
            k.skipped
        );
    }

    /// A place in an arena for a page of committed title memory, at a
    /// submission: only one there is already (the list brings up the arenas
    /// it knew when it was recorded).
    fn place(&mut self, page: u64) -> bool {
        if page < 0x1_0000
            || page >= u64::from(MEMORY_PAGES) - 1
            || !crate::texture::committed((page * PAGE) as *const u8, PAGE as usize)
            || crate::shadow::in_buffer(page * PAGE, PAGE).is_some()
        {
            return false;
        }
        let Some((copy, at)) = self.free.pop() else {
            return false;
        };
        self.hold(page, at, copy);
        crate::watch::wrote(self.entry(page) as usize, 8);
        // The entry goes up with this submission, with the page's bytes
        // (`VICTORY_MEMORY_LAND_SENT`).
        let entry = self.entry(page) as usize;
        land_sent::note_landed(&self.directory.1, entry, entry + 8, 8);
        // (`VICTORY_BVH_LATE`.)
        if late::on() {
            self.late
                .stored(late::Kind::Entry, &self.directory.1, entry, entry + 8);
            self.late.entry_at_submission(true);
        }
        self.take(page, 0, PAGE as usize, true);
        true
    }

    /// Bytes `from..to` of `page` from title memory into its arena's page, at
    /// a submission; `whole`: sent whether they differ from those last taken
    /// or not.
    fn take(&mut self, page: u64, from: usize, to: usize, whole: bool) {
        let Some(held) = self.pages.get(&page) else {
            return;
        };
        let shadow = &self.copies[held.copy];
        let base = held.at - shadow.span().0 as usize;
        let mut title = [0u8; PIECE];
        let mut at = from;
        while at < to {
            let n = (PIECE - at % PIECE).min(to - at);
            crate::host::copy_mapped(
                title.as_mut_ptr(),
                (page as usize * PAGE as usize + at) as *const u8,
                n,
                false,
            );
            // SAFETY: a page of an arena of ours, under the mutex.
            let ours = unsafe { std::slice::from_raw_parts_mut((held.at + at) as *mut u8, n) };
            if *ours != title[..n] {
                ours.copy_from_slice(&title[..n]);
                crate::watch::wrote(held.at + at, n);
                land_sent::note_landed(shadow, held.at + at, held.at + at + n, n);
            }
            at += n;
        }
        if whole {
            // Noted whether the bytes differed or not where the CPU side
            // lacks what the arena holds (`VICTORY_MEMORY_LAND_SENT`): a
            // list thread's `bring` may have stored them after the refresh
            // in front of the steps, and then nothing above tells of them.
            if land_sent::land_sent()
                && from < to
                && land_sent::side_differs(shadow, held.at + from, held.at + to)
            {
                crate::watch::wrote(held.at + from, to - from);
                land_sent::note_landed(shadow, held.at + from, held.at + to, 0);
            }
            shadow.resend(base + from, base + to);
        }
        // (`VICTORY_BVH_LATE`: a packed structure's bytes are taken whole,
        // the young pages of anything else not.)
        if late::on() {
            let kind = if whole {
                late::Kind::Packed
            } else {
                late::Kind::Other
            };
            self.late.stored(kind, shadow, held.at + from, held.at + to);
        }
    }

    /// (`VICTORY_BVH_WATCH` in the original tree, a diagnostic not ported:
    /// a no-op kept so the call sites read as there.)
    fn watch_ctx(&mut self, _ctx: &'static str) {}

    /// The pages shaders found empty since the last frame.
    fn take_faults(&mut self) {
        // (`VICTORY_SEAM_LOADS`, diagnostic builds: the card counts the
        // accesses across a page in dword 0, which no fault's place uses;
        // only added to there, so read without being set back.)
        if victory_shader::emit::seam_count() {
            // SAFETY: dword 0 of the faults' mapping.
            let now = unsafe { self.faults.1.read_volatile() };
            self.stats.seams += u64::from(now.wrapping_sub(self.seam_last));
            self.seam_last = now;
        }
        let mut pages = Vec::new();
        for i in 1..MEMORY_FAULTS as usize {
            // SAFETY: inside the faults' mapping; the GPU may be writing,
            // a number missed now is written again next frame.
            let at = unsafe { self.faults.1.add(i) };
            // SAFETY: as above.
            let page = unsafe { at.read_volatile() };
            if page != 0 {
                pages.push(u64::from(page));
                // SAFETY: as above.
                unsafe { at.write_volatile(0) };
            }
        }
        if pages.is_empty() {
            return;
        }
        pages.sort_unstable();
        self.watch_ctx("a fault");
        let mut made = 0;
        let (frame_bound, all_bound) = (faults_frame(), faults_all());
        // (`VICTORY_RT_NATIVE`: pages made ready inside the builder's calls'
        // extents this frame, and the end of the last, [`calls`].)
        let mut named = (0, 0);
        for &page in &pages {
            if self.copy_of(page).is_some() {
                // (Given one since the shader looked: by another fault
                // before it in the buffer, or ahead of a dispatch.)
                continue;
            }
            // `VICTORY_RT_NATIVE=1`: inside a structure the builder's calls
            // named, all of it, outside the bounds ([`calls`]).
            if self.serve_named(page, &mut named) {
                continue;
            }
            // `VICTORY_BVH_KNOWN=1`: inside a structure or input known, else
            // not at all; no bounds but the pages held (counted by kind,
            // `known`).
            if known::known() {
                if self.serve_known(page) {
                    made += 1;
                }
                continue;
            }
            if made >= frame_bound || self.faulted >= all_bound {
                // Left by the bounds alone.
                self.stats.left += 1;
                continue;
            }
            self.why = None;
            if self.map(page) {
                made += 1;
                self.faulted += 1;
                self.bring(page, page + 1);
            }
        }
        self.watch_ctx("");
        self.stats.faults += pages.len() as u64;
        // Each is an access that read 0 or was dropped.
        static SAID: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let said = SAID.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        if said < 40 || said.is_multiple_of(100) {
            let some: Vec<String> = pages
                .iter()
                .step_by(pages.len().div_ceil(12))
                .map(|&p| format!("{:#x}", p * PAGE))
                .collect();
            tracing::warn!(
                frame = self.frame,
                pages = pages.len(),
                made,
                held = self.pages.len(),
                ?some,
                left = self.stats.left,
                faulted = self.faulted,
                bounds = format_args!("{frame_bound} a frame, {all_bound} in all"),
                "title memory by address: shaders touched pages that had no copy (those accesses read 0 or were dropped); \
                 those that are the title's are there now unless the bounds were met (`left` since the last 10-s line)"
            );
        }
    }

    /// The structures named in a list's upload memory around `address`
    /// (instances of a top-level build: a structure's address is their last
    /// 8 bytes): the first page of each.
    fn named_in_upload(&mut self, address: u64) {
        let Some((from, len)) = crate::upload::block(address as usize) else {
            return;
        };
        // SAFETY: the block is handed out and stays mapped; the title wrote
        // it before it recorded the dispatch.
        let words = unsafe { std::slice::from_raw_parts(from as *const u64, len / 8) };
        let mut seen = std::collections::HashSet::new();
        self.watch_ctx("upload memory");
        for &word in words {
            if word & 0xFF == 0 && (1 << 32..1 << 37).contains(&word) && seen.insert(word / PAGE) {
                if self.map(word / PAGE) {
                    let page = word / PAGE;
                    self.bring(page, page + 1);
                }
            }
        }
        self.watch_ctx("");
    }

    /// A small title buffer whose results come back, if its pages are
    /// windows of title memory itself (or a copy of the buffer's own).
    fn small(&mut self, list: &HostList, start: u64, len: u64) {
        let mut at = start;
        while at < start + len {
            let page = at / PAGE;
            let n = ((page + 1) * PAGE).min(start + len) - at;
            self.map(page);
            if let Some(k) = self.copy_of(page)
                && !self.pages.contains_key(&page)
            {
                self.copies[k].refresh(list, at, n);
                self.copies[k].shader_writes(list, at, n, 1);
                self.stats.back += 1;
            }
            at += n;
        }
    }

    /// `VICTORY_BVH_INSTANCE_ARRAYS=1`: a LoadInstances array made ready
    /// whole ([`instance_arrays`]); the pages it spans (and those of the
    /// descriptions an array of pointers names).
    fn ready_instances(&mut self, i: Instances) -> u64 {
        let len = i.bytes();
        self.ready(i.address, len);
        let mut pages = (i.address + len - 1) / PAGE + 1 - i.address / PAGE;
        if i.pointers {
            let mut bytes = vec![0u8; len as usize];
            crate::host::copy_mapped(
                bytes.as_mut_ptr(),
                i.address as *const u8,
                len as usize,
                false,
            );
            let mut seen = std::collections::HashSet::new();
            for p in bytes.chunks_exact(8).take(POINTED_MOST) {
                let at = u64::from_le_bytes(p.try_into().unwrap_or_default());
                if at >= 1 << 32 && seen.insert(at / PAGE) {
                    self.ready(at, 64);
                    pages += 1;
                }
            }
        }
        pages
    }

    /// Every copy is brought up to date when `list` is submitted, after what
    /// it deferred so far (once until a copy of the title's intervenes).
    fn bring_up(&self, list: &HostList) {
        let (start, len) = self.directory.1.span();
        self.directory.1.refresh(list, start, len);
        for shadow in &self.copies {
            let (start, len) = shadow.span();
            shadow.refresh(list, start, len);
        }
    }

    /// Every ten seconds or so, what was used.
    fn report(&mut self) {
        let now = std::time::Instant::now();
        let (since, frame) = *self.stats.from.get_or_insert((now, self.frame));
        if now.duration_since(since).as_secs_f64() < 10.0 {
            return;
        }
        let frames = self.frame.wrapping_sub(frame).max(1) as f64;
        let s = std::mem::take(&mut self.stats);
        tracing::info!(
            "title memory by address: {} pages ({} MB) in {} arenas, {} copies in all; per frame {:.0} dispatches that read, {:.0} that build, \
             {:.1} pages that had no copy, {:.1} pages turned down, {:.1} results brought back; {:.0} pages looked at, {:.1} KB changed, \
             {:.1} packed structures ({} there), {:.2} ms; {} windows; since the last line {} KB of packed structures came and {} of them went, \
             and pages for constants {}, views written {}, others {}, upload memory {}, faults in all {}; \
             {:.1} a frame left without a copy by the bounds ({} a frame, {} in all: VICTORY_BVH_FAULTS, VICTORY_BVH_FAULTS_ALL)",
            self.pages.len(),
            (self.pages.len() as u64 * PAGE) >> 20,
            self.arenas.len(),
            self.copies.len(),
            s.uses[0] as f64 / frames,
            s.uses[1] as f64 / frames,
            s.faults as f64 / frames,
            s.unknown as f64 / frames,
            s.back as f64 / frames,
            s.looked as f64 / frames,
            s.changed as f64 / 1024.0 / frames,
            s.packed as f64 / frames,
            self.packed.len(),
            s.micros as f64 / 1000.0 / frames,
            self.windows,
            s.packed_bytes >> 10,
            s.gone,
            s.came[0],
            s.came[1],
            s.came[2],
            s.came[3],
            self.faulted,
            s.left as f64 / frames,
            faults_frame(),
            faults_all()
        );
        rt_texture_line(self.pages.len(), self.free.len());
        if s.reclaimed != [0; 2] || !self.retiring.is_empty() {
            tracing::info!(
                "title memory by address (VICTORY_BVH_RECLAIM={}, _COLD={}): since the last line {} pages given back as their title memory                  went, {} as cold; {} places in quarantine",
                u8::from(reclaim::on()),
                u8::from(reclaim::cold()),
                s.reclaimed[0],
                s.reclaimed[1],
                self.retiring.len()
            );
        }
        if let Some(line) = land_sent::report_line(frames) {
            tracing::info!("{line}");
        }
        if victory_shader::emit::seam_count() {
            tracing::info!(
                "title memory by address (VICTORY_SEAM_LOADS {:?}): {:.1} accesses a frame of several dwords crossed a 64 KiB page ({} since the last line){}",
                victory_shader::emit::seam_loads(),
                s.seams as f64 / frames,
                s.seams,
                if victory_shader::emit::seam_loads() == victory_shader::emit::Seams::On {
                    ", each dword taken from its own page"
                } else {
                    ", read as before from the first byte's page"
                }
            );
        }
        self.stats.from = Some((now, self.frame));
    }
}

/// Every ten seconds with ray tracing on (beta13 team d): what the
/// structures hold of the card and what the textures wait for, side by side,
/// to measure "textures fail with ray tracing on" (`held` pages held, `free`
/// pages free in arenas).
fn rt_texture_line(held: usize, free: usize) {
    use std::sync::atomic::Ordering::Relaxed;
    let [on_card, in_pc] = crate::shadow::ARENA_BYTES
        .each_ref()
        .map(|b| b.load(Relaxed) >> 20);
    let memory = crate::host::host().and_then(|h| h.video_memory());
    let [budget, used] = memory.map_or([0, 0], |m| [m[0] >> 20, m[1] >> 20]);
    let line = memory.map_or(0, |m| crate::resource::room_line(m[0]) >> 20);
    let room = crate::resource::room_lately();
    let away = crate::draw::HEAP_TEXTURES_QUEUE[2].load(Relaxed);
    let held_slots = crate::draw::HEAP_TEXTURES_HELD_ROOM.load(Relaxed);
    let full_passes = crate::draw::HEAP_TEXTURES_FULL.load(Relaxed);
    tracing::info!(
        "ray tracing and textures: BVH pages held {} MB of {} MB at most (VICTORY_BVH_HELD_MB), {} MB free in arenas; arenas {on_card} MB          on the card, {in_pc} MB in the PC's memory (VICTORY_RT_TEXTURES_FIRST={}, reserve {} MB); the card {used} MB in use of a budget          of {budget} MB, the textures' line {line} MB: {}; textures waiting for title memory {away}; since the start {held_slots}          texture slots held for want of card room, {full_passes} texture passes found no room",
        (held as u64 * PAGE) >> 20,
        (most() as u64 * PAGE) >> 20,
        (free as u64 * PAGE) >> 20,
        u8::from(crate::shadow::rt_textures_first()),
        crate::shadow::rt_texture_reserve() >> 20,
        if room {
            "room"
        } else {
            "no room, new textures wait"
        },
    );
}

/// A list with this key ([`HostList::used`]) asks the builder for sizes.
const SIZES: usize = usize::MAX - (9 << 33);

/// Whether a submission that asks for the sizes of structures is waited for,
/// and landed, before the title goes on (`VICTORY_BVH_SIZES_WAIT=1`; off).
///
/// Off: it does not help. In run light-15, with it, 33 of 154 copies had the
/// slot's old size still (all of them recorded one frame after the size was
/// asked for) against 53 of 230 in light-11, 48 of 275 dynamic structures
/// were good, and the title asks in every frame, so every frame waits (109 ms
/// against 90). The title reads the slot before our submission of the asking
/// list is through, or reads it for another purpose; not known.
///
/// The title asks for a new structure's compacted size (a program of one
/// thread stores it into a small buffer), reads it a frame or two later
/// without looking whether it is there, takes memory of that size and copies
/// the structure into it. With submissions that land up to two frames late it
/// read what the slot held before, some other structure's size, and the copy
/// wrote over its neighbours: of 230 such copies of run light-11, 99 were
/// asked for two frames earlier and landed in that frame, none of those with
/// the right size.
fn sizes_wait() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("VICTORY_BVH_SIZES_WAIT").is_some_and(|v| v == "1"))
}

/// Whether a dispatch of the builder is its program of a structure's size:
/// one thread, the structure's address and what to store (1: the compacted
/// size) as constants, a small title buffer to store into.
fn asks_size(written: &[u64], constants: &[u32], threads: Option<[u32; 3]>) -> bool {
    threads == Some([1, 1, 1])
        && matches!(*constants, [_, hi, 1..=3, ..] if (1..0x20).contains(&hi))
        && written
            .first()
            .is_some_and(|&at| crate::shadow::in_buffer(at, 1).is_some_and(|b| b.1 <= BACK))
}

/// Whether one of `lists` asks for sizes.
pub(crate) fn asked_sizes<'a>(lists: impl Iterator<Item = &'a HostList>) -> bool {
    let mut lists = lists;
    let asked = sizes_wait() && lists.any(|l| l.used(SIZES));
    if asked {
        static TIMES: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let n = TIMES.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
        if n.is_power_of_two() || n.is_multiple_of(100) {
            tracing::info!(
                n,
                frame = crate::frame::current(),
                "submissions that ask for structures' sizes, waited for"
            );
        }
    }
    asked
}

/// [`fill`] of a page stores by address do not reach.
fn close(entry: *mut u32, n: usize, offset: u64) {
    fill(entry, n | MEMORY_READ_ONLY as usize, offset);
}

/// The offset first: a shader that sees the number sees it too.
fn fill(entry: *mut u32, n: usize, offset: u64) {
    // SAFETY: an entry of the directory, under the mutex.
    unsafe {
        entry.add(1).write_volatile(offset as u32);
        entry.write_volatile(n as u32 + 1);
    }
}

/// The bytes of a packed structure whose first two dwords these are: the
/// version (6) with the marks of a bottom level and of one that is packed,
/// and its size unpacked in 64-byte nodes.
fn packed_len(header: u64) -> Option<u64> {
    let (version, nodes) = (header as u32, header >> 32);
    let marks = version >> 16;
    // The header counts its nodes of 64 bytes without the last one: the
    // builder's own program of a structure's size stores one more.
    let len = (nodes + 1) * 64;
    (version & 0xFFFF == 6 && marks & 0x8100 == 0x8100 && nodes > 0 && len <= PACKED).then_some(len)
}

/// Puts what `title` holds into `ours` (what was last taken): the dwords that
/// differ. How many.
fn merge(title: &[u8; PIECE], ours: &mut [u8], never: bool) -> usize {
    if never {
        ours.copy_from_slice(title);
        return PIECE / 4;
    }
    if ours == title {
        return 0;
    }
    let mut changed = 0;
    for (t, o) in title.chunks_exact(4).zip(ours.chunks_exact_mut(4)) {
        if t != o {
            o.copy_from_slice(t);
            changed += 1;
        }
    }
    changed
}

/// Before a draw whose shader reads title memory by address: what its
/// root arguments name is made ready (`addresses`: its root views, of them
/// `written` those it writes; `constants`: its root constants, see the
/// module; `instances`: a LoadInstances' array; `inputs`: what a
/// ReloadTriangles or LoadTriangles reads geometry from, [`known`]), every
/// numbered copy
/// has its view in `heap`'s run and is brought up to date when `list` is
/// submitted. None if the host cannot hold it; the draw is then dropped.
#[allow(clippy::too_many_arguments)]
pub(crate) fn ready(
    list: &HostList,
    heap: &HostHeap,
    addresses: &[u64],
    written: &[u64],
    constants: &[u32],
    use_: Use,
    threads: Option<[u32; 3]>,
    instances: Option<Instances>,
    inputs: Option<Inputs>,
) -> Option<Ready> {
    let mut guard = MEMORY.lock().unwrap_or_else(|e| e.into_inner());
    if guard.is_none() {
        *guard = Memory::new();
    }
    let m = guard.as_mut()?;
    let frame = crate::frame::current();
    if m.frame != frame {
        m.frame = frame;
        m.refused.clear();
        m.take_faults();
        m.look_again();
        m.report();
        m.report_keep();
        m.report_calls();
        m.report_at_submit();
        m.report_ready_skip();
        m.report_late();
        m.report_rt_inputs();
        m.title_writes_frame();
        if known::on() {
            m.known_frame();
        }
        #[cfg(feature = "diagnostics")]
        m.trace.look(frame);
    }
    // (`VICTORY_RT_INPUTS`: what build calls named since, before this
    // dispatch, the build's own, is recorded.)
    if rt_inputs::inputs_on() {
        m.ready_inputs();
    }
    #[cfg(feature = "diagnostics")]
    if use_ != Use::Reads {
        m.trace
            .dispatch(frame, list, addresses, written, constants, threads);
    }
    let builds = use_ != Use::Reads;
    // (`VICTORY_BVH_INPUTS_AT_SUBMIT`: the arena pages it names, from here
    // to [`Memory::at_submit_step`].)
    if builds && at_submit::on() {
        m.at_submit.collecting = Some(Vec::new());
    }
    if builds && sizes_wait() && asks_size(written, constants, threads) {
        list.first_use(SIZES);
    }
    // From FiveNine/victory-proton ae1624b6: the slot a size is asked into,
    // so that copies out of it are made once the list has run
    // (`VICTORY_SLOT_COPY_LATE`, [`slot_copy`]).
    if builds
        && asks_size(written, constants, threads)
        && let Some(&slot) = written.first()
    {
        slot_copy::noted(slot);
    }
    // (`known`: sizes the builder is asked for, copies to a place of one;
    // with `VICTORY_RT_NATIVE` the structures its calls named, [`calls`].)
    if builds && known::on() {
        m.calls_named();
        m.sizes_named(written, constants, threads);
    }
    while builds
        && m.free.len() < SPARE
        && m.pages.len() + m.free.len() + m.retiring.len() < most()
        && m.another()
    {}
    m.stats.uses[usize::from(builds)] += 1;
    // Once per list and page named: the builder dispatches hundreds of times
    // a frame with the same arguments.
    const READ: usize = usize::MAX - 0x6d;
    let named =
        |kind: usize, at: u64| list.first_use(usize::MAX - (kind << 26) - (at / PAGE) as usize);
    // A title address in two constants (low dword, then bits 32 to 39), or
    // in one in 256-byte units (the builder's alone). A constant that only
    // looks like one names memory nothing reads; one that is not the title's
    // memory is refused.
    let held = |m: &Memory| m.pages.len() as u64;
    let before = held(m);
    for (i, &c) in constants.iter().enumerate() {
        if let Some(&high) = constants.get(i + 1)
            && (1..=0x1F).contains(&high)
            && c >= 0x1_0000
        {
            let at = u64::from(c) | u64::from(high) << 32;
            if named(1, at) {
                m.ready(at, 1);
            }
        }
        if builds && (0x0100_0000..0x2000_0000).contains(&c) {
            let at = u64::from(c) << 8;
            if named(1, at) {
                m.ready(at, 1);
            }
        }
    }
    // A LoadInstances array (`instances`): once per list and array.
    let mut instances_known = None;
    if let Some(i) = instances.filter(|_| builds)
        && list.first_use(usize::MAX - (7 << 33) - (i.address >> 8 & 0xFFFF_FFFF) as usize)
    {
        if instance_arrays() {
            m.ready_instances(i);
        }
        instances_known = known::on().then_some(i);
    }
    let mut came = [held(m) - before, 0, 0, 0];
    // (`known`.) A LoadInstances' array and the bottom levels it names; a
    // ReloadTriangles' or LoadTriangles' geometry, once per list and inputs.
    // (Their pages are told in their own line, not among those above.)
    if let Some(i) = instances_known {
        m.instances_named(i);
    }
    if let Some(inputs) = inputs.filter(|_| builds && known::on())
        && list.first_use(usize::MAX - (8 << 33) - (inputs.key() & 0xFFFF_FFFF) as usize)
    {
        m.inputs_named(inputs);
    }
    for &at in addresses.iter().filter(|&&a| a >= 1 << 32) {
        // (Several structures to a page.)
        let mut packed = false;
        if builds
            && list.first_use(usize::MAX - (3 << 33) - (at >> 8) as usize)
            && crate::shadow::in_buffer(at, 1).is_none()
            && m.possible(at / PAGE)
        {
            // What it needs, as far as it is known now; the rest when the
            // list is submitted ([`Memory::land`]).
            if let Some((len, _)) = m.packed_at(at) {
                packed = true;
                if known::on() {
                    m.packed_known(at, len);
                }
                for page in at / PAGE..=(at + len - 1) / PAGE {
                    let new = m.copy_of(page).is_none();
                    if m.map(page)
                        && new
                        && let Some(held) = m.pages.get_mut(&page)
                    {
                        held.theirs = true;
                    }
                }
                // (`land` takes a packed structure at the submission: not
                // among the pages taken again there.)
                let collecting = m.at_submit.collecting.take();
                m.bring(at / PAGE, (at + len - 1) / PAGE + 1);
                m.at_submit.collecting = collecting;
                // (`VICTORY_BVH_LATE`: the pages it is unpacked into without
                // an entry; `land` may give them one at the submission.)
                if late::on() {
                    m.late_written(at / PAGE, (at + len - 1) / PAGE);
                }
            }
            // (`known`: its inputs and scratch memory.)
            if known::on() && !packed {
                m.view_named(at);
            }
            list.defer_host(move || {
                if let Some(m) = MEMORY.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
                    m.land(at);
                }
            });
            m.bring_up(list);
        }
        if builds
            && written.contains(&at)
            && list.first_use(usize::MAX - (4 << 33) - (at >> 2 & 0x7FFF_FFFF) as usize)
        {
            if let Some((start, len)) = crate::shadow::in_buffer(at, 1)
                && len <= BACK
                && use_ == (Use::Builds { back: true })
                && list.first_use(usize::MAX - (5 << 33) - (start >> 2 & 0x7FFF_FFFF) as usize)
            {
                m.small(list, start, len);
            }
            m.opens(at);
            if !packed && crate::shadow::in_buffer(at, 1).is_none() {
                #[cfg(feature = "diagnostics")]
                {
                    let built = m.dump.built.entry(at).or_insert((frame, frame, 0));
                    (built.1, built.2) = (frame, built.2 + 1);
                }
                let before = held(m);
                // (`known`: with AHEAD the structure's size where known; with
                // KNOWN or AHEAD it is known, its pages marked the builder's.
                // `VICTORY_RT_NATIVE`: as long as the builder's calls said.)
                let len = match calls::extent_at(at, true) {
                    Some(len) => len,
                    None if known::on() => m.written_len(at),
                    None => BUILT,
                };
                m.readying_written = true;
                m.ready(at, len);
                m.readying_written = false;
                // (`VICTORY_BVH_LATE`: its pages without an entry.)
                if late::on() {
                    m.late_written(at / PAGE, (at + len.max(1) - 1) / PAGE);
                }
                came[1] += held(m).saturating_sub(before);
                if known::on() {
                    m.built(at, len);
                }
            }
        }
        if packed || !named(2, at) {
            continue;
        }
        let before = held(m);
        match crate::shadow::in_buffer(at, 1) {
            Some(_) => {
                m.ready(at, 1);
                m.named_in_upload(at);
                came[3] += held(m).saturating_sub(before);
            }
            None => {
                // (`VICTORY_RT_NATIVE`: a structure a program walks, or memory
                // a stage reads, all of it where the builder's calls sized it.)
                m.ready(
                    at,
                    calls::extent_at(at, false).unwrap_or(if builds { VIEW } else { PAGE }),
                );
                came[2] += held(m).saturating_sub(before);
            }
        }
    }
    // From FiveNine/victory-proton f7ace5b8 (`VICTORY_BVH_GEOMETRY=1`, off):
    // the leaf-unpacking stage reads triangles through 48-byte
    // geometry records whose index and vertex buffers no view names; read
    // the records (the title CPU's) and make those buffers ready, once per
    // list and table ([`geometry`]).
    if builds && geometry::is_unpack(threads, constants) && geometry::on() {
        for &table in addresses {
            if table < 1 << 32
                || table >= 1 << 40
                || table & 7 != 0
                || !list.first_use(usize::MAX - (10 << 33) - (table >> 3 & 0xFFFF_FFFF) as usize)
            {
                continue;
            }
            for (ib, ib_len, vb, vb_len) in geometry::records(table) {
                if ib_len > 0 {
                    m.ready(ib, ib_len);
                }
                m.ready(vb, vb_len);
            }
        }
    }
    // (`VICTORY_RT_POINTED`: the addresses in the root views' headers, once
    // per list and page; with the diagnostics feature and it or
    // `VICTORY_RT_INPUTS`, what covered them already, counted. After the
    // root views themselves, so what it brings is its own.)
    if builds {
        m.pointed(addresses, inputs, |at| named(4, at));
    }
    for (sum, n) in m.stats.came.iter_mut().zip(came) {
        *sum += n;
    }
    if builds {
        m.at_submit_step(list, frame);
    }
    let key = std::ptr::from_ref(heap) as usize;
    let uint4 = victory_shader::emit::memory_uint4();
    let (base, made) = match m.heaps.get(&key) {
        Some(&run) => run,
        None => {
            // Held for the heap's life: not given back with a list's slots.
            // From eikkapine/victory-amd PR #39 (99c430d,
            // `VICTORY_MEMORY_UINT4`): twice as long, the structured views of
            // 16-byte elements following the raw ones.
            let base = heap.dynamic(if uint4 { 2 * STRUCTURED } else { COPIES + 1 })?;
            // Every slot of the run: a number shows no view of another kind.
            for n in 0..=COPIES {
                heap.null_raw_uav_at(base + n);
                if uint4 {
                    heap.structured_uav_at(base + STRUCTURED + n, None, 16, 0);
                }
            }
            (base, 0)
        }
    };
    for (n, shadow) in m.copies.iter().enumerate().skip(made as usize) {
        let (_, len) = shadow.span();
        heap.raw_uav_at(base + 1 + n as u32, &shadow.buffer, 0, len);
        if uint4 {
            heap.structured_uav_at(
                base + STRUCTURED + 1 + n as u32,
                Some(&shadow.buffer),
                16,
                len,
            );
        }
    }
    m.heaps.insert(key, (base, m.copies.len() as u32));
    // Every copy by every list that has come to by-address memory, whoever
    // numbered it: an arena another list made while this one was being
    // recorded was brought up to date by that list's submission alone, which
    // may run after this one's (structures unpacked from zeros, and then
    // written over by the arena's first upload: in frames that stream much in
    // half of them, run light-8).
    let first_read = list.first_use(READ);
    if list.first_use(usize::MAX - (6 << 33) - m.copies.len()) {
        m.bring_up(list);
    }
    if first_read {
        list.keep(&m.faults.0);
        #[cfg(feature = "diagnostics")]
        m.dump(list, addresses);
    }
    #[cfg(feature = "diagnostics")]
    if use_ == Use::Reads {
        m.dump.walked(addresses);
    }
    let directory = &m.directory.1;
    Some(Ready {
        directory: directory.gpu(directory.span().0),
        faults: m.faults.2,
        base,
    })
}

/// `VICTORY_BVH_TRACE=1`: the sizes the builder is asked for (its program of
/// one thread that stores a structure's compacted size) and when title memory
/// has them, and the copies to a place of that size.
#[cfg(feature = "diagnostics")]
mod trace {
    use super::*;

    #[derive(Default)]
    pub(super) struct Trace {
        /// Frame, where the size goes, the structure, what title memory had.
        asked: Vec<(u64, u64, u64, u64)>,
        /// By structure, what its size was when last seen to change.
        sizes: HashMap<u64, (u64, u64)>,
        said: u32,
    }

    fn on() -> bool {
        static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        *ON.get_or_init(|| std::env::var_os("VICTORY_BVH_TRACE").is_some_and(|v| v == "1"))
    }

    fn value(at: u64) -> u64 {
        let mut b = [0u8; 8];
        crate::host::copy_mapped(b.as_mut_ptr(), at as *const u8, 8, false);
        u64::from_le_bytes(b)
    }

    impl Trace {
        fn say(&mut self, text: String) {
            self.said += 1;
            if self.said < 6000 {
                tracing::info!("bvh trace: {text}");
            }
        }

        pub(super) fn look(&mut self, frame: u64) {
            if !on() {
                return;
            }
            let mut gone = Vec::new();
            for i in 0..self.asked.len() {
                let (then, at, structure, was) = self.asked[i];
                let now = value(at);
                if now != was {
                    self.sizes.insert(structure, (now, frame));
                    gone.push(i);
                    self.say(format!("frame {frame}: size of {structure:#x} at {at:#x} asked in {then}: {was:#x} -> {now:#x}"));
                } else if frame > then + 60 {
                    gone.push(i);
                    self.say(format!("frame {frame}: size of {structure:#x} at {at:#x} asked in {then}: still {was:#x}"));
                }
            }
            for i in gone.into_iter().rev() {
                self.asked.swap_remove(i);
            }
        }

        pub(super) fn dispatch(
            &mut self,
            frame: u64,
            list: &HostList,
            addresses: &[u64],
            written: &[u64],
            constants: &[u32],
            threads: Option<[u32; 3]>,
        ) {
            if !on() {
                return;
            }
            let _ = addresses;
            let list = std::ptr::from_ref(list) as usize & 0xFFFF_FFFF;
            if threads == Some([1, 1, 1])
                && let [lo, hi, mode, ..] = *constants
                && (1..=3).contains(&mode)
                && hi < 0x20
                && let Some(&at) = written.first()
                && crate::shadow::in_buffer(at, 1).is_some_and(|b| b.1 <= BACK)
            {
                let structure = u64::from(lo) | u64::from(hi) << 32;
                let was = value(at);
                self.say(format!("frame {frame} list {list:x}: asks mode {mode} of {structure:#x} to {at:#x}, there {was:#x}"));
                if mode == 1 {
                    self.asked.push((frame, at, structure, was));
                }
            } else if threads == Some([32, 1, 1])
                && let [from, to] = *written
                && [from, to]
                    .iter()
                    .all(|&a| a >= 1 << 32 && crate::shadow::in_buffer(a, 1).is_none())
            {
                let known = self.sizes.get(&from).copied();
                self.say(format!("frame {frame} list {list:x}: copies {from:#x} to {to:#x} constants {:x?}, its size was {known:x?}", &constants[..constants.len().min(4)]));
            }
        }
    }
}

/// `VICTORY_MEMORY_DUMP=<folder>`: when a file `go` appears there, the arenas
/// as the card holds them are copied out and written (`arena-<n>.bin`), with
/// `pages.txt` (title page, arena, offset) and the structures the walking
/// programs were given: to look at the structures offline.
#[cfg(feature = "diagnostics")]
mod dump {
    use super::*;

    #[derive(Default)]
    pub(super) struct Dump {
        walked: std::collections::BTreeSet<u64>,
        /// Views the builder was given to write outside buffers: the first
        /// and the last frame, how often.
        pub(super) built: std::collections::BTreeMap<u64, (u64, u64, u64)>,
        /// The frame it is written at, and the copies.
        due: Option<(u64, Vec<(ID3D12Resource, usize)>)>,
        done: bool,
    }

    impl Dump {
        pub(super) fn walked(&mut self, addresses: &[u64]) {
            if !self.done && self.walked.len() < 64 {
                self.walked.extend(addresses);
            }
        }
    }

    fn folder() -> Option<&'static std::path::PathBuf> {
        static FOLDER: std::sync::OnceLock<Option<std::path::PathBuf>> = std::sync::OnceLock::new();
        FOLDER
            .get_or_init(|| std::env::var_os("VICTORY_MEMORY_DUMP").map(Into::into))
            .as_ref()
    }

    fn turn(
        buffer: &ID3D12Resource,
        before: D3D12_RESOURCE_STATES,
        after: D3D12_RESOURCE_STATES,
    ) -> D3D12_RESOURCE_BARRIER {
        D3D12_RESOURCE_BARRIER {
            Type: D3D12_RESOURCE_BARRIER_TYPE_TRANSITION,
            Flags: D3D12_RESOURCE_BARRIER_FLAG_NONE,
            Anonymous: D3D12_RESOURCE_BARRIER_0 {
                Transition: std::mem::ManuallyDrop::new(D3D12_RESOURCE_TRANSITION_BARRIER {
                    // SAFETY: the same pointer, not counted; the barrier is
                    // used while the buffer lives.
                    pResource: unsafe { std::mem::transmute_copy(buffer) },
                    Subresource: D3D12_RESOURCE_BARRIER_ALL_SUBRESOURCES,
                    StateBefore: before,
                    StateAfter: after,
                }),
            },
        }
    }

    impl Memory {
        /// At a list's first use: the copies are recorded into it.
        pub(super) fn dump(&mut self, list: &HostList, _: &[u64]) {
            let Some(folder) = folder() else { return };
            if let Some((due, _)) = &self.dump.due {
                if self.frame < *due {
                    return;
                }
                let copies = self.dump.due.take().map(|d| d.1).unwrap_or_default();
                let mut text = String::new();
                for a in &self.dump.walked {
                    text += &format!("walked {a:#x}\n");
                }
                for (a, (first, last, n)) in &self.dump.built {
                    text += &format!("built {a:#x} {first} {last} {n}\n");
                }
                for (a, p) in &self.packed {
                    text += &format!("packed {a:#x} {} {}\n", p.len, p.frame);
                }
                text += &format!("frame {}\n", self.frame);
                for (page, held) in &self.pages {
                    let arena = self
                        .arenas
                        .iter()
                        .position(|a| a.0 == held.copy)
                        .unwrap_or(usize::MAX);
                    let at = held.at - self.arenas[arena].1;
                    text += &format!("{:#x} {arena} {at:#x}\n", page * PAGE);
                }
                let _ = std::fs::write(folder.join("pages.txt"), text);
                for (n, (_, data)) in copies.iter().enumerate() {
                    // SAFETY: a mapping of an arena's bytes; the copies ran
                    // frames ago.
                    let bytes =
                        unsafe { std::slice::from_raw_parts(*data as *const u8, ARENA as usize) };
                    let _ = std::fs::write(folder.join(format!("arena-{n}.bin")), bytes);
                }
                tracing::info!(
                    arenas = copies.len(),
                    "title memory by address: the arenas are written out"
                );
                return;
            }
            if self.dump.done || !folder.join("go").exists() {
                return;
            }
            self.dump.done = true;
            let Some(host) = host() else { return };
            let mut copies = Vec::new();
            for &(n, _) in &self.arenas {
                let buffer = &self.copies[n].buffer;
                let Some((to, data)) = host.shared_buffer(ARENA) else {
                    break;
                };
                // SAFETY: an open list; live buffers of those sizes. The list
                // has not used the arena yet.
                unsafe {
                    list.list.ResourceBarrier(&[turn(
                        buffer,
                        D3D12_RESOURCE_STATE_COMMON,
                        D3D12_RESOURCE_STATE_COPY_SOURCE,
                    )]);
                    list.list.CopyBufferRegion(&to, 0, buffer, 0, ARENA);
                    list.list.ResourceBarrier(&[turn(
                        buffer,
                        D3D12_RESOURCE_STATE_COPY_SOURCE,
                        D3D12_RESOURCE_STATE_COMMON,
                    )]);
                }
                list.keep(&to);
                copies.push((to, data as usize));
            }
            self.dump.due = Some((self.frame + 12, copies));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_piece_takes_what_changed() {
        let mut title = [7u8; PIECE];
        let mut ours = vec![0u8; PIECE];
        assert_eq!(merge(&title, &mut ours, true), PIECE / 4);
        assert_eq!(ours, title);
        assert_eq!(merge(&title, &mut ours, false), 0);
        // A dword of it.
        title[41] = 8;
        assert_eq!(merge(&title, &mut ours, false), 1);
        assert_eq!(ours, title);
    }

    #[test]
    fn load_instances_names_its_array_in_its_constants() {
        // Constants as a dispatch of the prison scene's 2,555 instances
        // would give them (address 0xd5ed8d400, the stage 0 log).
        // Bit 4 of constant 8 set: the descriptions themselves (as every
        // dispatch of runs 184 and 185 has it).
        let mut c = [0u32; 10];
        (c[2], c[3], c[6], c[8]) = (0x5ed8_d400, 0xd, 2555, 16);
        let i = Instances::from_constants(&c).unwrap();
        assert_eq!(
            i,
            Instances {
                address: 0xd_5ed8_d400,
                count: 2555,
                pointers: false
            }
        );
        assert_eq!(i.bytes(), 2555 * 64);
        // Four pages (from 0xd400 in the first): only the first is made
        // ready without the switch, its first 176 descriptions.
        assert_eq!((i.address + i.bytes() - 1) / PAGE - i.address / PAGE + 1, 4);
        // Clear: an array of pointers to them.
        c[8] = 0;
        let i = Instances::from_constants(&c).unwrap();
        assert!(i.pointers);
        assert_eq!(i.bytes(), 2555 * 8);
        c[6] = 1 << 20;
        assert_eq!(
            Instances::from_constants(&c).unwrap().bytes(),
            INSTANCES_MOST * 8
        );
        // No address, no count, or too few constants: none.
        assert_eq!(Instances::from_constants(&[0; 10]), None);
        c[6] = 0;
        assert_eq!(Instances::from_constants(&c), None);
        assert_eq!(Instances::from_constants(&c[..8]), None);
    }

    #[test]
    fn the_pages_held_are_bounded_by_the_switch() {
        assert_eq!(held_pages(None), MOST);
        assert_eq!(held_pages(Some("lots")), MOST);
        assert_eq!(held_pages(Some(" 1536 ")), 1536 * 16);
        assert_eq!(held_pages(Some("64")), 256 * 16);
        assert_eq!(held_pages(Some("99999")), MOST);
    }

    #[test]
    fn the_bounds_on_pages_from_faults() {
        assert_eq!(parse_bound(None, FAULTS_ALL), 2048);
        assert_eq!(parse_bound(Some(""), FAULTS_ALL), 2048);
        assert_eq!(parse_bound(Some(" 24576 "), FAULTS_ALL), 24576);
        assert_eq!(parse_bound(Some("0"), FAULTS), 0);
        assert_eq!(parse_bound(Some("-5"), FAULTS), FAULTS);
        assert_eq!(parse_bound(Some("lots"), FAULTS), FAULTS);
    }

    #[test]
    fn a_packed_structure_is_known_by_its_header() {
        let header = |version: u32, nodes: u32| u64::from(version) | u64::from(nodes) << 32;
        assert_eq!(packed_len(header(0x8102_0006, 0x9a1a)), Some(0x9a1b * 64));
        // Unpacked, a top level, another version, no size, too big.
        assert_eq!(packed_len(header(0x8002_0006, 0x9a1a)), None);
        assert_eq!(packed_len(header(0x0000_0006, 5)), None);
        assert_eq!(packed_len(header(0x8102_0007, 5)), None);
        assert_eq!(packed_len(header(0x8102_0006, 0)), None);
        assert_eq!(packed_len(header(0x8102_0006, 1 << 21)), None);
    }
}
