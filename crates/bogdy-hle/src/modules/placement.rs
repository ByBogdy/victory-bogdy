//! Which of the host's processors the title runs on.
//!
//! The console is uniform: eight cores of one kind with two hardware
//! threads each, seven of them the title's, which are the fourteen
//! processors its masks count. The title places its threads by those
//! numbers with `SetThreadGroupAffinity`, its only placement call (the five
//! recording threads share 8 to 12). On the console that only keeps groups
//! of threads apart; it says nothing about which of a host's cores are the
//! better ones, and a host has kinds: cores with a larger shared cache, or
//! cores of a faster class.
//!
//! `BOGDY_CORES` says what is done:
//! - `fast`, the default: the threads that run the title are bound to the
//!   host's better cores ([`better`]), with the layer's threads that do a
//!   frame's work beside them, and the title's masks are not passed on: the
//!   host's scheduler spreads those threads over those cores. Every other
//!   thread runs on all the processors the process was started with, so
//!   that compiles and writes do not take processors from the title's
//!   threads while the others idle: the layer's pipeline workers, its
//!   writers and watchers, the emulated console units (storage, XMA), and
//!   the host libraries' threads (the host D3D12's, the card driver's, the
//!   host's thread pool). The process itself is not bound: a thread's mask
//!   must lie inside its process's. A new thread starts with its process's
//!   mask, not its creator's (on Windows; Wine's server does the same), so
//!   each thread is bound by itself, before it runs anything of its own:
//!   - the title's main thread first thing (`spawn_main`'s start, [`title_thread`]);
//!   - every thread a title image creates: the title's `CreateThread` is
//!     this module's, which creates it suspended and binds it ([`CreateThread`]);
//!   - the layer's threads that run title code (the task queues' workers,
//!     delayed deliveries and completions, input callbacks, suspend
//!     routines) as each starts ([`title_thread`]);
//!   - the layer's frame threads as each starts (`bogdy_gpu::on_frame_thread`).
//!
//!   A mask a title image gives a thread with `SetThreadAffinityMask` (the
//!   video library's, for its own threads: one console processor) is not
//!   passed on either ([`SetThreadAffinityMask`]): it would take the thread
//!   off those cores, or put it on one processor of them.
//!
//!   A thread the card driver starts from the host's own side under Proton
//!   is not a Windows thread: it takes its creator's mask (Linux), which is
//!   all of the process's processors unless a bound thread created it. A host
//!   whose cores are all alike to the process binds nothing.
//! - `title`: the process is not bound, and a mask of console processors is
//!   translated: each console processor is one host core, taken in the
//!   host's order, and the thread may run on every hardware thread of the
//!   cores its mask names. (The call as it was put the five recording
//!   threads on two cores and a half on Windows, which numbers a core's two
//!   hardware threads next to each other: the other hardware thread of a
//!   recording thread's core busy for 76 to 84% of its running time, kernel
//!   traces.) A host that cannot give each console processor
//!   a core of its own gets no placement.
//! - `free`: nothing is bound and no mask is passed on.
#![allow(non_snake_case)]
// Title code calls this through its import table, passing pointers the real
// API would trust.
#![allow(clippy::not_unsafe_ptr_arg_deref)]

use std::ffi::c_void;
use std::sync::atomic::AtomicU64;
use std::sync::atomic::Ordering::Relaxed;
use std::sync::{Mutex, OnceLock};

use crate::modules::files::host;
use crate::{HleModule, hle_export};

/// `GROUP_AFFINITY`.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct GroupAffinity {
    mask: usize,
    group: u16,
    reserved: [u16; 3],
}

/// Processors the console gives a title, numbered from 0.
const CONSOLE_PROCESSORS: usize = 14;

/// Why the host has no core for each console processor.
#[derive(Clone, Copy)]
enum NoCores {
    /// The host would not describe its cores.
    NotTold,
    /// Its processors are in more than one group: a thread's mask names
    /// processors of one group only.
    Groups,
    /// It has this many cores of its fastest kind, fewer than the console
    /// has processors.
    Few(usize),
}

/// The host's cores of its fastest kind in the host's order, as the mask of
/// each core's processors: the first [`CONSOLE_PROCESSORS`] of them, one
/// for each console processor.
fn cores() -> &'static Result<[u64; CONSOLE_PROCESSORS], NoCores> {
    static CORES: OnceLock<Result<[u64; CONSOLE_PROCESSORS], NoCores>> = OnceLock::new();
    CORES.get_or_init(|| {
        let cores = host_cores();
        match &cores {
            Ok(cores) => tracing::info!(
                "thread placement: a console processor is a host core; console processors 0 to {} are the host's \
                 processors {}",
                CONSOLE_PROCESSORS - 1,
                cores.iter().map(|&core| listed(core)).collect::<Vec<_>>().join(", ")
            ),
            Err(why) => tracing::info!(
                "thread placement: the host has no core for each of the console's {CONSOLE_PROCESSORS} processors \
                 ({}); the title's placement of its threads is not passed on",
                match why {
                    NoCores::NotTold => "it would not describe its cores".to_owned(),
                    NoCores::Groups => "its processors are in more than one group".to_owned(),
                    NoCores::Few(cores) => format!("it has {cores} cores of its fastest kind"),
                }
            ),
        }
        cores
    })
}

/// `RelationProcessorCore`.
const CORE: u32 = 0;
/// `RelationCache`.
const CACHE: u32 = 2;

/// The host's description of itself by `relation`
/// (`GetLogicalProcessorInformationEx`): of each entry, its bytes.
fn described(relation: u32) -> Option<Vec<Vec<u8>>> {
    let describe = host!("kernel32.dll", "GetLogicalProcessorInformationEx": extern "system" fn(u32, *mut u8, *mut u32) -> i32);
    let mut len = 0u32;
    describe(relation, std::ptr::null_mut(), &mut len);
    // (In 8-byte words: the entries hold 8-byte masks.)
    let mut words = vec![0u64; (len as usize).div_ceil(8)];
    if len == 0 || describe(relation, words.as_mut_ptr().cast(), &mut len) == 0 {
        return None;
    }
    let bytes: Vec<u8> = words.iter().flat_map(|w| w.to_le_bytes()).take(len as usize).collect();
    let mut entries = Vec::new();
    let mut at = 0;
    while at + 8 <= bytes.len() {
        let size = word(&bytes, at + 4, 4) as usize;
        if size < 8 || at + size > bytes.len() {
            return None;
        }
        if word(&bytes, at, 4) as u32 == relation {
            entries.push(bytes[at..at + size].to_vec());
        }
        at += size;
    }
    Some(entries)
}

/// The `n` bytes of `bytes` at `at` as a number.
fn word(bytes: &[u8], at: usize, n: usize) -> u64 {
    bytes[at..at + n].iter().rev().fold(0u64, |v, &b| v << 8 | u64::from(b))
}

/// The host's cores: of each, its efficiency class and its processors.
fn classed_cores() -> Result<Vec<(u8, u64)>, NoCores> {
    /// A `SYSTEM_LOGICAL_PROCESSOR_INFORMATION_EX` of a core with one group:
    /// relationship and size, flags, efficiency class, 20 reserved bytes,
    /// the group count at 30, the group's mask at 32 and its number at 40.
    const ENTRY: usize = 48;
    let mut found = Vec::new();
    for entry in described(CORE).ok_or(NoCores::NotTold)? {
        if entry.len() < ENTRY {
            return Err(NoCores::NotTold);
        }
        if word(&entry, 30, 2) != 1 || word(&entry, 40, 2) != 0 {
            return Err(NoCores::Groups);
        }
        found.push((entry[9], word(&entry, 32, 8)));
    }
    Ok(found)
}

/// The host's better cores, as a mask of their processors: of its cores of
/// the fastest class, those under the largest third-level cache where the
/// sizes of those caches differ (a processor with the stacked cache on one
/// half of its cores), else all of that class. `None` where the host does
/// not describe its cores or has several processor groups.
fn better() -> Option<u64> {
    /// A cache's entry: its level at 8, its size at 12, its processors'
    /// mask at 40 and their group at 48.
    const ENTRY: usize = 56;
    let cores = classed_cores().ok()?;
    let fastest = cores.iter().map(|core| core.0).max()?;
    let fast = cores.iter().filter(|core| core.0 == fastest).fold(0, |all, core| all | core.1);
    // (size, the processors under it) of each third-level cache over them.
    let caches: Vec<(u64, u64)> = described(CACHE)
        .unwrap_or_default()
        .iter()
        .filter(|entry| entry.len() >= ENTRY && entry[8] == 3 && word(entry, 48, 2) == 0)
        .map(|entry| (word(entry, 12, 4), word(entry, 40, 8)))
        .filter(|cache| cache.1 & fast != 0)
        .collect();
    let largest = caches.iter().map(|cache| cache.0).max();
    let under = caches.iter().filter(|cache| Some(cache.0) == largest).fold(0, |all, cache| all | cache.1);
    Some(if under & fast != 0 { under & fast } else { fast })
}

/// What `BOGDY_CORES` asks for (the module's text).
#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Fast,
    Title,
    Free,
}

/// The mode, read when first asked ([`start`]).
fn mode() -> Mode {
    static MODE: OnceLock<Mode> = OnceLock::new();
    *MODE.get_or_init(|| {
        let asked = bogdy_core::switches::var("BOGDY_CORES");
        let (mode, known) = mode_of(asked.as_deref());
        if !known {
            tracing::warn!(
                "thread placement: BOGDY_CORES={} is none of fast, title, free, lane and ccx; fast is used",
                asked.as_deref().unwrap_or_default()
            );
        }
        if mode == Mode::Free {
            tracing::info!("thread placement: BOGDY_CORES=free; nothing is bound");
        }
        mode
    })
}

/// The mode `BOGDY_CORES` asks for, and whether the word is known. `lane`
/// and `ccx` are the GPU crate's soft placements by CPU Sets (`cores.rs`):
/// here they bind as `fast` does (nothing on a host whose cores are alike).
fn mode_of(asked: Option<&str>) -> (Mode, bool) {
    match asked.map(|v| v.trim().to_ascii_lowercase()).as_deref() {
        Some("title") => (Mode::Title, true),
        Some("free") => (Mode::Free, true),
        None | Some("" | "fast" | "lane" | "1" | "ccx" | "l3") => (Mode::Fast, true),
        Some(_) => (Mode::Fast, false),
    }
}

/// Reads the mode and, in [`Mode::Fast`], which processors threads are
/// bound to, and has the layer's frame threads bound as they start. Called
/// once, before any title code runs.
pub fn start() {
    if bound_to().is_some() {
        #[cfg(feature = "diagnostics")]
        bogdy_gpu::on_report(report);
    }
    // The frame threads call back for their binding and, with
    // `BOGDY_RECORD_PRIORITY`, their priority.
    if bound_to().is_some() || record_priority().level().is_some() {
        bogdy_gpu::on_frame_thread(frame_thread);
    }
    if record_priority().level().is_some() {
        bogdy_gpu::on_submit_thread(submit_thread);
    }
}

/// `BOGDY_RECORD_PRIORITY` (v1.2 batch 2; larp-amd PR #248's finding that the
/// recording threads sat ready without a processor a quarter of the time):
/// the priority of the title's recording threads (the ones it places on
/// console processors 8 to 12), of the layer's frame threads and of the
/// thread that submits the lists. Above normal by default since V1.2 (`0` or
/// `off`: not raised); a thread is only raised,
/// never lowered, and the title's own later `SetThreadPriority` for a
/// raised thread cannot take it below the level.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RecordPriority {
    Off,
    /// `above`: above normal.
    Above,
    /// `highest`.
    Highest,
}

impl RecordPriority {
    fn from_switch(asked: Option<&str>) -> Self {
        match asked.map(|v| v.trim().to_ascii_lowercase()).as_deref() {
            Some("0" | "off") => Self::Off,
            Some("highest") => Self::Highest,
            _ => Self::Above,
        }
    }

    /// The Windows thread priority, if raised.
    fn level(self) -> Option<i32> {
        match self {
            Self::Off => None,
            Self::Above => Some(1),
            Self::Highest => Some(2),
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Above => "above normal",
            Self::Highest => "highest",
        }
    }
}

/// [`RecordPriority`] from `BOGDY_RECORD_PRIORITY`, read once.
fn record_priority() -> RecordPriority {
    static MODE: OnceLock<RecordPriority> = OnceLock::new();
    *MODE.get_or_init(|| {
        let mode = RecordPriority::from_switch(std::env::var("BOGDY_RECORD_PRIORITY").ok().as_deref());
        bogdy_gpu::v12::note("RECORD_PRIORITY", mode.name());
        mode
    })
}

/// The console processors the title's recording threads share (8 to 12; no
/// other thread of the title has this mask).
const RECORDING_MASK: u64 = 0b1_1111 << 8;

/// Whether a title thread placed on `mask` is a recording thread.
fn is_recording_mask(mask: u64) -> bool {
    mask == RECORDING_MASK
}

/// The priority to pass on for a thread raised to `level`: never below it.
fn at_least(asked: i32, level: i32) -> i32 {
    asked.max(level)
}

/// Threads raised so far: the title's recording threads, the layer's frame
/// threads, the submitting thread; and the ids of the recording threads.
static RAISED: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];
static RECORDING_THREADS: Mutex<Vec<u32>> = Mutex::new(Vec::new());

/// Tells the switch line how many threads were raised.
fn note_raised() {
    let n = |i: usize| RAISED[i].load(Relaxed);
    bogdy_gpu::v12::note(
        "RECORD_PRIORITY",
        format!(
            "{} ({} recording threads, {} frame threads, {} submitting)",
            record_priority().name(),
            n(0),
            n(1),
            n(2)
        ),
    );
}

/// Raises `thread` to at least `level`; false if the host refused.
fn raise(thread: *mut c_void, level: i32) -> bool {
    let get = host!("kernel32.dll", "GetThreadPriority": extern "system" fn(*mut c_void) -> i32);
    let set = host!("kernel32.dll", "SetThreadPriority": extern "system" fn(*mut c_void, i32) -> i32);
    let now = get(thread);
    // (0x7fffffff: the host would not say; the level is set as it is.)
    let wanted = if now == i32::MAX { level } else { at_least(now, level) };
    wanted == now || set(thread, wanted) != 0
}

/// A recording thread of the title: raised, and remembered by id so that its
/// own `SetThreadPriority` cannot lower it ([`SetThreadPriority`]).
fn recording_thread(thread: *mut c_void, level: i32) {
    let id = host!("kernel32.dll", "GetThreadId": extern "system" fn(*mut c_void) -> u32)(thread);
    let mut known = RECORDING_THREADS.lock().unwrap_or_else(|e| e.into_inner());
    if id == 0 || known.contains(&id) {
        return;
    }
    known.push(id);
    drop(known);
    if raise(thread, level) {
        RAISED[0].fetch_add(1, Relaxed);
        note_raised();
    }
}

/// The level a thread of the title is held at: that of a recording thread.
fn held_level(thread: *mut c_void) -> Option<i32> {
    let level = record_priority().level()?;
    let id = host!("kernel32.dll", "GetThreadId": extern "system" fn(*mut c_void) -> u32)(thread);
    RECORDING_THREADS
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .contains(&id)
        .then_some(level)
}

/// The calling thread submits the title's lists: raised.
fn submit_thread() {
    if let Some(level) = record_priority().level()
        && raise(current_thread(), level)
    {
        RAISED[2].fetch_add(1, Relaxed);
        note_raised();
    }
}

/// The processors the title's threads and the layer's frame threads are
/// bound to (the module's text): in [`Mode::Fast`] the host's better cores
/// within the process's processors, where they are fewer than those;
/// otherwise none, and nothing is bound.
fn bound_to() -> Option<usize> {
    static BOUND: OnceLock<Option<usize>> = OnceLock::new();
    *BOUND.get_or_init(|| if mode() == Mode::Fast { chosen() } else { None })
}

fn chosen() -> Option<usize> {
    let process = host!("kernel32.dll", "GetCurrentProcess": extern "system" fn() -> *mut c_void)();
    let get = host!("kernel32.dll", "GetProcessAffinityMask": extern "system" fn(*mut c_void, *mut usize, *mut usize) -> i32);
    let (mut allowed, mut system) = (0usize, 0usize);
    if get(process, &mut allowed, &mut system) == 0 {
        tracing::warn!("thread placement: the host would not say the process's processors; nothing is bound");
        return None;
    }
    let Some(better) = better() else {
        tracing::info!("thread placement: the host does not describe its cores in one group; nothing is bound");
        return None;
    };
    // (Inside what the process was started with.)
    let wanted = better & allowed as u64;
    if wanted == 0 || wanted == allowed as u64 {
        tracing::info!(
            processors = listed(allowed as u64),
            "thread placement: the host's cores are all alike to the process; nothing is bound"
        );
        return None;
    }
    tracing::info!(
        bound = listed(wanted),
        free = listed(allowed as u64),
        "thread placement: the title's threads and the layer's frame threads are bound to the host's better cores \
         as each starts; every other thread (pipeline compiles, the layer's writers, storage and XMA, the host \
         libraries' threads) runs on all of the process's processors"
    );
    Some(wanted as usize)
}

/// Whose a bound thread is.
#[derive(Clone, Copy)]
enum Side {
    Title,
    Layer,
}

/// Threads bound so far: the title's, the layer's frame threads; and binds
/// the host refused.
static BOUND_THREADS: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];

/// Binds `thread` to [`bound_to`]'s processors, if any.
fn bind(thread: *mut c_void, side: Side) {
    let Some(mask) = bound_to() else { return };
    let set = host!("kernel32.dll", "SetThreadAffinityMask": extern "system" fn(*mut c_void, usize) -> usize);
    if set(thread, mask) == 0 {
        if BOUND_THREADS[2].fetch_add(1, Relaxed) == 0 {
            tracing::warn!(
                error = %std::io::Error::last_os_error(),
                "thread placement: the host refused to bind a thread; it runs on all of the process's processors"
            );
        }
        return;
    }
    BOUND_THREADS[side as usize].fetch_add(1, Relaxed);
}

fn current_thread() -> *mut c_void {
    host!("kernel32.dll", "GetCurrentThread": extern "system" fn() -> *mut c_void)()
}

/// Binds the calling thread, one that runs title code, where the title's
/// threads run (the module's text). Called first by such a thread.
pub fn title_thread() {
    console_float_mode();
    bind(current_thread(), Side::Title);
    // SAFETY: no arguments.
    bogdy_gpu::core_threads_title(unsafe { windows_sys::Win32::System::Threading::GetCurrentThreadId() });
}

/// [`title_thread`] for the title's main thread; with
/// `BOGDY_CORE_THREADS=main` it also takes a core of its own.
pub fn title_main_thread() {
    title_thread();
    super::waitstats::main_thread();
    bogdy_gpu::core_threads_main_started();
}

/// [`title_thread`] for a thread of the layer's that does a frame's work
/// (`bogdy_gpu::on_frame_thread`).
fn frame_thread() {
    bind(current_thread(), Side::Layer);
    if let Some(level) = record_priority().level()
        && raise(current_thread(), level)
    {
        RAISED[1].fetch_add(1, Relaxed);
        note_raised();
    }
}

/// The report's line, when threads were bound since the last one.
#[cfg(feature = "diagnostics")]
fn report() {
    static SAID: Mutex<[u64; 3]> = Mutex::new([0; 3]);
    let now: [u64; 3] = std::array::from_fn(|i| BOUND_THREADS[i].load(Relaxed));
    let mut said = SAID.lock().unwrap_or_else(|e| e.into_inner());
    if *said == now {
        return;
    }
    *said = now;
    tracing::debug!(
        "thread placement: bound to the better cores so far: {} title threads, {} of the layer's frame threads; \
         {} binds refused",
        now[0],
        now[1],
        now[2]
    );
}

/// `CREATE_SUSPENDED`.
const CREATE_SUSPENDED: u32 = 4;

/// MXCSR's flush-to-zero (results) and denormals-are-zero (inputs) bits.
const FTZ_DAZ: u32 = 0x8000 | 0x0040;

/// `BOGDY_DENORMALS=flush` (or `1`): the title's threads flush denormal
/// floats to zero, so that decaying values (reverb tails, physics) do not
/// take the processor's slow path. Off unless set. The idea is larp pull
/// request 4630's.
fn flush_denormals() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        let on = flush_denormals_from(std::env::var("BOGDY_DENORMALS").ok().as_deref());
        bogdy_gpu::v12::note("DENORMALS", if on { "flush" } else { "as the title sets them" });
        on
    })
}

fn flush_denormals_from(value: Option<&str>) -> bool {
    value.is_some_and(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "flush" | "1" | "on"))
}

fn set_ftz_daz() {
    #[cfg(target_arch = "x86_64")]
    // SAFETY: reads and writes this thread's own MXCSR; only the two flush
    // bits change.
    unsafe {
        let mut csr = 0u32;
        std::arch::asm!("stmxcsr [{}]", in(reg) &raw mut csr, options(nostack));
        csr |= FTZ_DAZ;
        std::arch::asm!("ldmxcsr [{}]", in(reg) &raw const csr, options(nostack));
    }
}

/// The calling thread's float mode, where `BOGDY_DENORMALS` asks for it.
pub fn console_float_mode() {
    if flush_denormals() {
        set_ftz_daz();
    }
}

/// A title thread's routine and parameter, for [`flushed_start`].
struct Start {
    routine: extern "system" fn(*mut c_void) -> u32,
    parameter: *mut c_void,
}

extern "system" fn flushed_start(start: *mut c_void) -> u32 {
    // SAFETY: the box `CreateThread` made for this thread alone.
    let start = unsafe { Box::from_raw(start.cast::<Start>()) };
    let (routine, parameter) = (start.routine, start.parameter);
    drop(start);
    set_ftz_daz();
    routine(parameter)
}

/// A title image's new thread, bound where the title's threads run (the
/// module's text) before it runs: created suspended, bound, then let go
/// unless the title asked for it suspended.
pub extern "system" fn CreateThread(
    attributes: *const c_void,
    stack: usize,
    start: *const c_void,
    parameter: *mut c_void,
    flags: u32,
    id: *mut u32,
) -> *mut c_void {
    let create = host!("kernel32.dll", "CreateThread": extern "system" fn(*const c_void, usize, *const c_void, *mut c_void, u32, *mut u32) -> *mut c_void);
    let (start, parameter, boxed) = if flush_denormals() && !start.is_null() {
        // SAFETY: the title's thread routine, of this signature.
        let routine = unsafe { std::mem::transmute::<*const c_void, extern "system" fn(*mut c_void) -> u32>(start) };
        let boxed = Box::into_raw(Box::new(Start { routine, parameter })).cast::<c_void>();
        (flushed_start as *const c_void, boxed, boxed)
    } else {
        (start, parameter, std::ptr::null_mut())
    };
    let thread = if bound_to().is_none() {
        create(attributes, stack, start, parameter, flags, id)
    } else {
        create(attributes, stack, start, parameter, flags | CREATE_SUSPENDED, id)
    };
    if thread.is_null() && !boxed.is_null() {
        // SAFETY: no thread took the box.
        drop(unsafe { Box::from_raw(boxed.cast::<Start>()) });
    }
    if !thread.is_null() && bogdy_gpu::core_threads_main() {
        // SAFETY: the handle the host just returned.
        bogdy_gpu::core_threads_title(unsafe { windows_sys::Win32::System::Threading::GetThreadId(thread) });
    }
    if bound_to().is_none() {
        return thread;
    }
    if thread.is_null() {
        return thread;
    }
    bind(thread, Side::Title);
    if flags & CREATE_SUSPENDED == 0 {
        host!("kernel32.dll", "ResumeThread": extern "system" fn(*mut c_void) -> u32)(thread);
    }
    thread
}

/// A title image's mask for a thread: in [`Mode::Fast`] not passed on (the
/// module's text; the answer is the mask the thread is taken to have, the
/// better cores); in the other modes the host's call as it is.
pub extern "system" fn SetThreadAffinityMask(thread: *mut c_void, mask: usize) -> usize {
    static SAID: std::sync::Once = std::sync::Once::new();
    match bound_to() {
        Some(bound) => {
            SAID.call_once(|| {
                tracing::debug!(
                    asked = listed(mask as u64),
                    "thread placement: a title image places a thread with SetThreadAffinityMask; not passed on"
                )
            });
            bound
        }
        None => host!("kernel32.dll", "SetThreadAffinityMask": extern "system" fn(*mut c_void, usize) -> usize)(thread, mask),
    }
}

/// The title's thread priorities, but for the lowest two, which become
/// "below normal". Six of the title's threads run at "idle", the streaming
/// pager's among them; on the console they have what the rest of the title
/// leaves of its cores. A PC's processors are also wanted by other programs
/// and by the layer's own workers (up to 24 when pipelines are made): with
/// every processor busy such a thread runs once in a few seconds, when the
/// host's scheduler takes pity, and the loading that waits for it with it.
/// `BOGDY_TITLE_PRIORITIES=0`: as the title sets them. `normal` (v1.2, to A/B
/// the pop-in of streamed objects): its idle and lowest threads run at normal
/// priority, as the recording threads do, so the streaming pager is not the
/// last thread a saturated processor serves.
fn title_priority(asked: i32) -> i32 {
    title_priority_by(TitlePriorities::BelowNormal, asked)
}

/// What the layer does with the priorities the title asks for
/// (`BOGDY_TITLE_PRIORITIES`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TitlePriorities {
    /// Passed on as the title sets them (`0`).
    AsSet,
    /// Its idle and lowest threads at below normal (the default, but for V1.2).
    BelowNormal,
    /// Its idle and lowest threads at normal (`normal`).
    Normal,
    /// Its idle and lowest threads at highest (the default since V1.2: the
    /// streaming pager and the other threads it keeps idle win every
    /// processor).
    Highest,
    /// As `below`, and the threads it sets to highest or above held at
    /// normal (`cap`, v1.2 batch 2: the idea of a cap on the title's busy
    /// polling job threads on a CPU with few cores).
    Cap,
}

impl TitlePriorities {
    fn from_switch(asked: Option<&str>) -> Self {
        match asked.map(|v| v.trim().to_ascii_lowercase()).as_deref() {
            Some("0") => Self::AsSet,
            Some("highest") => Self::Highest,
            Some("normal") => Self::Normal,
            Some("cap") => Self::Cap,
            _ => Self::BelowNormal,
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::AsSet => "as the title sets them",
            Self::BelowNormal => "idle and lowest at below normal",
            Self::Normal => "idle and lowest at normal",
            Self::Highest => "idle and lowest at highest",
            Self::Cap => "idle and lowest at below normal, highest and above at normal",
        }
    }
}

/// The priority passed on for the one the title asked for, in `mode`.
fn title_priority_by(mode: TitlePriorities, asked: i32) -> i32 {
    const IDLE: i32 = -15;
    const LOWEST: i32 = -2;
    const BELOW_NORMAL: i32 = -1;
    const NORMAL: i32 = 0;
    const HIGHEST: i32 = 2;
    match (mode, asked) {
        (TitlePriorities::AsSet, other) => other,
        (TitlePriorities::BelowNormal | TitlePriorities::Cap, IDLE..=LOWEST) => BELOW_NORMAL,
        (TitlePriorities::Normal, IDLE..=LOWEST) => NORMAL,
        (TitlePriorities::Highest, IDLE..=LOWEST) => HIGHEST,
        // Highest (2) and time critical (15); what lies between stays.
        (TitlePriorities::Cap, HIGHEST..=i32::MAX) => NORMAL,
        (_, other) => other,
    }
}

/// `BOGDY_TITLE_PRIO_CLAMP` (V1.6-test6: default on; `0`/`off` as V1.5): the priority the
/// title's threads get (after [`TitlePriorities`]) is held at above normal at
/// most; time critical (15) passes as asked. On a 6-core/12-thread CPU threads
/// at highest crowd out the ones the title waits for (priority inversion).
/// [Androtim/MiniXS b33d725 (#501, v2.1.0-rc.4, `LARP_TITLE_PRIORITY_MAX`
/// default 1, larp-hle kernel.rs), GPL-3.0-or-later; adapted as an opt-in
/// switch at our placement HLE.]
fn title_prio_clamp() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        let on = title_prio_clamp_from(std::env::var("BOGDY_TITLE_PRIO_CLAMP").ok().as_deref());
        bogdy_gpu::v12::note("TITLE_PRIO_CLAMP", if on { "on (above normal at most)" } else { "off" });
        on
    })
}

fn title_prio_clamp_from(asked: Option<&str>) -> bool {
    !matches!(asked.map(str::trim), Some("0" | "off" | "false"))
}

/// `priority` held at above normal (1) at most, time critical (15) kept.
fn clamped_title_priority(priority: i32) -> i32 {
    const ABOVE_NORMAL: i32 = 1;
    const TIME_CRITICAL: i32 = 15;
    if priority == TIME_CRITICAL { priority } else { priority.min(ABOVE_NORMAL) }
}

/// [`title_priority`].
pub extern "system" fn SetThreadPriority(thread: *mut c_void, priority: i32) -> i32 {
    static MODE: std::sync::OnceLock<TitlePriorities> = std::sync::OnceLock::new();
    let mode = *MODE.get_or_init(|| {
        let mode = TitlePriorities::from_switch(std::env::var("BOGDY_TITLE_PRIORITIES").ok().as_deref());
        bogdy_gpu::v12::note("TITLE_PRIORITIES", mode.name());
        mode
    });
    let mut priority = title_priority_by(mode, priority);
    if title_prio_clamp() {
        priority = clamped_title_priority(priority);
    }
    // A raised recording thread keeps its level (`BOGDY_RECORD_PRIORITY`).
    if let Some(level) = held_level(thread) {
        priority = at_least(priority, level);
    }
    host!("kernel32.dll", "SetThreadPriority": extern "system" fn(*mut c_void, i32) -> i32)(thread, priority)
}

fn host_cores() -> Result<[u64; CONSOLE_PROCESSORS], NoCores> {
    // (efficiency class, the core's processors)
    let found = classed_cores()?;
    // On a host with two kinds of core, the faster kind (the higher class).
    let fastest = found.iter().map(|core| core.0).max().ok_or(NoCores::NotTold)?;
    let mut masks: Vec<u64> = found.iter().filter(|core| core.0 == fastest && core.1 != 0).map(|core| core.1).collect();
    masks.sort_unstable_by_key(|mask| mask.trailing_zeros());
    if masks.len() < CONSOLE_PROCESSORS {
        return Err(NoCores::Few(masks.len()));
    }
    Ok(std::array::from_fn(|k| masks[k]))
}

/// The processors of `mask` as text: "8-12", "0-7, 13".
fn listed(mask: u64) -> String {
    let mut out: Vec<String> = Vec::new();
    let mut n = 0;
    while n < 64 {
        if mask >> n & 1 == 0 {
            n += 1;
            continue;
        }
        let first = n;
        while n < 64 && mask >> n & 1 == 1 {
            n += 1;
        }
        out.push(if n - 1 == first { format!("{first}") } else { format!("{first}-{}", n - 1) });
    }
    out.join(", ")
}

/// What the layer does with a mask the title places a thread with, in
/// [`Mode::Title`].
enum Placed {
    /// A mask of console processors: these host processors.
    Host(u64),
    /// A mask of console processors on a host with no core for each: the
    /// thread is not placed.
    Dropped,
    /// Not console processors (no processor, or one past the console's:
    /// the title's mask of "all", which it makes from the host's own
    /// count): to the host as it is.
    AsItIs,
}

fn placed(mask: u64) -> Placed {
    if mask == 0 || mask >> CONSOLE_PROCESSORS != 0 {
        return Placed::AsItIs;
    }
    match cores() {
        Ok(cores) => Placed::Host(
            (0..CONSOLE_PROCESSORS).filter(|k| mask >> k & 1 == 1).fold(0, |host, k| host | cores[k]),
        ),
        Err(_) => Placed::Dropped,
    }
}

/// Says each mask of console processors the title places threads with once,
/// with what became of it.
fn said(mask: u64, host: Option<u64>, done: bool) {
    static SAID: Mutex<Vec<u64>> = Mutex::new(Vec::new());
    let mut said = SAID.lock().unwrap_or_else(|e| e.into_inner());
    if said.contains(&mask) {
        return;
    }
    said.push(mask);
    match host {
        Some(host) => tracing::debug!(
            console = listed(mask),
            host = listed(host),
            accepted = done,
            "thread placement: the title places a thread on console processors; it runs on the host's"
        ),
        None => tracing::debug!(console = listed(mask), "thread placement: the title places a thread on console processors; not passed on"),
    }
}

/// The title's placement of a thread: not passed on, or translated from the
/// console's processors to the host's, by the mode (the module's text).
pub extern "system" fn SetThreadGroupAffinity(
    thread: *mut c_void,
    affinity: *const GroupAffinity,
    previous: *mut GroupAffinity,
) -> i32 {
    let set = host!("kernel32.dll", "SetThreadGroupAffinity": extern "system" fn(*mut c_void, *const GroupAffinity, *mut GroupAffinity) -> i32);
    if affinity.is_null() {
        return set(thread, affinity, previous);
    }
    // SAFETY: the title passes a `GROUP_AFFINITY`.
    let asked = unsafe { affinity.read_unaligned() };
    if let Some(level) = record_priority().level()
        && is_recording_mask(asked.mask as u64)
    {
        recording_thread(thread, level);
    }
    if is_recording_mask(asked.mask as u64) && super::waitstats::on() {
        super::waitstats::recorder(host!("kernel32.dll", "GetThreadId": extern "system" fn(*mut c_void) -> u32)(thread));
    }
    let placed = if mode() == Mode::Title { placed(asked.mask as u64) } else { Placed::Dropped };
    match placed {
        Placed::AsItIs => set(thread, affinity, previous),
        Placed::Host(mask) => {
            // (The group as the title has it: it reads the thread's own
            // first, and the cores are all of group 0.)
            let host = GroupAffinity { mask: mask as usize, ..asked };
            let done = set(thread, &host, previous);
            said(asked.mask as u64, Some(mask), done != 0);
            done
        }
        Placed::Dropped => {
            said(asked.mask as u64, None, true);
            if previous.is_null() {
                return 1;
            }
            // What the thread has, as the call would have told it.
            let get = host!("kernel32.dll", "GetThreadGroupAffinity": extern "system" fn(*mut c_void, *mut GroupAffinity) -> i32);
            get(thread, previous)
        }
    }
}

pub(crate) fn module() -> HleModule {
    HleModule {
        name: "placement",
        dlls: &[
            "kernel32.dll",
            "kernelbase.dll",
            "api-ms-win-core-processtopology-*",
            "api-ms-win-core-processthreads-*",
        ],
        exports: vec![
            hle_export!(SetThreadGroupAffinity),
            hle_export!(SetThreadAffinityMask),
            hle_export!(SetThreadPriority),
            hle_export!(CreateThread),
        ],
    }
}

#[cfg(test)]
mod priority_tests {
    use super::*;

    /// The title's idle and lowest threads run below normal; the others as it sets them.
    #[test]
    fn no_title_thread_waits_for_idle_processors() {
        let given: Vec<i32> = [-15, -2, -1, 0, 1, 2, 15].into_iter().map(title_priority).collect();
        assert_eq!(given, [-1, -1, -1, 0, 1, 2, 15]);
    }

    #[test]
    fn should_read_the_switch_words() {
        assert_eq!(TitlePriorities::from_switch(None), TitlePriorities::BelowNormal);
        assert_eq!(TitlePriorities::from_switch(Some("")), TitlePriorities::BelowNormal);
        assert_eq!(TitlePriorities::from_switch(Some("1")), TitlePriorities::BelowNormal);
        assert_eq!(TitlePriorities::from_switch(Some("highest")), TitlePriorities::Highest);
        assert_eq!(TitlePriorities::from_switch(Some(" 0 ")), TitlePriorities::AsSet);
        assert_eq!(TitlePriorities::from_switch(Some("Normal")), TitlePriorities::Normal);
    }

    /// `normal` lifts the idle and lowest threads to normal and touches no other; `0` touches none.
    #[test]
    fn should_pass_priorities_on_by_mode() {
        let all = [-15, -2, -1, 0, 1, 2, 15];
        let by = |mode| all.map(|p| title_priority_by(mode, p));
        assert_eq!(by(TitlePriorities::Normal), [0, 0, -1, 0, 1, 2, 15]);
        assert_eq!(by(TitlePriorities::AsSet), all);
        assert_eq!(by(TitlePriorities::BelowNormal), [-1, -1, -1, 0, 1, 2, 15]);
        // v1.2 batch 2: highest lifts idle and lowest to 2; cap holds 2 and 15 at normal.
        assert_eq!(by(TitlePriorities::Highest), [2, 2, -1, 0, 1, 2, 15]);
        assert_eq!(by(TitlePriorities::Cap), [-1, -1, -1, 0, 1, 0, 0]);
    }

    /// V1.6 `BOGDY_TITLE_PRIO_CLAMP`: on unless `0`; highest goes to above
    /// normal, time critical and anything lower pass as they are.
    #[test]
    fn should_clamp_title_priority_at_above_normal_when_asked() {
        assert!(title_prio_clamp_from(None));
        assert!(!title_prio_clamp_from(Some("0")));
        assert!(!title_prio_clamp_from(Some("off")));
        assert!(title_prio_clamp_from(Some(" 1 ")));
        let all = [-15, -2, -1, 0, 1, 2, 15];
        assert_eq!(all.map(clamped_title_priority), [-15, -2, -1, 0, 1, 1, 15]);
        // With the V1.2 `highest` mode the lifted idle threads land at above normal.
        let lifted = all.map(|p| clamped_title_priority(title_priority_by(TitlePriorities::Highest, p)));
        assert_eq!(lifted, [1, 1, -1, 0, 1, 1, 15]);
    }

    #[test]
    fn should_know_lane_and_ccx_as_fast_binding() {
        assert!(mode_of(None) == (Mode::Fast, true));
        assert!(mode_of(Some(" lane ")) == (Mode::Fast, true));
        assert!(mode_of(Some("CCX")) == (Mode::Fast, true));
        assert!(mode_of(Some("title")) == (Mode::Title, true));
        assert!(mode_of(Some("free")) == (Mode::Free, true));
        assert!(mode_of(Some("bogus")) == (Mode::Fast, false));
    }

    #[test]
    fn should_read_the_new_title_priority_words() {
        assert_eq!(TitlePriorities::from_switch(Some("highest")), TitlePriorities::Highest);
        assert_eq!(TitlePriorities::from_switch(Some(" Cap ")), TitlePriorities::Cap);
    }

    #[test]
    fn should_read_the_record_priority_words_and_raise_by_default() {
        assert_eq!(RecordPriority::from_switch(Some("0")), RecordPriority::Off);
        assert_eq!(RecordPriority::from_switch(Some("off")), RecordPriority::Off);
        assert_eq!(TitlePriorities::from_switch(Some("below")), TitlePriorities::BelowNormal);
        assert_eq!(RecordPriority::from_switch(None), RecordPriority::Above);
        assert_eq!(RecordPriority::from_switch(Some("")), RecordPriority::Above);
        assert_eq!(RecordPriority::from_switch(Some("1")), RecordPriority::Above);
        assert_eq!(RecordPriority::from_switch(Some("Above")), RecordPriority::Above);
        assert_eq!(RecordPriority::from_switch(Some("above_normal")), RecordPriority::Above);
        assert_eq!(RecordPriority::from_switch(Some(" highest ")), RecordPriority::Highest);
        assert_eq!(RecordPriority::Off.level(), None);
        assert_eq!(RecordPriority::Above.level(), Some(1));
        assert_eq!(RecordPriority::Highest.level(), Some(2));
    }

    /// Only the mask of console processors 8 to 12 marks a recording thread; a level is only a floor.
    #[test]
    fn should_pick_out_recording_threads_by_mask_and_never_lower_a_priority() {
        assert!(is_recording_mask(0x1F00));
        assert!(!is_recording_mask(0x3FFF));
        assert!(!is_recording_mask(0x0F00));
        assert!(!is_recording_mask(0x1F01));
        assert!(!is_recording_mask(0));
        assert_eq!(at_least(0, 1), 1);
        assert_eq!(at_least(2, 1), 2);
        assert_eq!(at_least(-1, 2), 2);
        assert_eq!(at_least(15, 2), 15);
    }

    /// A real thread of this process is raised to the level and no further, then left alone when it is already above it.
    #[test]
    fn should_raise_a_thread_to_the_level_and_not_lower_it() {
        let thread = std::thread::spawn(|| {
            let me = current_thread();
            let get = host!("kernel32.dll", "GetThreadPriority": extern "system" fn(*mut c_void) -> i32);
            let set = host!("kernel32.dll", "SetThreadPriority": extern "system" fn(*mut c_void, i32) -> i32);
            assert_eq!(get(me), 0);
            assert!(raise(me, 1));
            assert_eq!(get(me), 1);
            // Already at or above the level: untouched.
            assert!(raise(me, 1));
            assert_eq!(get(me), 1);
            set(me, 2);
            assert!(raise(me, 1));
            assert_eq!(get(me), 2);
        });
        thread.join().unwrap();
    }
}

#[cfg(test)]
mod denormal_tests {
    use super::flush_denormals_from;

    #[test]
    fn denormals_are_flushed_only_when_asked() {
        assert!(!flush_denormals_from(None));
        assert!(!flush_denormals_from(Some("0")));
        assert!(flush_denormals_from(Some("flush")));
        assert!(flush_denormals_from(Some(" 1 ")));
    }
}
