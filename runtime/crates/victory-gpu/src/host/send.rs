//! What goes up to copies in the card's memory goes up as it was when its
//! submission was prepared (`VICTORY_SEND_OWN`, on by default; `0`: as
//! before).
//!
//! The sends were copies out of the copies' CPU sides, which the card makes
//! when it comes to the submission. By then later submissions are prepared
//! (two frames of them with `VICTORY_RELAY`), and their refreshes have
//! written the same CPU sides: the earlier submission's shaders then read a
//! later one's bytes. For what the title's CPU writes that is as on the
//! console (it does not write what the card still reads). But the title's
//! own buffer copies are commands in its lists, and those are done by us
//! when a submission is prepared: "a value to a buffer, a draw that reads
//! it" in one submission and the same with another value in the next is
//! ordinary, and both draws read the second value.
//!
//! So each submission's bytes are taken out of the CPU sides into memory of
//! the submission's own when they are taken from the dirty lists, and the
//! card copies them from there. Runs of a few words, which a refresh that
//! sends only what changed makes many of, go as pairs of offset and value,
//! stored by one dispatch per copy; the others as a copy each.

use super::*;
use crate::shadow::Shadow;

pub(super) fn own() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("VICTORY_SEND_OWN").is_none_or(|v| v != "0"))
}

/// Runs up to this many bytes go as pairs.
const SHORT: usize = 256;

/// Whether a run of `len` bytes at offset `at` of a copy goes as pairs.
fn short(at: usize, len: usize) -> bool {
    len <= SHORT && at % 4 == 0 && len % 4 == 0
}

/// Whether a run of `len` bytes at offset `at` of a copy in the card's memory
/// is no copy command of its own, but pairs of one dispatch.
pub(crate) fn goes_as_words(at: usize, len: usize) -> bool {
    own() && short(at, len)
}

/// Whether the title's bytes that go in under flights' writes
/// (`Shadow::merge_under_writes`) go in by whole words
/// (`VICTORY_UNDER_WORDS=0`: by the bytes that changed, as before).
///
/// By bytes nearly every run (a float's three low bytes) was a copy command
/// of its own, and a submission with more than 4,096 of them stood until the
/// flights had landed: 4 to 14 ms of a steady frame (session play-1125-0203:
/// "more changed runs than a submission sends up"), for some 20 KB. Whole
/// words are pairs of one dispatch, and are not counted.
///
/// A word is taken to be the title's or the shaders', not shared: where the
/// title changed a byte of a word of which a flight's shader writes another
/// byte, that byte is as it was before the flight. The landing rests on the
/// same ([`crate::shadow::exact_back`]).
pub(crate) fn words_under() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| own() && std::env::var_os("VICTORY_UNDER_WORDS").is_none_or(|v| v != "0"))
}

const SCATTER: &str = r#"
#define RS "RootConstants(num32BitConstants=2, b0), SRV(t0), UAV(u0)"
cbuffer Part : register(b0) { uint at; uint count; };
ByteAddressBuffer pairs : register(t0);
RWByteAddressBuffer card : register(u0);
[RootSignature(RS)]
[numthreads(64, 1, 1)]
void main(uint3 id : SV_DispatchThreadID) {
    if (id.x >= count) return;
    uint2 p = pairs.Load2(at + id.x * 8u);
    card.Store(p.x, p.y);
}
"#;

struct Pass {
    root: ID3D12RootSignature,
    pso: ID3D12PipelineState,
}

fn pass(host: &Host) -> Option<&'static Pass> {
    static PASS: OnceLock<Option<Pass>> = OnceLock::new();
    PASS.get_or_init(|| {
        let code = compile(
            SCATTER,
            windows::core::s!("main"),
            windows::core::s!("cs_5_1"),
        )
        .ok()?;
        // SAFETY: the code lives through the calls; the root signature is
        // inside it.
        unsafe {
            let root: ID3D12RootSignature = host.device.CreateRootSignature(0, &code).ok()?;
            let pso: ID3D12PipelineState = host
                .device
                .CreateComputePipelineState(&D3D12_COMPUTE_PIPELINE_STATE_DESC {
                    pRootSignature: std::mem::transmute_copy(&root),
                    CS: D3D12_SHADER_BYTECODE {
                        pShaderBytecode: code.as_ptr().cast(),
                        BytecodeLength: code.len(),
                    },
                    ..Default::default()
                })
                .ok()?;
            name(&pso, || "victory: changed words sent to the card".into());
            Some(Pass { root, pso })
        }
    })
    .as_ref()
}

/// Memory a submission's sends come from, mapped.
pub(super) struct Memory {
    buffer: ID3D12Resource,
    data: usize,
    size: u64,
}

// SAFETY: a D3D12 object (free-threaded) and its mapping, with one owner.
unsafe impl Send for Memory {}

impl Drop for Memory {
    fn drop(&mut self) {
        COUNTS[ALIVE].fetch_sub(1, Ordering::Relaxed);
        COUNTS[ALIVE_BYTES].fetch_sub(self.size, Ordering::Relaxed);
    }
}

// From Jenslee Dsouza/VIctory-xmem d7ee411 (GPL-3.0), adapted: buffers by
// doubles from 64 KiB instead of 8 MiB, the spare ones not needed in 10 s
// let go, and both through `retire`.

/// Whether buffers are made for what is sent and idle spare ones let go
/// (on; `VICTORY_SEND_TRIM=0`: at least 8 MiB each and kept, as before).
/// With 8 MiB the least, every submission in flight at the busiest moment
/// held 8 MiB: VIctory-xmem counted 71 buffers and 568 MB for 0.1 MB sent a
/// frame (on RADV, Linux).
fn trim_on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("VICTORY_SEND_TRIM").is_none_or(|v| v != "0"))
}

/// About the memory, for the line ([`report`]): buffers alive and their
/// bytes; of them the spare ones and their bytes (the others are with
/// submissions in flight); the most bytes one submission asked for; the most
/// in flight at once; buffers made since the start; and those let go, by the
/// trim and for being over what is kept ([`kept`]).
static COUNTS: [std::sync::atomic::AtomicU64; 9] =
    [const { std::sync::atomic::AtomicU64::new(0) }; 9];
const ALIVE: usize = 0;
const ALIVE_BYTES: usize = 1;
const SPARE_NOW: usize = 2;
const SPARE_BYTES: usize = 3;
const LARGEST: usize = 4;
const MOST_FLYING: usize = 5;
const MADE: usize = 6;
const TRIMMED: usize = 7;
const OVER: usize = 8;

/// The line about the memory submissions' sends come from.
pub(super) fn report() -> String {
    let c = COUNTS.each_ref().map(|c| c.load(Ordering::Relaxed));
    let mb = |bytes: u64| bytes as f64 / f64::from(1u32 << 20);
    format!(
        "bytes submissions send up: {} buffers alive ({:.1} MB), {} in flight, {} spare ({:.1} MB), \
         largest asked {} KB, most in flight at once {}, made {}, let go by the trim {}, \
         let go over the {} MB kept {} (VICTORY_SEND_TRIM={})",
        c[ALIVE],
        mb(c[ALIVE_BYTES]),
        c[ALIVE].saturating_sub(c[SPARE_NOW]),
        c[SPARE_NOW],
        mb(c[SPARE_BYTES]),
        c[LARGEST].div_ceil(1 << 10),
        c[MOST_FLYING],
        c[MADE],
        c[TRIMMED],
        kept() >> 20,
        c[OVER],
        u8::from(trim_on()),
    )
}

/// The least a buffer is made with ([`trim_on`]; 8 MiB without it).
const LEAST: u64 = 64 << 10;

/// The size a buffer for `asked` bytes is made with: by doubles, so that
/// the next of about this size finds it (what submissions send differs from
/// frame to frame), from `least`.
fn made_size(asked: u64, least: u64) -> u64 {
    asked.max(least).next_power_of_two()
}

/// Things of some sizes that nothing holds now, with, for each size, the
/// fewest there were since the last trim: that many nobody needed in all
/// that time, whichever of them were taken and given back meanwhile.
struct Kept<T> {
    things: Vec<(T, u64)>,
    /// By size. A size without an entry had none at the last trim: 0.
    low: std::collections::BTreeMap<u64, usize>,
}

impl<T> Kept<T> {
    const fn new() -> Self {
        Kept {
            things: Vec::new(),
            low: std::collections::BTreeMap::new(),
        }
    }

    fn bytes(&self) -> u64 {
        self.things.iter().map(|(_, size)| size).sum()
    }

    /// One of `size` went: the fewest of that size since the last trim.
    fn fewer(&mut self, size: u64) {
        let now = self.things.iter().filter(|(_, s)| *s == size).count();
        if let Some(low) = self.low.get_mut(&size) {
            *low = (*low).min(now);
        }
    }

    /// The smallest thing of at least `size` bytes, with its size.
    fn take(&mut self, size: u64) -> Option<(T, u64)> {
        let at = self
            .things
            .iter()
            .enumerate()
            .filter(|(_, (_, s))| *s >= size)
            .min_by_key(|(_, (_, s))| *s)
            .map(|(i, _)| i)?;
        let taken = self.things.swap_remove(at);
        self.fewer(taken.1);
        Some(taken)
    }

    /// Keeps `thing` (`size` bytes). What comes back is what goes for the
    /// kept bytes being over `most`, the largest first.
    fn give(&mut self, thing: T, size: u64, most: u64) -> Vec<(T, u64)> {
        self.things.push((thing, size));
        let mut over = Vec::new();
        while self.bytes() > most {
            let Some(at) = (0..self.things.len()).max_by_key(|&i| self.things[i].1) else {
                break;
            };
            let gone = self.things.swap_remove(at);
            self.fewer(gone.1);
            over.push(gone);
        }
        over
    }

    /// What nobody needed since the last trim, taken out; the time until
    /// the next begins.
    fn trim(&mut self) -> Vec<(T, u64)> {
        let mut out = Vec::new();
        for (size, idle) in std::mem::take(&mut self.low) {
            for _ in 0..idle {
                let Some(at) = self.things.iter().position(|(_, s)| *s == size) else {
                    break;
                };
                out.push(self.things.swap_remove(at));
            }
        }
        for (_, size) in &self.things {
            *self.low.entry(*size).or_insert(0) += 1;
        }
        out
    }
}

/// What submissions that have run gave back.
static SPARE: Mutex<Kept<Memory>> = Mutex::new(Kept::new());

/// Between two trims of the spare ones, milliseconds.
const TRIM_EVERY: u64 = 10_000;

/// The spare ones, for the line. Under their lock.
fn note_spare(spare: &Kept<Memory>) {
    COUNTS[SPARE_NOW].store(spare.things.len() as u64, Ordering::Relaxed);
    COUNTS[SPARE_BYTES].store(spare.bytes(), Ordering::Relaxed);
}

/// At most this much is kept (of the card's memory, with [`on_card`]).
fn kept() -> u64 {
    if on_card() { 256 << 20 } else { 768 << 20 }
}

/// Whether the memory lies in the card's memory, written by the CPU through
/// the bus (`VICTORY_SEND_BAR=1`): the copies on the card's drawing queue, which
/// nothing overlaps, then cross no bus. In a captured frame they took 5.4 ms of
/// the card's 30 (342 copies), and take 0.4 this way; but filling it takes the
/// submitting thread 8-9 ms a frame instead of 3 (73-93 MB, run card-3 against
/// card-1), so it is a loss while the card waits for that thread: off by
/// default.
fn on_card() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("VICTORY_SEND_BAR").is_some_and(|v| v == "1"))
}

fn memory(host: &Host, size: u64) -> Option<Memory> {
    COUNTS[LARGEST].fetch_max(size, Ordering::Relaxed);
    let spare = {
        let mut spare = SPARE.lock().unwrap_or_else(|e| e.into_inner());
        let taken = spare.take(size);
        note_spare(&spare);
        taken
    };
    let memory = match spare {
        Some((memory, _)) => memory,
        None => {
            let size = made_size(size, if trim_on() { LEAST } else { 8 << 20 });
            let mapped = if on_card() {
                host.mapped_card_buffer(size, false)
            } else {
                None
            };
            let (buffer, data) = match mapped {
                Some(made) => made,
                None => host.upload_buffer(size)?,
            };
            name(&buffer, || "bytes a submission sends up".into());
            COUNTS[ALIVE].fetch_add(1, Ordering::Relaxed);
            COUNTS[ALIVE_BYTES].fetch_add(size, Ordering::Relaxed);
            COUNTS[MADE].fetch_add(1, Ordering::Relaxed);
            Memory {
                buffer,
                data: data as usize,
                size,
            }
        }
    };
    let flying = COUNTS[ALIVE]
        .load(Ordering::Relaxed)
        .saturating_sub(COUNTS[SPARE_NOW].load(Ordering::Relaxed));
    COUNTS[MOST_FLYING].fetch_max(flying, Ordering::Relaxed);
    Some(memory)
}

/// The submission has run: its memory is kept for the next. What is over
/// what is kept ([`kept`]) goes, and with [`trim_on`] every [`TRIM_EVERY`]
/// what no submission needed in that time. Those go through [`retire`], as
/// other memory the card may have read, outside the lock.
pub(super) fn give_back(memory: Memory) {
    let mut gone = Vec::new();
    {
        let mut spare = SPARE.lock().unwrap_or_else(|e| e.into_inner());
        let size = memory.size;
        let over = spare.give(memory, size, kept());
        COUNTS[OVER].fetch_add(over.len() as u64, Ordering::Relaxed);
        gone.extend(over);
        static LAST: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let now = now_ms();
        let last = LAST.load(Ordering::Relaxed);
        if trim_on()
            && now >= last + TRIM_EVERY
            && LAST
                .compare_exchange(last, now, Ordering::Relaxed, Ordering::Relaxed)
                .is_ok()
        {
            let idle = spare.trim();
            COUNTS[TRIMMED].fetch_add(idle.len() as u64, Ordering::Relaxed);
            gone.extend(idle);
        }
        note_spare(&spare);
    }
    for (memory, _) in gone {
        retire(memory);
    }
}

/// Since the last frame-rate line: bytes copied, runs copied, words stored,
/// microseconds of taking them out of the CPU sides.
pub(super) static STATS: [std::sync::atomic::AtomicU64; 4] =
    [const { std::sync::atomic::AtomicU64::new(0) }; 4];

/// One copy's sends: ranges copied (offset in the copy, in the memory,
/// bytes), and its pairs (where in the memory, how many).
struct Copy {
    runs: Vec<(usize, u64, usize)>,
    pairs: (u64, u32),
}

/// Where a submission's bytes are taken to.
pub(super) struct Own {
    memory: Memory,
    copies: Vec<Copy>,
}

/// Runs whose pairs are one piece of work.
const RUNS_AT_A_TIME: usize = 4096;

/// Pieces of work of [`take`]: the copy (its place in `dirty`), its ranges
/// `[start, end)`, and where the pairs of these start behind the copy's
/// first pair, in bytes.
type Chunk = (usize, usize, usize, usize);

/// Where [`take`] puts what each copy sends, in one pass over the ranges
/// (trustno1-coder/VIctory-NVIDIA #1345; there were three): per copy its
/// runs and pairs, the pieces of work of `RUNS_AT_A_TIME` ranges as
/// `chunks` cut them (80,000 runs of some words a frame) that hold pairs,
/// the runs in all, and the bytes of memory needed.
fn plan<'a>(
    dirty: impl Iterator<Item = &'a [(usize, usize)]>,
) -> (Vec<Copy>, Vec<Chunk>, usize, u64) {
    // Runs of whole words of the copy: only those are pairs. (A byte beside
    // them in a word may be the card's.)
    let short = |&(a, b): &(usize, usize)| short(a, b - a);
    let mut at = 0u64;
    let mut copies = Vec::new();
    let mut chunks: Vec<Chunk> = Vec::new();
    let mut all_runs = 0usize;
    for (copy_at, ranges) in dirty.enumerate() {
        let mut runs = Vec::new();
        let (mut words, mut chunk_from, mut chunk_words, mut chunk_at) = (0usize, 0, 0, 0);
        for (i, &(a, b)) in ranges.iter().enumerate() {
            if short(&(a, b)) {
                words += (b - a) / 4;
                chunk_words += (b - a) / 4;
            } else {
                runs.push((a, at, b - a));
                at += ((b - a) as u64).next_multiple_of(16);
            }
            if i + 1 - chunk_from == RUNS_AT_A_TIME || i + 1 == ranges.len() {
                if chunk_words > 0 {
                    chunks.push((copy_at, chunk_from, i + 1, chunk_at * 8));
                    chunk_at += chunk_words;
                    chunk_words = 0;
                }
                chunk_from = i + 1;
            }
        }
        all_runs += runs.len();
        copies.push(Copy {
            runs,
            pairs: (at, words as u32),
        });
        at += (words as u64 * 8).next_multiple_of(16);
    }
    (copies, chunks, all_runs, at)
}

/// Takes what `dirty` sends up out of the CPU sides.
pub(super) fn take(
    host: &Host,
    dirty: &[(std::sync::Arc<Shadow>, crate::shadow::DirtyRanges)],
) -> Option<Own> {
    let began = std::time::Instant::now();
    pass(host)?;
    let short = |&(a, b): &(usize, usize)| short(a, b - a);
    let (copies, chunks, all_runs, at) = plan(dirty.iter().map(|(_, r)| &r[..]));
    if at == 0 {
        return None;
    }
    let memory = memory(host, at)?;
    let mut moves: Vec<(usize, usize, usize)> = Vec::with_capacity(all_runs);
    for ((shadow, _), copy) in dirty.iter().zip(&copies) {
        if copy.runs.is_empty() {
            continue;
        }
        let from = shadow.card_data() as usize;
        moves.extend(
            copy.runs
                .iter()
                .map(|&(a, to, n)| (from + a, memory.data + to as usize, n)),
        );
    }
    let work: Vec<(usize, &[(usize, usize)], usize)> = chunks
        .into_iter()
        .map(|(copy_at, start, end, behind)| {
            let (shadow, ranges) = &dirty[copy_at];
            let to = memory.data + copies[copy_at].pairs.0 as usize + behind;
            (shadow.card_data() as usize, &ranges[start..end], to)
        })
        .collect();
    let one = |i: usize| {
        let (from, ranges, to) = work[i];
        let mut to = to as *mut [u32; 2];
        for &(a, b) in ranges.iter().filter(|r| short(r)) {
            for offset in (a..b).step_by(4) {
                // SAFETY: inside the copy's mapping (its CPU side, which
                // the thread that asked, and waits, alone writes in these
                // ranges) and inside the memory, which has room for every
                // pair, a piece of work's behind the last one's.
                unsafe {
                    let word = ((from + offset) as *const u32).read_unaligned();
                    to.write([offset as u32, word]);
                    to = to.add(1);
                }
            }
        }
    };
    crate::land::each_under(work.len(), &one);
    STATS[0].fetch_add(moves.iter().map(|m| m.2 as u64).sum(), Ordering::Relaxed);
    STATS[1].fetch_add(moves.len() as u64, Ordering::Relaxed);
    STATS[2].fetch_add(
        copies.iter().map(|c| u64::from(c.pairs.1)).sum(),
        Ordering::Relaxed,
    );
    crate::shadow::copy_all(moves);
    STATS[3].fetch_add(began.elapsed().as_micros() as u64, Ordering::Relaxed);
    Some(Own { memory, copies })
}

impl Own {
    /// Records the sends into `list`; the copies that `looked` says are in
    /// `COPY_DEST`, the others in the common state. Those with a "before"
    /// (`hashed`, as the caller's hash passes see it: one answer per copy,
    /// trustno1-coder/VIctory-NVIDIA #3881) are left readable by compute
    /// shaders.
    ///
    /// # Safety
    /// An open list of ours, whose compute state is set anew behind this.
    pub(super) unsafe fn record(
        &self,
        host: &Host,
        list: &ID3D12GraphicsCommandList,
        dirty: &[(std::sync::Arc<Shadow>, crate::shadow::DirtyRanges)],
        looked: impl Fn(&Shadow) -> bool,
        hashed: impl Fn(&Shadow) -> bool,
    ) {
        let read = D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE;
        let write = D3D12_RESOURCE_STATE_UNORDERED_ACCESS;
        let dest = D3D12_RESOURCE_STATE_COPY_DEST;
        let (mut first, mut last) = (Vec::new(), Vec::new());
        for ((shadow, _), copy) in dirty.iter().zip(&self.copies) {
            for &(a, from, n) in &copy.runs {
                // SAFETY: the caller's; live buffers, ranges inside them.
                unsafe {
                    list.CopyBufferRegion(
                        &shadow.buffer,
                        a as u64,
                        &self.memory.buffer,
                        from,
                        n as u64,
                    )
                };
            }
            let mut state = (looked(shadow) || !copy.runs.is_empty()).then_some(dest);
            if copy.pairs.1 > 0 {
                if let Some(was) = state {
                    first.push(transition(&shadow.buffer, was, write));
                }
                state = Some(write);
            }
            if let Some(was) = state
                && hashed(shadow)
                && (!copy.runs.is_empty() || copy.pairs.1 > 0)
            {
                last.push(transition(&shadow.buffer, was, read));
            }
        }
        // SAFETY: the caller's; live objects.
        unsafe {
            if !first.is_empty() {
                list.ResourceBarrier(&first);
            }
            if let Some(pass) = pass(host)
                && self.copies.iter().any(|c| c.pairs.1 > 0)
            {
                list.SetComputeRootSignature(&pass.root);
                list.SetPipelineState(&pass.pso);
                list.SetComputeRootShaderResourceView(1, self.memory.buffer.GetGPUVirtualAddress());
                for ((shadow, _), copy) in dirty
                    .iter()
                    .zip(&self.copies)
                    .filter(|(_, c)| c.pairs.1 > 0)
                {
                    list.SetComputeRootUnorderedAccessView(2, shadow.buffer.GetGPUVirtualAddress());
                    const MOST: u32 = 64 * D3D12_CS_DISPATCH_MAX_THREAD_GROUPS_PER_DIMENSION;
                    let (at, words) = copy.pairs;
                    let mut done = 0;
                    while done < words {
                        let n = (words - done).min(MOST);
                        let constants = [at as u32 + done * 8, n];
                        list.SetComputeRoot32BitConstants(0, 2, constants.as_ptr().cast(), 0);
                        list.Dispatch(n.div_ceil(64), 1, 1);
                        done += n;
                    }
                }
            }
            if !last.is_empty() {
                list.ResourceBarrier(&last);
            }
        }
    }

    /// The memory, to be kept until the submission has run.
    pub(super) fn memory(self) -> Memory {
        self.memory
    }
}

#[cfg(test)]
mod kept_tests {
    use super::{Kept, LEAST, made_size};

    fn sizes<T>(things: &[(T, u64)]) -> Vec<u64> {
        let mut sizes: Vec<u64> = things.iter().map(|(_, s)| *s).collect();
        sizes.sort_unstable();
        sizes
    }

    /// A buffer is as large as what is asked, by doubles, and not under the
    /// least: a submission that sends a few KB does not make 8 MiB (as it
    /// did, and does with `VICTORY_SEND_TRIM=0`).
    #[test]
    fn a_buffer_is_made_for_what_is_sent() {
        assert_eq!(made_size(1, LEAST), 64 << 10);
        assert_eq!(made_size(4000, LEAST), 64 << 10);
        assert_eq!(made_size(64 << 10, LEAST), 64 << 10);
        assert_eq!(made_size((64 << 10) + 1, LEAST), 128 << 10);
        assert_eq!(made_size(100 << 10, LEAST), 128 << 10);
        assert_eq!(made_size(3 << 20, LEAST), 4 << 20);
        assert_eq!(made_size(9 << 20, LEAST), 16 << 20);
        assert_eq!(made_size(4000, 8 << 20), 8 << 20);
        assert_eq!(made_size(9 << 20, 8 << 20), 16 << 20);
    }

    /// The smallest that fits is taken, and nothing if none fits.
    #[test]
    fn the_smallest_that_fits_is_taken() {
        let mut kept = Kept::new();
        for (name, size) in [('a', 256), ('b', 64), ('c', 128)] {
            assert!(kept.give(name, size, u64::MAX).is_empty());
        }
        assert_eq!(kept.take(100), Some(('c', 128)));
        assert_eq!(kept.take(100), Some(('a', 256)));
        assert_eq!(kept.take(100), None);
        assert_eq!(kept.take(1), Some(('b', 64)));
    }

    /// Past the most kept, the largest go until the rest is under it.
    #[test]
    fn over_the_most_kept_the_largest_go() {
        let mut kept = Kept::new();
        assert!(kept.give('a', 64, 200).is_empty());
        assert!(kept.give('b', 128, 200).is_empty());
        assert_eq!(kept.give('c', 64, 200), vec![('b', 128)]);
        assert_eq!(kept.bytes(), 128);
        assert_eq!(kept.give('d', 512, 200), vec![('d', 512)]);
        assert_eq!(sizes(&kept.things), [64, 64]);
    }

    /// Five of a size, of which at most two are out at once between two
    /// trims: three go, whichever were taken. What came back since the last
    /// trim stays one time more.
    #[test]
    fn the_trim_lets_go_what_was_never_needed() {
        let mut kept = Kept::new();
        for i in 0..5 {
            kept.give(i, 64, u64::MAX);
        }
        kept.give(9, 1024, u64::MAX);
        // All came since the last trim: none is known to be idle.
        assert!(kept.trim().is_empty());
        for _ in 0..3 {
            let a = kept.take(10).unwrap();
            let b = kept.take(10).unwrap();
            kept.give(a.0, a.1, u64::MAX);
            kept.give(b.0, b.1, u64::MAX);
        }
        assert_eq!(sizes(&kept.trim()), [64, 64, 64, 1024]);
        assert_eq!(sizes(&kept.things), [64, 64]);
        // The same use again: nothing more to let go.
        let a = kept.take(10).unwrap();
        let b = kept.take(10).unwrap();
        assert_eq!(kept.take(10), None);
        kept.give(a.0, a.1, u64::MAX);
        kept.give(b.0, b.1, u64::MAX);
        assert!(kept.trim().is_empty());
        assert_eq!(sizes(&kept.things), [64, 64]);
    }

    /// A larger one that served a smaller asking was needed: it stays.
    #[test]
    fn a_larger_one_taken_for_want_of_a_smaller_stays() {
        let mut kept = Kept::new();
        kept.give('a', 64, u64::MAX);
        kept.give('b', 256, u64::MAX);
        assert!(kept.trim().is_empty());
        let a = kept.take(10).unwrap();
        let b = kept.take(10).unwrap();
        assert_eq!((a.1, b.1), (64, 256));
        kept.give(a.0, a.1, u64::MAX);
        kept.give(b.0, b.1, u64::MAX);
        assert!(kept.trim().is_empty());
        assert_eq!(kept.things.len(), 2);
    }

    /// After one went for being over the most kept, the trim lets go the
    /// idle one that is left, and not the one that came since.
    #[test]
    fn the_trim_after_one_went_over_the_most_kept() {
        let mut kept = Kept::new();
        kept.give('a', 128, u64::MAX);
        kept.give('b', 128, u64::MAX);
        assert!(kept.trim().is_empty());
        assert_eq!(kept.give('c', 64, 200).len(), 1);
        let out = kept.trim();
        assert_eq!(sizes(&out), [128]);
        assert_eq!(sizes(&kept.things), [64]);
    }
}

#[cfg(test)]
mod plan_tests {
    use super::{RUNS_AT_A_TIME, plan, short};

    /// The three passes the one of `plan` replaced: the runs and the
    /// words, then the pieces of work by `chunks`.
    #[allow(clippy::type_complexity)]
    fn before(
        dirty: &[Vec<(usize, usize)>],
    ) -> (
        Vec<(Vec<(usize, u64, usize)>, (u64, u32))>,
        Vec<(usize, usize, usize, usize)>,
        u64,
    ) {
        let short = |&(a, b): &(usize, usize)| short(a, b - a);
        let mut at = 0u64;
        let mut copies = Vec::new();
        for ranges in dirty {
            let mut runs = Vec::new();
            for &(a, b) in ranges.iter().filter(|r| !short(r)) {
                runs.push((a, at, b - a));
                at += ((b - a) as u64).next_multiple_of(16);
            }
            let words: usize = ranges
                .iter()
                .filter(|r| short(r))
                .map(|r| (r.1 - r.0) / 4)
                .sum();
            copies.push((runs, (at, words as u32)));
            at += (words as u64 * 8).next_multiple_of(16);
        }
        let mut work = Vec::new();
        for (c, ranges) in dirty.iter().enumerate() {
            let mut to = 0usize;
            for (k, chunk) in ranges.chunks(RUNS_AT_A_TIME).enumerate() {
                let words: usize = chunk
                    .iter()
                    .filter(|r| short(r))
                    .map(|r| (r.1 - r.0) / 4)
                    .sum();
                if words > 0 {
                    let start = k * RUNS_AT_A_TIME;
                    work.push((c, start, start + chunk.len(), to));
                    to += words * 8;
                }
            }
        }
        (copies, work, at)
    }

    #[test]
    fn the_one_pass_plan_is_the_three_pass_plan() {
        let mut seed = 0xdead_beef_cafe_f00du64;
        let mut next = move || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed
        };
        for round in 0..40 {
            // Some copies past a piece of work's worth of ranges.
            let dirty: Vec<Vec<(usize, usize)>> = (0..(next() % 5))
                .map(|_| {
                    let n = match round % 4 {
                        0 => (next() % 8) as usize,
                        1 => RUNS_AT_A_TIME,
                        _ => (next() % (3 * RUNS_AT_A_TIME as u64)) as usize,
                    };
                    let mut at = 0usize;
                    (0..n)
                        .map(|_| {
                            at += (next() % 64) as usize + 1;
                            let len = match next() % 3 {
                                0 => 4 * (1 + (next() % 64) as usize),
                                1 => 1 + (next() % 600) as usize,
                                _ => 4 * (1 + (next() % 16) as usize),
                            };
                            let r = (at, at + len);
                            at += len;
                            r
                        })
                        .collect()
                })
                .collect();
            let (copies, chunks, all_runs, at) = plan(dirty.iter().map(|r| &r[..]));
            let (want_copies, want_work, want_at) = before(&dirty);
            assert_eq!(at, want_at);
            assert_eq!(chunks, want_work);
            assert_eq!(
                all_runs,
                want_copies.iter().map(|c| c.0.len()).sum::<usize>()
            );
            assert_eq!(copies.len(), want_copies.len());
            for (c, w) in copies.iter().zip(&want_copies) {
                assert_eq!(c.runs, w.0);
                assert_eq!(c.pairs, w.1);
            }
        }
    }
}
