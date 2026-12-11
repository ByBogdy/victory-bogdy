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

/// The topology `bogdy_core::threadplan` reads: the sets of the fastest
/// class in group 0, their cores grouped by L3.
fn topology_of(sets: &[Set]) -> bogdy_core::threadplan::Topology {
    let best = sets.iter().map(|s| s.class).max().unwrap_or(0);
    let fast: Vec<&Set> = sets.iter().filter(|s| s.group == 0 && s.class == best).collect();
    let mut llcs: Vec<u8> = fast.iter().map(|s| s.llc).collect();
    llcs.sort_unstable();
    llcs.dedup();
    let complexes = llcs
        .iter()
        .map(|&llc| {
            let mut cores: Vec<usize> = fast.iter().filter(|s| s.llc == llc).map(|s| usize::from(s.core)).collect();
            cores.sort_unstable();
            cores.dedup();
            cores
        })
        .collect();
    bogdy_core::threadplan::Topology { logical: fast.len(), complexes }
}

/// V2.1 core T1: the thread plan for this processor, computed and logged
/// once (one line). Nothing is sized or placed by it yet.
pub(crate) fn thread_plan() -> &'static bogdy_core::threadplan::Plan {
    static PLAN: OnceLock<bogdy_core::threadplan::Plan> = OnceLock::new();
    PLAN.get_or_init(|| {
        let plan = bogdy_core::threadplan::plan(&topology_of(&cpu_sets()));
        tracing::info!("core: thread plan (computed, not applied): {plan}");
        plan
    })
}

/// `BOGDY_CORE_THREADS=main` (V2.1 core T2, off by default): the title's
/// main thread gets the thread plan's core of its own as its CPU Set (both
/// logical processors), and no thread of ours (any thread of the process
/// the title did not create) runs on that core: a watcher gives each such
/// thread the other processors as its CPU Set, or takes the core out of the
/// set it has (`BOGDY_CORES=ccx`). Every 2 s it places new threads (seen
/// twice, so a title thread is known first) and checks that the main
/// thread still has its set (the title may move it), setting it again if
/// not. Soft (CPU Sets, never affinity masks): AMD asks priority before
/// masks, and gellhorn saw fixed placement worsen after minutes. Not with
/// `BOGDY_CORES=lane` (that one owns a core already).
pub fn core_threads_main() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        let asked = bogdy_core::switches::var("BOGDY_CORE_THREADS");
        let on = asked.as_deref().is_some_and(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "main" | "1"));
        tracing::info!(on, "core: the title's main thread gets a core of its own, ours stay off it (BOGDY_CORE_THREADS=main)");
        on || core_threads_busiest()
    })
}

/// `BOGDY_CORE_THREADS=busiest` (V2.1, off by default): as `main`, but the
/// core of its own goes to the title thread that used the most CPU over
/// the last window ([`BUSIEST_WINDOW`] passes of the watcher, by
/// `GetThreadTimes`), not to the title's main thread, which waits ~95 % of
/// the time in the dense city (engines-deep 2026-12-11 sec. 0). It starts
/// on the main thread; a thread takes the core over from the one that has
/// it only when it used [`BUSIEST_MARGIN`] more over the window. The
/// thread that leaves the core gets back the set it had (none: anywhere).
pub fn core_threads_busiest() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        let asked = bogdy_core::switches::var("BOGDY_CORE_THREADS");
        let on = asked.as_deref().is_some_and(|v| v.trim().eq_ignore_ascii_case("busiest"));
        tracing::info!(on, "core: the busiest title thread gets a core of its own, ours stay off it (BOGDY_CORE_THREADS=busiest)");
        on
    })
}

/// Watcher passes (2 s each) over which `busiest` measures title threads.
const BUSIEST_WINDOW: u32 = 5;
/// How much more CPU (as a fraction) a title thread must have used over a
/// window than the core's holder to take the core over.
const BUSIEST_MARGIN: f64 = 0.15;
/// The least CPU over a window (100 ns units: 10 % of one processor for
/// 10 s) for a thread to take the core over.
const BUSIEST_LEAST: u64 = 10_000_000;

/// Of the title threads' CPU over a window (`(thread, 100 ns used)`), the
/// one that takes the core from `holder`, if one does
/// (`BOGDY_CORE_THREADS=busiest`).
fn busiest_pick(used: &[(u32, u64)], holder: u32) -> Option<u32> {
    let &(top, most) = used.iter().max_by_key(|&&(t, n)| (n, std::cmp::Reverse(t)))?;
    let held = used.iter().find(|&&(t, _)| t == holder).map_or(0, |&(_, n)| n);
    (top != holder && most >= BUSIEST_LEAST && most as f64 > held as f64 * (1.0 + BUSIEST_MARGIN)).then_some(top)
}

/// CPU a thread used since it started (kernel + user, 100 ns units).
fn thread_cpu(handle: *mut std::ffi::c_void) -> Option<u64> {
    use windows_sys::Win32::Foundation::FILETIME;
    use windows_sys::Win32::System::Threading::GetThreadTimes;
    let zero = FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 };
    let (mut created, mut exited, mut kernel, mut user) = (zero, zero, zero, zero);
    // SAFETY: a thread handle with query rights; four FILETIMEs to fill.
    if unsafe { GetThreadTimes(handle, &mut created, &mut exited, &mut kernel, &mut user) } == 0 {
        return None;
    }
    let n = |t: FILETIME| u64::from(t.dwHighDateTime) << 32 | u64::from(t.dwLowDateTime);
    Some(n(kernel) + n(user))
}

/// Threads the title made (or ours that run its code), never placed.
static TITLE_THREADS: std::sync::Mutex<Vec<u32>> = std::sync::Mutex::new(Vec::new());
/// The title's main thread (0: not started).
static MAIN_THREAD: AtomicU32 = AtomicU32::new(0);

/// A thread the title made, or one of ours that runs title code
/// (`placement::title_thread`). Nothing unless `BOGDY_CORE_THREADS=main`.
pub fn core_threads_title(thread: u32) {
    if thread == 0 || !core_threads_main() {
        return;
    }
    let mut known = TITLE_THREADS.lock().unwrap_or_else(|e| e.into_inner());
    if !known.contains(&thread) {
        known.push(thread);
    }
}

/// Called first by the title's main thread. With `BOGDY_CORE_THREADS=main`
/// it takes its core and the watcher starts.
pub fn core_threads_main_started() {
    use windows_sys::Win32::System::Threading::GetCurrentThreadId;
    if !core_threads_main() {
        return;
    }
    // SAFETY: no arguments.
    let thread = unsafe { GetCurrentThreadId() };
    core_threads_title(thread);
    if mode() == Mode::Lane {
        tracing::info!("BOGDY_CORE_THREADS=main: not with BOGDY_CORES=lane; nothing placed");
        return;
    }
    let sets = cpu_sets();
    let Some(core) = thread_plan().main_core else {
        tracing::info!("BOGDY_CORE_THREADS=main: no core of its own on this processor (fewer than six cores or no SMT)");
        return;
    };
    let Some((own, others)) = split_core(&sets, core) else {
        tracing::info!(core, "BOGDY_CORE_THREADS=main: the plan's core is not among the processor sets; nothing placed");
        return;
    };
    MAIN_THREAD.store(thread, Ordering::Relaxed);
    let ok = select(&own);
    tracing::info!(thread, core, own = ?own, ok, "BOGDY_CORE_THREADS=main: the title's main thread has a core of its own");
    if core_threads_busiest() {
        tracing::info!(window_s = BUSIEST_WINDOW * WATCH_EVERY.as_secs() as u32, "BOGDY_CORE_THREADS=busiest: the core moves to the busiest title thread after each window");
    }
    if let Err(error) = std::thread::Builder::new()
        .name("bogdy-core-threads".into())
        .spawn(move || watch(thread, own, others))
    {
        tracing::warn!(%error, "BOGDY_CORE_THREADS=main: no watcher thread; only the main thread is placed");
    }
}

/// The set ids of core `core` (fastest class, group 0) and all the others.
fn split_core(sets: &[Set], core: usize) -> Option<(Vec<u32>, Vec<u32>)> {
    let best = sets.iter().map(|s| s.class).max()?;
    let is_own = |s: &&Set| s.group == 0 && s.class == best && usize::from(s.core) == core;
    let own: Vec<u32> = sets.iter().filter(is_own).map(|s| s.id).collect();
    let others: Vec<u32> = sets.iter().filter(|s| !is_own(s)).map(|s| s.id).collect();
    (!own.is_empty() && !others.is_empty()).then_some((own, others))
}

/// A thread's selected CPU Set ids (empty: none, it may run anywhere).
fn selected(handle: *mut std::ffi::c_void) -> Option<Vec<u32>> {
    use windows_sys::Win32::System::Threading::GetThreadSelectedCpuSets;
    let mut ids = vec![0u32; 64];
    let mut count = 0u32;
    // SAFETY: a thread handle with query rights and a buffer of `ids.len()`.
    let ok = unsafe { GetThreadSelectedCpuSets(handle, ids.as_mut_ptr(), ids.len() as u32, &mut count) };
    if ok == 0 {
        return None;
    }
    ids.truncate(count as usize);
    Some(ids)
}

/// The set a thread of ours should have: `others` when it has none, its
/// own without `own` otherwise (`None`: as it is, or nothing would remain).
fn set_for_ours(current: &[u32], own: &[u32], others: &[u32]) -> Option<Vec<u32>> {
    if current.is_empty() {
        return Some(others.to_vec());
    }
    if !current.iter().any(|id| own.contains(id)) {
        return None;
    }
    let kept: Vec<u32> = current.iter().copied().filter(|id| !own.contains(id)).collect();
    (!kept.is_empty()).then_some(kept)
}

/// The process's threads now.
fn process_threads() -> Vec<u32> {
    use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, TH32CS_SNAPTHREAD, THREADENTRY32, Thread32First, Thread32Next,
    };
    use windows_sys::Win32::System::Threading::GetCurrentProcessId;
    let mut threads = Vec::new();
    // SAFETY: a snapshot of the system's threads, walked with a sized entry
    // and closed.
    unsafe {
        let process = GetCurrentProcessId();
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0);
        if snapshot == INVALID_HANDLE_VALUE {
            return threads;
        }
        let mut entry: THREADENTRY32 = std::mem::zeroed();
        entry.dwSize = size_of::<THREADENTRY32>() as u32;
        let mut more = Thread32First(snapshot, &mut entry) != 0;
        while more {
            if entry.th32OwnerProcessID == process {
                threads.push(entry.th32ThreadID);
            }
            more = Thread32Next(snapshot, &mut entry) != 0;
        }
        CloseHandle(snapshot);
    }
    threads
}

const WATCH_EVERY: std::time::Duration = std::time::Duration::from_secs(2);
/// A report line at most every this many passes (30 s), when something changed.
const WATCH_REPORT_PASSES: u32 = 15;

/// The watcher of `BOGDY_CORE_THREADS=main` (see [`core_threads_main`]).
fn watch(main: u32, own: Vec<u32>, others: Vec<u32>) {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{
        OpenThread, SetThreadSelectedCpuSets, THREAD_QUERY_LIMITED_INFORMATION, THREAD_SET_LIMITED_INFORMATION,
    };
    let access = THREAD_QUERY_LIMITED_INFORMATION | THREAD_SET_LIMITED_INFORMATION;
    // SAFETY: a thread of this process; the handle is kept for its life.
    let mut main_handle = unsafe { OpenThread(access, 0, main) };
    // `busiest`: the thread holding the core, the set it had before, and
    // the title threads' CPU at the window's start.
    let busiest = core_threads_busiest();
    let mut holder = main;
    let mut holder_before: Vec<u32> = Vec::new();
    let mut window_start: Vec<(u32, u64)> = Vec::new();
    let mut moves = 0u64;
    // Threads seen once (placed at the second sighting) and those done.
    let mut seen_once: Vec<u32> = Vec::new();
    let mut done: Vec<u32> = Vec::new();
    let (mut placed, mut refused, mut main_reset) = (0u64, 0u64, 0u64);
    let mut passes = 0u32;
    let mut said = (u64::MAX, u64::MAX, u64::MAX);
    loop {
        std::thread::sleep(WATCH_EVERY);
        passes += 1;
        // The main thread keeps its core (the title may have moved it).
        if !main_handle.is_null()
            && let Some(current) = selected(main_handle)
            && current != own
        {
            // SAFETY: the main thread's handle with set rights; system set ids.
            if unsafe { SetThreadSelectedCpuSets(main_handle, own.as_ptr(), own.len() as u32) } != 0 {
                main_reset += 1;
            }
        }
        let now = process_threads();
        let title = TITLE_THREADS.lock().unwrap_or_else(|e| e.into_inner()).clone();
        if busiest && passes.is_multiple_of(BUSIEST_WINDOW) {
            let at_end = title_cpu(&title, access);
            let used: Vec<(u32, u64)> = at_end
                .iter()
                .filter_map(|&(t, n)| window_start.iter().find(|&&(s, _)| s == t).map(|&(_, m)| (t, n.saturating_sub(m))))
                .collect();
            if let Some(next) = busiest_pick(&used, holder) {
                // SAFETY: a thread of this process; closed when it leaves the core.
                let next_handle = unsafe { OpenThread(access, 0, next) };
                if !next_handle.is_null() {
                    let next_before = selected(next_handle).unwrap_or_default();
                    // SAFETY: handles with set rights; system set ids (none: any processor).
                    let ok = unsafe { SetThreadSelectedCpuSets(next_handle, own.as_ptr(), own.len() as u32) } != 0;
                    if ok {
                        if !main_handle.is_null() {
                            // SAFETY: as above.
                            unsafe {
                                SetThreadSelectedCpuSets(main_handle, holder_before.as_ptr(), holder_before.len() as u32);
                                CloseHandle(main_handle);
                            }
                        }
                        let ms = |t: u32| used.iter().find(|&&(u, _)| u == t).map_or(0, |&(_, n)| n / 10_000);
                        moves += 1;
                        tracing::info!(
                            from = holder,
                            to = next,
                            from_ms = ms(holder),
                            to_ms = ms(next),
                            window_s = BUSIEST_WINDOW * WATCH_EVERY.as_secs() as u32,
                            moves,
                            "BOGDY_CORE_THREADS=busiest: the core of its own moves to the busiest title thread"
                        );
                        (main_handle, holder, holder_before) = (next_handle, next, next_before);
                    } else {
                        // SAFETY: opened above.
                        unsafe { CloseHandle(next_handle) };
                    }
                }
            }
            window_start = at_end;
        } else if busiest && window_start.is_empty() {
            window_start = title_cpu(&title, access);
        }
        done.retain(|t| now.contains(t));
        let mut next_once = Vec::new();
        for &t in &now {
            if t == main || t == holder || done.contains(&t) || title.contains(&t) {
                continue;
            }
            if !seen_once.contains(&t) {
                next_once.push(t);
                continue;
            }
            done.push(t);
            // SAFETY: a thread of this process, closed below.
            let handle = unsafe { OpenThread(access, 0, t) };
            if handle.is_null() {
                refused += 1;
                continue;
            }
            if let Some(current) = selected(handle)
                && let Some(set) = set_for_ours(&current, &own, &others)
            {
                // SAFETY: the handle has set rights; system set ids.
                if unsafe { SetThreadSelectedCpuSets(handle, set.as_ptr(), set.len() as u32) } != 0 {
                    placed += 1;
                } else {
                    refused += 1;
                }
            }
            // SAFETY: opened above.
            unsafe { CloseHandle(handle) };
        }
        seen_once = next_once;
        let state = (placed, refused, main_reset);
        // The first placements at once, then at most every 30 s.
        if state != said && (passes <= 2 || passes.is_multiple_of(WATCH_REPORT_PASSES)) {
            said = state;
            tracing::info!(
                placed,
                refused,
                main_reset,
                title_threads = title.len(),
                threads = now.len(),
                "BOGDY_CORE_THREADS=main: our threads kept off the main thread's core"
            );
        }
    }
}

/// The CPU each of `threads` used so far (`busiest`): those that could be
/// opened.
fn title_cpu(threads: &[u32], access: u32) -> Vec<(u32, u64)> {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::OpenThread;
    threads
        .iter()
        .filter_map(|&t| {
            // SAFETY: a thread of this process, closed below.
            let handle = unsafe { OpenThread(access, 0, t) };
            if handle.is_null() {
                return None;
            }
            let used = thread_cpu(handle);
            // SAFETY: opened above.
            unsafe { CloseHandle(handle) };
            used.map(|n| (t, n))
        })
        .collect()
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

    #[test]
    fn should_move_the_core_to_a_much_busier_title_thread() {
        // title-main waits (0.4 s of 10 s), a worker runs 6 s.
        let used = [(1, 4_000_000), (2, 60_000_000), (3, 30_000_000)];
        assert_eq!(busiest_pick(&used, 1), Some(2));
    }

    #[test]
    fn should_keep_the_core_when_the_holder_is_about_as_busy() {
        let used = [(1, 55_000_000), (2, 60_000_000)];
        assert_eq!(busiest_pick(&used, 1), None, "within the margin");
        assert_eq!(busiest_pick(&used, 2), None, "the holder is the busiest");
        assert_eq!(busiest_pick(&[(1, 0), (2, 5_000_000)], 1), None, "below the least");
        assert_eq!(busiest_pick(&[], 1), None);
    }

    #[test]
    fn should_take_the_core_from_a_holder_that_ended() {
        assert_eq!(busiest_pick(&[(2, 20_000_000)], 9), Some(2));
    }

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
    fn should_split_the_main_core_from_the_rest() {
        let (own, others) = split_core(&zen2_3600(), 5).expect("a split");
        assert_eq!(own, vec![0x10A, 0x10B]);
        assert_eq!(others.len(), 10);
        assert!(split_core(&zen2_3600(), 9).is_none());
    }

    #[test]
    fn should_keep_ours_off_the_main_core() {
        let own = [0x10A, 0x10B];
        let others: Vec<u32> = (0x100..0x10A).collect();
        assert_eq!(set_for_ours(&[], &own, &others), Some(others.clone()));
        // A CCX-placed thread on the hot complex loses only the main core.
        assert_eq!(set_for_ours(&[0x106, 0x107, 0x10A, 0x10B], &own, &others), Some(vec![0x106, 0x107]));
        assert_eq!(set_for_ours(&[0x100, 0x101], &own, &others), None);
        assert_eq!(set_for_ours(&[0x10A], &own, &others), None);
    }

    #[test]
    fn should_read_the_topology_by_l3() {
        let t = topology_of(&zen2_3600());
        assert_eq!(t.logical, 12);
        assert_eq!(t.complexes, vec![vec![0, 1, 2], vec![3, 4, 5]]);
        assert_eq!(bogdy_core::threadplan::plan(&t).main_core, Some(5));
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
