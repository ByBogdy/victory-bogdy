//! Pieces of card copies fetched ahead, behind the flights that write them
//! (`VICTORY_READBACK_DIRECT=1`; off by default, and then nothing here runs).
//!
//! With the relay on the copy queue (`relay_copy`), what a flight's shaders
//! wrote to copies in the card's memory comes down in two round trips, one
//! after the other, on the thread that lands flights: it waits for the card
//! to run the flight (the host's fence), reads the compare's flags, records a
//! list of copies of the flagged pieces, sends it to the copy queue and waits
//! for that (`RelayFetch`). The second round trip is the one the frame line
//! calls "copying back": in the runs of 2026-12-04 some 10 of them a frame,
//! 0.7-0.9 ms each, 7-12 ms a frame in all, for ~0.8 MB each; the copy
//! itself is a few dozen microseconds of the bus, the rest is the queue's
//! way there and back (submission, the engine starting, the fence, the
//! event, the thread waking).
//!
//! With the switch, the second round trip starts on the card, not on the
//! CPU. As soon as the thread that lands flights sees a flight in the line
//! that the card has not run yet, it sends a list to a queue of its own that
//! first waits on the card for the flight's fence value (a wait between
//! queues: no CPU in it) and then copies every piece the flight's compare
//! may flag (all pieces of its declared, not picked ranges; the flags are
//! not known yet) into memory of the PC (`Host::shared_buffer_now`: write-
//! back, so reading it is fast), and signals a fence of its own. When the
//! flight lands, the pieces it needs are already down, or nearly: the
//! landing takes them from there, by the same flags, the same merge
//! (`Shadow::land_card`, `Shadow::card_merge_relay`) and the same order.
//!
//! What it changes and what it does not:
//! - The bytes: what comes down of a piece is what the card held right after
//!   its flight ran (as before, a later flight may be at it meanwhile on the
//!   drawing queue; the fetch it replaces had the same race, later). A piece
//!   several flights of a landing may write comes from the last of them that
//!   declared it, whose copy ran after the others; the flights after that
//!   one did not declare it, so did not write it. Title bytes sent up after
//!   the flight ran are left out of the merge as before: each piece's merge
//!   is told the sends its own flight ran behind (`CardPlan::sent_as`),
//!   which the copy ran behind too.
//! - A landing takes the pieces from the prefetches only if every flight in
//!   it that may write a copy in the card's memory has one, and every byte
//!   to land is in one; else that landing fetches as before (a flight whose
//!   pieces are more than `VICTORY_READBACK_DIRECT_MB`, 32 by default, has
//!   none, nor one the card had run already when it was seen).
//! - More bytes cross the bus (every piece that may be flagged, not only the
//!   flagged ones: some 3-5 times as many), beside the drawing, on a card
//!   that is busy 2-7 ms of a 60-80 ms frame. The CPU's work is one list of
//!   copies per flight instead of one per landing.
//! - No shader, root signature or pipeline changes: copies and fences only.
//! - Not with `VICTORY_FETCH_CHECK=1` (its check hashes a fetch of whole
//!   pieces made at landing) nor without the copy queue (`VICTORY_RELAY_COPY=0`,
//!   whose fetch is ordered on the drawing queue): the switch is then off.
//!
//! `VICTORY_READBACK_DIRECT=2`: the same on a compute queue instead of a copy
//! queue (the card's compute engine, beside the drawing, rather than its
//! copy engine, which texture uploads use too).
//!
//! Prior art: none of the forks looked at (ReVIctory `249f2aa`, VIctory-lap,
//! beta21 survey) fetches ahead; ReVIctory's `RelayFetch` is the same two-trip
//! fetch as ours. The idea of letting the GPU wait across queues instead of
//! the CPU is the ordinary D3D12 one (`ID3D12CommandQueue::Wait`). Our own
//! code.

use std::collections::VecDeque;
use std::sync::Arc;
use std::sync::atomic::AtomicU64;

use super::*;

/// See the file: `VICTORY_READBACK_DIRECT=1` (copy queue) or `=2` (compute
/// queue); off unless the relay fetches on the copy queue and the fetch
/// check is off.
///
/// Diagnostics: it may also go on and off while the title runs
/// (`VICTORY_AB=<seconds>,VICTORY_READBACK_DIRECT`, `crate::ab`). That is
/// safe at any moment, not only at a present: the switch is read by the
/// thread that lands flights alone, once when it looks at the line (fetch
/// ahead or not) and once per landing (take the pieces from the fetches ahead
/// or fetch as before); a landing with a flight that has no fetch ahead
/// fetches as before, and fetches ahead sent while it was on are let go as
/// their flights land, whatever it is then.
pub(super) fn on() -> bool {
    #[cfg(feature = "diagnostics")]
    if let Some(on) = crate::ab::pick("VICTORY_READBACK_DIRECT") {
        return on && allowed();
    }
    mode() != 0
}

/// Whether the rest of the relay lets it run (see [`mode`]).
fn allowed() -> bool {
    static ALLOWED: OnceLock<bool> = OnceLock::new();
    *ALLOWED.get_or_init(|| {
        if !relay_copy() {
            tracing::warn!(
                "VICTORY_READBACK_DIRECT is off: it needs the relay's fetch on the copy queue (VICTORY_RELAY_COPY=0 is set)"
            );
            return false;
        }
        if torn::on() {
            tracing::warn!("VICTORY_READBACK_DIRECT is off: VICTORY_FETCH_CHECK=1 checks fetches made at landing");
            return false;
        }
        true
    })
}

/// The queue fetches ahead go to: a compute one with `VICTORY_READBACK_DIRECT=2`.
fn compute_queue() -> bool {
    std::env::var("VICTORY_READBACK_DIRECT").is_ok_and(|v| v.trim() == "2")
}

/// 0 off, 1 copy queue, 2 compute queue, by the variable.
fn mode() -> u8 {
    static MODE: OnceLock<u8> = OnceLock::new();
    *MODE.get_or_init(|| {
        let asked = match std::env::var("VICTORY_READBACK_DIRECT")
            .ok()
            .as_deref()
            .map(str::trim)
        {
            Some("1") => 1,
            Some("2") => 2,
            _ => 0,
        };
        if asked == 0 {
            return 0;
        }
        if !allowed() {
            return 0;
        }
        tracing::info!(
            queue = if asked == 2 { "compute" } else { "copy" },
            most_mb = most() >> 20,
            "VICTORY_READBACK_DIRECT: pieces of card copies fetched ahead, behind their flights"
        );
        asked
    })
}

/// The most bytes fetched ahead for one flight (`VICTORY_READBACK_DIRECT_MB`,
/// 32 by default): a flight that may write more lands as before.
fn most() -> u64 {
    static MOST: OnceLock<u64> = OnceLock::new();
    *MOST.get_or_init(|| {
        std::env::var("VICTORY_READBACK_DIRECT_MB")
            .ok()
            .and_then(|v| v.trim().parse::<u64>().ok())
            .unwrap_or(32)
            .clamp(1, 1024)
            << 20
    })
}

/// The most bytes of PC memory kept for fetches ahead: past it, a flight
/// lands as before.
const POOL_MOST: u64 = 256 << 20;

/// Buffers are made in steps of this.
const STEP: u64 = 4 << 20;

/// Since the last frame-rate line: flights fetched ahead, their bytes,
/// landings that took their pieces from them and those that fetched as
/// before, flights not fetched ahead (too big, no memory, run already),
/// microseconds the landings waited for fetches ahead.
pub(super) static STATS: [AtomicU64; 6] = [const { AtomicU64::new(0) }; 6];

/// For the frame-rate line, with the switch.
pub(super) fn log(frames: f64) {
    if !on() && STATS[0].load(Ordering::Relaxed) == 0 {
        return;
    }
    let s: Vec<f64> = STATS
        .iter()
        .map(|s| s.swap(0, Ordering::Relaxed) as f64 / frames)
        .collect();
    tracing::info!(
        "fetched ahead per frame (VICTORY_READBACK_DIRECT): {:.1} flights, {:.1} MB; {:.1} landings took their pieces from them, \
         {:.1} fetched as before; {:.1} flights not fetched ahead; {:.2} ms waiting for them",
        s[0],
        s[1] / (1 << 20) as f64,
        s[2],
        s[3],
        s[4],
        s[5] / 1000.0,
    );
}

/// Bytes `[lo, hi)` of a copy (by its address), fetched ahead to offset
/// `at` of the buffer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Run {
    pub(super) copy: usize,
    pub(super) lo: usize,
    pub(super) hi: usize,
    pub(super) at: u64,
}

/// `spans` (copy, from, to) as runs to fetch: by copy and offset, those that
/// overlap or touch joined, placed one after the other. With their bytes.
pub(super) fn runs_of(mut spans: Vec<(usize, usize, usize)>) -> (Vec<Run>, u64) {
    spans.retain(|s| s.1 < s.2);
    spans.sort_unstable();
    let mut runs: Vec<Run> = Vec::new();
    for (copy, lo, hi) in spans {
        match runs.last_mut() {
            Some(r) if r.copy == copy && lo <= r.hi => r.hi = r.hi.max(hi),
            _ => runs.push(Run {
                copy,
                lo,
                hi,
                at: 0,
            }),
        }
    }
    let mut total = 0;
    for r in &mut runs {
        r.at = total;
        total += (r.hi - r.lo) as u64;
    }
    (runs, total)
}

/// Where bytes `[lo, hi)` of `copy` come from: `sources` are the runs of
/// fetches ahead, the last flight's first; each byte from the first source
/// that holds it. Parts (from, to, source, offset in its buffer) by offset;
/// `None` if a byte is in none.
pub(super) fn resolve(
    copy: usize,
    lo: usize,
    hi: usize,
    sources: &[&[Run]],
) -> Option<Vec<(usize, usize, usize, u64)>> {
    let mut open: Vec<(usize, usize)> = if lo < hi { vec![(lo, hi)] } else { Vec::new() };
    let mut out = Vec::new();
    for (s, runs) in sources.iter().enumerate() {
        if open.is_empty() {
            break;
        }
        let mut still = Vec::new();
        for (a, b) in open {
            let mut at = a;
            // Runs are by (copy, lo) and do not overlap: by (copy, hi) too.
            let first = runs.partition_point(|r| (r.copy, r.hi) <= (copy, a));
            for r in runs[first..]
                .iter()
                .take_while(|r| r.copy == copy && r.lo < b)
            {
                let (x, y) = (r.lo.max(at), r.hi.min(b));
                if x >= y {
                    continue;
                }
                if x > at {
                    still.push((at, x));
                }
                out.push((x, y, s, r.at + (x - r.lo) as u64));
                at = y;
            }
            if at < b {
                still.push((at, b));
            }
        }
        open = still;
    }
    if !open.is_empty() {
        return None;
    }
    out.sort_unstable_by_key(|o| o.0);
    Some(out)
}

/// The pieces a flight's landing may fetch: every piece of each declared
/// range not picked, as `Host::relay_card_back` cuts them (copy by address).
fn plan_spans(plan: &CardPlan) -> Vec<(usize, usize, usize)> {
    plan.ranges
        .iter()
        .filter(|r| !r.picked)
        .flat_map(|r| {
            (0..r.span.pieces).map(move |p| {
                let (lo, hi) = r.shadow.card_piece(&r.span, p);
                (Arc::as_ptr(&r.shadow) as usize, lo, hi)
            })
        })
        .filter(|s| s.1 < s.2)
        .collect()
}

/// A flight to fetch ahead: its fence value, the sends it ran behind, its
/// runs and their bytes, the copies.
pub(super) struct Spec {
    flight: u64,
    after: u64,
    runs: Vec<Run>,
    total: u64,
    copies: Vec<Arc<crate::shadow::Shadow>>,
}

/// Under the line's lock: the flights of `line` after `last` (fence values;
/// moved on) that the card has not run (`completed`) and that may write
/// copies in the card's memory, to fetch ahead.
pub(super) fn wanted(line: &[Late], completed: u64, last: &mut u64) -> Vec<Spec> {
    let mut specs = Vec::new();
    for l in line {
        let Late::Run(flight) = l else {
            continue;
        };
        if flight.fence <= *last {
            continue;
        }
        *last = flight.fence;
        let Some(plan) = &flight.card else {
            continue;
        };
        let spans = plan_spans(plan);
        if spans.is_empty() {
            continue;
        }
        if flight.fence <= completed {
            // Run already: as fast to fetch at landing.
            STATS[4].fetch_add(1, Ordering::Relaxed);
            continue;
        }
        let (runs, total) = runs_of(spans);
        if total > most() {
            STATS[4].fetch_add(1, Ordering::Relaxed);
            continue;
        }
        let mut copies: Vec<Arc<crate::shadow::Shadow>> = plan
            .ranges
            .iter()
            .filter(|r| !r.picked)
            .map(|r| r.shadow.clone())
            .collect();
        copies.sort_unstable_by_key(|s| Arc::as_ptr(s) as usize);
        copies.dedup_by(|a, b| Arc::ptr_eq(a, b));
        specs.push(Spec {
            flight: flight.fence,
            after: plan.sent_as,
            runs,
            total,
            copies,
        });
    }
    specs
}

/// A flight's fetch ahead, sent.
struct Prefetch {
    flight: u64,
    after: u64,
    /// The value signalled on [`Prefetcher::fence`] behind its copies.
    value: u64,
    runs: Vec<Run>,
    /// Buffer, mapping, bytes.
    buffer: (ID3D12Resource, usize, u64),
    list: Prelude,
    /// The copies it reads, alive until it ran.
    _copies: Vec<Arc<crate::shadow::Shadow>>,
}

/// What the thread that lands flights fetches ahead with: a queue, fence and
/// event of its own, and the fetches sent.
pub(super) struct Prefetcher {
    kind: D3D12_COMMAND_LIST_TYPE,
    queue: ID3D12CommandQueue,
    fence: ID3D12Fence,
    event: HANDLE,
    sent: u64,
    /// Sent, their flights not landed, in the order of the flights.
    pending: VecDeque<Prefetch>,
    /// Landed, their copies maybe still running.
    retired: Vec<Prefetch>,
    free_buffers: Vec<(ID3D12Resource, usize, u64)>,
    free_lists: Vec<Prelude>,
    /// Bytes of the buffers made and kept.
    pool: u64,
}

/// Of a landing whose pieces are all fetched ahead: each part, with the
/// address of its bytes and the sends its merge is told; and the fence
/// value to wait for.
pub(super) struct Picked {
    pub(super) parts: Vec<(Arc<crate::shadow::Shadow>, usize, usize, usize, u64)>,
    pub(super) value: u64,
}

impl Prefetcher {
    /// Its queue, fence and event; `None` (logged) if one cannot be made.
    pub(super) fn new(host: &Host) -> Option<Prefetcher> {
        let kind = if compute_queue() {
            D3D12_COMMAND_LIST_TYPE_COMPUTE
        } else {
            D3D12_COMMAND_LIST_TYPE_COPY
        };
        // SAFETY: plain object creation.
        let made = unsafe {
            (|| -> windows::core::Result<(ID3D12CommandQueue, ID3D12Fence, HANDLE)> {
                let queue: ID3D12CommandQueue =
                    host.device.CreateCommandQueue(&D3D12_COMMAND_QUEUE_DESC {
                        Type: kind,
                        Priority: D3D12_COMMAND_QUEUE_PRIORITY_HIGH.0,
                        ..Default::default()
                    })?;
                let fence: ID3D12Fence = host.device.CreateFence(0, D3D12_FENCE_FLAG_NONE)?;
                let event = CreateEventW(None, false, false, None)?;
                Ok((queue, fence, event))
            })()
        };
        match made {
            Ok((queue, fence, event)) => Some(Prefetcher {
                kind,
                queue,
                fence,
                event,
                sent: 0,
                pending: VecDeque::new(),
                retired: Vec::new(),
                free_buffers: Vec::new(),
                free_lists: Vec::new(),
                pool: 0,
            }),
            Err(e) => {
                tracing::warn!(error = %e, "VICTORY_READBACK_DIRECT: no queue of its own; landings fetch as before");
                None
            }
        }
    }

    /// Buffers and lists of fetches ahead that have run go back to be used
    /// again.
    fn recycle(&mut self) {
        if self.retired.is_empty() {
            return;
        }
        // SAFETY: a plain query.
        let done = unsafe { self.fence.GetCompletedValue() };
        let mut i = 0;
        while i < self.retired.len() {
            if self.retired[i].value <= done {
                let p = self.retired.swap_remove(i);
                self.free_buffers.push(p.buffer);
                self.free_lists.push(p.list);
            } else {
                i += 1;
            }
        }
    }

    /// A buffer of at least `bytes`, kept or made (within [`POOL_MOST`]).
    fn buffer_for(&mut self, host: &Host, bytes: u64) -> Option<(ID3D12Resource, usize, u64)> {
        let fit = self
            .free_buffers
            .iter()
            .enumerate()
            .filter(|(_, b)| b.2 >= bytes)
            .min_by_key(|(_, b)| b.2)
            .map(|(i, _)| i);
        if let Some(i) = fit {
            return Some(self.free_buffers.swap_remove(i));
        }
        let size = bytes.next_multiple_of(STEP);
        // Smaller ones kept make room.
        while self.pool + size > POOL_MOST {
            let (_, _, freed) = self.free_buffers.pop()?;
            self.pool -= freed;
        }
        let (buffer, data) = host.shared_buffer_now(size)?;
        self.pool += size;
        Some((buffer, data as usize, size))
    }

    /// A closed list of the queue's kind, kept or made.
    fn list_for(&mut self, host: &Host) -> Option<Prelude> {
        if let Some(list) = self.free_lists.pop() {
            return Some(list);
        }
        // SAFETY: plain object creation.
        unsafe {
            (|| -> windows::core::Result<Prelude> {
                let allocator: ID3D12CommandAllocator =
                    host.device.CreateCommandAllocator(self.kind)?;
                let list: ID3D12GraphicsCommandList = host
                    .device
                    .CreateCommandList(0, self.kind, &allocator, None)?;
                list.Close()?;
                Ok((allocator, list))
            })()
        }
        .ok()
    }

    /// Sends the fetches ahead of `specs`: on its queue, each waits on the
    /// card for its flight, copies, and signals.
    pub(super) fn issue(&mut self, host: &Host, specs: Vec<Spec>) {
        for spec in specs {
            self.recycle();
            let Some(buffer) = self.buffer_for(host, spec.total) else {
                STATS[4].fetch_add(1, Ordering::Relaxed);
                continue;
            };
            let Some(list) = self.list_for(host) else {
                self.free_buffers.push(buffer);
                STATS[4].fetch_add(1, Ordering::Relaxed);
                continue;
            };
            let source = |copy: usize| {
                spec.copies
                    .binary_search_by_key(&copy, |s| Arc::as_ptr(s) as usize)
                    .ok()
                    .map(|i| &spec.copies[i].buffer)
            };
            // SAFETY: the list's last run is done (`recycle`, or new); live
            // buffers (held by the fetch until it ran), offsets inside them
            // (pieces of the copies, `buffer` holds `total`).
            let recorded = unsafe {
                (|| -> windows::core::Result<()> {
                    list.0.Reset()?;
                    list.1.Reset(&list.0, None)?;
                    for r in &spec.runs {
                        if let Some(from) = source(r.copy) {
                            list.1.CopyBufferRegion(
                                &buffer.0,
                                r.at,
                                from,
                                r.lo as u64,
                                (r.hi - r.lo) as u64,
                            );
                        }
                    }
                    list.1.Close()?;
                    // On the card: not before the flight has run.
                    self.queue.Wait(&host.fence, spec.flight)
                })()
            };
            if let Err(e) = recorded {
                tracing::warn!(error = %e, "VICTORY_READBACK_DIRECT: a fetch ahead could not be recorded; its flight lands as before");
                self.free_buffers.push(buffer);
                STATS[4].fetch_add(1, Ordering::Relaxed);
                continue;
            }
            self.sent += 1;
            let value = self.sent;
            // SAFETY: a closed list; the fence is ours.
            let sent = unsafe {
                (|| -> windows::core::Result<()> {
                    let lists = [Some(list.1.cast::<ID3D12CommandList>()?)];
                    self.queue.ExecuteCommandLists(&lists);
                    self.queue.Signal(&self.fence, value)
                })()
            };
            if let Err(e) = sent {
                fail(format_args!(
                    "a fetch ahead of what shaders wrote to the card's memory could not be sent ({e}, VICTORY_READBACK_DIRECT)"
                ));
            }
            STATS[0].fetch_add(1, Ordering::Relaxed);
            STATS[1].fetch_add(spec.total, Ordering::Relaxed);
            self.pending.push_back(Prefetch {
                flight: spec.flight,
                after: spec.after,
                value,
                runs: spec.runs,
                buffer,
                list,
                _copies: spec.copies,
            });
        }
    }

    /// For a landing of `plans` (each with its flight's fence value) whose
    /// pieces to land are `pieces`: where each part of them is, if all are
    /// fetched ahead (see the file); else `None`, and the landing fetches as
    /// before.
    pub(super) fn pick(
        &self,
        plans: &[(&CardPlan, u64)],
        pieces: &[(Arc<crate::shadow::Shadow>, usize, usize, u64)],
    ) -> Option<Picked> {
        let mut sources: Vec<&Prefetch> = Vec::with_capacity(plans.len());
        for &(plan, fence) in plans {
            match self.pending.iter().find(|p| p.flight == fence) {
                Some(p) => sources.push(p),
                // A flight that may write copies and has no fetch ahead.
                None if !plan_spans(plan).is_empty() => return None,
                None => {}
            }
        }
        let picked = pick_parts(
            pieces
                .iter()
                .map(|(shadow, lo, hi, _)| (Arc::as_ptr(shadow) as usize, *lo, *hi)),
            &sources
                .iter()
                .map(|p| (p.flight, p.runs.as_slice(), p.buffer.1, p.after))
                .collect::<Vec<_>>(),
        )?;
        let value = picked
            .iter()
            .map(|p| sources_value(&sources, p.4))
            .max()
            .unwrap_or(0);
        let parts = picked
            .into_iter()
            .map(|(i, lo, hi, address, _, after)| (pieces[i].0.clone(), lo, hi, address, after))
            .collect();
        Some(Picked { parts, value })
    }

    /// Waits until the fetches ahead up to `value` have run; microseconds
    /// waited (0 if they had). `meanwhile` is called first if it waits.
    pub(super) fn wait(&self, value: u64, meanwhile: &mut dyn FnMut()) -> u64 {
        // SAFETY: a plain query.
        if unsafe { self.fence.GetCompletedValue() } >= value {
            return 0;
        }
        meanwhile();
        let waiting = std::time::Instant::now();
        let _fetching = crate::timeline::span("landing: waiting for pieces fetched ahead");
        // SAFETY: our fence and event.
        let waited = unsafe {
            self.fence
                .SetEventOnCompletion(value, self.event)
                .map(|()| WaitForSingleObject(self.event, INFINITE))
        };
        if let Err(e) = waited {
            fail(format_args!(
                "pieces fetched ahead could not be waited for ({e}, VICTORY_READBACK_DIRECT)"
            ));
        }
        let us = waiting.elapsed().as_micros() as u64;
        STATS[5].fetch_add(us, Ordering::Relaxed);
        us
    }

    /// Flights up to fence value `upto` have landed: their fetches ahead go
    /// once they have run.
    pub(super) fn retire(&mut self, upto: u64) {
        while self.pending.front().is_some_and(|p| p.flight <= upto) {
            if let Some(p) = self.pending.pop_front() {
                self.retired.push(p);
            }
        }
        self.recycle();
    }
}

/// The fence value of the fetch ahead of `flight` among `sources`.
fn sources_value(sources: &[&Prefetch], flight: u64) -> u64 {
    sources
        .iter()
        .find(|p| p.flight == flight)
        .map_or(0, |p| p.value)
}

/// [`Prefetcher::pick`] without the card: `pieces` (copy, from, to) and the
/// fetches ahead (flight, runs, address of their bytes, sends their flight
/// ran behind), in any order. Each part of each piece: the piece's number,
/// from, to, the address of its bytes, the flight of the fetch, the sends;
/// in the pieces' order, each piece's parts by offset. `None` if a byte is
/// in no fetch.
pub(super) fn pick_parts(
    pieces: impl Iterator<Item = (usize, usize, usize)>,
    sources: &[(u64, &[Run], usize, u64)],
) -> Option<Vec<(usize, usize, usize, usize, u64, u64)>> {
    // The last flight's first.
    let mut order: Vec<usize> = (0..sources.len()).collect();
    order.sort_unstable_by_key(|&i| std::cmp::Reverse(sources[i].0));
    let runs: Vec<&[Run]> = order.iter().map(|&i| sources[i].1).collect();
    let mut out = Vec::new();
    for (n, (copy, lo, hi)) in pieces.enumerate() {
        for (x, y, s, at) in resolve(copy, lo, hi, &runs)? {
            let (flight, _, data, after) = sources[order[s]];
            out.push((n, x, y, data + at as usize, flight, after));
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(copy: usize, lo: usize, hi: usize, at: u64) -> Run {
        Run { copy, lo, hi, at }
    }

    /// Spans of copies are joined where they overlap or touch, by copy and
    /// offset, and placed one after the other.
    #[test]
    fn spans_are_joined_and_placed_one_after_the_other() {
        let (a, b) = (0x2000usize, 0x1000usize);
        let (runs, total) = runs_of(vec![
            (a, 0x20000, 0x30000),
            (a, 0x10000, 0x20000),
            (b, 0x500, 0x400),
            (a, 0x48000, 0x50000),
            (b, 0x100, 0x200),
            (a, 0x2c000, 0x31000),
        ]);
        assert_eq!(
            runs,
            vec![
                run(b, 0x100, 0x200, 0),
                run(a, 0x10000, 0x31000, 0x100),
                run(a, 0x48000, 0x50000, 0x100 + 0x21000),
            ]
        );
        assert_eq!(total, 0x100 + 0x21000 + 0x8000);
        assert_eq!(runs_of(Vec::new()), (Vec::new(), 0));
    }

    /// Each byte comes from the first source (the last flight) that holds
    /// it; what none holds makes the whole piece fall back.
    #[test]
    fn each_byte_comes_from_the_last_flight_that_fetched_it() {
        let c = 0x7000usize;
        let later = [run(c, 0x100, 0x200, 0x1000)];
        let earlier = [run(c, 0x000, 0x400, 0), run(0x9000, 0, 0x100, 0x400)];
        let sources: [&[Run]; 2] = [&later, &earlier];
        assert_eq!(
            resolve(c, 0x80, 0x300, &sources),
            Some(vec![
                (0x80, 0x100, 1, 0x80),
                (0x100, 0x200, 0, 0x1000),
                (0x200, 0x300, 1, 0x200),
            ])
        );
        // Wholly in the later one.
        assert_eq!(
            resolve(c, 0x140, 0x180, &sources),
            Some(vec![(0x140, 0x180, 0, 0x1040)])
        );
        // A byte past both: none.
        assert_eq!(resolve(c, 0x300, 0x401, &sources), None);
        // Another copy at the same offsets is not taken for this one.
        assert_eq!(resolve(0x8000, 0x0, 0x10, &sources), None);
        // Nothing to land: nothing to take.
        assert_eq!(resolve(c, 0x10, 0x10, &sources), Some(Vec::new()));
    }

    /// Runs of one copy with a gap: a piece across the gap is not covered.
    #[test]
    fn a_gap_between_runs_is_not_covered() {
        let c = 0x10usize;
        let (runs, _) = runs_of(vec![(c, 0, 0x100), (c, 0x200, 0x300)]);
        let sources: [&[Run]; 1] = [&runs];
        assert_eq!(resolve(c, 0x80, 0x280, &sources), None);
        assert_eq!(
            resolve(c, 0x200, 0x280, &sources),
            Some(vec![(0x200, 0x280, 0, 0x100)])
        );
    }

    /// Parts carry the address of their bytes and the sends of their own
    /// flight, whatever order the sources come in.
    #[test]
    fn parts_carry_their_flights_sends_and_addresses() {
        let c = 0x40usize;
        let first = [run(c, 0, 0x1000, 0)];
        let second = [run(c, 0x800, 0x1000, 0x10)];
        let sources = [
            (6u64, &second[..], 0x9000_0000usize, 21u64),
            (5u64, &first[..], 0x8000_0000usize, 20u64),
        ];
        let parts = pick_parts([(c, 0x700, 0x900), (c, 0x0, 0x10)].into_iter(), &sources).unwrap();
        assert_eq!(
            parts,
            vec![
                (0, 0x700, 0x800, 0x8000_0700, 5, 20),
                (0, 0x800, 0x900, 0x9000_0010, 6, 21),
                (1, 0x0, 0x10, 0x8000_0000, 5, 20),
            ]
        );
        assert_eq!(pick_parts([(c, 0x0, 0x1001)].into_iter(), &sources), None);
    }

    /// The pieces fetched ahead of a plan are those its landing cuts:
    /// whatever the compare flags, each is in a run.
    #[test]
    fn a_plans_spans_hold_every_piece_its_landing_may_fetch() {
        let mut memory = vec![0u8; 0x50000];
        let start = 0x1_0000_8000u64;
        let copy = crate::shadow::Shadow::unbacked(start, memory.as_mut_ptr(), 0x50000, true);
        let range = |from: usize, to: usize, picked: bool| CardRange {
            shadow: copy.clone(),
            declared: (start as usize + from, start as usize + to),
            span: copy
                .card_span(start as usize + from, start as usize + to)
                .unwrap(),
            at: 0,
            compared: true,
            picked,
        };
        let plan = CardPlan {
            ranges: vec![
                range(0x100, 0x18000, false),
                range(0x30000, 0x30010, false),
                range(0x40000, 0x48000, true),
            ],
            check: None,
            _synced: Vec::new(),
            lists: Vec::new(),
            sent_as: 3,
            looks: None,
            sends: None,
        };
        let spans = plan_spans(&plan);
        let (runs, _) = runs_of(spans.clone());
        let sources = [(9u64, runs.as_slice(), 0usize, 3u64)];
        for r in plan.ranges.iter().filter(|r| !r.picked) {
            for p in 0..r.span.pieces {
                let (lo, hi) = r.shadow.card_piece(&r.span, p);
                let ptr = Arc::as_ptr(&r.shadow) as usize;
                assert!(pick_parts(std::iter::once((ptr, lo, hi)), &sources).is_some());
            }
        }
        // The picked range is not fetched ahead.
        assert!(spans.iter().all(|s| s.1 < 0x40000 || s.1 >= 0x48000));
        drop(memory);
    }
}
