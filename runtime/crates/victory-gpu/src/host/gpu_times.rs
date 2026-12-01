//! `VICTORY_GPU_TIMES=1` (off): how long the card ran our submissions, per
//! frame, in the frame-rate line of a release build.
//!
//! Beta16 team C (no upstream source; the timestamp lists are those of the
//! diagnostics timeline, `stamps`, reused as a ring): the frame line's "card's
//! clock" counts the time the card had anything of ours queued, waits
//! included; it cannot tell a cutscene that is limited by the card from one
//! whose submissions wait (a present, frame generation, the title). Here a
//! list that writes a GPU timestamp goes ahead of every submission of the
//! title's lists and one behind it; once the card ran them their times are
//! added up (overlaps counted once, the queue runs them in order). The line
//! says that time per frame against the frame's time: near 100 % the card is
//! the limit; well under it something else is (the submitting thread, the
//! title, the present).
//!
//! Cost while on: two more lists in each submission (a timestamp and its copy
//! each, on the direct queue), and a lock per submission. Nothing at all
//! while off. Frame generation's own queues and the title's compute queue
//! (`VICTORY_TWO_QUEUES`) are not timed.

use std::collections::VecDeque;

use windows::core::Interface;

use super::*;

/// Submissions that may be in flight timed; past it one is sent untimed.
const RING: usize = 512;

struct Times {
    /// The first half the lists that go ahead, then those that go behind.
    lists: Vec<ID3D12CommandList>,
    /// The mapping they write: two tick counts a slot.
    back: usize,
    _kept: (ID3D12CommandAllocator, ID3D12QueryHeap, ID3D12Resource),
    /// Ticks a second.
    frequency: u64,
}

// SAFETY: free-threaded objects, and a mapping only read (and zeroed for a
// slot no submission in flight uses).
unsafe impl Send for Times {}
// SAFETY: as above.
unsafe impl Sync for Times {}

/// Slots handed out and not collected yet (in the queue's order), and what
/// was collected since the last line.
#[derive(Default)]
struct Ring {
    next: usize,
    pending: VecDeque<usize>,
    tally: Tally,
}

#[derive(Default, Debug, Clone, Copy, PartialEq)]
struct Tally {
    /// Ticks the card ran timed submissions, overlaps once.
    busy: u64,
    /// From the first timed begin to the last end.
    first: u64,
    last: u64,
    timed: u64,
    /// Sent without timing (the ring full), or never run.
    untimed: u64,
}

impl Tally {
    /// A submission that ran on the card from `begin` to `end` (ticks), in
    /// the queue's order.
    fn add(&mut self, begin: u64, end: u64) {
        if end < begin || begin == 0 {
            self.untimed += 1;
            return;
        }
        let from = begin.max(self.last);
        self.busy += end.saturating_sub(from);
        if self.timed == 0 {
            self.first = begin;
        }
        self.last = self.last.max(end);
        self.timed += 1;
    }
}

/// The presenting thread since the last line, in microseconds: waiting
/// before the present (the swap chain's latency object, the frame cap), in
/// the present call (FSR 3's swap chain: frame generation's pacing), the
/// longest call; and presents.
static PRESENTING: [std::sync::atomic::AtomicU64; 4] =
    [const { std::sync::atomic::AtomicU64::new(0) }; 4];

/// See [`PRESENTING`].
pub(super) fn present_waited(took: std::time::Duration) {
    PRESENTING[0].fetch_add(
        took.as_micros() as u64,
        std::sync::atomic::Ordering::Relaxed,
    );
}

/// See [`PRESENTING`].
pub(super) fn present_called(took: std::time::Duration) {
    use std::sync::atomic::Ordering::Relaxed;
    let us = took.as_micros() as u64;
    PRESENTING[1].fetch_add(us, Relaxed);
    PRESENTING[2].fetch_max(us, Relaxed);
    PRESENTING[3].fetch_add(1, Relaxed);
}

static TIMES: OnceLock<Option<Times>> = OnceLock::new();
static RING_STATE: Mutex<Option<Ring>> = Mutex::new(None);

/// `VICTORY_GPU_TIMES=1`.
pub(crate) fn on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        let on = std::env::var_os("VICTORY_GPU_TIMES").is_some_and(|v| v == "1");
        if on {
            tracing::info!(
                "VICTORY_GPU_TIMES=1: the card's time on our submissions is measured with timestamps (frame-rate line)"
            );
        }
        on
    })
}

fn times(host: &Host) -> Option<&'static Times> {
    TIMES
        .get_or_init(|| match host.make_gpu_times() {
            Ok(t) => Some(t),
            Err(e) => {
                tracing::warn!(error = %e, "VICTORY_GPU_TIMES: no timestamp lists, nothing measured");
                None
            }
        })
        .as_ref()
}

/// For a submission about to be sent: the lists that go ahead of it and
/// behind it, if it is timed. Both must be sent with it, in that order.
pub(super) fn around(host: &Host) -> Option<(ID3D12CommandList, ID3D12CommandList)> {
    if !on() {
        return None;
    }
    let t = times(host)?;
    let mut ring = RING_STATE.lock().unwrap_or_else(|e| e.into_inner());
    let ring = ring.get_or_insert_with(Ring::default);
    if ring.pending.len() >= RING {
        collect(t, ring);
        if ring.pending.len() >= RING {
            ring.tally.untimed += 1;
            return None;
        }
    }
    let slot = ring.next;
    ring.next = (ring.next + 1) % RING;
    // SAFETY: the mapping holds two tick counts a slot; this slot is not in
    // flight (fewer than RING are, handed out in turn).
    unsafe { std::ptr::write_bytes((t.back as *mut u64).add(2 * slot), 0, 2) };
    ring.pending.push_back(slot);
    Some((t.lists[slot].clone(), t.lists[RING + slot].clone()))
}

/// The slots the card has run, in order, into the tally. A slot behind one
/// that ran but not run itself was never sent whole: let go.
fn collect(t: &Times, ring: &mut Ring) {
    let back = t.back as *const u64;
    // SAFETY: the mapping holds two tick counts a slot; the card writes them.
    let read = |slot: usize| unsafe {
        (
            std::ptr::read_volatile(back.add(2 * slot)),
            std::ptr::read_volatile(back.add(2 * slot + 1)),
        )
    };
    let Some(done) = ring.pending.iter().rposition(|&s| read(s).1 != 0) else {
        return;
    };
    for slot in ring.pending.drain(..=done) {
        let (begin, end) = read(slot);
        if end == 0 {
            ring.tally.untimed += 1;
        } else {
            ring.tally.add(begin, end);
        }
    }
}

/// For the frame-rate line: `frames` frames of `ms` each.
pub(super) fn line(frames: f64, ms: f64) {
    if !on() {
        return;
    }
    let [waited, called, longest, presents] =
        [0, 1, 2, 3].map(|i| PRESENTING[i].swap(0, std::sync::atomic::Ordering::Relaxed));
    if presents > 0 {
        let per = |us: u64| us as f64 / 1000.0 / frames.max(1.0);
        tracing::info!(
            "presenting per frame (VICTORY_GPU_TIMES): {:.1} ms waiting before the present (latency object, frame cap), \
             {:.1} ms in the present call (the longest {:.1} ms), {presents} presents",
            per(waited),
            per(called),
            longest as f64 / 1000.0
        );
    }
    let Some(Some(t)) = TIMES.get() else { return };
    let tally = {
        let mut ring = RING_STATE.lock().unwrap_or_else(|e| e.into_inner());
        let Some(ring) = ring.as_mut() else { return };
        collect(t, ring);
        std::mem::take(&mut ring.tally)
    };
    let (busy, span, pct) = summary(&tally, t.frequency, frames, ms);
    tracing::info!(
        "the card's time on our submissions per frame (VICTORY_GPU_TIMES): {busy:.1} ms of a {ms:.1} ms frame ({pct:.0}%; \
         near 100% the card is the limit), from the first to the last {span:.1} ms; {} submissions timed, {} not",
        tally.timed,
        tally.untimed
    );
}

/// Milliseconds a frame the card ran ours, and from first to last; the share
/// of the frame's `ms`.
fn summary(t: &Tally, frequency: u64, frames: f64, ms: f64) -> (f64, f64, f64) {
    if frequency == 0 || frames <= 0.0 {
        return (0.0, 0.0, 0.0);
    }
    let per = |ticks: u64| ticks as f64 * 1000.0 / frequency as f64 / frames;
    let busy = per(t.busy);
    let span = per(t.last.saturating_sub(t.first));
    let pct = if ms > 0.0 {
        (100.0 * busy / ms).clamp(0.0, 100.0)
    } else {
        0.0
    };
    (busy, span, pct)
}

impl Host {
    fn make_gpu_times(&self) -> windows::core::Result<Times> {
        let bytes = 16 * RING as u64;
        let Some((buffer, back)) = self.shared_buffer_now(bytes) else {
            return Err(windows::core::Error::from(
                windows::Win32::Foundation::E_OUTOFMEMORY,
            ));
        };
        // SAFETY: plain object creation; a fresh mapping of that size.
        unsafe {
            std::ptr::write_bytes(back, 0, bytes as usize);
            let frequency = self.queue.GetTimestampFrequency()?;
            let mut heap: Option<ID3D12QueryHeap> = None;
            self.device.CreateQueryHeap(
                &D3D12_QUERY_HEAP_DESC {
                    Type: D3D12_QUERY_HEAP_TYPE_TIMESTAMP,
                    Count: 2 * RING as u32,
                    NodeMask: 0,
                },
                &mut heap,
            )?;
            let heap = heap.ok_or_else(windows::core::Error::empty)?;
            let allocator: ID3D12CommandAllocator = self
                .device
                .CreateCommandAllocator(D3D12_COMMAND_LIST_TYPE_DIRECT)?;
            let mut lists = Vec::with_capacity(2 * RING);
            // Ahead of slot s: query 2 s; behind it: 2 s + 1.
            for (half, odd) in [(0..RING, 0u32), (0..RING, 1)] {
                for slot in half {
                    let at = 2 * slot as u32 + odd;
                    let list: ID3D12GraphicsCommandList = self.device.CreateCommandList(
                        0,
                        D3D12_COMMAND_LIST_TYPE_DIRECT,
                        &allocator,
                        None,
                    )?;
                    list.EndQuery(&heap, D3D12_QUERY_TYPE_TIMESTAMP, at);
                    list.ResolveQueryData(
                        &heap,
                        D3D12_QUERY_TYPE_TIMESTAMP,
                        at,
                        1,
                        &buffer,
                        u64::from(at) * 8,
                    );
                    list.Close()?;
                    lists.push(list.cast()?);
                }
            }
            Ok(Times {
                lists,
                back: back as usize,
                _kept: (allocator, heap, buffer),
                frequency,
            })
        }
    }
}

/// Sent with a submission's lists: `lists` gets the one ahead at its start
/// and the one behind at its end; the places where it is cut (`firsts`)
/// move by one. Nothing unless `VICTORY_GPU_TIMES=1`.
pub(super) fn wrap(host: &Host, lists: &mut Vec<Option<ID3D12CommandList>>, firsts: &mut [usize]) {
    if let Some((ahead, behind)) = around(host) {
        lists.insert(0, Some(ahead));
        lists.push(Some(behind));
        firsts.iter_mut().for_each(|first| *first += 1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Submissions that overlap are counted once; one not run, or with its
    /// end before its begin, is untimed.
    #[test]
    fn busy_time_counts_overlaps_once() {
        let mut t = Tally::default();
        t.add(100, 200);
        t.add(150, 260);
        t.add(400, 450);
        t.add(0, 500);
        t.add(600, 590);
        assert_eq!(t.busy, 100 + 60 + 50);
        assert_eq!((t.first, t.last), (100, 450));
        assert_eq!((t.timed, t.untimed), (3, 2));
        // 1,000 ticks a millisecond: 210 ticks over 2 frames of 1 ms each.
        let (busy, span, pct) = summary(&t, 1_000_000, 2.0, 1.0);
        assert!((busy - 0.105).abs() < 1e-9, "{busy}");
        assert!((span - 0.175).abs() < 1e-9, "{span}");
        assert!((pct - 10.5).abs() < 1e-9, "{pct}");
        assert_eq!(summary(&t, 0, 2.0, 1.0), (0.0, 0.0, 0.0));
    }
}
