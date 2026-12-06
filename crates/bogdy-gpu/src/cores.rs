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

use std::sync::OnceLock;
use std::sync::atomic::{AtomicU32, Ordering};

/// Fewest physical cores for a core of one's own (as ReVIctory's `one_core`).
const MIN_CORES: usize = 6;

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
}

/// Whether `BOGDY_CORES` asks for the lane.
pub(crate) fn enabled() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        std::env::var("BOGDY_CORES").is_ok_and(|v| matches!(v.trim(), "lane" | "1"))
    })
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
        sets.push(Set { id: set.Id, group: set.Group, core: set.CoreIndex, class: set.EfficiencyClass });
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
            .map(|i| Set { id: 0x100 + u32::from(i), group: 0, core: i / 2, class: 0 })
            .collect()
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
        sets.push(Set { id: 0x200, group: 0, core: 6, class: 0 });
        for s in &mut sets[..12] {
            s.class = 1;
        }
        let (own, others) = plan(&sets, None).expect("a plan");
        assert_eq!(own, vec![0x10A, 0x10B]);
        assert!(others.contains(&0x200));
    }
}
