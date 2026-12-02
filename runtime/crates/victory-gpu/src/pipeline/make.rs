//! Host pipelines are made by workers, not by the title thread that first
//! records a draw with them. Translating a shader and the host driver's
//! compile take from milliseconds to seconds each (structurisation of the
//! biggest compute programs ~0.4 s, some driver compiles 3.4 s), and
//! the title's first world frame wants over 1,200 new pipelines: made
//! on its recording threads, that frame took more than 30 s and the
//! title's GPU watchdog ended the run (decision 0007, "Pipelines made off
//! the title's threads").
//!
//! A first use queues the pipeline and waits for it within a budget per
//! frame, so the cheap ones (menus, one-off passes such as a colour-grading
//! bake) are there at once as before; past the budget a draw or dispatch
//! whose pipeline is not ready is dropped, as an untranslated one is.
//!
//! The default budget is half a second per title frame. A pass the title
//! runs only once and whose pipeline takes longer is lost. Passes over the
//! screen (no vertex input, no depth) have workers and a longer budget of
//! their own ([`screen_budget`]): the title fills its lighting tables with
//! such draws once, at the world's first frame, and behind a world's worth of
//! pipelines they were dropped; that run had no lamps and no diffuse light to
//! its end (run textures-d2, the first after a new translation; Belobug
//! 18e57db8 found the same).

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::time::{Duration, Instant};

use super::Shader;
use super::host::{GraphicsState, HostPipeline};

/// What a host pipeline is made from, and the host pipeline once made.
pub(crate) struct Pending {
    shaders: Vec<Arc<Shader>>,
    pub(crate) graphics: Option<Box<GraphicsState>>,
    queue_state: AtomicU8,
    /// Taken by a worker from [`Queue::slow`].
    was_slow: AtomicBool,
    made: OnceLock<Option<HostPipeline>>,
    /// A thread is making it ([`Pending::make_guarded`]).
    compiling: AtomicBool,
    /// What identifies it across runs (shader containers and state), and
    /// whether a draw or dispatch has requested it yet.
    key: String,
    used: AtomicBool,
    /// A pass over the screen ([`GraphicsState::screen_pass`]) or a confirmed
    /// opening-scene / bake producer that must never sit behind cold RT shaders.
    screen: bool,
    /// Confirmed first-scene / bake producer prepared early even on a cold cache.
    scene_input: bool,
    /// Why this pipeline is intentionally skipped (e.g. RT resolve without BVH).
    left_out: Option<&'static str>,
    /// Its build went past the library to the driver's compiler, or
    /// translates a shader afresh ([`compile_begins`]), and when
    /// (`host::now_ms`): what waits for it waits no more, or only
    /// [`compile_grace`] ([`waits_compiles`]).
    at_compiler: AtomicBool,
    compile_at: AtomicU64,
    /// Threads waiting for it ([`wait_loop`]).
    waiters: AtomicU64,
    /// One build at a time without the compiler guard ([`Pending::make`]).
    one_build: Mutex<()>,
    /// Times the host refused it for want of memory and it was asked for
    /// again ([`oom_retries`]), and until when (`host::now_ms`) it is not.
    oom_tries: AtomicU64,
    retry_at: AtomicU64,
}

/// `VICTORY_PIPELINE_OOM_RETRIES` (default 3; 0: as before): how many times a
/// pipeline the host refused with `E_OUTOFMEMORY`, the device still there, is
/// asked for again [`RETRY_AFTER_MS`] later instead of being refused for the
/// run.
///
/// From trustno1-coder/VIctory-NVIDIA #2616 (acce776c), after the diagnosis
/// in their #2520: on an RTX 5060 Ti the process commit rose 19.6 -> 23.6 GB
/// in about 4 s while the world streamed, 451 pipelines were refused
/// `0x8007000e`, the memory came back, but those pipelines stayed refused and
/// 322 draws a frame (up to 2,016) were dropped for the rest of the run. A
/// build is settled once (`made`), so a refusal for want of memory just then
/// was kept for good. After the tries the refusal stands, as before, so a
/// card that is really full does not compile in a loop.
fn oom_retries() -> u64 {
    static TRIES: OnceLock<u64> = OnceLock::new();
    *TRIES.get_or_init(|| {
        std::env::var("VICTORY_PIPELINE_OOM_RETRIES")
            .ok()
            .and_then(|v| v.trim().parse().ok())
            .unwrap_or(3)
    })
}

/// Wait before a pipeline refused for want of memory is asked for again.
const RETRY_AFTER_MS: u64 = 1000;

/// `E_OUTOFMEMORY`.
const E_OUTOFMEMORY: i32 = 0x8007_000E_u32 as i32;

thread_local! {
    /// The host refused a pipeline this thread built for want of memory,
    /// the device still there ([`refused`]).
    static OUT_OF_MEMORY: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// The host refused a pipeline this thread is building with `code`;
/// `device_there` (asked only for `E_OUTOFMEMORY`) says the device was not
/// removed (VIctory-NVIDIA #2616).
pub(crate) fn refused(code: windows::core::HRESULT, device_there: impl FnOnce() -> bool) {
    if code.0 == E_OUTOFMEMORY && device_there() {
        OUT_OF_MEMORY.set(true);
    }
}

/// Whether a build that gave nothing (`built_nothing`) is asked for again
/// rather than refused for the run: refused for want of memory, and fewer
/// than `most` tries so far.
fn retry_after_refusal(built_nothing: bool, out_of_memory: bool, tries: u64, most: u64) -> bool {
    built_nothing && out_of_memory && tries < most
}

/// Whether what asks for a pipeline keeps waiting for it while the driver
/// compiles it (or a shader of it is translated afresh): off unless
/// `VICTORY_PIPELINE_WAIT_COMPILES=1` (beta15 default after the A/B on the
/// RX 9060 XT, 2026-11-30: cutscenes 25.6 -> 26.5 FPS median, 4k draws
/// 14.0 -> 17.7, faces judged better by the user).
///
/// From trustno1-coder/VIctory-NVIDIA #2580 (c07ab7de; upstream it is the
/// default and `=1` restores the waits, as here since beta15; it can drop a
/// pass for a few frames, so it changes the picture). A load from the
/// pipeline library takes about 11 ms; a driver compile took 580 to 720 ms on
/// average there (RTX 4090), so a draw waited out the frame's half second
/// ([`wait_budget`]), often two frames in a row, and was dropped anyway;
/// passes over the screen waited up to their 10 s ([`screen_budget`]).
/// Upstream, over some 13 minutes of play: longest frame 10.5 s -> 186 ms,
/// frames over 1 s 13 -> 0 (not measured on this port's PC).
///
/// With `=0`: a draw waits through the translation and the library's load
/// as before and stops waiting when the compile begins; later draws of that
/// pipeline do not wait for it; it is dropped until a worker has made it, as
/// past the budget. Passes over the screen and dispatches wait
/// [`compile_grace`] into the compile. The confirmed first-scene producers
/// ([`scene_input`]: the heads' blend-shape map, the bakes, the opening's
/// lighting) are never cut short: what they write is kept for the run.
fn waits_compiles() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        let on = std::env::var_os("VICTORY_PIPELINE_WAIT_COMPILES").is_some_and(|v| v == "1");
        if !on {
            tracing::info!(
                grace_ms = compile_grace().as_millis() as u64,
                "pipeline waits end when the driver's compile begins; passes over the screen and dispatches wait the grace into it (VICTORY_PIPELINE_WAIT_COMPILES=0)"
            );
        }
        on
    })
}

/// `VICTORY_PIPELINE_CUT_DISPATCHES=1`: dispatches, like passes over the
/// screen, wait only [`compile_grace`] into a compile (beta15A behaviour);
/// otherwise a dispatch waits for its pipeline as before #2580.
fn cuts_dispatches() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        std::env::var_os("VICTORY_PIPELINE_CUT_DISPATCHES").is_some_and(|v| v == "1")
    })
}

/// `VICTORY_PIPELINE_COMPILE_GRACE_MS` (default 50): how long a pass over the
/// screen or a dispatch still waits for its pipeline once its build has gone
/// to the driver's compiler or translates a shader afresh ([`compile_begins`]),
/// counted from then (only with `VICTORY_PIPELINE_WAIT_COMPILES=0`). A
/// pipeline the driver keeps in its own cache comes within it.
fn compile_grace() -> Duration {
    static GRACE: OnceLock<Duration> = OnceLock::new();
    *GRACE.get_or_init(|| {
        Duration::from_millis(
            std::env::var("VICTORY_PIPELINE_COMPILE_GRACE_MS")
                .ok()
                .and_then(|v| v.trim().parse().ok())
                .unwrap_or(50),
        )
    })
}

/// Waits cut short by a compile ([`waits_compiles`]) since the start.
static CUT_AT_COMPILE: AtomicU64 = AtomicU64::new(0);

thread_local! {
    /// The pending pipeline this thread is building ([`Pending::build`]).
    static BUILDING: std::cell::Cell<*const Pending> = const { std::cell::Cell::new(std::ptr::null()) };
}

/// Clears [`BUILDING`] when a build ends, a panicking one too.
struct Building;

impl Building {
    fn begin(p: &Pending) -> Building {
        BUILDING.with(|b| b.set(p));
        Building
    }
}

impl Drop for Building {
    fn drop(&mut self) {
        BUILDING.with(|b| b.set(std::ptr::null()));
    }
}

/// The library did not have the pipeline this thread is building and the
/// driver compiles it now, or one of its shaders is translated afresh:
/// threads waiting for it are woken ([`waits_compiles`]). (From
/// trustno1-coder/VIctory-NVIDIA #2580, c07ab7de.)
pub(crate) fn compile_begins() {
    let p = BUILDING.with(std::cell::Cell::get);
    if p.is_null() {
        return;
    }
    // SAFETY: set by `Pending::build` on this thread for the time of its
    // build, which is under way: the pending pipeline it borrows is alive.
    let p = unsafe { &*p };
    p.compile_at.store(crate::host::now_ms(), Ordering::SeqCst);
    if !p.at_compiler.swap(true, Ordering::SeqCst) && p.waiters.load(Ordering::SeqCst) > 0 {
        let (lock, done) = &DONE;
        let _held = lock.lock().unwrap_or_else(|e| e.into_inner());
        done.notify_all();
    }
}

/// Whether `p`'s build went to the compiler (or translates afresh) at least
/// `grace` ago ([`compile_begins`]).
fn compile_over(p: &Pending, grace: Duration) -> bool {
    p.at_compiler.load(Ordering::SeqCst)
        && crate::host::now_ms().saturating_sub(p.compile_at.load(Ordering::SeqCst))
            >= grace.as_millis() as u64
}

fn named(shaders: &[Arc<Shader>], name: &[u8]) -> bool {
    shaders
        .iter()
        .any(|s| s.stage == "compute" && s.container.windows(name.len()).any(|w| w == name))
}

/// Shader hashes whose pipelines are left out in every build
/// (`VICTORY_LEAVE_OUT=<16 hex digits>[,..]`; `VICTORY_SKIP_PIPELINES` does
/// the same in diagnostics builds only). The decal heap's
/// `CS_DefragHeap_ComputeRelocations` (02384a60fda6f2d0), translatable for
/// 32-lane hosts through host waves that meet by spinning, took 11.85 ms of
/// the card a frame in the first gameplay area (timing run, 2026-11-26).
fn leave_out() -> &'static [String] {
    static HASHES: OnceLock<Vec<String>> = OnceLock::new();
    HASHES.get_or_init(|| {
        std::env::var("VICTORY_LEAVE_OUT")
            .unwrap_or_default()
            .split(',')
            .map(|h| h.trim().to_ascii_lowercase())
            .filter(|h| h.len() == 16 && h.bytes().all(|b| b.is_ascii_hexdigit()))
            .collect()
    })
}

/// The light in the water's volume, in tiles (`water_shading:CS_TransmissionVolumetrics_Tiled`
/// and `_Tiled_LocalLights`, GTA VI 1.0.2.1): programs of one 64-lane wave a group, which a
/// host of 32-lane waves gets in the wave-wide form only (`victory_shader::emit`, 4 and 7
/// branches taken wave-wide). In that form they leave whole tiles of open water dark, around
/// boats, along shores and under bridges, and take about 15 ms of the card a frame (RTX 5070,
/// runs r_water1 and r_water3 of 2026-11-26: 25 fps with them, 30 without, the blocks gone;
/// fxceless/victory-fork's README of 2026-11-27 names the same two programs and form). Left
/// out there, the water has no light of its own depth (darker, bluer) and no blocks.
/// foxhound 0.2.0-pre.3 fixed the blocks (64-lane programs on 32-lane waves:
/// `VICTORY_LOOPS_WAVE`, `VICTORY_LDS_FIRST_INIT`), so they run now unless
/// `VICTORY_WATER_LIGHT=0` (an empty value, an earlier version's saved OFF, runs them too).
const WATER_LIGHT: [&str; 2] = ["5dc3b25986622949", "6f225b641c5b0708"];

fn water_light_left_out(shaders: &[Arc<Shader>]) -> bool {
    static ASKED: OnceLock<bool> = OnceLock::new();
    *ASKED.get_or_init(|| std::env::var_os("VICTORY_WATER_LIGHT").is_some_and(|v| v == "0"))
        && victory_shader::emit::host_settings()[0] == 32
        && shaders
            .iter()
            .any(|s| WATER_LIGHT.contains(&s.hash.as_str()))
}

/// The first pass of the title's motion blur, its downsample
/// (`CS_MotionBlurDownSample*`, four variants). From voidopcode/vilocity
/// a0aa988 (through ProjectLeonida/mandy's `play-nvidia.ps1`): the blur
/// spans one frame's movement, so below the console's 30 frames a second its
/// smears grow longer and its tiles show as blocks of an older picture when
/// the camera turns. Without the downsample the later passes find no movement
/// and blur nothing; leaving out a later pass instead pastes stale tiles.
/// Opt-in (`VICTORY_NO_MOTION_BLUR=1`): a change of look, not a fix.
const MOTION_BLUR: [&str; 4] = [
    "51e19585b4753814",
    "aaabcd7a8ec90db8",
    "9f3ecb8d133084bf",
    "2a00e6082220d9a5",
];

fn motion_blur_off(asked: Option<&str>) -> bool {
    asked.is_some_and(|v| matches!(v.trim(), "1" | "on" | "true"))
}

fn motion_blur_left_out(shaders: &[Arc<Shader>]) -> bool {
    static ASKED: OnceLock<bool> = OnceLock::new();
    *ASKED.get_or_init(|| {
        let off = motion_blur_off(std::env::var("VICTORY_NO_MOTION_BLUR").ok().as_deref());
        if off {
            tracing::info!("the title's motion blur is left out (VICTORY_NO_MOTION_BLUR=1)");
        }
        off
    }) && shaders
        .iter()
        .any(|s| MOTION_BLUR.contains(&s.hash.as_str()))
}

/// The two meshlet culls an RDNA 4 card loses the device in
/// (`meshlet_culling:CS_BatchCullPreSkinnedMeshlets_Prev` and
/// `CS_BatchCullMeshlets_Prev`).
const RDNA4_CULLS: [&str; 2] = ["0452fc2d2e2fc4c3", "fc5e66f8f873d3bb"];

/// PCI device ids of RDNA 4 cards: Navi 48 (RX 9070 XT, RX 9070) and
/// Navi 44 (RX 9060 XT).
const RDNA4: [u32; 3] = [0x7550, 0x7551, 0x7590];

/// Whether [`RDNA4_CULLS`] are left out: on an RDNA 4 card unless
/// `VICTORY_RDNA4_CULL_SKIP=0`, on any card with `=1`.
///
/// From nazesaria/VIctory 3b80921 (as ported in PastiiJay/klbf-lab
/// 7837a7d): on an RX 9070 XT the device was lost about 170 s into the
/// opening cutscene in about 30 % of runs (4 of 13), each time, DRED says,
/// at an indirect dispatch of one of these two programs, at an address no
/// allocation holds (fxceless/victory-fork#703; Marvisak/VIctory#59). Left
/// out, 64 runs of that cutscene in a row lost nothing, and the captures
/// showed the characters and the scene whole. Without the cull the
/// meshlets these passes would have culled are drawn: more geometry, the
/// same picture where the cull would have hidden nothing visible.
fn rdna4_culls_left_out() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        let on = rdna4_cull_skip(
            std::env::var("VICTORY_RDNA4_CULL_SKIP").ok().as_deref(),
            crate::host::adapter_ids(),
        );
        if on {
            tracing::info!(
                programs = ?RDNA4_CULLS,
                "the meshlet culls an RDNA 4 card loses the device in are left out (VICTORY_RDNA4_CULL_SKIP=0 keeps them)"
            );
        }
        on
    })
}

fn rdna4_cull_skip(asked: Option<&str>, adapter: Option<(u32, u32)>) -> bool {
    match asked.map(str::trim) {
        Some("0") => false,
        Some("1") => true,
        _ => adapter.is_some_and(|(vendor, device)| vendor == 0x1002 && RDNA4.contains(&device)),
    }
}

fn left_out(shaders: &[Arc<Shader>]) -> Option<&'static str> {
    if shaders
        .iter()
        .any(|s| RDNA4_CULLS.contains(&s.hash.as_str()))
        && rdna4_culls_left_out()
    {
        return Some(
            "a meshlet cull an RDNA 4 card loses the device in (VICTORY_RDNA4_CULL_SKIP=0 keeps it)",
        );
    }
    if !leave_out().is_empty() && shaders.iter().any(|s| leave_out().contains(&s.hash)) {
        return Some("named in VICTORY_LEAVE_OUT, left out");
    }
    if motion_blur_left_out(shaders) {
        return Some("the title's motion blur downsample, left out (VICTORY_NO_MOTION_BLUR=1)");
    }
    if water_light_left_out(shaders) {
        return Some(
            "the water's tiled light on a host of 32-lane waves, left out (VICTORY_WATER_LIGHT=0)",
        );
    }
    static SKIP_RT_RESOLVE: OnceLock<bool> = OnceLock::new();
    let skip_rt = *SKIP_RT_RESOLVE.get_or_init(|| {
        // (`VICTORY_BVH_BUILDER=1`, or `VICTORY_RT_NATIVE=1`, which asks for it.)
        if crate::memory::builder_asked() {
            return false;
        }
        // Without BVH, ~1,000 CS_RaytracingResolve shaders shade no hits while
        // clogging the cold compiler queue; skip unless VICTORY_RT_RESOLVE=1.
        std::env::var_os("VICTORY_RT_RESOLVE").is_none_or(|v| v == "0")
    });
    if skip_rt && named(shaders, b"CS_RaytracingResolve") {
        return Some("shades ray-tracing hits without BVH, left out");
    }
    // The screen probes' ray activation runs without the structure builder
    // too: left out, the probes kept stale values and surfaces lit mostly by
    // them took a magenta or violet cast (papers on a wall, irises), at no
    // frame-rate gain (bisected and measured by a tester, issue #2 of the
    // public repository, 2026-11-27). `VICTORY_ACTIVATE_RAYS=0`: left out,
    // as before.
    static SKIP_ACTIVATE_RAYS: OnceLock<bool> = OnceLock::new();
    let skip_activate = *SKIP_ACTIVATE_RAYS
        .get_or_init(|| std::env::var_os("VICTORY_ACTIVATE_RAYS").is_some_and(|v| v == "0"));
    if skip_activate && named(shaders, b"CS_ScreenProbes_ActivateRays") {
        return Some("ray activation shader without BVH, left out");
    }
    None
}

/// The compute program that builds the heads' blend-shape map ([`scene_input`]).
const HEAD_BLEND_SHAPE_MAP: &str = "61e54e90adccaf6a";

/// Whether [`HEAD_BLEND_SHAPE_MAP`] is a first-scene producer (on unless
/// `VICTORY_HEAD_MAP_EARLY=0`).
fn head_map_early() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("VICTORY_HEAD_MAP_EARLY").is_none_or(|v| v != "0"))
}

/// Confirmed first-scene producers. Prepare these at creation even on a cold
/// launch so cutscene lighting, tiling, and bakes never miss their first frame.
///
/// `61e54e90adccaf6a` is the compute program that builds the heads' blend-shape
/// map, which the title dispatches once: a dispatch dropped while its pipeline
/// was still being made left the faces without their skin, eyes and teeth
/// floating (made 29.8 s after its first bind on an RTX 4090,
/// TaynanGT/Vice-Tay#372; avatarmanz/VIctory-7900XTX#166). Made at creation it
/// was ready 48 s before that bind there.
// From PastiiJay/klbf-lab de7b274 (Marvisak/VIctory 9d598fff7): head blend-shape
// map made at pipeline creation; `VICTORY_HEAD_MAP_EARLY=0`: as before.
fn scene_input(shaders: &[Arc<Shader>]) -> bool {
    scene_input_with(shaders, head_map_early())
}

fn scene_input_with(shaders: &[Arc<Shader>], head_map: bool) -> bool {
    shaders.iter().any(|s| {
        matches!(
            s.hash.as_str(),
            "970c4fbb3b017c0e"
                | "068c90badc86f1fd"
                | "e4a7e088c7780ce8"
                | "ebe4e53f031f5249"
                | "2cc4c197ee29e291"
                | "369cbe906ea72764"
        ) || (head_map && s.hash == HEAD_BLEND_SHAPE_MAP)
            || crate::draw::BAKE_PIXEL_SHADERS.contains(&s.hash.as_str())
    })
}

// SAFETY: D3D12 objects are free-threaded; the graphics state (whose input
// elements point into its own names) is only read after creation.
unsafe impl Send for Pending {}
// SAFETY: as above.
unsafe impl Sync for Pending {}

impl Pending {
    pub(crate) fn new(shaders: Vec<Arc<Shader>>, graphics: Option<Box<GraphicsState>>) -> Pending {
        let mut key = blake3::Hasher::new();
        for s in &shaders {
            key.update(s.stage.as_bytes());
            key.update(s.hash.as_bytes());
        }
        key.update(
            graphics
                .as_ref()
                .map(|g| g.describe())
                .unwrap_or_default()
                .as_bytes(),
        );
        let scene_input = scene_input(&shaders);
        let screen = (graphics.as_ref().is_some_and(|g| g.screen_pass())
            && shaders.iter().all(|s| s.stage != "mesh"))
            || scene_input;
        let left_out = left_out(&shaders);
        Pending {
            screen,
            scene_input,
            left_out,
            shaders,
            graphics,
            queue_state: AtomicU8::new(NOT_QUEUED),
            was_slow: AtomicBool::new(false),
            made: OnceLock::new(),
            compiling: AtomicBool::new(false),
            key: key.finalize().to_hex()[..32].to_owned(),
            used: AtomicBool::new(false),
            at_compiler: AtomicBool::new(false),
            compile_at: AtomicU64::new(0),
            waiters: AtomicU64::new(0),
            one_build: Mutex::new(()),
            oom_tries: AtomicU64::new(0),
            retry_at: AtomicU64::new(0),
        }
    }

    pub(super) fn key(&self) -> &str {
        &self.key
    }

    fn make(self: &Arc<Self>) {
        if guard_on() {
            self.make_guarded();
        } else if self.made.get().is_none() {
            let _one = self.one_build.lock().unwrap_or_else(|e| e.into_inner());
            if self.made.get().is_none() {
                let built = self.build();
                self.settle(built);
            }
        }
        let (lock, done) = &DONE;
        let _held = lock.lock().unwrap_or_else(|e| e.into_inner());
        done.notify_all();
    }

    fn build(&self) -> Option<HostPipeline> {
        if hang_skipped(&self.key) {
            tracing::warn!(key = self.key, shaders = ?self.shaders, "a pipeline not made: its compile ran past the time-box before (compile-hang.txt, VICTORY_COMPILE_HANG_SKIP=1)");
            return None;
        }
        let _timed = Timed::begin(self);
        let _building = Building::begin(self);
        OUT_OF_MEMORY.set(false);
        let began = Instant::now();
        let made = HostPipeline::new(&self.shaders, self.graphics.as_deref());
        super::library::note_time(&self.key, began.elapsed().as_millis() as u64);
        made
    }

    /// Records what a build gave, unless the host refused it for want of
    /// memory and it has tries left ([`oom_retries`]): then it is queued
    /// again by the next ask after [`RETRY_AFTER_MS`]. Whether recorded.
    fn settle(&self, built: Option<HostPipeline>) -> bool {
        let out_of_memory = OUT_OF_MEMORY.replace(false);
        let tries = self.oom_tries.load(Ordering::Relaxed);
        if retry_after_refusal(built.is_none(), out_of_memory, tries, oom_retries()) {
            self.oom_tries.store(tries + 1, Ordering::Relaxed);
            static SAID: AtomicU64 = AtomicU64::new(0);
            let n = SAID.fetch_add(1, Ordering::Relaxed) + 1;
            if n == 1 || n.is_power_of_two() {
                tracing::warn!(
                    shaders = ?self.shaders,
                    so_far = n,
                    tries = tries + 1,
                    "host pipeline refused for want of memory: it is tried again {RETRY_AFTER_MS} ms later, its draws are dropped until then (VICTORY_PIPELINE_OOM_RETRIES=0: refused for the run)"
                );
            }
            self.retry_at
                .store(crate::host::now_ms() + RETRY_AFTER_MS, Ordering::SeqCst);
            // beta15 audit F6: the retry starts again from the cheap stages.
            self.at_compiler.store(false, Ordering::SeqCst);
            self.compile_at.store(0, Ordering::SeqCst);
            self.queue_state.store(NOT_QUEUED, Ordering::SeqCst);
            return false;
        }
        let _ = self.made.set(built);
        true
    }

    /// Put off after a refusal for want of memory, and not asked again yet.
    fn retry_waits(&self) -> bool {
        self.made.get().is_none() && self.retry_at.load(Ordering::SeqCst) > crate::host::now_ms()
    }

    /// [`Self::make`] with the compiler guard ([`guard_start`]): not through
    /// `OnceLock::get_or_init`, since a worker the driver's compiler crashed
    /// under stays inside the call for good and anyone else asking would
    /// wait for it forever (from Marvisak/VIctory #3292). One thread
    /// compiles ([`Pending::compiling`]); another asking waits until it is
    /// made or given up ([`lost`]).
    fn make_guarded(self: &Arc<Self>) {
        if self.made.get().is_some() {
            return;
        }
        if self.compiling.swap(true, Ordering::AcqRel) {
            let (lock, done) = &DONE;
            let mut held = lock.lock().unwrap_or_else(|e| e.into_inner());
            // (Until made, or put off for want of memory: then nobody is
            // compiling it.)
            while self.made.get().is_none() && self.compiling.load(Ordering::Acquire) {
                held = done
                    .wait_timeout(held, Duration::from_millis(100))
                    .unwrap_or_else(|e| e.into_inner())
                    .0;
            }
            return;
        }
        let made = if is_bad_key(&self.key) {
            SKIPPED_BAD.fetch_add(1, Ordering::Relaxed);
            tracing::warn!(key = self.key, shaders = ?self.shaders, "a pipeline not made: the driver's compiler crashed on it before (warm-bad.txt)");
            None
        } else {
            let _compile = Compile::begin(self);
            self.build()
        };
        if !self.settle(made) {
            self.compiling.store(false, Ordering::Release);
        }
    }
}

/// Pipelines not made for being on the list of those the driver's compiler
/// crashed on.
static SKIPPED_BAD: AtomicU64 = AtomicU64::new(0);

/// The keys of the pipelines the driver's compiler crashed on
/// (`warm-bad.txt` beside the pipeline library, one key to a line, then
/// anything; `#` begins a comment; the file `victory warm` also writes),
/// loaded on first use with `VICTORY_WARM_BAD=1`; off by default since beta13
/// tests: an old list (an earlier driver or build) dropped pipelines that
/// compile fine now.
static BAD_KEYS: Mutex<Option<std::collections::HashSet<String>>> = Mutex::new(None);

fn bad_keys<R>(f: impl FnOnce(&mut std::collections::HashSet<String>) -> R) -> R {
    let mut keys = BAD_KEYS.lock().unwrap_or_else(|e| e.into_inner());
    let keys = keys.get_or_insert_with(|| {
        if std::env::var_os("VICTORY_WARM_BAD").is_none_or(|v| v != "1") {
            return Default::default();
        }
        let listed = super::library::folder()
            .and_then(|d| std::fs::read_to_string(d.join("warm-bad.txt")).ok())
            .unwrap_or_default();
        bad_keys_of(&listed)
    });
    f(keys)
}

fn bad_keys_of(listed: &str) -> std::collections::HashSet<String> {
    listed
        .lines()
        .filter(|l| !l.trim_start().starts_with('#'))
        .filter_map(|l| l.split_whitespace().next())
        .map(str::to_owned)
        .collect()
}

fn is_bad_key(key: &str) -> bool {
    bad_keys(|keys| keys.contains(key))
}

/// `VICTORY_COMPILE_TIMEBOX=<seconds>` (60 unless set; 0: off): a pipeline
/// compile still running after that long is named in the log and in
/// `compile-hang.txt` beside the pipeline library (its key, then its
/// shaders). The compile itself cannot be stopped: the driver's compiler
/// has no way to be interrupted, and the thread stays inside it. With
/// `VICTORY_COMPILE_HANG_SKIP=1` (off) the pipelines listed there are not
/// made in later runs (draws and dispatches with them are dropped, as with
/// one that does not translate). A known one can also be left out at once
/// with `VICTORY_LEAVE_OUT=<shader hash>`.
///
/// From eikkapine/victory-amd issue #49 (RX 9070 XT, RDNA 4): compute
/// `f16876929fa64f9f` kept the AMD compiler busy for 138 s to 17 min, the
/// same shader in three builds, and the device was then removed
/// (0x887A0006); `VICTORY_COMPILER_GUARD` only catches crashes, not hangs.
fn timebox() -> Option<Duration> {
    static BOX: OnceLock<Option<Duration>> = OnceLock::new();
    *BOX.get_or_init(|| timebox_of(std::env::var("VICTORY_COMPILE_TIMEBOX").ok().as_deref()))
}

fn timebox_of(value: Option<&str>) -> Option<Duration> {
    match value.map(str::trim) {
        None | Some("") => Some(Duration::from_secs(60)),
        Some(v) => v
            .parse::<u64>()
            .ok()
            .filter(|&s| s > 0)
            .map(Duration::from_secs),
    }
}

/// Compiles under way for [`timebox`]: an id, when it began, the pipeline's
/// key and shaders, and whether it has been named already.
static TIMED: Mutex<Vec<(u64, Instant, String, String, bool)>> = Mutex::new(Vec::new());

/// A compile noted in [`TIMED`] while it lasts.
struct Timed(u64);

impl Timed {
    fn begin(p: &Pending) -> Timed {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        let Some(limit) = timebox() else {
            return Timed(0);
        };
        static WATCH: std::sync::Once = std::sync::Once::new();
        WATCH.call_once(|| {
            let _ = std::thread::Builder::new()
                .name("victory-compile-timebox".into())
                .spawn(move || watch_timebox(limit));
        });
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        TIMED.lock().unwrap_or_else(|e| e.into_inner()).push((
            id,
            Instant::now(),
            p.key.clone(),
            format!("{:?}", p.shaders),
            false,
        ));
        Timed(id)
    }
}

impl Drop for Timed {
    fn drop(&mut self) {
        if self.0 == 0 {
            return;
        }
        let mut timed = TIMED.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(i) = timed.iter().position(|t| t.0 == self.0) {
            let (_, began, key, _, named) = timed.swap_remove(i);
            if named {
                tracing::warn!(
                    key,
                    seconds = began.elapsed().as_secs(),
                    "a pipeline compile that ran past the time-box ended"
                );
            }
        }
    }
}

/// Every few seconds: names the compiles running past `limit`.
fn watch_timebox(limit: Duration) {
    loop {
        std::thread::sleep(Duration::from_secs(5));
        let over: Vec<(String, String, u64)> = {
            let mut timed = TIMED.lock().unwrap_or_else(|e| e.into_inner());
            timed
                .iter_mut()
                .filter(|t| !t.4 && t.1.elapsed() >= limit)
                .map(|t| {
                    t.4 = true;
                    (t.2.clone(), t.3.clone(), t.1.elapsed().as_secs())
                })
                .collect()
        };
        for (key, shaders, seconds) in over {
            tracing::error!(
                key,
                shaders,
                seconds,
                "a pipeline compile runs past the time-box (VICTORY_COMPILE_TIMEBOX): the driver's compiler may hang on it; noted in compile-hang.txt (VICTORY_COMPILE_HANG_SKIP=1 leaves it out in later runs)"
            );
            let known = hang_keys(|keys| !keys.insert(key.clone()));
            if !known && let Some(dir) = super::library::folder() {
                use std::io::Write;
                let file = std::fs::OpenOptions::new()
                    .create(true)
                    .append(true)
                    .open(dir.join("compile-hang.txt"));
                if let Ok(mut f) = file {
                    let _ = writeln!(f, "{key} compiled for over {seconds} s: {shaders}");
                }
            }
        }
    }
}

/// The keys in `compile-hang.txt` (as `warm-bad.txt`: a key a line, then
/// anything; `#` begins a comment), and those named in this run.
static HANG_KEYS: Mutex<Option<std::collections::HashSet<String>>> = Mutex::new(None);

fn hang_keys<R>(f: impl FnOnce(&mut std::collections::HashSet<String>) -> R) -> R {
    let mut keys = HANG_KEYS.lock().unwrap_or_else(|e| e.into_inner());
    let keys = keys.get_or_insert_with(|| {
        let listed = super::library::folder()
            .and_then(|d| std::fs::read_to_string(d.join("compile-hang.txt")).ok())
            .unwrap_or_default();
        bad_keys_of(&listed)
    });
    f(keys)
}

/// Whether `key` is not made for having run past the time-box in an earlier
/// run (`VICTORY_COMPILE_HANG_SKIP=1`; keys named in this run are left to
/// their compile, which is already under way).
fn hang_skipped(key: &str) -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    static LISTED: OnceLock<std::collections::HashSet<String>> = OnceLock::new();
    if !*ON.get_or_init(|| std::env::var_os("VICTORY_COMPILE_HANG_SKIP").is_some_and(|v| v == "1"))
    {
        return false;
    }
    LISTED
        .get_or_init(|| hang_keys(|keys| keys.clone()))
        .contains(key)
}

/// Whether the driver's compiler crashing on a live compile is caught
/// (`VICTORY_COMPILER_GUARD=0`: not, as before).
///
/// From eikkapine/victory-amd 2b88c2e8 (`VICTORY_COMPILER_GUARD`), after
/// DexNom/VIctory #45 and Marvisak/VIctory #3292: AMD's compiler
/// (`amdxc64.dll`) ends the process now and then with an access of the
/// first pages of memory under VRAM pressure (DoubleGhosty/cool_fox #161,
/// RX 9070 XT), not on the same pipeline in every run. Only `victory warm`'s
/// child processes were guarded here.
fn guard_on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        let on = std::env::var_os("VICTORY_COMPILER_GUARD").is_none_or(|v| v != "0");
        if on {
            guard_start();
        }
        on
    })
}

/// Compiles the guard can tell apart at once (each thread inside one takes
/// a slot while it lasts).
const MAX_SLOTS: usize = 128;
/// Per slot: the compile crashed (set in the handler), and where.
static CRASHED: [AtomicBool; MAX_SLOTS] = [const { AtomicBool::new(false) }; MAX_SLOTS];
static FAULT_ADDR: [AtomicU64; MAX_SLOTS] = [const { AtomicU64::new(0) }; MAX_SLOTS];
static FAULT_RIP: [AtomicU64; MAX_SLOTS] = [const { AtomicU64::new(0) }; MAX_SLOTS];
/// Slots taken (a bit each, two words).
static SLOTS: [AtomicU64; MAX_SLOTS / 64] = [const { AtomicU64::new(0) }; MAX_SLOTS / 64];
/// The event the handler signals (a Win32 handle; 0: the guard is not
/// installed).
static CRASH_EVENT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
/// What each slot's thread is making. Never locked by the handler.
static ACTIVE: Mutex<Vec<Option<ActiveCompile>>> = Mutex::new(Vec::new());

/// A worker's compile under way, for [`lost`]: the pipeline, and whether
/// the worker takes passes over the screen alone.
struct ActiveCompile {
    pending: Arc<Pending>,
    screens_only: bool,
}

thread_local! {
    /// This thread's slot while it compiles (`usize::MAX`: none).
    static SLOT: std::cell::Cell<usize> = const { std::cell::Cell::new(usize::MAX) };
    /// A worker of ours, and whether it takes passes over the screen alone
    /// (only a worker's compile is guarded: a title thread left asleep would
    /// hang the title, where the crash at least ends it).
    static WORKER: std::cell::Cell<Option<bool>> = const { std::cell::Cell::new(None) };
}

/// A thread's compile of a pipeline, noted for the guard while it lasts.
struct Compile {
    slot: usize,
}

impl Compile {
    fn begin(p: &Arc<Pending>) -> Compile {
        let Some(screens_only) = WORKER.get() else {
            return Compile { slot: usize::MAX };
        };
        if CRASH_EVENT.load(Ordering::Acquire) == 0 {
            return Compile { slot: usize::MAX };
        }
        let slot = (0..MAX_SLOTS)
            .find(|&i| {
                let bit = 1u64 << (i % 64);
                SLOTS[i / 64].fetch_or(bit, Ordering::AcqRel) & bit == 0
            })
            .unwrap_or(usize::MAX);
        if slot < MAX_SLOTS {
            let mut active = ACTIVE.lock().unwrap_or_else(|e| e.into_inner());
            if active.len() < MAX_SLOTS {
                active.resize_with(MAX_SLOTS, || None);
            }
            active[slot] = Some(ActiveCompile {
                pending: p.clone(),
                screens_only,
            });
            drop(active);
            SLOT.set(slot);
        }
        Compile { slot }
    }
}

impl Drop for Compile {
    fn drop(&mut self) {
        if self.slot >= MAX_SLOTS {
            return;
        }
        SLOT.set(usize::MAX);
        if let Some(a) = ACTIVE
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get_mut(self.slot)
        {
            *a = None;
        }
        SLOTS[self.slot / 64].fetch_and(!(1u64 << (self.slot % 64)), Ordering::AcqRel);
    }
}

/// Installs the handler for the driver's compiler crashing and the thread
/// that deals with what it left. The handler does the least there is: it
/// notes where, signals, and leaves the thread asleep for good. No
/// allocation, no lock, no file: the crash may have been under any of them.
/// The watcher puts the pipeline in `warm-bad.txt`, says it is not made
/// (draws with it are dropped, as with one that does not translate), and
/// starts a worker in the place of one that was lost.
fn guard_start() {
    use windows_sys::Win32::System::Diagnostics::Debug::AddVectoredExceptionHandler;
    use windows_sys::Win32::System::Threading::CreateEventW;
    // SAFETY: an unnamed auto-reset event, no security attributes.
    let event = unsafe { CreateEventW(std::ptr::null(), 0, 0, std::ptr::null()) };
    if event.is_null() {
        tracing::warn!("no event for the driver's compiler crashes: they are not caught");
        return;
    }
    let raw = event as usize;
    let spawned = std::thread::Builder::new()
        .name("victory-pipeline-guard".into())
        .spawn(move || watch_crashes(raw));
    if let Err(e) = spawned {
        tracing::warn!(error = %e, "no thread for the driver's compiler crashes: they are not caught");
        return;
    }
    CRASH_EVENT.store(event as usize, Ordering::Release);
    // SAFETY: a handler that lives as long as the process.
    unsafe { AddVectoredExceptionHandler(1, Some(compiler_crashed)) };
    tracing::info!(
        "the driver's compiler crashing in a pipeline compile is caught (VICTORY_COMPILER_GUARD=0: not)"
    );
}

/// The handler: a thread inside a compile read or wrote one of the first
/// 64 KiB of memory. See [`guard_start`].
unsafe extern "system" fn compiler_crashed(
    info: *mut windows_sys::Win32::System::Diagnostics::Debug::EXCEPTION_POINTERS,
) -> i32 {
    use windows_sys::Win32::System::Threading::{SetEvent, Sleep};
    const ACCESS_VIOLATION: i32 = 0xc000_0005_u32 as i32;
    const CONTINUE_SEARCH: i32 = 0;
    // SAFETY: the system passes a live record.
    let record = unsafe { &*(*info).ExceptionRecord };
    if record.ExceptionCode != ACCESS_VIOLATION
        || record.NumberParameters < 2
        || record.ExceptionInformation[1] >= 0x10000
    {
        return CONTINUE_SEARCH;
    }
    let slot = SLOT.try_with(std::cell::Cell::get).unwrap_or(usize::MAX);
    if slot >= MAX_SLOTS {
        return CONTINUE_SEARCH;
    }
    let _ = SLOT.try_with(|s| s.set(usize::MAX));
    FAULT_ADDR[slot].store(record.ExceptionInformation[1] as u64, Ordering::Relaxed);
    #[cfg(target_arch = "x86_64")]
    // SAFETY: the system passes a live context.
    FAULT_RIP[slot].store(unsafe { (*(*info).ContextRecord).Rip }, Ordering::Relaxed);
    CRASHED[slot].store(true, Ordering::Release);
    let event = CRASH_EVENT.load(Ordering::Acquire);
    if event != 0 {
        // SAFETY: the event lives as long as the process.
        unsafe { SetEvent(event as windows_sys::Win32::Foundation::HANDLE) };
    }
    loop {
        // SAFETY: a plain sleep.
        unsafe { Sleep(u32::MAX - 1) };
    }
}

/// The thread that deals with the compiles the driver's compiler crashed in.
fn watch_crashes(event: usize) {
    use windows_sys::Win32::System::Threading::{INFINITE, WaitForSingleObject};
    loop {
        // SAFETY: the event lives as long as the process.
        unsafe { WaitForSingleObject(event as windows_sys::Win32::Foundation::HANDLE, INFINITE) };
        for slot in 0..MAX_SLOTS {
            if CRASHED[slot].swap(false, Ordering::AcqRel) {
                lost(slot);
            }
        }
    }
}

/// The compile at `slot` is gone with its thread. (Its slot stays taken.)
fn lost(slot: usize) {
    let job = ACTIVE
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get_mut(slot)
        .and_then(Option::take);
    let Some(job) = job else {
        return;
    };
    let p = &job.pending;
    tracing::error!(
        key = p.key,
        shaders = ?p.shaders,
        rip = format_args!("{:#x}", FAULT_RIP[slot].load(Ordering::Relaxed)),
        address = format_args!("{:#x}", FAULT_ADDR[slot].load(Ordering::Relaxed)),
        "the driver's compiler crashed making a pipeline: it is left out (warm-bad.txt), its thread is given up"
    );
    let known = bad_keys(|keys| !keys.insert(p.key.clone()));
    if !known && let Some(dir) = super::library::folder() {
        use std::io::Write;
        let file = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(dir.join("warm-bad.txt"));
        if let Ok(mut f) = file {
            let _ = writeln!(f, "{} ended the compiler in a run: {:?}", p.key, p.shaders);
        }
    }
    let _ = p.made.set(None);
    {
        let (lock, done) = &DONE;
        let _held = lock.lock().unwrap_or_else(|e| e.into_inner());
        done.notify_all();
    }
    // What the worker does after a pipeline, and another in its place.
    if p.was_slow.swap(false, Ordering::Relaxed) {
        let mut queue = QUEUE.lock().unwrap_or_else(|e| e.into_inner());
        queue.slow_now = queue.slow_now.saturating_sub(1);
        AVAILABLE.notify_all();
    }
    if WAITING.fetch_sub(1, Ordering::Relaxed) == 1 {
        drained();
    }
    if !spawn_worker(job.screens_only) {
        tracing::warn!("no worker to take the place of the one the compiler crashed under");
    }
}

/// Why a pipeline has no host pipeline (diagnostics): left out on purpose
/// ([`left_out`]), its shaders that do not translate, else "refused" or
/// "being made"; `None` if it has one. (A pipeline left out is never made:
/// it was counted as "being made" in every frame, some 630 indirect
/// ray-tracing resolves a frame in gameplay, while no pipeline was queued.)
#[cfg(feature = "diagnostics")]
pub(crate) fn missing(p: &Pending) -> Option<String> {
    if let Some(why) = p.left_out {
        return Some(format!("left out on purpose: {why}"));
    }
    match p.made.get() {
        Some(Some(_)) => None,
        None => Some("being made".into()),
        Some(None) => {
            let failed: Vec<String> = p
                .shaders
                .iter()
                .filter(|s| matches!(s.translated.get(), Some(None)))
                .map(|s| format!("{} {}", s.stage, s.hash))
                .collect();
            Some(if failed.is_empty() {
                format!("refused {:?}", p.shaders)
            } else {
                failed.join(" + ")
            })
        }
    }
}

/// Why `p` has no host pipeline, in every build and without waiting or
/// queueing anything (`crate::drops`); `None` if it has one.
pub(crate) fn why_missing(p: &Pending) -> Option<crate::drops::Why> {
    use crate::drops::Why;
    if p.left_out.is_some() {
        return Some(Why::LeftOut);
    }
    match p.made.get() {
        Some(Some(_)) => None,
        None if p.retry_waits() || p.oom_tries.load(Ordering::Relaxed) > 0 => {
            Some(Why::OutOfMemory)
        }
        None if p.at_compiler.load(Ordering::SeqCst) => Some(Why::Compiling),
        None => Some(Why::Queued),
        Some(None) => Some(
            if p.shaders
                .iter()
                .any(|s| matches!(s.translated.get(), Some(None)))
            {
                Why::Untranslated
            } else {
                Why::Refused
            },
        ),
    }
}

/// The stages and hashes of the shaders `p` is made of, and of those that
/// do not translate (`!` after the hash), for [`crate::drops`].
pub(crate) fn shader_names(p: &Pending) -> String {
    let names: Vec<String> = p
        .shaders
        .iter()
        .map(|s| {
            let failed = matches!(s.translated.get(), Some(None));
            format!("{} {}{}", s.stage, s.hash, if failed { "!" } else { "" })
        })
        .collect();
    names.join(" + ")
}

/// The hashes of the shaders `p` is made of.
pub(crate) fn hashes(p: &Pending) -> String {
    let hashes: Vec<&str> = p.shaders.iter().map(|s| s.hash.as_str()).collect();
    hashes.join("+")
}

/// Signalled whenever a worker has made a pipeline.
static DONE: (Mutex<()>, Condvar) = (Mutex::new(()), Condvar::new());

/// Waiting allowed per title frame, over all threads.
fn wait_budget() -> Duration {
    static BUDGET: OnceLock<Duration> = OnceLock::new();
    *BUDGET.get_or_init(|| {
        let millis = std::env::var("VICTORY_PIPELINE_WAIT_MS")
            .ok()
            .and_then(|value| value.trim().parse::<u64>().ok())
            .unwrap_or(500);
        tracing::info!(millis, "host pipeline wait budget per frame");
        Duration::from_millis(millis)
    })
}

/// As [`wait_budget`], for passes over the screen (`VICTORY_SCREEN_WAIT_MS`,
/// 10 s; 0: like the others). Below the title's 30 s watchdog.
fn screen_budget() -> Duration {
    static BUDGET: OnceLock<Duration> = OnceLock::new();
    *BUDGET.get_or_init(|| {
        let millis = std::env::var("VICTORY_SCREEN_WAIT_MS")
            .ok()
            .and_then(|v| v.trim().parse().ok())
            .unwrap_or(10_000);
        Duration::from_millis(millis)
    })
}

/// Whether passes over the screen go before the others.
fn screens_first() -> bool {
    !screen_budget().is_zero()
}

/// Pipelines queued and not made yet.
static WAITING: AtomicU64 = AtomicU64::new(0);

/// Draws and dispatches (direct and indirect) asked of a pipeline left out on
/// purpose ([`left_out`]), since the last [`take_left_out`].
static LEFT_OUT: AtomicU64 = AtomicU64::new(0);

/// See [`LEFT_OUT`] (for the frame line).
pub(crate) fn take_left_out() -> u64 {
    LEFT_OUT.swap(0, Ordering::Relaxed)
}

/// Pipelines queued and not made yet (for the frame line).
pub(crate) fn waiting() -> u64 {
    WAITING.load(Ordering::Relaxed)
}

/// The host pipeline if it is made (or is made within the frame's budget);
/// queues it on first use.
pub(crate) fn ready(p: &Arc<Pending>) -> Option<&HostPipeline> {
    if p.left_out.is_some() {
        LEFT_OUT.fetch_add(1, Ordering::Relaxed);
        return None;
    }
    // A still-pending pipeline was requested by the title too. Prewarm it
    // on the next launch, even if this run never got to use it.
    if !p.used.load(Ordering::Relaxed) && !p.used.swap(true, Ordering::Relaxed) {
        super::library::note_used(&p.key);
    }
    if p.made.get().is_none() {
        // (Refused for want of memory a moment ago: asked again later.)
        if p.retry_waits() {
            return None;
        }
        start(p, REQUESTED);
        wait(p, crate::frame::current());
    }
    p.made.get()?.as_ref()
}

/// Makes `p` on this thread if it is not made yet (waiting for a worker
/// that is making it); whether it has a host pipeline.
pub(crate) fn now(p: &Arc<Pending>) -> bool {
    if p.left_out.is_some() {
        return false;
    }
    p.make();
    p.made.get().is_some_and(|made| made.is_some())
}

/// At the title's creation of a pipeline: starts it at once if it is a
/// confirmed opening-scene / bake producer, or (`VICTORY_EARLY_LIST=1` or
/// `VICTORY_EARLY_ALL=1`, [`early_list`]) if an earlier run drew with it.
pub(crate) fn early(p: &Arc<Pending>) {
    if p.left_out.is_some() {
        return;
    }
    // From DoubleGhosty/cool_fox f7b7da39 (as in Dathinel/victory-4gb PR #53,
    // 9830fef): pipelines of earlier runs are made at their first use, not here.
    if !p.shaders.is_empty()
        && (p.scene_input || (early_list() && super::library::wanted_early(&p.key)))
    {
        if early_not(
            &p.key,
            p.shaders.iter().map(|s| s.hash.as_str()),
            early_not_list(),
        ) {
            tracing::info!(key = %p.key, shaders = %hashes(p), "a pipeline not started early (VICTORY_EARLY_NOT)");
            return;
        }
        super::library::EARLY.fetch_add(1, Ordering::Relaxed);
        start(p, if p.scene_input { REQUESTED } else { EARLY });
    }
}

/// Whether the pipelines earlier runs drew with (`early-pipelines.txt`) are
/// started when the title creates them (`VICTORY_EARLY_LIST=1`, or
/// `VICTORY_EARLY_ALL=1`: as before), not at their first draw or dispatch.
///
/// Off by default. From DoubleGhosty/cool_fox f7b7da39 (cool_fox issue 59),
/// ported to Dathinel/victory-4gb in PR #53 (767d909, 9830fef): with them
/// ready during loading a warm start drew the sky banded, without clouds or
/// with clouds in blocks, posterised skin and dark slabs on the sea (RTX
/// 3050 Laptop: banded 2 of 2 runs with the list, clean 2 of 2 without it,
/// everything else warm; the lower card time of the banded runs was missing
/// work). It does not come down to one pipeline: some pass runs before what
/// it reads is written when its pipeline is there at once. The pipelines
/// are still prepared ahead (`victory warm` / `victory preload` put them in
/// the driver's cache and the host pipeline library), so a first use loads
/// them from the library instead of compiling; the cost upstream measured is
/// some 20 s of slower frames after the world loads. The list is still kept
/// and written, and `victory preload` still reads it.
fn early_list() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        let on = early_list_asked(
            std::env::var_os("VICTORY_EARLY_LIST").as_deref(),
            std::env::var_os("VICTORY_EARLY_ALL").as_deref(),
        );
        if !on {
            tracing::info!(
                "pipelines of earlier runs are made at their first use (VICTORY_EARLY_LIST=1: when the title creates them)"
            );
        }
        on
    })
}

fn early_list_asked(list: Option<&std::ffi::OsStr>, all: Option<&std::ffi::OsStr>) -> bool {
    [list, all].into_iter().flatten().any(|v| v == "1")
}

/// `VICTORY_EARLY_NOT=<pipeline key or shader hash>[,..]` (or `all`): pipelines
/// that are not started at creation though an earlier run drew with them; they
/// are made at their first draw or dispatch, as on a cold start. Unset: as
/// before. For finding the pass that goes wrong when it is ready during
/// loading (Dathinel/victory-4gb 7682d86, cool_fox issue 59: bands of colour
/// and no clouds on warm starts; their bisection ended at compute shader
/// `7b2c3c1db2298f44`). As upstream, opening-scene producers
/// (`scene_input`) listed are not started early either.
fn early_not_list() -> &'static [String] {
    static LIST: OnceLock<Vec<String>> = OnceLock::new();
    LIST.get_or_init(|| {
        std::env::var("VICTORY_EARLY_NOT")
            .map(|v| early_not_parse(&v))
            .unwrap_or_default()
    })
}

fn early_not_parse(value: &str) -> Vec<String> {
    value
        .split(',')
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty() && s != "0")
        .collect()
}

fn early_not<'a>(key: &str, mut hashes: impl Iterator<Item = &'a str>, list: &[String]) -> bool {
    !list.is_empty()
        && (list
            .iter()
            .any(|l| l == key || l.eq_ignore_ascii_case("all"))
            || hashes.any(|h| list.iter().any(|l| l == h)))
}

/// Whether the frame's budget is one for all threads together: a thread
/// that waits takes what is left of it and gives back what it did not
/// use. Counted only when a wait had ended, the budget was one per thread:
/// each of the title's five recording threads began its first wait of a
/// frame with nothing counted yet and waited the whole half second, 2.5 s
/// of waiting in every frame in which pipelines were being made (runs
/// 34-49: "2504 ms waiting for pipelines" in each such frame).
/// On by default; `VICTORY_PIPELINE_WAIT_SHARED=0` counts as before.
fn shared_budget() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("VICTORY_PIPELINE_WAIT_SHARED").is_none_or(|v| v != "0"))
}

/// Whether only a newer frame opens a fresh wait budget (on unless
/// `VICTORY_PIPELINE_WAIT_ORDERED=0`).
///
/// From trustno1-coder/VIctory-NVIDIA #2414 (6b016fcf): a draw that read
/// the frame count just before it moved on (`frame::current` is read before
/// the budget's lock) found the budget belonging to the newer frame, reset it
/// for its own older frame and could wait a whole budget; the newer frame's
/// next draw then reset it again and waited another. Where many pipelines
/// are made at once (a camera cut) that can be two budgets instead of one.
/// Off: any other frame resets the budget, as before.
fn wait_ordered() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("VICTORY_PIPELINE_WAIT_ORDERED").is_none_or(|v| v != "0"))
}

/// The part of `budget` a draw of `frame` may wait, given what was spent of
/// it (`spent`: the frame it belongs to, and the time); reserved at once when
/// the budget is `shared`. `ordered` ([`wait_ordered`]): an older frame gets
/// nothing and leaves the newer frame's budget alone.
fn reserve_wait(
    spent: &mut (u64, Duration),
    frame: u64,
    budget: Duration,
    shared: bool,
    ordered: bool,
) -> Duration {
    if spent.0 != frame {
        if ordered && spent.0 != u64::MAX && frame < spent.0 {
            return Duration::ZERO;
        }
        *spent = (frame, Duration::ZERO);
    }
    let left = budget.saturating_sub(spent.1);
    if shared {
        spent.1 += left;
    }
    left
}

/// Waits for `p` while frame `frame` has budget left.
fn wait(p: &Pending, frame: u64) {
    let screen = p.screen && screens_first();
    let budget = if screen {
        screen_budget()
    } else {
        wait_budget()
    };
    if budget.is_zero() {
        return;
    }
    // Dispatches keep waiting through the compile unless
    // `VICTORY_PIPELINE_CUT_DISPATCHES=1`: VIctory-NVIDIA reverted #2580
    // (3fa588eb) because cutting compute waits dropped one-shot dispatches
    // and left shadows black until a restart on a run from an empty cache.
    let grace = wait_grace(
        waits_compiles() || (p.graphics.is_none() && !cuts_dispatches()),
        p.scene_input,
        screen || p.graphics.is_none(),
    );
    if grace.is_some_and(|g| compile_over(p, g)) {
        CUT_AT_COMPILE.fetch_add(1, Ordering::Relaxed);
        return;
    }
    // The frame the budget belongs to, and what was waited of it (or is
    // taken by a thread waiting now); of the passes over the screen too.
    static SPENT: [Mutex<(u64, Duration)>; 2] =
        [const { Mutex::new((u64::MAX, Duration::ZERO)) }; 2];
    let spent_of = &SPENT[usize::from(screen)];
    let shared = shared_budget();
    let left = {
        let mut spent = spent_of.lock().unwrap_or_else(|e| e.into_inner());
        reserve_wait(&mut spent, frame, budget, shared, wait_ordered())
    };
    if left.is_zero() {
        return;
    }
    let started = Instant::now();
    if wait_loop(p, left, grace) {
        CUT_AT_COMPILE.fetch_add(1, Ordering::Relaxed);
    }
    let waited = started.elapsed().min(left);
    if screen && waited > Duration::from_millis(500) {
        tracing::info!(
            ms = waited.as_millis() as u64,
            made = p.made.get().is_some(),
            shaders = ?p.shaders,
            "a pass over the screen was waited for (VICTORY_SCREEN_WAIT_MS=0: dropped past half a second a frame)"
        );
    }
    {
        let mut spent = spent_of.lock().unwrap_or_else(|e| e.into_inner());
        // A frame that began meanwhile has its own budget.
        if spent.0 == frame {
            if shared {
                spent.1 = spent.1.saturating_sub(left - waited);
            } else {
                spent.1 += waited;
            }
        }
    }
    #[cfg(feature = "diagnostics")]
    crate::copystat::add(
        crate::copystat::C::PipelineWaitUs,
        started.elapsed().as_micros() as u64,
    );
}

/// How long a wait goes on into a compile ([`waits_compiles`]): `None`, until
/// the pipeline is made or the budget is spent (waits as before, and the
/// first-scene producers always); a pass over the screen or a dispatch
/// (`graced`) [`compile_grace`]; a draw not at all.
fn wait_grace(waits_compiles: bool, scene_input: bool, graced: bool) -> Option<Duration> {
    if waits_compiles || scene_input {
        None
    } else if graced {
        Some(compile_grace())
    } else {
        Some(Duration::ZERO)
    }
}

/// Waits up to `left` for `p` to be made; once its build has gone to the
/// compiler, until `grace` from then at most (`None`: until it is made).
/// Whether the wait was cut short by the compile.
fn wait_loop(p: &Pending, left: Duration, grace: Option<Duration>) -> bool {
    let started = Instant::now();
    let mut cut = false;
    p.waiters.fetch_add(1, Ordering::SeqCst);
    let (lock, done) = &DONE;
    let mut held = lock.lock().unwrap_or_else(|e| e.into_inner());
    while p.made.get().is_none() {
        // Put off for want of memory: nothing makes it before a later ask.
        if p.retry_waits() {
            break;
        }
        let mut rest = left.saturating_sub(started.elapsed());
        // (`compile_begins` sets it, then looks for waiters: SeqCst on both
        // sides, so either this sees it or that sees this waiter and wakes it.)
        if let Some(grace) = grace
            && p.at_compiler.load(Ordering::SeqCst)
        {
            let since = crate::host::now_ms().saturating_sub(p.compile_at.load(Ordering::SeqCst));
            let until = grace.saturating_sub(Duration::from_millis(since));
            if until < rest {
                rest = until;
                cut = true;
            }
        }
        if rest.is_zero() {
            break;
        }
        held = done
            .wait_timeout(held, rest)
            .unwrap_or_else(|e| e.into_inner())
            .0;
    }
    drop(held);
    p.waiters.fetch_sub(1, Ordering::SeqCst);
    cut && p.made.get().is_none()
}

const NOT_QUEUED: u8 = 0;
const EARLY: u8 = 1;
const REQUESTED: u8 = 2;
const MAKING: u8 = 3;

/// How many workers may make pipelines at once that are known to take long
/// and that no draw has asked for: a quarter of them. On a fresh cache (a
/// change of the translator or the driver) the early list begins with
/// programs that take tens of seconds each: all 16 workers were in them
/// through the whole of the title's loading, 97 pipelines made in 20 s, and
/// the first minute and a half of the world ran at 0.5 to 1.6 s a frame,
/// dropping up to 2,900 draws a frame (run shaders-1).
/// `VICTORY_PIPELINE_SLOW=0`: in the order the title creates them, as before.
fn slow_limit() -> usize {
    static LIMIT: OnceLock<usize> = OnceLock::new();
    *LIMIT.get_or_init(|| {
        if std::env::var_os("VICTORY_PIPELINE_SLOW").is_some_and(|v| v == "0") {
            usize::MAX
        } else {
            (worker_count(
                None,
                std::thread::available_parallelism().map_or(2, |n| n.get()),
            ) / 4)
                .max(1)
        }
    })
}

struct Queue {
    /// Requested passes over the screen: before all others, and the only ones
    /// [`SCREEN_WORKERS`] take.
    screen: VecDeque<Arc<Pending>>,
    early: VecDeque<Arc<Pending>>,
    /// Those of the early ones known to take long, and how many of them are
    /// being made ([`slow_limit`]).
    slow: VecDeque<Arc<Pending>>,
    slow_now: usize,
    requested: VecDeque<Arc<Pending>>,
}

impl Queue {
    const fn new() -> Self {
        Self {
            screen: VecDeque::new(),
            early: VecDeque::new(),
            slow: VecDeque::new(),
            slow_now: 0,
            requested: VecDeque::new(),
        }
    }

    /// Queues an unrequested pipeline or promotes one queued at creation.
    /// Returns whether it is new to the queue, or `None` if nothing changed.
    fn push(&mut self, p: &Arc<Pending>, priority: u8) -> Option<bool> {
        self.push_as(
            p,
            priority,
            slow_limit() != usize::MAX && super::library::slow(&p.key),
        )
    }

    fn push_as(&mut self, p: &Arc<Pending>, priority: u8, slow: bool) -> Option<bool> {
        let prev = p.queue_state.load(Ordering::Relaxed);
        if prev >= priority {
            return None;
        }
        p.queue_state.store(priority, Ordering::Relaxed);
        if priority == REQUESTED && p.screen && screens_first() {
            self.screen.push_back(p.clone());
        } else if priority == REQUESTED {
            self.requested.push_back(p.clone());
        } else if slow {
            self.slow.push_back(p.clone());
        } else {
            self.early.push_back(p.clone());
        }
        Some(prev == NOT_QUEUED)
    }

    fn pop(&mut self, screens_only: bool, slow_limit: usize) -> Option<Arc<Pending>> {
        // An early entry can have been promoted and claimed already.
        let unclaimed = |list: &mut VecDeque<Arc<Pending>>| {
            std::iter::from_fn(|| list.pop_front())
                .find(|p| p.queue_state.load(Ordering::Relaxed) == EARLY)
        };
        let mut p = self.screen.pop_front();
        if p.is_none() && !screens_only {
            p = self
                .requested
                .pop_front()
                .or_else(|| unclaimed(&mut self.early));
            if p.is_none() && self.slow_now < slow_limit {
                p = unclaimed(&mut self.slow);
                if let Some(p) = &p {
                    p.was_slow.store(true, Ordering::Relaxed);
                    self.slow_now += 1;
                }
            }
        }
        let p = p?;
        p.queue_state.store(MAKING, Ordering::Relaxed);
        Some(p)
    }
}

static QUEUE: Mutex<Queue> = Mutex::new(Queue::new());
static AVAILABLE: Condvar = Condvar::new();

/// Start or promote work for a draw without waiting behind the entire early
/// list. Queue changes and worker claims happen under the same lock.
fn start(p: &Arc<Pending>, priority: u8) {
    if p.queue_state.load(Ordering::Relaxed) >= priority {
        return;
    }
    if !workers() {
        if p.queue_state.swap(MAKING, Ordering::Relaxed) == NOT_QUEUED {
            p.make();
        }
        return;
    }
    let mut queue = QUEUE.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(new) = queue.push(p, priority) {
        if new {
            PEAK.fetch_max(
                WAITING.fetch_add(1, Ordering::Relaxed) + 1,
                Ordering::Relaxed,
            );
        }
        // (One woken could be a worker that takes passes over the screen
        // alone: it would leave the pipeline to nobody.)
        AVAILABLE.notify_all();
    }
}

/// Workers that make passes over the screen alone, besides the others.
const SCREEN_WORKERS: usize = 2;

fn next(screens_only: bool) -> Arc<Pending> {
    let mut queue = QUEUE.lock().unwrap_or_else(|e| e.into_inner());
    loop {
        if let Some(p) = queue.pop(screens_only, slow_limit()) {
            return p;
        }
        queue = AVAILABLE.wait(queue).unwrap_or_else(|e| e.into_inner());
    }
}

/// How many workers make pipelines: `asked` (`VICTORY_PIPELINE_WORKERS`, 1 to
/// 64), else two thirds of the logical processors, 2 to 16. They run below the
/// title's own threads, and a cold cache queues hundreds at once.
fn worker_count(asked: Option<usize>, processors: usize) -> usize {
    worker_count_for(asked, processors, false)
}

fn worker_count_for(asked: Option<usize>, processors: usize, limited_ram: bool) -> usize {
    match asked {
        Some(n) => n.clamp(1, 64),
        None if limited_ram => (processors * 3 / 4).clamp(2, 8),
        None => (processors * 2 / 3).clamp(2, 16),
    }
}

/// Starts the workers ([`worker_count`]) on first use.
fn workers() -> bool {
    static RUNNING: OnceLock<bool> = OnceLock::new();
    *RUNNING.get_or_init(|| {
        let mut running = false;
        let workers = worker_count_for(
            std::env::var("VICTORY_PIPELINE_WORKERS")
                .ok()
                .and_then(|v| v.trim().parse().ok()),
            std::thread::available_parallelism().map_or(2, |n| n.get()),
            crate::residency::limited_host_ram(),
        );
        tracing::info!(workers, "pipeline workers");
        let screens = if screens_first() { SCREEN_WORKERS } else { 0 };
        for i in 0..workers + screens {
            if spawn_worker(i >= workers) {
                running = true;
            }
        }
        running
    })
}

/// Workers started over the run (their names).
static STARTED: AtomicU64 = AtomicU64::new(0);

/// Starts one worker: one for passes over the screen alone, or one of the
/// others (also in the place of one the compiler guard gave up, [`lost`]).
fn spawn_worker(screens_only: bool) -> bool {
    let i = STARTED.fetch_add(1, Ordering::Relaxed);
    let spawned = std::thread::Builder::new()
        .name(format!("victory-pipelines-{i}"))
        .spawn(move || {
            WORKER.set(Some(screens_only));
            // Below the title's own threads (loading, recording),
            // and the streaming one, which is below normal itself
            // (`VICTORY_PIPELINE_LOWEST=0`: level with it, as before).
            let lowest = !screens_only
                && std::env::var_os("VICTORY_PIPELINE_LOWEST").is_none_or(|v| v != "0");
            // SAFETY: a plain call on our own thread.
            unsafe {
                use windows::Win32::System::Threading::*;
                let priority = if lowest {
                    THREAD_PRIORITY_LOWEST
                } else {
                    THREAD_PRIORITY_BELOW_NORMAL
                };
                let _ = SetThreadPriority(GetCurrentThread(), priority);
            }
            loop {
                let p = next(screens_only);
                // (If the compiler crashes in here, with the guard on, this
                // thread never returns: `lost` does what follows for it.)
                p.make();
                if p.was_slow.load(Ordering::Relaxed) {
                    let mut queue = QUEUE.lock().unwrap_or_else(|e| e.into_inner());
                    queue.slow_now -= 1;
                    AVAILABLE.notify_all();
                }
                if WAITING.fetch_sub(1, Ordering::Relaxed) == 1 {
                    drained();
                } else {
                    super::library::save(false);
                }
            }
        });
    if let Err(e) = spawned {
        tracing::warn!(error = %e, "no pipeline worker");
        false
    } else {
        true
    }
}

/// The most pipelines waiting at once since the workers last ran out.
static PEAK: AtomicU64 = AtomicU64::new(0);

/// The workers ran out of work: logged after a batch of 10 or more, and
/// the cache saved (at most every 20 s).
fn drained() {
    use super::library::{EARLY, LOADED, MADE};
    if PEAK.swap(0, Ordering::Relaxed) >= 10 {
        tracing::info!(
            made = MADE.load(Ordering::Relaxed),
            loaded = LOADED.load(Ordering::Relaxed),
            started_early = EARLY.load(Ordering::Relaxed),
            waits_cut_at_compile = CUT_AT_COMPILE.load(Ordering::Relaxed),
            "host pipelines all made"
        );
    }
    super::library::save(false);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A late draw of an older frame cannot reopen the newer frame's budget
    /// (VIctory-NVIDIA #2414); unordered, it does, as before.
    #[test]
    fn a_late_draw_cannot_reopen_the_next_frames_wait_budget() {
        for budget in [Duration::from_millis(500), Duration::from_secs(10)] {
            for shared in [true, false] {
                let mut spent = (u64::MAX, Duration::ZERO);
                assert_eq!(reserve_wait(&mut spent, 11, budget, shared, true), budget);
                if !shared {
                    // The first draw's wait ended; shared waits are charged at once.
                    spent.1 += budget;
                }
                assert_eq!(
                    reserve_wait(&mut spent, 10, budget, shared, true),
                    Duration::ZERO
                );
                assert_eq!(spent, (11, budget));
                assert_eq!(
                    reserve_wait(&mut spent, 11, budget, shared, true),
                    Duration::ZERO
                );
                // Only a newer frame opens a fresh budget.
                assert_eq!(reserve_wait(&mut spent, 12, budget, shared, true), budget);
                // As before: an older frame resets it.
                let mut spent = (11, budget);
                assert_eq!(reserve_wait(&mut spent, 10, budget, shared, false), budget);
            }
        }
    }

    /// Who waits how long into a compile (VIctory-NVIDIA #2580): nobody is
    /// cut short unless asked; first-scene producers never.
    #[test]
    fn the_grace_follows_the_switch_and_the_kind_of_pipeline() {
        assert_eq!(wait_grace(true, false, true), None);
        assert_eq!(wait_grace(true, false, false), None);
        assert_eq!(wait_grace(false, true, true), None);
        assert_eq!(wait_grace(false, true, false), None);
        assert_eq!(wait_grace(false, false, true), Some(compile_grace()));
        assert_eq!(wait_grace(false, false, false), Some(Duration::ZERO));
    }

    /// A pass over the screen or a dispatch waits the grace into a compile,
    /// a draw nothing; once made, nothing is cut. A thread that builds
    /// nothing tells nobody.
    #[test]
    fn a_wait_ends_its_grace_into_the_compile() {
        compile_begins();
        let p = Arc::new(Pending::new(Vec::new(), None));
        let (begun, began) = std::sync::mpsc::channel::<()>();
        let (finish, finished) = std::sync::mpsc::channel::<()>();
        let builder = {
            let p = p.clone();
            std::thread::spawn(move || {
                {
                    let _building = Building::begin(&p);
                    compile_begins();
                    begun.send(()).unwrap();
                    finished.recv().unwrap();
                }
                let _ = p.made.set(None);
                BUILDING.with(std::cell::Cell::get).is_null()
            })
        };
        began.recv().unwrap();
        let at = Instant::now();
        assert!(wait_loop(
            &p,
            Duration::from_secs(5),
            Some(Duration::from_millis(50))
        ));
        assert!(
            at.elapsed() < Duration::from_secs(1),
            "the grace, not the compile"
        );
        assert!(compile_over(&p, Duration::ZERO));
        let at = Instant::now();
        assert!(wait_loop(&p, Duration::from_secs(5), Some(Duration::ZERO)));
        assert!(
            at.elapsed() < Duration::from_millis(200),
            "a draw does not wait"
        );
        finish.send(()).unwrap();
        assert!(builder.join().unwrap(), "the build's thread forgot it");
        assert!(!wait_loop(&p, Duration::from_secs(5), Some(Duration::ZERO)));
    }

    /// A draw already waiting is woken when the compile begins.
    #[test]
    fn a_waiting_draw_is_woken_when_the_compile_begins() {
        let p = Arc::new(Pending::new(Vec::new(), None));
        let waiter = {
            let p = p.clone();
            std::thread::spawn(move || {
                let at = Instant::now();
                let cut = wait_loop(&p, Duration::from_secs(20), Some(Duration::ZERO));
                (cut, at.elapsed())
            })
        };
        let at = Instant::now();
        while p.waiters.load(Ordering::SeqCst) == 0 && at.elapsed() < Duration::from_secs(5) {
            std::thread::yield_now();
        }
        assert_eq!(p.waiters.load(Ordering::SeqCst), 1);
        {
            let _building = Building::begin(&p);
            compile_begins();
        }
        let (cut, waited) = waiter.join().unwrap();
        assert!(cut);
        assert!(
            waited < Duration::from_secs(10),
            "woken by the compile ({waited:?})"
        );
        assert_eq!(p.waiters.load(Ordering::SeqCst), 0);
    }

    /// A refusal for want of memory is asked for again a few times, then
    /// stands; any other refusal, or a build that gave a pipeline, is
    /// recorded at once (VIctory-NVIDIA #2616).
    #[test]
    fn a_refusal_for_want_of_memory_is_asked_for_again_a_few_times() {
        assert!(retry_after_refusal(true, true, 0, 3));
        assert!(retry_after_refusal(true, true, 2, 3));
        assert!(!retry_after_refusal(true, true, 3, 3));
        assert!(!retry_after_refusal(true, true, 0, 0), "0: as before");
        assert!(!retry_after_refusal(true, false, 0, 3));
        assert!(!retry_after_refusal(false, true, 0, 3));
    }

    /// Put off, the pipeline is not recorded, not waited for, and queued
    /// again only after its pause.
    #[test]
    fn a_pipeline_refused_for_want_of_memory_is_put_off_not_refused() {
        let p = Arc::new(Pending::new(Vec::new(), None));
        p.queue_state.store(MAKING, Ordering::Relaxed);
        refused(windows::core::HRESULT(E_OUTOFMEMORY), || true);
        assert!(!p.settle(None));
        assert!(p.made.get().is_none());
        assert_eq!(p.queue_state.load(Ordering::Relaxed), NOT_QUEUED);
        assert!(p.retry_waits());
        let at = Instant::now();
        assert!(!wait_loop(&p, Duration::from_secs(5), None));
        assert!(at.elapsed() < Duration::from_millis(200), "not waited for");
        // Removed device, or another code: recorded for the run.
        refused(windows::core::HRESULT(E_OUTOFMEMORY), || false);
        refused(windows::core::HRESULT(0x8007_0057_u32 as i32), || true);
        assert!(p.settle(None));
        assert!(matches!(p.made.get(), Some(None)));
        assert!(!p.retry_waits());
    }

    #[test]
    fn the_compiler_guard_reads_its_list_of_bad_pipelines() {
        let keys = bad_keys_of(
            "# a comment\n0123abcd ended the compiler in a run: [..]\n\n  89ef  \n#4567\n",
        );
        assert_eq!(keys.len(), 2);
        assert!(keys.contains("0123abcd") && keys.contains("89ef"));
        // Only a worker's compile takes a slot.
        let p = Arc::new(Pending::new(Vec::new(), None));
        let c = Compile::begin(&p);
        assert_eq!(c.slot, usize::MAX);
    }

    #[test]
    fn worker_count_follows_the_processors_and_the_switch() {
        assert_eq!(worker_count(None, 1), 2);
        assert_eq!(worker_count(None, 24), 16);
        assert_eq!(worker_count(None, 64), 16);
        assert_eq!(worker_count(Some(0), 24), 1);
        assert_eq!(worker_count(Some(20), 24), 20);
        assert_eq!(worker_count_for(None, 8, true), 6);
        assert_eq!(worker_count_for(None, 16, true), 8);
        assert_eq!(worker_count_for(None, 24, true), 8);
        assert_eq!(worker_count_for(Some(12), 8, true), 12);
    }

    /// A first use queues the pipeline and, within the budget, gets the
    /// worker's answer (here: no host pipeline for no shaders).
    #[test]
    fn first_use_is_made_by_a_worker() {
        let p = Arc::new(Pending::new(Vec::new(), None));
        assert!(ready(&p).is_none());
        assert_ne!(p.queue_state.load(Ordering::Relaxed), NOT_QUEUED);
        let started = Instant::now();
        while p.made.get().is_none() && started.elapsed() < Duration::from_secs(10) {
            std::thread::yield_now();
        }
        assert!(matches!(p.made.get(), Some(None)));
    }

    /// A pipeline left out on purpose (a ray-tracing resolve without the structure builder)
    /// is never queued, so never made: it is counted as left out, and named so, not as
    /// "being made" (some 630 indirect dispatches a frame were, in every gameplay frame).
    #[test]
    fn pipelines_left_out_are_counted_and_never_queued() {
        let mut p = Pending::new(Vec::new(), None);
        p.left_out = Some("shades ray-tracing hits without BVH, left out");
        let p = Arc::new(p);
        let before = LEFT_OUT.load(Ordering::Relaxed);
        assert!(ready(&p).is_none());
        assert!(ready(&p).is_none());
        assert!(!now(&p));
        assert_eq!(p.queue_state.load(Ordering::Relaxed), NOT_QUEUED);
        assert!(p.made.get().is_none());
        assert!(LEFT_OUT.load(Ordering::Relaxed) >= before + 2);
        #[cfg(feature = "diagnostics")]
        assert_eq!(
            missing(&p).as_deref(),
            Some("left out on purpose: shades ray-tracing hits without BVH, left out")
        );
    }

    #[test]
    fn early_not_matches_a_key_or_a_shader_hash() {
        let list = ["aaaa".to_owned(), "1111".to_owned()];
        assert!(early_not("aaaa", ["2222"].into_iter(), &list));
        assert!(early_not("bbbb", ["2222", "1111"].into_iter(), &list));
        assert!(!early_not("bbbb", ["2222"].into_iter(), &list));
        assert!(!early_not("aaaa", ["1111"].into_iter(), &[]));
        assert!(early_not("cccc", ["3333"].into_iter(), &["all".to_owned()]));
        assert!(early_not_parse("0").is_empty());
        assert!(early_not_parse(" , ").is_empty());
        assert_eq!(
            early_not_parse("7b2c3c1db2298f44, x"),
            ["7b2c3c1db2298f44", "x"]
        );
    }

    /// The heads' blend-shape map is a first-scene producer: started when the
    /// title creates its pipeline, first in the workers' queue, and its dispatch
    /// waits with the passes over the screen's budget (klbf-lab de7b274).
    #[test]
    fn the_head_blend_shape_map_is_made_at_creation() {
        let shader = |hash: &str| {
            Arc::new(Shader {
                stage: "compute",
                hash: hash.to_owned(),
                container: Vec::new(),
                #[cfg(windows)]
                ambient: None,
                #[cfg(windows)]
                ambient_rv: None,
                #[cfg(windows)]
                blur: false,
                #[cfg(windows)]
                translated: OnceLock::new(),
            })
        };
        let head = Pending::new(vec![shader(HEAD_BLEND_SHAPE_MAP)], None);
        if head_map_early() {
            assert!(head.scene_input && head.screen);
        }
        assert!(scene_input_with(&[shader(HEAD_BLEND_SHAPE_MAP)], true));
        assert!(!scene_input_with(&[shader(HEAD_BLEND_SHAPE_MAP)], false));
        let other = Pending::new(vec![shader("0123456789abcdef")], None);
        assert!(!other.scene_input && !other.screen);
    }

    /// The RDNA 4 meshlet culls are left out on an RDNA 4 card by default,
    /// elsewhere only when asked (nazesaria/VIctory 3b80921).
    #[test]
    fn rdna4_culls_are_left_out_on_rdna4_unless_kept() {
        let rx9060xt = Some((0x1002, 0x7590));
        let rx7800xt = Some((0x1002, 0x747e));
        let nvidia = Some((0x10de, 0x7590));
        assert!(rdna4_cull_skip(None, rx9060xt));
        assert!(rdna4_cull_skip(None, Some((0x1002, 0x7550))));
        assert!(!rdna4_cull_skip(Some("0"), rx9060xt));
        assert!(!rdna4_cull_skip(None, rx7800xt));
        assert!(!rdna4_cull_skip(None, nvidia));
        assert!(!rdna4_cull_skip(None, None));
        assert!(rdna4_cull_skip(Some("1"), rx7800xt));
        assert!(rdna4_cull_skip(Some("1"), None));
    }

    /// The motion blur is left out only when asked (vilocity a0aa988).
    #[test]
    fn motion_blur_is_left_out_only_when_asked() {
        assert!(!motion_blur_off(None));
        assert!(!motion_blur_off(Some("0")));
        assert!(!motion_blur_off(Some("")));
        assert!(motion_blur_off(Some("1")));
        assert!(motion_blur_off(Some(" on ")));
        assert!(
            MOTION_BLUR
                .iter()
                .all(|h| h.len() == 16 && h.bytes().all(|b| b.is_ascii_hexdigit()))
        );
    }

    /// `VICTORY_COMPILE_TIMEBOX`: 60 s unless set, 0 or nonsense is off.
    #[test]
    fn the_compile_timebox_is_a_minute_unless_set() {
        assert_eq!(timebox_of(None), Some(Duration::from_secs(60)));
        assert_eq!(timebox_of(Some(" ")), Some(Duration::from_secs(60)));
        assert_eq!(timebox_of(Some("30")), Some(Duration::from_secs(30)));
        assert_eq!(timebox_of(Some("0")), None);
        assert_eq!(timebox_of(Some("soon")), None);
    }

    /// The early list is used only when asked for (cool_fox f7b7da39).
    #[test]
    fn the_early_list_is_used_only_when_asked_for() {
        use std::ffi::OsStr;
        assert!(!early_list_asked(None, None));
        assert!(!early_list_asked(Some(OsStr::new("0")), None));
        assert!(!early_list_asked(
            Some(OsStr::new("")),
            Some(OsStr::new("0"))
        ));
        assert!(early_list_asked(Some(OsStr::new("1")), None));
        assert!(early_list_asked(None, Some(OsStr::new("1"))));
    }

    #[test]
    fn pending_pipeline_is_recorded_for_the_next_launch() {
        let mut p = Pending::new(Vec::new(), None);
        p.key = "pending-pipeline-test".to_owned();
        // Simulate a worker that has taken the job but cannot finish it yet.
        p.queue_state.store(MAKING, Ordering::Relaxed);
        let p = Arc::new(p);

        assert!(!super::super::library::wanted_early(&p.key));
        assert!(ready(&p).is_none());
        assert!(p.made.get().is_none());
        assert!(super::super::library::wanted_early(&p.key));
    }

    #[test]
    fn draws_promote_early_pipelines_without_claiming_them_twice() {
        let earlier = Arc::new(Pending::new(Vec::new(), None));
        let promoted = Arc::new(Pending::new(Vec::new(), None));
        let requested = Arc::new(Pending::new(Vec::new(), None));
        let mut queue = Queue::new();

        assert_eq!(queue.push(&earlier, EARLY), Some(true));
        assert_eq!(queue.push(&promoted, EARLY), Some(true));
        assert_eq!(queue.push(&requested, REQUESTED), Some(true));
        assert_eq!(queue.push(&promoted, REQUESTED), Some(false));
        assert_eq!(queue.push(&promoted, REQUESTED), None);

        assert!(Arc::ptr_eq(&queue.pop(false, 1).unwrap(), &requested));
        assert!(Arc::ptr_eq(&queue.pop(false, 1).unwrap(), &promoted));
        assert_eq!(queue.push(&promoted, REQUESTED), None);
        assert!(Arc::ptr_eq(&queue.pop(false, 1).unwrap(), &earlier));
        assert!(queue.pop(false, 1).is_none());
    }

    #[test]
    fn pipelines_known_to_take_long_leave_workers_for_the_others() {
        let new = || Arc::new(Pending::new(Vec::new(), None));
        let (long, longer, asked, quick) = (new(), new(), new(), new());
        let mut queue = Queue::new();
        for p in [&long, &longer, &asked] {
            assert_eq!(queue.push_as(p, EARLY, true), Some(true));
        }
        assert_eq!(queue.push_as(&quick, EARLY, false), Some(true));
        // The quick one first, then one long one at a time; one a draw asks
        // for waits for nobody.
        assert!(Arc::ptr_eq(&queue.pop(false, 1).unwrap(), &quick));
        assert!(Arc::ptr_eq(&queue.pop(false, 1).unwrap(), &long));
        assert!(queue.pop(false, 1).is_none());
        assert_eq!(queue.push_as(&asked, REQUESTED, true), Some(false));
        assert!(Arc::ptr_eq(&queue.pop(false, 1).unwrap(), &asked));
        assert!(!asked.was_slow.load(Ordering::Relaxed));
        assert!(queue.pop(false, 1).is_none());
        queue.slow_now -= 1;
        assert!(Arc::ptr_eq(&queue.pop(false, 1).unwrap(), &longer));
        assert!(queue.pop(false, 1).is_none());
    }

    /// Passes over the screen go before all others, and workers of their own
    /// take nothing else.
    #[test]
    fn passes_over_the_screen_go_first() {
        let of = |screen| {
            let mut p = Pending::new(Vec::new(), None);
            p.screen = screen;
            Arc::new(p)
        };
        let (world, screen) = (of(false), of(true));
        let mut queue = Queue::new();
        assert_eq!(queue.push(&world, REQUESTED), Some(true));
        assert_eq!(queue.push(&screen, REQUESTED), Some(true));
        assert!(Arc::ptr_eq(&queue.pop(true, 1).unwrap(), &screen));
        assert!(queue.pop(true, 1).is_none());
        assert!(Arc::ptr_eq(&queue.pop(false, 1).unwrap(), &world));
    }
}
