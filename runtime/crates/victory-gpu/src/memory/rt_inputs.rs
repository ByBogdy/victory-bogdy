//! Ray tracing on (`VICTORY_BVH_BUILDER=1`): what the structure builder's
//! programs read by address, made ready before its dispatches. Two switches,
//! each off by default (`=1` turns it on), separate from each other and from
//! `VICTORY_BVH_AHEAD` / `VICTORY_BVH_KNOWN` / `VICTORY_RT_NATIVE`. Ported from
//! another private NVIDIA build (its switches of the same names,
//! `VICTORY_RT_POINTED` and `VICTORY_RT_INPUTS`, as of
//! 2026-11-28), where both are on unless set to 0.
//!
//! - `VICTORY_RT_POINTED=1` ([`pointed_on`]): each builder dispatch's root
//!   views start with a header of title addresses, among them (that build's
//!   finding) the table of geometry descriptions ReloadTriangles
//!   (`5062bc7a48e842f8`) reads by a leaf's geometry number. Nothing named
//!   that table: its pages came from faults alone, whose budget for the run
//!   (`VICTORY_BVH_FAULTS_ALL`, 2,048 pages) is spent in the first minute;
//!   from then on it read as zeros, indices were read at address 0, and the
//!   structures were made of wrong triangles (white blocks, the sky's light
//!   indoors). With the switch, the addresses in the first [`POINTED_BYTES`]
//!   of each root view are made ready before the dispatch: as far as a calls
//!   extent (`VICTORY_RT_NATIVE`) or an input ([`build_input`]) holding it
//!   reaches, else [`POINTED_LEN`]. Once per list and page.
//! - `VICTORY_RT_INPUTS=1` ([`inputs_on`]): the vertices, indices,
//!   transforms and boxes of a bottom level's geometries, a top level's
//!   instances and the bottom levels they name, as each build call names
//!   them (`victory_hle`'s `bvh_builder`: the call goes through the
//!   interposer, which this switch binds by itself; the extents of
//!   `VICTORY_RT_NATIVE` are not noted without that switch), made ready
//!   before the next dispatch is recorded.
//!
//! Both need the builder (`VICTORY_BVH_BUILDER=1` or `VICTORY_RT_NATIVE=1`,
//! [`builder_asked`]); asked for without it, each says so and stays off.
//!
//! A line every ten seconds per switch counts what it made ready: ranges,
//! pages (those with a copy after), and of them the pages that had no copy
//! before (what it newly brought). With the `diagnostics` feature and either
//! switch, a third line ([`Memory::pointed_cover`]) counts the addresses the
//! root views' headers name, and of them those already covered by the
//! registry (`VICTORY_BVH_AHEAD` / `VICTORY_BVH_KNOWN`), held already (a copy
//! from anything: AHEAD, the dispatch's own root views, faults, the inputs),
//! in a calls extent, in an input, equal to a root view of the same dispatch,
//! and for ReloadTriangles dispatches equal to the root view AHEAD reads as
//! its descriptions: whether AHEAD does "much the same" (calls.rs's claim).
//!
//! Not taken from that NVIDIA build: faults served inside inputs (its fault
//! path), the bottom levels sized by their headers noted as extents (here
//! they are inputs only, so `VICTORY_RT_NATIVE`'s extents stay its own), and
//! `VICTORY_RT_PREFETCH`. Changed: an address in a root view on a page an
//! input covers but past its end is made ready [`POINTED_LEN`] bytes (that
//! build's `s + l - at` there wraps and reaches [`EXTENT_MOST`]).
//!
//! Memory: at most [`INPUTS_MOST`] inputs (16 bytes each, 2 MB) and
//! [`PENDING_MOST`] waiting; the pages made ready count against [`MOST`].

use std::collections::{BTreeMap, HashSet};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::{Mutex, OnceLock, RwLock};

use super::*;

/// Bytes of a builder's root view looked at for addresses.
pub(super) const POINTED_BYTES: usize = 128;
/// What is made ready from an address in a root view that no extent or input
/// holds (the geometries' table: 32 bytes a geometry).
const POINTED_LEN: u64 = 2 * PAGE;
/// The longest range taken at its word (as calls.rs's extents).
const EXTENT_MOST: u64 = 4 * ARENA;
/// Inputs kept by address at most, and waiting to be made ready at most.
const INPUTS_MOST: usize = 1 << 17;
const PENDING_MOST: usize = 1 << 16;
/// Geometries or instances of one build looked at, at most.
const ELEMENTS_MOST: u64 = 1 << 16;
/// Seconds between report lines.
const EVERY: f64 = 10.0;

fn asked(name: &str) -> bool {
    std::env::var_os(name).is_some_and(|v| v == "1")
}

/// Whether `name=1` is asked for and can be had (the builder runs).
fn switch(cell: &OnceLock<bool>, name: &str, what: &str) -> bool {
    *cell.get_or_init(|| {
        if !asked(name) {
            return false;
        }
        if !builder_asked() {
            tracing::warn!("{name}=1 needs the structure builder (VICTORY_BVH_BUILDER=1 or VICTORY_RT_NATIVE=1): left off");
            return false;
        }
        tracing::info!("{name}=1: {what}");
        true
    })
}

/// `VICTORY_RT_POINTED=1` (with the builder).
pub(super) fn pointed_on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    switch(
        &ON,
        "VICTORY_RT_POINTED",
        "the title addresses in the first 128 bytes of each builder root view are made ready before its dispatch",
    )
}

/// `VICTORY_RT_INPUTS=1` (with the builder): read by `victory_hle` too, which
/// binds the builder's calls through its interposer for it.
pub fn inputs_on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    switch(
        &ON,
        "VICTORY_RT_INPUTS",
        "the vertices, indices, transforms, boxes and instances each build call names are made ready before the dispatches",
    )
}

/// Inputs builds were told to read: start, and the longest length named
/// from it. Overlaps are kept as they come (a geometry pool names many
/// starts inside one buffer).
static INPUTS: RwLock<BTreeMap<u64, u64>> = RwLock::new(BTreeMap::new());
/// Inputs named since the mutex was last taken, made ready before the next
/// dispatch is recorded (the build's own, which reads them).
static PENDING: Mutex<Vec<(u64, u64)>> = Mutex::new(Vec::new());
/// Whether [`PENDING`] may hold inputs (looked at without its lock).
static ANY: AtomicBool = AtomicBool::new(false);

/// Since the last line ([`Memory::report_rt_inputs`]).
static IN: [AtomicU64; 12] = [const { AtomicU64::new(0) }; 12];
const IN_NAMED: usize = 0;
const IN_REFUSED: usize = 1;
const IN_DROPPED: usize = 2;
const IN_RANGES: usize = 3;
const IN_PAGES: usize = 4;
const IN_NEW: usize = 5;
const IN_TOPS: usize = 6;
const IN_INSTANCES: usize = 7;
const IN_BLAS_EXTENT: usize = 8;
const IN_BLAS_HEADER: usize = 9;
const IN_BLAS_UNSIZED: usize = 10;
const IN_CLEARED: usize = 11;

/// Since the last line: root views looked at, addresses found (once per list
/// and page), made ready by a calls extent, by an input, by [`POINTED_LEN`],
/// pages, of them new.
static PT: [AtomicU64; 7] = [const { AtomicU64::new(0) }; 7];

fn add(stats: &[AtomicU64], i: usize, n: u64) {
    stats[i].fetch_add(n, Relaxed);
}

/// A range worth believing in title memory the directory covers.
fn believed(start: u64, len: u64) -> bool {
    // (Checked: an end past 2^64 is refused, not wrapped; beta13 audit F5.)
    start >= 1 << 32
        && len != 0
        && len <= EXTENT_MOST
        && start
            .checked_add(len)
            .is_some_and(|end| end <= u64::from(MEMORY_PAGES) * PAGE)
}

/// A build is to read `len` bytes of title memory from `start`
/// ([`inputs_on`]; `victory_hle`'s `bvh_builder`).
pub fn build_input(start: u64, len: u64) {
    if !inputs_on() {
        return;
    }
    if !believed(start, len) {
        add(&IN, IN_REFUSED, 1);
        return;
    }
    add(&IN, IN_NAMED, 1);
    {
        let mut inputs = INPUTS.write().unwrap_or_else(|e| e.into_inner());
        if inputs.len() >= INPUTS_MOST && !inputs.contains_key(&start) {
            inputs.clear();
            add(&IN, IN_CLEARED, 1);
        }
        let held = inputs.entry(start).or_insert(0);
        *held = (*held).max(len);
    }
    let mut pending = PENDING.lock().unwrap_or_else(|e| e.into_inner());
    if pending.len() < PENDING_MOST {
        pending.push((start, len));
    } else {
        add(&IN, IN_DROPPED, 1);
    }
    ANY.store(true, std::sync::atomic::Ordering::Release);
}

/// The bytes from `at` to the end of the input that holds it, if one does (of
/// the nearest 256 starts up to [`EXTENT_MOST`] below it).
fn input_from(inputs: &BTreeMap<u64, u64>, at: u64) -> Option<u64> {
    inputs
        .range(at.saturating_sub(EXTENT_MOST)..=at)
        .rev()
        .take(256)
        .find(|&(&start, &len)| start + len > at)
        .map(|(&start, &len)| start + len - at)
}

fn input_at(at: u64) -> Option<u64> {
    input_from(&INPUTS.read().unwrap_or_else(|e| e.into_inner()), at)
}

/// A built structure's whole length off its header (the console's: version 6
/// in the low half of its first dword, its 64-byte nodes but the last at 4;
/// that NVIDIA build's `header_len`): of a bottom level streamed in already built.
fn header_len(header: u64) -> Option<u64> {
    let (version, nodes) = (header as u32, header >> 32);
    let len = (nodes + 1) * 64;
    (version & 0xFFFF == 6 && nodes > 0 && len <= EXTENT_MOST).then_some(len)
}

/// A top-level build reads `count` instances (`D3D12_RAYTRACING_INSTANCE_DESC`,
/// 64 bytes, the bottom level's address at 56) at `descs` in title memory:
/// the array, and each distinct bottom level it names, whole (the build reads
/// their headers' bounds, and rays go through all of them), as far as a calls
/// extent or its header sizes it; one neither sizes is left out.
pub fn top_level_instances(descs: u64, count: u64) {
    if !inputs_on() || descs < 1 << 32 || count == 0 {
        return;
    }
    let count = count.min(ELEMENTS_MOST);
    build_input(descs, count * 64);
    add(&IN, IN_TOPS, 1);
    let mut seen = HashSet::new();
    let mut chunk = vec![0u8; 64 * 256];
    let mut i = 0;
    while i < count {
        let n = (count - i).min(256) as usize;
        if !crate::host::read_into((descs + i * 64) as *const u8, &mut chunk[..n * 64]) {
            return;
        }
        for instance in chunk[..n * 64].chunks_exact(64) {
            add(&IN, IN_INSTANCES, 1);
            let blas = u64::from_le_bytes(instance[56..64].try_into().unwrap_or_default());
            if blas < 1 << 32 || !seen.insert(blas) {
                continue;
            }
            let len = match structure_extent_from(blas) {
                Some(len) => {
                    add(&IN, IN_BLAS_EXTENT, 1);
                    Some(len)
                }
                None => {
                    let mut header = [0u8; 8];
                    let len = (blas & 0xFF == 0
                        && crate::host::read_into(blas as *const u8, &mut header))
                    .then(|| header_len(u64::from_le_bytes(header)))
                    .flatten();
                    add(
                        &IN,
                        if len.is_some() {
                            IN_BLAS_HEADER
                        } else {
                            IN_BLAS_UNSIZED
                        },
                        1,
                    );
                    len
                }
            };
            if let Some(len) = len {
                build_input(blas, len);
            }
        }
        i += n as u64;
    }
}

/// The title addresses in a root view's first bytes `bytes`, as a header
/// gives them (eight bytes each): those in title memory the directory covers.
pub(super) fn header_addresses(bytes: &[u8]) -> impl Iterator<Item = u64> + '_ {
    bytes
        .chunks_exact(8)
        .map(|w| u64::from_le_bytes(w.try_into().unwrap_or_default()))
        .filter(|&at| at >= 1 << 32 && at < (u64::from(MEMORY_PAGES) - 1) * PAGE)
}

/// What a root-view address is made ready as far as: a calls extent, an
/// input, else [`POINTED_LEN`]; which of the three (0, 1, 2).
fn pointed_len(at: u64) -> (u64, usize) {
    match structure_extent_from(at) {
        Some(len) => (len.min(EXTENT_MOST), 0),
        None => match input_at(at) {
            Some(len) => (len.min(EXTENT_MOST), 1),
            None => (POINTED_LEN, 2),
        },
    }
}

/// (Diagnostics.) Since the last line, of the addresses the root views'
/// headers name: [`COVER_NAMES`].
#[cfg(feature = "diagnostics")]
static COVER: [AtomicU64; 12] = [const { AtomicU64::new(0) }; 12];
#[cfg(feature = "diagnostics")]
const COVER_NAMES: [&str; 12] = [
    "addresses",
    "in the registry (AHEAD/KNOWN)",
    "page held already",
    "held and in the registry",
    "in a calls extent",
    "in an input",
    "a root view of the same dispatch",
    "none of these and not held",
    "of ReloadTriangles dispatches",
    "of those its descriptions view (AHEAD's root view 5)",
    "of those in the registry",
    "of those held already",
];

impl Memory {
    /// [`Memory::ready`] of `[at, at + len)`: the pages with a copy after it,
    /// and of them those without one before.
    fn ready_counted(&mut self, at: u64, len: u64) -> (u64, u64) {
        let first = at / PAGE;
        let last = ((at + len.max(1) - 1) / PAGE).min(u64::from(MEMORY_PAGES) - 1);
        let had: Vec<bool> = (first..=last).map(|p| self.copy_of(p).is_some()).collect();
        self.ready(at, len);
        let mut made = 0;
        let mut new = 0;
        for (p, had) in (first..=last).zip(had) {
            if self.copy_of(p).is_some() {
                made += 1;
                new += u64::from(!had);
            }
        }
        (made, new)
    }

    /// [`inputs_on`]: every input named since, made ready (placed, and what
    /// the title wrote brought in) before the dispatch being recorded.
    pub(super) fn ready_inputs(&mut self) {
        if !ANY.swap(false, std::sync::atomic::Ordering::AcqRel) {
            return;
        }
        let mut pending = std::mem::take(&mut *PENDING.lock().unwrap_or_else(|e| e.into_inner()));
        // (The title names the same inputs build after build.)
        pending.sort_unstable();
        pending.dedup();
        for (start, len) in pending {
            let (made, new) = self.ready_counted(start, len);
            add(&IN, IN_RANGES, 1);
            add(&IN, IN_PAGES, made);
            add(&IN, IN_NEW, new);
        }
    }

    /// A builder dispatch's root views `views` (`inputs`: a ReloadTriangles'
    /// or LoadTriangles'): with [`pointed_on`] the addresses in their first
    /// [`POINTED_BYTES`] made ready; with the diagnostics feature and either
    /// switch, counted ([`Memory::pointed_cover`]) before. `first`: whether an
    /// address is new for this list (once per list and page).
    pub(super) fn pointed(
        &mut self,
        views: &[u64],
        inputs: Option<Inputs>,
        mut first: impl FnMut(u64) -> bool,
    ) {
        let ready = pointed_on();
        #[cfg(feature = "diagnostics")]
        let cover = ready || inputs_on();
        #[cfg(not(feature = "diagnostics"))]
        let cover = false;
        if !ready && !cover {
            return;
        }
        #[cfg(not(feature = "diagnostics"))]
        let _ = inputs;
        for &view in views.iter().filter(|&&a| a >= 1 << 32) {
            let mut bytes = [0u8; POINTED_BYTES];
            if crate::host::read_there(view as *const u8, &mut bytes) < 16 {
                continue;
            }
            add(&PT, 0, 1);
            for at in header_addresses(&bytes) {
                if !first(at) {
                    continue;
                }
                add(&PT, 1, 1);
                #[cfg(feature = "diagnostics")]
                if cover {
                    self.pointed_cover(at, views, inputs);
                }
                if !ready {
                    continue;
                }
                let (len, how) = pointed_len(at);
                let (made, new) = self.ready_counted(at, len);
                add(&PT, 2 + how, 1);
                add(&PT, 5, made);
                add(&PT, 6, new);
            }
        }
    }

    /// (Diagnostics, either switch.) What already covered an address a root
    /// view's header names, before [`pointed_on`] makes it ready.
    #[cfg(feature = "diagnostics")]
    fn pointed_cover(&self, at: u64, views: &[u64], inputs: Option<Inputs>) {
        let page = at / PAGE;
        let registry = known::on() && self.known.kind_of(page, self.frame).is_some();
        let held = self.copy_of(page).is_some();
        let extent = structure_extent_from(at).is_some();
        let input = input_at(at).is_some();
        let own = views.contains(&at);
        let c = |i: usize, yes: bool| {
            COVER[i].fetch_add(u64::from(yes), Relaxed);
        };
        c(0, true);
        c(1, registry);
        c(2, held);
        c(3, held && registry);
        c(4, extent);
        c(5, input);
        c(6, own);
        c(7, !(held || registry || extent || input || own));
        if let Some(Inputs::Reload { descriptions, .. }) = inputs {
            c(8, true);
            c(9, at == descriptions);
            c(10, registry);
            c(11, held);
        }
    }

    /// Once a frame: every [`EVERY`] seconds, a line per switch on (and the
    /// diagnostics' line with either).
    pub(super) fn report_rt_inputs(&mut self) {
        let (pointed, inputs) = (pointed_on(), inputs_on());
        if !pointed && !inputs {
            return;
        }
        static FROM: Mutex<Option<(std::time::Instant, u64)>> = Mutex::new(None);
        let now = std::time::Instant::now();
        let mut from = FROM.lock().unwrap_or_else(|e| e.into_inner());
        let (since, frame) = *from.get_or_insert((now, self.frame));
        if now.duration_since(since).as_secs_f64() < EVERY {
            return;
        }
        *from = Some((now, self.frame));
        drop(from);
        let frames = self.frame.wrapping_sub(frame).max(1) as f64;
        if inputs {
            let s: [u64; 12] = std::array::from_fn(|i| IN[i].swap(0, Relaxed));
            let held = INPUTS.read().unwrap_or_else(|e| e.into_inner()).len();
            tracing::info!(
                "rt inputs (VICTORY_RT_INPUTS) since the last line: inputs named {} (refused {}, not kept for room {}); made ready \
                 {} ranges, {} pages ({:.1} a frame), of them newly brought (no copy before) {} ({:.1} a frame); top levels {} with \
                 {} instances, their distinct bottom levels sized by a calls extent {}, by their header {}, unsized and left out {}; \
                 inputs held {} (let go when full {})",
                s[IN_NAMED],
                s[IN_REFUSED],
                s[IN_DROPPED],
                s[IN_RANGES],
                s[IN_PAGES],
                s[IN_PAGES] as f64 / frames,
                s[IN_NEW],
                s[IN_NEW] as f64 / frames,
                s[IN_TOPS],
                s[IN_INSTANCES],
                s[IN_BLAS_EXTENT],
                s[IN_BLAS_HEADER],
                s[IN_BLAS_UNSIZED],
                held,
                s[IN_CLEARED],
            );
        }
        // (Found is counted with the diagnostics' line alone too.)
        let p: [u64; 7] = std::array::from_fn(|i| PT[i].swap(0, Relaxed));
        if pointed {
            tracing::info!(
                "rt pointed (VICTORY_RT_POINTED) since the last line: builder root views looked at {}, title addresses in their \
                 headers {} (once per list and page); made ready as far as a calls extent {}, an input {}, {} KiB {}; {} pages \
                 ({:.1} a frame), of them newly brought (no copy before) {} ({:.1} a frame)",
                p[0],
                p[1],
                p[2],
                p[3],
                POINTED_LEN >> 10,
                p[4],
                p[5],
                p[5] as f64 / frames,
                p[6],
                p[6] as f64 / frames,
            );
        }
        #[cfg(feature = "diagnostics")]
        {
            let c: [u64; 12] = std::array::from_fn(|i| COVER[i].swap(0, Relaxed));
            let parts: Vec<String> = COVER_NAMES
                .iter()
                .zip(c)
                .map(|(name, n)| format!("{name} {n}"))
                .collect();
            tracing::info!(
                "rt pointed cover (diagnostics; VICTORY_RT_POINTED {}, VICTORY_RT_INPUTS {}, VICTORY_BVH_AHEAD {}, VICTORY_BVH_KNOWN {}) \
                 since the last line, of the title addresses in builder root views' headers, before they are made ready: {}",
                u8::from(pointed),
                u8::from(inputs),
                u8::from(known::ahead()),
                u8::from(known::known()),
                parts.join(", ")
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The input that holds an address gives the bytes to its end; one on the
    /// same page that ends before the address gives none (the other build's
    /// `s + l - at` wrapped there).
    #[test]
    fn an_address_is_held_by_an_input_to_its_end() {
        let mut i = BTreeMap::new();
        i.insert(0x5_0000_0000, 0x100);
        i.insert(0x5_0000_1000, 3 * PAGE);
        assert_eq!(input_from(&i, 0x5_0000_0000), Some(0x100));
        assert_eq!(input_from(&i, 0x5_0000_0080), Some(0x80));
        assert_eq!(input_from(&i, 0x5_0000_0200), None);
        assert_eq!(input_from(&i, 0x5_0000_1000 + PAGE), Some(2 * PAGE));
        assert_eq!(input_from(&i, 0x5_0000_1000 + 3 * PAGE), None);
        assert_eq!(input_from(&i, 0x4_FFFF_FFFF), None);
        // (An earlier, longer input that reaches over a later short one.)
        i.insert(0x5_0000_0040, 0x10);
        assert_eq!(input_from(&i, 0x5_0000_0080), Some(0x80));
    }

    /// A root view's header: its eight-byte words that are title addresses.
    #[test]
    fn a_header_gives_its_title_addresses() {
        let mut bytes = [0u8; POINTED_BYTES];
        let words: [u64; 5] = [0x5_0000_0040, 0x1234, 0, 0x6_0001_0000, u64::MAX];
        for (n, w) in words.iter().enumerate() {
            bytes[n * 8..n * 8 + 8].copy_from_slice(&w.to_le_bytes());
        }
        let found: Vec<u64> = header_addresses(&bytes).collect();
        assert_eq!(found, vec![0x5_0000_0040, 0x6_0001_0000]);
    }

    /// A built structure's header: version 6, its nodes but the last.
    #[test]
    fn a_header_sizes_a_built_structure() {
        assert_eq!(header_len(6 | 9 << 32), Some(640));
        assert_eq!(header_len(0x8100_0006 | 9 << 32), Some(640));
        assert_eq!(header_len(5 | 9 << 32), None);
        assert_eq!(header_len(6), None);
        assert_eq!(header_len(6 | (EXTENT_MOST / 64) << 32), None);
    }

    /// Without the switches (the test process has none) nothing is noted.
    #[test]
    fn without_the_switches_nothing_is_noted() {
        assert!(!inputs_on());
        assert!(!pointed_on());
        build_input(0x5_0000_0000, PAGE);
        top_level_instances(0x5_0000_0000, 4);
        assert!(INPUTS.read().unwrap().is_empty());
        assert!(PENDING.lock().unwrap().is_empty());
        assert!(!ANY.load(Relaxed));
        assert!(!believed(0x1000, 8));
        assert!(believed(0x5_0000_0000, 8));
        assert!(!believed(0x5_0000_0000, 0));
        // An end past 2^64 is refused, not wrapped.
        assert!(!believed(u64::MAX - 7, 16));
    }
}
