//! Upload memory for bytes the CPU sends to buffers in the card's memory.
//! A user cuts a piece of `n` bytes, writes the bytes into it, and queues a
//! copy out of it; the submission that takes the copy marks the piece taken
//! by its number. Pieces are cut from arenas of [`ARENA`] bytes, and an arena
//! is cut from again once nothing waits in it and the highest submission
//! that took a piece of it has finished. A piece of more than
//! [`ARENA_PIECE_MOST`] bytes is an upload buffer of its own, which the
//! caller retires once its copy is on a queue.
//!
//! Each user keeps its own [`Staging`] behind its own lock (the buffer
//! objects' uploads, `crate::shadow`; the fed heap, `crate::heapfeed`): the
//! arenas are written only under it.
//!
//! The lock protects the arenas; the host's call that makes upload memory is
//! made with no lock held, since the submitting thread waits for the users'
//! locks. So [`Staging::cut`] never makes memory: where no arena has room
//! and none is free, or the piece is a buffer of its own, it says what is
//! wanted ([`Want`]). The user lets its lock go, has it made
//! ([`Want::make`]), takes the lock again and cuts the piece from what was
//! made ([`Staging::cut_with`]). An arena made by a thread that another
//! thread's arena overtook meanwhile is a spare. Idle spares of the buffer
//! objects' uploads go back after the load ([`Staging::trim`], port of larp
//! e1594294 #1256; `BOGDY_UPLOAD_TRIM=0` keeps every arena, as V1.5). The
//! fed heap's arenas are never trimmed.
//!
//! What the users keep for it: a piece's bytes are read and its copy queued
//! in one section of the user's lock, the cut included, so that a later
//! copy holds later bytes whichever threads make them.

use windows::Win32::Graphics::Direct3D12::ID3D12Resource;

use crate::host::host;

/// Bytes of an upload arena.
const ARENA: u64 = 16 << 20;
/// An upload of more than this gets a buffer of its own.
const ARENA_PIECE_MOST: u64 = 4 << 20;
/// A spare arena unused this long (ms) goes back ([`Staging::trim`]).
const IDLE_MS: u64 = 5_000;

/// `BOGDY_UPLOAD_TRIM=0`: idle upload arenas are kept for the whole run (V1.5).
pub(crate) fn upload_trim_on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| parse_upload_trim(std::env::var("BOGDY_UPLOAD_TRIM").ok().as_deref()))
}

fn parse_upload_trim(value: Option<&str>) -> bool {
    !value.is_some_and(|v| matches!(v.trim(), "0" | "off" | "false"))
}

/// A spare arena unused this long (ms) goes back when the trim is lazy
/// ([`upload_trim_lazy`]).
const LAZY_IDLE_MS: u64 = 30_000;
/// No arena goes back this long (ms) after one was added (lazy trim).
const LAZY_GROWN_HOLD_MS: u64 = 30_000;

/// `BOGDY_UPLOAD_TRIM_LAZY=0`: a spare arena idle 5 s goes back, as
/// V1.6-test2. Default on: idle 30 s, never within 30 s of an arena being
/// added, and one spare stays. In traffic that comes and goes the 5 s trim
/// gave back an arena between two busy stretches, and the next one made a
/// 16 MB upload buffer again (on the uploading thread, its pages touched
/// anew): make and release over and over.
pub(crate) fn upload_trim_lazy() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| parse_upload_trim(std::env::var("BOGDY_UPLOAD_TRIM_LAZY").ok().as_deref()))
}

/// Upload memory cut for one upload: the CPU writes the piece, and the
/// copy of the submission that takes it reads it.
pub(crate) struct Piece {
    pub(crate) buffer: ID3D12Resource,
    /// Where the piece begins in `buffer`.
    pub(crate) offset: u64,
    /// Where the CPU writes it (`buffer`'s mapping at `offset`).
    pub(crate) data: *mut u8,
    /// The arena it was cut from; none for a buffer of its own.
    pub(crate) arena: Option<usize>,
}

/// One arena of upload memory.
struct Arena {
    buffer: ID3D12Resource,
    data: *mut u8,
    /// Bytes cut since it was last (re)started.
    used: u64,
    usage: Usage,
}

#[derive(Default)]
struct Usage {
    /// Pieces cut and not yet taken by a submission.
    waiting: u32,
    /// The highest submission that took a piece of it: it is used again
    /// once that one has finished and nothing waits in it.
    sent_in: u64,
    /// When [`Staging::trim`] first saw it reusable (ms); none while in use.
    idle_since: Option<u64>,
}

impl Usage {
    fn reusable(&self, finished: u64) -> bool {
        self.waiting == 0 && self.sent_in <= finished
    }

    fn expired(&mut self, finished: u64, now: u64) -> bool {
        self.expired_after(finished, now, IDLE_MS)
    }

    fn expired_after(&mut self, finished: u64, now: u64, idle_ms: u64) -> bool {
        self.reusable(finished) && now.saturating_sub(*self.idle_since.get_or_insert(now)) >= idle_ms
    }
}

/// A user's arenas.
pub(crate) struct Staging {
    /// Indices stay put while queued pieces name them: a trimmed arena
    /// leaves a hole that the next arena made fills.
    arenas: Vec<Option<Arena>>,
    /// The arena pieces are cut from now.
    current: Option<usize>,
    /// The name its arenas are given on the host.
    name: &'static str,
    /// Told of every upload buffer made: whether an arena, and its bytes.
    made: fn(bool, u64),
    /// Arenas added so far; and as [`Staging::trim`] last saw that count,
    /// with when it last saw it grow (ms).
    grown: u64,
    grown_seen: (u64, u64),
    /// Bytes of each of its arenas ([`ARENA`] unless [`Staging::with_arena`]).
    arena: u64,
}

// SAFETY: the arenas' mappings are written only by the holder of the
// `Staging` (each user keeps it behind its own lock); D3D12 objects are
// free-threaded.
unsafe impl Send for Staging {}

impl Staging {
    /// No arenas yet. `name`: what its arenas are called on the host;
    /// `made`: told of each upload buffer made (whether an arena, bytes).
    pub(crate) const fn new(name: &'static str, made: fn(bool, u64)) -> Staging {
        Staging { arenas: Vec::new(), current: None, name, made, grown: 0, grown_seen: (0, 0), arena: ARENA }
    }

    /// The same, with arenas of `bytes` (at least [`ARENA_PIECE_MOST`], so a
    /// piece that is not a buffer of its own always fits one): the fed heap's
    /// per-thread queues (`BOGDY_FEED_QUEUES`, `crate::heapfeed`) keep many
    /// small ones instead of a few of [`ARENA`].
    pub(crate) const fn with_arena(mut self, bytes: u64) -> Staging {
        self.arena = if bytes < ARENA_PIECE_MOST { ARENA_PIECE_MOST } else { bytes };
        self
    }

    /// Upload memory for `len` bytes: from an arena, or a buffer of its own
    /// over [`ARENA_PIECE_MOST`]. Makes nothing: where that takes upload
    /// memory not yet made, what is wanted, which the caller makes with its
    /// lock let go and cuts from with [`Staging::cut_with`].
    pub(crate) fn cut(&mut self, len: u64) -> Result<Piece, Want> {
        let (name, made, arena) = (self.name, self.made, self.arena);
        let want = |own| Want { len, own, name, made, arena };
        if len > ARENA_PIECE_MOST {
            return Err(want(true));
        }
        let piece = len.max(1).next_multiple_of(16);
        if !self.has_room(piece) {
            let finished = crate::host::finished();
            let current = self.current;
            let free = self
                .arenas
                .iter()
                .enumerate()
                .position(|(i, a)| Some(i) != current && a.as_ref().is_some_and(|a| a.usage.reusable(finished)));
            let Some(i) = free else {
                return Err(want(false));
            };
            self.arenas[i].as_mut().expect("a free arena is there").used = 0;
            self.current = Some(i);
        }
        Ok(self.cut_current(piece))
    }

    /// Upload memory for `len` bytes from `made` (a [`Want`]'s, made with
    /// no lock held): a buffer of its own is the piece; an arena is added
    /// to the arenas, becomes the current one if that has no room for the
    /// piece, and the piece is cut from the current one. `Err(made)`, with
    /// nothing changed, where `made` cannot hold the piece (an arena for a
    /// piece over [`ARENA_PIECE_MOST`], a buffer of its own shorter than
    /// `len`): never for the `len` of the [`Want`] it was made for. The
    /// caller drops it with its lock let go.
    pub(crate) fn cut_with(&mut self, len: u64, made: Made) -> Result<Piece, Made> {
        if made.own {
            if made.len < len {
                return Err(made);
            }
            return Ok(Piece { buffer: made.buffer, offset: 0, data: made.data, arena: None });
        }
        if len > ARENA_PIECE_MOST {
            return Err(made);
        }
        let arena = Some(Arena { buffer: made.buffer, data: made.data, used: 0, usage: Usage::default() });
        let i = self.arenas.iter().position(Option::is_none).unwrap_or(self.arenas.len());
        if i == self.arenas.len() {
            self.arenas.push(arena);
        } else {
            self.arenas[i] = arena;
        }
        self.grown += 1;
        let piece = len.max(1).next_multiple_of(16);
        if !self.has_room(piece) {
            self.current = Some(i);
        }
        Ok(self.cut_current(piece))
    }

    /// [`Staging::cut_with`] of `made` where there is some and it holds the
    /// piece, else [`Staging::cut`]. What of `made` is not used stays in it,
    /// for the caller to drop with its lock let go.
    pub(crate) fn cut_from(&mut self, len: u64, made: &mut Option<Made>) -> Result<Piece, Want> {
        match made.take().map(|m| self.cut_with(len, m)) {
            Some(Ok(piece)) => Ok(piece),
            Some(Err(m)) => {
                *made = Some(m);
                self.cut(len)
            }
            None => self.cut(len),
        }
    }

    /// A piece of `piece` bytes (on 16) from the current arena, which has
    /// room for it.
    fn has_room(&self, piece: u64) -> bool {
        self.current
            .is_some_and(|i| self.arenas[i].as_ref().is_some_and(|a| a.used + piece <= self.arena))
    }

    fn cut_current(&mut self, piece: u64) -> Piece {
        let i = self.current.expect("an arena with room is current");
        let a = self.arenas[i].as_mut().expect("the current arena is there");
        let at = a.used;
        a.used += piece;
        a.usage.waiting += 1;
        a.usage.idle_since = None;
        // SAFETY: inside the arena's mapping (`ARENA` bytes).
        Piece { buffer: a.buffer.clone(), offset: at, data: unsafe { a.data.add(at as usize) }, arena: Some(i) }
    }

    /// A piece cut from arena `arena` (a [`Piece`]'s) is taken by
    /// submission `number`: the arena is used again once that one has
    /// finished. Nothing for a buffer of its own.
    pub(crate) fn taken(&mut self, arena: Option<usize>, number: u64) {
        if let Some(usage) = arena.and_then(|i| self.arenas[i].as_mut()).map(|a| &mut a.usage) {
            usage.waiting = usage.waiting.saturating_sub(1);
            usage.sent_in = usage.sent_in.max(number);
        }
    }

    /// Takes the spare arenas no upload has used for [`IDLE_MS`] (nothing
    /// waits in them and their last submission has finished); the current
    /// one stays for the next cut. The caller drops the returned buffers
    /// with its lock let go.
    pub(crate) fn trim(&mut self, finished: u64, now: u64) -> Vec<ID3D12Resource> {
        self.trim_with(finished, now, upload_trim_lazy())
    }

    /// [`Staging::trim`], lazily ([`upload_trim_lazy`]) or as V1.6-test2.
    fn trim_with(&mut self, finished: u64, now: u64, lazy: bool) -> Vec<ID3D12Resource> {
        let mut released = Vec::new();
        if !lazy {
            for (i, slot) in self.arenas.iter_mut().enumerate() {
                if Some(i) != self.current && slot.as_mut().is_some_and(|a| a.usage.expired(finished, now)) {
                    released.extend(slot.take().map(|a| a.buffer));
                }
            }
            return released;
        }
        if self.grown != self.grown_seen.0 {
            self.grown_seen = (self.grown, now);
        }
        // (Every spare's idle time is still noted, so one that stays idle
        // goes once the hold is over.)
        let held = held_after_growth(self.grown_seen, now);
        let mut spares = self.arenas.iter().enumerate().filter(|(i, a)| Some(*i) != self.current && a.is_some()).count();
        for (i, slot) in self.arenas.iter_mut().enumerate() {
            if Some(i) == self.current || slot.is_none() {
                continue;
            }
            let expired = slot.as_mut().is_some_and(|a| a.usage.expired_after(finished, now, LAZY_IDLE_MS));
            if expired && !held && spares > 1 {
                released.extend(slot.take().map(|a| a.buffer));
                spares -= 1;
            }
        }
        released
    }
}

/// Whether the lazy trim holds back: an arena was added (count `seen.0`,
/// first seen at `seen.1`) less than [`LAZY_GROWN_HOLD_MS`] ago.
fn held_after_growth(seen: (u64, u64), now: u64) -> bool {
    seen.0 != 0 && now.saturating_sub(seen.1) < LAZY_GROWN_HOLD_MS
}

/// Upload memory a [`Staging::cut`] wants made: an arena, or a buffer of
/// its own of `len` bytes.
pub(crate) struct Want {
    len: u64,
    own: bool,
    name: &'static str,
    made: fn(bool, u64),
    /// Bytes of an arena of the [`Staging`] that wants it.
    arena: u64,
}

impl Want {
    /// Makes it on the host, with no lock of the user's held (the host's
    /// call may wait). `None` if the host made no upload buffer.
    pub(crate) fn make(self) -> Option<Made> {
        let host = host()?;
        let bytes = if self.own { self.len } else { self.arena };
        let (buffer, data) = host.upload_buffer(crate::hostmem::Pool::Upload, bytes)?;
        if !self.own {
            let name = self.name;
            crate::host::name(&buffer, || name.into());
        }
        (self.made)(!self.own, bytes);
        Some(Made { buffer, data, own: self.own, len: bytes })
    }
}

/// Upload memory made for a [`Want`], for [`Staging::cut_with`].
pub(crate) struct Made {
    buffer: ID3D12Resource,
    data: *mut u8,
    own: bool,
    len: u64,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_expire_a_spare_only_after_its_pieces_its_submission_and_the_idle_time() {
        let mut usage = Usage { waiting: 1, sent_in: 12, idle_since: None };
        assert!(!usage.expired(12, 0));
        assert!(!usage.expired(12, IDLE_MS));
        usage.waiting = 0;
        usage.sent_in = 14;
        assert!(!usage.expired(13, 2 * IDLE_MS));
        let idle_since = 3 * IDLE_MS;
        assert!(!usage.expired(14, idle_since));
        assert!(!usage.expired(14, idle_since + IDLE_MS - 1));
        assert!(usage.expired(14, idle_since + IDLE_MS));
    }

    #[test]
    fn should_trim_lazily_after_thirty_idle_seconds_and_not_soon_after_growth() {
        let mut usage = Usage { waiting: 0, sent_in: 3, idle_since: None };
        assert!(!usage.expired_after(3, 1_000, LAZY_IDLE_MS));
        assert!(!usage.expired_after(3, 1_000 + IDLE_MS, LAZY_IDLE_MS));
        assert!(usage.expired_after(3, 1_000 + LAZY_IDLE_MS, LAZY_IDLE_MS));
        assert!(!held_after_growth((0, 0), 5));
        assert!(held_after_growth((2, 10_000), 10_000 + LAZY_GROWN_HOLD_MS - 1));
        assert!(!held_after_growth((2, 10_000), 10_000 + LAZY_GROWN_HOLD_MS));
        assert!(Staging::new("test", |_, _| {}).trim_with(0, 0, true).is_empty());
    }

    #[test]
    fn should_trim_uploads_unless_switched_off() {
        assert!(parse_upload_trim(None));
        assert!(parse_upload_trim(Some("1")));
        assert!(!parse_upload_trim(Some(" 0 ")));
        assert!(!parse_upload_trim(Some("off")));
    }
}
