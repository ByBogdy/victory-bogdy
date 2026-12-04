//! Which processors our own threads run on, where a processor has two kinds
//! of cores. `cpu_sets` and `keep_on_fast_cores` are fxceless/victory-fork's
//! (`framelog.rs`, commit 0b0074e0, GPL-3.0-or-later, as this).

/// The system's processor sets of group 0: each one's id and its efficiency
/// class (higher is faster).
fn cpu_sets() -> Vec<(u32, u8)> {
    cpu_sets_with_cores()
        .into_iter()
        .map(|(id, class, _)| (id, class))
        .collect()
}

/// [`cpu_sets`] with each set's core (which two sets may share).
fn cpu_sets_with_cores() -> Vec<(u32, u8, u8)> {
    use windows_sys::Win32::System::SystemInformation::{
        GetSystemCpuSetInformation, SYSTEM_CPU_SET_INFORMATION,
    };
    use windows_sys::Win32::System::Threading::GetCurrentProcess;
    let mut bytes = 0u32;
    // SAFETY: a size query, then the call into a buffer of that size.
    unsafe {
        GetSystemCpuSetInformation(std::ptr::null_mut(), 0, &mut bytes, GetCurrentProcess(), 0)
    };
    let mut buffer = vec![0u64; (bytes as usize).div_ceil(8).max(1)];
    // SAFETY: as above; the buffer holds `bytes` bytes, aligned for the records.
    let ok = unsafe {
        GetSystemCpuSetInformation(
            buffer.as_mut_ptr().cast(),
            bytes,
            &mut bytes,
            GetCurrentProcess(),
            0,
        )
    };
    let mut sets = Vec::new();
    let mut at = 0usize;
    while ok != 0 && at + size_of::<SYSTEM_CPU_SET_INFORMATION>() <= bytes as usize {
        // SAFETY: a record inside the buffer; each says its own size.
        let info = unsafe {
            &*(buffer
                .as_ptr()
                .cast::<u8>()
                .add(at)
                .cast::<SYSTEM_CPU_SET_INFORMATION>())
        };
        if info.Size == 0 {
            break;
        }
        // SAFETY: the record's type is CpuSet (the only one there is).
        let set = unsafe { &info.Anonymous.CpuSet };
        if set.Group == 0 {
            sets.push((set.Id, set.EfficiencyClass, set.CoreIndex));
        }
        at += info.Size as usize;
    }
    sets
}

/// The processor's physical cores in group 0 (sets sharing a core count
/// once); 0 if the system gives no sets.
pub(crate) fn physical_cores() -> usize {
    cores_of(&cpu_sets_with_cores())
}

fn cores_of(sets: &[(u32, u8, u8)]) -> usize {
    let mut cores: Vec<u8> = sets.iter().map(|&(_, _, core)| core).collect();
    cores.sort_unstable();
    cores.dedup();
    cores.len()
}

/// The sets of the fastest class, if there are slower ones too.
fn fast_of(sets: &[(u32, u8)]) -> Vec<u32> {
    let best = sets.iter().map(|c| c.1).max().unwrap_or(0);
    let fast: Vec<u32> = sets.iter().filter(|c| c.1 == best).map(|c| c.0).collect();
    if fast.len() == sets.len() {
        Vec::new()
    } else {
        fast
    }
}

/// `VICTORY_FAST_CORES`: 0: no thread asks; 1: the threads a frame waits for
/// one by one; 2 (the default): the threads they share their work with too;
/// 3: those that work beside the rest as well (lists translated, descriptors
/// made): more threads by then than the fast cores run at a time, while the
/// slow ones stood idle.
fn stage() -> u32 {
    static STAGE: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
    *STAGE.get_or_init(|| {
        std::env::var("VICTORY_FAST_CORES")
            .ok()
            .and_then(|v| v.trim().parse().ok())
            .unwrap_or(2)
    })
}

/// Asks the system to run the calling thread, which a frame waits for, on
/// the fast cores only, where the processor has two kinds. That fork's submit
/// thread was found on a slow one in 1,529 looks of 24,021. (A selection of
/// processors is a preference the scheduler keeps unless nothing of it is
/// free.) The title's threads are not asked for.
pub(crate) fn keep_on_fast_cores(what: &str) {
    ask(what, 1);
}

/// [`keep_on_fast_cores`] for one of the threads a submission's preparing or
/// a landing shares its work with.
pub(crate) fn keep_helper_on_fast_cores(what: &str) {
    ask(what, 2);
}

/// [`keep_on_fast_cores`] for one of many threads whose work is ahead of what
/// a frame waits for.
pub(crate) fn keep_many_on_fast_cores(what: &str) {
    ask(what, 3);
}

/// The priority our own threads that a frame waits for, and those they share
/// their work with, run at (`VICTORY_HELPER_PRIORITY=<n>`, a thread priority
/// from -2 to 2; not given: as made, normal, the submitting thread above
/// normal). A frame's timeline in the first gameplay area (run timeline,
/// 2026-11-26) had such threads woken and not running yet for 4-11 ms of its
/// chain: the listing threads up to 5.4 ms at a time, while the title's own
/// workers held every processor.
fn helper_priority() -> Option<i32> {
    static PRIORITY: std::sync::OnceLock<Option<i32>> = std::sync::OnceLock::new();
    *PRIORITY.get_or_init(|| {
        std::env::var("VICTORY_HELPER_PRIORITY")
            .ok()
            .and_then(|v| v.trim().parse::<i32>().ok())
            .map(|p| p.clamp(-2, 2))
    })
}

fn ask(what: &str, from: u32) {
    use windows_sys::Win32::System::Threading::{
        GetCurrentThread, SetThreadPriority, SetThreadSelectedCpuSets,
    };
    if let Some(priority) = helper_priority() {
        // SAFETY: this thread's own priority.
        let set = unsafe { SetThreadPriority(GetCurrentThread(), priority) } != 0;
        tracing::debug!(
            what,
            priority,
            set,
            "the thread's priority (VICTORY_HELPER_PRIORITY)"
        );
    }
    // (`VICTORY_FAST_CORES` is for processors with two kinds of cores: the
    // placements below see every thread that asks, as in PastiiJay/KLBF.)
    if stage() < from && !lane_core() && ccd() == Ccd::Off {
        return;
    }
    static FAST: std::sync::OnceLock<(Vec<u32>, usize)> = std::sync::OnceLock::new();
    let (fast, of) = FAST.get_or_init(|| {
        let sets = cpu_sets();
        (fast_of(&sets), sets.len())
    });
    // All alike (or nothing known): nothing to ask for, but where the
    // submitting thread is to have a core of its own, or our threads are
    // placed by cache (`VICTORY_LANE_CORE`, `VICTORY_CCD_PLACE`; both off by
    // default), the thread is noted and placed.
    if fast.is_empty() {
        if lane_core() || ccd() != Ccd::Off {
            register(what, from);
        }
        return;
    }
    if stage() < from {
        return;
    }
    // SAFETY: our own thread and a list of the system's own set ids.
    let ok =
        unsafe { SetThreadSelectedCpuSets(GetCurrentThread(), fast.as_ptr(), fast.len() as u32) };
    if ok == 0 {
        tracing::warn!(what, error = %std::io::Error::last_os_error(), "the thread could not be kept on the fast cores");
    } else {
        tracing::info!(
            what,
            fast = fast.len(),
            of,
            "the thread is kept on the fast cores (VICTORY_FAST_CORES=0: not)"
        );
    }
}

// Placement where all cores are of one kind, both off by default:
//
// `VICTORY_LANE_CORE=1` (from elaboratecl/VIctory-AMD-4K cores.rs, stages 36
// and 37b, cabb4a7f/ba23df8b): the submitting thread of ours
// (`victory-submit`, with `VICTORY_ASYNC_SUBMIT=1`) gets the last core to
// itself, both its logical processors, as far as this process goes: the
// process's default sets are all the others. There a live A/B on a 6-core,
// 12-thread processor found the thread preempted without it (+4.5 to 6.5 ms
// of submitting a frame). Nothing happens unless that thread asks.
//
// `VICTORY_CCD_PLACE=near|far` (from PastiiJay/KLBF d5bae849, `KLBF_CCD`,
// after LibsMQG/hle-d3d12-amd 31e5615): on a processor with two or more
// last-level caches of one size (a Ryzen 5 3600X has two of 16 MB, three
// cores each), `near`: the threads that translate lists go to the caches
// without processor 0, the rest of ours stay beside the title; `far`: all of
// ours go there. Unset or `0`: nothing, as before.

/// `VICTORY_LANE_CORE=1` (off by default).
fn lane_core() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("VICTORY_LANE_CORE").is_some_and(|v| v == "1"))
}

/// The sets of the last core of the fastest class, and all the others, for
/// [`lane_core`]; `None` with fewer than six such cores.
fn one_core(sets: &[(u32, u8, u8)]) -> Option<(Vec<u32>, Vec<u32>)> {
    let best = sets.iter().map(|c| c.1).max()?;
    let mut cores: Vec<u8> = sets.iter().filter(|c| c.1 == best).map(|c| c.2).collect();
    cores.sort_unstable();
    cores.dedup();
    let core = *cores.last().filter(|_| cores.len() >= 6)?;
    let of = |own: bool| {
        sets.iter()
            .filter(|c| (c.2 == core) == own)
            .map(|c| c.0)
            .collect()
    };
    Some((of(true), of(false)))
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Ccd {
    Off,
    Near,
    Far,
}

fn ccd_from(text: Option<&str>) -> Ccd {
    match text.map(|v| v.trim().to_ascii_lowercase()).as_deref() {
        Some("near") => Ccd::Near,
        Some("far") | Some("1") => Ccd::Far,
        _ => Ccd::Off,
    }
}

/// `VICTORY_CCD_PLACE` (off by default).
fn ccd() -> Ccd {
    static MODE: std::sync::OnceLock<Ccd> = std::sync::OnceLock::new();
    *MODE.get_or_init(|| ccd_from(std::env::var("VICTORY_CCD_PLACE").ok().as_deref()))
}

/// Each set of group 0: its id, the lowest logical processor under its
/// last-level cache (0 for the cache with processor 0) and that cache's size.
fn l3_domain_of_sets() -> Vec<(u32, u32, u32)> {
    use windows_sys::Win32::System::SystemInformation::{
        GetLogicalProcessorInformationEx, GetSystemCpuSetInformation, RelationCache,
        SYSTEM_CPU_SET_INFORMATION, SYSTEM_LOGICAL_PROCESSOR_INFORMATION_EX,
    };
    use windows_sys::Win32::System::Threading::GetCurrentProcess;
    let mut by_processor = [(0u32, 0usize); 64];
    let mut bytes = 0u32;
    // SAFETY: a size query, then the call into a buffer of that size.
    unsafe { GetLogicalProcessorInformationEx(RelationCache, std::ptr::null_mut(), &mut bytes) };
    let mut buffer = vec![0u64; (bytes as usize).div_ceil(8).max(1)];
    // SAFETY: as above; the buffer holds `bytes` bytes, aligned for the records.
    let ok = unsafe {
        GetLogicalProcessorInformationEx(RelationCache, buffer.as_mut_ptr().cast(), &mut bytes)
    };
    let mut at = 0usize;
    while ok != 0 && at + size_of::<SYSTEM_LOGICAL_PROCESSOR_INFORMATION_EX>() <= bytes as usize {
        // SAFETY: a record inside the buffer; each says its own size.
        let info = unsafe {
            &*(buffer
                .as_ptr()
                .cast::<u8>()
                .add(at)
                .cast::<SYSTEM_LOGICAL_PROCESSOR_INFORMATION_EX>())
        };
        if info.Size == 0 {
            break;
        }
        if info.Relationship == RelationCache {
            // SAFETY: a cache record (asked for), with its first group mask.
            let cache = unsafe { &info.Anonymous.Cache };
            // SAFETY: as above.
            let mask = unsafe { cache.Anonymous.GroupMask };
            if mask.Group == 0 {
                for (p, slot) in by_processor.iter_mut().enumerate() {
                    if mask.Mask >> p & 1 != 0 && cache.CacheSize > slot.0 {
                        *slot = (cache.CacheSize, mask.Mask);
                    }
                }
            }
        }
        at += info.Size as usize;
    }
    let mut bytes = 0u32;
    // SAFETY: as in `cpu_sets_with_cores`.
    unsafe {
        GetSystemCpuSetInformation(std::ptr::null_mut(), 0, &mut bytes, GetCurrentProcess(), 0)
    };
    let mut buffer = vec![0u64; (bytes as usize).div_ceil(8).max(1)];
    // SAFETY: as above.
    let ok = unsafe {
        GetSystemCpuSetInformation(
            buffer.as_mut_ptr().cast(),
            bytes,
            &mut bytes,
            GetCurrentProcess(),
            0,
        )
    };
    let mut domains = Vec::new();
    let mut at = 0usize;
    while ok != 0 && at + size_of::<SYSTEM_CPU_SET_INFORMATION>() <= bytes as usize {
        // SAFETY: a record inside the buffer; each says its own size.
        let info = unsafe {
            &*(buffer
                .as_ptr()
                .cast::<u8>()
                .add(at)
                .cast::<SYSTEM_CPU_SET_INFORMATION>())
        };
        if info.Size == 0 {
            break;
        }
        // SAFETY: the record's type is CpuSet (the only one there is).
        let set = unsafe { &info.Anonymous.CpuSet };
        if set.Group == 0
            && let Some(&(size, mask)) = by_processor.get(set.LogicalProcessorIndex as usize)
            && size != 0
            && mask != 0
        {
            domains.push((set.Id, mask.trailing_zeros(), size));
        }
        at += info.Size as usize;
    }
    domains
}

/// The sets of the cache with processor 0 and those of the others, where
/// there are two or more caches, all of one size; `None` otherwise.
fn ccd_split(domains: &[(u32, u32, u32)]) -> Option<(Vec<u32>, Vec<u32>)> {
    let size = domains.first()?.2;
    if domains.iter().any(|d| d.2 != size) {
        return None;
    }
    let home = domains.iter().map(|d| d.1).min()?;
    let near: Vec<u32> = domains
        .iter()
        .filter(|d| d.1 == home)
        .map(|d| d.0)
        .collect();
    let far: Vec<u32> = domains
        .iter()
        .filter(|d| d.1 != home)
        .map(|d| d.0)
        .collect();
    (!far.is_empty()).then_some((near, far))
}

/// [`ccd_split`] of this machine, asked once.
fn split() -> Option<&'static (Vec<u32>, Vec<u32>)> {
    static SPLIT: std::sync::OnceLock<Option<(Vec<u32>, Vec<u32>)>> = std::sync::OnceLock::new();
    SPLIT
        .get_or_init(|| {
            let domains = l3_domain_of_sets();
            let split = ccd_split(&domains);
            tracing::info!(
                sets = domains.len(),
                near = split.as_ref().map_or(0, |s| s.0.len()),
                far = split.as_ref().map_or(0, |s| s.1.len()),
                "VICTORY_CCD_PLACE: the processor's last-level caches"
            );
            split
        })
        .as_ref()
}

/// [`one_core`] of this machine with [`lane_core`], asked once.
fn lane() -> Option<&'static (Vec<u32>, Vec<u32>)> {
    static LANE: std::sync::OnceLock<Option<(Vec<u32>, Vec<u32>)>> = std::sync::OnceLock::new();
    LANE.get_or_init(|| {
        let one = one_core(&cpu_sets_with_cores()).filter(|_| lane_core());
        tracing::info!(
            on = one.is_some(),
            core = ?one.as_ref().map(|o| &o.0),
            "the submitting thread has a core of its own (VICTORY_LANE_CORE)"
        );
        one
    })
    .as_ref()
}

/// Threads placed: a handle of each, its stage, and whether it is the
/// submitting one.
static PLACED: std::sync::Mutex<Vec<(usize, u32, bool)>> = std::sync::Mutex::new(Vec::new());

fn register(what: &str, from: u32) {
    use windows_sys::Win32::System::Threading::{
        GetCurrentThreadId, OpenThread, THREAD_SET_LIMITED_INFORMATION,
    };
    let submit = what == "victory-submit";
    let lane_here = submit && lane().is_some();
    if !lane_here && (ccd() == Ccd::Off || split().is_none()) {
        return;
    }
    // SAFETY: our own thread's id; the handle is kept for the run.
    let thread = unsafe { OpenThread(THREAD_SET_LIMITED_INFORMATION, 0, GetCurrentThreadId()) };
    if thread.is_null() {
        return;
    }
    PLACED
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .push((thread as usize, from, submit));
    settle();
    tracing::info!(
        what,
        from,
        "our thread placed (VICTORY_LANE_CORE, VICTORY_CCD_PLACE)"
    );
}

/// The sets a placed thread of stage `from` is given: its own core for the
/// submitting one with a lane, else by `mode` (none: the process's default),
/// never the lane's core.
fn sets_for(
    from: u32,
    submit: bool,
    lane: Option<&(Vec<u32>, Vec<u32>)>,
    split: Option<&(Vec<u32>, Vec<u32>)>,
    mode: Ccd,
) -> Vec<u32> {
    if submit && let Some((own, _)) = lane {
        return own.clone();
    }
    let by_cache: &[u32] = match (mode, split) {
        (Ccd::Off, _) | (_, None) => &[],
        (Ccd::Far, Some(s)) => &s.1,
        (Ccd::Near, Some(s)) if from == 3 => &s.1,
        (Ccd::Near, Some(s)) => &s.0,
    };
    let own: &[u32] = lane.map_or(&[], |l| &l.0);
    by_cache
        .iter()
        .copied()
        .filter(|id| !own.contains(id))
        .collect()
}

/// Tells the process and every placed thread where they go.
fn settle() {
    use windows_sys::Win32::System::Threading::{
        GetCurrentProcess, SetProcessDefaultCpuSets, SetThreadSelectedCpuSets,
    };
    let placed = PLACED.lock().unwrap_or_else(|e| e.into_inner());
    // The lane's core only once its thread is there.
    let lane = lane().filter(|_| placed.iter().any(|p| p.2));
    if let Some((_, others)) = lane {
        // SAFETY: our own process and the system's own set ids.
        unsafe {
            SetProcessDefaultCpuSets(GetCurrentProcess(), others.as_ptr(), others.len() as u32)
        };
    }
    let split = if ccd() == Ccd::Off { None } else { split() };
    for &(thread, from, submit) in placed.iter() {
        let sets = sets_for(from, submit, lane, split, ccd());
        let list = if sets.is_empty() {
            std::ptr::null()
        } else {
            sets.as_ptr()
        };
        // SAFETY: a handle kept open, and the system's own set ids (none:
        // the process's default).
        unsafe { SetThreadSelectedCpuSets(thread as _, list, sets.len() as u32) };
    }
}

/// Whether the threads the submitting thread waits for run at its priority
/// (`VICTORY_HELPER_PRIORITY`, on unless `0`; `VICTORY_AB` can flip it while
/// the title runs): above normal, ahead of the title's threads and of the
/// threads that translate lists. They are the threads that spread its work
/// (`shadow::wide`, the pools of `land`), the one that makes the heaps'
/// records and the one that passes over the heap's views beside the lists.
///
/// On a processor with six cores (i5-12400F, 12 threads) the title's threads
/// and eight translating lists kept every core busy, and the submitting
/// thread (above normal since `queue::behind`) stood waiting for helpers at
/// normal priority that were not running. Measured with `VICTORY_AB` in one
/// run (run10, Series S at 540p, medians of 5-second windows in the world,
/// off / on): 8.6 / 9.6 fps, refreshes 23.1 / 17.6 ms a frame, waiting for
/// the heaps' records 6.2 / 2.5 ms, the card idle behind the submitting
/// thread 24.7 / 13.2 ms. Lowering the translating threads below normal as
/// well made each list call about 5 % slower, with no clear gain of its own.
fn helpers_raised() -> bool {
    crate::toggled!("VICTORY_HELPER_PRIORITY")
}

/// `VICTORY_HELPER_PRIORITY_ONES=1` (off by default; `VICTORY_AB` can flip
/// it while the title runs): of the helpers [`helpers_raised`] lifts, only
/// the few a frame waits for one at a time stay above normal (the heaps'
/// records, the pass over the heap's views); the many that share out one
/// submission's work (`shadow::wide`, the pools of `land`) run at normal,
/// level with the threads that translate lists. Idea read in VIctory-lap
/// `97f9058b` (its own A/B: frame median -0.59 ms in a heavy scene); written
/// here. The sending, relaying and submitting threads set their own
/// priority and are not touched.
fn only_ones_raised() -> bool {
    crate::asked_for!("VICTORY_HELPER_PRIORITY_ONES")
}

/// Whether a helper runs above normal: helpers raised, unless it is one of
/// many and only the ones are.
fn raised(helpers: bool, many: bool, only_ones: bool) -> bool {
    helpers && !(many && only_ones)
}

/// A helper's priority ([`helpers_raised`]). [`Self::keep`] is called before
/// each piece of work; it asks the system only when the switch has changed.
pub(crate) struct Priority {
    applied: Option<bool>,
    /// One of many threads sharing a submission's work ([`only_ones_raised`]).
    many: bool,
}

impl Priority {
    /// For a thread a frame waits for one at a time.
    pub(crate) fn new() -> Self {
        let mut priority = Self {
            applied: None,
            many: false,
        };
        priority.keep();
        priority
    }

    /// For one of many threads that share out a submission's work.
    pub(crate) fn many() -> Self {
        let mut priority = Self {
            applied: None,
            many: true,
        };
        priority.keep();
        priority
    }

    pub(crate) fn keep(&mut self) {
        use windows_sys::Win32::System::Threading::{
            GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_ABOVE_NORMAL,
            THREAD_PRIORITY_NORMAL,
        };
        let on = raised(helpers_raised(), self.many, only_ones_raised());
        if self.applied == Some(on) {
            return;
        }
        let priority = if on {
            THREAD_PRIORITY_ABOVE_NORMAL
        } else {
            THREAD_PRIORITY_NORMAL
        };
        // SAFETY: our own thread.
        unsafe { SetThreadPriority(GetCurrentThread(), priority) };
        self.applied = Some(on);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_many_go_level_when_only_the_ones_are_raised() {
        // Switch off: every helper as before.
        assert!(raised(true, false, false));
        assert!(raised(true, true, false));
        // Switch on: the many at normal, the ones still above.
        assert!(raised(true, false, true));
        assert!(!raised(true, true, true));
        // Helpers not raised: none, whatever the switch.
        assert!(!raised(false, false, true));
        assert!(!raised(false, true, false));
    }

    #[test]
    fn the_fast_cores_are_those_of_the_best_class_if_there_is_a_worse_one() {
        assert_eq!(fast_of(&[(256, 1), (257, 1), (258, 0)]), [256, 257]);
        assert!(fast_of(&[(256, 0), (257, 0)]).is_empty());
        assert!(fast_of(&[]).is_empty());
        assert!(!cpu_sets().is_empty());
        std::thread::spawn(|| keep_on_fast_cores("test"))
            .join()
            .unwrap();
    }

    /// Sets from id 256, `per` to each cache, all caches of `size`.
    fn caches(n: u32, per: u32, size: u32) -> Vec<(u32, u32, u32)> {
        (0..n).map(|i| (256 + i, i / per * per, size)).collect()
    }

    #[test]
    fn several_caches_alike_split_into_the_one_with_processor_0_and_the_rest() {
        const MB: u32 = 1 << 20;
        // A Ryzen 5 3600X: two caches of six sets.
        let (near, far) = ccd_split(&caches(12, 6, 16 * MB)).unwrap();
        assert_eq!(near, (256..262).collect::<Vec<_>>());
        assert_eq!(far, (262..268).collect::<Vec<_>>());
        // One cache: nothing to split.
        assert!(ccd_split(&caches(12, 12, 32 * MB)).is_none());
        // Caches of two sizes (X3D on one complex): nothing.
        let x3d: Vec<(u32, u32, u32)> = (0..32)
            .map(|i| {
                (
                    256 + i,
                    if i < 16 { 0 } else { 16 },
                    if i < 16 { 96 * MB } else { 32 * MB },
                )
            })
            .collect();
        assert!(ccd_split(&x3d).is_none());
        assert!(ccd_split(&[]).is_none());
    }

    #[test]
    fn the_place_reads_near_far_or_off() {
        assert_eq!(ccd_from(Some("near")), Ccd::Near);
        assert_eq!(ccd_from(Some(" FAR ")), Ccd::Far);
        assert_eq!(ccd_from(Some("1")), Ccd::Far);
        assert_eq!(ccd_from(Some("0")), Ccd::Off);
        assert_eq!(ccd_from(Some("x")), Ccd::Off);
        assert_eq!(ccd_from(None), Ccd::Off);
    }

    #[test]
    fn the_last_of_six_cores_is_the_lane() {
        // Six cores of two sets each, one class (a Ryzen 5 3600X).
        let six: Vec<(u32, u8, u8)> = (0..12).map(|n| (256 + n, 0, (n / 2) as u8)).collect();
        let (own, others) = one_core(&six).unwrap();
        assert_eq!(own, [266, 267]);
        assert_eq!(others.len(), 10);
        // Four cores: none.
        let four: Vec<(u32, u8, u8)> = (0..8).map(|n| (256 + n, 0, (n / 2) as u8)).collect();
        assert!(one_core(&four).is_none());
    }

    #[test]
    fn placed_threads_keep_off_the_lane() {
        let lane = (vec![266, 267], (256..266).collect::<Vec<u32>>());
        let split = (
            (256..262).collect::<Vec<u32>>(),
            (262..268).collect::<Vec<u32>>(),
        );
        // The submitting thread: its core.
        assert_eq!(
            sets_for(1, true, Some(&lane), Some(&split), Ccd::Near),
            [266, 267]
        );
        // Near: list threads to the far cache without the lane, others near.
        assert_eq!(
            sets_for(3, false, Some(&lane), Some(&split), Ccd::Near),
            [262, 263, 264, 265]
        );
        assert_eq!(
            sets_for(2, false, Some(&lane), Some(&split), Ccd::Near),
            (256..262).collect::<Vec<_>>()
        );
        // Far: all to the far cache.
        assert_eq!(
            sets_for(1, false, None, Some(&split), Ccd::Far),
            (262..268).collect::<Vec<_>>()
        );
        // Off, or one cache: the process's default.
        assert!(sets_for(3, false, Some(&lane), Some(&split), Ccd::Off).is_empty());
        assert!(sets_for(3, false, None, None, Ccd::Near).is_empty());
    }

    #[test]
    fn this_machines_caches_are_read() {
        let here = l3_domain_of_sets();
        assert!(here.len() <= cpu_sets().len());
        assert!(here.iter().all(|d| d.2 > 0));
    }
}
