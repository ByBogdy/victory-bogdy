//! `BOGDY_SUBMIT_TIMES=1` (v1.4, default off): where the time of
//! `Host::submit` goes on the thread that runs it, in milliseconds per
//! presented frame, logged every [`EVERY`] frames. It separates the
//! driver's `ExecuteCommandLists` (of the title's lists and of the layer's
//! own) from the layer's other host calls, from waits (the submission
//! lock, landings, the card) and from the rest, which is the layer's own
//! work. Then the same submissions stage by stage. Off: one flag read at
//! each place.

use std::cell::Cell;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::time::Instant;

use crate::submitzones::Place;

pub(crate) fn on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| crate::lean::on_off(bogdy_core::switches::var("BOGDY_SUBMIT_TIMES").as_deref(), false))
}

/// Frames between two lines.
const EVERY: u64 = 300;

/// What a stretch of a submission is counted as.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum What {
    /// All of `Host::submit`.
    Total,
    /// `ExecuteCommandLists` of the title's lists.
    TitleLists,
    /// `ExecuteCommandLists` of the layer's own lists.
    OwnLists,
    /// A host call of the layer's, with the lists sent inside it.
    Host,
    /// Lists sent inside a host call (taken off [`What::Host`]).
    ListsInHost,
    /// The submission lock, landings, the card.
    Wait,
}

const WHATS: usize = 6;
/// The stages of `Host::submit`: [`Place::Lock`] to [`Place::Sync`].
const STAGES: usize = Place::Sync as usize + 1;
const STAGE_NAMES: [&str; STAGES] = [
    "lock", "plan", "blocked", "sweep", "begin", "ask-once", "steps", "preludes", "flush", "snapshots",
    "pieces", "tex-mips", "tex-drain", "tex-flips", "bufobj", "small", "card-before", "execute", "after", "sync",
];

/// Nanoseconds since the last line.
static NS: [AtomicU64; WHATS] = [const { AtomicU64::new(0) }; WHATS];
static STAGE_NS: [AtomicU64; STAGES] = [const { AtomicU64::new(0) }; STAGES];
static SUBMISSIONS: AtomicU64 = AtomicU64::new(0);

thread_local! {
    /// The stage of the submission this thread is in, and since when.
    static STAGE: Cell<Option<(usize, Instant)>> = const { Cell::new(None) };
    static IN_HOST: Cell<bool> = const { Cell::new(false) };
    static IN_WAIT: Cell<bool> = const { Cell::new(false) };
    static TITLE: Cell<bool> = const { Cell::new(false) };
}

fn add(what: What, since: Instant) {
    NS[what as usize].fetch_add(since.elapsed().as_nanos() as u64, Relaxed);
}

/// A submission being timed.
pub(crate) struct Submission(Instant, Option<(usize, Instant)>);

/// This thread enters `Host::submit`.
pub(crate) fn submission() -> Option<Submission> {
    if !on() {
        return None;
    }
    let now = Instant::now();
    SUBMISSIONS.fetch_add(1, Relaxed);
    Some(Submission(now, STAGE.replace(Some((Place::Lock as usize, now)))))
}

fn end_stage(next: Option<(usize, Instant)>) {
    if let Some((stage, since)) = STAGE.replace(next) {
        STAGE_NS[stage].fetch_add(since.elapsed().as_nanos() as u64, Relaxed);
    }
}

impl Drop for Submission {
    fn drop(&mut self) {
        add(What::Total, self.0);
        end_stage(self.1);
    }
}

/// The submission's next stage (outside a submission: nothing).
pub(crate) fn to(place: Place) {
    if on() && (place as usize) < STAGES && STAGE.get().is_some() {
        end_stage(Some((place as usize, Instant::now())));
    }
}

/// A host call or a wait inside a submission, until it goes.
pub(crate) struct Timed(Option<(What, Instant)>);

/// Times a [`What::Host`] or [`What::Wait`]; the outermost of a kind only.
pub(crate) fn timed(what: What) -> Timed {
    let flag = if what == What::Wait { &IN_WAIT } else { &IN_HOST };
    if !on() || STAGE.get().is_none() || flag.replace(true) {
        return Timed(None);
    }
    Timed(Some((what, Instant::now())))
}

impl Drop for Timed {
    fn drop(&mut self) {
        if let Some((what, since)) = self.0 {
            if what == What::Wait { &IN_WAIT } else { &IN_HOST }.set(false);
            add(what, since);
        }
    }
}

/// `f` sends the title's lists.
pub(crate) fn title<R>(f: impl FnOnce() -> R) -> R {
    let was = TITLE.replace(true);
    let out = f();
    TITLE.set(was);
    out
}

/// `f`, one `ExecuteCommandLists`.
pub(crate) fn execute(f: impl FnOnce()) {
    if !on() || STAGE.get().is_none() {
        return f();
    }
    let since = Instant::now();
    f();
    add(if TITLE.get() { What::TitleLists } else { What::OwnLists }, since);
    if IN_HOST.get() {
        add(What::ListsInHost, since);
    }
}

/// The shares of the sums `ns`, in the line's order: total, title lists,
/// own lists, other host calls, waits, the layer's own work.
fn shares(ns: [u64; WHATS]) -> [u64; 6] {
    let [total, title, own, host, inside, wait] = ns;
    let other = host.saturating_sub(inside);
    [total, title, own, other, wait, total.saturating_sub(title + own + other + wait)]
}

/// A call of the title's, as its own thread sees it (stage E0 of the async
/// submission design).
#[derive(Clone, Copy)]
pub(crate) enum Call {
    Execute,
    Signal,
    Wait,
    Present,
    /// `SetEventOnCompletion` on one of the title's fences.
    FenceWait,
}

const CALLS: usize = 5;
const CALL_NAMES: [&str; CALLS] = ["execute", "signal", "wait", "present", "fence wait"];
static CALL_NS: [AtomicU64; CALLS] = [const { AtomicU64::new(0) }; CALLS];
/// By the call that came next on the thread after an execute: how often, and
/// the time between the two.
static NEXT: [AtomicU64; CALLS] = [const { AtomicU64::new(0) }; CALLS];
static NEXT_NS: [AtomicU64; CALLS] = [const { AtomicU64::new(0) }; CALLS];

thread_local! {
    /// When this thread's last execute returned, until its next call.
    static EXECUTED: Cell<Option<Instant>> = const { Cell::new(None) };
}

/// A title call being timed, until it goes.
pub(crate) struct Titles(Option<(Call, Instant)>);

pub(crate) fn call(call: Call) -> Titles {
    if !on() {
        return Titles(None);
    }
    let now = Instant::now();
    if let Some(since) = EXECUTED.take() {
        NEXT[call as usize].fetch_add(1, Relaxed);
        NEXT_NS[call as usize].fetch_add(now.duration_since(since).as_nanos() as u64, Relaxed);
    }
    Titles(Some((call, now)))
}

impl Drop for Titles {
    fn drop(&mut self) {
        if let Some((call, since)) = self.0 {
            CALL_NS[call as usize].fetch_add(since.elapsed().as_nanos() as u64, Relaxed);
            if matches!(call, Call::Execute) {
                EXECUTED.set(Some(Instant::now()));
            }
        }
    }
}

/// The title presented: every [`EVERY`]th time, the line.
pub(crate) fn presented() {
    static FRAMES: AtomicU64 = AtomicU64::new(0);
    if !on() || !(FRAMES.fetch_add(1, Relaxed) + 1).is_multiple_of(EVERY) {
        return;
    }
    let ms = |ns: u64| format!("{:.2}", ns as f64 / 1e6 / EVERY as f64);
    let [total, title, own, other, wait, ours] = shares(std::array::from_fn(|i| NS[i].swap(0, Relaxed))).map(ms);
    let stages: Vec<String> = (0..STAGES).map(|i| format!("{} {}", STAGE_NAMES[i], ms(STAGE_NS[i].swap(0, Relaxed)))).collect();
    tracing::info!(
        "submit times, ms/frame over {EVERY} frames ({} submissions/frame): total {total} = driver ECL title {title} + driver ECL own {own} + other host calls {other} + waits {wait} + ours {ours}; stages: {}",
        SUBMISSIONS.swap(0, Relaxed) / EVERY,
        stages.join(", ")
    );
    let calls: Vec<String> = (0..CALLS).map(|i| format!("{} {}", CALL_NAMES[i], ms(CALL_NS[i].swap(0, Relaxed)))).collect();
    let next: Vec<String> = (0..CALLS)
        .map(|i| {
            let (n, ns) = (NEXT[i].swap(0, Relaxed), NEXT_NS[i].swap(0, Relaxed));
            format!("{} {n} after {:.2} ms", CALL_NAMES[i], ns as f64 / 1e6 / n.max(1) as f64)
        })
        .collect();
    tracing::info!(
        "submit times, in the title's calls, ms/frame over its threads: {}; the call after an execute: {}",
        calls.join(", "),
        next.join(", ")
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_take_driver_and_waits_off_the_total() {
        // total, title lists, own lists, host calls, lists inside them, waits.
        assert_eq!(shares([100, 20, 5, 40, 25, 10]), [100, 20, 5, 15, 10, 50]);
        assert_eq!(shares([1, 2, 0, 0, 0, 0])[5], 0);
    }

    #[test]
    fn should_name_every_stage() {
        assert_eq!(STAGE_NAMES[Place::Lock as usize], "lock");
        assert_eq!(STAGE_NAMES[Place::Execute as usize], "execute");
        assert_eq!(STAGE_NAMES[Place::TextureSend as usize], "tex-mips");
        assert_eq!(STAGE_NAMES[Place::TextureDrain as usize], "tex-drain");
        assert_eq!(STAGE_NAMES[Place::TextureFlips as usize], "tex-flips");
        assert_eq!(STAGE_NAMES[Place::BufObjSend as usize], "bufobj");
        assert_eq!(STAGE_NAMES[Place::SmallSend as usize], "small");
        assert_eq!(STAGE_NAMES[Place::Sync as usize], "sync");
    }
}
