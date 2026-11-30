//! What the title's calls of its ray-tracing structure builder say
//! (`victory_hle::modules::bvh_builder`, with `VICTORY_RT_NATIVE=1`): where a
//! structure being built, copied to or unpacked lies and how long it is, and
//! its scratch memory, as the builder's own size calculation gives them; and
//! with `VICTORY_RT_SIZES_CPU=1` the compacted sizes the title reads back,
//! answered on the CPU when the build is recorded.
//!
//! Port of Kemerd/VIctory-NVIDIA-RT (rt-native-builder-calls: 685f4c08,
//! fa9c4897) and of another private NVIDIA build (the compacted
//! sizes, the copies sized by them, the unpacking calls' extents), adapted to
//! this tree: the extents feed the readiness this module already has
//! (`ready`'s lengths, the faults) and the registry of [`known`]
//! (`VICTORY_BVH_KNOWN`, `VICTORY_BVH_AHEAD`) as sized structures; where no
//! call named a structure, everything is as before.
//!
//! Switches (read once):
//! - `VICTORY_RT_NATIVE=1` (off): the interposer runs (`victory_hle`), and the
//!   structure builder runs as with `VICTORY_BVH_BUILDER=1` ([`builder_asked`]:
//!   either switch). Off: nothing here is reached; no extent is ever noted.
//! - `VICTORY_RT_EXTENTS` (with `VICTORY_RT_NATIVE=1`; unset: on): `0` notes the
//!   calls' extents and uses none of them (the interposer only counts and,
//!   with `VICTORY_RT_SIZES_CPU`, answers sizes); `nofaults` uses them for
//!   `ready`'s lengths and the registry but serves no fault from them.
//! - `VICTORY_RT_SIZES_CPU=1` (off; needs `VICTORY_RT_NATIVE=1`): see
//!   [`sizes_cpu`].
//!
//! Beside this tree's switches (both names work where they control the same
//! thing):
//! - `VICTORY_RT_NATIVE=1` turns on what `VICTORY_BVH_BUILDER=1` does (the
//!   builder's programs run, its pipelines are kept, the low memory reserved
//!   early), and the interposer besides; `VICTORY_BVH_BUILDER=1` alone is as
//!   before (no interposer, no extents).
//! - `VICTORY_RT_SIZES_CPU` and `VICTORY_BVH_SIZES_WAIT` are two answers to the
//!   same race (the title reading a compacted size before it lands); they do
//!   not touch each other, and with the first the second is not needed.
//! - `VICTORY_RT_TRACE` logs the builder's calls (`victory_hle`);
//!   `VICTORY_BVH_TRACE` (diagnostics) the size programs and copies at their
//!   dispatches. With `VICTORY_RT_SIZES_CPU` the latter's sizes read "still"
//!   the answer: the builder's own store is kept out of title memory.
//! - `VICTORY_BVH_AHEAD` / `VICTORY_BVH_KNOWN`: the registry they keep gets the
//!   calls' extents too ([`Memory::calls_named`]); what the dispatches name
//!   (geometry, LoadInstances' bottom levels) stays theirs. That NVIDIA
//!   build's `VICTORY_RT_INPUTS` and `VICTORY_RT_POINTED` (on there by
//!   default) were said here to do much the same from the calls and the root
//!   views; that NVIDIA build found otherwise (ReloadTriangles' geometry table,
//!   named only in a root view's header, read as zeros once the faults' budget
//!   was spent). Both are ported, off by default, in [`super::rt_inputs`],
//!   whose diagnostics line counts how many of the root views' addresses the
//!   registry covered already. Not taken: `VICTORY_RT_PREFETCH`,
//!   `VICTORY_RT_CENSUS`, `VICTORY_DXR`.
//!
//! Memory: at most [`EXTENTS_MOST`] extents (16 bytes each, about 2 MB),
//! [`NOTED_MOST`] waiting for the registry and [`ANSWERED_MOST`] slots; the
//! pages made ready count against [`MOST`] like any other. With
//! `VICTORY_RT_SIZES_CPU` the title allocates each compacted copy at the
//! structure's whole size (its line says how much more than the builder's
//! own compacted sizes).

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::{OnceLock, RwLock};

use super::*;

/// `VICTORY_RT_NATIVE=1`.
pub(crate) fn native() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("VICTORY_RT_NATIVE").is_some_and(|v| v == "1"))
}

/// Whether the title's own ray tracing is asked for: its structure builder
/// runs (`VICTORY_BVH_BUILDER=1`), which `VICTORY_RT_NATIVE=1` asks for as
/// well (ported from another private NVIDIA build). Neither:
/// nothing changes.
pub(crate) fn builder_asked() -> bool {
    static ASKED: OnceLock<bool> = OnceLock::new();
    *ASKED.get_or_init(|| {
        ["VICTORY_BVH_BUILDER", "VICTORY_RT_NATIVE"]
            .iter()
            .any(|n| std::env::var_os(n).is_some_and(|v| v == "1"))
    })
}

/// What `VICTORY_RT_EXTENTS` lets the extents do.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Feed {
    Off,
    Lengths,
    All,
}

fn parse_feed(v: Option<&str>) -> Feed {
    match v.map(str::trim) {
        Some("0") => Feed::Off,
        Some("nofaults") => Feed::Lengths,
        _ => Feed::All,
    }
}

fn feed() -> Feed {
    static FEED: OnceLock<Feed> = OnceLock::new();
    *FEED.get_or_init(|| {
        if !native() {
            return Feed::Off;
        }
        let feed = parse_feed(std::env::var("VICTORY_RT_EXTENTS").ok().as_deref());
        tracing::info!(
            ?feed,
            "ray tracing: the title's builder calls go through ours (VICTORY_RT_NATIVE); their extents: Off noted only, \
             Lengths for what is made ready and the registry, All also faults served whole inside them (VICTORY_RT_EXTENTS)"
        );
        feed
    })
}

/// The extents are used for what is made ready ([`extent_at`]).
fn lengths() -> bool {
    feed() != Feed::Off
}

/// Faults inside an extent are served, all of it ([`Memory::serve_named`]).
pub(super) fn faults() -> bool {
    feed() == Feed::All
}

/// Extents named by the builder's calls: start, length. Do not overlap: one
/// that begins inside a new one is taken away, one reaching into it from
/// below cut short (memory is reused for structures of other sizes).
static EXTENTS: RwLock<BTreeMap<u64, u64>> = RwLock::new(BTreeMap::new());
/// Extents kept at most; past it all are let go (the calls name the live
/// ones again as they come) and it is said.
const EXTENTS_MOST: usize = 1 << 16;
/// The longest extent taken at its word (a size past it is a misread call).
const EXTENT_MOST: u64 = 4 * ARENA;
/// Extents named since the registry last took them ([`Memory::calls_named`]).
static NOTED: Mutex<Vec<(u64, u64)>> = Mutex::new(Vec::new());
const NOTED_MOST: usize = 1 << 16;
/// Pages made ready from faults inside extents in one frame, at most.
const NAMED_PAGES: u64 = 1024;

/// Since the last line ([`STAT_NAMES`]).
static STATS: [AtomicU64; 14] = [const { AtomicU64::new(0) }; 14];
const NAMED: usize = 0;
const NEW: usize = 1;
const TAKEN: usize = 2;
const CUT: usize = 3;
const REFUSED: usize = 4;
const COPIES_ANSWERED: usize = 5;
const COPIES_SLOT: usize = 6;
const COPIES_UNSIZED: usize = 7;
const REHYDRATED: usize = 8;
const FAULT_EXTENTS: usize = 9;
const FAULT_PAGES: usize = 10;
const READY_WRITTEN: usize = 11;
const READY_OTHER: usize = 12;
const CLEARED: usize = 13;

fn count(i: usize, n: u64) {
    STATS[i].fetch_add(n, Relaxed);
}

/// The builder was told to use `len` bytes of title memory from `start`
/// (`victory_hle`'s `bvh_builder`: a structure built or copied to, scratch
/// memory). Nothing without `VICTORY_RT_NATIVE=1`.
pub fn structure_extent(start: u64, len: u64) {
    if !native() {
        return;
    }
    // Title memory the directory covers, and a length worth believing. (An
    // end past 2^64 is refused, not wrapped: a wrapped end panicked
    // `BTreeMap::range` below, across the builder's FFI; beta13 audit F5.)
    let Some(end) = start.checked_add(len).filter(|&end| {
        start >= 1 << 32 && len != 0 && len <= EXTENT_MOST && end <= u64::from(MEMORY_PAGES) * PAGE
    }) else {
        count(REFUSED, 1);
        return;
    };
    count(NAMED, 1);
    {
        let mut extents = EXTENTS.write().unwrap_or_else(|e| e.into_inner());
        // (The same structure named again, frame after frame.)
        if extents.get(&start) != Some(&len) {
            count(NEW, 1);
            let inside: Vec<u64> = extents.range(start..end).map(|(&at, _)| at).collect();
            count(TAKEN, inside.len() as u64);
            for at in inside {
                extents.remove(&at);
            }
            if let Some((&before, held)) = extents.range_mut(..start).next_back()
                && before + *held > start
            {
                count(CUT, 1);
                *held = start - before;
            }
            if extents.len() >= EXTENTS_MOST {
                extents.clear();
                count(CLEARED, 1);
            }
            extents.insert(start, len);
        }
    }
    // For the registry (also a structure named again: it is named lately).
    if lengths() && known::on() {
        let mut noted = NOTED.lock().unwrap_or_else(|e| e.into_inner());
        if noted.len() < NOTED_MOST {
            noted.push((start, len));
        }
    }
}

/// The bytes from `at` to the end of the extent that holds it, if one does.
pub fn structure_extent_from(at: u64) -> Option<u64> {
    let extents = EXTENTS.read().unwrap_or_else(|e| e.into_inner());
    extent_from(&extents, at)
}

fn extent_from(extents: &BTreeMap<u64, u64>, at: u64) -> Option<u64> {
    let (&start, &len) = extents.range(..=at).next_back()?;
    (at < start + len).then(|| start + len - at)
}

/// The extent with bytes on `page`, its start and length (extents do not
/// overlap: the last that starts below the page's end is the one).
fn extent_over(extents: &BTreeMap<u64, u64>, page: u64) -> Option<(u64, u64)> {
    let (from, end) = (page * PAGE, (page + 1) * PAGE);
    let (&start, &len) = extents.range(..end).next_back()?;
    (start + len > from).then_some((start, len))
}

/// What `ready` makes ready of a view at `at` that the calls sized: the bytes
/// to the end of its extent ([`lengths`]); None: the guess as before.
pub(super) fn extent_at(at: u64, written: bool) -> Option<u64> {
    if !lengths() {
        return None;
    }
    let len = structure_extent_from(at)?;
    count(if written { READY_WRITTEN } else { READY_OTHER }, 1);
    Some(len)
}

/// The builder was told to copy the structure at `source` to `dest`
/// (compacting it), and the title took the memory at `dest` by the size it
/// read at `size_at` (the slot its build was told to store the compacted size
/// at; 0: not known). The copy's extent is that size if what is there now
/// reads as one (a multiple of 64 bytes, no longer than the structure it is a
/// copy of); otherwise nothing is noted (the source's own length would reach
/// over whatever lies behind the shorter copy). The size, if noted.
pub fn structure_copied(dest: u64, source: u64, size_at: u64) -> Option<u64> {
    if !native() {
        return None;
    }
    let sized = (|| {
        let whole = structure_extent_from(source)?;
        if size_at < 1 << 32 {
            return None;
        }
        let mut bytes = [0u8; 8];
        // (Through the kernel: the slot is the title's, and may be gone.)
        if !crate::host::read_into(size_at as *const u8, &mut bytes) {
            return None;
        }
        let size = u64::from_le_bytes(bytes);
        (size != 0 && size <= whole && size % 64 == 0).then_some(size)
    })();
    match sized {
        Some(size) => {
            count(COPIES_SLOT, 1);
            structure_extent(dest, size);
        }
        None => count(COPIES_UNSIZED, 1),
    }
    sized
}

/// A copy sized by the size the CPU answered for its source ([`sizes_cpu`]).
pub fn structure_copied_answered(dest: u64, size: u64) {
    if !native() {
        return;
    }
    count(COPIES_ANSWERED, 1);
    structure_extent(dest, size);
}

/// A packed structure the title asks to have unpacked in place at `at` (the
/// unpacking calls): its whole unpacked length, read off its header while it
/// is still packed ([`packed_len`]), is noted as an extent. Whether it was.
pub fn structure_rehydrated(at: u64) -> bool {
    if !native() || at < 1 << 32 || at & 0xFF != 0 {
        return false;
    }
    let mut header = [0u8; 8];
    if !crate::host::read_into(at as *const u8, &mut header) {
        return false;
    }
    let Some(len) = packed_len(u64::from_le_bytes(header)) else {
        return false;
    };
    count(REHYDRATED, 1);
    structure_extent(at, len);
    true
}

/// Whether the CPU answers the title's questions for a structure's compacted
/// size (`VICTORY_RT_SIZES_CPU=1`, off; needs `VICTORY_RT_NATIVE=1`; ported from
/// another private NVIDIA build).
///
/// The title asks the builder for a new structure's compacted size (its
/// program of one thread stores it in a small title buffer), reads it a frame
/// or two later without looking whether it is there, takes memory of that size
/// and has the structure copied into it (`sizes_wait`: waiting does not mend
/// it). Our submissions land late, so it read what the slot held before,
/// another structure's size, and the copies wrote over each other (run
/// light-11: 99 of 230 copies stale). With the switch, when the build is
/// recorded the slot is given, on the CPU, the size the builder itself says
/// the structure needs at most (the figure the title allocated the structure
/// by), and the builder's own store into that slot is kept out of title
/// memory when it lands ([`keep_answered`]). The compacted copies then take
/// the whole size: more memory, no overlaps.
pub fn sizes_cpu() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        let asked = std::env::var_os("VICTORY_RT_SIZES_CPU").is_some_and(|v| v == "1");
        if asked && !native() {
            tracing::warn!("VICTORY_RT_SIZES_CPU=1 needs VICTORY_RT_NATIVE=1 (the builder's calls): left off");
        } else if asked {
            tracing::info!("ray tracing: structures' compacted sizes answered on the CPU when their builds are recorded (VICTORY_RT_SIZES_CPU)");
        }
        asked && native()
    })
}

/// Size slots the CPU answered, by title address: the frame it last did, and
/// the size.
static ANSWERED: RwLock<BTreeMap<u64, (u64, u64)>> = RwLock::new(BTreeMap::new());
const ANSWERED_MOST: usize = 1 << 16;
/// Frames after its last answer a slot's stores from the card are kept out
/// (a submission lands at most a few frames late; past that the slot is
/// memory like any other again, should the title use it otherwise).
const ANSWERED_FRAMES: u64 = 300;

/// Since the last line: slots answered and their bytes; stores kept out and
/// the bytes the builder's own programs would have stored there (its
/// compacted sizes); of those, larger than the slot's latest answer (a store
/// for the structure the slot was answered for is never larger: the answer is
/// the most it needs; one that is was another structure's, landing late, which
/// is what the switch keeps out).
static SIZES: [AtomicU64; 5] = [const { AtomicU64::new(0) }; 5];

/// The CPU stored a structure's size `size` at title address `slot`
/// ([`sizes_cpu`]).
pub fn size_answered(slot: u64, size: u64) {
    if !sizes_cpu() {
        return;
    }
    let frame = crate::frame::current();
    let mut answered = ANSWERED.write().unwrap_or_else(|e| e.into_inner());
    if answered.len() >= ANSWERED_MOST && !answered.contains_key(&slot) {
        answered.retain(|_, a| a.0 + ANSWERED_FRAMES > frame);
        if answered.len() >= ANSWERED_MOST {
            answered.clear();
        }
    }
    answered.insert(slot, (frame, size));
    SIZES[0].fetch_add(1, Relaxed);
    SIZES[1].fetch_add(size, Relaxed);
}

/// What shaders wrote, about to go into title memory at `at` (`was`: what
/// title memory held when it was read, `merged`: the same with their bytes):
/// a slot the CPU answered lately keeps the bytes title memory has
/// ([`sizes_cpu`]), so no late submission puts another structure's size there.
/// None: nothing to change (always, with the switch off).
pub(crate) fn keep_answered(at: usize, was: &[u8], merged: &[u8]) -> Option<Vec<u8>> {
    if !sizes_cpu() || was.len() != merged.len() || merged.is_empty() {
        return None;
    }
    let (from, to) = (at as u64, (at + merged.len()) as u64);
    let frame = crate::frame::current();
    let answered = ANSWERED.read().unwrap_or_else(|e| e.into_inner());
    let mut kept: Option<Vec<u8>> = None;
    for (&slot, &(then, size)) in answered.range(from.saturating_sub(7)..to) {
        if then + ANSWERED_FRAMES <= frame {
            continue;
        }
        let (a, b) = (slot.max(from), (slot + 8).min(to));
        if a >= b {
            continue;
        }
        let (a, b) = ((a - from) as usize, (b - from) as usize);
        if merged[a..b] == was[a..b] {
            continue;
        }
        // (What the builder's program stored: its compacted size, when the
        // slot is whole here.)
        if b - a == 8 {
            let real = u64::from_le_bytes(merged[a..b].try_into().unwrap_or_default());
            SIZES[3].fetch_add(real, Relaxed);
            if real > size {
                SIZES[4].fetch_add(1, Relaxed);
            }
        }
        SIZES[2].fetch_add(1, Relaxed);
        kept.get_or_insert_with(|| merged.to_vec())[a..b].copy_from_slice(&was[a..b]);
    }
    kept
}

/// Whether the default relay landing (`crate::land::piece`) keeps the slots
/// the CPU answered as well (`VICTORY_LAND_KEEP_ANSWERED=0`: only
/// `shadow::put_changed` does, as before). Nothing without [`sizes_cpu`].
///
/// From the beta13 audit (F2, VIctory-AMD): [`keep_answered`] was called
/// only from `shadow::put_changed`; the landing that is on by default merges
/// the card's changed dwords straight into title memory, so the builder's
/// late store (or another structure's size) went over the CPU's answer,
/// which is the overlap [`sizes_cpu`] is there to stop.
fn land_keeps_answered() -> bool {
    sizes_cpu() && crate::toggled!("VICTORY_LAND_KEEP_ANSWERED")
}

/// For a landing of `now` over `held` (the CPU side's copy) at title address
/// `title`, offsets `from..to`: the bytes of slots the CPU answered lately
/// that the card changed are given to `held` too, so that the merge, which
/// stores only bytes of `now` that differ from `held`, leaves title memory's
/// answer as it is. The slots absorbed.
///
/// # Safety
/// `now` and `held` are ours from `from` to `to`, as for `crate::land::piece`.
pub(crate) unsafe fn absorb_answered(
    title: usize,
    now: *const u8,
    held: *mut u8,
    from: usize,
    to: usize,
) -> usize {
    if from >= to || !land_keeps_answered() {
        return 0;
    }
    let answered = ANSWERED.read().unwrap_or_else(|e| e.into_inner());
    if answered.is_empty() {
        return 0;
    }
    // SAFETY: the caller's.
    let (now, held) = unsafe {
        (
            std::slice::from_raw_parts(now.add(from), to - from),
            std::slice::from_raw_parts_mut(held.add(from), to - from),
        )
    };
    absorb_in(
        &answered,
        crate::frame::current(),
        (title as u64).saturating_add(from as u64),
        now,
        held,
    )
}

/// [`absorb_answered`] on slices: `now` and `held` lie at title address `at`.
fn absorb_in(
    answered: &BTreeMap<u64, (u64, u64)>,
    frame: u64,
    at: u64,
    now: &[u8],
    held: &mut [u8],
) -> usize {
    let Some(to) = at.checked_add(now.len() as u64) else {
        return 0;
    };
    let mut absorbed = 0;
    for (&slot, &(then, size)) in answered.range(at.saturating_sub(7)..to) {
        if then.saturating_add(ANSWERED_FRAMES) <= frame {
            continue;
        }
        let (a, b) = (slot.max(at), slot.saturating_add(8).min(to));
        if a >= b {
            continue;
        }
        let (a, b) = ((a - at) as usize, (b - at) as usize);
        if now[a..b] == held[a..b] {
            continue;
        }
        if b - a == 8 {
            let real = u64::from_le_bytes(now[a..b].try_into().unwrap_or_default());
            SIZES[3].fetch_add(real, Relaxed);
            if real > size {
                SIZES[4].fetch_add(1, Relaxed);
            }
        }
        SIZES[2].fetch_add(1, Relaxed);
        held[a..b].copy_from_slice(&now[a..b]);
        absorbed += 1;
    }
    absorbed
}

impl Memory {
    /// Under the mutex, at a dispatch ([`lengths`] with KNOWN or AHEAD): the
    /// extents named since go into the registry as sized structures (a view
    /// the builder writes), so its sizes and bounds have them.
    pub(super) fn calls_named(&mut self) {
        if !lengths() || !known::on() {
            return;
        }
        let noted = std::mem::take(&mut *NOTED.lock().unwrap_or_else(|e| e.into_inner()));
        for (start, len) in noted {
            self.known
                .note(start, len, known::Kind::Built, true, self.frame);
        }
    }

    /// A page a shader found empty: inside an extent the calls named, it and
    /// the rest of the structure are made ready, outside the bounds of the
    /// faults (the title's own word that the memory is a structure's), at most
    /// [`NAMED_PAGES`] pages a frame (`done`: those so far this frame, and the
    /// end of the last extent made ready; the pages come sorted). Whether it
    /// was taken here (it may still have no place: not the title's memory, or
    /// the pages held are at [`MOST`]); false: as without this.
    pub(super) fn serve_named(&mut self, page: u64, done: &mut (u64, u64)) -> bool {
        if !faults() {
            return false;
        }
        if page * PAGE < done.1 {
            // (Inside the extent just made ready: a page that could not be had.)
            return true;
        }
        if done.0 >= NAMED_PAGES {
            return false;
        }
        let over = {
            let extents = EXTENTS.read().unwrap_or_else(|e| e.into_inner());
            extent_over(&extents, page)
        };
        let Some((start, len)) = over else {
            return false;
        };
        let before = self.pages.len();
        self.ready(start, len);
        let made = self.pages.len().saturating_sub(before) as u64;
        done.0 += made;
        done.1 = start + len;
        count(FAULT_EXTENTS, 1);
        count(FAULT_PAGES, made);
        true
    }

    /// Every ten seconds or so (with `VICTORY_RT_NATIVE=1`), a line of what
    /// the calls named and what came of it.
    pub(super) fn report_calls(&mut self) {
        if !native() {
            return;
        }
        static FROM: Mutex<Option<(std::time::Instant, u64)>> = Mutex::new(None);
        let now = std::time::Instant::now();
        let mut from = FROM.lock().unwrap_or_else(|e| e.into_inner());
        let (since, frame) = *from.get_or_insert((now, self.frame));
        if now.duration_since(since).as_secs_f64() < 10.0 {
            return;
        }
        *from = Some((now, self.frame));
        drop(from);
        let frames = self.frame.wrapping_sub(frame).max(1) as f64;
        let s: [u64; 14] = std::array::from_fn(|i| STATS[i].swap(0, Relaxed));
        let z: [u64; 5] = std::array::from_fn(|i| SIZES[i].swap(0, Relaxed));
        let held = EXTENTS.read().unwrap_or_else(|e| e.into_inner()).len();
        tracing::info!(
            "rt calls (VICTORY_RT_NATIVE, extents {:?}, VICTORY_RT_SIZES_CPU {}) since the last line: extents named {} ({} new, {} taken \
             away by a new one, {} cut short, {} refused as no extent), copies sized by the answered size {}, by their slot {}, \
             unsized {}; packed structures noted as unpacked {}; extents held {} (let go when full {}); made ready by an extent: \
             views written {}, other views {}; faults served by an extent {} ({} pages, {:.1} a frame); sizes answered {} \
             ({} KB), builder stores kept out {} (its sizes {} KB, of them larger than the slot's latest answer {})",
            feed(),
            u8::from(sizes_cpu()),
            s[NAMED],
            s[NEW],
            s[TAKEN],
            s[CUT],
            s[REFUSED],
            s[COPIES_ANSWERED],
            s[COPIES_SLOT],
            s[COPIES_UNSIZED],
            s[REHYDRATED],
            held,
            s[CLEARED],
            s[READY_WRITTEN],
            s[READY_OTHER],
            s[FAULT_EXTENTS],
            s[FAULT_PAGES],
            s[FAULT_PAGES] as f64 / frames,
            z[0],
            z[1] >> 10,
            z[2],
            z[3] >> 10,
            z[4],
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extents_are_found_by_address_and_page() {
        let mut e = BTreeMap::new();
        e.insert(0x5_0000_0100, 3 * PAGE);
        assert_eq!(extent_from(&e, 0x5_0000_0100), Some(3 * PAGE));
        assert_eq!(extent_from(&e, 0x5_0000_0200), Some(3 * PAGE - 0x100));
        assert_eq!(extent_from(&e, 0x5_0000_0100 + 3 * PAGE), None);
        assert_eq!(extent_from(&e, 0x5_0000_00FF), None);
        // Four pages (it starts 256 bytes into the first).
        let page = 0x5_0000_0000 / PAGE;
        for p in page..page + 4 {
            assert_eq!(extent_over(&e, p), Some((0x5_0000_0100, 3 * PAGE)));
        }
        assert_eq!(extent_over(&e, page + 4), None);
        assert_eq!(extent_over(&e, page - 1), None);
    }

    #[test]
    fn the_extents_switch_is_read() {
        assert_eq!(parse_feed(None), Feed::All);
        assert_eq!(parse_feed(Some("1")), Feed::All);
        assert_eq!(parse_feed(Some("0")), Feed::Off);
        assert_eq!(parse_feed(Some(" nofaults ")), Feed::Lengths);
    }

    /// Without the switches (the test process has none), nothing is noted
    /// and no store is kept out.
    #[test]
    fn without_the_switches_nothing_changes() {
        assert!(!native());
        structure_extent(0x5_0000_0000, PAGE);
        assert_eq!(structure_extent_from(0x5_0000_0000), None);
        assert!(!structure_rehydrated(0x5_0000_0000));
        assert_eq!(extent_at(0x5_0000_0000, true), None);
        assert!(!sizes_cpu());
        size_answered(0x5_0000_0000, 64);
        assert_eq!(keep_answered(0x5_0000_0000, &[0; 8], &[1; 8]), None);
        let (now, mut held) = ([1u8; 16], [0u8; 16]);
        // SAFETY: both ours, 16 bytes.
        let absorbed =
            unsafe { absorb_answered(0x5_0000_0000, now.as_ptr(), held.as_mut_ptr(), 0, 16) };
        assert_eq!(absorbed, 0);
        assert_eq!(held, [0; 16]);
    }

    /// A slot answered lately that the card changed is absorbed into `held`
    /// (the merge then stores nothing there); other bytes, slots answered
    /// too long ago and slots the card left alone stay.
    #[test]
    fn the_landing_keeps_slots_answered_lately() {
        let at = 0x5_0000_1000u64;
        let mut answered = BTreeMap::new();
        answered.insert(at + 8, (900, 4096)); // lately, inside
        answered.insert(at + 24, (1, 64)); // too long ago
        answered.insert(at - 4, (900, 64)); // straddles the start
        answered.insert(at + 40, (900, 64)); // the card left it alone
        let now: Vec<u8> = (0..48u8)
            .map(|i| if (40..48).contains(&i) { 0 } else { i + 1 })
            .collect();
        let mut held = vec![0u8; 48];
        let absorbed = absorb_in(&answered, 1000, at, &now, &mut held);
        assert_eq!(absorbed, 2);
        assert_eq!(&held[8..16], &now[8..16]);
        assert_eq!(&held[0..4], &now[0..4]);
        assert!(held[4..8].iter().all(|&b| b == 0));
        assert!(held[16..40].iter().all(|&b| b == 0));
        // Near the top of the address space nothing wraps.
        let mut held = [0u8; 8];
        assert_eq!(
            absorb_in(&answered, 1000, u64::MAX - 3, &[1; 8], &mut held),
            0
        );
    }
}
