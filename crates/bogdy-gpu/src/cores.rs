//! Own-core placement for the thread that submits (v1.0.2 fork2 U4).
//!
//! `BOGDY_CORES=lane` (default: off): the thread that runs `Host::submit` gets
//! one physical core to itself. Its two logical processors are its thread's
//! CPU Set, and every thread of the process that has no set of its own
//! (the title's, ours) is given all the other processors as the process
//! default. CPU Sets are a soft preference of the scheduler (Microsoft,
//! `SetThreadSelectedCpuSets`): a thread keeps them unless nothing of them
//! is free, and a thread with an affinity mask is not moved by them.
//!
//! Ported in idea and in the selection of the core from ReVIctory
//! (ReTerryDavis/ReVIctory, `crates/victory-gpu/src/cores.rs`, commit
//! 190cc364379fbda7ad6311bb936f08110d581b7e, GPL-3.0; its `cpu_sets` and
//! `one_core` are fxceless/victory-fork 0b0074e0, GPL-3.0-or-later). What is
//! NOT taken: the dual-CCD split of L3 domains (`symmetric_complexes`: it asks
//! six physical cores a complex, and a Ryzen 5 3600X has three), the fast core
//! class and cache selection, thread priorities, and the title's threads'
//! affinity (`placement.rs` refuses those). Here the thread that submits is the
//! title's own calling thread, so the lane is claimed by the first thread that
//! reaches [`lane_here`] and is never moved.
//!
//! Experiment, not a rule (fps30-plan A/B: one switch per row, three runs):
//! `BOGDY_CORES=lane` against off. `BOGDY_LANE_CORE=<n>` picks core `n` of the
//! processor's cores in index order (default: the last one).

//!
//! `BOGDY_CORES=ccx` (v1.4, default off): soft placement by third-level
//! cache (a Zen 2 CCX). Where the processor has two or more L3 complexes of
//! its fastest class, the thread that submits and the layer's frame threads
//! (relay, its helper, the lander, the value watcher, the wide refresh
//! workers, the texture thread, the frame pacer) get the CPU Set of one
//! complex ([`ccx_hot_thread`]), and the layer's bulk workers (pipeline
//! compiles, DirectStorage, textures ahead, audio) the others
//! ([`ccx_bulk_thread`]). The title's own threads are not placed. These
//! threads share the submit line, refcounts and the deferred data every
//! submission; on Zen 2 a modified line moved across the CCX link costs
//! about three times one moved inside it (AMD GDC 2023, slides 29-30). Idea
//! from crbns/victory-tapin `ccx.rs` (GPL-3.0; read, rewritten here) and
//! RPCS3 `Utilities/Thread.cpp` (the producer and the renderer on one CCX of
//! a "3600 family" processor, the heavy workers on the other). Soft, as AMD
//! asks (slide 57: prefer priority over affinity masks): a thread may still
//! run elsewhere when its complex is busy. `BOGDY_CCX_HOT=first|last`
//! (default `last`: processor 0 takes most of the system's interrupts).

use std::sync::OnceLock;
use std::sync::atomic::{AtomicU32, Ordering};

/// Fewest physical cores for a core of one's own (as ReVIctory's `one_core`).
const MIN_CORES: usize = 6;

/// Fewest physical cores in the hot complex for [`Mode::Ccx`].
const MIN_HOT_CORES: usize = 2;

/// The thread that has the lane (0: not asked yet, [`OFF`]: nobody will).
static LANE: AtomicU32 = AtomicU32::new(0);
const OFF: u32 = u32::MAX;

/// One processor set of the system, as `GetSystemCpuSetInformation` says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Set {
    id: u32,
    group: u16,
    core: u8,
    class: u8,
    /// `LastLevelCacheIndex`: sets under one L3 share it.
    llc: u8,
}

/// What `BOGDY_CORES` asks of this crate.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mode {
    Off,
    Lane,
    Ccx,
}

fn mode_of(asked: Option<&str>) -> Mode {
    match asked.map(|v| v.trim().to_ascii_lowercase()).as_deref() {
        Some("lane" | "1") => Mode::Lane,
        Some("ccx" | "l3") => Mode::Ccx,
        _ => Mode::Off,
    }
}

fn mode() -> Mode {
    static MODE: OnceLock<Mode> = OnceLock::new();
    *MODE.get_or_init(|| mode_of(bogdy_core::switches::var("BOGDY_CORES").as_deref()))
}

/// Whether `BOGDY_CORES` asks for the lane.
pub(crate) fn enabled() -> bool {
    mode() == Mode::Lane
}

/// The switch line's word for the mode.
pub(crate) fn mode_name() -> &'static str {
    match mode() {
        Mode::Off => "off",
        Mode::Lane => "lane",
        Mode::Ccx => {
            if ccx_plan().is_some() {
                "ccx"
            } else {
                "ccx (one L3: nothing placed)"
            }
        }
    }
}

/// The hot complex's set ids and the bulk ones, read once ([`Mode::Ccx`]).
fn ccx_plan() -> Option<&'static (Vec<u32>, Vec<u32>)> {
    static PLAN: OnceLock<Option<(Vec<u32>, Vec<u32>)>> = OnceLock::new();
    PLAN.get_or_init(|| {
        if mode() != Mode::Ccx {
            return None;
        }
        let first = bogdy_core::switches::var("BOGDY_CCX_HOT").is_some_and(|v| v.trim().eq_ignore_ascii_case("first"));
        let sets = cpu_sets();
        let plan = plan_ccx(&sets, !first);
        match &plan {
            Some((hot, bulk)) => tracing::info!(
                hot = ?hot,
                bulk = bulk.len(),
                "BOGDY_CORES=ccx: the submitting thread and the frame threads prefer one L3 complex, the bulk workers the others"
            ),
            None => tracing::info!(sets = sets.len(), "BOGDY_CORES=ccx: fewer than two L3 complexes; nothing is placed"),
        }
        plan
    })
    .as_ref()
}

/// The sets of the hot L3 complex (the last of the fastest class in group
/// 0, or the first with `last` false) and all the other sets. `None` with
/// fewer than two complexes of that class or fewer than
/// [`MIN_HOT_CORES`] cores in the hot one.
fn plan_ccx(sets: &[Set], last: bool) -> Option<(Vec<u32>, Vec<u32>)> {
    let best = sets.iter().map(|s| s.class).max()?;
    let fast = |s: &&Set| s.group == 0 && s.class == best;
    let mut complexes: Vec<u8> = sets.iter().filter(fast).map(|s| s.llc).collect();
    complexes.sort_unstable();
    complexes.dedup();
    if complexes.len() < 2 {
        return None;
    }
    let hot_llc = if last { *complexes.last()? } else { *complexes.first()? };
    let is_hot = |s: &&Set| fast(s) && s.llc == hot_llc;
    let mut hot_cores: Vec<u8> = sets.iter().filter(is_hot).map(|s| s.core).collect();
    hot_cores.sort_unstable();
    hot_cores.dedup();
    if hot_cores.len() < MIN_HOT_CORES {
        return None;
    }
    let hot: Vec<u32> = sets.iter().filter(is_hot).map(|s| s.id).collect();
    let bulk: Vec<u32> = sets.iter().filter(|s| !is_hot(s)).map(|s| s.id).collect();
    (!bulk.is_empty()).then_some((hot, bulk))
}

/// Gives the calling thread `ids` as its CPU Set; false if refused.
fn select(ids: &[u32]) -> bool {
    use windows_sys::Win32::System::Threading::{GetCurrentThread, SetThreadSelectedCpuSets};
    // SAFETY: our own thread (pseudo handle) and the system's own set ids.
    unsafe { SetThreadSelectedCpuSets(GetCurrentThread(), ids.as_ptr(), ids.len() as u32) != 0 }
}

/// Threads placed so far: hot, bulk, refused.
static CCX_PLACED: [std::sync::atomic::AtomicU64; 3] = [const { std::sync::atomic::AtomicU64::new(0) }; 3];

fn place(hot: bool) {
    let Some((hot_ids, bulk_ids)) = ccx_plan() else { return };
    let ok = select(if hot { hot_ids } else { bulk_ids });
    let i = if !ok { 2 } else if hot { 0 } else { 1 };
    CCX_PLACED[i].fetch_add(1, Ordering::Relaxed);
    crate::v12::note(
        "CORES_PLACED",
        format!(
            "ccx ({} hot threads, {} bulk, {} refused)",
            CCX_PLACED[0].load(Ordering::Relaxed),
            CCX_PLACED[1].load(Ordering::Relaxed),
            CCX_PLACED[2].load(Ordering::Relaxed)
        ),
    );
}

/// `BOGDY_CORES=ccx`: the calling thread (a frame thread or the one that
/// submits) prefers the hot complex. Nothing in any other mode.
pub(crate) fn ccx_hot_thread() {
    if mode() == Mode::Ccx {
        place(true);
    }
}

/// `BOGDY_CORES=ccx`: the calling thread (a bulk worker: pipeline compiles,
/// DirectStorage, textures ahead, audio) prefers the other complexes.
/// Nothing in any other mode. Called first by such a thread.
pub fn ccx_bulk_thread() {
    if mode() == Mode::Ccx {
        place(false);
    }
}

/// The core `BOGDY_LANE_CORE` asks for, by position among the cores.
fn wanted_core() -> Option<usize> {
    std::env::var("BOGDY_LANE_CORE").ok().and_then(|v| v.trim().parse().ok())
}

/// Called at the start of every submission: the first thread to arrive, with
/// `BOGDY_CORES=lane`, takes the lane. A load and a compare for the others.
pub(crate) fn lane_here() {
    if LANE.load(Ordering::Relaxed) != 0 {
        return;
    }
    claim();
}

#[cold]
fn claim() {
    use windows_sys::Win32::System::Threading::GetCurrentThreadId;
    if mode() == Mode::Ccx {
        // SAFETY: no arguments.
        let thread = unsafe { GetCurrentThreadId() };
        if LANE.compare_exchange(0, thread, Ordering::Relaxed, Ordering::Relaxed).is_ok() {
            place(true);
        }
        return;
    }
    if !enabled() {
        LANE.store(OFF, Ordering::Relaxed);
        return;
    }
    // SAFETY: no arguments.
    let thread = unsafe { GetCurrentThreadId() };
    if LANE.compare_exchange(0, thread, Ordering::Relaxed, Ordering::Relaxed).is_err() {
        return;
    }
    apply(thread);
}

/// The calling thread's own core, the rest to everything else.
fn apply(thread: u32) {
    use windows_sys::Win32::System::Threading::{
        GetCurrentProcess, GetCurrentThread, SetProcessDefaultCpuSets, SetThreadSelectedCpuSets,
    };
    let sets = cpu_sets();
    let Some((own, others)) = plan(&sets, wanted_core()) else {
        tracing::info!(thread, sets = sets.len(), "no core of its own for the submitting thread (BOGDY_CORES=lane): fewer than six cores");
        return;
    };
    // SAFETY: our own process and thread (pseudo handles), and the system's
    // own set ids.
    let (default_ok, thread_ok) = unsafe {
        let default_ok = SetProcessDefaultCpuSets(GetCurrentProcess(), others.as_ptr(), others.len() as u32);
        let thread_ok = SetThreadSelectedCpuSets(GetCurrentThread(), own.as_ptr(), own.len() as u32);
        (default_ok != 0, thread_ok != 0)
    };
    tracing::info!(
        thread,
        own = ?own,
        others = others.len(),
        default_ok,
        thread_ok,
        "the submitting thread has a core of its own (BOGDY_CORES=lane)"
    );
}

/// The ids of the sets of the lane's core, and of all the others, from the
/// system's sets. `None` with fewer than [`MIN_CORES`] cores of the best class
/// in group 0. `wanted`: the position of the core among them (default: last).
fn plan(sets: &[Set], wanted: Option<usize>) -> Option<(Vec<u32>, Vec<u32>)> {
    let best = sets.iter().map(|s| s.class).max()?;
    let mut cores: Vec<u8> = sets.iter().filter(|s| s.group == 0 && s.class == best).map(|s| s.core).collect();
    cores.sort_unstable();
    cores.dedup();
    if cores.len() < MIN_CORES {
        return None;
    }
    let core = wanted.and_then(|n| cores.get(n).copied()).unwrap_or(*cores.last()?);
    let is_lane = |s: &&Set| s.group == 0 && s.class == best && s.core == core;
    let own: Vec<u32> = sets.iter().filter(is_lane).map(|s| s.id).collect();
    let others: Vec<u32> = sets.iter().filter(|s| !is_lane(s)).map(|s| s.id).collect();
    (!own.is_empty() && !others.is_empty()).then_some((own, others))
}

/// The system's processor sets: each one's id, group, core and efficiency
/// class. (`cpu_sets` of ReVIctory's `cores.rs` at 190cc364, kept to what the
/// lane needs, all groups.)
fn cpu_sets() -> Vec<Set> {
    use windows_sys::Win32::System::SystemInformation::{GetSystemCpuSetInformation, SYSTEM_CPU_SET_INFORMATION};
    use windows_sys::Win32::System::Threading::GetCurrentProcess;
    let mut bytes = 0u32;
    // SAFETY: a size query, then the call into a buffer of that size.
    unsafe { GetSystemCpuSetInformation(std::ptr::null_mut(), 0, &mut bytes, GetCurrentProcess(), 0) };
    let mut buffer = vec![0u64; (bytes as usize).div_ceil(8).max(1)];
    // SAFETY: as above; the buffer holds `bytes` bytes, aligned for the records.
    let ok = unsafe {
        GetSystemCpuSetInformation(buffer.as_mut_ptr().cast(), bytes, &mut bytes, GetCurrentProcess(), 0)
    };
    let mut sets = Vec::new();
    let mut at = 0usize;
    while ok != 0 && at + size_of::<SYSTEM_CPU_SET_INFORMATION>() <= bytes as usize {
        // SAFETY: a record inside the buffer; each says its own size.
        let info = unsafe { &*(buffer.as_ptr().cast::<u8>().add(at).cast::<SYSTEM_CPU_SET_INFORMATION>()) };
        if info.Size == 0 {
            break;
        }
        // SAFETY: the record's type is CpuSet (the only one there is).
        let set = unsafe { &info.Anonymous.CpuSet };
        sets.push(Set {
            id: set.Id,
            group: set.Group,
            core: set.CoreIndex,
            class: set.EfficiencyClass,
            llc: set.LastLevelCacheIndex,
        });
        at += info.Size as usize;
    }
    sets
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `cores` cores of two logical processors, one class, group 0.
    fn smt(cores: u8) -> Vec<Set> {
        (0..cores * 2)
            .map(|i| Set { id: 0x100 + u32::from(i), group: 0, core: i / 2, class: 0, llc: 0 })
            .collect()
    }

    /// A Ryzen 5 3600X: six cores of two processors, cores 0-2 under one L3
    /// (processors 0-5), 3-5 under the other (6-11).
    fn zen2_3600() -> Vec<Set> {
        (0..12u8)
            .map(|i| Set { id: 0x100 + u32::from(i), group: 0, core: i / 2, class: 0, llc: if i < 6 { 0 } else { 6 } })
            .collect()
    }

    #[test]
    fn should_read_the_cores_words() {
        assert_eq!(mode_of(None), Mode::Off);
        assert_eq!(mode_of(Some("fast")), Mode::Off);
        assert_eq!(mode_of(Some(" Lane ")), Mode::Lane);
        assert_eq!(mode_of(Some("1")), Mode::Lane);
        assert_eq!(mode_of(Some("ccx")), Mode::Ccx);
        assert_eq!(mode_of(Some("L3")), Mode::Ccx);
    }

    #[test]
    fn should_split_by_l3_when_two_complexes() {
        let (hot, bulk) = plan_ccx(&zen2_3600(), true).expect("a plan");
        assert_eq!(hot, (0x106..0x10C).collect::<Vec<_>>());
        assert_eq!(bulk, (0x100..0x106).collect::<Vec<_>>());
        let (hot, bulk) = plan_ccx(&zen2_3600(), false).expect("a plan");
        assert_eq!(hot, (0x100..0x106).collect::<Vec<_>>());
        assert_eq!(bulk, (0x106..0x10C).collect::<Vec<_>>());
    }

    #[test]
    fn should_place_nothing_when_one_l3() {
        assert!(plan_ccx(&smt(8), true).is_none());
        assert!(plan_ccx(&[], true).is_none());
    }

    #[test]
    fn should_take_last_core_when_six_cores_and_no_choice() {
        let (own, others) = plan(&smt(6), None).expect("a plan");
        assert_eq!(own, vec![0x10A, 0x10B]);
        assert_eq!(others.len(), 10);
        assert!(!others.contains(&0x10A) && !others.contains(&0x10B));
    }

    #[test]
    fn should_take_wanted_core_when_it_exists() {
        let (own, _) = plan(&smt(6), Some(1)).expect("a plan");
        assert_eq!(own, vec![0x102, 0x103]);
        let (own, _) = plan(&smt(6), Some(99)).expect("a plan");
        assert_eq!(own, vec![0x10A, 0x10B]);
    }

    #[test]
    fn should_make_no_plan_when_fewer_than_six_cores() {
        assert!(plan(&smt(4), None).is_none());
        assert!(plan(&[], None).is_none());
    }

    #[test]
    fn should_keep_slower_class_out_of_the_lane_when_classes_differ() {
        let mut sets = smt(6);
        sets.push(Set { id: 0x200, group: 0, core: 6, class: 0, llc: 0 });
        for s in &mut sets[..12] {
            s.class = 1;
        }
        let (own, others) = plan(&sets, None).expect("a plan");
        assert_eq!(own, vec![0x10A, 0x10B]);
        assert!(others.contains(&0x200));
    }
}
