//! `XboxBvhBuilder.dll`: the console's ray-tracing structure builder, as the
//! title calls it. Not the compute programs it records (those the layer sees
//! as dispatches, `victory_gpu::pipeline`), but the class in front of them:
//! one object the title makes at start, and seven of its functions, which
//! take Direct3D's own descriptions of what to build (geometry and instances
//! by address, where the structure goes, where its scratch memory is, where a
//! size is to be stored afterwards).
//!
//! From BackseatDrivers-Unbound/VIctory-AMD-RT 9492b0dc (beta12 team d),
//! unchanged but for this note; that tree's own credits follow.
//!
//! Port of Kemerd/VIctory-NVIDIA-RT (rt-native-builder-calls, 685f4c08 and
//! d0c074b0) with the changes of another private NVIDIA build (the
//! compacted sizes answered on the CPU, the copies sized by them, the
//! unpacking calls' extents, an update's own scratch size). Not taken from
//! either: the host's own structures (`VICTORY_DXR`), the geometry census.
//!
//! `VICTORY_RT_INPUTS=1` (off; ported from another private NVIDIA build;
//! needs the builder, `VICTORY_BVH_BUILDER=1` or `VICTORY_RT_NATIVE=1`) binds
//! the imports here by itself and tells the GPU side what each build reads
//! ([`inputs`], `victory_gpu::build_input`): its extents and sizes stay
//! `VICTORY_RT_NATIVE`'s alone (without that switch the batch's sizes are not
//! asked again and nothing else here changes what the title's calls do).
//!
//! With `VICTORY_RT_NATIVE=1` the title's imports of those seven are bound to
//! the functions here ([`Interpose`]), which call the title's own DLL and
//! keep count, and before a batch of builds is recorded tell the GPU side how
//! long each structure and scratch memory is (the builder's own size
//! calculation, asked again: it runs on the CPU and records nothing;
//! `victory_gpu::structure_extent`). The same switch lets the builder's
//! programs run, as `VICTORY_BVH_BUILDER=1` does. Without the switch the
//! imports are bound as before and none of this is reached.
//!
//! `VICTORY_RT_SIZES_CPU=1` (with it) answers each build's compacted-size slot
//! on the CPU when the build is recorded (`victory_gpu::sizes_cpu` has why).
//!
//! `VICTORY_RT_TRACE=1` (with it) logs the first calls of each kind with the
//! descriptions they were given, as dwords (not `VICTORY_BVH_TRACE`, which
//! follows the builder's size programs and copies at their dispatches).
// The exported names are the title's.
#![allow(non_snake_case)]
// Title code calls these through its import table.
#![allow(clippy::not_unsafe_ptr_arg_deref)]

use std::collections::BTreeMap;
use std::ffi::c_void;
use std::sync::Mutex;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering::Relaxed};
use std::time::{Duration, Instant};

use victory_loader::{ImportResolver, Provenance, Resolution};
use victory_pe::ImportSymbol;

/// The DLL the title imports the builder from (it ships beside the
/// executable and is mapped like it).
pub const BUILDER_DLL: &str = "XboxBvhBuilder.dll";

// The seven functions, by their place in [`NAMES`].
const CONSTRUCT: usize = 0;
const DESTROY: usize = 1;
const BUILD: usize = 2;
const COPY: usize = 3;
const PREBUILD: usize = 4;
const REHYDRATE: usize = 5;
const MORTON: usize = 6;

/// What the title imports, as its import table spells them (retail build
/// 1.0.2.1; the DLL exports five more that the title does not use).
const NAMES: [&str; 7] = [
    "??0XboxBvhBuilder@@QEAA@PEAUID3D12Device11@@_N@Z",
    "??1XboxBvhBuilder@@QEAA@XZ",
    "?BuildRaytracingAccelerationStructureBatched2X@XboxBvhBuilder@@QEAAXPEAUID3D12GraphicsCommandList6@@IPEBUD3D12XBOX_BUILD_RAYTRACING_ACCELERATION_STRUCTURE_BATCHED_DESC2@@@Z",
    "?CopyRaytracingAccelerationStructure@XboxBvhBuilder@@QEAAXPEAUID3D12GraphicsCommandList4@@_K1W4D3D12_RAYTRACING_ACCELERATION_STRUCTURE_COPY_MODE@@@Z",
    "?GetRaytracingAccelerationStructurePrebuildInfo@XboxBvhBuilder@@QEAAXPEBUD3D12_BUILD_RAYTRACING_ACCELERATION_STRUCTURE_INPUTS@@PEBUD3D12XBOX_XDXR_STREAM_DESC@@PEAUD3D12_RAYTRACING_ACCELERATION_STRUCTURE_PREBUILD_INFO@@@Z",
    "?RehydrateRaytracingAccelerationStructureBatched2X@XboxBvhBuilder@@QEAAJPEAUID3D12GraphicsCommandList8@@IPEBUD3D12_BUILD_RAYTRACING_ACCELERATION_STRUCTURE_DESC@@PEB_K@Z",
    "?Set64BitMortonCodes@XboxBvhBuilder@@QEAAX_N@Z",
];

/// Short names for the log, in the same order.
const KINDS: [&str; 7] = [
    "construct",
    "destroy",
    "build",
    "copy",
    "prebuild",
    "rehydrate",
    "morton",
];

/// The title's own functions, by [`NAMES`].
static ORIGINALS: [AtomicUsize; 7] = [const { AtomicUsize::new(0) }; 7];

// Member functions of a class: the object first, then the arguments, in the
// host's one calling convention.
type Construct = unsafe extern "system" fn(*mut c_void, *mut c_void, u8) -> *mut c_void;
type Destroy = unsafe extern "system" fn(*mut c_void);
type Build = unsafe extern "system" fn(*mut c_void, *mut c_void, u32, *const c_void);
type Copy = unsafe extern "system" fn(*mut c_void, *mut c_void, u64, u64, i32);
type Prebuild =
    unsafe extern "system" fn(*mut c_void, *const Inputs, *const c_void, *mut PrebuildInfo);
type Rehydrate =
    unsafe extern "system" fn(*mut c_void, *mut c_void, u32, *const BuildDesc, *const u64) -> i32;
type Morton = unsafe extern "system" fn(*mut c_void, u8);

/// What is to be built, as Direct3D 12 describes it on every platform
/// (`D3D12_BUILD_RAYTRACING_ACCELERATION_STRUCTURE_INPUTS`): top or bottom
/// level, build flags, how many instances or geometries, how they are laid
/// out, and where they are.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
struct Inputs {
    kind: u32,
    flags: u32,
    count: u32,
    layout: u32,
    descs: u64,
}

/// One build or one unpacking (`D3D12_BUILD_RAYTRACING_ACCELERATION_STRUCTURE_DESC`):
/// where the structure goes, what it is made of, the structure it updates or
/// is unpacked from, and its scratch memory. All title addresses.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
struct BuildDesc {
    dest: u64,
    inputs: Inputs,
    source: u64,
    scratch: u64,
}

/// What a build needs at most (`D3D12_RAYTRACING_ACCELERATION_STRUCTURE_PREBUILD_INFO`):
/// bytes of the result, of scratch memory, and of scratch memory for an update.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
struct PrebuildInfo {
    result: u64,
    scratch: u64,
    update_scratch: u64,
}

/// One build of a batch (`D3D12XBOX_BUILD_RAYTRACING_ACCELERATION_STRUCTURE_BATCHED_DESC2`,
/// not public; 80 bytes, as traced calls and the DLL's own code show, lane E's
/// notes): a [`BuildDesc`], the facts the title wants back about the
/// structure, and 16 bytes the DLL's size query fills from its stream
/// argument (a `D3D12XBOX_XDXR_STREAM_DESC`; zero in every call seen).
#[repr(C)]
#[derive(Clone, Copy, Debug)]
struct BatchedDesc {
    build: BuildDesc,
    /// How many [`PostbuildDesc`] `postbuild` points at.
    postbuild_count: u32,
    /// Zero in every call seen (padding before the pointer).
    unused: u32,
    /// Memory of the title's (its stack, in the calls seen).
    postbuild: u64,
    stream: [u64; 2],
}

/// A fact asked for about a built structure
/// (`D3D12_RAYTRACING_ACCELERATION_STRUCTURE_POSTBUILD_INFO_DESC`): the
/// title address the builder's programs store it at, and which fact (0:
/// the size the structure compacts to). The title reads that address a
/// frame or two later and allocates the compacted copy by it.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
struct PostbuildDesc {
    dest: u64,
    kind: u32,
    unused: u32,
}

const _: () = assert!(size_of::<Inputs>() == 24);
const _: () = assert!(size_of::<BuildDesc>() == 48);
const _: () = assert!(size_of::<BatchedDesc>() == 80);
const _: () = assert!(size_of::<PostbuildDesc>() == 16);
const _: () = assert!(size_of::<PrebuildInfo>() == 24);

/// `VICTORY_RT_NATIVE=1`: the title's ray tracing with the builder's calls
/// through here. Read once; the imports are bound before the title runs.
fn native() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("VICTORY_RT_NATIVE").is_some_and(|v| v == "1"))
}

/// Whether the builder's calls go through here: `VICTORY_RT_NATIVE=1`, or
/// `VICTORY_RT_INPUTS=1` with the builder (`victory_gpu::inputs_on`).
pub fn on() -> bool {
    native() || victory_gpu::inputs_on()
}

/// `VICTORY_REHYDRATE_INPUTS=1`: an unpacking's geometries (vertices, indices) are named as a
/// build's are ([`inputs`]). Off by default. Only has an effect where the interposer is bound
/// (`VICTORY_RT_NATIVE=1` or `VICTORY_RT_INPUTS=1`). (Ported from another private NVIDIA build.)
fn rehydrate_inputs() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("VICTORY_REHYDRATE_INPUTS").is_some_and(|v| v == "1"))
}

/// `VICTORY_RT_UPDATE_KEEPS=1`: an in-place update's extent is the length already noted for the
/// structure ([`extents`]), not the most a build of its inputs needs. Off by default. (Ported
/// from another private NVIDIA build.)
fn update_keeps() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("VICTORY_RT_UPDATE_KEEPS").is_some_and(|v| v == "1"))
}

/// `VICTORY_RT_TRACE=1`: the first calls of each kind are logged in full.
fn traced() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("VICTORY_RT_TRACE").is_some_and(|v| v == "1"))
}

/// Calls of each kind logged in full, at most.
const TRACED: u64 = 12;
/// Bytes of a description of unknown length that are logged, at most.
const PEEK: usize = 256;

/// Binds the title's imports of [`BUILDER_DLL`] to the functions here when
/// `VICTORY_RT_NATIVE=1`, keeping what `inner` binds them to (the title's own
/// DLL) for them to call; otherwise binds as `inner` does.
pub struct Interpose<'a> {
    pub inner: &'a dyn ImportResolver,
}

impl ImportResolver for Interpose<'_> {
    fn resolve(&self, dll: &str, symbol: &ImportSymbol) -> Resolution {
        let found = self.inner.resolve(dll, symbol);
        if !dll.eq_ignore_ascii_case(BUILDER_DLL) {
            return found;
        }
        if !on() {
            if let (Resolution::Found { .. }, ImportSymbol::Name { name, .. }) = (&found, symbol)
                && let Some(stub) =
                    skipped(name, bvh_skip(), victory_gpu::structure_builder_asked())
            {
                return Resolution::Found {
                    address: stub,
                    provenance: Provenance::Hle,
                };
            }
            return found;
        }
        // Only what the title's DLL itself provides is wrapped: a stub for a
        // missing function has nothing behind it to call.
        static SAID: std::sync::Once = std::sync::Once::new();
        SAID.call_once(|| {
            tracing::info!(
                rehydrate_inputs = rehydrate_inputs(),
                update_keeps = update_keeps(),
                "ray tracing: the builder's calls are bound here, so VICTORY_REHYDRATE_INPUTS (an unpacking's geometries named as a build's) and VICTORY_RT_UPDATE_KEEPS (an in-place update keeps its structure's length) can take effect"
            );
        });
        match (&found, symbol) {
            (
                &Resolution::Found {
                    address,
                    provenance: Provenance::Title,
                },
                ImportSymbol::Name { name, .. },
            ) => match interpose(name, address) {
                Some(ours) => Resolution::Found {
                    address: ours,
                    provenance: Provenance::Hle,
                },
                None => found,
            },
            _ => found,
        }
    }
}

/// `VICTORY_BVH_SKIP=1`: with the structure builder off (neither
/// `VICTORY_BVH_BUILDER=1` nor `VICTORY_RT_NATIVE=1`), the title's three
/// recording calls of the builder (build, copy and unpack, batched) return at
/// once. Off by default.
///
/// From eikkapine/victory-amd issue #58 (`VICTORY_BVH_SKIP`, after
/// crossducking/RAZDA4A-XEN 61678c5, RX 9060 XT): with the builder off,
/// every dispatch these calls record is dropped anyway
/// (`victory_gpu::draw`, "a stage of the ray-tracing structure builder,
/// which is off"; NVIDIA #3831's measured comment: 361 of 362 dropped
/// dispatches a frame), but each was recorded, its pipeline looked up and
/// translated first, some 2,500 a frame on the title's list threads.
/// Skipped, those threads do none of it and the list never gets the
/// builder's root signatures, pipelines and barriers either. The size
/// query (`prebuild`) still runs: the title allocates by it.
fn bvh_skip() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        let on = std::env::var_os("VICTORY_BVH_SKIP").is_some_and(|v| v == "1");
        if on {
            if victory_gpu::structure_builder_asked() {
                tracing::info!(
                    "VICTORY_BVH_SKIP=1 does nothing with the structure builder on (VICTORY_BVH_BUILDER or VICTORY_RT_NATIVE)"
                );
            } else {
                tracing::info!(
                    "ray tracing off: the title's build, copy and unpack calls of its structure builder return at once (VICTORY_BVH_SKIP=1)"
                );
            }
        }
        on
    })
}

/// The stub `name` is bound to with [`bvh_skip`] (`skip`) while the builder
/// is off (`builder` false): the three recording calls only.
fn skipped(name: &str, skip: bool, builder: bool) -> Option<usize> {
    if !skip || builder {
        return None;
    }
    match NAMES.iter().position(|n| *n == name)? {
        BUILD => Some(build_skipped as *const () as usize),
        COPY => Some(copy_skipped as *const () as usize),
        REHYDRATE => Some(rehydrate_skipped as *const () as usize),
        _ => None,
    }
}

/// Calls returned at once ([`bvh_skip`]), since the start.
static SKIPPED_CALLS: AtomicU64 = AtomicU64::new(0);

fn skipped_call(kind: usize) {
    if SKIPPED_CALLS.fetch_add(1, Relaxed) == 0 {
        tracing::info!(
            kind = KINDS[kind],
            "ray tracing off: the title's first call of its structure builder returned at once (VICTORY_BVH_SKIP=1)"
        );
    }
}

extern "system" fn build_skipped(_: *mut c_void, _: *mut c_void, _: u32, _: *const c_void) {
    skipped_call(BUILD);
}

extern "system" fn copy_skipped(_: *mut c_void, _: *mut c_void, _: u64, _: u64, _: i32) {
    skipped_call(COPY);
}

/// S_OK, as the title's DLL answers a batch it records (whose dispatches
/// would have been dropped).
extern "system" fn rehydrate_skipped(
    _: *mut c_void,
    _: *mut c_void,
    _: u32,
    _: *const BuildDesc,
    _: *const u64,
) -> i32 {
    skipped_call(REHYDRATE);
    0
}

/// Keeps `original` as the title's `name` and gives ours, if we have one.
fn interpose(name: &str, original: usize) -> Option<usize> {
    let i = NAMES.iter().position(|n| *n == name)?;
    if original == 0 {
        return None;
    }
    ORIGINALS[i].store(original, Relaxed);
    let ours = [
        construct as *const () as usize,
        destroy as *const () as usize,
        build_batched as *const () as usize,
        copy_structure as *const () as usize,
        prebuild_info as *const () as usize,
        rehydrate_batched as *const () as usize,
        set_morton as *const () as usize,
    ][i];
    tracing::info!(
        kind = KINDS[i],
        original = format_args!("{original:#x}"),
        "ray tracing: the title's call of its structure builder goes through ours (VICTORY_RT_NATIVE or VICTORY_RT_INPUTS)"
    );
    Some(ours)
}

fn original(i: usize) -> Option<*const ()> {
    let address = ORIGINALS.get(i)?.load(Relaxed);
    (address != 0).then_some(address as *const ())
}

/// Since the last report: calls of each kind, the structures they named, and
/// the time the title's DLL took for them on the calling thread (ns); and
/// since the start, calls of each kind (for [`TRACED`]).
struct Counts {
    calls: [AtomicU64; 7],
    structures: [AtomicU64; 7],
    nanos: [AtomicU64; 7],
    ever: [AtomicU64; 7],
    /// Builds of a batch: with a size slot, answered on the CPU, with a
    /// stream description (all zero in every call seen), updates.
    slots: AtomicU64,
    answered: AtomicU64,
    streams: AtomicU64,
    updates: AtomicU64,
    /// Unpackings whose geometries were named (`VICTORY_REHYDRATE_INPUTS`), updates that kept the
    /// length of their structure (`VICTORY_RT_UPDATE_KEEPS`).
    rehydrate_named: AtomicU64,
    kept: AtomicU64,
}

static COUNTS: Counts = Counts {
    calls: [const { AtomicU64::new(0) }; 7],
    structures: [const { AtomicU64::new(0) }; 7],
    nanos: [const { AtomicU64::new(0) }; 7],
    ever: [const { AtomicU64::new(0) }; 7],
    slots: AtomicU64::new(0),
    answered: AtomicU64::new(0),
    streams: AtomicU64::new(0),
    updates: AtomicU64::new(0),
    rehydrate_named: AtomicU64::new(0),
    kept: AtomicU64::new(0),
};

/// When the counts were last reported.
static REPORTED: Mutex<Option<Instant>> = Mutex::new(None);
/// How often they are.
const REPORT: Duration = Duration::from_secs(10);

/// Notes a call of kind `i` that named `structures` and took `took`.
fn note(i: usize, structures: u64, took: Duration) {
    if i >= KINDS.len() {
        return;
    }
    COUNTS.calls[i].fetch_add(1, Relaxed);
    COUNTS.structures[i].fetch_add(structures, Relaxed);
    COUNTS.nanos[i].fetch_add(u64::try_from(took.as_nanos()).unwrap_or(u64::MAX), Relaxed);
    report();
}

/// Whether this call of kind `i` is logged in full (the first of them, with
/// `VICTORY_RT_TRACE=1`).
fn first(i: usize) -> bool {
    let Some(ever) = COUNTS.ever.get(i) else {
        return false;
    };
    let n = ever.fetch_add(1, Relaxed);
    traced() && n < TRACED
}

/// Every ten seconds: what the title asked of the builder since the last
/// line, a second, and what recording it cost the calling threads.
fn report() {
    // (Not waited for: another thread's call reports as well.)
    let Ok(mut last) = REPORTED.try_lock() else {
        return;
    };
    let now = Instant::now();
    let since = match *last {
        Some(at) => now.duration_since(at),
        None => {
            *last = Some(now);
            return;
        }
    };
    if since < REPORT {
        return;
    }
    *last = Some(now);
    drop(last);
    let seconds = since.as_secs_f64().max(1e-3);
    let take = |a: &AtomicU64| a.swap(0, Relaxed);
    let per = |i: usize| take(&COUNTS.structures[i]) as f64 / seconds;
    let (built, unpacked) = (per(BUILD), per(REHYDRATE));
    let copies = take(&COUNTS.calls[COPY]) as f64 / seconds;
    let calls: u64 = [BUILD, REHYDRATE, PREBUILD, COPY]
        .iter()
        .map(|&i| take(&COUNTS.calls[i]))
        .sum();
    let nanos: u64 = COUNTS.nanos.iter().map(take).sum();
    tracing::info!(
        "ray tracing (VICTORY_RT_NATIVE): structures built {built:.1}/s ({} updates, {} with a size slot, {} of them answered \
         on the CPU, {} with a stream description, {} kept their structure's length), unpacked {unpacked:.1}/s ({} with inputs named), copied {copies:.1}/s; {:.1} calls/s of the builder, \
         {:.3} ms/s on the title's threads",
        take(&COUNTS.updates),
        take(&COUNTS.slots),
        take(&COUNTS.answered),
        take(&COUNTS.streams),
        take(&COUNTS.kept),
        take(&COUNTS.rehydrate_named),
        calls as f64 / seconds,
        nanos as f64 / 1e6 / seconds,
    );
}

/// The bytes at `at` up to the end of its 4 KiB page, `most` of them at most:
/// what of a description can be read without knowing how long it is.
fn peek<'a>(at: *const u8, most: usize) -> &'a [u8] {
    if at.is_null() {
        return &[];
    }
    let left = 4096 - (at as usize & 4095);
    // SAFETY: a description the title passes is readable at `at`, and a page
    // that is readable at one byte is readable to its end.
    unsafe { std::slice::from_raw_parts(at, left.min(most)) }
}

/// `bytes` as dwords, eight to a line, each line with its byte offset.
fn dwords(bytes: &[u8]) -> String {
    let mut text = String::new();
    for (line, row) in bytes.chunks(32).enumerate() {
        text.push_str(&format!("\n    +{:#05x}:", line * 32));
        for word in row.chunks_exact(4) {
            let word = u32::from_le_bytes([word[0], word[1], word[2], word[3]]);
            text.push_str(&format!(" {word:08x}"));
        }
    }
    text
}

/// The title's builder object is made: `flag` is the constructor's second
/// argument (not named publicly).
extern "system" fn construct(this: *mut c_void, device: *mut c_void, flag: u8) -> *mut c_void {
    let Some(f) = original(CONSTRUCT) else {
        tracing::error!(
            "ray tracing: the structure builder's constructor is not bound; the title's object is left as it is"
        );
        return this;
    };
    let started = Instant::now();
    // SAFETY: the title's own constructor, with the title's arguments.
    let made = unsafe { std::mem::transmute::<*const (), Construct>(f)(this, device, flag) };
    note(CONSTRUCT, 0, started.elapsed());
    tracing::info!(
        object = format_args!("{:#x}", this as usize),
        device = format_args!("{:#x}", device as usize),
        flag,
        "ray tracing: the title made its structure builder"
    );
    made
}

extern "system" fn destroy(this: *mut c_void) {
    let Some(f) = original(DESTROY) else { return };
    let started = Instant::now();
    // SAFETY: the title's own destructor, on the title's object.
    unsafe { std::mem::transmute::<*const (), Destroy>(f)(this) };
    note(DESTROY, 0, started.elapsed());
}

/// The [`PostbuildDesc`]s a batched description asks back, read through
/// [`peek`], which stops at the end of the page (the count is the title's
/// and is not trusted; four at most).
fn postbuilds(d: &BatchedDesc) -> Vec<PostbuildDesc> {
    let bytes = peek(
        d.postbuild as *const u8,
        (d.postbuild_count as usize).min(4) * size_of::<PostbuildDesc>(),
    );
    bytes
        .chunks_exact(size_of::<PostbuildDesc>())
        // SAFETY: sixteen readable bytes, read unaligned as plain integers.
        .map(|c| unsafe { c.as_ptr().cast::<PostbuildDesc>().read_unaligned() })
        .collect()
}

/// `count` builds recorded on `list`, described by the console's batched
/// descriptions at `descs` ([`BatchedDesc`]; when traced, the first of
/// them are logged as read and as dwords, with the facts each asks back).
extern "system" fn build_batched(
    this: *mut c_void,
    list: *mut c_void,
    count: u32,
    descs: *const c_void,
) {
    let Some(f) = original(BUILD) else { return };
    if first(BUILD) {
        let shown = (count as usize).min(4);
        let batch = descs.cast::<BatchedDesc>();
        // SAFETY: `count` descriptions at `descs`, as the title says; null is skipped.
        let some: Vec<BatchedDesc> = if batch.is_null() {
            Vec::new()
        } else {
            (0..shown)
                .map(|n| unsafe { batch.add(n).read_unaligned() })
                .collect()
        };
        let asked: Vec<Vec<PostbuildDesc>> = some.iter().map(postbuilds).collect();
        tracing::info!(
            list = format_args!("{:#x}", list as usize),
            count,
            descs = format_args!("{:#x}", descs as usize),
            some = format_args!("{some:x?}"),
            asked = format_args!("{asked:x?}"),
            "ray tracing trace: build batched{}",
            dwords(peek(descs.cast(), PEEK))
        );
        if let Some(first) = some.first() {
            tracing::info!(
                kind = first.build.inputs.kind,
                count = first.build.inputs.count,
                layout = first.build.inputs.layout,
                "ray tracing trace: the first build's inputs{}",
                dwords(peek(first.build.inputs.descs as *const u8, PEEK))
            );
        }
    }
    if native() {
        extents(this, descs.cast(), count);
    }
    if victory_gpu::inputs_on() {
        batch_inputs(descs.cast(), count);
    }
    let started = Instant::now();
    // SAFETY: the title's own function, with the title's arguments.
    unsafe { std::mem::transmute::<*const (), Build>(f)(this, list, count, descs) };
    note(BUILD, u64::from(count), started.elapsed());
}

/// Builds of one batch looked at for their extents, at most (the title's
/// batches are of 16).
const BATCH_MOST: u32 = 4096;

/// By a built structure's address: the title address its build was told to
/// store the compacted size at (the first fact of its `PostbuildDesc`s that
/// is of kind 0). Read again when the structure is copied.
static SIZE_SLOTS: Mutex<BTreeMap<u64, u64>> = Mutex::new(BTreeMap::new());
/// By a built structure's address: the compacted size the CPU answered for it
/// (`VICTORY_RT_SIZES_CPU`), what the title read and allocated its copy by.
/// Its slot may hold another structure's answer by the time the copy is
/// recorded (the title reuses slots), so the copy is sized by this.
static ANSWERED_SIZES: Mutex<BTreeMap<u64, u64>> = Mutex::new(BTreeMap::new());

/// Slots kept at most; past it all are let go (a copy whose slot is not
/// known is sized by the GPU side's guess, as without this).
const SLOTS_MOST: usize = 1 << 16;

/// `D3D12_RAYTRACING_ACCELERATION_STRUCTURE_BUILD_FLAG_PERFORM_UPDATE`.
const PERFORM_UPDATE: u32 = 0x20;

/// Into a map of at most [`SLOTS_MOST`] (all let go when full).
fn keep(map: &Mutex<BTreeMap<u64, u64>>, key: u64, value: Option<u64>) {
    let mut map = map.lock().unwrap_or_else(|e| e.into_inner());
    match value {
        Some(value) => {
            if map.len() >= SLOTS_MOST && !map.contains_key(&key) {
                map.clear();
            }
            map.insert(key, value);
        }
        None => {
            map.remove(&key);
        }
    }
}

/// The scratch memory a build was given is as long as the size the builder
/// gives for its kind of build: an update's own size, any other build's the
/// build's (the larger of the two reached past the scratch into what the
/// title placed after it, a structure as often as not, and took that
/// structure's extent away; that NVIDIA build's fix); the larger where the
/// one asked for is zero.
fn scratch_len(flags: u32, needs: &PrebuildInfo) -> u64 {
    let len = if flags & PERFORM_UPDATE != 0 {
        needs.update_scratch
    } else {
        needs.scratch
    };
    if len != 0 {
        len
    } else {
        needs.scratch.max(needs.update_scratch)
    }
}

/// Tells the GPU side how long each structure and each scratch memory of a
/// batch is, before the builder's dispatches for it are recorded
/// (`victory_gpu::structure_extent`): the dispatches name both by their
/// start alone. The lengths are the builder's own, from the calculation the
/// title used to allocate them (asked again here: it runs on the CPU and
/// records nothing). With `VICTORY_RT_SIZES_CPU` also answers each build's
/// compacted-size slot.
fn extents(this: *mut c_void, batch: *const BatchedDesc, count: u32) {
    let Some(sizes) = original(PREBUILD) else {
        return;
    };
    if batch.is_null() {
        return;
    }
    for n in 0..count.min(BATCH_MOST) as usize {
        // SAFETY: `count` descriptions at `batch`, as the title says.
        let desc = unsafe { batch.add(n).read_unaligned() };
        let build = desc.build;
        if build.dest == 0 {
            continue;
        }
        // Where the compacted size is to be stored, for the copy to come.
        let slot = postbuilds(&desc)
            .into_iter()
            .find(|fact| fact.kind == 0 && fact.dest != 0);
        keep(&SIZE_SLOTS, build.dest, slot.map(|fact| fact.dest));
        if slot.is_some() {
            COUNTS.slots.fetch_add(1, Relaxed);
        }
        if build.inputs.flags & PERFORM_UPDATE != 0 {
            COUNTS.updates.fetch_add(1, Relaxed);
        }
        // The stream description, as the size query would have copied it in
        // (none in every call seen: then as the title's calls give it, null).
        let stream: *const c_void = if desc.stream == [0; 2] {
            std::ptr::null()
        } else {
            COUNTS.streams.fetch_add(1, Relaxed);
            (&raw const desc.stream).cast()
        };
        let mut needs = PrebuildInfo::default();
        // SAFETY: the title's own function, as the title calls it, on a copy
        // of the title's inputs (and of the stream description).
        unsafe {
            std::mem::transmute::<*const (), Prebuild>(sizes)(
                this,
                &raw const build.inputs,
                stream,
                &raw mut needs,
            )
        };
        // An in-place update (PERFORM_UPDATE, dest == source) keeps the length already noted for
        // its structure: that one was compacted, often to a tenth of the most a build of its
        // inputs needs (`VICTORY_RT_UPDATE_KEEPS=1`; ported from another private NVIDIA build).
        let kept = (build.inputs.flags & PERFORM_UPDATE != 0
            && build.source != 0
            && build.source == build.dest
            && update_keeps())
        .then(|| victory_gpu::structure_extent_from(build.source))
        .flatten();
        if kept.is_some() {
            COUNTS.kept.fetch_add(1, Relaxed);
        }
        victory_gpu::structure_extent(build.dest, kept.unwrap_or(needs.result));
        // `VICTORY_RT_SIZES_CPU=1`: the compacted size the title will read back
        // is answered now, on the CPU, with the size the builder said the
        // structure needs at most. The slot is the title's (a
        // `D3D12_RAYTRACING_ACCELERATION_STRUCTURE_POSTBUILD_INFO_COMPACTED_SIZE_DESC`,
        // one 64-bit size).
        let answered = match slot {
            Some(fact)
                if victory_gpu::sizes_cpu()
                    && fact.dest >= 1 << 32
                    && fact.dest % 8 == 0
                    && needs.result != 0 =>
            {
                // SAFETY: title memory the title gave the build to store the
                // size in; it reads it on the CPU itself, so it is mapped and
                // ours to write.
                unsafe { (fact.dest as *mut u64).write_volatile(needs.result) };
                victory_gpu::size_answered(fact.dest, needs.result);
                COUNTS.answered.fetch_add(1, Relaxed);
                Some(needs.result)
            }
            _ => None,
        };
        // (A structure built again without an answer: its old one is not its size.)
        keep(&ANSWERED_SIZES, build.dest, answered);
        if build.scratch != 0 {
            victory_gpu::structure_extent(build.scratch, scratch_len(build.inputs.flags, &needs));
        }
    }
}

/// `VICTORY_RT_INPUTS`: what each build of a batch reads ([`inputs`]).
fn batch_inputs(batch: *const BatchedDesc, count: u32) {
    if batch.is_null() {
        return;
    }
    for n in 0..count.min(BATCH_MOST) as usize {
        // SAFETY: `count` descriptions at `batch`, as the title says.
        let desc = unsafe { batch.add(n).read_unaligned() };
        if desc.build.dest != 0 {
            inputs(&desc.build.inputs);
        }
    }
}

/// Geometries or instances of one build looked at, at most.
const ELEMENTS_MOST: u32 = 1 << 16;

/// Tells the GPU side what a build reads (`victory_gpu::build_input`): a top
/// level's instances (and the bottom levels they name,
/// `victory_gpu::top_level_instances`), a bottom level's vertices, indices,
/// transforms and boxes, as `D3D12_BUILD_RAYTRACING_ACCELERATION_STRUCTURE_INPUTS`
/// gives them (the console's headers lay them out as the PC's do). A bottom
/// level's descriptions are CPU memory the title passes with the call; what
/// they point at, and a top level's instances, are title memory the
/// builder's programs read by address. (As that NVIDIA build's `inputs`.)
fn inputs(inputs: &Inputs) {
    if inputs.descs == 0 || inputs.count == 0 {
        return;
    }
    const TOP: u32 = 0;
    const BOTTOM: u32 = 1;
    const ARRAY: u32 = 0;
    const POINTERS: u32 = 1;
    let count = u64::from(inputs.count.min(ELEMENTS_MOST));
    match (inputs.kind, inputs.layout) {
        // (`D3D12_RAYTRACING_INSTANCE_DESC`: 64 bytes each; the array too.)
        (TOP, ARRAY) => victory_gpu::top_level_instances(inputs.descs, count),
        // The pointers' array; the instances they point at are named where
        // the GPU side finds them (LoadInstances' own dispatch).
        (TOP, POINTERS) => victory_gpu::build_input(inputs.descs, count * 8),
        (BOTTOM, ARRAY | POINTERS) => {
            for i in 0..count as usize {
                // SAFETY: `count` descriptions (or pointers to them) at
                // `descs`, CPU memory the title passes with the call.
                let at = unsafe {
                    if inputs.layout == ARRAY {
                        (inputs.descs as *const u8).add(i * GEOMETRY_DESC)
                    } else {
                        (inputs.descs as *const u64).add(i).read_unaligned() as *const u8
                    }
                };
                if at.is_null() {
                    continue;
                }
                // SAFETY: a `D3D12_RAYTRACING_GEOMETRY_DESC`, 56 bytes.
                let desc = unsafe { std::slice::from_raw_parts(at, GEOMETRY_DESC) };
                for (start, len) in geometry_reads(desc) {
                    victory_gpu::build_input(start, len);
                }
            }
        }
        _ => {}
    }
}

/// Bytes of a `D3D12_RAYTRACING_GEOMETRY_DESC`.
const GEOMETRY_DESC: usize = 56;

/// What a bottom level's geometry (`desc`, a `D3D12_RAYTRACING_GEOMETRY_DESC`)
/// has the build read: its transform, indices and vertices, or its boxes.
fn geometry_reads(desc: &[u8]) -> Vec<(u64, u64)> {
    let mut reads = Vec::with_capacity(3);
    if desc.len() < GEOMETRY_DESC {
        return reads;
    }
    let u32_at = |o: usize| u32::from_le_bytes(desc[o..o + 4].try_into().unwrap_or_default());
    let u64_at = |o: usize| u64::from_le_bytes(desc[o..o + 8].try_into().unwrap_or_default());
    match u32_at(0) {
        // Triangles: Transform3x4, IndexFormat, VertexFormat, IndexCount,
        // VertexCount, IndexBuffer, VertexBuffer (start, stride).
        0 => {
            let (transform, index_format, vertex_format) = (u64_at(8), u32_at(16), u32_at(20));
            let (index_count, vertex_count, index_buffer) =
                (u64::from(u32_at(24)), u64::from(u32_at(28)), u64_at(32));
            let (vertices, stride) = (u64_at(40), u64_at(48));
            if transform != 0 {
                // (3x4 floats.)
                reads.push((transform, 48));
            }
            // DXGI_FORMAT_R16_UINT 2 bytes, R32_UINT 4; UNKNOWN: no indices.
            let index_size = match index_format {
                57 => 2,
                42 => 4,
                _ => 0,
            };
            if index_buffer != 0 && index_size != 0 && index_count != 0 {
                reads.push((index_buffer, index_count * index_size));
            }
            let vertex_size = vertex_bytes(vertex_format);
            // (Checked: a title stride near 2^64 is no read, not a wrapped
            // length; beta13 audit F5.)
            if vertices != 0
                && vertex_count != 0
                && let Some(len) = spanned(vertex_count, stride.max(vertex_size), vertex_size)
            {
                reads.push((vertices, len));
            }
        }
        // Boxes: AABBCount, AABBs (start, stride); 24 bytes each.
        1 => {
            let (count, start, stride) = (u64_at(8), u64_at(16), u64_at(24));
            if start != 0
                && count != 0
                && let Some(len) = spanned(count, stride.max(24), 24)
            {
                reads.push((start, len));
            }
        }
        _ => {}
    }
    reads
}

/// The bytes `count` (at least 1) elements of `size` bytes, `stride` apart,
/// span; None past 2^64.
fn spanned(count: u64, stride: u64, size: u64) -> Option<u64> {
    count.checked_sub(1)?.checked_mul(stride)?.checked_add(size)
}

/// Bytes of a vertex of a format a build takes (DXGI): R32G32B32_FLOAT 12;
/// R32G32_FLOAT and the four-component 16-bit ones 8; the two-component
/// 16-bit ones, R10G10B10A2_UNORM and the R8G8B8A8 ones 4; R8G8 2; any other
/// 12 (that NVIDIA build's table, with the UNORM and 8-bit ones the builder's
/// ReloadTriangles also takes).
fn vertex_bytes(format: u32) -> u64 {
    match format {
        16 | 10 | 11 | 13 => 8,
        34 | 35 | 37 | 24 | 28 | 31 => 4,
        49 | 51 => 2,
        _ => 12,
    }
}

/// A structure copied (or compacted, by `mode`) from `source` to `dest`, both
/// title addresses, recorded on `list`.
extern "system" fn copy_structure(
    this: *mut c_void,
    list: *mut c_void,
    dest: u64,
    source: u64,
    mode: i32,
) {
    let Some(f) = original(COPY) else { return };
    if first(COPY) {
        tracing::info!(
            list = format_args!("{:#x}", list as usize),
            dest = format_args!("{dest:#x}"),
            source = format_args!("{source:#x}"),
            mode,
            "ray tracing trace: copy"
        );
    }
    // The copy's length: with `VICTORY_RT_SIZES_CPU` the size its source was
    // answered with; else the compacted size the title read back from the
    // slot its build named (`SIZE_SLOTS`), which the GPU side reads there.
    let slot = SIZE_SLOTS
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get(&source)
        .copied()
        .unwrap_or(0);
    let answered = ANSWERED_SIZES
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get(&source)
        .copied();
    let sized = match answered {
        Some(size) => {
            victory_gpu::structure_copied_answered(dest, size);
            Some(size)
        }
        None => victory_gpu::structure_copied(dest, source, slot),
    };
    if traced() && COUNTS.ever[COPY].load(Relaxed) <= 64 {
        tracing::info!(
            dest = format_args!("{dest:#x}"),
            source = format_args!("{source:#x}"),
            slot = format_args!("{slot:#x}"),
            whole = ?victory_gpu::structure_extent_from(source),
            compacted = ?sized,
            "ray tracing trace: a copy's length, from the size the title read (none: what its slot held was not a size of this structure)"
        );
    }
    let started = Instant::now();
    // SAFETY: the title's own function, with the title's arguments.
    unsafe { std::mem::transmute::<*const (), Copy>(f)(this, list, dest, source, mode) };
    note(COPY, 1, started.elapsed());
}

/// The sizes a build of `inputs` needs at most, stored at `info` (computed
/// on the CPU by the title's DLL; nothing is recorded).
extern "system" fn prebuild_info(
    this: *mut c_void,
    inputs: *const Inputs,
    stream: *const c_void,
    info: *mut PrebuildInfo,
) {
    let Some(f) = original(PREBUILD) else { return };
    let started = Instant::now();
    // SAFETY: the title's own function, with the title's arguments.
    unsafe { std::mem::transmute::<*const (), Prebuild>(f)(this, inputs, stream, info) };
    note(PREBUILD, 1, started.elapsed());
    if first(PREBUILD) {
        // SAFETY: the title's description, read where it is; null is skipped.
        let asked = (!inputs.is_null()).then(|| unsafe { inputs.read_unaligned() });
        // SAFETY: what the title's function has just stored; null is skipped.
        let needs = (!info.is_null()).then(|| unsafe { info.read_unaligned() });
        tracing::info!(
            ?asked,
            ?needs,
            stream = format_args!("{:#x}", stream as usize),
            "ray tracing trace: prebuild info{}",
            dwords(peek(stream.cast(), 64))
        );
    }
}

/// `count` packed structures unpacked, recorded on `list`: each of `descs`
/// names where the packed bytes are and where the structure goes; `more` is
/// an array of one value a structure (not named publicly).
extern "system" fn rehydrate_batched(
    this: *mut c_void,
    list: *mut c_void,
    count: u32,
    descs: *const BuildDesc,
    more: *const u64,
) -> i32 {
    // (E_NOTIMPL: the title is told the structures were not unpacked.)
    let Some(f) = original(REHYDRATE) else {
        return 0x8000_4001_u32 as i32;
    };
    if first(REHYDRATE) {
        let shown = (count as usize).min(4);
        // SAFETY: `count` descriptions at `descs`, as the title says; null is skipped.
        let some: Vec<BuildDesc> = if descs.is_null() {
            Vec::new()
        } else {
            (0..shown)
                .map(|n| unsafe { descs.add(n).read_unaligned() })
                .collect()
        };
        tracing::info!(
            list = format_args!("{:#x}", list as usize),
            count,
            ?some,
            "ray tracing trace: rehydrate batched, descriptions then the second array{}{}",
            dwords(peek(descs.cast(), shown * size_of::<BuildDesc>())),
            dwords(peek(more.cast(), shown * 8))
        );
    }
    // Each packed structure's whole length, while it is still packed
    // (`victory_gpu::structure_rehydrated`).
    if !descs.is_null() {
        for n in 0..count.min(BATCH_MOST) as usize {
            // SAFETY: `count` descriptions at `descs`, as the title says.
            let desc = unsafe { descs.add(n).read_unaligned() };
            if desc.dest != 0 {
                victory_gpu::structure_rehydrated(desc.dest);
            }
            // The geometries' vertices and indices an unpacking reads, named as a build's are.
            if rehydrate_inputs() {
                inputs(&desc.inputs);
                COUNTS.rehydrate_named.fetch_add(1, Relaxed);
            }
        }
    }
    let started = Instant::now();
    // SAFETY: the title's own function, with the title's arguments.
    let result =
        unsafe { std::mem::transmute::<*const (), Rehydrate>(f)(this, list, count, descs, more) };
    note(REHYDRATE, u64::from(count), started.elapsed());
    if result < 0 {
        tracing::warn!(
            result = format_args!("{result:#x}"),
            count,
            "ray tracing: the title's builder refused to unpack structures"
        );
    }
    result
}

extern "system" fn set_morton(this: *mut c_void, wide: u8) {
    let Some(f) = original(MORTON) else { return };
    // (The title sets it around every batch: only the first few are logged.)
    if first(MORTON) {
        tracing::info!(
            wide,
            "ray tracing trace: the title sets the builder's Morton codes to 64 bits (1) or 32 (0)"
        );
    }
    let started = Instant::now();
    // SAFETY: the title's own function, with the title's arguments.
    unsafe { std::mem::transmute::<*const (), Morton>(f)(this, wide) };
    note(MORTON, 0, started.elapsed());
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Fixed;
    impl ImportResolver for Fixed {
        fn resolve(&self, dll: &str, _: &ImportSymbol) -> Resolution {
            if dll.eq_ignore_ascii_case(BUILDER_DLL) {
                Resolution::Found {
                    address: 0x1234,
                    provenance: Provenance::Title,
                }
            } else {
                Resolution::Missing
            }
        }
    }

    /// Without the switch the title's imports bind as before, whatever their
    /// name; the names we serve are the seven the title imports.
    #[test]
    fn without_the_switch_the_titles_own_binds() {
        let name = |n: &str| ImportSymbol::Name {
            hint: 0,
            name: n.into(),
        };
        let interposed = Interpose { inner: &Fixed };
        // (The test process has no VICTORY_RT_NATIVE.)
        assert!(!on());
        for n in NAMES {
            assert_eq!(
                interposed.resolve("XBOXBVHBUILDER.DLL", &name(n)),
                Resolution::Found {
                    address: 0x1234,
                    provenance: Provenance::Title
                }
            );
        }
        assert_eq!(
            interposed.resolve("other.dll", &name(NAMES[BUILD])),
            Resolution::Missing
        );
        assert_eq!(
            interpose(
                "?CpuValidateResultX@XboxBvhBuilder@@QEAAXPEAUID3D12GraphicsCommandList4@@PEBUD3D12_BUILD_RAYTRACING_ACCELERATION_STRUCTURE_DESC@@@Z",
                1
            ),
            None
        );
        assert_eq!(interpose(NAMES[COPY], 0), None);
        assert!(interpose(NAMES[COPY], 0x5678).is_some());
        assert_eq!(original(COPY), Some(0x5678 as *const ()));
        ORIGINALS[COPY].store(0, Relaxed);
    }

    /// `VICTORY_BVH_SKIP`: only the three recording calls are stubbed, only
    /// with the switch, and never while the builder runs.
    #[test]
    fn skip_stubs_only_the_recording_calls_with_the_builder_off() {
        for (i, n) in NAMES.iter().enumerate() {
            let stubbed = skipped(n, true, false);
            assert_eq!(
                stubbed.is_some(),
                [BUILD, COPY, REHYDRATE].contains(&i),
                "{n}"
            );
            assert_eq!(skipped(n, false, false), None);
            assert_eq!(skipped(n, true, true), None);
        }
        assert_eq!(skipped("?Other@@", true, false), None);
        let unpacked = rehydrate_skipped(
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            3,
            std::ptr::null(),
            std::ptr::null(),
        );
        assert_eq!(unpacked, 0);
    }

    /// A description of unknown length is read to the end of its page and no
    /// further, and shown as dwords with their offsets.
    #[test]
    fn a_description_is_read_to_the_end_of_its_page() {
        let page = vec![0u8; 8192];
        let start = page.as_ptr() as usize;
        // The last 8 bytes of a 4 KiB page inside the allocation.
        let edge = ((start + 4095) & !4095) + 4096 - 8;
        assert!(edge + 8 <= start + page.len());
        assert_eq!(peek(edge as *const u8, PEEK).len(), 8);
        assert_eq!(peek(std::ptr::null(), PEEK).len(), 0);
        assert_eq!(
            dwords(&[1, 0, 0, 0, 0xff, 0xff, 0, 0x80]),
            "\n    +0x000: 00000001 8000ffff"
        );
    }

    /// A bottom level's geometry: its transform, indices by their format and
    /// count, vertices to the last one's end; boxes by their stride.
    #[test]
    fn a_geometry_names_what_its_build_reads() {
        let mut d = [0u8; GEOMETRY_DESC];
        let put32 = |d: &mut [u8], o: usize, v: u32| d[o..o + 4].copy_from_slice(&v.to_le_bytes());
        let put64 = |d: &mut [u8], o: usize, v: u64| d[o..o + 8].copy_from_slice(&v.to_le_bytes());
        put64(&mut d, 8, 0x5_0000_0000);
        put32(&mut d, 16, 57);
        put32(&mut d, 20, 6);
        put32(&mut d, 24, 300);
        put32(&mut d, 28, 100);
        put64(&mut d, 32, 0x5_0001_0000);
        put64(&mut d, 40, 0x5_0002_0000);
        put64(&mut d, 48, 16);
        assert_eq!(
            geometry_reads(&d),
            vec![
                (0x5_0000_0000, 48),
                (0x5_0001_0000, 600),
                (0x5_0002_0000, 99 * 16 + 12)
            ]
        );
        // No transform, 32-bit indices, no stride given, a 16-bit
        // four-component format.
        put64(&mut d, 8, 0);
        put32(&mut d, 16, 42);
        put32(&mut d, 20, 10);
        put64(&mut d, 48, 0);
        assert_eq!(
            geometry_reads(&d),
            vec![(0x5_0001_0000, 1200), (0x5_0002_0000, 99 * 8 + 8)]
        );
        // No indices.
        put32(&mut d, 16, 0);
        assert_eq!(geometry_reads(&d), vec![(0x5_0002_0000, 99 * 8 + 8)]);
        // Boxes.
        let mut b = [0u8; GEOMETRY_DESC];
        put32(&mut b, 0, 1);
        put64(&mut b, 8, 4);
        put64(&mut b, 16, 0x5_0003_0000);
        put64(&mut b, 24, 32);
        assert_eq!(geometry_reads(&b), vec![(0x5_0003_0000, 3 * 32 + 24)]);
        // A stride past what 2^64 holds is no read (it wrapped before).
        put64(&mut b, 24, u64::MAX / 2);
        assert!(geometry_reads(&b).is_empty());
        put64(&mut d, 48, u64::MAX / 4);
        assert!(geometry_reads(&d).is_empty());
        put64(&mut b, 8, 0);
        assert!(geometry_reads(&b).is_empty());
        assert!(geometry_reads(&b[..8]).is_empty());
    }

    /// An update's scratch is of the update's size, a build's of the build's;
    /// the larger where the one asked for is zero.
    #[test]
    fn scratch_is_as_long_as_its_kind_of_build_needs() {
        let needs = PrebuildInfo {
            result: 4096,
            scratch: 0x3000,
            update_scratch: 0x800,
        };
        assert_eq!(scratch_len(0, &needs), 0x3000);
        assert_eq!(scratch_len(PERFORM_UPDATE | 0x4, &needs), 0x800);
        let none = PrebuildInfo {
            result: 4096,
            scratch: 0x3000,
            update_scratch: 0,
        };
        assert_eq!(scratch_len(PERFORM_UPDATE, &none), 0x3000);
    }

    /// The facts a batched description asks back, read off its pointer, four
    /// at most whatever its count says; the size slot is the first of kind 0.
    #[test]
    fn a_build_names_its_size_slot() {
        let facts = [
            PostbuildDesc {
                dest: 0x5_0000_0040,
                kind: 1,
                unused: 0,
            },
            PostbuildDesc {
                dest: 0x5_0000_0080,
                kind: 0,
                unused: 0,
            },
        ];
        let inputs = Inputs {
            kind: 1,
            flags: 0,
            count: 1,
            layout: 0,
            descs: 0,
        };
        let build = BuildDesc {
            dest: 0x6_0000_0000,
            inputs,
            source: 0,
            scratch: 0,
        };
        let desc = BatchedDesc {
            build,
            postbuild_count: 99,
            unused: 0,
            postbuild: facts.as_ptr() as u64,
            stream: [0; 2],
        };
        // (Reads to the end of the page at most: the array is small, the
        // count past it is not trusted.)
        let asked = postbuilds(&BatchedDesc {
            postbuild_count: 2,
            ..desc
        });
        assert_eq!(asked.len(), 2);
        assert_eq!(
            asked
                .iter()
                .find(|f| f.kind == 0 && f.dest != 0)
                .map(|f| f.dest),
            Some(0x5_0000_0080)
        );
        assert!(
            postbuilds(&BatchedDesc {
                postbuild: 0,
                ..desc
            })
            .is_empty()
        );
        let mut map = Mutex::new(BTreeMap::new());
        keep(&map, 1, Some(2));
        keep(&map, 1, None);
        assert!(map.get_mut().unwrap().is_empty());
    }
}
