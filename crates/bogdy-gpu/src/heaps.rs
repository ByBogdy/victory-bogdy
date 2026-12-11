//! Host buffers cut from heaps of ours, for the buffers a frame makes and
//! lets go.
//!
//! A committed buffer is an allocation of the graphics kernel's on
//! Microsoft's runtime (`crate::made`): made and freed every frame by the
//! hundred, they keep the card at paging work. A placed buffer is a piece of
//! a heap that stays: making one maps nothing, and letting it go gives its
//! piece back for the next. vkd3d-proton cuts its buffers so by itself.
//!
//! A piece is whole multiples of 64 KiB, the alignment D3D12 places a
//! buffer on; it is given back when the host destroys the buffer, by a
//! private-data object of the buffer's that the host releases then (as
//! `crate::host`'s `Gone`). The layer lets a buffer go only once the
//! submissions that name it have finished (`crate::host::retire`, a list's
//! reset), so a piece is never taken again while the card may use it.
//!
//! What a piece holds when it is taken again is what the buffer before it
//! held: a committed buffer starts zeroed, a placed one does not. So only
//! buffers whose taker writes every byte it reads later are cut here: upload
//! memory the CPU fills, read-back buffers a copy fills, ray tracing's
//! structures, scratch, decoded inputs, instance arrays and compacted sizes
//! (zeroed by their maker), and a list's indirect arguments. Host copies of
//! title memory, which are read where nothing was written, stay committed
//! (the fed graphics heap's is placed over a heap of its own, new and
//! zeroed: `Host::uav_buffer_in_heap`).
//!
//! A piece may also be taken with no buffer in it ([`Tiles`]): the memory
//! that tiles of a reserved buffer are mapped to, ray tracing's structure
//! memory and positions' pool (`crate::sparse`), whose takers write every
//! byte before it is read too.
//!
//! **Heaps go back.** A piece is taken from the fullest heap that has room
//! for it, so that pieces gather in few heaps and the others empty. A heap
//! with every piece free is released, but for one spare of each kind kept
//! empty for the next buffers: made and let go every frame, they would
//! otherwise make and release a heap at the boundary, also while the card's
//! use is past the layer's target, where it stays on a small card. So
//! memory the reserved buffers give back is the card's again, but for one
//! heap. A heap's number stays its own while it lives (pieces name it); a released
//! one's number is taken by the next heap made. Releasing is safe once every
//! piece is free: a buffer's piece is given back when the host destroys the
//! buffer, and a [`Tiles`] only once no tile is mapped to it and no
//! submission may use it.
//!
//! **The lock.** `POOLS` protects the table of heaps and their free pieces.
//! The driver call that makes a heap is made with no lock held; the heap is
//! installed under the lock afterwards, its number looked for again there
//! ([`take`]). A heap is released after the lock is let go ([`put_back`]).

use std::collections::BTreeMap;
use std::ffi::c_void;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};

use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::DXGI_SAMPLE_DESC;
use windows::core::{GUID, HRESULT, IUnknown, Interface};

/// The largest buffer cut from a heap (larger ones are committed, as
/// before).
const MOST: u64 = 32 << 20;

/// A heap's size: 128 MiB, or what `BOGDY_HEAP_MB` names (32, 64 or 128;
/// never under [`MOST`]). A heap goes back to the card only once every
/// piece in it is free (module comment, "Heaps go back"), so a few pieces
/// left in each of several heaps keep whole heaps taken: on a card of
/// 8 GB whose memory is full, smaller heaps give more of it back (the
/// "free in the heaps" row of the panel, F9), for a few more heap
/// creations (a driver call each).
fn heap_size() -> u64 {
    static SIZE: std::sync::OnceLock<u64> = std::sync::OnceLock::new();
    *SIZE.get_or_init(|| {
        let asked = std::env::var("BOGDY_HEAP_MB").ok();
        let size = heap_size_of(asked.as_deref());
        if let Some(asked) = asked {
            tracing::info!(asked, mb = size >> 20, "heaps of placed buffers: their size (BOGDY_HEAP_MB: 32, 64 or 128)");
        }
        size
    })
}

/// The size of a heap for `BOGDY_HEAP_MB`'s value (`None`: unset): 32, 64
/// or 128 MiB; anything else, 128 MiB. Never under [`MOST`].
fn heap_size_of(asked: Option<&str>) -> u64 {
    let size = match asked.and_then(|v| v.trim().parse::<u64>().ok()) {
        Some(mb @ (32 | 64 | 128)) => mb << 20,
        _ => 128 << 20,
    };
    size.max(MOST)
}

/// The piece a buffer of `size` bytes takes (whole 64 KiB steps); `None`
/// where it is larger than [`MOST`] (the caller commits it).
fn piece_len(size: u64) -> Option<u64> {
    let len = size.max(1).next_multiple_of(STEP);
    (len <= MOST).then_some(len)
}
/// What a buffer is placed on (`D3D12_DEFAULT_RESOURCE_PLACEMENT_ALIGNMENT`).
const STEP: u64 = 64 << 10;

/// Where a buffer's memory is and how it is reached.
#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(usize)]
pub(crate) enum Kind {
    /// The card's memory; shaders may write it.
    Card = 0,
    /// Upload memory, mapped for writing.
    Upload = 1,
    /// Read-back memory.
    ReadBack = 2,
    /// System memory the CPU maps (write-back) and shaders read and write
    /// (`Host::shared_buffer`'s).
    Shared = 3,
}

impl Kind {
    /// Where its heaps lie, for `crate::hostmem`.
    fn place(self) -> crate::hostmem::Place {
        if self == Kind::Card { crate::hostmem::Place::Card } else { crate::hostmem::Place::Pc }
    }
}

struct Heap {
    heap: ID3D12Heap,
    free: Free,
    /// Since when every piece of it is free (`None`: a piece is taken). Read only
    /// with [`hold`] on.
    empty_since: Option<std::time::Instant>,
}

/// `BOGDY_HEAP_HOLD_S` (V1.5, default 60; `0` = as before): an extra empty heap of
/// the PC's memory (upload, read-back, shared) is released only once it has stayed
/// empty this many seconds (by [`put_back`] or [`trim_idle`]), the newest empty one
/// always kept; the card's heaps go as before. Streaming bursts made and dropped
/// 128 MiB upload heaps within a second, each a fresh zeroed commit of the PC's
/// memory (page faults, 250-386 ms frames). [larpcity/larp PR #3571, GPL-3.0]
fn hold() -> Option<std::time::Duration> {
    static HOLD: std::sync::OnceLock<Option<std::time::Duration>> = std::sync::OnceLock::new();
    *HOLD.get_or_init(|| hold_of(bogdy_core::switches::var("BOGDY_HEAP_HOLD_S").as_deref()))
}

fn hold_of(asked: Option<&str>) -> Option<std::time::Duration> {
    let secs = asked.and_then(|v| v.trim().parse::<u64>().ok()).unwrap_or(60).min(3600);
    (secs > 0).then(|| std::time::Duration::from_secs(secs))
}

/// `BOGDY_HEAP_MAKE_ONE` (V1.5, default on; `0` = as before): one heap of a kind
/// made at a time; a take short of room that waited for it looks again first, so
/// takes at once no longer make a 128 MiB heap each. `POOLS` is still not held
/// across the driver call. [larpcity/larp PR #3571, GPL-3.0]
fn make_one() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| crate::lean::on_off(bogdy_core::switches::var("BOGDY_HEAP_MAKE_ONE").as_deref(), true))
}

/// One making of a heap per kind ([`make_one`]). Order: `MAKING` before `POOLS`.
static MAKING: [Mutex<()>; 4] = [Mutex::new(()), Mutex::new(()), Mutex::new(()), Mutex::new(())];

/// `BOGDY_UPLOAD_ARENA_MB` (V1.5, 16 by default; 32 = as before): the upload
/// buffers the texture events and the pieces cut their memory from
/// (`texevents::ARENA`, `pieces::UPLOAD`). 16 MiB fits the holes the 16 MiB
/// staging arenas leave in a 128 MiB heap, where 32 MiB made a new heap.
/// [larpcity/larp PR #3571, GPL-3.0]
pub(crate) fn upload_arena() -> u64 {
    static SIZE: std::sync::OnceLock<u64> = std::sync::OnceLock::new();
    *SIZE.get_or_init(|| upload_arena_of(bogdy_core::switches::var("BOGDY_UPLOAD_ARENA_MB").as_deref()))
}

fn upload_arena_of(asked: Option<&str>) -> u64 {
    match asked.and_then(|v| v.trim().parse::<u64>().ok()) {
        Some(32) => 32 << 20,
        _ => 16 << 20,
    }
}

/// Of the empty heaps (number, since when empty), those to release at `now`: the
/// ones empty `hold` or longer, oldest first, never the newest empty one and at
/// most `room`.
fn expired(
    mut empty: Vec<(usize, std::time::Instant)>,
    now: std::time::Instant,
    hold: std::time::Duration,
    room: usize,
) -> Vec<usize> {
    if empty.len() <= 1 {
        return Vec::new();
    }
    empty.sort_by_key(|&(_, since)| since);
    let most = (empty.len() - 1).min(room);
    empty
        .into_iter()
        .take(most)
        .filter(|&(_, since)| now.saturating_duration_since(since) >= hold)
        .map(|(i, _)| i)
        .collect()
}

/// The heaps of `pool` (of kind number `kind`) to release under [`hold`], taken out of it.
fn take_expired(
    pool: &mut Pool,
    kind: usize,
    now: std::time::Instant,
    hold: std::time::Duration,
) -> Vec<Heap> {
    let empty: Vec<_> = pool
        .heaps
        .iter()
        .enumerate()
        .filter_map(|(i, h)| h.as_ref().filter(|h| h.empty()).and_then(|h| Some((i, h.empty_since?))))
        .collect();
    if empty.len() <= 1 {
        return Vec::new();
    }
    // `BOGDY_UPLOAD_PRERESERVE`: the floor of upload heaps that live is not released.
    let room = if kind == Kind::Upload as usize {
        pool.heaps.iter().flatten().count().saturating_sub(crate::perf_flags::upload_prereserve())
    } else {
        usize::MAX
    };
    expired(empty, now, hold, room).into_iter().filter_map(|i| pool.heaps[i].take()).collect()
}

/// Releases the PC memory heaps [`hold`] lets go though no piece came back: from
/// the host's sweep, about once a second; skipped while `POOLS` is busy.
pub(crate) fn trim_idle() {
    let Some(hold) = hold() else { return };
    let released = {
        let Ok(mut pools) = POOLS.try_lock() else { return };
        let now = std::time::Instant::now();
        let mut out = Vec::new();
        for (kind, pool) in pools.iter_mut().enumerate().skip(1) {
            out.extend(take_expired(pool, kind, now, hold));
        }
        out
    };
    for h in released {
        crate::hostmem::heap_of_pieces_gone(crate::hostmem::Place::Pc, heap_size());
        COUNT[3].fetch_add(1, Ordering::Relaxed);
        drop(h);
    }
}

impl Heap {
    fn empty(&self) -> bool {
        self.free.empty(heap_size())
    }
}

/// A heap's free pieces, apart from the heap (no device needed to test them).
struct Free {
    /// Offset to length, none touching another.
    pieces: BTreeMap<u64, u64>,
    /// Their bytes.
    bytes: u64,
}

impl Free {
    /// A new heap of `size` bytes whose first piece, `len` bytes at 0, is taken.
    fn first_taken(size: u64, len: u64) -> Free {
        let mut pieces = BTreeMap::new();
        if size > len {
            pieces.insert(len, size - len);
        }
        Free { pieces, bytes: size - len }
    }

    /// The first free piece at least `len` long: its offset and length.
    fn fit(&self, len: u64) -> Option<(u64, u64)> {
        self.pieces.iter().find(|&(_, &n)| n >= len).map(|(&at, &n)| (at, n))
    }

    /// `len` bytes taken from the front of the free piece of `n` at `at` ([`Free::fit`]'s).
    fn take(&mut self, at: u64, n: u64, len: u64) {
        self.pieces.remove(&at);
        if n > len {
            self.pieces.insert(at + len, n - len);
        }
        self.bytes -= len;
    }

    /// A piece free again: joined with the free pieces beside it.
    fn give_back(&mut self, mut at: u64, mut len: u64) {
        self.bytes += len;
        if let Some((&before, &n)) = self.pieces.range(..at).next_back()
            && before + n == at
        {
            self.pieces.remove(&before);
            at = before;
            len += n;
        }
        if let Some(&n) = self.pieces.get(&(at + len)) {
            self.pieces.remove(&(at + len));
            len += n;
        }
        self.pieces.insert(at, len);
    }

    /// Every piece of a heap of `size` bytes is free.
    fn empty(&self, size: u64) -> bool {
        self.bytes == size
    }
}

#[derive(Default)]
struct Pool {
    /// By number; `None`: released, the number free for the next heap made.
    heaps: Vec<Option<Heap>>,
    /// Said once: no more heaps of this kind can be made.
    refused: bool,
    /// `BOGDY_HEAP_RETRY`: refused for being out of memory, until then.
    cooling_until: Option<std::time::Instant>,
}
// SAFETY: D3D12 heaps are free-threaded.
unsafe impl Send for Pool {}

static POOLS: Mutex<[Pool; 4]> = Mutex::new([
    Pool { heaps: Vec::new(), refused: false, cooling_until: None },
    Pool { heaps: Vec::new(), refused: false, cooling_until: None },
    Pool { heaps: Vec::new(), refused: false, cooling_until: None },
    Pool { heaps: Vec::new(), refused: false, cooling_until: None },
]);

/// Buffers placed, buffers given back, pieces lost (a buffer that took no
/// private data), heaps released.
static COUNT: [AtomicU64; 4] = [const { AtomicU64::new(0) }; 4];

fn pools() -> std::sync::MutexGuard<'static, [Pool; 4]> {
    POOLS.lock().unwrap_or_else(|e| e.into_inner())
}

/// `BOGDY_HEAP_RETRY=1` (V2.1 test3, off by default; larpcity/larp #4620, f6c29944,
/// cjt42554-crypto): a heap that could not be made for lack of memory stops the kind's heaps only
/// for [`HEAP_RETRY_DELAY`], then one is tried again; any other refusal stays for good, as
/// before. Off: the first refusal of any kind is for good.
fn heap_retry() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| {
        let on = crate::lean::on_off(bogdy_core::switches::var("BOGDY_HEAP_RETRY").as_deref(), false);
        tracing::info!(on, "heaps: placed-buffer heaps tried again after an out-of-memory pause (BOGDY_HEAP_RETRY; larp #4620)");
        on
    })
}

/// Give memory pressure time to ease before another heap is asked for.
const HEAP_RETRY_DELAY: std::time::Duration = std::time::Duration::from_secs(1);

/// Whether `pool` makes no heap now: refused for good, or still cooling after an out of memory
/// (`BOGDY_HEAP_RETRY`); past the pause the next take tries again.
fn refused_now(kind: Kind, pool: &mut Pool) -> bool {
    if !pool.refused {
        return false;
    }
    match pool.cooling_until {
        Some(until) if std::time::Instant::now() >= until => {
            pool.refused = false;
            pool.cooling_until = None;
            tracing::info!(kind = kind as usize, "heaps for placed buffers: trying again after the pause (BOGDY_HEAP_RETRY)");
            false
        }
        _ => true,
    }
}

/// A heap of `kind` made: the driver call, counted and noted; `None` (and the kind committed from
/// then on) where the host refuses.
fn create(device: &ID3D12Device, kind: Kind) -> Option<ID3D12Heap> {
    let desc = D3D12_HEAP_DESC {
        SizeInBytes: heap_size(),
        Properties: match kind {
            Kind::Card => D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_DEFAULT, ..Default::default() },
            Kind::Upload => D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_UPLOAD, ..Default::default() },
            Kind::ReadBack => D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_READBACK, ..Default::default() },
            Kind::Shared => D3D12_HEAP_PROPERTIES {
                Type: D3D12_HEAP_TYPE_CUSTOM,
                CPUPageProperty: D3D12_CPU_PAGE_PROPERTY_WRITE_BACK,
                MemoryPoolPreference: D3D12_MEMORY_POOL_L0,
                ..Default::default()
            },
        },
        Alignment: 0,
        Flags: D3D12_HEAP_FLAG_ALLOW_ONLY_BUFFERS,
    };
    let mut heap: Option<ID3D12Heap> = None;
    // SAFETY: plain creation.
    let made = unsafe { device.CreateHeap(&desc, &mut heap) };
    let Some(heap) = made.as_ref().ok().and(heap) else {
        let mut pools = pools();
        let pool = &mut pools[kind as usize];
        // `BOGDY_HEAP_RETRY` (larp #4620): out of memory pauses this kind for a while only.
        if heap_retry() && made.as_ref().err().is_some_and(|e| e.code().0 == crate::object::E_OUTOFMEMORY) {
            if !pool.refused {
                tracing::warn!(
                    kind = kind as usize,
                    "out of memory making a heap for placed buffers: this kind is committed for {HEAP_RETRY_DELAY:?}, then tried again (BOGDY_HEAP_RETRY)"
                );
            }
            pool.refused = true;
            pool.cooling_until = Some(std::time::Instant::now() + HEAP_RETRY_DELAY);
            return None;
        }
        pool.cooling_until = None;
        if !pool.refused {
            pool.refused = true;
            tracing::warn!(kind = kind as usize, "no heap for placed buffers: buffers of this kind are committed from now on");
        }
        return None;
    };
    crate::made::at("heap of placed buffers", heap_size());
    crate::hostmem::heap_of_pieces(kind.place(), heap_size());
    crate::host::name(&heap, || "a heap of placed buffers".into());
    Some(heap)
}

/// A piece of `len` bytes cut from the fullest heap of `pool` with a free piece
/// that long (first fit within it): the heap, its number and the offset.
fn cut_fullest(pool: &mut Pool, len: u64) -> Option<(ID3D12Heap, usize, u64)> {
    let (_, i, at, n) = pool
        .heaps
        .iter()
        .enumerate()
        .filter_map(|(i, h)| {
            let h = h.as_ref()?;
            let (at, n) = h.free.fit(len)?;
            Some((h.free.bytes, i, at, n))
        })
        .min_by_key(|&(free, ..)| free)?;
    let h = pool.heaps[i].as_mut()?;
    h.free.take(at, n, len);
    h.empty_since = None;
    Some((h.heap.clone(), i, at))
}

/// A piece of `len` bytes of a heap of `kind`: the heap, its number and the
/// offset. Taken from the fullest heap with a free piece that long (module
/// comment, "Heaps go back"), first fit within it; a heap is made when none
/// has room.
///
/// `POOLS` protects the table only: the heap is made with no lock held, so
/// that a creation (a driver call of [`heap_size`]) never holds up the buffers the
/// host gives back ([`put_back`]) or another take that finds room. The made
/// heap is then installed under the lock, in a free number looked for again
/// (one may have been released meanwhile), with its first piece cut from it.
/// A heap is in `POOLS` only once installed, so nothing cuts from it or
/// releases it before. Two takes short of room at once make a heap each; one
/// that empties goes by the rule for empty heaps, as any other.
#[track_caller]
fn take(device: &ID3D12Device, kind: Kind, len: u64) -> Option<(ID3D12Heap, usize, u64)> {
    {
        let mut pools = pools();
        let pool = &mut pools[kind as usize];
        if let Some(found) = cut_fullest(pool, len) {
            reserve_ahead(device, kind, pool);
            return Some(found);
        }
        if refused_now(kind, pool) {
            return None;
        }
    }
    // `BOGDY_HEAP_MAKE_ONE`: one making per kind; a take that waited for another's looks again.
    let _making = make_one().then(|| MAKING[kind as usize].lock().unwrap_or_else(|e| e.into_inner()));
    if _making.is_some() {
        let mut pools = pools();
        let pool = &mut pools[kind as usize];
        if let Some(found) = cut_fullest(pool, len) {
            reserve_ahead(device, kind, pool);
            return Some(found);
        }
        if refused_now(kind, pool) {
            return None;
        }
    }
    let heap = create(device, kind)?;
    let made = Heap { heap: heap.clone(), free: Free::first_taken(heap_size(), len), empty_since: None };
    let mut pools = pools();
    let pool = &mut pools[kind as usize];
    let number = match pool.heaps.iter().position(Option::is_none) {
        Some(i) => {
            pool.heaps[i] = Some(made);
            i
        }
        None => {
            pool.heaps.push(Some(made));
            pool.heaps.len() - 1
        }
    };
    reserve_ahead(device, kind, pool);
    Some((heap, number, 0))
}

/// `BOGDY_UPLOAD_PRERESERVE`: makes the heaps of upload memory the flag asks for, empty, once, as the host
/// starts (in the thread that makes it, before any scene).
pub(crate) fn prereserve(device: &ID3D12Device) {
    for _ in 0..crate::perf_flags::upload_prereserve() {
        let Some(heap) = create(device, Kind::Upload) else { return };
        install(Heap { heap, free: Free::first_taken(heap_size(), 0), empty_since: Some(std::time::Instant::now()) });
    }
}

/// Puts a made, empty heap of upload memory in the pool, in the first free number.
fn install(made: Heap) {
    let mut pools = pools();
    put_in(&mut pools[Kind::Upload as usize], made);
}

fn put_in(pool: &mut Pool, made: Heap) {
    match pool.heaps.iter().position(Option::is_none) {
        Some(i) => pool.heaps[i] = Some(made),
        None => pool.heaps.push(Some(made)),
    }
}

/// At most this many heaps of upload memory (2 GiB of the PC's memory) are made ahead.
const AHEAD_MOST: usize = 16;

/// Set while a heap is being made ahead ([`reserve_ahead`]): one at a time.
static AHEAD_BUSY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// The thread of [`reserve_ahead`]: `make` makes the heap, and it is installed only if the pool is
/// still under [`AHEAD_MOST`] (a `take` short of room may have installed its own meanwhile), else
/// it is dropped (released). [`AHEAD_BUSY`] is let go on every way out, an unwind included, so a
/// failed make does not stop the next.
fn make_ahead(make: impl FnOnce() -> Option<ID3D12Heap>) {
    let _busy = ResetOnDrop(&AHEAD_BUSY);
    let Some(heap) = make() else { return };
    let mut pools = pools();
    let pool = &mut pools[Kind::Upload as usize];
    if pool.heaps.iter().flatten().count() >= AHEAD_MOST {
        // Released as `put_back` releases one: `create` counted it.
        crate::hostmem::heap_of_pieces_gone(crate::hostmem::Place::Pc, heap_size());
        COUNT[3].fetch_add(1, Ordering::Relaxed);
        return;
    }
    put_in(pool, Heap { heap, free: Free::first_taken(heap_size(), 0), empty_since: Some(std::time::Instant::now()) });
}

/// Clears a busy flag when dropped (the thread's end or an unwind).
pub(crate) struct ResetOnDrop(pub(crate) &'static std::sync::atomic::AtomicBool);

impl Drop for ResetOnDrop {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
    }
}

/// `BOGDY_UPLOAD_AHEAD`: where no other heap of upload memory has a piece of `MOST` bytes free, one
/// is made on a thread of its own and left empty, so the next buffer finds it (`take` would
/// make it, 16 to 74 ms, in the title's thread).
fn reserve_ahead(device: &ID3D12Device, kind: Kind, pool: &Pool) {
    // The caller holds the pools' lock, so the count and the flag are read together with any other
    // `reserve_ahead`; `make_ahead` checks the count again when it installs.
    if kind != Kind::Upload || !crate::perf_flags::upload_ahead() || pool.refused {
        return;
    }
    if pool.heaps.iter().flatten().any(|h| h.free.pieces.values().any(|&n| n >= MOST)) {
        return;
    }
    if pool.heaps.iter().flatten().count() >= AHEAD_MOST || AHEAD_BUSY.swap(true, Ordering::AcqRel) {
        return;
    }
    let device = device.clone();
    let spawned = std::thread::Builder::new()
        .name("bogdy-upload-heap".into())
        .spawn(move || make_ahead(|| create(&device, Kind::Upload)));
    if spawned.is_err() {
        AHEAD_BUSY.store(false, Ordering::Release);
    }
}

/// Gives a placed buffer's piece back ([`put_back`]), counted.
fn give(kind: usize, heap: usize, at: u64, len: u64) {
    put_back(kind, heap, at, len);
    COUNT[1].fetch_add(1, Ordering::Relaxed);
}

/// A piece free again: joined with the free pieces beside it. A heap it
/// leaves empty is released unless it is its kind's spare (module comment,
/// "Heaps go back"); with [`hold`], a heap of the PC's memory only once it
/// has stayed empty that long.
fn put_back(kind: usize, heap: usize, at: u64, len: u64) {
    let held = if kind == Kind::Card as usize { None } else { hold() };
    let released: Vec<Heap> = {
        let mut pools = pools();
        let pool = &mut pools[kind];
        let Some(Some(h)) = pool.heaps.get_mut(heap) else { return };
        h.free.give_back(at, len);
        if let Some(hold) = held {
            let now = std::time::Instant::now();
            if h.empty() {
                h.empty_since.get_or_insert(now);
                take_expired(pool, kind, now, hold)
            } else {
                Vec::new()
            }
        } else {
            let other_empty =
                || pool.heaps.iter().enumerate().any(|(i, h)| i != heap && h.as_ref().is_some_and(Heap::empty));
            // `BOGDY_UPLOAD_PRERESERVE`: the floor of upload heaps that live is not released.
            let floor = kind == Kind::Upload as usize
                && pool.heaps.iter().flatten().count() <= crate::perf_flags::upload_prereserve();
            if pool.heaps[heap].as_ref().is_some_and(Heap::empty) && other_empty() && !floor {
                pool.heaps[heap].take().into_iter().collect()
            } else {
                Vec::new()
            }
        }
    };
    // Dropped outside the lock: the host's release of the heap.
    for h in released {
        let place = if kind == Kind::Card as usize { crate::hostmem::Place::Card } else { crate::hostmem::Place::Pc };
        crate::hostmem::heap_of_pieces_gone(place, heap_size());
        COUNT[3].fetch_add(1, Ordering::Relaxed);
        drop(h);
    }
}

/// The piece a placed buffer lies in, given back when the host destroys the
/// buffer: private data of the buffer, a minimal COM object (its first
/// field the table of `IUnknown`'s three methods). Its bytes are counted in
/// `pool` (`crate::hostmem`) while it is taken.
#[repr(C)]
struct Piece {
    methods: &'static Methods,
    refs: AtomicU32,
    pool: crate::hostmem::Pool,
    kind: Kind,
    heap: usize,
    at: u64,
    len: u64,
}

#[repr(C)]
struct Methods {
    query: unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> HRESULT,
    add_ref: unsafe extern "system" fn(*mut c_void) -> u32,
    release: unsafe extern "system" fn(*mut c_void) -> u32,
}

static METHODS: Methods = Methods { query: Piece::query, add_ref: Piece::add_ref, release: Piece::release };

/// The key of a [`Piece`] in a buffer's private data.
const KEY: GUID = GUID::from_u128(0x8f3a_2c51_6d0b_4e7a_9c14_5b2e_71d8_a6f3);

impl Piece {
    unsafe extern "system" fn query(this: *mut c_void, iid: *const GUID, out: *mut *mut c_void) -> HRESULT {
        if out.is_null() {
            return windows::Win32::Foundation::E_POINTER;
        }
        // SAFETY: the caller's pointers; `this` is a live `Piece`.
        unsafe {
            if !iid.is_null() && *iid == IUnknown::IID {
                Piece::add_ref(this);
                *out = this;
                return windows::Win32::Foundation::S_OK;
            }
            *out = std::ptr::null_mut();
        }
        windows::Win32::Foundation::E_NOINTERFACE
    }

    unsafe extern "system" fn add_ref(this: *mut c_void) -> u32 {
        // SAFETY: a live `Piece`.
        unsafe { &*this.cast::<Piece>() }.refs.fetch_add(1, Ordering::Relaxed) + 1
    }

    unsafe extern "system" fn release(this: *mut c_void) -> u32 {
        // SAFETY: a live `Piece`.
        let left = unsafe { &*this.cast::<Piece>() }.refs.fetch_sub(1, Ordering::AcqRel) - 1;
        if left == 0 {
            // SAFETY: the last reference: made by `Box::into_raw` in `buffer`.
            let piece = unsafe { Box::from_raw(this.cast::<Piece>()) };
            crate::hostmem::piece_back(piece.pool, piece.kind.place(), piece.len);
            give(piece.kind as usize, piece.heap, piece.at, piece.len);
        }
        left
    }
}

/// A buffer of `size` bytes of `kind` for `pool`, placed in a heap of ours,
/// starting in `state` with `flags`; `None` where it is too large for one
/// or no heap can be made (the caller makes a committed one, as before).
/// Its bytes are not zeroed.
#[track_caller]
pub(crate) fn buffer(
    device: &ID3D12Device,
    kind: Kind,
    pool: crate::hostmem::Pool,
    size: u64,
    state: D3D12_RESOURCE_STATES,
    flags: D3D12_RESOURCE_FLAGS,
) -> Option<ID3D12Resource> {
    let len = piece_len(size)?;
    let (heap, number, at) = take(device, kind, len)?;
    let desc = D3D12_RESOURCE_DESC {
        Dimension: D3D12_RESOURCE_DIMENSION_BUFFER,
        Width: size.max(1),
        Height: 1,
        DepthOrArraySize: 1,
        MipLevels: 1,
        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
        Layout: D3D12_TEXTURE_LAYOUT_ROW_MAJOR,
        Flags: flags,
        ..Default::default()
    };
    let mut made: Option<ID3D12Resource> = None;
    // SAFETY: a heap of ours and a piece of it nothing else lies in.
    let placed = unsafe { device.CreatePlacedResource(&heap, at, &desc, state, None, &mut made) };
    let Some(buffer) = placed.as_ref().ok().and(made) else {
        give(kind as usize, number, at, len);
        static SAID: std::sync::Once = std::sync::Once::new();
        SAID.call_once(|| {
            tracing::warn!(
                error = ?placed.err(),
                size,
                kind = kind as usize,
                "a buffer could not be placed in a heap of ours: committed instead (said once)"
            );
        });
        return None;
    };
    let piece = Box::into_raw(Box::new(Piece {
        methods: &METHODS,
        refs: AtomicU32::new(1),
        pool,
        kind,
        heap: number,
        at,
        len,
    }));
    // SAFETY: a COM object of ours, its first field its method table; the
    // `IUnknown` made here owns the reference it was made with.
    let unknown = unsafe { IUnknown::from_raw(piece.cast()) };
    // SAFETY: a plain call on a live buffer; the host takes a reference of
    // its own, and releases it when it destroys the buffer.
    if unsafe { buffer.SetPrivateDataInterface(&KEY, &unknown) }.is_err() {
        // The piece is given back when `unknown` goes, right here: keep it
        // out of the heap instead, so that nothing else is placed in it
        // while this buffer lives.
        std::mem::forget(unknown);
        COUNT[2].fetch_add(1, Ordering::Relaxed);
    }
    // Counted while taken; a lost piece stays counted, as it stays taken.
    crate::hostmem::piece(pool, kind.place(), len);
    COUNT[0].fetch_add(1, Ordering::Relaxed);
    Some(buffer)
}

/// A piece of a heap of ours with no buffer placed in it: memory that tiles of a reserved
/// resource are mapped to (`crate::sparse`). Counted in its pool (`crate::hostmem`) while it is
/// held, and given back when it is dropped: its holder drops it only once no tile is mapped to
/// it and no submission that may use it is running, so a piece is never another buffer's while
/// the card may reach it through a mapping.
/// A piece that was one buffer's is another's only in a later submission: D3D12 needs no
/// aliasing barrier there ("the synchronization definition of ExecuteCommandLists is equivalent
/// to an aliasing barrier", `CreatePlacedResource`), and a buffer needs no initialization.
pub(crate) struct Tiles {
    heap: ID3D12Heap,
    number: usize,
    at: u64,
    len: u64,
    kind: Kind,
    pool: crate::hostmem::Pool,
}

// SAFETY: D3D12 heaps are free-threaded.
unsafe impl Send for Tiles {}
// SAFETY: as above.
unsafe impl Sync for Tiles {}

impl Tiles {
    /// The heap it lies in.
    pub(crate) fn heap(&self) -> &ID3D12Heap {
        &self.heap
    }

    /// Its offset in the heap, in bytes (on 64 KiB, a tile's size).
    pub(crate) fn at(&self) -> u64 {
        self.at
    }
}

impl Drop for Tiles {
    fn drop(&mut self) {
        crate::hostmem::piece_back(self.pool, self.kind.place(), self.len);
        put_back(self.kind as usize, self.number, self.at, self.len);
    }
}

/// A piece of `len` bytes (whole 64 KiB tiles, at most the largest piece a buffer is cut from)
/// of a heap of `kind` for `pool`, with no buffer in it; `None` where it is larger or no heap
/// has room and none can be made.
pub(crate) fn tiles(device: &ID3D12Device, kind: Kind, pool: crate::hostmem::Pool, len: u64) -> Option<Tiles> {
    if len == 0 || !len.is_multiple_of(STEP) || len > MOST {
        return None;
    }
    let (heap, number, at) = take(device, kind, len)?;
    crate::hostmem::piece(pool, kind.place(), len);
    Some(Tiles { heap, number, at, len, kind, pool })
}

/// For the line of `crate::made`: buffers placed and given back since the
/// start, pieces lost, heaps held, heaps released since the start.
pub(crate) fn counts() -> [u64; 5] {
    let heaps = pools().iter().map(|p| p.heaps.iter().flatten().count() as u64).sum();
    [
        COUNT[0].load(Ordering::Relaxed),
        COUNT[1].load(Ordering::Relaxed),
        COUNT[2].load(Ordering::Relaxed),
        heaps,
        COUNT[3].load(Ordering::Relaxed),
    ]
}

#[cfg(test)]
mod reset_on_drop_tests {
    use std::sync::atomic::Ordering;

    /// The production flag of `reserve_ahead` is let go when the make unwinds, and the next make
    /// can take it.
    #[test]
    fn cleared_on_unwind() {
        super::AHEAD_BUSY.store(true, Ordering::Release);
        let r = std::panic::catch_unwind(|| super::make_ahead(|| panic!("make failed")));
        assert!(r.is_err());
        assert!(!super::AHEAD_BUSY.load(Ordering::Acquire));
        // A make that returns nothing lets it go too.
        super::AHEAD_BUSY.store(true, Ordering::Release);
        super::make_ahead(|| None);
        assert!(!super::AHEAD_BUSY.load(Ordering::Acquire));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `BOGDY_HEAP_RETRY` (larp #4620): a refusal for lack of memory lasts until its pause ends;
    /// one with no pause is for good.
    #[test]
    fn should_try_again_only_after_an_out_of_memory_pause() {
        let mut pool = Pool::default();
        assert!(!refused_now(Kind::Card, &mut pool));
        pool.refused = true;
        assert!(refused_now(Kind::Card, &mut pool), "refused for good");
        pool.cooling_until = Some(std::time::Instant::now() + std::time::Duration::from_secs(60));
        assert!(refused_now(Kind::Card, &mut pool), "still cooling");
        pool.cooling_until = Some(std::time::Instant::now() - std::time::Duration::from_millis(1));
        assert!(!refused_now(Kind::Card, &mut pool), "the pause is over");
        assert!(!pool.refused && pool.cooling_until.is_none());
    }

    #[test]
    fn hold_is_60_s_by_default_and_0_turns_it_off() {
        use std::time::Duration;
        assert_eq!(hold_of(None), Some(Duration::from_secs(60)));
        assert_eq!(hold_of(Some("abc")), Some(Duration::from_secs(60)));
        assert_eq!(hold_of(Some(" 5 ")), Some(Duration::from_secs(5)));
        assert_eq!(hold_of(Some("0")), None);
        assert_eq!(hold_of(Some("99999")), Some(Duration::from_secs(3600)));
    }

    #[test]
    fn upload_arena_is_16_mib_unless_32_asked() {
        assert_eq!(upload_arena_of(None), 16 << 20);
        assert_eq!(upload_arena_of(Some("32")), 32 << 20);
        assert_eq!(upload_arena_of(Some("64")), 16 << 20);
        // Divides every heap size, so arenas fill the holes.
        for size in [32u64 << 20, 64 << 20, 128 << 20] {
            assert_eq!(size % upload_arena_of(None), 0);
        }
    }

    #[test]
    fn expired_keeps_the_newest_empty_heap_and_the_hold() {
        use std::time::{Duration, Instant};
        let hold = Duration::from_secs(60);
        let now = Instant::now() + Duration::from_secs(200);
        let ago = |s| now - Duration::from_secs(s);
        // One empty heap is the spare, however old.
        assert!(expired(vec![(1, ago(190))], now, hold, usize::MAX).is_empty());
        // Two fresh: both kept for the burst.
        assert!(expired(vec![(0, ago(15)), (1, ago(1))], now, hold, usize::MAX).is_empty());
        // The oldest expired goes, the newest stays.
        assert_eq!(expired(vec![(0, ago(1)), (2, ago(61))], now, hold, usize::MAX), vec![2]);
        // All expired: all but the newest, oldest first.
        assert_eq!(expired(vec![(0, ago(75)), (1, ago(60)), (2, ago(90))], now, hold, usize::MAX), vec![2, 0]);
        // The prereserve floor leaves room for one only.
        assert_eq!(expired(vec![(0, ago(75)), (1, ago(60)), (2, ago(90))], now, hold, 1), vec![2]);
        assert!(expired(vec![(0, ago(75)), (1, ago(60))], now, hold, 0).is_empty());
    }

    #[test]
    fn heap_size_takes_32_64_or_128_mib() {
        assert_eq!(heap_size_of(Some("32")), 32 << 20);
        assert_eq!(heap_size_of(Some("64")), 64 << 20);
        assert_eq!(heap_size_of(Some("128")), 128 << 20);
        assert_eq!(heap_size_of(Some(" 64 ")), 64 << 20);
    }

    #[test]
    fn heap_size_is_128_mib_unset_or_invalid() {
        let invalid = [Some(""), Some("abc"), Some("64MB"), Some("-64"), Some("0"), Some("16"), Some("256")];
        for asked in [None].into_iter().chain(invalid) {
            assert_eq!(heap_size_of(asked), 128 << 20, "BOGDY_HEAP_MB={asked:?}");
        }
    }

    #[test]
    fn the_largest_piece_fits_every_heap_size() {
        assert_eq!(piece_len(0), Some(STEP));
        assert_eq!(piece_len(MOST - 1), Some(MOST));
        assert_eq!(piece_len(MOST), Some(MOST));
        // Larger buffers are committed, not placed.
        assert_eq!(piece_len(MOST + 1), None);
        for asked in [None, Some("32"), Some("64"), Some("128")] {
            assert!(heap_size_of(asked) >= MOST, "BOGDY_HEAP_MB={asked:?}");
        }
    }

    /// 32 MiB is exactly [`MOST`]: the largest piece fills the whole heap,
    /// which leaves no free piece behind.
    #[test]
    fn a_32_mib_heap_is_empty_once_its_whole_piece_is_back() {
        let size = heap_size_of(Some("32"));
        assert_eq!(size, MOST);
        let mut free = Free::first_taken(size, MOST);
        assert!(free.pieces.is_empty());
        assert!(!free.empty(size));
        assert_eq!(free.fit(STEP), None);
        free.give_back(0, MOST);
        assert!(free.empty(size));
        assert_eq!(free.pieces.iter().collect::<Vec<_>>(), [(&0, &MOST)]);
    }

    #[test]
    fn a_32_mib_heap_is_empty_only_after_its_last_piece_is_back() {
        let size = heap_size_of(Some("32"));
        let mut free = Free::first_taken(size, STEP);
        let mut taken = vec![(0, STEP)];
        for len in [3 * STEP, 8 * STEP, 100 * STEP] {
            let (at, n) = free.fit(len).expect("room");
            free.take(at, n, len);
            taken.push((at, len));
        }
        // The rest of the heap, so that no byte is free.
        let (at, n) = free.fit(STEP).expect("room");
        free.take(at, n, n);
        taken.push((at, n));
        assert_eq!(free.bytes, 0);
        // Back out of order, the last one between two free pieces.
        for &i in &[0, 2, 4, 1] {
            let (at, len) = taken[i];
            free.give_back(at, len);
            assert!(!free.empty(size));
        }
        let (at, len) = taken[3];
        free.give_back(at, len);
        assert!(free.empty(size));
        assert_eq!(free.pieces.iter().collect::<Vec<_>>(), [(&0, &size)]);
    }
}
