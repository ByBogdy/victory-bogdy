//! Command queues. Submitted lists run on the host GPU and are waited for,
//! so fence signals complete at once.
#![allow(clippy::not_unsafe_ptr_arg_deref)]

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use crate::object::{self, E_INVALIDARG, HRESULT, Iid, Object, QUEUE, S_OK, Table, This, guid};
use crate::resource::PAGEABLE_IIDS;

#[cfg(windows)]
mod behind;

const QUEUE_IIDS: [Iid; 4] = [
    guid(
        0x0ec870a6,
        0x5d7e,
        0x4c22,
        [0x8c, 0xfc, 0x5b, 0xaa, 0xe0, 0x76, 0x16, 0xed],
    ),
    PAGEABLE_IIDS[0],
    PAGEABLE_IIDS[1],
    PAGEABLE_IIDS[2],
];

#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub(crate) struct QueueDesc {
    kind: u32,
    priority: i32,
    flags: u32,
    nodes: u32,
}

/// The title reads the list type right after the header.
#[repr(C)]
struct Queue {
    object: Object,
    kind: u32,
    desc: QueueDesc,
    /// What the queue was given after a wait for a fence that had not been
    /// reached, in order; it runs when the fence gets there.
    #[cfg(windows)]
    held: std::sync::Mutex<Vec<Held>>,
}
const _: () = assert!(std::mem::offset_of!(Queue, kind) == 0x10);

/// One thing a waiting queue holds back.
#[cfg(windows)]
enum Held {
    /// The queue waits for the fence (its address) to reach the value.
    Wait(usize, u64),
    /// A list of the next submission waits for a memory value.
    Value(crate::list::ValueWait),
    /// A submission: the lists' host sides, taken from the title's lists
    /// (which it may reset meanwhile), and the order they run in.
    Run(Vec<crate::list::Detached>, Vec<usize>),
    /// A signal of the queue's, due after what it holds before it.
    Signal(usize, u64),
}

/// The queues that hold something (their addresses).
#[cfg(windows)]
static WAITING: std::sync::Mutex<Vec<usize>> = std::sync::Mutex::new(Vec::new());

#[cfg(windows)]
fn lock<T>(mutex: &std::sync::Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|e| e.into_inner())
}

/// Whether queues wait for fences. `VICTORY_QUEUE_WAIT=0`: they do not,
/// and every submission runs when it is made (as before).
#[cfg(windows)]
fn waits() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("VICTORY_QUEUE_WAIT").is_none_or(|v| v != "0"))
}

/// Whether a submission is held list by list: the lists before the first
/// one whose wait for a memory value is not met run at once, and each list
/// that waits is held with the lists after it, behind its own waits.
/// Holding a submission whole made the title's queues wait for each other:
/// a graphics submission was held for a value a compute list writes, and
/// that compute list for a value an earlier list of the same graphics
/// submission writes. Nothing moved until the present forced it, and the
/// title reached its present only after waiting about 2.5 s, every frame
/// (runs 27-30: 2.4-2.9 s from the last submission to the present call,
/// 13-32 ms before waits were honoured; the frame's main graphics
/// submissions, 88 lists, ran forced, the compute lists before them).
/// On by default; `VICTORY_SPLIT_WAITS=0` holds whole submissions, as
/// before.
#[cfg(windows)]
fn split() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("VICTORY_SPLIT_WAITS").is_none_or(|v| v != "0"))
}

/// Whether a list is cut into host lists at its waits for memory values
/// (`crate::list::cut`), and a queue runs a submission part by part: it
/// stands at each wait until the value is in memory, with everything
/// recorded before the wait run and its bottom-of-pipe writes done, as on
/// the console. Held list by list ([`split`]) a wait still held its whole
/// list: the title's lists are chains of jobs, each behind a wait for a
/// value another queue's list writes in the middle of its own chain
/// (frame 858 of run 33: a compute list of 433 commands with 13 waits;
/// graphics lists of the form "341 dispatches, wait, draws"), so two lists
/// each waited for a write behind the other's wait and only the present
/// moved them, in the wrong order.
/// On by default where waits are honoured list by list;
/// `VICTORY_CUT_WAITS=0` holds whole lists, as before.
#[cfg(windows)]
pub(crate) fn cuts() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    waits()
        && split()
        && *ON.get_or_init(|| std::env::var_os("VICTORY_CUT_WAITS").is_none_or(|v| v != "0"))
}

/// Whether a present runs what queues still hold (on by default: a wait
/// is not kept across frames). `VICTORY_WAIT_FORCE=0` keeps it held: for
/// finding out whether the title's waits reach across its presents; a
/// wait nothing ever meets then stops the title for good.
#[cfg(windows)]
fn forces() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("VICTORY_WAIT_FORCE").is_none_or(|v| v != "0"))
}

/// A submission to a queue whose lists are cut at their waits ([`cuts`]).
/// The lists before the first one that waits run at once if the queue
/// holds nothing; the rest goes behind what the queue holds, part by part
/// (`crate::list::detach_parts`): the waits of a part, then its host
/// lists. [`release_held`] runs the queue's line as far as the values are
/// there, now and whenever a submission has run.
#[cfg(windows)]
fn submit_cut(this: This, lists: &[This]) {
    let Some(host) = crate::host::host() else {
        return;
    };
    let first = if lock(&queue(this).held).is_empty() {
        lists
            .iter()
            .position(|&l| crate::list::cut_list(l))
            .unwrap_or(lists.len())
    } else {
        0
    };
    #[cfg(feature = "diagnostics")]
    crate::capture::op(this as usize, || {
        let named: Vec<String> = lists
            .iter()
            .map(|&l| match crate::list::host_list(l) {
                Some(h) => format!("{:#x}", std::ptr::from_ref(h) as usize),
                None => format!("title {l:?}"),
            })
            .collect();
        format!(
            "SUBMIT queue kind {:?} held {} lists {named:?} (the first {first} run at once, the rest part by part)",
            Some(queue(this).kind),
            first < lists.len()
        )
    });
    if first > 0 && crate::host::late() {
        // Sent to the card and not waited for: their host sides are taken
        // from the title's lists (which it may reset before they have run)
        // and come back, with their tables' slots, when they are settled.
        let (taken, order) = crate::list::detach(&lists[..first]);
        crate::host::two_queues::for_title(Some(queue(this).kind), 0, || {
            host.execute_late(taken, order)
        });
    } else if first > 0 {
        let now: Vec<_> = lists[..first]
            .iter()
            .filter_map(|&l| crate::list::host_list(l))
            .collect();
        host.execute(&now);
        // They have run: their descriptor tables' slots are free again, as
        // on the path without cuts ([`execute`]). This path replaced that
        // one without the call, so the lists that run at once kept their
        // slots until the title's reset and the ring ran out as before
        // (run 45: 3,143 of 15,942 tables refused in one frame).
        crate::list::tables_done(&lists[..first]);
    }
    if first < lists.len() {
        let parts = crate::list::detach_parts(&lists[first..]);
        static SEEN: AtomicU64 = AtomicU64::new(0);
        if SEEN.fetch_add(1, Ordering::Relaxed) < 8 {
            tracing::info!(
                kind = queue(this).kind,
                lists = lists.len(),
                run_at_once = first,
                parts = parts.len(),
                waits = parts.iter().map(|p| p.0.len()).sum::<usize>(),
                "a submission is given to its queue part by part (its lists wait for memory values)"
            );
        }
        {
            let mut held = lock(&queue(this).held);
            for (waits, taken, order) in parts {
                held.extend(waits.into_iter().map(Held::Value));
                held.push(Held::Run(taken, order));
            }
        }
        let mut waiting = lock(&WAITING);
        if !waiting.contains(&(this as usize)) {
            waiting.push(this as usize);
        }
    }
    // What ran may be what another queue waits for, and what was just
    // given to the queue may be free to run already.
    release_held(false);
}

/// A submission to a queue that honours waits, list by list ([`split`]).
/// shortcut: a wait still holds its whole list, not only the commands
/// after it; and lists named twice among those held stay in one piece.
#[cfg(windows)]
fn submit_split(this: This, lists: &[This]) {
    let Some(host) = crate::host::host() else {
        return;
    };
    let by = crate::list::waits_by_list(lists);
    // Behind what the queue already holds, nothing runs now.
    let cut = if lock(&queue(this).held).is_empty() {
        (0..lists.len())
            .find(|&i| by[i].iter().any(|w| !w.met()))
            .unwrap_or(lists.len())
    } else {
        0
    };
    #[cfg(feature = "diagnostics")]
    crate::capture::op(this as usize, || {
        let named: Vec<String> = lists
            .iter()
            .map(|&l| match crate::list::host_list(l) {
                Some(h) => format!("{:#x}", std::ptr::from_ref(h) as usize),
                None => format!("title {l:?}"),
            })
            .collect();
        format!(
            "SUBMIT queue kind {:?} held {} lists {named:?} (the first {cut} run at once)",
            Some(queue(this).kind),
            cut < lists.len()
        )
    });
    if cut > 0 {
        let now: Vec<_> = lists[..cut]
            .iter()
            .filter_map(|&l| crate::list::host_list(l))
            .collect();
        host.execute(&now);
    }
    if cut < lists.len() {
        static SEEN: AtomicU64 = AtomicU64::new(0);
        if SEEN.fetch_add(1, Ordering::Relaxed) < 8 {
            tracing::info!(
                kind = queue(this).kind,
                lists = lists.len(),
                run_at_once = cut,
                waits = ?by[cut],
                "lists of a submission are held for a memory value"
            );
        }
        let rest = &lists[cut..];
        // A list's host side can be taken once.
        let twice = rest.iter().enumerate().any(|(i, l)| rest[..i].contains(l));
        let mut pieces: Vec<Held> = Vec::new();
        let mut from = cut;
        while from < lists.len() {
            // Up to the next list that waits for anything (met or not: it
            // is looked at again when its turn comes).
            let to = if twice {
                lists.len()
            } else {
                (from + 1..lists.len())
                    .find(|&i| !by[i].is_empty())
                    .unwrap_or(lists.len())
            };
            let waits: Vec<crate::list::ValueWait> = by[from..to].concat();
            pieces.extend(waits.into_iter().map(Held::Value));
            let (taken, order) = crate::list::detach(&lists[from..to]);
            pieces.push(Held::Run(taken, order));
            from = to;
        }
        lock(&queue(this).held).extend(pieces);
        let mut waiting = lock(&WAITING);
        if !waiting.contains(&(this as usize)) {
            waiting.push(this as usize);
        }
    }
    // What ran may be what another queue waits for, and what was just held
    // may be free to run already.
    release_held(false);
}

/// Adds `what()` to what the queue holds, if it holds anything (it waits
/// for a fence): whether it was added.
#[cfg(windows)]
fn hold(this: This, what: impl FnOnce() -> Held) -> bool {
    if this.is_null() {
        return false;
    }
    let mut held = lock(&queue(this).held);
    if held.is_empty() {
        return false;
    }
    held.push(what());
    true
}

/// `VICTORY_SLOW_FRAMES` (on; `0`: off; diagnostics only, nothing changes):
/// a frame under 6 fps (more than 167 ms from present to present) is counted,
/// and the first 8 and then one every 10 s are logged with what the
/// submission sender did meanwhile (`VICTORY_SUBMIT_SPLIT`): submissions
/// published and not sent, its work and the waits for it. For
/// trustno1-coder/VIctory-NVIDIA issue #4591 (SUBMIT_SPLIT on a 6-core Ryzen
/// 5600 at 100 % CPU: 11.4 % of frame lines under 6 fps), to tell such
/// stalls from others on this PC (A/B: `VICTORY_SPLIT_MIN_CORES=8`).
#[cfg(windows)]
mod slow_frames {
    use std::sync::Mutex;
    use std::time::{Duration, Instant};

    /// A frame longer than this is under 6 fps.
    const SLOW: Duration = Duration::from_micros(166_667);

    fn on() -> bool {
        static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        *ON.get_or_init(|| std::env::var_os("VICTORY_SLOW_FRAMES").is_none_or(|v| v != "0"))
    }

    /// Last present, slow frames and frames since the last line, frames
    /// logged, when the last line was.
    struct Seen {
        last: Option<Instant>,
        slow: u64,
        frames: u64,
        logged: u64,
        said: Option<Instant>,
    }

    static SEEN: Mutex<Seen> = Mutex::new(Seen {
        last: None,
        slow: 0,
        frames: 0,
        logged: 0,
        said: None,
    });

    /// Whether a frame of `took` is slow.
    pub(super) fn slow(took: Duration) -> bool {
        took > SLOW
    }

    pub(super) fn note(frame: u64) {
        if !on() {
            return;
        }
        let now = Instant::now();
        let mut s = SEEN.lock().unwrap_or_else(|e| e.into_inner());
        let Some(last) = s.last.replace(now) else {
            return;
        };
        s.frames += 1;
        let took = now - last;
        if !slow(took) {
            return;
        }
        s.slow += 1;
        if s.logged >= 8 && s.said.is_some_and(|at| now - at < Duration::from_secs(10)) {
            return;
        }
        s.logged += 1;
        let (slow_frames, frames) = (s.slow, s.frames);
        s.said = Some(now);
        s.slow = 0;
        s.frames = 0;
        drop(s);
        let sender = crate::host::split_backlog();
        tracing::info!(
            frame,
            ms = format_args!("{:.1}", took.as_secs_f64() * 1e3),
            slow_frames,
            frames,
            behind = sender.map(|s| s.0),
            sender_worked_ms = sender.map(|s| s.1 as f64 / 1e3),
            waited_for_sender_ms = sender.map(|s| s.2 as f64 / 1e3),
            "a frame under 6 fps (VICTORY_SLOW_FRAMES; slow frames and frames since the last such line; the submission sender's backlog and time since then, None without VICTORY_SUBMIT_SPLIT)"
        );
    }

    #[cfg(test)]
    mod tests {
        #[test]
        fn under_six_fps_is_slow() {
            use std::time::Duration;
            assert!(!super::slow(Duration::from_millis(100)));
            assert!(!super::slow(Duration::from_micros(166_667)));
            assert!(super::slow(Duration::from_millis(170)));
        }
    }
}

/// Without the line (`VICTORY_PAGE_MAP_ASIDE=1` on the default path, with
/// `VICTORY_SUBMIT_SPLIT`): queue `this` holds a wait for a batch of page
/// mappings on its way, so every later submission and signal of it goes
/// behind the batch ([`hold`], [`submit_split`], [`submit_cut`] all go behind
/// what the queue holds). Nothing if the batch is mapped already. Released by
/// [`release_held`] as fences, submissions and blocking fence waits look
/// (at most 10 ms apart while the title waits); a present waits for the
/// batches first. Ours, after Biskwit/VIctory-reloaded ba4528a6's line wait.
#[cfg(windows)]
fn held_value_wait(this: This, wait: crate::list::ValueWait) {
    if wait.met() {
        return;
    }
    lock(&queue(this).held).push(Held::Value(wait));
    let mut waiting = lock(&WAITING);
    if !waiting.contains(&(this as usize)) {
        waiting.push(this as usize);
    }
}

/// Runs what waiting queues hold as far as their fences have been reached
/// (`all`: all of it), each queue's in the order it was given. Called
/// where a fence may have moved: after a signal and after a submission (a
/// list's bottom-of-pipe write may be into a fence), never from inside
/// one.
#[cfg(windows)]
pub(crate) fn release_held(all: bool) {
    if behind::on() {
        // What queues stand at is looked at by the thread that runs them.
        behind::wake();
        return;
    }
    // Forced at a present: page mappings on their way aside first, so nothing
    // held behind one runs before its pages are there.
    if all && maps_aside::asked() {
        maps_aside::settled(maps_aside::Wait::AtOnce);
    }
    // One caller at a time, so a queue's submissions keep their order.
    static RELEASING: std::sync::Mutex<()> = std::sync::Mutex::new(());
    if lock(&WAITING).is_empty() {
        return;
    }
    let _looking = crate::timeline::span("looking at what queues hold");
    let _one = lock(&RELEASING);
    loop {
        let queues = lock(&WAITING).clone();
        let mut moved = false;
        for q in queues {
            // SAFETY: a live queue: one released is taken off the list.
            let held = unsafe { &(*(q as *const Queue)).held };
            let mut held = lock(held);
            loop {
                match held.first() {
                    None => break,
                    Some(&Held::Wait(fence, value))
                        if !all && crate::fence::completed(fence as This) < value =>
                    {
                        break;
                    }
                    Some(Held::Value(wait)) if !all && !value_met(wait) => break,
                    Some(_) => {}
                }
                match held.remove(0) {
                    Held::Wait(..) => {}
                    Held::Value(wait) => {
                        // Passed at a present without being met: what the
                        // queue stood at.
                        if all && !value_met(&wait) {
                            static SEEN: AtomicU64 = AtomicU64::new(0);
                            if SEEN.fetch_add(1, Ordering::Relaxed) < 16 {
                                tracing::warn!(
                                    queue = format_args!("{q:#x}"),
                                    ?wait,
                                    "a wait for a memory value was not met at a present: the queue runs on"
                                );
                            }
                        }
                    }
                    Held::Run(lists, order) => {
                        #[cfg(feature = "diagnostics")]
                        crate::capture::op(q, || {
                            format!(
                                "RUN held submission of {} lists (forced {all})",
                                order.len()
                            )
                        });
                        // Diagnostics: the part behind this one stands at
                        // waits that are met already, so the two could have
                        // been one host submission (one wait for the card,
                        // each range shaders write compared once).
                        #[cfg(feature = "diagnostics")]
                        {
                            let waits = held
                                .iter()
                                .take_while(|h| matches!(h, Held::Value(_)))
                                .count();
                            if waits > 0
                                && matches!(held.get(waits), Some(Held::Run(..)))
                                && held[..waits]
                                    .iter()
                                    .all(|h| matches!(h, Held::Value(w) if w.met()))
                            {
                                crate::copystat::add(crate::copystat::C::PartsTogether, 1);
                            }
                        }
                        if crate::host::late()
                            && let Some(host) = crate::host::host()
                        {
                            // Not waited for: the host keeps the lists
                            // until they are settled.
                            crate::host::two_queues::for_title(kind_of(q), 0, || {
                                host.execute_late(lists, order)
                            });
                        } else {
                            let ran = {
                                let runs: Vec<&crate::host::HostList> =
                                    order.iter().map(|&i| lists[i].host()).collect();
                                match crate::host::host() {
                                    Some(host) => {
                                        host.execute(&runs);
                                        true
                                    }
                                    None => false,
                                }
                            };
                            // They have run: their host lists are used again.
                            if ran {
                                crate::list::recycle(lists, &order);
                            }
                        }
                        if all {
                            #[cfg(feature = "diagnostics")]
                            crate::copystat::add(crate::copystat::C::Forced, 1);
                            static ONCE: AtomicBool = AtomicBool::new(false);
                            if !ONCE.swap(true, Ordering::Relaxed) {
                                tracing::warn!(
                                    "a queue still held a submission at a present: its fence was not reached"
                                );
                            }
                        }
                    }
                    // Behind what was sent to the card and not waited
                    // for, if anything was.
                    Held::Signal(fence, value) => {
                        if !crate::host::late_signal(fence, value) {
                            crate::fence::set(fence as This, value);
                        }
                    }
                }
                moved = true;
            }
            if held.is_empty() {
                lock(&WAITING).retain(|&w| w != q);
            }
        }
        if !moved {
            break;
        }
    }
}

/// Before a submission of ours that is waited for, or a wait for flights by
/// a thread of the title's: what the title gave its queues before goes to the
/// card first ([`behind`]).
#[cfg(windows)]
pub(crate) fn before_sync() {
    if behind::on() {
        behind::drain();
    }
}

/// Whether submissions go into the line of a thread of ours ([`behind`]).
#[cfg(windows)]
pub(crate) fn line_on() -> bool {
    behind::on()
}

/// Lists in the line may have been translated ([`crate::list::thin`]).
#[cfg(windows)]
pub(crate) fn line_moved() {
    behind::wake();
}

/// This thread does work the line waits for: it does not wait for the line.
#[cfg(windows)]
pub(crate) fn no_drain_here() {
    behind::no_drain_here();
}

/// Submissions the title made that the host has not begun ([`behind`]).
#[cfg(windows)]
pub(crate) fn queued() -> u64 {
    behind::queued()
}

/// For the frame-rate line.
#[cfg(windows)]
pub(crate) fn behind_line(frames: f64) {
    if behind::on() {
        crate::list::thin::line(frames);
        behind::line(frames);
    }
}

/// Whether a queue may pass `wait`: memory holds the value, or, with
/// submissions sent to the card without a wait (`crate::host::late`), it
/// will once those in the air have run.
#[cfg(windows)]
fn value_met(wait: &crate::list::ValueWait) -> bool {
    wait.met() || (crate::host::late() && crate::host::late_met(wait))
}

fn queue<'a>(this: This) -> &'a Queue {
    // SAFETY: called from queue methods only.
    unsafe { &*this.cast::<Queue>() }
}

pub(crate) extern "system" fn create(
    _: This,
    desc: *const QueueDesc,
    iid: *const Iid,
    out: *mut This,
) -> HRESULT {
    // SAFETY: the title passes a description (null is tolerated).
    let Some(&desc) = (unsafe { desc.as_ref() }) else {
        return E_INVALIDARG;
    };
    tracing::debug!(?desc, "command queue");
    #[cfg(windows)]
    let kind = desc.kind;
    let queue = Box::new(Queue {
        object: if crate::device::newer() {
            Object::new(&NEWER_FUNCTIONS)
        } else {
            Object::new(&FUNCTIONS)
        },
        kind: desc.kind,
        desc,
        #[cfg(windows)]
        held: Default::default(),
    });
    let made = object::hand_out(QUEUE, queue, iid, &QUEUE_IIDS, out);
    #[cfg(windows)]
    if made == S_OK
        // SAFETY: the out pointer was written.
        && let Some(&queue_at) = unsafe { out.as_ref() }
    {
        let mut kinds = lock(&KINDS);
        kinds.retain(|k| k.0 != queue_at as usize);
        kinds.push((queue_at as usize, kind));
    }
    made
}

/// The title's queues (their addresses) and their list types, for what is
/// done with a queue's submission later, on another thread, when the
/// queue may have been let go ([`kind_of`]).
#[cfg(windows)]
static KINDS: std::sync::Mutex<Vec<(usize, u32)>> = std::sync::Mutex::new(Vec::new());

/// The list type of the title's queue at `queue`, if it is one.
#[cfg(windows)]
pub(crate) fn kind_of(queue: usize) -> Option<u32> {
    lock(&KINDS).iter().find(|k| k.0 == queue).map(|k| k.1)
}

/// The console's queue description: an engine or pipe and a queue on it
/// in place of PC's priority and node mask.
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub(crate) struct QueueDescX {
    kind: u32,
    flags: u32,
    engine_or_pipe: u32,
    queue: u32,
}

/// Device method `CreateCommandQueueX`. The host picks engines itself, so
/// the queue is created as on PC.
pub(crate) extern "system" fn create_x(
    this: This,
    desc: *const QueueDescX,
    iid: *const Iid,
    out: *mut This,
) -> HRESULT {
    // SAFETY: the title passes a description (null is tolerated).
    let Some(&x) = (unsafe { desc.as_ref() }) else {
        return E_INVALIDARG;
    };
    tracing::debug!(desc = ?x, "console command queue");
    let desc = QueueDesc {
        kind: x.kind,
        priority: 0,
        flags: x.flags,
        nodes: 1,
    };
    create(this, &desc, iid, out)
}

extern "system" fn query(this: This, iid: *const Iid, out: *mut This) -> HRESULT {
    object::answer(
        QUEUE,
        iid,
        object::is(iid, &QUEUE_IIDS).then_some(this),
        out,
    )
}
extern "system" fn release(this: This) -> u32 {
    let left = object::release_boxed::<Queue>(this);
    #[cfg(windows)]
    if left == 0 {
        lock(&WAITING).retain(|&q| q != this as usize);
        lock(&KINDS).retain(|k| k.0 != this as usize);
    }
    left
}

/// Runs the lists' host lists and waits for them (decision 0007). A queue
/// that waits for a fence keeps them until the fence is reached.
extern "system" fn execute(this: This, count: u32, lists: *const This) {
    if lists.is_null() {
        return;
    }
    let _called = crate::timeline::span("the title's ExecuteCommandLists");
    #[cfg(all(windows, feature = "diagnostics"))]
    crate::timeline::title_thread();
    #[cfg(windows)]
    if let Some(host) = crate::host::host() {
        // SAFETY: the title passes `count` lists.
        let lists = unsafe { std::slice::from_raw_parts(lists, count as usize) };
        // Counted for the graphics heap's twin (nothing without it).
        crate::heap_twin::title_submits(lists);
        if behind::on() && !this.is_null() {
            behind::submit(this, lists);
            return;
        }
        if cuts() && !this.is_null() {
            submit_cut(this, lists);
            return;
        }
        if waits() && split() && !this.is_null() {
            submit_split(this, lists);
            return;
        }
        // A list that waits for a memory value not there yet: the queue
        // holds the submission, as it does behind a fence.
        if waits() && !this.is_null() {
            let unmet = crate::list::unmet_waits(lists);
            if !unmet.is_empty() {
                static SEEN: AtomicU64 = AtomicU64::new(0);
                if SEEN.fetch_add(1, Ordering::Relaxed) < 8 {
                    tracing::info!(
                        kind = queue(this).kind,
                        ?unmet,
                        "a submission is held for a memory value"
                    );
                }
                lock(&queue(this).held).extend(unmet.into_iter().map(Held::Value));
                let mut waiting = lock(&WAITING);
                if !waiting.contains(&(this as usize)) {
                    waiting.push(this as usize);
                }
            }
        }
        let kept = hold(this, || {
            let (taken, order) = crate::list::detach(lists);
            Held::Run(taken, order)
        });
        // Diagnostics: the order submissions are made in, next to the
        // commands of the frame's `ops` file (which are in recording order).
        #[cfg(feature = "diagnostics")]
        crate::capture::op(this as usize, || {
            let kind = (!this.is_null()).then(|| queue(this).kind);
            // The lists as the frame's other lines name them (their host sides).
            let named: Vec<String> = lists
                .iter()
                .map(|&l| match crate::list::host_list(l) {
                    Some(h) => format!("{:#x}", std::ptr::from_ref(h) as usize),
                    None => format!("title {l:?}"),
                })
                .collect();
            format!("SUBMIT queue kind {kind:?} held {kept} lists {named:?}")
        });
        if kept {
            return;
        }
        let host_lists: Vec<_> = lists
            .iter()
            .filter_map(|&l| crate::list::host_list(l))
            .collect();
        host.execute(&host_lists);
        crate::list::tables_done(lists);
        // What the lists wrote at the bottom of the pipe may be a fence
        // another queue waits for.
        release_held(false);
        return;
    }
    let _ = this;
    static ONCE: AtomicBool = AtomicBool::new(false);
    if !ONCE.swap(true, Ordering::Relaxed) {
        tracing::warn!(count, "command lists submitted; no host GPU runs them");
    }
}

/// The start of a present plane: frame token, then the plane's resources.
#[repr(C)]
pub(crate) struct Plane {
    token: u64,
    count: u32,
    resources: *const This,
}
/// Retail PresentX adds source-rectangle and destination pointers, a color
/// space and seven option words after the common prefix. Older callers pass
/// only the prefix for single-plane presents.
#[cfg(windows)]
#[repr(C)]
struct RetailPlane {
    prefix: Plane,
    source_rects: *const (),
    destination: *const (),
    color_space: u32,
    options: [u32; 7],
}
#[cfg(windows)]
const _: () = assert!(size_of::<RetailPlane>() == 72);

#[cfg(windows)]
fn overlay_resource(parameters: *const Plane) -> Option<This> {
    // Read only the second prefix at the 72-byte retail PresentX stride. A
    // caller using a different layout can still present its base plane safely.
    let second = parameters
        .cast::<RetailPlane>()
        .wrapping_add(1)
        .cast::<u8>();
    let mut prefix = [0; size_of::<Plane>()];
    if !crate::host::read_into(second, &mut prefix) {
        return None;
    }
    // SAFETY: the prefix has the C layout above and its bytes were copied.
    let plane = unsafe { prefix.as_ptr().cast::<Plane>().read_unaligned() };
    let mut pointer = [0; size_of::<This>()];
    if plane.count == 0
        || plane.resources.is_null()
        || !crate::host::read_into(plane.resources.cast(), &mut pointer)
    {
        return None;
    }
    let resource = usize::from_ne_bytes(pointer) as This;
    crate::resource::is_resource(resource).then_some(resource)
}
/// Submission tagged with the frame it belongs to `(count, lists, frame
/// token, flags)`; frames are paced elsewhere, so it runs as a plain one.
extern "system" fn execute_x(this: This, count: u32, lists: *const This, _token: u64, _flags: u32) {
    execute(this, count, lists);
}
/// Signal with sync settings for the top and bottom of the pipe; our
/// submissions are complete when they return, so it signals at once.
extern "system" fn signal2_x(
    this: This,
    fence: This,
    value: u64,
    _bottom: *const u8,
    _top: *const u8,
) -> HRESULT {
    signal(this, fence, value)
}
/// Markers and events only matter to profilers.
extern "system" fn marker(_: This) {}
extern "system" fn signal(this: This, fence: This, value: u64) -> HRESULT {
    if fence.is_null() {
        return E_INVALIDARG;
    }
    let _called = crate::timeline::span("the title's queue Signal");
    #[cfg(windows)]
    if behind::on() && !this.is_null() {
        behind::signal(this, fence, value);
        return S_OK;
    }
    // A queue that waits signals after what it holds.
    #[cfg(windows)]
    if hold(this, || Held::Signal(fence as usize, value)) {
        return S_OK;
    }
    // Behind the submissions sent to the card and not waited for: the
    // fence is set when they are settled.
    #[cfg(windows)]
    if crate::host::late_signal(fence as usize, value) {
        return S_OK;
    }
    let _ = this;
    crate::fence::signal(fence, value)
}
/// From here on the queue runs nothing it is given until `fence` reaches
/// `value`: how the console orders work between queues (the title's
/// compute queue waits for the depth the graphics queue draws). Our
/// submissions run when they are made, so a wait for a value already
/// reached is nothing; otherwise what the queue is given next is held
/// ([`Held`]) until a signal or a list's bottom-of-pipe write gets the
/// fence there.
extern "system" fn wait(this: This, fence: This, value: u64) -> HRESULT {
    if fence.is_null() {
        return E_INVALIDARG;
    }
    let _called = crate::timeline::span("the title's queue Wait");
    #[cfg(windows)]
    if !this.is_null() {
        let now = crate::fence::completed(fence);
        // Whether the title uses this at all (the first calls).
        {
            static CALLS: AtomicU64 = AtomicU64::new(0);
            if CALLS.fetch_add(1, Ordering::Relaxed) < 8 {
                tracing::info!(
                    kind = queue(this).kind,
                    now,
                    value,
                    "a queue is told to wait for a fence"
                );
            }
        }
        #[cfg(feature = "diagnostics")]
        crate::capture::op(this as usize, || {
            format!(
                "WAIT queue kind {} for fence {fence:?} value {value} (now {now})",
                queue(this).kind
            )
        });
        if behind::on() && waits() {
            behind::wait(this, fence, value);
            return S_OK;
        }
        let behind = {
            let mut held = lock(&queue(this).held);
            let behind = !held.is_empty() || now < value;
            if behind && waits() {
                held.push(Held::Wait(fence as usize, value));
            }
            behind
        };
        if behind {
            static SEEN: AtomicU64 = AtomicU64::new(0);
            if SEEN.fetch_add(1, Ordering::Relaxed) < 8 {
                tracing::info!(
                    kind = queue(this).kind,
                    now,
                    value,
                    held = waits(),
                    "a queue waits for a fence not reached yet"
                );
            }
        }
        if behind && waits() {
            {
                let mut waiting = lock(&WAITING);
                if !waiting.contains(&(this as usize)) {
                    waiting.push(this as usize);
                }
            }
            // The fence may have got there meanwhile.
            release_held(false);
        }
    }
    let _ = (this, value);
    S_OK
}
/// Ticks per second of GPU timestamps (see [`Written::GpuTimestamp`]).
extern "system" fn timestamp_frequency(_: This, out: *mut u64) -> HRESULT {
    if out.is_null() {
        return E_INVALIDARG;
    }
    // SAFETY: checked non-null.
    unsafe { out.write(TIMESTAMP_FREQUENCY) };
    S_OK
}
const TIMESTAMP_FREQUENCY: u64 = 100_000_000;

/// What a list's bottom-of-pipe write stores when the list has run.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Written {
    Value(u64),
    /// The GPU clock: [`TIMESTAMP_FREQUENCY`] ticks per second since the
    /// process started (our GPU work is done on the CPU's timeline).
    GpuTimestamp,
    /// The CPU's performance counter.
    SystemTimestamp,
    /// The `bytes` title memory holds at this address by then: a copy the
    /// title's list makes out of memory a dispatch of the same submission
    /// writes (`crate::list` `buffer_copy`; from FiveNine/victory-proton
    /// ae1624b6, `VICTORY_SLOT_COPY_LATE`).
    CopyOf(usize),
}

impl Written {
    /// Stores the low `bytes` (4 or 8) of the value at `at`; for
    /// [`Written::CopyOf`], `bytes` bytes copied.
    pub(crate) fn write(self, at: *mut u8, bytes: usize) {
        if let Written::CopyOf(from) = self {
            #[cfg(all(windows, feature = "diagnostics"))]
            crate::timeline::told("copied when its list had run", at as usize, 0);
            // (Title memory to title memory, through the kernel as the copy
            // at submission was; both may be shared with the title's threads.)
            #[cfg(windows)]
            crate::host::copy_mapped(at, from as *const u8, bytes, true);
            #[cfg(not(windows))]
            let _ = (at, from, bytes);
            return;
        }
        let value = match self {
            Written::Value(v) => v,
            Written::GpuTimestamp => {
                static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
                let elapsed = START.get_or_init(std::time::Instant::now).elapsed();
                let now =
                    (elapsed.as_nanos() / (1_000_000_000 / u128::from(TIMESTAMP_FREQUENCY))) as u64;
                #[cfg(all(windows, feature = "diagnostics"))]
                crate::host::spans::stamped(at as usize, now);
                as_loaded(now, at as usize, gpu_load())
            }
            Written::SystemTimestamp => system_timestamp(),
            Written::CopyOf(_) => return,
        };
        #[cfg(all(windows, feature = "diagnostics"))]
        crate::timeline::told("written when its list had run", at as usize, value);
        // SAFETY: the title names writable GPU memory (unified with ours).
        unsafe {
            if bytes == 4 {
                at.cast::<u32>().write_unaligned(value as u32);
            } else {
                at.cast::<u64>().write_unaligned(value);
            }
            #[cfg(windows)]
            windows_sys::Win32::System::Threading::WakeByAddressAll(at.cast());
        }
    }
}

/// What the title's GPU time is made to look like, in ticks
/// (`VICTORY_GPU_LOAD_MS`; unset: as it is).
///
/// The title asks for four GPU timestamps a frame, in pairs of 16 bytes, the
/// start in the second eight and the end in the first. All of them are written
/// when the frame's last submissions land, within microseconds, so every pair
/// says the card did nothing.
fn gpu_load() -> u64 {
    static LOAD: std::sync::OnceLock<u64> = std::sync::OnceLock::new();
    *LOAD.get_or_init(|| {
        let ms = std::env::var("VICTORY_GPU_LOAD_MS")
            .ok()
            .and_then(|v| v.trim().parse::<u64>().ok())
            .unwrap_or(0);
        ms * (TIMESTAMP_FREQUENCY / 1000)
    })
}

/// The timestamp written at `at` when the clock says `now`, if a pair's start
/// is to lie `load` ticks before its end.
fn as_loaded(now: u64, at: usize, load: u64) -> u64 {
    if at & 8 != 0 {
        now.saturating_sub(load).max(1)
    } else {
        now
    }
}

fn system_timestamp() -> u64 {
    #[cfg(windows)]
    {
        let mut count = 0;
        // SAFETY: a valid out pointer.
        unsafe { windows_sys::Win32::System::Performance::QueryPerformanceCounter(&mut count) };
        count as u64
    }
    #[cfg(not(windows))]
    0
}

/// Frames presented so far.
static FRAMES: AtomicU64 = AtomicU64::new(0);

#[cfg(feature = "diagnostics")]
pub(crate) fn presented() -> u64 {
    FRAMES.load(Ordering::Relaxed)
}

/// Shows the first plane's first resource in our window.
///
/// shortcut: one plane, no scaling or placement, the source expected in
/// the common state.
extern "system" fn present(
    this: This,
    planes: u32,
    plane_parameters: *const Plane,
    _parameters: *const u8,
) -> HRESULT {
    #[cfg(not(windows))]
    let _ = this;
    #[cfg(all(windows, feature = "diagnostics"))]
    crate::copystat::present_begins();
    let called = crate::timeline::span("the title's Present");
    #[cfg(all(windows, feature = "diagnostics"))]
    crate::timeline::title_thread();
    // Submissions sent to the card and not waited for are settled first,
    // and what that frees runs in its own order, before anything is forced.
    #[cfg(windows)]
    if behind::on() {
        // The present goes into the line of what the queues were given.
    } else if crate::host::late() && !crate::host::late_free_present() {
        crate::host::settle_for_present();
        release_held(false);
        crate::host::settle_for_present();
    } else if crate::host::late() {
        // The present is sent ahead too: what waits for a value a flight
        // will write runs behind that flight, and nothing is settled here.
        release_held(false);
    }
    // shortcut: what a queue still holds at a present runs now, whatever
    // its fence: a wait is not kept across frames.
    #[cfg(windows)]
    if !behind::on() {
        release_held(forces());
    }
    let frame = FRAMES.fetch_add(1, Ordering::Relaxed) + 1;
    #[cfg(windows)]
    slow_frames::note(frame);
    // `VICTORY_AHEAD_ADMIT` (trustno1-coder/VIctory-NVIDIA #2697): a sample
    // of the share waited for the card; nothing unless it is on.
    #[cfg(windows)]
    crate::texture::ahead::presented();
    if frame.is_power_of_two() {
        let (draws, dispatches) = crate::list::take_counts();
        #[cfg(windows)]
        let (drawn, dispatched) = {
            static DRAWN: AtomicU64 = AtomicU64::new(0);
            static DISPATCHED: AtomicU64 = AtomicU64::new(0);
            let since = |last: &AtomicU64, now: u64| now - last.swap(now, Ordering::Relaxed);
            (
                since(&DRAWN, crate::draw::drawn()),
                since(&DISPATCHED, crate::draw::dispatched()),
            )
        };
        #[cfg(not(windows))]
        let (drawn, dispatched) = (0, 0);
        tracing::info!(
            frame,
            draws,
            drawn,
            dispatches,
            dispatched,
            "frame presented (since the last line: draws and dispatches, and those run on the host)"
        );
        #[cfg(windows)]
        if frame >= 256 {
            let (hits, misses) = crate::shader_cache::counts();
            tracing::info!(hits, misses, "shaders from the cache and translated so far");
            // `VICTORY_EARLY_DEPTH`: what became of the console's early depth
            // test in the pixel programs translated so far.
            let [given, off, exports] = victory_shader::emit::early_depth_counts();
            if given + off + exports > 0 {
                tracing::info!(
                    given,
                    off,
                    exports,
                    "pixel programs translated so far whose console code tests depth before them: given the host's early test (VICTORY_EARLY_DEPTH=1), left with the late test (switch off), left with it as they write depth or stencil"
                );
            }
        }
    }
    #[cfg(all(windows, feature = "diagnostics"))]
    {
        crate::capture::frame_drew(frame, crate::draw::drawn());
        if crate::capture::listed(frame) {
            before_sync();
            crate::capture::dump_targets(frame);
        }
    }
    #[cfg(windows)]
    if behind::on() && !this.is_null() {
        const COPY_SOURCE: u32 = 0x800;
        let base_res = if planes > 0
            // SAFETY: the title passes `planes` plane descriptions.
            && let Some(plane) = unsafe { plane_parameters.as_ref() }
            && plane.count > 0
            && !plane.resources.is_null()
        {
            // SAFETY: the plane lists `count` resources.
            Some(unsafe { *plane.resources })
        } else {
            None
        };
        let take_copy = |resource: This| {
            crate::resource::host_copy(resource).map(|copy| {
                let state = crate::resource::host_transition(resource, COPY_SOURCE)
                    .map_or(COPY_SOURCE, |(_, before)| before);
                crate::resource::host_transition(resource, state);
                // (Lists not translated yet leave it in no state yet: the
                // one it is in when its turn in the line comes.)
                let state = if crate::list::thin::wanted() {
                    u32::MAX
                } else {
                    state
                };
                (resource as usize, copy, state)
            })
        };
        let texture = base_res.and_then(take_copy);
        let overlay = (planes > 1 && !plane_parameters.is_null())
            .then(|| overlay_resource(plane_parameters))
            .flatten()
            .filter(|&over_res| base_res != Some(over_res))
            .and_then(take_copy);
        let resource = texture.as_ref().map_or(0, |t| t.0);
        behind::present(
            this,
            texture.map(|(_, copy, state)| (copy, state)),
            overlay.map(|(_, copy, state)| (copy, state)),
            Shown { frame, resource },
        );
        called.end();
        #[cfg(feature = "diagnostics")]
        frame_ends();
        return S_OK;
    }
    #[cfg(windows)]
    if planes > 0
        // SAFETY: the title passes `planes` plane descriptions.
        && let Some(plane) = unsafe { plane_parameters.as_ref() }
        && plane.count > 0
        && !plane.resources.is_null()
        // SAFETY: the plane lists `count` resources.
        && let resource = unsafe { *plane.resources }
        && let Some(texture) = crate::resource::host_resource(resource)
        && let Some(host) = crate::host::host()
    {
        const COPY_SOURCE: u32 = 0x800;
        let state = crate::resource::host_transition(resource, COPY_SOURCE)
            .map_or(COPY_SOURCE, |(_, before)| before);
        let overlay = (planes > 1)
            .then(|| overlay_resource(plane_parameters))
            .flatten()
            .filter(|&over_res| over_res != resource)
            .and_then(|over_res| {
                crate::resource::host_resource(over_res).map(|over_tex| {
                    let over_state = crate::resource::host_transition(over_res, COPY_SOURCE)
                        .map_or(COPY_SOURCE, |(_, before)| before);
                    (over_res, over_tex, over_state)
                })
            });
        show_planes(
            texture,
            state,
            overlay.as_ref().map(|(_, tex, st)| (*tex, *st)),
            Shown {
                frame,
                resource: resource as usize,
            },
        );
        crate::resource::host_transition(resource, state);
        if let Some((over_res, _, over_state)) = overlay {
            crate::resource::host_transition(over_res, over_state);
        }
        let _ = host;
    }
    #[cfg(not(windows))]
    let _ = (planes, plane_parameters);
    called.end();
    #[cfg(all(windows, feature = "diagnostics"))]
    frame_ends();
    S_OK
}

/// Diagnostics: the title's present is over.
#[cfg(all(windows, feature = "diagnostics"))]
fn frame_ends() {
    crate::timeline::presented();
    crate::faultbook::frame();
    crate::ab::presented(|switch, was, will| {
        if switch == "VICTORY_ASYNC_SUBMIT" && was && !will {
            behind::leave();
        }
    });
}

/// The frame a present shows, and the title's resource it shows.
#[cfg(windows)]
#[derive(Clone, Copy)]
struct Shown {
    frame: u64,
    resource: usize,
}

/// Shows `texture` (with optional `overlay` plane blended over it) in our window.
#[cfg(windows)]
fn show_planes(
    texture: &windows::Win32::Graphics::Direct3D12::ID3D12Resource,
    state: u32,
    overlay: Option<(&windows::Win32::Graphics::Direct3D12::ID3D12Resource, u32)>,
    what: Shown,
) {
    let Some(host) = crate::host::host() else {
        return;
    };
    let shown = host.present_planes(texture, state, overlay, what.frame);
    #[cfg(feature = "diagnostics")]
    blinks(what.frame, what.resource as This, state, shown);
    #[cfg(not(feature = "diagnostics"))]
    let _ = (shown, what.resource);
}

/// Diagnostics: logs a presented frame that is black after one that was
/// not, with what was presented and how many draws ran since.
#[cfg(all(windows, feature = "diagnostics"))]
fn blinks(frame: u64, resource: This, state: u32, shown: Option<bool>) {
    static LAST: std::sync::Mutex<(bool, u64, u64)> = std::sync::Mutex::new((false, 0, 0));
    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    let drawn = crate::draw::drawn();
    let black = shown.unwrap_or(false);
    let draws = crate::draw::take_frame();
    if black && !last.0 {
        last.2 += 1;
        tracing::warn!(
            frame,
            resource = ?resource,
            state = format_args!("{state:#x}"),
            draws = drawn - last.1,
            copied = shown.is_some(),
            black_frames = last.2,
            levels = ?crate::capture::recent_levels(),
            "a black frame after a frame that was not"
        );
        for d in draws {
            tracing::warn!("black frame {frame}: {d}");
        }
        AFTER.store(frame + 6, Ordering::Relaxed);
    }
    // Six frames on: the levels around it (a fade or a single drop).
    static AFTER: AtomicU64 = AtomicU64::new(0);
    if AFTER.load(Ordering::Relaxed) == frame {
        tracing::warn!(frame, levels = ?crate::capture::recent_levels(), "levels after the black frame");
    }
    *last = (black, drawn, last.2);
}

/// A run of destination pages: how they are mapped (0 pool pages from
/// `start` on, 1 pool page `start` each, 2 unmapped, 3 left as they are)
/// and how many.
#[repr(C)]
pub(crate) struct PageRange {
    kind: u32,
    start: u32,
    count: u32,
}

/// The ranges mapped from a destination address on.
#[repr(C)]
pub(crate) struct PageBatch {
    destination: u64,
    count: u32,
    ranges: *const PageRange,
}

/// Bytes per mapped page.
const PAGE: u64 = 64 << 10;

/// `CopyPageMappingsBatchX(count, batches, pool, pool pages, flags)`: maps
/// pages of a pool (memory the title mapped physical pages into) at the
/// batches' addresses. The title streams textures into pool pages
/// and maps them into its tiled heap this way (title+0xf2c470, ranges of
/// one constant page or of unmapped pages). Done at once: every earlier
/// submission has run. With `VICTORY_PAGE_MAP_ASIDE=1`, by a thread of ours
/// instead ([`maps_aside`]).
extern "system" fn copy_page_mappings(
    this: This,
    count: u32,
    batches: *const PageBatch,
    pool: u64,
    pool_pages: u32,
    _flags: u32,
) -> HRESULT {
    let Some(map) = crate::resource::page_mapper() else {
        return E_INVALIDARG;
    };
    if batches.is_null() && count > 0 {
        return E_INVALIDARG;
    }
    let _called = crate::timeline::span("the title's CopyPageMappings");
    let batches = (count > 0).then(|| {
        // SAFETY: the title passes `count` batches.
        unsafe { std::slice::from_raw_parts(batches, count as usize) }
    });
    #[cfg(windows)]
    let aside = !this.is_null()
        && maps_aside::asked()
        && {
            // The line stands a queue behind a batch on its way; without it
            // (the default path, VICTORY_SUBMIT_SPLIT included) the queue's
            // held waits do ([`held_value_wait`]), when queues wait at all.
            let line = behind::on();
            let held = !line && waits();
            if !line && !held {
                static ONCE: std::sync::Once = std::sync::Once::new();
                ONCE.call_once(|| {
                    tracing::warn!(
                        "VICTORY_PAGE_MAP_ASIDE=1 needs queues that wait (not VICTORY_QUEUE_WAIT=0): page mappings are made at once"
                    )
                });
            }
            (line || held) && maps_aside::on()
        };
    #[cfg(not(windows))]
    let aside = {
        let _ = this;
        false
    };
    // Mapped here: after those still on their way aside.
    #[cfg(windows)]
    if !aside {
        maps_aside::settled(maps_aside::Wait::AtOnce);
    }
    let mut ok = true;
    let many = crate::resource::many_page_mapper();
    let gather = many.is_some() || aside;
    let mut gathered: Vec<(u64, u64, u64)> = Vec::new();
    let mut add = |to: u64, from: u64, len: u64| {
        if gather {
            gathered.push((to, from, len));
            true
        } else {
            map(to, from, len)
        }
    };
    for b in batches.into_iter().flatten() {
        if b.ranges.is_null() {
            continue;
        }
        // SAFETY: each batch holds `count` ranges.
        let ranges = unsafe { std::slice::from_raw_parts(b.ranges, b.count as usize) };
        let mut at = b.destination;
        for r in ranges {
            let len = u64::from(r.count) * PAGE;
            let inside = |pages: u32| r.start.checked_add(pages).is_some_and(|e| e <= pool_pages);
            let source = pool + u64::from(r.start) * PAGE;
            ok &= match r.kind {
                0 if inside(r.count) => add(at, source, len),
                1 if inside(1) => (0..u64::from(r.count)).all(|k| add(at + k * PAGE, source, PAGE)),
                2 => add(at, 0, len),
                3 => true,
                _ => false,
            };
            at += len;
        }
    }
    // Aside, unless a page it maps over is in the pool it maps from: the
    // pages come from the pool when the thread maps them, not when asked.
    #[cfg(windows)]
    if aside {
        if maps_aside::clear_of(&gathered, pool, u64::from(pool_pages) * PAGE) {
            if !ok {
                static ONCE: std::sync::Once = std::sync::Once::new();
                ONCE.call_once(|| {
                    tracing::warn!(
                        pool = format_args!("{pool:#x}"),
                        "a page mapping asked for pages outside its pool"
                    )
                });
            }
            let done = maps_aside::send(gathered, maps_aside::unmap_now());
            let wait = crate::list::ValueWait::at_least(maps_aside::done_at(), done);
            if behind::on() {
                behind::value_wait(this, wait);
            } else {
                held_value_wait(this, wait);
            }
            return S_OK;
        }
        maps_aside::settled(maps_aside::Wait::AtOnce);
    }
    match many {
        Some(many) => ok &= many(&gathered),
        // Gathered for going aside, and mapped here after all.
        None if gather => ok &= gathered.iter().all(|&(to, from, len)| map(to, from, len)),
        None => {}
    }
    if !ok {
        static ONCE: std::sync::Once = std::sync::Once::new();
        ONCE.call_once(|| {
            tracing::warn!(pool = format_args!("{pool:#x}"), "a page mapping failed")
        });
    }
    S_OK
}

/// `VICTORY_PAGE_MAP_ASIDE=1` (off; diagnostics builds can switch it with
/// `VICTORY_AB`; with the line, [`behind::on`], or on the default path with
/// queues that wait, `super::held_value_wait`): the title's
/// `CopyPageMappingsBatchX` returns at once and a thread of ours maps the
/// pages, batch after batch in the order asked. The queue's line stands
/// behind the batch until it is done (a wait for [`DONE`] put behind what the
/// queue has in the line): a signal the title makes after it, and every later
/// submission of that queue, comes after the pages are there, as the
/// console's queue does a page mapping in turn with its work.
///
/// From Biskwit/VIctory-reloaded ba4528a6, e4a238db, 81847822, 412ee35d (on
/// by default there since 8b99a1f5): page mappings made aside.
///
/// Until a batch is done its pages show what they showed before:
/// - the title's own mapping calls (`XMemMapPhysicalPages`, its scatter,
///   its `VirtualFree`) wait for the batches asked for before them that map
///   over or from their pages ([`settled_over`]; `VICTORY_PAGE_WAIT_ALL=1`:
///   for all of them), and `XMemFreePhysicalPages` for all of them
///   ([`settled`]): a batch maps the pool pages it was asked for, and the
///   title's later mapping of those pages comes after it;
/// - a batch that would map over its own pool is not sent aside;
/// - a fault on title memory that is not there waits for the batches on
///   their way, as long as they move on;
/// - with `VICTORY_PAGE_UNMAP_NOW=1` the pages a batch changes are unmapped
///   at once and only mapped aside, so that a title thread that touches one
///   meanwhile faults and waits instead of meeting the page it showed
///   before.
///
/// Why (upstream, i9-12900K + RTX 4090): while the camera turns, the title
/// asks for about 1,100 page unmaps and 1,100 maps a second, each 2-4 ms
/// queued for the address space's lock; its main thread waited 3-40 ms for
/// them inside this call in slow frames. Alternated launches moving: 21.9
/// -> 25.1 fps, p95 85.8 -> 52.3 ms, frames over 100 ms 51 -> 14. Not
/// measured on this PC yet.
#[cfg(windows)]
mod maps_aside {
    use std::collections::VecDeque;
    use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
    use std::sync::{Condvar, Mutex, OnceLock};
    use std::time::{Duration, Instant};

    /// A batch: its number and its ranges (`to`, `from`, bytes).
    type Batch = (u64, Vec<(u64, u64, u64)>);

    /// Batches to map, by number.
    static BATCHES: Mutex<VecDeque<Batch>> = Mutex::new(VecDeque::new());
    static MORE: Condvar = Condvar::new();
    /// The last batch asked for, and the last one mapped.
    static ASKED: AtomicU64 = AtomicU64::new(0);
    static DONE: AtomicU64 = AtomicU64::new(0);
    /// What each batch on its way maps over and from, by number: sorted,
    /// joined `[start, end)` ranges ([`settled_over`]).
    static TOUCHED: Mutex<VecDeque<(u64, Vec<(u64, u64)>)>> = Mutex::new(VecDeque::new());
    /// Held by the thread while it maps a batch (tests hold it to keep a
    /// batch on its way).
    pub(super) static HOLD: Mutex<()> = Mutex::new(());

    /// What waited for batches on their way ([`settled`]).
    #[derive(Clone, Copy)]
    pub(crate) enum Wait {
        /// A fault on title memory that was not there.
        Fault,
        /// A mapping call of the title's own.
        TitleMap,
        /// A page-mapping copy made at once.
        AtOnce,
    }

    /// Since the last line: per [`Wait`] the waits and their microseconds;
    /// then batches, ranges, the most batches on their way, waits given up
    /// (the batches did not move on for [`STILL`]), and title mapping calls
    /// looked at.
    static STATS: [AtomicU64; 11] = [const { AtomicU64::new(0) }; 11];
    const BATCHES_SENT: usize = 6;
    const RANGES: usize = 7;
    const DEEPEST: usize = 8;
    const GAVE_UP: usize = 9;
    const LOOKED: usize = 10;

    /// A wait says so (and new mappings go at once, [`fall_back`]) when no
    /// batch was done for this long; it goes on waiting while the thread
    /// lives, as held work on unmapped pages faults the GPU.
    const STILL: Duration = Duration::from_secs(2);

    /// A batch failed (also at once, range by range) or a wait found the
    /// batches still for [`STILL`]: mappings are made at once by their
    /// callers from then on ([`on`] is false).
    static FELL_BACK: AtomicBool = AtomicBool::new(false);
    /// The thread ([`started`]).
    static THREAD: OnceLock<std::thread::JoinHandle<()>> = OnceLock::new();

    fn fall_back(why: &str) {
        if !FELL_BACK.swap(true, Ordering::Relaxed) {
            tracing::warn!(
                why,
                "page mappings are made at once from now on (VICTORY_PAGE_MAP_ASIDE)"
            );
        }
    }

    thread_local! {
        static MAPPER: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    }

    /// Whether the switch asks for it (the thread not started yet).
    pub(super) fn asked() -> bool {
        #[cfg(feature = "diagnostics")]
        if let Some(on) = crate::ab::pick("VICTORY_PAGE_MAP_ASIDE") {
            return on;
        }
        static ON: OnceLock<bool> = OnceLock::new();
        *ON.get_or_init(|| std::env::var("VICTORY_PAGE_MAP_ASIDE").is_ok_and(|v| v.trim() == "1"))
    }

    /// Asked for, and the thread runs.
    pub(super) fn on() -> bool {
        asked() && started() && !FELL_BACK.load(Ordering::Relaxed)
    }

    /// `VICTORY_PAGE_WAIT_ALL=1` (off): a mapping call of the title's own
    /// waits for every batch on its way, not only for those over or from its
    /// pages ([`settled_over`]).
    fn wait_all() -> bool {
        #[cfg(feature = "diagnostics")]
        if let Some(on) = crate::ab::pick("VICTORY_PAGE_WAIT_ALL") {
            return on;
        }
        static ON: OnceLock<bool> = OnceLock::new();
        *ON.get_or_init(|| std::env::var("VICTORY_PAGE_WAIT_ALL").is_ok_and(|v| v.trim() == "1"))
    }

    /// `VICTORY_PAGE_UNMAP_NOW=1` (off): a batch's pages are unmapped when it
    /// is sent.
    pub(super) fn unmap_now() -> bool {
        #[cfg(feature = "diagnostics")]
        if let Some(on) = crate::ab::pick("VICTORY_PAGE_UNMAP_NOW") {
            return on;
        }
        static ON: OnceLock<bool> = OnceLock::new();
        *ON.get_or_init(|| std::env::var("VICTORY_PAGE_UNMAP_NOW").is_ok_and(|v| v.trim() == "1"))
    }

    /// Starts the thread, once: whether there is one.
    fn started() -> bool {
        static STARTED: OnceLock<bool> = OnceLock::new();
        *STARTED.get_or_init(|| {
            let ok = match std::thread::Builder::new()
                .name("victory-page-maps".into())
                .spawn(work)
            {
                Ok(thread) => THREAD.set(thread).is_ok(),
                Err(_) => false,
            };
            tracing::info!(
                ok,
                "page mappings are made by a thread of ours (VICTORY_PAGE_MAP_ASIDE=1)"
            );
            ok
        })
    }

    /// Runs `ranges` with the runtime's mapper: whether it did them all.
    fn run(ranges: &[(u64, u64, u64)]) -> bool {
        if ranges.is_empty() {
            return true;
        }
        match (
            crate::resource::many_page_mapper(),
            crate::resource::page_mapper(),
        ) {
            (Some(many), _) => many(ranges),
            (None, Some(map)) => ranges.iter().all(|&(to, from, len)| map(to, from, len)),
            (None, None) => false,
        }
    }

    fn work() {
        use windows_sys::Win32::System::Threading::{
            GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_ABOVE_NORMAL,
        };
        // SAFETY: this thread's own priority.
        unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_ABOVE_NORMAL) };
        MAPPER.set(true);
        let mut said = Instant::now();
        loop {
            let (number, ranges) = {
                let mut batches = BATCHES.lock().unwrap_or_else(|e| e.into_inner());
                loop {
                    match batches.pop_front() {
                        Some(batch) => break batch,
                        None => batches = MORE.wait(batches).unwrap_or_else(|e| e.into_inner()),
                    }
                }
            };
            map_batch(&ranges);
            DONE.fetch_max(number, Ordering::Release);
            super::behind::wake();
            // What it touched is no batch on its way's any more (also when no
            // mapping call of the title's looks for a while).
            {
                let mut touched = TOUCHED.lock().unwrap_or_else(|e| e.into_inner());
                while touched.front().is_some_and(|(n, _)| *n <= number) {
                    touched.pop_front();
                }
            }
            if said.elapsed() >= Duration::from_secs(5) {
                line(said.elapsed());
                said = Instant::now();
            }
        }
    }

    /// Maps a batch under [`HOLD`]. A batch the runtime's mapper refuses is
    /// mapped again at once, range by range, as without the thread (never
    /// left half done for the held work behind it); if that fails too, the
    /// thread is given up ([`fall_back`]) and the batch counts as done as a
    /// failed mapping at once does.
    fn map_batch(ranges: &[(u64, u64, u64)]) {
        let _held = HOLD.lock().unwrap_or_else(|e| e.into_inner());
        if run(ranges) {
            return;
        }
        static ONCE: std::sync::Once = std::sync::Once::new();
        ONCE.call_once(|| {
            tracing::warn!(
                "a page mapping failed aside; mapped again at once (VICTORY_PAGE_MAP_ASIDE)"
            )
        });
        let again = crate::resource::page_mapper()
            .is_some_and(|map| ranges.iter().all(|&(to, from, len)| map(to, from, len)));
        if !again {
            fall_back("a page mapping failed aside and again at once");
        }
    }

    /// The thread is gone: the batches on their way are mapped here, in
    /// order, so nothing held behind them runs on pages not there.
    fn take_over() {
        loop {
            let Some((number, ranges)) = BATCHES
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .pop_front()
            else {
                return;
            };
            map_batch(&ranges);
            DONE.fetch_max(number, Ordering::Release);
        }
    }

    /// What was done and waited for since the last line.
    fn line(over: Duration) {
        let s: [u64; 11] = std::array::from_fn(|i| STATS[i].swap(0, Ordering::Relaxed));
        let ms = |i: usize| s[i] as f64 / 1e3;
        tracing::info!(
            "page mappings made aside in the last {:.1} s (VICTORY_PAGE_MAP_ASIDE=1, VICTORY_PAGE_UNMAP_NOW={}): {} batches, {} \
             ranges, at most {} on their way; waited for them: {} faults {:.1} ms, {} title mapping calls {:.1} ms (of {} \
             looked at), {} copies made at once {:.1} ms; {} waits given up",
            over.as_secs_f64(),
            u8::from(unmap_now()),
            s[BATCHES_SENT],
            s[RANGES],
            s[DEEPEST],
            s[0],
            ms(1),
            s[2],
            ms(3),
            s[LOOKED],
            s[4],
            ms(5),
            s[GAVE_UP]
        );
    }

    /// Whether no page `ranges` map over (`to`, bytes) lies in the pool
    /// `[pool, pool + bytes)` they map from.
    pub(super) fn clear_of(ranges: &[(u64, u64, u64)], pool: u64, bytes: u64) -> bool {
        ranges
            .iter()
            .all(|&(to, _, len)| to.saturating_add(len) <= pool || to >= pool.saturating_add(bytes))
    }

    /// Hands `ranges` (`to`, `from`, bytes; `from` 0 unmaps) to the thread:
    /// the number [`DONE`] reaches once they are mapped. With `unmap`
    /// ([`unmap_now`]), their pages are unmapped first, here.
    pub(super) fn send(ranges: Vec<(u64, u64, u64)>, unmap: bool) -> u64 {
        started();
        let ranges = if unmap {
            let gone: Vec<(u64, u64, u64)> =
                ranges.iter().map(|&(to, _, len)| (to, 0, len)).collect();
            // After the batches before: one of them may map these pages.
            settled(Wait::AtOnce);
            // (Under the thread's lock: it may take a batch another thread
            // sent meanwhile.)
            let unmapped = {
                let _held = HOLD.lock().unwrap_or_else(|e| e.into_inner());
                run(&gone)
            };
            if !unmapped {
                static ONCE: std::sync::Once = std::sync::Once::new();
                ONCE.call_once(|| {
                    tracing::warn!("a page unmapping failed (VICTORY_PAGE_UNMAP_NOW)")
                });
            }
            ranges.into_iter().filter(|r| r.1 != 0).collect()
        } else {
            ranges
        };
        STATS[RANGES].fetch_add(ranges.len() as u64, Ordering::Relaxed);
        STATS[BATCHES_SENT].fetch_add(1, Ordering::Relaxed);
        let touched = touched(&ranges);
        let mut batches = BATCHES.lock().unwrap_or_else(|e| e.into_inner());
        let number = ASKED.fetch_add(1, Ordering::Relaxed) + 1;
        TOUCHED
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push_back((number, touched));
        batches.push_back((number, ranges));
        STATS[DEEPEST].fetch_max(batches.len() as u64, Ordering::Relaxed);
        MORE.notify_one();
        number
    }

    /// The pages `ranges` map over and from: sorted, joined `[start, end)`.
    fn touched(ranges: &[(u64, u64, u64)]) -> Vec<(u64, u64)> {
        let mut all: Vec<(u64, u64)> = ranges
            .iter()
            .flat_map(|&(to, from, len)| {
                [
                    Some((to, to + len)),
                    (from != 0).then_some((from, from + len)),
                ]
            })
            .flatten()
            .collect();
        all.sort_unstable();
        let mut joined: Vec<(u64, u64)> = Vec::with_capacity(all.len());
        for (start, end) in all {
            match joined.last_mut() {
                Some(last) if start <= last.1 => last.1 = last.1.max(end),
                _ => joined.push((start, end)),
            }
        }
        joined
    }

    /// A mapping call of the title's own over `spans` (`[start, end)`):
    /// waits until the last batch on its way that maps over or from any of
    /// them is mapped, and for none other (a title that waits for the
    /// copy's fence before it uses those pages again never meets one).
    /// Whether it waited.
    pub(crate) fn settled_over(spans: &[(u64, u64)]) -> bool {
        if DONE.load(Ordering::Acquire) >= ASKED.load(Ordering::Acquire) || MAPPER.get() {
            return false;
        }
        STATS[LOOKED].fetch_add(1, Ordering::Relaxed);
        if wait_all() {
            return settled(Wait::TitleMap);
        }
        let last = {
            let mut touched = TOUCHED.lock().unwrap_or_else(|e| e.into_inner());
            let done = DONE.load(Ordering::Acquire);
            while touched.front().is_some_and(|(number, _)| *number <= done) {
                touched.pop_front();
            }
            touched
                .iter()
                .rev()
                .find(|(_, pages)| {
                    spans
                        .iter()
                        .any(|&(start, end)| overlaps(pages, start, end))
                })
                .map(|(number, _)| *number)
        };
        last.is_some_and(|last| until(last, Wait::TitleMap))
    }

    /// Whether sorted, joined `pages` hold any of `[start, end)`.
    fn overlaps(pages: &[(u64, u64)], start: u64, end: u64) -> bool {
        let i = pages.partition_point(|&(_, e)| e <= start);
        pages.get(i).is_some_and(|&(s, _)| s < end)
    }

    /// Where [`DONE`] is, for the line's wait.
    pub(super) fn done_at() -> u64 {
        DONE.as_ptr() as u64
    }

    /// Waits until the batches asked for so far are mapped (not on the
    /// thread itself; given up once none was done for [`STILL`]): whether
    /// any was on its way. Allocates nothing and takes no lock: called from
    /// the fault handler.
    pub(crate) fn settled(why: Wait) -> bool {
        until(ASKED.load(Ordering::Acquire), why)
    }

    /// Waits as [`settled`] does until batch `asked` is mapped: whether it
    /// was on its way.
    fn until(asked: u64, why: Wait) -> bool {
        let mut done = DONE.load(Ordering::Acquire);
        if done >= asked || MAPPER.get() {
            return false;
        }
        let began = Instant::now();
        let mut moved = began;
        let mut spins = 0u32;
        let mut still = false;
        while done < asked {
            if moved.elapsed() >= STILL {
                if !still {
                    still = true;
                    STATS[GAVE_UP].fetch_add(1, Ordering::Relaxed);
                    fall_back("the batches did not move on for 2 s");
                }
                // Held work must not run on pages not mapped yet: map them
                // here if the thread is gone, else wait on.
                if THREAD.get().is_none_or(|t| t.is_finished()) {
                    take_over();
                }
            }
            spins += 1;
            if spins < 1000 {
                std::thread::yield_now();
            } else {
                std::thread::sleep(Duration::from_millis(1));
            }
            let now = DONE.load(Ordering::Acquire);
            if now != done {
                (done, moved) = (now, Instant::now());
            }
        }
        let i = why as usize * 2;
        STATS[i].fetch_add(1, Ordering::Relaxed);
        STATS[i + 1].fetch_add(began.elapsed().as_micros() as u64, Ordering::Relaxed);
        true
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        /// Batches handed aside get numbers in turn, and the line's wait for
        /// the last of them is met once `settled` has returned.
        #[test]
        fn the_line_waits_for_the_batches_handed_aside() {
            assert!(started());
            let numbers: Vec<u64> = (0..3).map(|_| send(Vec::new(), false)).collect();
            assert!(numbers.windows(2).all(|w| w[1] == w[0] + 1));
            let wait = crate::list::ValueWait::at_least(done_at(), numbers[2]);
            settled(Wait::AtOnce);
            assert!(DONE.load(Ordering::Acquire) >= numbers[2]);
            assert!(wait.met());
            assert!(!crate::list::ValueWait::at_least(done_at(), u64::MAX).met());
        }

        /// What a batch maps over and from, joined; and what meets it.
        #[test]
        fn a_batch_touches_the_pages_it_maps_over_and_from() {
            const P: u64 = 64 << 10;
            let pages = touched(&[(10 * P, P, 2 * P), (12 * P, 3 * P, P), (20 * P, 0, P)]);
            assert_eq!(pages, [(P, 4 * P), (10 * P, 13 * P), (20 * P, 21 * P)]);
            assert!(overlaps(&pages, 3 * P, 4 * P));
            assert!(overlaps(&pages, 12 * P + 1, 12 * P + 2));
            assert!(overlaps(&pages, 0, 30 * P));
            assert!(!overlaps(&pages, 4 * P, 10 * P));
            assert!(!overlaps(&pages, 13 * P, 20 * P));
            assert!(!overlaps(&pages, 21 * P, 22 * P));
        }

        /// A batch that maps over its own pool does not go aside.
        #[test]
        fn a_batch_over_its_own_pool_is_not_sent_aside() {
            const P: u64 = 64 << 10;
            let pool = 0x10_0000_0000;
            assert!(clear_of(
                &[(pool - P, pool, P), (pool + 4 * P, pool + P, 2 * P)],
                pool,
                4 * P
            ));
            assert!(!clear_of(&[(pool + 3 * P, pool, P)], pool, 4 * P));
            assert!(!clear_of(&[(pool - P, pool, 2 * P)], pool, 4 * P));
        }
    }
}

/// [`maps_aside::settled`] for a fault on title memory that was not there
/// (`crate::watch`).
#[cfg(windows)]
pub(crate) fn maps_settled() -> bool {
    maps_aside::settled(maps_aside::Wait::Fault)
}

/// [`maps_aside::settled`] for a mapping call of the title's own whose pages
/// are not known: after every batch asked for before it
/// (`VICTORY_PAGE_MAP_ASIDE`; nothing to wait for without it).
#[cfg(windows)]
pub fn pages_aside_settled() {
    maps_aside::settled(maps_aside::Wait::TitleMap);
}

/// [`maps_aside::settled_over`] for a mapping call of the title's own over
/// `spans` (`[start, end)`): after the batches asked for before it that map
/// over or from those pages, so that a batch maps the pages its pool showed
/// when it was asked for.
#[cfg(windows)]
pub fn pages_aside_settled_over(spans: &[(u64, u64)]) {
    maps_aside::settled_over(spans);
}

/// The ranges (`to`, `from`, bytes) a page-mapping copy asks for, made aside
/// as with `VICTORY_PAGE_MAP_ASIDE=1` (tests of the runtime's side; `unmap`:
/// as with `VICTORY_PAGE_UNMAP_NOW=1`): the batch's number.
#[cfg(windows)]
#[doc(hidden)]
pub fn map_pages_aside(ranges: Vec<(u64, u64, u64)>, unmap: bool) -> u64 {
    maps_aside::send(ranges, unmap)
}

/// Keeps the batches handed aside on their way while held (tests).
#[cfg(windows)]
#[doc(hidden)]
pub fn hold_pages_aside() -> std::sync::MutexGuard<'static, ()> {
    maps_aside::HOLD.lock().unwrap_or_else(|e| e.into_inner())
}

/// Whether batch `number` handed aside is mapped (tests).
#[cfg(windows)]
#[doc(hidden)]
pub fn pages_aside_done(number: u64) -> bool {
    crate::list::ValueWait::at_least(maps_aside::done_at(), number).met()
}

extern "system" fn desc(this: This, out: *mut QueueDesc) {
    if !out.is_null() {
        // SAFETY: checked non-null; the title passes room for a description.
        unsafe { out.write(queue(this).desc) };
    }
}

/// The queue methods by their slot in older titles' queues (the 2020-era
/// layout): IUnknown 3, object 4, device child 1, queue 26 (12 as on PC,
/// then console ones).
const METHODS: [(usize, *const ()); 15] = [
    (0, query as *const ()),
    (2, release as *const ()),
    (7, object::parent_device as *const ()), // 0x38
    (10, execute as *const ()),              // 0x50
    (11, marker as *const ()),               // 0x58 set marker
    (12, marker as *const ()),               // 0x60 begin event
    (13, marker as *const ()),               // 0x68 end event
    (14, signal as *const ()),               // 0x70
    (15, wait as *const ()),                 // 0x78
    (16, timestamp_frequency as *const ()),  // 0x80
    (26, desc as *const ()),                 // 0xd0
    (29, copy_page_mappings as *const ()),   // 0xe8 page mapping batch
    (30, present as *const ()),              // 0xf0
    (33, execute_x as *const ()),            // 0x108
    (32, signal2_x as *const ()),            // 0x100
];

/// Newer titles' queues have two more methods before Signal, which moved
/// from 0x70 to 0x80: every slot from 0x70 on is two later (taken here as
/// starting exactly at 0x70, the methods before it kept in place).
/// Inferred from the title's calls: Signal 0x80 `(fence,
/// value)`, timestamp frequency 0x90 (title+0x24841a6), suspend and resume
/// 0xb8/0xc0, PresentX 0x100, the frame-token submission 0x118 `(count,
/// lists, token, flags)` (title+0x24821dd).
const fn newer_slot(slot: usize) -> usize {
    if slot >= 14 { slot + 2 } else { slot }
}

const fn queue_table(newer: bool) -> [*const (); 36] {
    let mut f = object::d3d12_object(object::missing_table::<QUEUE, 36>());
    let mut i = 0;
    while i < METHODS.len() {
        let (slot, method) = METHODS[i];
        f[if newer { newer_slot(slot) } else { slot }] = method;
        i += 1;
    }
    f
}

static FUNCTIONS: Table<36> = Table(queue_table(false));
static NEWER_FUNCTIONS: Table<36> = Table(queue_table(true));

#[cfg(test)]
mod tests {
    use super::*;
    use crate::object::slot;

    /// Where a queue's signal is: newer layouts have it two slots later.
    /// Another test may switch layouts while this one runs, so the queue's
    /// own table decides.
    fn signal_slot(q: This) -> usize {
        // SAFETY: one of our queues; its first field is the table.
        let table = unsafe { *q.cast::<*const *const ()>() };
        if table == NEWER_FUNCTIONS.0.as_ptr() {
            0x80
        } else {
            0x70
        }
    }

    #[test]
    fn queue_signals_complete_at_once() {
        let null = std::ptr::null();
        let desc = QueueDesc {
            kind: 0,
            priority: 0,
            flags: 0,
            nodes: 0,
        };
        let mut q = null;
        assert_eq!(create(null, &desc, &QUEUE_IIDS[0], &mut q), S_OK);
        // SAFETY: the title reads the type at +0x10.
        assert_eq!(unsafe { q.cast::<u8>().add(0x10).cast::<u32>().read() }, 0);
        let mut fence = null;
        let fence_iid = &crate::fence::FENCE_IIDS[0];
        assert_eq!(
            crate::fence::create(null, 0, 0, fence_iid, &mut fence),
            S_OK
        );
        let signal = slot::<extern "system" fn(This, This, u64) -> HRESULT>(q, signal_slot(q));
        assert_eq!(signal(q, fence, 7), S_OK);
        assert_eq!(
            slot::<extern "system" fn(This) -> u64>(fence, 0x40)(fence),
            7
        );
        assert_eq!(slot::<extern "system" fn(This) -> u32>(q, 0x10)(q), 0);
    }

    /// The title's compute queue: `{COMPUTE, 0, pipe 1, queue 0}`.
    #[test]
    fn console_queues_are_created_as_on_pc() {
        let null = std::ptr::null();
        let desc = QueueDescX {
            kind: 2,
            flags: 0,
            engine_or_pipe: 1,
            queue: 0,
        };
        let mut q = null;
        assert_eq!(create_x(null, &desc, &QUEUE_IIDS[0], &mut q), S_OK);
        assert_eq!(queue(q).desc.kind, 2);
        let none = std::ptr::null();
        assert_eq!(create_x(null, none, &QUEUE_IIDS[0], &mut q), E_INVALIDARG);
    }

    #[test]
    fn newer_queues_have_their_methods_two_slots_later() {
        let (old, new) = (queue_table(false), queue_table(true));
        assert_eq!(old[10], new[10]); // submission stays at 0x50
        assert_eq!(old[14], new[16]); // signal 0x70 → 0x80
        assert_eq!(old[30], new[32]); // present 0xf0 → 0x100
        assert_eq!(new[35], execute_x as *const ()); // 0x118
    }

    #[test]
    fn a_pair_of_timestamps_shows_the_load_it_is_given() {
        let (start, end) = (0xd0419_6698, 0xd0419_6690);
        assert_eq!(
            as_loaded(5_000_000, end, 4_000_000) - as_loaded(5_000_000, start, 4_000_000),
            4_000_000
        );
        assert_eq!(as_loaded(5_000_000, start, 0), 5_000_000);
        assert_eq!(as_loaded(5, start, 100), 1);
    }

    #[test]
    fn timestamps_and_values_are_written() {
        let mut at = [0u64; 2];
        Written::Value(0x1_0000_0002).write(at.as_mut_ptr().cast(), 4);
        assert_eq!(at[0], 2);
        Written::GpuTimestamp.write(at[1..].as_mut_ptr().cast(), 8);
        let first = at[1];
        std::thread::sleep(std::time::Duration::from_millis(2));
        Written::GpuTimestamp.write(at[1..].as_mut_ptr().cast(), 8);
        assert!(at[1] > first);
    }
}
