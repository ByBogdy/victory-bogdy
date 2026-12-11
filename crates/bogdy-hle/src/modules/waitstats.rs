//! `BOGDY_WAIT_STATS=1` (off unless set; read at start): what the title's
//! waits on kernel objects (`WaitForSingleObject[Ex]`,
//! `WaitForMultipleObjects[Ex]`, `SignalObjectAndWait`) do, by the place in
//! the title that calls them and the role of the thread that waits.
//!
//! Each wait is counted in a fixed table keyed by its caller's offset in the
//! title (`title+0x..`; 0 = a caller outside the title), the waiting
//! thread's role and the call: calls, how it asked (timeout 0, finite,
//! INFINITE), how it ended (signaled, timed out, other) and the time it
//! spent inside the host's wait. Every 10 s a thread writes a line per role,
//! the 10 places with the most calls per second and the main thread's own
//! top places, and resets the counts.
//!
//! Costs, only when on: two clock reads, a thread-local read and a few
//! relaxed atomic adds per wait. Off, the wait hooks are not even installed
//! unless `BOGDY_WAIT_SPIN_US` asks for them, and then they are the V2.0 ones.
//!
//! The question it answers (V2.1 plan): does the title's main thread wait
//! on its recording threads (a few places, INFINITE/finite, long waited
//! time) or poll (timeout 0, many calls) - which decides deferred lists.
//!
//! V2.1 core W1: the cut by role - the title's main thread (`title-main`),
//! its recording threads (those it places on console processors 8 to 12,
//! `placement`), any other - and the multiple-object and signal-and-wait
//! calls.

use std::cell::Cell;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::WAIT_TIMEOUT;

/// Places the table keeps; a place that finds no slot is summed in `LOST`.
const SLOTS: usize = 1024;
/// How far a place looks for its slot.
const PROBES: usize = 32;
/// Seconds between report lines.
const EVERY: Duration = Duration::from_secs(10);
/// Places per report line.
const TOP: usize = 10;
/// The main thread's own places per report line.
const TOP_MAIN: usize = 5;

/// Who waits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Role {
    Other = 0,
    Main = 1,
    Recorder = 2,
}

impl Role {
    const ALL: [Role; 3] = [Role::Main, Role::Recorder, Role::Other];

    fn from_bits(bits: u32) -> Self {
        match bits {
            1 => Role::Main,
            2 => Role::Recorder,
            _ => Role::Other,
        }
    }

    fn name(self) -> &'static str {
        match self {
            Role::Main => "main",
            Role::Recorder => "recorder",
            Role::Other => "other",
        }
    }
}

/// Which wait call.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Api {
    Single = 0,
    Multiple = 1,
    SignalAndWait = 2,
}

impl Api {
    fn from_bits(bits: u32) -> Self {
        match bits {
            1 => Api::Multiple,
            2 => Api::SignalAndWait,
            _ => Api::Single,
        }
    }

    fn name(self) -> &'static str {
        match self {
            Api::Single => "",
            Api::Multiple => " wfmo",
            Api::SignalAndWait => " soaw",
        }
    }
}

/// A key's low 28 bits: the place + 1 ([`FAR`]: past them); then 2 bits of
/// role and 2 of call. Never 0.
const PLACE_BITS: u32 = 28;
const FAR: u32 = (1 << PLACE_BITS) - 1;

fn key_of(place: usize, role: Role, api: Api) -> u32 {
    let place = u32::try_from(place).ok().and_then(|p| p.checked_add(1)).filter(|&p| p < FAR).unwrap_or(FAR);
    place | ((role as u32) << PLACE_BITS) | ((api as u32) << (PLACE_BITS + 2))
}

/// The place, role and call of a key.
fn parts_of(key: u32) -> (usize, Role, Api) {
    let place = key & FAR;
    let place = if place == FAR { usize::MAX } else { (place - 1) as usize };
    (place, Role::from_bits((key >> PLACE_BITS) & 3), Api::from_bits(key >> (PLACE_BITS + 2)))
}

/// The title's main thread (0: not known).
static MAIN_THREAD: AtomicU32 = AtomicU32::new(0);
/// The title's recording threads (0: free).
static RECORDERS: [AtomicU32; 32] = [const { AtomicU32::new(0) }; 32];
/// Moves when a role is learnt, so threads look theirs up again.
static ROLES_SEEN: AtomicU32 = AtomicU32::new(1);

thread_local! {
    /// This thread's role, as of [`ROLES_SEEN`].
    static ROLE: Cell<(u32, Role)> = const { Cell::new((0, Role::Other)) };
}

fn current_thread_id() -> u32 {
    // SAFETY: no arguments.
    unsafe { windows_sys::Win32::System::Threading::GetCurrentThreadId() }
}

/// The calling thread is the title's main thread. Nothing unless on.
pub(crate) fn main_thread() {
    if on() {
        MAIN_THREAD.store(current_thread_id(), Relaxed);
        ROLES_SEEN.fetch_add(1, Relaxed);
    }
}

/// `thread` is one of the title's recording threads. Nothing unless on.
pub(crate) fn recorder(thread: u32) {
    if thread == 0 || !on() {
        return;
    }
    if RECORDERS.iter().any(|r| r.load(Relaxed) == thread) {
        return;
    }
    if RECORDERS.iter().any(|r| r.compare_exchange(0, thread, Relaxed, Relaxed).is_ok()) {
        ROLES_SEEN.fetch_add(1, Relaxed);
    }
}

fn role_of(thread: u32) -> Role {
    if thread == 0 {
        Role::Other
    } else if thread == MAIN_THREAD.load(Relaxed) {
        Role::Main
    } else if RECORDERS.iter().any(|r| r.load(Relaxed) == thread) {
        Role::Recorder
    } else {
        Role::Other
    }
}

/// The calling thread's role (a thread-local read while no role was learnt).
fn role() -> Role {
    let seen = ROLES_SEEN.load(Relaxed);
    ROLE.with(|cell| {
        let (at, role) = cell.get();
        if at == seen {
            return role;
        }
        let role = role_of(current_thread_id());
        cell.set((seen, role));
        role
    })
}

/// What the table keeps per caller.
struct Slot {
    /// [`key_of`] the caller, role and call (0: free).
    key: AtomicU32,
    calls: AtomicU64,
    zero: AtomicU64,
    finite: AtomicU64,
    infinite: AtomicU64,
    signaled: AtomicU64,
    timed_out: AtomicU64,
    other: AtomicU64,
    nanos: AtomicU64,
}

impl Slot {
    const fn new() -> Self {
        Self {
            key: AtomicU32::new(0),
            calls: AtomicU64::new(0),
            zero: AtomicU64::new(0),
            finite: AtomicU64::new(0),
            infinite: AtomicU64::new(0),
            signaled: AtomicU64::new(0),
            timed_out: AtomicU64::new(0),
            other: AtomicU64::new(0),
            nanos: AtomicU64::new(0),
        }
    }
}

static TABLE: [Slot; SLOTS] = [const { Slot::new() }; SLOTS];
/// Waits whose place found no slot.
static LOST: AtomicU64 = AtomicU64::new(0);

/// `BOGDY_WAIT_STATS`: `1`/`on`/`true` turns it on.
pub(crate) fn parse(raw: Option<&str>) -> bool {
    matches!(raw.map(|v| v.trim().to_ascii_lowercase()).as_deref(), Some("1" | "on" | "true" | "yes"))
}

/// Whether the stats are on (fixed at first use, before the imports are resolved).
pub(crate) fn on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        let on = parse(std::env::var("BOGDY_WAIT_STATS").ok().as_deref());
        if on {
            tracing::info!(
                "wait stats (BOGDY_WAIT_STATS=1): the title's WaitForSingleObject[Ex], WaitForMultipleObjects[Ex] and \
                 SignalObjectAndWait counted by caller and role (main/recorder/other), top {TOP} every {} s \
                 (`wait stats:` lines)",
                EVERY.as_secs()
            );
            bogdy_gpu::v12::note("WAIT_STATS", "on");
            let _ = std::thread::Builder::new().name("bogdy-wait-stats".into()).spawn(report);
        }
        on
    })
}

fn slot_of(key: u32) -> Option<&'static Slot> {
    let start = (key.wrapping_mul(0x9E37_79B1) >> 22) as usize % SLOTS;
    for i in 0..PROBES {
        let slot = &TABLE[(start + i) % SLOTS];
        match slot.key.load(Relaxed) {
            k if k == key => return Some(slot),
            0 => match slot.key.compare_exchange(0, key, Relaxed, Relaxed) {
                Ok(_) => return Some(slot),
                Err(k) if k == key => return Some(slot),
                Err(_) => {}
            },
            _ => {}
        }
    }
    None
}

/// Runs `wait()` for a title wait (`api`, asked with `timeout_ms`) from
/// `place` and counts it under the calling thread's role.
#[inline]
pub(crate) fn counted(place: usize, api: Api, timeout_ms: u32, wait: impl FnOnce() -> u32) -> u32 {
    let role = role();
    let began = Instant::now();
    let result = wait();
    let nanos = began.elapsed().as_nanos().min(u128::from(u64::MAX)) as u64;
    note(key_of(place, role, api), timeout_ms, result, nanos);
    result
}

fn note(key: u32, timeout_ms: u32, result: u32, nanos: u64) {
    let Some(slot) = slot_of(key) else {
        LOST.fetch_add(1, Relaxed);
        return;
    };
    slot.calls.fetch_add(1, Relaxed);
    match timeout_ms {
        0 => &slot.zero,
        u32::MAX => &slot.infinite,
        _ => &slot.finite,
    }
    .fetch_add(1, Relaxed);
    match result {
        0..=63 => &slot.signaled,
        WAIT_TIMEOUT => &slot.timed_out,
        _ => &slot.other,
    }
    .fetch_add(1, Relaxed);
    slot.nanos.fetch_add(nanos, Relaxed);
}

/// One place's counts over a report window.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Taken {
    place: usize,
    role: Role,
    api: Api,
    calls: u64,
    zero: u64,
    finite: u64,
    infinite: u64,
    signaled: u64,
    timed_out: u64,
    other: u64,
    nanos: u64,
}

/// Takes and resets every used slot's counts.
fn take() -> Vec<Taken> {
    let mut out = Vec::new();
    for slot in &TABLE {
        let key = slot.key.load(Relaxed);
        if key == 0 {
            continue;
        }
        let (place, role, api) = parts_of(key);
        let t = Taken {
            place,
            role,
            api,
            calls: slot.calls.swap(0, Relaxed),
            zero: slot.zero.swap(0, Relaxed),
            finite: slot.finite.swap(0, Relaxed),
            infinite: slot.infinite.swap(0, Relaxed),
            signaled: slot.signaled.swap(0, Relaxed),
            timed_out: slot.timed_out.swap(0, Relaxed),
            other: slot.other.swap(0, Relaxed),
            nanos: slot.nanos.swap(0, Relaxed),
        };
        if t.calls != 0 {
            out.push(t);
        }
    }
    out.sort_by(|a, b| b.calls.cmp(&a.calls).then(b.nanos.cmp(&a.nanos)));
    out
}

fn place_text(t: &Taken, secs: f64) -> String {
    let place = match t.place {
        0 => "outside".to_string(),
        usize::MAX => "far".to_string(),
        p => format!("title+{p:#x}"),
    };
    format!(
        "{} {place}{} {:.0}/s (t0 {} fin {} inf {}; sig {} to {} oth {}; {:.2} ms/s waited, {:.1} us each)",
        t.role.name(),
        t.api.name(),
        t.calls as f64 / secs,
        t.zero,
        t.finite,
        t.infinite,
        t.signaled,
        t.timed_out,
        t.other,
        t.nanos as f64 / 1e6 / secs,
        t.nanos as f64 / 1e3 / t.calls.max(1) as f64,
    )
}

fn line(taken: &[Taken], secs: f64, lost: u64) -> String {
    let calls: u64 = taken.iter().map(|t| t.calls).sum();
    let nanos: u64 = taken.iter().map(|t| t.nanos).sum();
    let roles = Role::ALL
        .iter()
        .map(|&role| {
            let of = || taken.iter().filter(move |t| t.role == role);
            let calls: u64 = of().map(|t| t.calls).sum();
            let nanos: u64 = of().map(|t| t.nanos).sum();
            let zero: u64 = of().map(|t| t.zero).sum();
            let multiple: u64 = of().filter(|t| t.api == Api::Multiple).map(|t| t.calls).sum();
            let soaw: u64 = of().filter(|t| t.api == Api::SignalAndWait).map(|t| t.calls).sum();
            format!(
                "{} {:.0}/s {:.1} ms/s (t0 {zero}, wfmo {multiple}, soaw {soaw})",
                role.name(),
                calls as f64 / secs,
                nanos as f64 / 1e6 / secs
            )
        })
        .collect::<Vec<_>>()
        .join(", ");
    let places = taken.iter().take(TOP).map(|t| place_text(t, secs)).collect::<Vec<_>>().join(" | ");
    let mut main: Vec<&Taken> = taken.iter().filter(|t| t.role == Role::Main).collect();
    main.sort_by(|a, b| b.nanos.cmp(&a.nanos));
    let main = main.iter().take(TOP_MAIN).map(|t| place_text(t, secs)).collect::<Vec<_>>().join(" | ");
    format!(
        "wait stats: {:.0} waits/s, {:.1} ms/s waited, {} places{}; by role: {roles}; top: {places}; main by time: {}",
        calls as f64 / secs,
        nanos as f64 / 1e6 / secs,
        taken.len(),
        if lost != 0 { format!(", {lost} not placed (table full)") } else { String::new() },
        if main.is_empty() { "none" } else { &main },
    )
}

fn report() {
    let mut at = Instant::now();
    loop {
        std::thread::sleep(EVERY);
        let now = Instant::now();
        let secs = (now - at).as_secs_f64().max(1e-3);
        at = now;
        let taken = take();
        let lost = LOST.swap(0, Relaxed);
        if taken.is_empty() && lost == 0 {
            continue;
        }
        tracing::info!("{}", line(&taken, secs, lost));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_be_off_unless_asked() {
        assert!(!parse(None));
        assert!(!parse(Some("")));
        assert!(!parse(Some("0")));
        assert!(parse(Some("1")));
        assert!(parse(Some(" On ")));
    }

    #[test]
    fn should_keep_place_role_and_call_in_the_key() {
        for (place, role, api) in [
            (0, Role::Other, Api::Single),
            (0x4fb_0ad0, Role::Main, Api::Multiple),
            (0x0fff_fffd, Role::Recorder, Api::SignalAndWait),
        ] {
            let key = key_of(place, role, api);
            assert_ne!(key, 0);
            assert_eq!(parts_of(key), (place, role, api));
        }
        assert_eq!(parts_of(key_of(usize::MAX, Role::Main, Api::Single)).0, usize::MAX);
        assert_eq!(parts_of(key_of(0x1000_0000, Role::Other, Api::Single)).0, usize::MAX);
    }

    #[test]
    fn should_count_by_place_kind_and_result() {
        // Places far from any other test's.
        let a = key_of(0x07ff_0010, Role::Other, Api::Single);
        let b = key_of(0x07ff_0020, Role::Main, Api::Multiple);
        note(a, 0, WAIT_TIMEOUT, 100);
        note(a, 0, 0, 100);
        note(a, u32::MAX, 0, 1_000);
        note(b, 17, WAIT_TIMEOUT, 50);
        note(b, 17, 0x80, 50);
        let taken = take();
        let ta = taken.iter().find(|t| t.place == 0x07ff_0010).copied().unwrap();
        let tb = taken.iter().find(|t| t.place == 0x07ff_0020).copied().unwrap();
        assert_eq!((ta.calls, ta.zero, ta.finite, ta.infinite), (3, 2, 0, 1));
        assert_eq!((ta.signaled, ta.timed_out, ta.other, ta.nanos), (2, 1, 0, 1_200));
        assert_eq!((tb.calls, tb.finite, tb.timed_out, tb.other), (2, 2, 1, 1));
        assert_eq!((tb.role, tb.api), (Role::Main, Api::Multiple));
        let text = line(&taken, 10.0, 0);
        assert!(text.contains("other title+0x7ff0010"), "{text}");
        assert!(text.contains("main title+0x7ff0020 wfmo"), "{text}");
        assert!(text.contains("by role: main 0/s"), "{text}");
        // Taking resets.
        assert!(take().iter().all(|t| t.place != 0x07ff_0010 && t.place != 0x07ff_0020));
    }

    #[test]
    fn should_return_the_wait_result_unchanged() {
        assert_eq!(counted(0x07ff_0030, Api::Single, 5, || 0x102), 0x102);
        assert_eq!(counted(0x07ff_0030, Api::Multiple, 5, || 0), 0);
    }

    #[test]
    fn should_find_the_role_of_a_thread() {
        assert_eq!(role_of(0), Role::Other);
        RECORDERS[31].store(0xFFFF_FFF0, Relaxed);
        assert_eq!(role_of(0xFFFF_FFF0), Role::Recorder);
        RECORDERS[31].store(0, Relaxed);
    }
}
