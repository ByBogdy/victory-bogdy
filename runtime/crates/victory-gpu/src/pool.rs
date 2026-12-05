//! Host memory for the textures the title fills, and for their staging
//! buffers, cut from blocks made once.
//!
//! Each such texture had an allocation of its own and its staging buffer
//! another. On an RX 7900 XTX an allocation takes about 310 microseconds
//! whatever its size, on one thread (`texture::allocation_costs`), and a
//! texture cut from a block 6: the pass that makes the textures shaders
//! pick by index (`draw.rs` `heap_textures`) got through 350-500 of the
//! 24,000 queued when the world loads in each of its 250 ms turns, some
//! forty seconds of a world without its textures.
//! `VICTORY_TEXTURE_POOL=0` makes every one an allocation of its own again.
//!
//! A piece given back is used again only two seconds later (nothing the card
//! was told before that is still running: Windows resets a card that takes
//! that long over one submission), and by then no list names it (the owners' rule, as for allocations of their own): a
//! texture's piece comes back when the last reference to the host texture
//! goes (an object of ours the texture holds says so), a staging buffer's
//! when the last list that recorded its copy is reset.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::ffi::c_void;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, AtomicU64, AtomicUsize, Ordering};

use windows::Win32::Graphics::Direct3D12::*;
use windows::core::{GUID, HRESULT, IUnknown, Interface};

/// Bytes of a block; pieces of more than half of one are not pooled (with
/// blocks made ahead, [`ahead`]: of more than one).
const BLOCK: u64 = 64 << 20;
/// Blocks with nothing in them that are kept.
const SPARE: usize = 2;
/// The same while the card has room ([`room`]): 4 GiB of them.
const SPARE_KEPT: usize = 64;
/// The same of blocks of staging buffers, which are the PC's memory: run
/// crash-1 held 5.2 GB of them.
const STAGING_KEPT: usize = 8;
/// How many are kept now.
static SPARES: AtomicUsize = AtomicUsize::new(SPARE);

/// Sets how many empty blocks stay, by the card's memory (budget and use):
/// [`SPARE_KEPT`] below 85 % ([`crate::host::keep_freed`]), else [`SPARE`].
/// Asked once a second.
pub(crate) fn room(memory: Option<[u64; 4]>) {
    let pressure = crate::residency::pressured();
    let limit = spares(memory, crate::host::keep_freed() && !pressure);
    SPARES.store(limit, Ordering::Relaxed);
    let tick = now();
    // A full pool can become idle while another subsystem needs the VRAM.
    // A busy allocator observes the new limit on its next allocation or tick.
    if let Ok(mut pool) = TEXTURES.try_lock() {
        pool.reclaim(tick, limit, true);
    }
    if let Ok(mut pool) = STAGING.try_lock() {
        let staging_limit = if crate::residency::critical_commit() {
            0
        } else if pressure {
            1
        } else {
            limit
        };
        pool.reclaim(tick, staging_limit, true);
    }
}

/// The host is out of memory (`crate::host::relieve_memory`): every empty
/// block goes now, of textures and of staging buffers, instead of the few
/// kept spare ([`room`] sets how many again within a second). A pool
/// another thread works in is passed by. The bytes of the blocks let go.
pub(crate) fn give_back_empty() -> u64 {
    let tick = now();
    let mut blocks = 0;
    if let Ok(mut pool) = TEXTURES.try_lock() {
        let before = pool.blocks();
        pool.reclaim(tick, 0, true);
        blocks += before - pool.blocks();
    }
    if let Ok(mut pool) = STAGING.try_lock() {
        let before = pool.blocks();
        pool.reclaim(tick, 0, true);
        blocks += before - pool.blocks();
    }
    blocks as u64 * BLOCK
}

fn spares(memory: Option<[u64; 4]>, keep: bool) -> usize {
    match memory {
        Some([budget, used, ..]) if keep && u128::from(used) * 100 < u128::from(budget) * 85 => {
            SPARE_KEPT
        }
        _ => SPARE,
    }
}

/// Milliseconds until a piece given back is used again. (It was three
/// frames, a tenth of a second while the title shows a loading screen at 30
/// a second, with up to 18 submissions in the air.)
const REST: u64 = 2500;

fn now() -> u64 {
    crate::host::now_ms()
}

pub(crate) fn on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("VICTORY_TEXTURE_POOL").is_none_or(|v| v != "0"))
}

/// How many blocks of textures are made ahead, so that one has been there
/// for a while when its first piece is taken (`VICTORY_RIPE_BLOCKS`, 12;
/// 0: none, and new blocks are used at once, as before).
///
/// A page fault of lists already on the card, in a texture made the same
/// tenth of a second as the first piece of a block made for it, lost the
/// device in runs n08 and n11 (2026-11-25): the title gives a slot that
/// those lists read by index a new texture. Why the card does not have the
/// new block's addresses yet is not known (n11 waited for `MakeResident`;
/// `indirect::tests::new_blocks_under_readers` never loses it). A block that
/// every submission begun before its making has left behind ([`Ripe`]) has
/// no such lists: pieces are cut from those first.
fn ahead() -> usize {
    static AHEAD: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
    *AHEAD.get_or_init(|| {
        std::env::var("VICTORY_RIPE_BLOCKS")
            .ok()
            .and_then(|v| v.trim().parse().ok())
            .unwrap_or(12)
    })
}

/// Submissions begun and finished ([`crate::host::submissions`]), and how
/// many blocks to make ahead (0: every block is ripe at once).
#[derive(Clone, Copy)]
struct Ripe {
    started: u64,
    finished: u64,
    ahead: usize,
}

impl Ripe {
    const ALL: Ripe = Ripe {
        started: 0,
        finished: 0,
        ahead: 0,
    };

    fn now() -> Ripe {
        let (started, finished) = crate::host::submissions();
        // Not more than are kept ([`room`]): they would go and be made again.
        Ripe {
            started,
            finished,
            ahead: ahead().min(SPARES.load(Ordering::Relaxed)),
        }
    }

    fn is<B>(self, block: &Block<B>) -> bool {
        self.ahead == 0 || block.made <= self.finished
    }
}

/// Pieces cut from blocks that were not ripe, for want of a ripe one.
static UNRIPE: AtomicU64 = AtomicU64::new(0);

// From readmet3xt-lab/foxhound b90bb90c (foxhound PR #54, hatefulpineapple),
// its texture-pool part: pieces take the tightest free range, and pieces
// resting before reuse are not room.

/// Whether a piece takes the tightest free range of all ripe blocks
/// (`VICTORY_POOL_TIGHT_FIT=1`, opt-in since beta13 tests: textures loaded
/// late; unset: the lowest place of the first block, as before). Beta14: the
/// tightest of all blocks (VIctory-NVIDIA #3711), found by length
/// ([`Ranges::tightest`]) instead of a walk over every range of the block
/// under the pool's lock; beta13 took the tightest of the first block that
/// had a place at all. First-fit cut
/// small pieces from a block's big ranges while its small holes stayed: the
/// holes never joined into a whole block to give back, and 1.1 to 1.9 GB
/// stood free in blocks while new textures went elsewhere (foxhound,
/// 2026-11-28, RTX 4070 SUPER).
fn tight_fit() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("VICTORY_POOL_TIGHT_FIT").is_some_and(|v| v == "1"))
}

/// Whether pieces resting before reuse ([`REST`]) are left out of the room
/// the idle sweep counts ([`texture_room_for_eviction`];
/// `VICTORY_RESTING_NOT_ROOM=1`, opt-in; unset: counted as room, as before).
/// They are free only once each has rested.
///
/// Beta13 took them out of [`texture_room`] itself, which also feeds the
/// texture queue's admission (`resource::room`): fewer new textures were
/// admitted and they loaded late (up to 18,770 slots due). Beta14, in the
/// style of VIctory-NVIDIA PR #3754: the correction applies only where idle
/// textures are let go; the room for new textures is as in beta12.
fn resting_not_room() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("VICTORY_RESTING_NOT_ROOM").is_some_and(|v| v == "1"))
}

// From VIctory-NVIDIA PR #3754 (Trillazill, VICTORY_ROOM_BY_BLOCKS, #3680):
// at the eviction site count as room only what is room.
/// Whether the idle sweep counts as room only empty blocks (whole) and the
/// free part of blocks at least half held ([`room_by_blocks`];
/// `VICTORY_ROOM_BY_BLOCKS=1`, opt-in, not measured). A block goes back only
/// when empty, so a copy freed inside a sparse block lowers the counted use
/// and leaves the card's real use as it was: the sweep stopped while the
/// card was still over its line. Admission is unchanged: a new texture that
/// fits a hole does take it.
fn room_by_blocks_on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("VICTORY_ROOM_BY_BLOCKS").is_some_and(|v| v == "1"))
}

/// The free ranges of a block: start and length, never two that touch; and
/// the same by length ([`Ranges::by_size`]), so that the largest range, the
/// test for a place ([`Ranges::fits`]) and the tightest place
/// ([`tight_fit`]) do not walk every range of a fragmented block.
#[derive(Clone)]
struct Ranges {
    by_start: BTreeMap<u64, u64>,
    /// (length, start) of every free range.
    by_size: BTreeSet<(u64, u64)>,
}

impl Ranges {
    fn new(size: u64) -> Ranges {
        Ranges {
            by_start: BTreeMap::from([(0, size)]),
            by_size: BTreeSet::from([(size, 0)]),
        }
    }

    fn insert(&mut self, start: u64, len: u64) {
        self.by_start.insert(start, len);
        self.by_size.insert((len, start));
    }

    fn remove(&mut self, start: u64) -> Option<u64> {
        let len = self.by_start.remove(&start)?;
        self.by_size.remove(&(len, start));
        Some(len)
    }

    /// The place for `len` bytes at a multiple of `align`: with
    /// [`tight_fit`] the free range with the least left over after the
    /// alignment, the lowest such on a tie (an exact fit ends the look); else
    /// the lowest place.
    fn take(&mut self, len: u64, align: u64) -> Option<u64> {
        self.take_as(len, align, tight_fit())
    }

    /// [`Ranges::take`], tightest (`tight`) or lowest place.
    fn take_as(&mut self, len: u64, align: u64, tight: bool) -> Option<u64> {
        let (start, size, at) = self.place(len, align, tight)?;
        self.cut(start, size, at, len);
        Some(at)
    }

    /// Takes `len` bytes at `at` from the free range `start`, `size`.
    fn cut(&mut self, start: u64, size: u64, at: u64, len: u64) {
        self.remove(start);
        if at > start {
            self.insert(start, at - start);
        }
        if at + len < start + size {
            self.insert(at + len, start + size - at - len);
        }
    }

    fn give(&mut self, mut start: u64, mut len: u64) {
        if let Some((&before, &size)) = self.by_start.range(..start).next_back()
            && before + size == start
        {
            self.remove(before);
            (start, len) = (before, len + size);
        }
        if let Some(size) = self.remove(start + len) {
            len += size;
        }
        self.insert(start, len);
    }

    fn whole(&self, size: u64) -> bool {
        self.by_start.get(&0) == Some(&size)
    }

    /// Bytes of all free ranges.
    fn free(&self) -> u64 {
        self.by_start.values().sum()
    }

    /// Where [`Ranges::take_as`] takes `len` bytes: the free range's start
    /// and length, and the place.
    fn place(&self, len: u64, align: u64, tight: bool) -> Option<(u64, u64, u64)> {
        if !tight {
            return self.by_start.iter().find_map(|(&start, &size)| {
                let at = start.next_multiple_of(align);
                (at + len <= start + size).then_some((start, size, at))
            });
        }
        self.tightest(len, align)
            .map(|(_, start, size, at)| (start, size, at))
    }

    /// The tightest place for `len` bytes at a multiple of `align`: what is
    /// left over in its range, the range's start and length, and the place;
    /// the lowest start on a tie. The ranges are looked at from the shortest
    /// one that can hold `len` up; one that leaves at least `align - 1`
    /// more than the best so far even when it needs no padding, and all
    /// longer ones, cannot do better.
    fn tightest(&self, len: u64, align: u64) -> Option<(u64, u64, u64, u64)> {
        let pad = align.saturating_sub(1);
        let mut best: Option<(u64, u64, u64, u64)> = None;
        for &(size, start) in self.by_size.range((len, 0)..) {
            if best.is_some_and(|(least, ..)| (size - len).saturating_sub(pad) > least) {
                break;
            }
            let at = start.next_multiple_of(align);
            if at + len > start + size {
                continue;
            }
            let left = start + size - at - len;
            if best.is_none_or(|(least, lowest, ..)| (left, start) < (least, lowest)) {
                best = Some((left, start, size, at));
            }
        }
        best
    }

    /// Whether [`Ranges::take`] would find a place for `len` bytes at a
    /// multiple of `align` (nothing is taken). A range of `len + align - 1`
    /// bytes always holds one; only shorter ones are looked at.
    fn fits(&self, len: u64, align: u64) -> bool {
        let pad = align.saturating_sub(1);
        if self
            .by_size
            .last()
            .is_some_and(|&(size, _)| size >= len.saturating_add(pad))
        {
            return true;
        }
        self.by_size
            .range((len, 0)..)
            .any(|&(size, start)| start.next_multiple_of(align) + len <= start + size)
    }
}

/// A part of a block.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Piece {
    block: usize,
    start: u64,
    len: u64,
}

struct Block<B> {
    memory: B,
    free: Ranges,
    /// The end of the highest piece ever taken: above it the memory is as
    /// it was made (zeros).
    used_to: u64,
    /// The newest submission begun when it was made ([`Ripe`]).
    made: u64,
    /// When that was (ms).
    #[cfg_attr(not(feature = "diagnostics"), allow(dead_code))]
    since: u64,
}

struct Pool<B> {
    /// `None`: a block let go, its place to be used again.
    blocks: Vec<Option<Block<B>>>,
    /// Pieces given back, and when each may be used again.
    resting: VecDeque<(u64, Piece)>,
    /// Bytes of the pieces resting.
    resting_bytes: u64,
    /// The empty blocks it was last told to keep, and the most it keeps.
    spare: usize,
    most: usize,
    retry_growth_at: u64,
}

impl<B: Clone> Pool<B> {
    const fn new(most: usize) -> Pool<B> {
        Pool {
            blocks: Vec::new(),
            resting: VecDeque::new(),
            resting_bytes: 0,
            spare: 0,
            most,
            retry_growth_at: 0,
        }
    }

    /// A piece of `len` bytes and the memory it lies in, and whether that
    /// part was ever used before; `make` makes a block when none has room.
    fn take(
        &mut self,
        len: u64,
        align: u64,
        now: u64,
        make: impl FnMut() -> Option<B>,
    ) -> Option<(Piece, B, bool)> {
        self.take_ripe(len, align, now, Ripe::ALL, make)
    }

    /// The same from a block that is ripe, if one has room; `make` makes one
    /// ahead too, when few are empty.
    fn take_ripe(
        &mut self,
        len: u64,
        align: u64,
        now: u64,
        ripe: Ripe,
        make: impl FnMut() -> Option<B>,
    ) -> Option<(Piece, B, bool)> {
        self.take_ripe_as(len, align, now, ripe, true, make)
    }

    /// Whether a block already made that holds something has a place for
    /// `len` bytes at a multiple of `align` ([`Pool::take_ripe_as`] without
    /// growing).
    fn fits(&self, len: u64, align: u64) -> bool {
        len > 0
            && len <= BLOCK / 2
            && self
                .blocks
                .iter()
                .flatten()
                .any(|block| !block.free.whole(BLOCK) && block.free.fits(len, align))
    }

    /// From VIctory-NVIDIA PR #3711 (VICTORY_POOL_BEST_FIT): the tightest
    /// place for `len` bytes at a multiple of `align` of all ripe blocks
    /// (without `grow`, of those that hold something), not the tightest of
    /// the first block that has one; the lowest block on a tie. The block,
    /// the free range's start and length, and the place.
    fn tightest(
        &self,
        len: u64,
        align: u64,
        ripe: Ripe,
        grow: bool,
    ) -> Option<(usize, u64, u64, u64)> {
        let mut best: Option<(u64, usize, u64, u64, u64)> = None;
        for (i, block) in self.blocks.iter().enumerate() {
            if let Some(block) = block
                && ripe.is(block)
                && (grow || !block.free.whole(BLOCK))
                && let Some((left, start, size, at)) = block.free.tightest(len, align)
                && best.is_none_or(|(least, ..)| left < least)
            {
                best = Some((left, i, start, size, at));
                if left == 0 {
                    break;
                }
            }
        }
        best.map(|(_, i, start, size, at)| (i, start, size, at))
    }

    /// [`Pool::take_ripe`]; `grow`: blocks may be made (for this piece and
    /// ahead). Without, only free space of blocks already made is cut, and
    /// the growth backoff is left as it was.
    fn take_ripe_as(
        &mut self,
        len: u64,
        align: u64,
        now: u64,
        ripe: Ripe,
        grow: bool,
        mut make: impl FnMut() -> Option<B>,
    ) -> Option<(Piece, B, bool)> {
        // With blocks made ahead, what would be an allocation of its own (and
        // new when the card first reads it) lies in one of those too.
        if len == 0 || len > if ripe.ahead > 0 { BLOCK } else { BLOCK / 2 } {
            return None;
        }
        self.rested(now);
        // From DoubleGhosty/cool_fox PR #166 (00806d73): without growth
        // (`VICTORY_PC_HOLES`, for want of room) only blocks that hold
        // something are cut. An empty block is what the pool gives back when
        // the card is short (`reclaim`); a texture put in it keeps that
        // memory taken and the card short of room for longer.
        let in_use = |b: &Block<B>| grow || !b.free.whole(BLOCK);
        let mut found = None;
        if tight_fit() {
            if let Some((i, start, size, at)) = self.tightest(len, align, ripe, grow) {
                self.blocks[i].as_mut()?.free.cut(start, size, at, len);
                found = Some((i, at));
            }
        } else {
            for (i, block) in self.blocks.iter_mut().enumerate() {
                if let Some(block) = block
                    && ripe.is(block)
                    && in_use(block)
                    && let Some(start) = block.free.take(len, align)
                {
                    found = Some((i, start));
                    break;
                }
            }
        }
        if found.is_none() && ripe.ahead > 0 {
            // The one that has been there the longest.
            let mut unripe: Vec<(u64, usize)> = self
                .blocks
                .iter()
                .enumerate()
                .filter_map(|(i, b)| Some((b.as_ref().filter(|b| in_use(b))?.made, i)))
                .collect();
            unripe.sort_unstable();
            found = unripe
                .into_iter()
                .find_map(|(_, i)| Some((i, self.blocks[i].as_mut()?.free.take(len, align)?)));
        }
        // A failed 64 MiB block must not trigger another driver call for each
        // small texture. Existing free ranges remain usable during backoff.
        let (i, start) = match found {
            Some(found) => found,
            None if !grow => return None,
            None => {
                let memory = self.grow(now, &mut make)?;
                let i = self.add(memory, ripe.started);
                (i, self.blocks[i].as_mut()?.free.take(len, align)?)
            }
        };
        if ripe.ahead > 0 {
            if !ripe.is(self.blocks[i].as_ref()?) {
                let n = UNRIPE.fetch_add(1, Ordering::Relaxed) + 1;
                if n.is_power_of_two() {
                    tracing::info!(
                        "textures cut from blocks made while lists ran that still run: {n}"
                    );
                }
            }
            let empty = self
                .blocks
                .iter()
                .flatten()
                .filter(|b| b.free.whole(BLOCK))
                .count();
            if grow
                && empty < ripe.ahead
                && let Some(memory) = self.grow(now, &mut make)
            {
                self.add(memory, ripe.started);
            }
        }
        let block = self.blocks[i].as_mut()?;
        let again = start < block.used_to;
        block.used_to = block.used_to.max(start + len);
        Some((
            Piece {
                block: i,
                start,
                len,
            },
            block.memory.clone(),
            again,
        ))
    }

    fn grow(&mut self, now: u64, make: &mut impl FnMut() -> Option<B>) -> Option<B> {
        if now < self.retry_growth_at {
            return None;
        }
        let block = make();
        if block.is_none() {
            self.retry_growth_at = now.saturating_add(500);
        }
        block
    }

    fn add(&mut self, memory: B, made: u64) -> usize {
        let i = match self.blocks.iter().position(Option::is_none) {
            Some(i) => i,
            None => {
                self.blocks.push(None);
                self.blocks.len() - 1
            }
        };
        self.blocks[i] = Some(Block {
            memory,
            free: Ranges::new(BLOCK),
            used_to: 0,
            made,
            since: crate::host::now_ms(),
        });
        i
    }

    fn give(&mut self, piece: Piece, now: u64) {
        self.resting_bytes += piece.len;
        self.resting.push_back((now + REST, piece));
    }

    /// Makes the pieces that rested long enough free, and lets go of empty
    /// blocks past [`SPARE`].
    fn rested(&mut self, now: u64) {
        self.reclaim(now, SPARES.load(Ordering::Relaxed), false);
    }

    fn reclaim(&mut self, now: u64, limit: usize, sweep: bool) {
        let mut any = false;
        while let Some(&(ready, piece)) = self.resting.front()
            && ready <= now
        {
            self.resting.pop_front();
            self.resting_bytes = self.resting_bytes.saturating_sub(piece.len);
            if let Some(block) = self.blocks[piece.block].as_mut() {
                block.free.give(piece.start, piece.len);
                any |= block.free.whole(BLOCK);
            }
        }
        // (Without a piece given back too, once there is less room.)
        let most = limit.min(self.most);
        let previous = std::mem::replace(&mut self.spare, most);
        if sweep || any || most < previous {
            let mut spare = 0;
            for block in &mut self.blocks {
                if block.as_ref().is_some_and(|b| b.free.whole(BLOCK)) {
                    spare += 1;
                    if spare > most {
                        *block = None;
                    }
                }
            }
        }
    }

    fn blocks(&self) -> usize {
        self.blocks.iter().flatten().count()
    }
}

/// A mapped upload buffer's memory.
#[derive(Clone)]
struct Upload(ID3D12Resource, *mut u8);
// SAFETY: the mapping is written by the owners of its pieces, each its own.
unsafe impl Send for Upload {}

static TEXTURES: Mutex<Pool<ID3D12Heap>> = Mutex::new(Pool::new(SPARE_KEPT));
static STAGING: Mutex<Pool<Upload>> = Mutex::new(Pool::new(STAGING_KEPT));

fn lock<T>(m: &'static Mutex<T>) -> std::sync::MutexGuard<'static, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// Bytes of the pieces textures hold now.
static HELD: AtomicU64 = AtomicU64::new(0);

/// Bytes of the texture blocks no texture holds: the card's memory in use
/// by us that new textures take first. (Pieces resting count: the room for
/// new textures is as in beta12; see [`texture_room_for_eviction`].)
pub(crate) fn texture_room() -> u64 {
    let pool = lock(&TEXTURES);
    (pool.blocks() as u64 * BLOCK).saturating_sub(HELD.load(Ordering::Relaxed))
}

/// The room the idle sweep takes off the card's use before it compares it
/// with its line (`resource::let_go_idle`): [`texture_room`], or with
/// `VICTORY_ROOM_BY_BLOCKS=1` [`room_by_blocks`], or with
/// `VICTORY_RESTING_NOT_ROOM=1` [`texture_room`] less the pieces resting.
/// Counting less room here lets more idle copies go; it never refuses a new
/// texture.
pub(crate) fn texture_room_for_eviction() -> u64 {
    if !room_by_blocks_on() && !resting_not_room() {
        return texture_room();
    }
    let pool = lock(&TEXTURES);
    if room_by_blocks_on() {
        // (Resting pieces are not in a block's free ranges yet: never room.)
        return room_by_blocks(pool.blocks.iter().flatten().map(|b| b.free.free()));
    }
    (pool.blocks() as u64 * BLOCK)
        .saturating_sub(HELD.load(Ordering::Relaxed))
        .saturating_sub(pool.resting_bytes)
}

/// Of blocks with `free` bytes each in their free ranges: all of an empty
/// block (it goes back under pressure), the free part of a block at least
/// half held (new pieces fill it), nothing of a block less than half held
/// (the card keeps it for its last piece).
fn room_by_blocks(free: impl Iterator<Item = u64>) -> u64 {
    free.map(|free| {
        if free >= BLOCK {
            BLOCK
        } else if BLOCK - free >= BLOCK / 2 {
            free
        } else {
            0
        }
    })
    .sum()
}

/// For the memory line: blocks of textures and of staging buffers, in MiB.
#[cfg(feature = "diagnostics")]
pub(crate) fn memory() -> [u64; 2] {
    [
        lock(&TEXTURES).blocks() as u64 * (BLOCK >> 20),
        lock(&STAGING).blocks() as u64 * (BLOCK >> 20),
    ]
}

/// Part of a block of mapped upload memory, back in the pool when dropped.
pub(crate) struct StagingPiece(Piece);

impl Drop for StagingPiece {
    fn drop(&mut self) {
        lock(&STAGING).give(self.0, now());
    }
}

// From monte-alt/vesper v0.7.0 f8fa30f9 (pool.rs staging(),
// VESPER_REBAR_STAGING; there +2.03 fps, preparing 23.3 -> 18.9 ms on a
// 5800X3D + RX 9070 XT with SAM).
/// `VICTORY_REBAR_STAGING=1`: staging blocks of textures in resizable-BAR
/// card memory (off by default). The CPU only writes staging memory (detiled
/// texture contents, zeros), as it should a mapping of card memory; upload
/// memory was write-combined already.
fn staging_bar() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| crate::switch::on("VICTORY_REBAR_STAGING"))
}

/// Whether a block of `block` bytes fits in the card's memory under 85 % of
/// `budget` with `used` taken (bytes, the local segment's).
fn bar_room(budget: u64, used: u64, block: u64) -> bool {
    used.saturating_add(block) <= budget / 100 * 85
}

/// `bytes` of upload memory, all zeros: the buffer it lies in, where in
/// that buffer, and its mapping. `None`: not pooled.
pub(crate) fn staging(
    host: &crate::host::Host,
    bytes: u64,
) -> Option<(StagingPiece, ID3D12Resource, u64, *mut u8)> {
    if !on() {
        return None;
    }
    // Copies from a buffer begin at multiples of 512.
    let bytes = bytes.next_multiple_of(512);
    let (piece, memory, again) = lock(&STAGING).take(bytes, 512, now(), || {
        // Only gate speculative bindless prefetch on staging-pool growth
        // headroom; table-bound textures and decoration bakes are sampled
        // immediately and would otherwise read uninitialized/reused VRAM.
        let speculative = crate::texture::PICKING.get().is_some() && !crate::texture::BAKING.get();
        if speculative && !crate::residency::allow_staging_growth(false) {
            return None;
        }
        // (`VICTORY_REBAR_STAGING=1`) The block in the card's memory the CPU
        // maps (resizable BAR, D3D12 GPU upload heap) while the card is under
        // 85 % of its budget, so that staging takes none of the PC's memory
        // and the copies into textures stay on the card; else the PC's, as
        // before. (Without OPTIONS16 `GPUUploadHeapSupported`, none.)
        let on_card = staging_bar()
            && host
                .video_memory()
                .is_some_and(|[budget, used, ..]| bar_room(budget, used, BLOCK));
        let (buffer, data) = on_card
            .then(|| host.mapped_card_buffer(BLOCK, false))
            .flatten()
            .or_else(|| host.upload_buffer(BLOCK))?;
        crate::host::name(&buffer, || "staging of textures (a block)".into());
        Some(Upload(buffer, data))
    })?;
    let owned = StagingPiece(piece);
    // SAFETY: the piece lies in the block's mapping.
    let data = unsafe { memory.1.add(piece.start as usize) };
    if again {
        // What is not detiled into it (an unmapped texture) uploads zeros,
        // as from a buffer of its own.
        // SAFETY: the piece is ours alone.
        unsafe { std::ptr::write_bytes(data, 0, bytes as usize) };
    }
    Some((owned, memory.0, piece.start, data))
}

/// Whether upload buffers ([`crate::host::Host::upload_buffer`]) are placed
/// in blocks of upload memory made once, not each an allocation of its own
/// (`VICTORY_UPLOAD_POOL=1`; off: as before).
///
/// From the beta13 web notes (G4): the AMD RDNA performance guide ("create
/// large memory heaps and sub-allocate resources from the heap"),
/// eikkapine/victory-amd #13 (pooled list uploads) and DoubleGhosty/cool_fox
/// #139 (an RDNA2 card out of kernel memory with 12,164 live heaps). A piece
/// given back rests as texture pieces do ([`REST`]), and one used before is
/// zeroed, as a new allocation is. Not measured in the game: opt-in.
fn uploads_pooled() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| {
        let on = std::env::var_os("VICTORY_UPLOAD_POOL").is_some_and(|v| v == "1");
        if on {
            tracing::info!(
                "upload buffers placed in blocks of upload memory (VICTORY_UPLOAD_POOL=1)"
            );
        }
        on
    })
}

/// Blocks of upload memory for placed upload buffers ([`upload`]).
static UPLOADS: Mutex<Pool<ID3D12Heap>> = Mutex::new(Pool::new(STAGING_KEPT));

/// Placed buffers lie at multiples of 64 KiB.
const BUFFER_ALIGN: u64 = 64 << 10;

/// An upload buffer of `size` bytes placed in a block ([`uploads_pooled`]),
/// mapped, all zeros; `None`: not pooled (switch off, larger than half a
/// block, or the host refused), and the caller makes one of its own.
pub(crate) fn upload(device: &ID3D12Device, size: u64) -> Option<(ID3D12Resource, *mut u8)> {
    if !uploads_pooled() {
        return None;
    }
    place_upload(device, size)
}

/// [`upload`], whatever the switch says.
fn place_upload(device: &ID3D12Device, size: u64) -> Option<(ID3D12Resource, *mut u8)> {
    let len = size.max(1).checked_next_multiple_of(BUFFER_ALIGN)?;
    let (piece, heap, again) = lock(&UPLOADS).take(len, BUFFER_ALIGN, now(), || {
        let desc = D3D12_HEAP_DESC {
            SizeInBytes: BLOCK,
            Properties: D3D12_HEAP_PROPERTIES {
                Type: D3D12_HEAP_TYPE_UPLOAD,
                ..Default::default()
            },
            Alignment: 0,
            Flags: D3D12_HEAP_FLAG_ALLOW_ONLY_BUFFERS | crate::host::not_resident(),
        };
        let mut heap: Option<ID3D12Heap> = None;
        // SAFETY: plain creation.
        if let Err(e) = unsafe { device.CreateHeap(&desc, &mut heap) } {
            crate::residency::allocation_error(&e);
            tracing::warn!(error = %e, "no block of upload memory");
        }
        if let Some(h) = &heap
            && let Err(e) = crate::host::resident(device, h)
        {
            tracing::warn!(error = %e, "a block of upload memory is not resident");
            return None;
        }
        heap
    })?;
    let desc = D3D12_RESOURCE_DESC {
        Dimension: D3D12_RESOURCE_DIMENSION_BUFFER,
        Width: size.max(1),
        Height: 1,
        DepthOrArraySize: 1,
        MipLevels: 1,
        SampleDesc: windows::Win32::Graphics::Dxgi::Common::DXGI_SAMPLE_DESC {
            Count: 1,
            Quality: 0,
        },
        Layout: D3D12_TEXTURE_LAYOUT_ROW_MAJOR,
        ..Default::default()
    };
    let mut made: Option<ID3D12Resource> = None;
    let mut data = std::ptr::null_mut();
    // SAFETY: the piece is no one else's; the heap lives while a piece of it
    // is taken (the buffer holds it).
    let result = unsafe {
        device
            .CreatePlacedResource(
                &heap,
                piece.start,
                &desc,
                D3D12_RESOURCE_STATE_GENERIC_READ,
                None,
                &mut made,
            )
            .and_then(|()| {
                made.as_ref()
                    .ok_or_else(windows::core::Error::empty)?
                    .Map(0, None, Some(&mut data))
            })
    };
    let Some(made) = made.filter(|_| result.is_ok() && !data.is_null()) else {
        if let Err(e) = result {
            tracing::warn!(error = %e, size, "an upload buffer was not placed in a block");
        }
        lock(&UPLOADS).give(piece, now());
        return None;
    };
    give_back_to(&made, piece, UPLOAD_PIECE);
    let data = data.cast::<u8>();
    if again {
        // SAFETY: the mapping holds `size` bytes, the piece ours alone.
        unsafe { std::ptr::write_bytes(data, 0, size as usize) };
    }
    Some((made, data))
}

/// What a [`Reclaim`] gives its piece back to.
const TEXTURE_PIECE: u32 = 0;
const UPLOAD_PIECE: u32 = 1;

/// An object the host texture holds and releases when it goes: its piece
/// is free then.
#[repr(C)]
struct Reclaim {
    methods: &'static [*const (); 3],
    references: AtomicU32,
    piece: Piece,
    /// [`TEXTURE_PIECE`] or [`UPLOAD_PIECE`].
    to: u32,
}

struct Methods([*const (); 3]);
// SAFETY: function addresses only.
unsafe impl Sync for Methods {}

static RECLAIM: Methods = Methods([
    query as *const (),
    add_ref as *const (),
    release as *const (),
]);

unsafe extern "system" fn query(
    this: *mut c_void,
    iid: *const GUID,
    out: *mut *mut c_void,
) -> HRESULT {
    const E_NOINTERFACE: HRESULT = HRESULT(0x8000_4002_u32 as i32);
    // SAFETY: COM's arguments.
    unsafe {
        if out.is_null() {
            return HRESULT(0x8000_4003_u32 as i32);
        }
        if iid.as_ref().is_some_and(|iid| *iid == IUnknown::IID) {
            add_ref(this);
            *out = this;
            return HRESULT(0);
        }
        *out = std::ptr::null_mut();
    }
    E_NOINTERFACE
}

unsafe extern "system" fn add_ref(this: *mut c_void) -> u32 {
    // SAFETY: one of ours, alive while a reference to it is.
    unsafe {
        (*this.cast::<Reclaim>())
            .references
            .fetch_add(1, Ordering::Relaxed)
            + 1
    }
}

unsafe extern "system" fn release(this: *mut c_void) -> u32 {
    // SAFETY: as above; the last reference frees the box it was made as.
    unsafe {
        let left = (*this.cast::<Reclaim>())
            .references
            .fetch_sub(1, Ordering::AcqRel)
            - 1;
        if left == 0 {
            let gone = Box::from_raw(this.cast::<Reclaim>());
            if gone.to == UPLOAD_PIECE {
                lock(&UPLOADS).give(gone.piece, now());
            } else {
                HELD.fetch_sub(gone.piece.len, Ordering::Relaxed);
                lock(&TEXTURES).give(gone.piece, now());
            }
        }
        left
    }
}

/// Whether textures of 64 KiB and less are placed at multiples of 4 KiB in
/// their block, where the host allows it (as before; `VICTORY_POOL_SMALL=0`:
/// at multiples of 64 KiB, as every other texture).
///
/// Ported from Belobug/VIctory-Belobug-AMD c278f0d, where 64 KiB multiples
/// are the default: the two device losses of the night of 2026-11-25 with
/// the pool in that fork's report (runs steps-ab2 and start-3) faulted in
/// the same kind of texture: 256x256, block-compressed, 7 levels, placed at
/// a 4 KiB multiple that is no 64 KiB one (offsets 0x406000 and 0x3fe6000 of
/// their blocks), never used before, read by the card the moment its slot
/// was made; the descriptor's base of both lies 0xa000 into the piece, on a
/// 64 KiB multiple, and its first level of 32 KiB from there ends 0x2000
/// past the piece. Why the card faulted there is not proven; textures at
/// 64 KiB multiples have none of that, for some memory (at most 60 KiB a
/// small texture).
fn small_placement() -> bool {
    #[cfg(feature = "diagnostics")]
    if let Some(on) = crate::ab::pick("VICTORY_POOL_SMALL") {
        return on;
    }
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("VICTORY_POOL_SMALL").is_none_or(|v| v != "0"))
}

// From Jenslee Dsouza/VIctory-xmem 51704b2 and 12b71f7 (GPL-3.0), adapted:
// there the tight flag replaced the 4 KiB ask; here it comes first and the
// asks before it stay behind it for a host without the tier.

/// `D3D12_RESOURCE_FLAG_USE_TIGHT_ALIGNMENT` (Agility SDK 1.618 and later;
/// not in the `windows` crate's headers).
const TIGHT: D3D12_RESOURCE_FLAGS = D3D12_RESOURCE_FLAGS(0x400);
/// `D3D12_FEATURE_D3D12_TIGHT_ALIGNMENT`, whose data is one
/// `D3D12_TIGHT_ALIGNMENT_TIER`.
const TIGHT_ALIGNMENT_FEATURE: D3D12_FEATURE = D3D12_FEATURE(54);
/// The most a piece's place in a block is aligned to: a block is a heap
/// aligned to 64 KiB (`D3D12_DEFAULT_RESOURCE_PLACEMENT_ALIGNMENT`).
const BLOCK_ALIGNMENT: u64 = 64 << 10;

/// Textures made in blocks with the tight flag, since the start.
pub(crate) static TIGHT_PLACED: AtomicU64 = AtomicU64::new(0);

/// Whether textures in blocks are asked with tight alignment where the host
/// has it (on; `VICTORY_POOL_TIGHT_ALIGN=0`: asked as before, 4 KiB or
/// 64 KiB). Every texture cut from a block took a multiple of 4 KiB at the
/// least, 64 KiB for one whose first level is more than 64 KiB; with the
/// flag the host answers a tighter alignment (and so size) where its driver
/// lays the texture out tighter, never a worse one (the D3D12 tight
/// alignment spec). VIctory-xmem measured 1,161 MB of such rounding in
/// 2,760 MB of pieces where every texture was at 64 KiB (on RADV, Linux).
fn tight_alignment() -> bool {
    #[cfg(feature = "diagnostics")]
    if let Some(on) = crate::ab::pick("VICTORY_POOL_TIGHT_ALIGN") {
        return on;
    }
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("VICTORY_POOL_TIGHT_ALIGN").is_none_or(|v| v != "0"))
}

/// The host's tight alignment tier (0 where the runtime or the driver has
/// none, such as the Agility SDK before 1.618), asked once.
static TIGHT_TIER: std::sync::OnceLock<i32> = std::sync::OnceLock::new();

/// Whether `device` places resources with tight alignment (a tier of 1 or
/// more). The flag is invalid on a host without it.
fn tight_tier(device: &ID3D12Device) -> bool {
    *TIGHT_TIER.get_or_init(|| {
        let mut tier = 0i32;
        // SAFETY: the feature's data is one tier, written in place.
        let asked = unsafe {
            device.CheckFeatureSupport(
                TIGHT_ALIGNMENT_FEATURE,
                (&raw mut tier).cast(),
                size_of::<i32>() as u32,
            )
        };
        let tier = if asked.is_ok() { tier } else { 0 };
        tracing::info!(
            tier,
            on = tight_alignment(),
            "pool: the host's tight alignment tier (VICTORY_POOL_TIGHT_ALIGN)"
        );
        tier
    }) >= 1
}

/// What the pool's report says of tight alignment: the host's tier (`None`
/// before it was asked) and the textures made with it.
pub(crate) fn tight_report() -> (Option<i32>, u64) {
    (
        TIGHT_TIER.get().copied(),
        TIGHT_PLACED.load(Ordering::Relaxed),
    )
}

/// Whether the tight flag is allowed with `desc`: not with the card's own
/// 64 KiB tile layouts (refused) nor with cross-adapter sharing (ignored).
fn tight_allowed(desc: &D3D12_RESOURCE_DESC) -> bool {
    desc.Layout == D3D12_TEXTURE_LAYOUT_UNKNOWN
        && !desc.Flags.contains(D3D12_RESOURCE_FLAG_ALLOW_CROSS_ADAPTER)
}

/// One way of asking the host for a texture's size: the alignment asked
/// (0: the host's choice) and whether with the tight flag.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Ask {
    alignment: u64,
    tight: bool,
}

/// The ways a texture in a block is asked, the first the host takes being
/// the one: the tight flag where it may be used, then 4 KiB where
/// [`small_placement`] says so, then the host's own choice (64 KiB).
fn ways_to_ask(tight: bool, small: bool) -> Vec<Ask> {
    let mut ways = Vec::with_capacity(3);
    if tight {
        ways.push(Ask {
            alignment: 0,
            tight: true,
        });
    }
    if small {
        ways.push(Ask {
            alignment: u64::from(D3D12_SMALL_RESOURCE_PLACEMENT_ALIGNMENT),
            tight: false,
        });
    }
    ways.push(Ask {
        alignment: 0,
        tight: false,
    });
    ways
}

/// The description a texture of `desc` is made with in a block, and the
/// size and alignment of its piece, as `size_of` (the host's
/// `GetResourceAllocationInfo`: size, alignment) answers for that very
/// description. A way is passed over where the host refuses it (size
/// `u64::MAX`), where it answers another alignment than one asked for
/// (4 KiB for a texture that is not small), or where the alignment is past
/// what a place in a block has (64 KiB; a multisampled texture wants 4 MiB,
/// and none is sent here). `None`: no way is taken, not pooled.
fn placement(
    desc: &D3D12_RESOURCE_DESC,
    ways: &[Ask],
    mut size_of: impl FnMut(&D3D12_RESOURCE_DESC) -> (u64, u64),
) -> Option<(D3D12_RESOURCE_DESC, (u64, u64))> {
    ways.iter().find_map(|way| {
        let mut d = *desc;
        d.Alignment = way.alignment;
        if way.tight {
            d.Flags |= TIGHT;
        } else {
            d.Flags &= !TIGHT;
        }
        let (size, alignment) = size_of(&d);
        let taken = size != u64::MAX
            && (way.alignment == 0 || alignment == way.alignment)
            && alignment <= BLOCK_ALIGNMENT
            && (alignment == 0 || alignment.is_power_of_two());
        taken.then_some((d, (size, alignment)))
    })
}

/// Diagnostics: whether the card reads a pooled texture inside the piece it
/// was placed in. A block's address is taken as the lowest of its textures'
/// descriptor bases less their pieces' starts (a texture's first level may
/// lie past its piece's start, never before it); a texture whose first level
/// the card would read from past its piece's end is said loudly. (Ported
/// from Belobug/VIctory-Belobug-AMD c278f0d.)
#[cfg(feature = "diagnostics")]
fn where_the_card_reads(heap: &ID3D12Heap, texture: &ID3D12Resource, piece: Piece) {
    static BLOCKS: Mutex<Vec<(usize, u64)>> = Mutex::new(Vec::new());
    static SAID: AtomicU64 = AtomicU64::new(0);
    let Some(base) = crate::book::address(texture) else {
        return;
    };
    let Some(seen) = base.checked_sub(piece.start) else {
        return;
    };
    let raw = heap.as_raw() as usize;
    let block = {
        let mut blocks = BLOCKS.lock().unwrap_or_else(|e| e.into_inner());
        match blocks.iter_mut().find(|b| b.0 == raw) {
            Some(b) => {
                b.1 = b.1.min(seen);
                b.1
            }
            None => {
                if blocks.len() >= 4096 {
                    blocks.remove(0);
                }
                blocks.push((raw, seen));
                seen
            }
        }
    };
    let into = base - block - piece.start;
    // SAFETY: a live texture.
    let desc = unsafe { texture.GetDesc() };
    // The first level's bytes, as a copy would have them.
    let mut level = 0u64;
    if let Some(host) = crate::host::made_host() {
        // SAFETY: plain query of a valid description.
        unsafe {
            host.device.GetCopyableFootprints(
                &desc,
                0,
                1,
                0,
                None,
                None,
                None,
                Some(&raw mut level),
            )
        };
    }
    if into + level > piece.len {
        let n = SAID.fetch_add(1, Ordering::Relaxed) + 1;
        if n <= 50 || n.is_power_of_two() {
            tracing::error!(
                times = n,
                base = format_args!("{base:#x}"),
                piece_start = format_args!("{:#x}", piece.start),
                piece_len = format_args!("{:#x}", piece.len),
                into = format_args!("{into:#x}"),
                first_level_bytes = format_args!("{level:#x}"),
                width = desc.Width,
                height = desc.Height,
                levels = desc.MipLevels,
                format = desc.Format.0,
                "POOL: the card reads a pooled texture's first level past the end of the piece it was placed in"
            );
        }
    }
    // Every placement offset and where the first level lies, a few of them.
    static SHOWN: AtomicU64 = AtomicU64::new(0);
    if into > 0 && SHOWN.fetch_add(1, Ordering::Relaxed) < 40 {
        tracing::info!(
            into = format_args!("{into:#x}"),
            piece_start = format_args!("{:#x}", piece.start),
            piece_len = format_args!("{:#x}", piece.len),
            width = desc.Width,
            height = desc.Height,
            levels = desc.MipLevels,
            format = desc.Format.0,
            alignment = desc.Alignment,
            "pool: a texture's first level lies past its piece's start"
        );
    }
}

/// Textures made in the last second ([`fresh`]), and when.
static RECENT: Mutex<VecDeque<(usize, u64)>> = Mutex::new(VecDeque::new());

/// Whether `texture` was made in a block in the last second.
pub(crate) fn fresh(texture: &ID3D12Resource) -> bool {
    let raw = texture.as_raw() as usize;
    let since = now().saturating_sub(1000);
    RECENT
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .iter()
        .rev()
        .take_while(|r| r.1 >= since)
        .any(|r| r.0 == raw)
}

fn made_now(texture: &ID3D12Resource) {
    let now = now();
    let raw = texture.as_raw() as usize;
    {
        let mut recent = RECENT.lock().unwrap_or_else(|e| e.into_inner());
        while recent.front().is_some_and(|r| r.1 + 1000 < now) {
            recent.pop_front();
        }
        recent.push_back((raw, now));
    }
    if !crate::descriptor::host::show_new_later() {
        return;
    }
    let begun = crate::host::submissions().0;
    NEWEST_BEGUN.fetch_max(begun, Ordering::Relaxed);
    let mut unseen = UNSEEN.lock().unwrap_or_else(|e| e.into_inner());
    let finished = crate::host::submissions().1;
    // Those every submission begun before them has left behind are no
    // one's concern any more (and a raw pointer may come again).
    unseen.retain(|_, b| *b > finished);
    unseen.insert(raw, begun);
}

/// Pooled textures made while submissions begun before them may still run:
/// the submissions begun when each was made (with
/// `crate::descriptor::host::show_new_later` only). Ported from
/// Belobug/VIctory-Belobug-AMD 4cd2d13.
static UNSEEN: std::sync::LazyLock<Mutex<std::collections::HashMap<usize, u64>>> =
    std::sync::LazyLock::new(Default::default);
/// The newest of those numbers (nothing to look up once it has finished).
static NEWEST_BEGUN: AtomicU64 = AtomicU64::new(0);

/// Whether a texture was made in a block while a submission begun before
/// it may still run ([`begun_before`]).
fn any_unseen() -> bool {
    NEWEST_BEGUN.load(Ordering::Relaxed) > crate::host::submissions().1
}

/// The submissions begun when `texture` was made in a block, if one of
/// those may still be on the card: lists already sent then must not find it
/// in a slot they read by index (`crate::descriptor::host::show_new_later`).
/// Every device loss with the pool in the report of
/// Belobug/VIctory-Belobug-AMD (runs n08, n11, n15, steps-ab2, start-3 and a
/// user's play-1125-2107) was a page fault at the first byte of a texture
/// made that very millisecond, its title slot changed "at once" while lists
/// sent before it read that slot by index.
pub(crate) fn begun_before(texture: &ID3D12Resource) -> Option<u64> {
    if !any_unseen() {
        return None;
    }
    let finished = crate::host::submissions().1;
    let raw = texture.as_raw() as usize;
    let unseen = UNSEEN.lock().unwrap_or_else(|e| e.into_inner());
    unseen.get(&raw).copied().filter(|&begun| begun > finished)
}

/// The private data key of the object a texture cut from a block holds
/// ([`give_back_with`]).
const PIECE_KEY: GUID = GUID::from_u128(0x6f0e2f0c_5a59_4b1e_9a3f_7f4d2c9be713);

/// Whether the first upload into `texture` is preceded by an aliasing
/// barrier: only a texture cut from a block may lie where another did.
///
/// From ReTerryDavis/ReVIctory da9a8083 (also foxhound cdacce26, KLBF
/// c58e7cbb): an aliasing barrier naming a committed resource is invalid
/// (E_INVALIDARG on Close), and a host texture is committed whenever the
/// pool does not take it (xor swizzle, clear value, more than a block,
/// refused piece). `VICTORY_ALIAS_COMMITTED=1` aliases every first upload
/// again, as before.
pub(crate) fn alias_first_upload(texture: &ID3D12Resource) -> bool {
    static OLD: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    if !on() {
        return false;
    }
    *OLD.get_or_init(|| std::env::var_os("VICTORY_ALIAS_COMMITTED").is_some_and(|v| v == "1"))
        || placed(texture)
}

/// Whether `texture` was cut from a block (it holds the object
/// [`give_back_with`] gave it).
pub(crate) fn placed(texture: &ID3D12Resource) -> bool {
    let mut size = 0u32;
    // SAFETY: a size query only (no data pointer): S_OK if the key is set,
    // DXGI_ERROR_NOT_FOUND otherwise.
    unsafe { texture.GetPrivateData(&PIECE_KEY, &mut size, None) }.is_ok() && size != 0
}

// From trustno1-coder/VIctory-NVIDIA #4581 (e7ebbcfb, 506c283e): the texture
// compaction of `crate::resource` (`VICTORY_COMPACT_SPARSE=1`).

/// The texture block `texture` was cut from (its index), `None` when it was
/// not cut from one. No pool is locked.
pub(crate) fn block_of(texture: &ID3D12Resource) -> Option<usize> {
    let mut size = std::mem::size_of::<*mut c_void>() as u32;
    let mut unknown: *mut c_void = std::ptr::null_mut();
    // SAFETY: the private data under `PIECE_KEY` is only ever a `Reclaim` of
    // ours (`give_back_to`); D3D12 hands the interface back with a reference
    // added, which `release` takes away again. The texture keeps its own
    // reference throughout, so this never frees the piece.
    unsafe {
        texture
            .GetPrivateData(&PIECE_KEY, &mut size, Some((&raw mut unknown).cast()))
            .ok()?;
        if unknown.is_null() {
            return None;
        }
        let reclaim = &*unknown.cast::<Reclaim>();
        let at = (reclaim.to == TEXTURE_PIECE).then_some(reclaim.piece.block);
        release(unknown);
        at
    }
}

/// The texture blocks that hold something but are less than `per_mille`
/// thousandths full, as [`block_of`] names them: those that letting their
/// idle textures go may empty and give back.
pub(crate) fn sparse_texture_blocks(per_mille: u64) -> std::collections::HashSet<usize> {
    let pool = lock(&TEXTURES);
    sparse_of(
        pool.blocks
            .iter()
            .map(|b| b.as_ref().map(|b| BLOCK.saturating_sub(b.free.free()))),
        per_mille,
    )
}

/// Of blocks holding these bytes each (`None`: no block there), those that
/// hold something under `per_mille` thousandths of [`BLOCK`].
fn sparse_of(
    held: impl Iterator<Item = Option<u64>>,
    per_mille: u64,
) -> std::collections::HashSet<usize> {
    held.enumerate()
        .filter_map(|(i, held)| {
            let held = held?;
            (held > 0 && held.saturating_mul(1000) < BLOCK.saturating_mul(per_mille)).then_some(i)
        })
        .collect()
}
/// Makes `texture` give `piece` back when the last reference to it goes.
fn give_back_with(texture: &ID3D12Resource, piece: Piece) {
    give_back_to(texture, piece, TEXTURE_PIECE);
}

/// [`give_back_with`], to the pool `to` says ([`Reclaim::to`]).
fn give_back_to(texture: &ID3D12Resource, piece: Piece, to: u32) {
    const KEY: GUID = PIECE_KEY;
    let made = Box::into_raw(Box::new(Reclaim {
        methods: &RECLAIM.0,
        references: AtomicU32::new(1),
        piece,
        to,
    }));
    // SAFETY: a COM object of ours with one reference, which this takes and
    // drops at the end; the texture takes its own.
    unsafe {
        let object = IUnknown::from_raw(made.cast());
        if texture.SetPrivateDataInterface(&KEY, &object).is_err() {
            // Never given back: the piece stays taken, nothing is reused
            // under a texture that may be alive.
            std::mem::forget(object);
        }
    }
}

// From readmet3xt-lab/foxhound 97f379ee (VICTORY_PC_HOLES): textures the
// card has no room for go into free space of card blocks. There such a
// texture went to the PC's memory; here (no textures in the PC's memory) it
// waited in the texture queue (`draw.rs`), however much lay free in blocks
// already made: "no room" is about the card's memory in use, which a texture
// put in such a block does not change. foxhound's session (RTX 4070 SUPER,
// 21 minutes): 4.0-4.2 GB free in 91 blocks while 407,000 textures went
// elsewhere.

/// Whether a texture the queue holds back for want of room goes into free
/// space of a texture block already made, if one has a place for it
/// (`VICTORY_PC_HOLES=1`, opt-in since beta13 tests: textures loaded late; unset: it waits, as before).
/// Beta14 (DoubleGhosty/cool_fox PR #166): only blocks that hold something
/// count and are cut, never an empty block the pool would give back to a
/// short card ([`Pool::fits`], [`Pool::take_ripe_as`]); the test for a place
/// looks at each block's free ranges by length ([`Ranges::fits`]), not at
/// every range of every block under the pool's lock, once per texture held
/// back.
pub(crate) fn holes_first() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("VICTORY_PC_HOLES").is_some_and(|v| v == "1"))
}

/// Since the start: textures made in free space of blocks for want of room
/// ([`HolesOnly`]), and those that found none there after all.
pub(crate) static HOLES_USED: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];

thread_local! {
    static HOLES_ONLY: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// While it lives, textures this thread makes in blocks take only free
/// space of blocks already made: none is made for them, nor ahead.
pub(crate) struct HolesOnly(bool);

impl HolesOnly {
    pub(crate) fn enter() -> HolesOnly {
        HolesOnly(HOLES_ONLY.replace(true))
    }
}

impl Drop for HolesOnly {
    fn drop(&mut self) {
        HOLES_ONLY.set(self.0);
    }
}

/// Whether this thread is in a [`HolesOnly`].
pub(crate) fn holes_only() -> bool {
    HOLES_ONLY.get()
}

/// Whether a block already made has a place for a texture of `bytes`
/// (its pieces lie at multiples of 64 KiB at most).
pub(crate) fn fits_hole(bytes: u64) -> bool {
    on() && lock(&TEXTURES).fits(bytes.next_multiple_of(64 << 10), 64 << 10)
}

/// A texture of `desc` (no target, depth or unordered access) in a block;
/// `None`: not pooled, or the host refused.
///
/// # Safety
/// `desc` is a valid description.
pub(crate) unsafe fn texture(
    device: &ID3D12Device,
    desc: *const D3D12_RESOURCE_DESC,
    state: D3D12_RESOURCE_STATES,
) -> Option<ID3D12Resource> {
    if !on() {
        return None;
    }
    // Asked with tight alignment where the host has it and
    // [`tight_alignment`] says so; else small textures lie at multiples of
    // 4 KiB where the host allows it (the top mip is 64 KiB at most) and
    // [`small_placement`] says so: 64 KiB each otherwise. Whatever the way,
    // the piece is the size at the alignment the host answers for the very
    // description the texture is then made with ([`placement`]).
    // SAFETY: the caller's description.
    let asked = unsafe { *desc };
    let ways = ways_to_ask(
        tight_alignment() && tight_tier(device) && tight_allowed(&asked),
        small_placement(),
    );
    let (d, info) = placement(&asked, &ways, |d| {
        // SAFETY: plain query of a valid description.
        let info = unsafe { device.GetResourceAllocationInfo(0, &[*d]) };
        (info.SizeInBytes, info.Alignment)
    })?;
    // For want of room: only free space in blocks already made
    // ([`HolesOnly`]), which adds nothing to the card's memory in use.
    let holes = holes_only();
    let taken =
        lock(&TEXTURES).take_ripe_as(info.0, info.1.max(1), now(), Ripe::now(), !holes, || {
            let desc = D3D12_HEAP_DESC {
                SizeInBytes: BLOCK,
                Properties: D3D12_HEAP_PROPERTIES {
                    Type: D3D12_HEAP_TYPE_DEFAULT,
                    ..Default::default()
                },
                Alignment: 0,
                Flags: D3D12_HEAP_FLAG_ALLOW_ONLY_NON_RT_DS_TEXTURES | crate::host::not_resident(),
            };
            let mut heap: Option<ID3D12Heap> = None;
            // SAFETY: plain creation.
            if let Err(e) = unsafe { device.CreateHeap(&desc, &mut heap) } {
                crate::residency::allocation_error(&e);
                tracing::warn!(error = %e, "no block of texture memory");
            }
            if let Some(h) = &heap
                && let Err(e) =
                    crate::host::resident(device, h).and_then(|()| crate::host::mapped(device))
            {
                tracing::warn!(error = %e, "a block of texture memory is not resident");
                return None;
            }
            // `VICTORY_TEXTURE_PRIORITY=1`: kept on the card before others.
            if let Some(h) = &heap {
                crate::host::texture_priority(device, h);
            }
            heap
        });
    if holes {
        HOLES_USED[usize::from(taken.is_none())].fetch_add(1, Ordering::Relaxed);
    }
    #[cfg_attr(not(feature = "diagnostics"), allow(unused_variables))]
    let (piece, heap, again) = taken?;
    let mut made: Option<ID3D12Resource> = None;
    // SAFETY: the piece is no one else's; the heap lives while a piece of
    // it is taken.
    let result =
        unsafe { device.CreatePlacedResource(&heap, piece.start, &d, state, None, &mut made) };
    match (result, made) {
        (Ok(()), Some(made)) => {
            HELD.fetch_add(piece.len, Ordering::Relaxed);
            if d.Flags.contains(TIGHT) {
                TIGHT_PLACED.fetch_add(1, Ordering::Relaxed);
            }
            give_back_with(&made, piece);
            made_now(&made);
            #[cfg(feature = "diagnostics")]
            {
                crate::book::made(&made, || "a texture in a block".into());
                where_the_card_reads(&heap, &made, piece);
                crate::book::block(&heap, &made, piece.start, BLOCK);
                crate::book::note(made.as_raw() as usize, || {
                    let block = lock(&TEXTURES)
                        .blocks
                        .get(piece.block)
                        .and_then(Option::as_ref)
                        .map(|b| (b.made, b.since));
                    let (submission, since) = block.unwrap_or_default();
                    format!(
                        "; piece {:#x}+{:#x} of block {} {:#x} made {:.1} s before it at submission {submission}, used before: {again}, made at submissions {:?}",
                        piece.start,
                        piece.len,
                        piece.block,
                        heap.as_raw() as usize,
                        now().saturating_sub(since) as f64 / 1e3,
                        crate::host::submissions()
                    )
                });
            }
            Some(made)
        }
        _ => {
            lock(&TEXTURES).give(piece, now());
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// VIctory-NVIDIA #4581: blocks that hold something under the line are
    /// sparse; empty blocks, places without a block and fuller ones are not.
    #[test]
    fn sparse_blocks_hold_something_under_the_line() {
        let held = [
            Some(0),
            Some(BLOCK / 10),
            None,
            Some(BLOCK / 2),
            Some(BLOCK),
        ];
        let sparse = sparse_of(held.into_iter(), 350);
        assert_eq!(sparse, [1].into_iter().collect());
        let sparse = sparse_of(held.into_iter(), 500);
        assert_eq!(sparse, [1].into_iter().collect());
        let sparse = sparse_of(held.into_iter(), 501);
        assert_eq!(sparse, [1, 3].into_iter().collect());
    }
    /// (`VICTORY_REBAR_STAGING`) A block goes to the card's memory only while
    /// it stays under 85 % of the budget with it.
    #[test]
    fn rebar_staging_keeps_under_85_percent() {
        let gib = 1u64 << 30;
        assert!(bar_room(16 * gib, 8 * gib, BLOCK));
        assert!(!bar_room(16 * gib, 16 * gib / 100 * 85, BLOCK));
        assert!(!bar_room(0, 0, BLOCK));
        assert!(!bar_room(16 * gib, u64::MAX, BLOCK));
    }

    /// The ways a texture in a block is asked: the tight flag first where it
    /// may be used, 4 KiB with `VICTORY_POOL_SMALL`, the host's own choice
    /// last whatever the switches.
    #[test]
    fn textures_are_asked_tight_first_and_the_hosts_choice_last() {
        let tight = Ask {
            alignment: 0,
            tight: true,
        };
        let small = Ask {
            alignment: 4096,
            tight: false,
        };
        let own = Ask {
            alignment: 0,
            tight: false,
        };
        assert_eq!(ways_to_ask(true, true), [tight, small, own]);
        assert_eq!(ways_to_ask(true, false), [tight, own]);
        assert_eq!(ways_to_ask(false, true), [small, own]);
        assert_eq!(ways_to_ask(false, false), [own]);
    }

    fn small_texture() -> D3D12_RESOURCE_DESC {
        D3D12_RESOURCE_DESC {
            Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
            Width: 256,
            Height: 256,
            DepthOrArraySize: 1,
            MipLevels: 7,
            Format: windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_BC1_UNORM,
            SampleDesc: windows::Win32::Graphics::Dxgi::Common::DXGI_SAMPLE_DESC {
                Count: 1,
                Quality: 0,
            },
            ..Default::default()
        }
    }

    /// The tight flag is taken where the host answers it, and the
    /// description the size was asked for is the one returned (with the
    /// flag and alignment 0).
    #[test]
    fn a_tight_answer_is_taken_with_the_description_it_was_asked_for() {
        let mut asked = Vec::new();
        let (d, info) = placement(&small_texture(), &ways_to_ask(true, true), |d| {
            asked.push((d.Alignment, d.Flags.contains(TIGHT)));
            (0x9100, 256)
        })
        .unwrap();
        assert_eq!(asked, [(0, true)]);
        assert!(d.Flags.contains(TIGHT));
        assert_eq!(d.Alignment, 0);
        assert_eq!(info, (0x9100, 256));
    }

    /// A refused tight ask falls back to 4 KiB, and a 4 KiB ask answered
    /// at another alignment (a texture that is not small) to the host's own
    /// choice, without the flag.
    #[test]
    fn refused_asks_fall_back_without_the_flag() {
        let (d, info) = placement(&small_texture(), &ways_to_ask(true, true), |d| {
            if d.Flags.contains(TIGHT) {
                (u64::MAX, 0)
            } else {
                (0x10000, 4096)
            }
        })
        .unwrap();
        assert!(!d.Flags.contains(TIGHT));
        assert_eq!((d.Alignment, info), (4096, (0x10000, 4096)));
        let (d, info) = placement(&small_texture(), &ways_to_ask(true, true), |d| {
            if d.Flags.contains(TIGHT) {
                (u64::MAX, 0)
            } else {
                (0x30000, 0x10000)
            }
        })
        .unwrap();
        assert!(!d.Flags.contains(TIGHT));
        assert_eq!((d.Alignment, info), (0, (0x30000, 0x10000)));
    }

    /// An alignment past a block's 64 KiB (a multisampled texture's 4 MiB)
    /// or one that is no power of two is never taken: a place in a block
    /// could not honour it. Nothing taken: not pooled.
    #[test]
    fn alignments_a_block_cannot_honour_are_not_taken() {
        let answers = |tight: (u64, u64), plain: (u64, u64)| {
            placement(&small_texture(), &ways_to_ask(true, false), move |d| {
                if d.Flags.contains(TIGHT) {
                    tight
                } else {
                    plain
                }
            })
            .map(|(d, info)| (d.Flags.contains(TIGHT), info))
        };
        assert_eq!(answers((0x40_0000, 4 << 20), (0x40_0000, 4 << 20)), None);
        assert_eq!(
            answers((0x9000, 3000), (0x10000, 0x10000)),
            Some((false, (0x10000, 0x10000)))
        );
        assert_eq!(answers((u64::MAX, 0), (u64::MAX, 0)), None);
    }

    /// The flag only with the layout the host picks and without
    /// cross-adapter sharing.
    #[test]
    fn the_tight_flag_is_kept_off_tiled_and_shared_textures() {
        let mut d = small_texture();
        assert!(tight_allowed(&d));
        d.Layout = D3D12_TEXTURE_LAYOUT_64KB_UNDEFINED_SWIZZLE;
        assert!(!tight_allowed(&d));
        let mut d = small_texture();
        d.Flags = D3D12_RESOURCE_FLAG_ALLOW_CROSS_ADAPTER;
        assert!(!tight_allowed(&d));
    }

    /// On this host, where it has the tier: a texture asked with the flag
    /// is never given a worse alignment or a bigger size than asked as
    /// before, and its alignment is within a block's 64 KiB (the D3D12
    /// tight alignment spec's promise, checked against the driver).
    #[test]
    fn the_hosts_tight_answers_are_never_worse() {
        use windows::Win32::Graphics::Dxgi::Common::*;
        let Some(host) = crate::host::host() else {
            return;
        };
        let device = &host.device;
        let tier = tight_tier(device);
        println!("the host's tight alignment tier: {:?}", tight_report().0);
        if !tier {
            return;
        }
        let tex = |format, side: u32, levels: u16| D3D12_RESOURCE_DESC {
            Width: u64::from(side),
            Height: side,
            MipLevels: levels,
            Format: format,
            ..small_texture()
        };
        for desc in [
            tex(DXGI_FORMAT_BC1_UNORM, 256, 7),
            tex(DXGI_FORMAT_BC7_UNORM, 256, 9),
            tex(DXGI_FORMAT_BC3_UNORM, 4, 1),
            tex(DXGI_FORMAT_R8G8B8A8_UNORM, 64, 7),
            tex(DXGI_FORMAT_BC7_UNORM, 512, 10),
            tex(DXGI_FORMAT_R8G8B8A8_UNORM, 1024, 1),
        ] {
            let ask = |ways: &[Ask]| {
                placement(&desc, ways, |d| {
                    // SAFETY: plain query of a valid description.
                    let info = unsafe { device.GetResourceAllocationInfo(0, &[*d]) };
                    (info.SizeInBytes, info.Alignment)
                })
            };
            let (_, before) = ask(&ways_to_ask(false, true)).unwrap();
            let (d, tight) = ask(&ways_to_ask(true, true)).unwrap();
            assert!(d.Flags.contains(TIGHT), "{desc:?}");
            assert!(
                tight.1 <= before.1 && tight.1 <= BLOCK_ALIGNMENT,
                "{desc:?}"
            );
            assert!(
                tight.0 <= before.0,
                "{desc:?}: {tight:?} against {before:?}"
            );
        }
    }

    #[test]
    fn ranges_are_cut_aligned_and_join_again() {
        let mut r = Ranges::new(1024);
        assert_eq!(r.take(100, 64), Some(0));
        assert_eq!(r.take(100, 64), Some(128));
        assert_eq!(r.take(28, 4), Some(100));
        assert_eq!(r.take(2000, 4), None);
        r.give(128, 100);
        r.give(0, 100);
        assert!(!r.whole(1024));
        r.give(100, 28);
        assert!(r.whole(1024));
    }

    /// A small piece takes the tightest hole, not the lowest range that
    /// fits; first-fit as before without the switch (foxhound's test).
    #[test]
    fn a_small_piece_takes_the_tightest_hole() {
        let mut r = Ranges::new(4096);
        assert_eq!(r.take_as(2048, 1, true), Some(0));
        assert_eq!(r.take_as(256, 1, true), Some(2048));
        assert_eq!(r.take_as(1536, 1, true), Some(2304));
        r.give(0, 2048);
        // Free: the big [0, 2048) and the exact hole [3840, 4096).
        let mut first = r.clone();
        assert_eq!(first.take_as(256, 1, false), Some(0), "first-fit");
        assert_eq!(r.take_as(256, 1, true), Some(3840));
        assert_eq!(r.take_as(2048, 1, true), Some(0), "the big range untouched");
        // A tie goes to the lowest.
        let mut t = Ranges::new(1024);
        for _ in 0..3 {
            t.take_as(256, 1, true);
        }
        t.give(0, 256);
        t.give(512, 256);
        assert_eq!(t.take_as(128, 1, true), Some(0));
    }

    /// The first version's tightest place: a walk over every range by start.
    fn tightest_by_walk(r: &Ranges, len: u64, align: u64) -> Option<(u64, u64, u64)> {
        let mut best: Option<(u64, u64, u64, u64)> = None;
        for (&start, &size) in &r.by_start {
            let at = start.next_multiple_of(align);
            if at + len > start + size {
                continue;
            }
            let left = start + size - at - len;
            if left == 0 {
                return Some((start, size, at));
            }
            if best.is_none_or(|(least, ..)| left < least) {
                best = Some((left, start, size, at));
            }
        }
        best.map(|(_, start, size, at)| (start, size, at))
    }

    /// The length index finds what a walk over every range found: the same
    /// tightest place, the same answer to "fits", and the two maps agree,
    /// through random cuts and returns at assorted alignments.
    #[test]
    fn ranges_by_length_match_a_walk_over_every_range() {
        let mut seed = 0x9e37_79b9_7f4a_7c15u64;
        let mut next = |n: u64| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed % n
        };
        for _ in 0..20 {
            let size = 1 << 20;
            let mut r = Ranges::new(size);
            let mut taken: Vec<(u64, u64)> = Vec::new();
            for _ in 0..3000 {
                let big = next(4) == 0;
                let len = 1 + next(if big { 65536 } else { 4096 });
                let align = [1, 4, 512, 4096, 65536][next(5) as usize];
                assert_eq!(
                    r.place(len, align, true),
                    tightest_by_walk(&r, len, align),
                    "{len} {align}"
                );
                let walk_fits = r
                    .by_start
                    .iter()
                    .any(|(&s, &n)| s.next_multiple_of(align) + len <= s + n);
                assert_eq!(r.fits(len, align), walk_fits, "{len} {align}");
                if next(3) != 0 || taken.is_empty() {
                    if let Some(at) = r.take_as(len, align, next(2) == 0) {
                        taken.push((at, len));
                    }
                } else {
                    let k = next(taken.len() as u64) as usize;
                    let (at, len) = taken.swap_remove(k);
                    r.give(at, len);
                }
                assert_eq!(r.by_start.len(), r.by_size.len());
                assert!(
                    r.by_size
                        .iter()
                        .all(|&(n, s)| r.by_start.get(&s) == Some(&n))
                );
            }
            for (at, len) in taken {
                r.give(at, len);
            }
            assert!(r.whole(size));
        }
    }

    /// (`VICTORY_POOL_TIGHT_FIT`) The tightest place of all blocks, not of
    /// the first one with a place.
    #[test]
    fn the_tightest_hole_of_all_blocks_is_taken() {
        let mut pool: Pool<u32> = Pool::new(SPARE);
        let made = std::cell::Cell::new(0);
        let make = || {
            made.set(made.get() + 1);
            Some(made.get())
        };
        // Block 0: a hole of 4 MiB; block 1: a hole of exactly 1 MiB.
        let a = pool.take(BLOCK / 2, 1, 0, make).unwrap().0;
        let _b = pool.take(BLOCK / 2 - (4 << 20), 1, 0, make).unwrap().0;
        let c = pool.take(BLOCK / 2, 1, 0, make).unwrap().0;
        let _d = pool.take(BLOCK / 2 - (1 << 20), 1, 0, make).unwrap().0;
        assert_eq!((a.block, c.block), (0, 1));
        let (block, _, size, _) = pool.tightest(1 << 20, 1, Ripe::ALL, true).unwrap();
        assert_eq!((block, size), (1, 1 << 20), "the exact hole of block 1");
        let (block, _, size, _) = pool.tightest(2 << 20, 1, Ripe::ALL, true).unwrap();
        assert_eq!((block, size), (0, 4 << 20), "only block 0 has 2 MiB");
        // An empty block is used only with growth.
        pool.add(7, 0);
        assert!(pool.tightest(8 << 20, 1, Ripe::ALL, false).is_none());
        assert_eq!(pool.tightest(8 << 20, 1, Ripe::ALL, true).unwrap().0, 2);
    }

    /// (`VICTORY_PC_HOLES`, cool_fox #166) Without growth only blocks that
    /// hold something are cut: an empty block is not a hole.
    #[test]
    fn holes_are_only_in_blocks_that_hold_something() {
        let mut pool: Pool<u32> = Pool::new(SPARE_KEPT);
        let made = std::cell::Cell::new(0);
        let make = || {
            made.set(made.get() + 1);
            Some(made.get())
        };
        let (held, ..) = pool.take(BLOCK / 2, 4096, 0, make).unwrap();
        pool.add(99, 0);
        assert_eq!(pool.blocks(), 2);
        // The empty block 1 has room for anything; block 0 for half.
        assert!(!pool.fits(BLOCK / 2 + 4096, 4096));
        assert!(pool.fits(BLOCK / 4, 4096));
        let (p, ..) = pool
            .take_ripe_as(BLOCK / 4, 4096, 0, Ripe::ALL, false, make)
            .unwrap();
        assert_eq!(p.block, held.block, "cut from the block in use");
        assert!(
            pool.take_ripe_as(BLOCK / 2, 4096, 0, Ripe::ALL, false, make)
                .is_none(),
            "the empty block is not cut"
        );
        // With growth, as before: the empty block takes it.
        let (q, ..) = pool
            .take_ripe_as(BLOCK / 2, 4096, 0, Ripe::ALL, true, make)
            .unwrap();
        assert_eq!(q.block, 1);
        assert_eq!(made.get(), 1);
    }

    /// (`VICTORY_ROOM_BY_BLOCKS`, NVIDIA #3754) Room for the sweep: empty
    /// blocks whole, holes of blocks at least half held, nothing of blocks
    /// less than half held.
    #[test]
    fn only_empty_blocks_and_holes_in_half_held_ones_count_as_room() {
        assert_eq!(room_by_blocks([BLOCK].into_iter()), BLOCK);
        assert_eq!(room_by_blocks([BLOCK / 4].into_iter()), BLOCK / 4);
        assert_eq!(room_by_blocks([BLOCK / 2].into_iter()), BLOCK / 2);
        assert_eq!(room_by_blocks([BLOCK / 2 + 1].into_iter()), 0);
        assert_eq!(
            room_by_blocks([BLOCK, BLOCK / 8, BLOCK * 3 / 4, 0].into_iter()),
            BLOCK + BLOCK / 8
        );
    }

    /// Pieces resting are counted until they have rested.
    #[test]
    fn resting_pieces_are_counted_until_they_have_rested() {
        let mut pool: Pool<u32> = Pool::new(SPARE);
        let (p, _, _) = pool.take(BLOCK / 4, 1, 0, || Some(1)).unwrap();
        assert_eq!(pool.resting_bytes, 0);
        pool.give(p, 0);
        assert_eq!(pool.resting_bytes, BLOCK / 4);
        pool.reclaim(REST - 1, SPARE, false);
        assert_eq!(pool.resting_bytes, BLOCK / 4);
        pool.reclaim(REST, SPARE, false);
        assert_eq!(pool.resting_bytes, 0);
    }

    #[test]
    fn empty_blocks_stay_while_the_card_has_room() {
        assert_eq!(spares(Some([100, 84, 0, 0]), true), SPARE_KEPT);
        assert_eq!(spares(Some([100, 85, 0, 0]), true), SPARE);
        assert_eq!(spares(Some([100, 10, 0, 0]), false), SPARE);
        assert_eq!(spares(None, true), SPARE);
    }

    #[test]
    fn a_failed_block_is_not_retried_for_each_small_upload() {
        let mut pool: Pool<u32> = Pool::new(2);
        let calls = std::cell::Cell::new(0);
        let refuse = || {
            calls.set(calls.get() + 1);
            None
        };
        for size in [704008, 179720, 179720, 24080, 48648, 524288, 89616, 351760] {
            assert!(pool.take(size, 512, 12, refuse).is_none());
        }
        assert_eq!(calls.get(), 1);
        assert!(pool.take(24080, 512, 1012, || Some(1)).is_some());
    }

    #[test]
    fn without_growth_only_free_space_of_blocks_made_is_cut() {
        let mut pool: Pool<u32> = Pool::new(2);
        let made = std::cell::Cell::new(0);
        let make = || {
            made.set(made.get() + 1);
            Some(made.get())
        };
        // No block yet: nothing fits, nothing is made, no backoff is set.
        assert!(!pool.fits(4096, 4096));
        assert!(
            pool.take_ripe_as(4096, 4096, 0, Ripe::ALL, false, make)
                .is_none()
        );
        assert_eq!((made.get(), pool.retry_growth_at), (0, 0));
        // One block, a third of it taken: the rest fits, more than that not.
        let (_first, ..) = pool
            .take_ripe_as(BLOCK / 3, 4096, 0, Ripe::ALL, true, make)
            .unwrap();
        assert_eq!(made.get(), 1);
        assert!(pool.fits(BLOCK / 2, 4096));
        let (piece, block, _) = pool
            .take_ripe_as(BLOCK / 2, 4096, 0, Ripe::ALL, false, make)
            .unwrap();
        assert_eq!(
            (block, piece.block, made.get()),
            (1, 0, 1),
            "cut from the block made"
        );
        assert!(!pool.fits(BLOCK / 4, 4096));
        assert!(
            pool.take_ripe_as(BLOCK / 4, 4096, 0, Ripe::ALL, false, make)
                .is_none()
        );
        assert_eq!(made.get(), 1, "no block made for it");
        // With growth: a new block, as before.
        assert!(
            pool.take_ripe_as(BLOCK / 4, 4096, 0, Ripe::ALL, true, make)
                .is_some()
        );
        assert_eq!(made.get(), 2);
    }

    #[test]
    fn budget_tick_reclaims_idle_blocks_without_reusing_live_or_resting_pieces() {
        let mut pool = Pool::new(STAGING_KEPT);
        let (held, _, _) = pool.take(BLOCK / 2, 1, 0, || Some(1)).unwrap();
        let (resting, _, _) = pool.take(BLOCK / 2, 1, 0, || Some(2)).unwrap();
        pool.give(resting, 0);
        for i in 0..12 {
            pool.add(i, 0);
        }
        pool.reclaim(0, SPARE_KEPT, true);
        assert_eq!(pool.blocks(), STAGING_KEPT + 1);
        pool.reclaim(REST - 1, SPARE, true);
        assert_eq!(pool.blocks(), SPARE + 1);
        assert_eq!(pool.resting.len(), 1);
        pool.reclaim(REST, 0, true);
        assert_eq!(pool.blocks(), 1);
        assert!(pool.resting.is_empty());
        pool.give(held, REST);
        pool.reclaim(2 * REST, 0, true);
        assert_eq!(pool.blocks(), 0);
    }

    #[test]
    fn pieces_never_overlap_and_rest_before_they_are_used_again() {
        let mut pool: Pool<u32> = Pool::new(SPARE);
        let made = std::cell::Cell::new(0);
        let make = || {
            made.set(made.get() + 1);
            Some(made.get())
        };
        let mut taken: Vec<Piece> = Vec::new();
        for i in 0..500u64 {
            let (p, _, again) = pool.take(65536 * (1 + i % 7), 65536, 0, make).unwrap();
            assert!(!again);
            assert!(taken.iter().all(|q| q.block != p.block
                || p.start + p.len <= q.start
                || q.start + q.len <= p.start));
            taken.push(p);
        }
        let blocks = pool.blocks();
        assert!(blocks >= 2);
        // Given back at 10: not used again before 10 + REST.
        let first = taken[0];
        pool.give(first, 10);
        let (p, _, _) = pool.take(first.len, 65536, 10 + REST - 1, make).unwrap();
        assert_ne!((p.block, p.start), (first.block, first.start));
        let (q, _, again) = pool.take(first.len, 65536, 10 + REST, make).unwrap();
        assert_eq!((q.block, q.start, again), (first.block, first.start, true));
        // Everything back: the empty blocks past the spare ones go.
        for p in taken.drain(1..).chain([p, q]) {
            pool.give(p, 20);
        }
        pool.rested(20 + REST);
        assert_eq!(pool.blocks(), blocks.min(SPARE));
        // Too big for a block, and a block that cannot be made.
        assert!(pool.take(BLOCK, 65536, 30, make).is_none());
        let mut none: Pool<u32> = Pool::new(SPARE);
        assert!(none.take(65536, 65536, 0, || None).is_none());
    }

    #[test]
    fn pieces_come_from_blocks_older_than_the_lists_that_run() {
        let mut pool: Pool<u64> = Pool::new(SPARE_KEPT);
        let made = std::cell::Cell::new(0);
        let make = || {
            made.set(made.get() + 1);
            Some(made.get())
        };
        let at = |started, finished| Ripe {
            started,
            finished,
            ahead: 2,
        };
        let take =
            |pool: &mut Pool<u64>, ripe| pool.take_ripe(BLOCK / 2, 65536, 0, ripe, make).unwrap().1;
        // Nothing runs: at once, and two are made ahead, one a time.
        assert_eq!(take(&mut pool, at(0, 0)), 1);
        assert_eq!(made.get(), 2);
        assert_eq!(take(&mut pool, at(0, 0)), 1);
        assert_eq!(made.get(), 3);
        // 4 is made while submission 5 runs.
        assert_eq!(take(&mut pool, at(5, 4)), 2);
        assert_eq!(made.get(), 4);
        assert_eq!(take(&mut pool, at(5, 4)), 2);
        assert_eq!(take(&mut pool, at(6, 4)), 3);
        assert_eq!(take(&mut pool, at(6, 4)), 3);
        // None is ripe: the oldest; it is ripe once 5 has finished.
        assert_eq!(take(&mut pool, at(7, 4)), 4);
        assert_eq!(take(&mut pool, at(7, 5)), 4);
        // A whole block's worth too.
        assert_eq!(
            pool.take_ripe(BLOCK, 65536, 0, at(8, 7), make).unwrap().1,
            5
        );
        // Off: the first with room, whatever its age, none ahead.
        let n = made.get();
        assert_eq!(pool.take(BLOCK / 2, 65536, 0, make).unwrap().1, 6);
        assert_eq!(made.get(), n);
        assert!(pool.take(BLOCK, 65536, 0, make).is_none());
    }

    /// A pooled texture's piece comes back when its last reference goes, not
    /// before; its staging piece begins as zeros.
    #[test]
    fn a_texture_gives_its_piece_back_when_it_goes() {
        let Some(host) = crate::host::host() else {
            return;
        };
        let desc = D3D12_RESOURCE_DESC {
            Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
            Width: 256,
            Height: 256,
            DepthOrArraySize: 1,
            MipLevels: 1,
            Format: windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_R8G8B8A8_UNORM,
            SampleDesc: windows::Win32::Graphics::Dxgi::Common::DXGI_SAMPLE_DESC {
                Count: 1,
                Quality: 0,
            },
            ..Default::default()
        };
        // SAFETY: a valid description.
        let Some(t) = (unsafe { texture(&host.device, &desc, D3D12_RESOURCE_STATE_COMMON) }) else {
            return;
        };
        // Only a texture cut from a block takes an aliasing barrier.
        assert!(placed(&t));
        assert!(alias_first_upload(&t));
        let mut committed: Option<ID3D12Resource> = None;
        // SAFETY: a valid description and our out pointer.
        unsafe {
            host.device
                .CreateCommittedResource(
                    &D3D12_HEAP_PROPERTIES {
                        Type: D3D12_HEAP_TYPE_DEFAULT,
                        ..Default::default()
                    },
                    D3D12_HEAP_FLAG_NONE,
                    &desc,
                    D3D12_RESOURCE_STATE_COMMON,
                    None,
                    &mut committed,
                )
                .unwrap();
        }
        let committed = committed.unwrap();
        assert!(!placed(&committed));
        assert!(!alias_first_upload(&committed));
        drop(committed);
        assert_eq!(
            crate::host::references(&t),
            1,
            "what the texture holds is no reference to it"
        );
        let resting = || lock(&TEXTURES).resting.len();
        let before = resting();
        let other = t.clone();
        drop(t);
        assert_eq!(resting(), before);
        drop(other);
        assert_eq!(resting(), before + 1);
        // SAFETY: the piece's mapping, 4096 bytes of it ours.
        unsafe {
            let (piece, _, at, data) = staging(host, 4096).unwrap();
            assert!(at.is_multiple_of(512));
            std::ptr::write_bytes(data, 0xAB, 4096);
            drop(piece);
            lock(&STAGING).rested(u64::MAX);
            let (_piece, _, _, data) = staging(host, 4096).unwrap();
            assert!((0..4096).all(|i| *data.add(i) == 0));
            // SAFETY: plain query.
            assert!(host.device.GetDeviceRemovedReason().is_ok());
        }
    }
    /// Upload buffers placed in a block: mapped, all zeros even where a piece
    /// was used before, apart, and their pieces back in the pool when the
    /// last reference goes.
    #[test]
    fn upload_buffers_are_placed_zeroed_and_given_back() {
        let Some(host) = crate::host::host() else {
            return;
        };
        let Some((a, data)) = place_upload(&host.device, 1000) else {
            return;
        };
        let Some((b, _)) = place_upload(&host.device, 70_000) else {
            return;
        };
        // SAFETY: plain queries; 1000 bytes of the mapping are ours.
        unsafe {
            assert!((0..1000).all(|i| *data.add(i) == 0));
            std::ptr::write_bytes(data, 0xAB, 1000);
            let (ga, gb) = (a.GetGPUVirtualAddress(), b.GetGPUVirtualAddress());
            assert!(ga.abs_diff(gb) >= BUFFER_ALIGN);
            assert_eq!(a.GetDesc().Width, 1000);
        }
        assert!(placed(&a));
        let resting = || lock(&UPLOADS).resting.len();
        let before = resting();
        drop(a);
        assert_eq!(resting(), before + 1);
        lock(&UPLOADS).rested(u64::MAX);
        let (c, data) = place_upload(&host.device, 1000).unwrap();
        // SAFETY: as above.
        unsafe { assert!((0..1000).all(|i| *data.add(i) == 0)) };
        drop((b, c));
        // SAFETY: plain query.
        assert!(unsafe { host.device.GetDeviceRemovedReason() }.is_ok());
    }
}
