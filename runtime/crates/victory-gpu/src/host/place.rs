//! The title's buffer copies, done on the card at their place in the list
//! (`VICTORY_COPIES_IN_PLACE`, on by default; `0`: all at submission, on the
//! CPU, as before).
//!
//! A buffer copy was done in title memory when its list was submitted, before
//! any draw of the submission ran, and the host copies refreshed after it.
//! That is another order than the list's: draws ahead of the copy read what
//! it put; of two copies to the same bytes with a draw behind each, both
//! draws read the second; a source that a dispatch of the same submission
//! writes first was read as it was before it; and a destination the
//! submissions in the air still read changed under them (where its host copy
//! has one side only, `crate::shadow::card_all`).
//!
//! Now the list copies, in the destination's host copy: out of the source's
//! host copy where shaders write that one, else out of upload memory of the
//! list that takes the source's bytes when the list is submitted (a source
//! shaders never wrote is the title's CPU's, or a copy's put there earlier in
//! the submission). What is written there is a shader's write from then on:
//! the bytes are declared, and what the card made of them is put into title
//! memory before the title is told of the submission.
//!
//! Title memory takes the copy at submission as well, as it did: fills of
//! upload memory, textures and host copies that lie over the same bytes read
//! it there. The reference of the destination's host copy takes the same
//! bytes ([`Shadow::placed_copy`]), so what the landing finds is what the card
//! made of them afterwards (a counter copied to zero and counted up; a source
//! that a shader wrote in between), and nothing is sent up over it. Where
//! flights in the air may write the source or the destination this is left to
//! the landing: what they wrote is not in title memory yet, and what they
//! will put there must not stand over this copy's bytes. If a step of the
//! submission reads the destination on the CPU, it waits for them instead
//! ([`Placed::waits`]).
//!
//! Copies to memory that has no host copy yet are done as before: nothing on
//! the card has read or written it. So are those of more than 8 MiB out of
//! memory shaders do not write (streaming).

use super::*;
use crate::shadow::Shadow;

pub(super) fn on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("VICTORY_COPIES_IN_PLACE").is_none_or(|v| v != "0"))
}

/// Whether copies at their place return the host copies they promote to
/// `COMMON` (`VICTORY_PLACE_BARRIERS`, on by default; `0`: as before). From
/// trustno1-coder/VIctory-NVIDIA #4589.
pub(super) fn barriers() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| flag_on(std::env::var("VICTORY_PLACE_BARRIERS").ok().as_deref()))
}

/// A switch that is on unless set to `0`.
fn flag_on(value: Option<&str>) -> bool {
    value.is_none_or(|v| v.trim() != "0")
}

/// The most bytes copied out of memory shaders do not write.
const MOST: usize = 8 << 20;

/// Since the last frame-rate line: copies at their place, their bytes, those
/// out of a host copy, texture copies out of one, and fills taken out of a
/// copy's source ([`Sources`]).
pub(super) static STATS: [std::sync::atomic::AtomicU64; 5] =
    [const { std::sync::atomic::AtomicU64::new(0) }; 5];

// From ReTerryDavis/ReVIctory 5e22f833: fills behind a copy of their list no
// longer wait for the flights.
/// Whether a fill of upload memory behind a copy at its place in the same
/// list, all of whose bytes that copy put, takes them from the copy's source
/// (`VICTORY_PLACED_THROUGH=1`; off by default: from where the copy puts
/// them, as before).
///
/// A list of the title's copies a block of constants into a buffer and draws
/// with it: the fill of the constants stands behind the copy, in one list.
/// The copy's destination is declared written by the card while any flight
/// that copied there is in the air, so the fill could not be done on the CPU,
/// nor on the card ahead of the lists; the submitting thread stood until
/// every flight had landed (ReVIctory: 1.4 times a second, 16 to 32 ms each).
///
/// Why they are the same bytes: the copy takes the source's bytes from title
/// memory at its place among the submission's steps, so a fill behind it
/// reads there what the copy's source held a moment before. The list's steps
/// run in order, and [`Sources`] forgets a copy as soon as a later step of
/// the list writes any of its source or destination in title memory (a
/// copy, another copy at its place, any step of ours that may write
/// anywhere). Copies out of a host copy shaders write are not kept (what the
/// card copies there is not title memory's). A source flights may write keeps
/// the fill waiting, or takes it to the card, as any fill of that memory.
pub(super) fn through() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| crate::switch::on("VICTORY_PLACED_THROUGH"))
}

fn meet(a: usize, n: usize, b: usize, m: usize) -> bool {
    a < b + m && b < a + n
}

/// A list's copies at their place (destination, source, bytes; the oldest
/// first) that nothing the list does in title memory since has touched.
#[derive(Default)]
pub(super) struct Sources(Vec<(usize, usize, usize)>);

impl Sources {
    /// The list writes title memory at `[at, at + len)`.
    pub(super) fn written(&mut self, at: usize, len: usize) {
        if !self.0.is_empty() {
            self.0
                .retain(|&(dst, src, n)| !meet(dst, n, at, len) && !meet(src, n, at, len));
        }
    }

    /// The list may write title memory anywhere.
    pub(super) fn gone(&mut self) {
        self.0.clear();
    }

    /// The list copies at its place.
    pub(super) fn copied(&mut self, dst: usize, src: usize, len: usize) {
        self.written(dst, len);
        // (What its source was copied from, if that was all a copy's: then
        // that stands for it.)
        let from = self.from(src, len).unwrap_or(src);
        if !meet(dst, len, src, len) && !meet(dst, len, from, len) {
            self.0.push((dst, from, len));
        }
    }

    /// Where `[src, src + len)` was copied from, if one copy put all of it.
    fn from(&self, src: usize, len: usize) -> Option<usize> {
        let &(dst, from, n) = self
            .0
            .iter()
            .rev()
            .find(|&&(dst, _, n)| meet(dst, n, src, len))?;
        (dst <= src && src + len <= dst + n).then(|| from + (src - dst))
    }

    /// Where a fill of `[src, src + len)` takes its bytes.
    pub(super) fn of(&self, src: usize, len: usize) -> usize {
        if self.0.is_empty() || len == 0 {
            return src;
        }
        match self.from(src, len) {
            Some(from) => {
                STATS[4].fetch_add(1, Ordering::Relaxed);
                from
            }
            None => src,
        }
    }
}

/// What the CPU does at submission for a copy at its place in a list.
pub(super) struct Placed {
    pub(super) dst: usize,
    pub(super) src: usize,
    pub(super) len: usize,
    /// The destination's host copy.
    pub(super) shadow: std::sync::Arc<Shadow>,
    /// Upload memory the list copies from, to be given the source's bytes.
    from: Option<usize>,
}

impl Placed {
    /// Whether flights that write `written` are waited for.
    pub(super) fn waits(&self, written: &[(usize, usize)]) -> Waits {
        let source = touches(written, self.src, self.src + self.len);
        if source && self.from.is_some() {
            return Waits::Yes;
        }
        match source || touches(written, self.dst, self.dst + self.len) {
            true => Waits::ForReaders,
            false => Waits::No,
        }
    }

    /// At submission, in the order of the steps: the list's upload memory
    /// takes the source's bytes and, if `free` (no flight in the air may write
    /// source or destination), title memory at the destination does. Gives
    /// the bytes if it took them.
    pub(super) fn prepare(&self, free: bool) -> Option<Vec<u8>> {
        if !free && self.from.is_none() {
            return None;
        }
        let mut bytes = vec![0u8; self.len];
        // (What is not there reads as zeros, as any copy's source.)
        copy_mapped(bytes.as_mut_ptr(), self.src as *const u8, self.len, false);
        if let Some(to) = self.from {
            // SAFETY: the list's own upload memory of that many bytes.
            unsafe { std::ptr::copy_nonoverlapping(bytes.as_ptr(), to as *mut u8, self.len) };
        }
        if !free {
            return None;
        }
        copy_mapped(self.dst as *mut u8, bytes.as_ptr(), self.len, true);
        crate::heap_twin::wrote_through(self.dst, self.len);
        crate::watch::wrote(self.dst, self.len);
        // Title memory that is not all there was left alone.
        let mut there = vec![0u8; self.len];
        (read_into(self.dst as *const u8, &mut there) && there == bytes).then_some(bytes)
    }
}

/// Whether a copy waits for flights before its submission is prepared: not;
/// yes, as it takes a source on the CPU that they may write; or only if
/// another step of the submission reads its destination on the CPU.
pub(super) enum Waits {
    No,
    ForReaders,
    Yes,
}

/// Whether a step of `runs` reads one of `ranges` on the CPU.
pub(super) fn read_by(runs: &[&HostList], mut ranges: Vec<(usize, usize)>) -> bool {
    join_ranges(&mut ranges, []);
    runs.iter().any(|list| {
        list.deferred().copies.iter().any(|step| match step {
            &Step::Copy(_, src, len) | &Step::Fill(_, src, len, _) => {
                touches(&ranges, src, src + len)
            }
            Step::Texture(staging) => {
                let (at, len) = staging.memory();
                touches(&ranges, at, at + len)
            }
            &Step::Plane((at, len), _) => touches(&ranges, at, at.saturating_add(len)),
            Step::Host(_, (from, to)) => touches(&ranges, *from, *to),
            Step::Placed(p) => p.from.is_some() && touches(&ranges, p.src, p.src + p.len),
            _ => false,
        })
    })
}

/// Everything recorded so far is done, and seen, before what follows.
///
/// # Safety
/// An open list.
pub(super) unsafe fn wait_for_all(host: &Host, list: &ID3D12GraphicsCommandList) {
    static ENHANCED: OnceLock<bool> = OnceLock::new();
    let enhanced = *ENHANCED.get_or_init(|| {
        let mut o = D3D12_FEATURE_DATA_D3D12_OPTIONS12::default();
        // SAFETY: a feature structure of its size.
        let known = unsafe {
            host.device.CheckFeatureSupport(
                D3D12_FEATURE_D3D12_OPTIONS12,
                (&raw mut o).cast(),
                size_of::<D3D12_FEATURE_DATA_D3D12_OPTIONS12>() as u32,
            )
        };
        known.is_ok() && o.EnhancedBarriersSupported.as_bool()
    });
    // SAFETY: the caller's.
    unsafe {
        if enhanced && let Ok(list) = list.cast::<ID3D12GraphicsCommandList7>() {
            let all = [D3D12_GLOBAL_BARRIER {
                SyncBefore: D3D12_BARRIER_SYNC_ALL,
                SyncAfter: D3D12_BARRIER_SYNC_ALL,
                AccessBefore: D3D12_BARRIER_ACCESS_COMMON,
                AccessAfter: D3D12_BARRIER_ACCESS_COMMON,
            }];
            list.Barrier(&[D3D12_BARRIER_GROUP {
                Type: D3D12_BARRIER_TYPE_GLOBAL,
                NumBarriers: 1,
                Anonymous: D3D12_BARRIER_GROUP_0 {
                    pGlobalBarriers: all.as_ptr(),
                },
            }]);
            return;
        }
        let alias = D3D12_RESOURCE_BARRIER {
            Type: D3D12_RESOURCE_BARRIER_TYPE_ALIASING,
            Flags: D3D12_RESOURCE_BARRIER_FLAG_NONE,
            Anonymous: D3D12_RESOURCE_BARRIER_0 {
                Aliasing: std::mem::ManuallyDrop::new(D3D12_RESOURCE_ALIASING_BARRIER {
                    pResourceBefore: std::mem::ManuallyDrop::new(None),
                    pResourceAfter: std::mem::ManuallyDrop::new(None),
                }),
            },
        };
        let uav = D3D12_RESOURCE_BARRIER {
            Type: D3D12_RESOURCE_BARRIER_TYPE_UAV,
            Flags: D3D12_RESOURCE_BARRIER_FLAG_NONE,
            Anonymous: D3D12_RESOURCE_BARRIER_0 {
                UAV: std::mem::ManuallyDrop::new(D3D12_RESOURCE_UAV_BARRIER {
                    pResource: std::mem::ManuallyDrop::new(None),
                }),
            },
        };
        list.ResourceBarrier(&[alias, uav]);
    }
}

/// The host copy of `[src, src + len)` if shaders write it: what it holds at
/// a place in a list is not what title memory holds at submission.
fn shaders_own(src: usize, len: usize) -> Option<std::sync::Arc<Shadow>> {
    crate::shadow::peek(src as u64, len as u64).filter(|s| s.written() && !s.in_place())
}

impl HostList {
    /// Copies `len` bytes of title memory at `src` to `dst`, at this place of
    /// the list (see the file). `false` if it is to be done at submission.
    pub(crate) fn place_copy(&self, dst: usize, src: usize, len: usize) -> bool {
        if !on() {
            return false;
        }
        let Some(host) = host() else {
            return false;
        };
        let Some(to) = crate::shadow::peek(dst as u64, len as u64).filter(|s| !s.in_place()) else {
            return false;
        };
        let own = shaders_own(src, len);
        let scratch = match &own {
            Some(_) => None,
            None if len <= MOST => match self.scratch_at(len as u64) {
                Some(scratch) => Some(scratch),
                None => return false,
            },
            None => return false,
        };
        let at = to.offset(dst as u64);
        // What the title's CPU wrote around and under it so far goes first.
        to.refresh(self, dst as u64, len as u64);
        // SAFETY (both): an open list; live buffers (the list holds the
        // copies and its scratch memory), ranges inside them.
        unsafe { wait_for_all(host, &self.list) };
        match (&own, &scratch) {
            (Some(from), _) => {
                from.refresh(self, src as u64, len as u64);
                let offset = from.offset(src as u64);
                if from.buffer.as_raw() == to.buffer.as_raw() {
                    let Some(between) = self.between(host, len as u64) else {
                        return false;
                    };
                    unsafe {
                        self.list
                            .CopyBufferRegion(&between, 0, &from.buffer, offset, len as u64);
                        let mut mid = vec![transition(
                            &between,
                            D3D12_RESOURCE_STATE_COPY_DEST,
                            D3D12_RESOURCE_STATE_COPY_SOURCE,
                        )];
                        // From trustno1-coder/VIctory-NVIDIA #4589 (4bcfd16a):
                        // the shared buffer was just read as a copy's source;
                        // it is written next (`VICTORY_PLACE_BARRIERS`).
                        if barriers() {
                            mid.push(transition(
                                &to.buffer,
                                D3D12_RESOURCE_STATE_COPY_SOURCE,
                                D3D12_RESOURCE_STATE_COPY_DEST,
                            ));
                        }
                        self.list.ResourceBarrier(&mid);
                        wait_for_all(host, &self.list);
                        self.list
                            .CopyBufferRegion(&to.buffer, at, &between, 0, len as u64);
                    }
                } else {
                    unsafe {
                        self.list
                            .CopyBufferRegion(&to.buffer, at, &from.buffer, offset, len as u64)
                    };
                }
                STATS[2].fetch_add(1, Ordering::Relaxed);
            }
            (None, Some((from, offset, _))) => unsafe {
                self.list
                    .CopyBufferRegion(&to.buffer, at, from, *offset, len as u64);
            },
            (None, None) => return false,
        }
        // From trustno1-coder/VIctory-NVIDIA #4589 (4bcfd16a): the host copies
        // `CopyBufferRegion` promoted go back to `COMMON`, so later copies out
        // of them and shaders of the same submission do not find them left
        // in `COPY_DEST` / `COPY_SOURCE` (D3D12 debug layer message 538).
        if barriers() {
            let mut back = vec![transition(
                &to.buffer,
                D3D12_RESOURCE_STATE_COPY_DEST,
                D3D12_RESOURCE_STATE_COMMON,
            )];
            if let Some(from) = &own
                && from.buffer.as_raw() != to.buffer.as_raw()
            {
                back.push(transition(
                    &from.buffer,
                    D3D12_RESOURCE_STATE_COPY_SOURCE,
                    D3D12_RESOURCE_STATE_COMMON,
                ));
            }
            // SAFETY: an open list; live buffers.
            unsafe { self.list.ResourceBarrier(&back) };
        }
        unsafe { wait_for_all(host, &self.list) };
        STATS[0].fetch_add(1, Ordering::Relaxed);
        STATS[1].fetch_add(len as u64, Ordering::Relaxed);
        to.gpu_writes(self, dst as u64, len as u64);
        let mut deferred = self.deferred();
        let of_title = scratch.is_some();
        deferred.copies.push(Step::Placed(Placed {
            dst,
            src,
            len,
            shadow: to,
            from: scratch.map(|s| s.2 as usize),
        }));
        // (`VICTORY_PLACED_THROUGH`) Out of a host copy shaders write, what
        // the card copies is not title memory's: not kept.
        if of_title && through() {
            deferred.placed.copied(dst, src, len);
        } else {
            deferred.placed.written(dst, len);
        }
        deferred.title_written();
        self.changed_something();
        true
    }

    /// For a copy of `[src, src + len)` into a texture: a buffer (readable by
    /// copies) that holds what shaders wrote there, at this place of the list.
    /// `None` where shaders do not write it.
    pub(crate) fn place_source(&self, src: usize, len: usize) -> Option<ID3D12Resource> {
        if !on() {
            return None;
        }
        let host = host()?;
        let from = shaders_own(src, len)?;
        let between = self.between(host, len as u64)?;
        from.refresh(self, src as u64, len as u64);
        STATS[3].fetch_add(1, Ordering::Relaxed);
        // SAFETY: an open list; live buffers, ranges inside them.
        unsafe {
            wait_for_all(host, &self.list);
            self.list.CopyBufferRegion(
                &between,
                0,
                &from.buffer,
                from.offset(src as u64),
                len as u64,
            );
            let mut after = vec![transition(
                &between,
                D3D12_RESOURCE_STATE_COPY_DEST,
                D3D12_RESOURCE_STATE_COPY_SOURCE,
            )];
            // From trustno1-coder/VIctory-NVIDIA #4589 (4bcfd16a): the host
            // copy read here goes back to `COMMON`.
            if barriers() {
                after.push(transition(
                    &from.buffer,
                    D3D12_RESOURCE_STATE_COPY_SOURCE,
                    D3D12_RESOURCE_STATE_COMMON,
                ));
            }
            self.list.ResourceBarrier(&after);
            wait_for_all(host, &self.list);
        }
        Some(between)
    }

    /// A buffer on the card for this recording alone.
    fn between(&self, host: &Host, len: u64) -> Option<ID3D12Resource> {
        let buffer = host.uav_buffer(len.next_multiple_of(1 << 16))?;
        name(&buffer, || "bytes between copies".into());
        self.keep(&buffer);
        Some(buffer)
    }
}

#[cfg(test)]
mod tests {
    use super::{Sources, flag_on, meet};

    #[test]
    fn place_barriers_are_on_unless_zero() {
        assert!(flag_on(None));
        assert!(flag_on(Some("1")));
        assert!(!flag_on(Some("0")));
        assert!(!flag_on(Some(" 0 ")));
    }

    /// Copies at their place, copies on the CPU and fills in random order
    /// over a small memory: what a fill takes is what stands where it asks.
    /// `told`: whether the copies' list is told of what is written. How many
    /// fills took a copy's source, and how many of them wrong. (From
    /// ReTerryDavis/ReVIctory 5e22f833.)
    fn fills_and_copies(told: bool) -> (usize, usize) {
        let mut seed = 0x1234_5678_9abc_def1u64;
        let mut next = move |n: usize| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed >> 11) as usize % n
        };
        let (mut taken, mut wrong) = (0, 0);
        for _ in 0..2000 {
            let mut memory: Vec<u32> = (0..256).map(|i| i as u32).collect();
            let mut sources = Sources::default();
            for _ in 0..12 {
                let n = 1 + next(24);
                let (a, b) = (next(256 - n), next(256 - n));
                match next(4) {
                    0 | 1 if !meet(a, n, b, n) => {
                        memory.copy_within(b..b + n, a);
                        sources.copied(a, b, n);
                    }
                    2 => {
                        (a..a + n).for_each(|k| memory[k] = 1000 + next(1000) as u32);
                        if told {
                            sources.written(a, n);
                        }
                    }
                    _ => {
                        if let Some(from) = sources.from(a, n) {
                            taken += 1;
                            wrong += usize::from(memory[from..from + n] != memory[a..a + n]);
                        }
                    }
                }
            }
        }
        (taken, wrong)
    }

    #[test]
    fn a_fill_out_of_a_copys_source_has_the_copys_bytes() {
        let (taken, wrong) = fills_and_copies(true);
        assert!(taken > 100, "{taken}");
        assert_eq!(wrong, 0);
        // The control: not told of what is written, it goes wrong.
        assert!(fills_and_copies(false).1 > 10);
    }

    #[test]
    fn only_a_fill_of_one_copys_bytes_goes_through_it() {
        let mut s = Sources::default();
        assert_eq!(s.from(0x1000, 0x10), None);
        s.copied(0x1000, 0x8000, 0x100);
        assert_eq!(s.from(0x1000, 0x100), Some(0x8000));
        assert_eq!(s.from(0x1010, 0x20), Some(0x8010));
        assert_eq!(s.from(0x10f0, 0x20), None, "half of it");
        assert_eq!(s.from(0x0ff0, 0x20), None);
        // Two copies side by side: a fill over both is neither's.
        s.copied(0x1100, 0x9000, 0x100);
        assert_eq!(s.from(0x10f0, 0x20), None);
        // A copy of a copy: the first one's source.
        s.copied(0x2000, 0x1020, 0x10);
        assert_eq!(s.from(0x2000, 0x10), Some(0x8020));
        // The source of it written: only what was copied before is known.
        s.written(0x8020, 4);
        assert_eq!((s.from(0x1000, 0x10), s.from(0x2000, 0x10)), (None, None));
        assert_eq!(s.from(0x1100, 0x10), Some(0x9000));
        s.gone();
        assert_eq!(s.from(0x1100, 0x10), None);
        // Onto itself: not kept.
        s.copied(0x3000, 0x3080, 0x100);
        assert_eq!(s.from(0x3000, 0x10), None);
    }

    /// What copies with two sides cost to make (ignored: a measurement for
    /// `VICTORY_CARD_ALL`): buffers of 64 KiB on the card and in the PC's
    /// memory.
    #[test]
    #[ignore]
    fn small_buffers_cost() {
        let Some(host) = super::host() else {
            return;
        };
        const N: usize = 1000;
        let used = || host.video_memory().map_or(0, |m| m[1] >> 20);
        let before = used();
        let t = std::time::Instant::now();
        let card: Vec<_> = (0..N).map(|_| host.uav_buffer(1 << 16)).collect();
        let card_us = t.elapsed().as_micros() as f64 / N as f64;
        let after = used();
        let t = std::time::Instant::now();
        let pc: Vec<_> = (0..N).map(|_| host.shared_buffer(1 << 16)).collect();
        let pc_us = t.elapsed().as_micros() as f64 / N as f64;
        println!(
            "{N} buffers of 64 KiB: on the card {card_us:.0} us each, {} MB of its memory; in the PC's memory {pc_us:.0} us each",
            after.saturating_sub(before)
        );
        drop((card, pc));
    }
}
