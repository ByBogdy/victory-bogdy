//! Host pipelines are made by workers, from the start on: every pipeline
//! the list of an earlier run names ([`listed`], `super::created`) and
//! every one the title creates is queued at once, and the title is kept at
//! its menu until the queue is empty ([`holding_input`]), with the count
//! across the top of the picture ([`progress`]). Translating a shader and
//! the host driver's compile take from milliseconds to seconds each, and
//! the title draws with any of its 84,000 pipelines with no word before:
//! made at the first draw, each held the title's thread for its making
//! (one run: 1,050 first uses in 19 minutes of driving, 809 made by
//! title threads).
//!
//! A draw or dispatch whose pipeline is still not made (a first run has no
//! list, and the title creates its second batch 23 s before its world)
//! asks for it ahead of the queue and waits ([`ready`]).
//!
//! A graphics pipeline made before any draw asked for it is released as
//! soon as it is made ([`Pending::make`]): what its making leaves is its
//! cached blob on disk (`super::blobs`), compiled if the host had none or
//! refused the one it had, and the first draw with it makes it again from
//! that blob, in milliseconds, on the thread that asks ([`claim`]). Kept
//! alive, each of the 95,000 held its own cache of the driver's code and
//! its SPIR-V in the host's memory for the whole run (11.7 GB resident in
//! one run, the size of the blobs on disk), for the few thousand a
//! session draws with.
//!
//! A compute pipeline is kept from its making on, as the title holds its
//! own: it creates each of its few thousand before its world. They are the
//! slowest to make again from a blob, a thread that dispatches with one not
//! made makes it itself, and a dispatch dropped meanwhile loses what later
//! passes and frames read ([`Pending::lasting`]).

use std::collections::{BTreeSet, HashMap, VecDeque};
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::time::{Duration, Instant};

use super::Shader;
use super::host::{GraphicsState, HostPipeline};

/// What a host pipeline is made from, and the host pipeline once made.
pub(crate) struct Pending {
    shaders: Vec<Arc<Shader>>,
    pub(crate) graphics: Option<Box<GraphicsState>>,
    queue_state: AtomicU8,
    made: OnceLock<Option<HostPipeline>>,
    /// What identifies it across runs (shader containers and state).
    key: String,
    /// The frame a draw or dispatch first asked for it in ([`first_ask`]).
    asked: AtomicU64,
    /// It was made with nothing asking for it and released
    /// ([`Pending::make`]): the title's creation of it queues it no more
    /// ([`queue`]), the first draw or dispatch with it does.
    warmed: AtomicBool,
    /// Created by the title during its world's load (after the menu's hold,
    /// before the render phases): made and kept, since the world draws it
    /// within seconds ([`created`], `BOGDY_KEEP_WORLD_LOAD`).
    world: AtomicBool,
    /// Draws and dispatches dropped while it was being made: how many, the
    /// first and the last frame ([`note_dropped`]).
    #[cfg(feature = "diagnostics")]
    dropped: Mutex<Option<(u64, u64, u64)>>,
    /// A budgeted wait (`BOGDY_PIPELINE_WAIT_MS`) already dropped a draw or
    /// dispatch with this pipeline: the next ask waits as without the
    /// budget, so a one-time draw unknown to [`Pending::lasting`] is lost
    /// once per pipeline at most, not forever (larp fea84bb, #335).
    /// Frame of that drop (`u64::MAX`: none yet); with `BOGDY_PIPELINE_DROP_FRAME` a repeat ask in the
    /// same frame returns at once, no wait or inline claim (larp #1642).
    dropped_once: AtomicU64,
    /// Its making left the library (no usable blob) for the driver's
    /// compile ([`driver_compile_begins`], [`compile_grace`]).
    compiling: AtomicBool,
    /// When (`crate::host::now_ms`) a draw with it was first skipped while
    /// a worker made it ([`skips_new`]); `u64::MAX` before that.
    skipped_since: AtomicU64,
    /// New to the cache, its draws were not skipped because a program of it
    /// can store ([`may_skip`]); said once ([`note_kept_for_stores`]).
    kept_for_stores: AtomicBool,
    /// The quad mask variant of this one's pipeline ([`Pending::quad_of`]),
    /// made with its graphics state.
    base: Option<Arc<Pending>>,
}

// SAFETY: D3D12 objects are free-threaded; the graphics state (whose input
// elements point into its own names) is only read after creation.
unsafe impl Send for Pending {}
// SAFETY: as above.
unsafe impl Sync for Pending {}

impl Pending {
    pub(crate) fn new(shaders: Vec<Arc<Shader>>, graphics: Option<Box<GraphicsState>>) -> Pending {
        let key = key_of(shaders.iter().map(|s| (s.stage, s.hash.as_str())), graphics.as_deref());
        Pending {
            shaders,
            graphics,
            queue_state: AtomicU8::new(NOT_QUEUED),
            made: OnceLock::new(),
            key,
            asked: AtomicU64::new(u64::MAX),
            warmed: AtomicBool::new(false),
            world: AtomicBool::new(false),
            #[cfg(feature = "diagnostics")]
            dropped: Mutex::new(None),
            dropped_once: AtomicU64::new(u64::MAX),
            compiling: AtomicBool::new(false),
            skipped_since: AtomicU64::new(u64::MAX),
            kept_for_stores: AtomicBool::new(false),
            base: None,
        }
    }

    /// What the quad mask variant of `base`'s host pipeline is made from
    /// (`super::quad_pipeline`): the same shaders and graphics state, and a key
    /// of its own.
    pub(crate) fn quad_of(base: &Arc<Pending>) -> Pending {
        Pending {
            shaders: base.shaders.clone(),
            graphics: None,
            queue_state: AtomicU8::new(NOT_QUEUED),
            made: OnceLock::new(),
            key: quad_key(&base.key),
            asked: AtomicU64::new(u64::MAX),
            warmed: AtomicBool::new(false),
            world: AtomicBool::new(false),
            #[cfg(feature = "diagnostics")]
            dropped: Mutex::new(None),
            dropped_once: AtomicU64::new(u64::MAX),
            compiling: AtomicBool::new(false),
            skipped_since: AtomicU64::new(u64::MAX),
            kept_for_stores: AtomicBool::new(false),
            base: Some(base.clone()),
        }
    }

    /// What the host driver compiles for it, one key per shader ([`Queue::pop_for`], larp #4434): the shared
    /// container (never freed), and the low bit for a quad mask variant's pixel stage, a program of its own.
    fn stage_keys(&self) -> impl Iterator<Item = usize> + '_ {
        let quad = self.base.is_some();
        self.shaders.iter().map(move |s| Arc::as_ptr(s) as usize | usize::from(quad && s.stage == "pixel"))
    }

    /// What identifies it across runs ([`key_of`]).
    pub(crate) fn key(&self) -> &str {
        &self.key
    }

    /// Makes the host pipeline, and keeps it if it is a compute pipeline,
    /// if a draw has asked for it or if it cannot be made (which is kept
    /// as the answer); a graphics pipeline nothing has asked for is
    /// released, its blob on disk, and stands as not queued again. That
    /// choice is made under the queue's lock, where a first ask queues it
    /// ([`start`]): an ask before the choice is seen by it, and one after
    /// finds the pipeline not queued.
    fn make(&self) {
        if self.made.get().is_some() {
            return;
        }
        if let Some(why) = left_out(&self.shaders) {
            tracing::info!(pipeline = %self.key, reason = why, "pipeline: left out");
            let _ = self.made.set(None);
            let (lock, done) = &DONE;
            let _held = lock.lock().unwrap_or_else(|e| e.into_inner());
            done.notify_all();
            return;
        }
        // The driver's compile, if it comes to one, is told to waiters
        // ([`driver_compile_begins`]) while this thread makes `self`.
        let _making = MakingNow::set(self);
        self.compiling.store(false, Ordering::Relaxed);
        // VIctory Bogdy: which pipelines are slow, and where (translation or the driver).
        let began = Instant::now();
        for s in &self.shaders {
            let _ = s.translated();
        }
        let translating = began.elapsed();
        super::blobs::pipeline_key(&self.key);
        let host = || match &self.base {
            None => HostPipeline::new(&self.shaders, self.graphics.as_deref(), false),
            Some(base) => {
                let made = HostPipeline::new(&self.shaders, base.graphics.as_deref(), true);
                if let Some(p) = &made {
                    tracing::debug!(shaders = ?self.shaders, pixel_stage_added = p.quad_stage, "quad mask variant: made");
                    #[cfg(feature = "diagnostics")]
                    crate::draw::quad_variant_made(p.quad_stage);
                }
                made
            }
        };
        // A graphics pipeline nothing has asked for is made only for its
        // blob (released below), so not at all when its blob is there
        // already (`super::blobs::unless_on_disk`): at a start after the
        // first, the listed ones were all read and created from their blobs
        // and released again, 102,687 in 43 to 47 s of the menu's hold
        // (two runs: 17 GB of blobs read). A draw asking for it
        // since makes it now; one asking later finds it released.
        // One the title created during its world's load
        // (`BOGDY_KEEP_WORLD_LOAD`) is made and kept below, as if a draw had
        // asked for it.
        let world = self.world.load(Ordering::Relaxed);
        // V1.4 kept every quad mask variant once made (larp d241fd1, here
        // `BOGDY_KEEP_QUAD=all`): released and made again at its first draw,
        // it left that draw whole meanwhile (dithered clouds flickering). But
        // the prewarm queues some 16,500 of them, and kept they held 1.2 to
        // 1.5 GB of the card (menu 1.7-2.0 GB in V1.3, 2.9-3.4 GB in V1.4).
        // V1.5 (default): a prewarmed one is made for its blob only, as in
        // V1.3; a draw keeps the ones it asks for, and its first ask waits a
        // little for a worker to make it from that blob ([`quad_hold_budget`]).
        let keep_quad = self.base.is_some() && keep_quad_mode() == KeepQuad::All;
        let warming = !self.computes() && !world && !keep_quad && self.asked.load(Ordering::Relaxed) == u64::MAX;
        // Named in the log every 5 s once past 10 s (v1.0.1: quad variants
        // with pixel 134379ec4e54d218 took 129 s in the driver, unnamed).
        let named = format!("{:?}", self.shaders);
        let flight = super::translation_started("pipeline-create", &named);
        let (mut made, passed) = super::blobs::unless_on_disk(warming, host);
        super::translation_finished(flight, "pipeline-create", &named, made.is_some());
        if passed {
            let released = {
                let _queue = QUEUE.lock().unwrap_or_else(|e| e.into_inner());
                let asked = self.asked.load(Ordering::Relaxed) != u64::MAX;
                if !asked {
                    self.warmed.store(true, Ordering::Relaxed);
                    self.queue_state.store(NOT_QUEUED, Ordering::Relaxed);
                }
                !asked
            };
            if released {
                let (lock, done) = &DONE;
                let _held = lock.lock().unwrap_or_else(|e| e.into_inner());
                done.notify_all();
                return;
            }
            made = host();
        }
        let total = began.elapsed();
        if total >= Duration::from_secs(2) {
            tracing::info!(
                total_ms = total.as_millis() as u64,
                translate_ms = translating.as_millis() as u64,
                create_ms = (total - translating).as_millis() as u64,
                quad_variant = self.base.is_some(),
                shaders = ?self.shaders,
                "pipeline: slow to make"
            );
        }
        let compute = made.is_some() && self.computes();
        let kept_world = made.is_some() && !compute && world;
        if kept_world {
            WORLD_LOAD_KEPT.fetch_add(1, Ordering::Relaxed);
        }
        let keep = made.is_none() || compute || kept_world || keep_quad || {
            let _queue = QUEUE.lock().unwrap_or_else(|e| e.into_inner());
            let asked = self.asked.load(Ordering::Relaxed) != u64::MAX;
            if !asked {
                self.warmed.store(true, Ordering::Relaxed);
                self.queue_state.store(NOT_QUEUED, Ordering::Relaxed);
            }
            asked
        };
        if keep {
            let kept = if compute { &KEPT_COMPUTE } else { &KEPT_FOR_DRAWS };
            kept.fetch_add(u64::from(made.is_some()), Ordering::Relaxed);
            if self.base.is_some() {
                KEPT_QUAD.fetch_add(u64::from(made.is_some()), Ordering::Relaxed);
            }
            let _ = self.made.set(made);
        } else {
            RELEASED.fetch_add(1, Ordering::Relaxed);
            drop(made);
        }
        {
            let (lock, done) = &DONE;
            let _held = lock.lock().unwrap_or_else(|e| e.into_inner());
            done.notify_all();
        }
        note_made_after_skips(self);
        #[cfg(feature = "diagnostics")]
        if let Some((count, first, last)) = self.dropped.lock().unwrap_or_else(|e| e.into_inner()).take() {
            tracing::debug!(
                count,
                first,
                last,
                shaders = %self.named(),
                "pipeline: made after draws or dispatches with it were dropped while it was being made"
            );
        }
    }

    /// Whether it is a compute pipeline.
    fn computes(&self) -> bool {
        matches!(self.shaders.as_slice(), [only] if only.stage == "compute")
    }

    /// Whether what a draw or dispatch with it would have written can be
    /// lost for good when it is dropped ([`wait_lasting`]): a dispatch's
    /// results are read by later passes and frames, and the title's
    /// decoration bake draws its characters' skin once, while it loads.
    fn lasting(&self) -> bool {
        self.computes()
            || self.shaders.iter().any(|s| crate::draw::BAKE_PIXEL_SHADERS.contains(&s.hash.as_str()))
    }

    /// Its shaders with the title's names for them, from their containers
    /// (diagnostics).
    #[cfg(feature = "diagnostics")]
    fn named(&self) -> String {
        let named: Vec<String> = self
            .shaders
            .iter()
            .map(|s| format!("{} {} {}", s.stage, s.hash, entry_name(&s.container).unwrap_or("?")))
            .collect();
        named.join(", ")
    }
}

/// What identifies a title pipeline across runs: its shaders, by stage and
/// container hash, and all its graphics state holds.
pub(crate) fn key_of<'a>(shaders: impl Iterator<Item = (&'a str, &'a str)>, graphics: Option<&GraphicsState>) -> String {
    let mut key = blake3::Hasher::new();
    for (stage, hash) in shaders {
        key.update(stage.as_bytes());
        key.update(hash.as_bytes());
    }
    key.update(graphics.map(GraphicsState::describe).unwrap_or_default().as_bytes());
    key.finalize().to_hex()[..32].to_owned()
}

/// The title's name of a shader (`PS_<name>_<hash>_Wrapped`), as its
/// container holds it (diagnostics).
#[cfg(feature = "diagnostics")]
fn entry_name(container: &[u8]) -> Option<&str> {
    const END: &[u8] = b"_Wrapped";
    let end = container.windows(END.len()).position(|w| w == END)? + END.len();
    let start = container[..end]
        .iter()
        .rposition(|b| !(b.is_ascii_alphanumeric() || *b == b'_'))
        .map_or(0, |i| i + 1);
    std::str::from_utf8(&container[start..end]).ok()
}

/// A draw or dispatch with `p` was dropped while it was being made
/// (diagnostics): its first such drop is said at once, with the shaders'
/// names; how many there were, and in which frames, when it is made. (The
/// frame lines' counts of drops by reason cover one second in five.)
#[cfg(feature = "diagnostics")]
pub(crate) fn note_dropped(p: &Pending) {
    let frame = crate::frame::current();
    let mut dropped = p.dropped.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((count, _, last)) = dropped.as_mut() {
        *count += 1;
        *last = frame;
        return;
    }
    *dropped = Some((1, frame, frame));
    drop(dropped);
    tracing::debug!(
        frame,
        lasting = p.lasting(),
        shaders = %p.named(),
        "pipeline: a draw or dispatch dropped while it is being made (the first with this pipeline)"
    );
}

/// Why a pipeline has no host pipeline (diagnostics): its shaders that do
/// not translate, else "refused" or "being made"; `None` if it has one.
#[cfg(feature = "diagnostics")]
pub(crate) fn missing(p: &Pending) -> Option<String> {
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

/// Graphics pipelines kept for the draws that asked for them, compute
/// pipelines (all kept), and the graphics pipelines released as soon as
/// made because nothing had asked ([`Pending::make`]).
static KEPT_FOR_DRAWS: AtomicU64 = AtomicU64::new(0);
static KEPT_COMPUTE: AtomicU64 = AtomicU64::new(0);
static RELEASED: AtomicU64 = AtomicU64::new(0);
/// Of [`KEPT_FOR_DRAWS`], the quad mask variants.
static KEPT_QUAD: AtomicU64 = AtomicU64::new(0);

/// Host pipelines live now (made and kept: none is let go once kept): all,
/// compute, quad mask variants; and those released as soon as made.
pub(crate) fn live_counts() -> [u64; 4] {
    let compute = KEPT_COMPUTE.load(Ordering::Relaxed);
    [
        KEPT_FOR_DRAWS.load(Ordering::Relaxed) + compute,
        compute,
        KEPT_QUAD.load(Ordering::Relaxed),
        RELEASED.load(Ordering::Relaxed),
    ]
}

/// Signalled whenever a worker has made a pipeline.
static DONE: (Mutex<()>, Condvar) = (Mutex::new(()), Condvar::new());

/// Waiting allowed per title frame, over all threads.
const WAIT_BUDGET: Duration = Duration::from_millis(500);

/// Pipelines queued and not made yet.
static WAITING: AtomicU64 = AtomicU64::new(0);

/// Pipelines queued and not made yet (for the frame line).
pub(crate) fn waiting() -> u64 {
    WAITING.load(Ordering::Relaxed)
}

thread_local! {
    /// The pipeline this thread is making ([`Pending::make`]), as an address
    /// ([`MakingNow`]); 0: none.
    static MAKING_NOW: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Sets [`MAKING_NOW`] for the life of a [`Pending::make`] call, and puts
/// back what was there before.
struct MakingNow(usize);

impl MakingNow {
    fn set(p: &Pending) -> MakingNow {
        MakingNow(MAKING_NOW.replace(std::ptr::from_ref(p) as usize))
    }
}

impl Drop for MakingNow {
    fn drop(&mut self) {
        MAKING_NOW.set(self.0);
    }
}

/// The pipeline this thread makes found no blob the host takes and goes to
/// the driver's compile (`super::blobs`): marked, and waiters told
/// ([`compile_grace`]). Nothing when this thread makes no pipeline.
pub(crate) fn driver_compile_begins() {
    let at = MAKING_NOW.get();
    if at == 0 {
        return;
    }
    // SAFETY: set by [`MakingNow::set`] from a `&Pending` that outlives the
    // guard, which clears it before that borrow ends.
    let p = unsafe { &*(at as *const Pending) };
    p.compiling.store(true, Ordering::Relaxed);
    if compile_grace().is_some() || compile_drop_on() {
        let (lock, done) = &DONE;
        let _held = lock.lock().unwrap_or_else(|e| e.into_inner());
        done.notify_all();
    }
}

/// VIctory Bogdy v1.4 (opt-in), idea from KyleS98/VIctory-Neo 7071795a
/// (GPL-3.0): `BOGDY_COMPILE_GRACE_MS=<ms>` (Neo uses 50) — a draw that
/// waits for a worker to make its graphics pipeline stops waiting `<ms>`
/// after the making left the library for the driver's compile (hundreds of
/// ms to seconds) and is dropped meanwhile, as a budgeted wait drops it.
/// Never for pipelines whose loss lasts ([`Pending::lasting`]: compute,
/// the decoration bake) nor quad mask variants (drawn with their base).
/// Off by default here: our cold runs showed graphics draws the title
/// carries across frames (sky, light caches) staying wrong when dropped
/// (see [`waits_for_all`]).
fn compile_grace() -> Option<Duration> {
    static GRACE: OnceLock<Option<Duration>> = OnceLock::new();
    *GRACE.get_or_init(|| {
        let grace = parse_wait_budget(bogdy_core::switches::var("BOGDY_COMPILE_GRACE_MS").as_deref());
        if let Some(g) = grace {
            tracing::info!(
                ms = g.as_millis() as u64,
                "pipelines (BOGDY_COMPILE_GRACE_MS): draws stop waiting this long after a driver compile begins"
            );
        }
        grace
    })
}

/// The grace a wait for `p` gets once its driver compile began, if any.
fn grace_for(p: &Pending) -> Option<Duration> {
    compile_grace().filter(|_| p.base.is_none() && !p.lasting())
}

/// VIctory Bogdy v1.4 (default on), from readmet3xt-lab/foxhound ef0b06b6
/// (GPL-3.0): a pipeline a draw or dispatch waits for and no worker has
/// taken moves to the front of the workers' queue ([`bump`]).
/// `BOGDY_PIPELINE_BUMP=0`: it keeps its place among the asked-for ones.
fn bump_on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| bogdy_core::switches::var("BOGDY_PIPELINE_BUMP").is_some_and(|v| v.trim() == "1"))
}

/// VIctory Bogdy v1.4 (default on within `BOGDY_PIPELINE_WAIT_MS`), from
/// foxhound aa50ac36 via Neo b28b1d88 (GPL-3.0): a budgeted wait is not
/// spent on a pipeline no worker has taken while every worker is busy (it
/// would only run the budget out). `BOGDY_PIPELINE_WAIT_FREE=0` waits anyway.
fn wait_free_on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| bogdy_core::switches::var("BOGDY_PIPELINE_WAIT_FREE").is_none_or(|v| v.trim() != "0"))
}

/// Whether `p` waits in the queue with every worker busy.
fn no_worker_free_for(p: &Pending) -> bool {
    let state = p.queue_state.load(Ordering::Relaxed);
    let workers = WORKERS.load(Ordering::Relaxed);
    (state == QUEUED || state == REQUESTED) && workers > 0 && BUSY.load(Ordering::Relaxed) >= workers
}

/// Whether a wait for `p` ends now: its driver compile began at least the
/// grace ago (`seen`: when this waiter first saw it begin).
fn grace_over(p: &Pending, grace: Option<Duration>, seen: &mut Option<Instant>) -> bool {
    let Some(grace) = grace else { return false };
    if !p.compiling.load(Ordering::Relaxed) {
        return false;
    }
    seen.get_or_insert_with(Instant::now).elapsed() >= grace
}

/// The host pipeline if it is made (or is made within the frame's budget);
/// queues it on first use.
pub(crate) fn ready(p: &Arc<Pending>) -> Option<&HostPipeline> {
    let frame = crate::frame::current();
    if p.asked.load(Ordering::Relaxed) == u64::MAX
        && p.asked.compare_exchange(u64::MAX, frame, Ordering::Relaxed, Ordering::Relaxed).is_ok()
        && let Some(base) = &p.base
    {
        // The next start makes the variant with its pipeline ([`listed`]).
        super::created::note_quad(&base.key);
    }
    if p.made.get().is_none() {
        start(p, REQUESTED);
        if skips_wait(p.base.is_some(), quad_waits()) {
            // A quad mask variant being made: the draw runs with the base
            // pipeline meanwhile (drawn whole, as when the variant cannot
            // be made), and with the variant once a worker has made it
            // (v1.0.1: two variants took 129 s in the driver on the
            // loading screen). Its blob is kept as any other's.
            quad_hold(p, frame);
            if p.made.get().is_none() {
                crate::v12::QUAD_WHOLE.fetch_add(1, Ordering::Relaxed);
            }
            return p.made.get()?.as_ref();
        }
        if skips_new(p) {
            // `BOGDY_PIPELINE_SKIP_NEW_MS`: new to the cache, a worker makes
            // it (asked ahead of the queue by `start` above); this draw waits
            // a little for the driver's own cache, and on a first compile is
            // skipped, not held for it.
            wait_skip_new(p, frame);
            if p.made.get().is_none() {
                note_skipped(p);
            }
            return p.made.get()?.as_ref();
        }
        if drop_frame_on() && same_frame_repeat(p.dropped_once.load(Ordering::Relaxed), frame) {
            // larp #1642: dropped this frame already; no second wait or inline claim in it.
            return None;
        }
        if compile_drop_on() && !p.lasting() {
            // (quad variants returned above)
            wait_drop(p, frame);
        } else if !p.lasting()
            && p.dropped_once.load(Ordering::Relaxed) == u64::MAX
            && let Some(budget) = pipeline_wait_budget()
        {
            wait_budgeted(p, frame, budget);
            if p.made.get().is_none() {
                // Lost a draw to the budget once: the next ask waits in full.
                p.dropped_once.store(frame, Ordering::Relaxed);
            }
        } else if waits_for_all() {
            // `BOGDY_ASYNC_PIPELINES=1`: once the world is loaded, a draw
            // goes on without a graphics pipeline still being made (compute
            // and skin-bake work, `lasting()`, is always waited for).
            if !should_skip_wait_in_play(p.lasting(), world_loaded(), async_pipelines_opt_in()) {
                wait_for(p, frame);
            }
        } else {
            wait(p, frame);
            if p.made.get().is_none() && p.lasting() && p.asked.load(Ordering::Relaxed) == frame {
                wait_lasting(p, frame);
            }
        }
    }
    p.made.get()?.as_ref()
}

/// Whether a draw asking for a pipeline that is being made goes on without
/// it: only for a quad mask variant (it has a base to draw with), and not
/// with `BOGDY_QUAD_WAIT=1`. Compute and base pipelines are always waited for.
fn skips_wait(quad_variant: bool, quad_wait: bool) -> bool {
    quad_variant && !quad_wait
}

/// What becomes of a quad mask variant made with nothing asking for it
/// (`BOGDY_KEEP_QUAD`, [`Pending::make`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum KeepQuad {
    /// `0`: released once made, its first draw drawn whole until a worker
    /// makes it again (V1.3).
    Off,
    /// Default (unset, `1`): released once made, as V1.3; kept from a draw's
    /// first ask on, which waits up to [`DRAWN_QUAD_HOLD`] a frame (unless
    /// `BOGDY_QUAD_HOLD` says otherwise) for a worker to make it from its blob.
    Drawn,
    /// `all` (or `2`): every one made is kept for the run (V1.4; +1.2-1.5 GB
    /// of the card with the prewarm's 16,500).
    All,
}

impl KeepQuad {
    pub(super) fn name(self) -> &'static str {
        match self {
            KeepQuad::Off => "off",
            KeepQuad::Drawn => "drawn",
            KeepQuad::All => "all",
        }
    }
}

fn parse_keep_quad(raw: Option<&str>) -> KeepQuad {
    match raw.map(str::trim) {
        Some("0" | "off") => KeepQuad::Off,
        Some("all" | "2") => KeepQuad::All,
        _ => KeepQuad::Drawn,
    }
}

pub(super) fn keep_quad_mode() -> KeepQuad {
    static MODE: OnceLock<KeepQuad> = OnceLock::new();
    *MODE.get_or_init(|| {
        let mode = parse_keep_quad(std::env::var("BOGDY_KEEP_QUAD").ok().as_deref());
        tracing::info!(
            mode = mode.name(),
            "pipelines: quad mask variants kept: {} (BOGDY_KEEP_QUAD=0 V1.3, unset drawn, all V1.4)",
            match mode {
                KeepQuad::Off => "those a draw asked for",
                KeepQuad::Drawn => "those a draw asked for, a first ask held briefly for its making",
                KeepQuad::All => "every one made",
            }
        );
        mode
    })
}

/// The hold of a first ask for a quad mask variant with
/// [`KeepQuad::Drawn`] and no `BOGDY_QUAD_HOLD`, per title frame
/// ([`quad_hold_budget`]): a worker makes one from its blob in a few ms.
const DRAWN_QUAD_HOLD: Duration = Duration::from_millis(4);

/// The hold budget from `BOGDY_QUAD_HOLD` (`raw`) and the keep mode: a set
/// value wins (`0`: none); unset, [`DRAWN_QUAD_HOLD`] with
/// [`KeepQuad::Drawn`], else none.
fn hold_budget_for(raw: Option<&str>, mode: KeepQuad) -> Option<Duration> {
    match raw {
        None if mode == KeepQuad::Drawn => Some(DRAWN_QUAD_HOLD),
        raw => parse_wait_budget(raw),
    }
}

fn parse_quad_wait(raw: Option<&str>) -> bool {
    raw.is_some_and(|v| v.trim() == "1")
}

/// `BOGDY_QUAD_WAIT=1`: draws wait for quad mask variants being made, as
/// up to v1.0.0. Default: they draw with the base pipeline meanwhile.
pub(super) fn quad_waits() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        let on = parse_quad_wait(std::env::var("BOGDY_QUAD_WAIT").ok().as_deref());
        tracing::info!(
            wait = on,
            "pipelines: quad mask variants being made are {} (BOGDY_QUAD_WAIT=1 waits)",
            if on { "waited for" } else { "drawn with the base pipeline meanwhile" }
        );
        on
    })
}

/// `BOGDY_QUAD_HOLD=<ms>` (VIctory v1.0.2; unset: 4 ms with the V1.5 default
/// `BOGDY_KEEP_QUAD`, else off; `0` = off): a draw that asks
/// for a quad mask variant still being made waits up to this many
/// milliseconds per title frame (one budget for all threads, workers only:
/// never makes it on the title thread) for a worker to finish it, so the
/// dithered fade-in is drawn with its variant and not whole (a visible pop),
/// but only in the first [`QUAD_HOLD_FRAMES`] frames after the variant was
/// first asked for: a variant that takes seconds in the driver costs at most
/// that many frames of the budget, then draws go whole as before.
pub(super) fn quad_hold_budget() -> Option<Duration> {
    static BUDGET: OnceLock<Option<Duration>> = OnceLock::new();
    *BUDGET.get_or_init(|| {
        let budget = hold_budget_for(std::env::var("BOGDY_QUAD_HOLD").ok().as_deref(), keep_quad_mode());
        if let Some(d) = budget {
            tracing::info!(
                ms = d.as_millis() as u64,
                frames = QUAD_HOLD_FRAMES,
                "pipelines (BOGDY_QUAD_HOLD): draws wait briefly for a quad mask variant being made instead of drawing whole"
            );
        }
        budget
    })
}

/// Frames after its first ask in which a quad mask variant is waited for
/// ([`quad_hold_budget`]).
const QUAD_HOLD_FRAMES: u64 = 4;

/// Whether a variant first asked for in frame `asked` is still within its
/// hold window in frame `frame`.
fn in_hold_window(asked: u64, frame: u64) -> bool {
    asked != u64::MAX && frame.saturating_sub(asked) < QUAD_HOLD_FRAMES
}

/// Holds the calling draw for the variant `p` ([`quad_hold_budget`]).
fn quad_hold(p: &Pending, frame: u64) {
    let Some(budget) = quad_hold_budget() else { return };
    if !in_hold_window(p.asked.load(Ordering::Relaxed), frame) {
        return;
    }
    let _zone = bogdy_tracy::zone!("pipeline: quad variant hold");
    static SPENT: Mutex<(u64, Duration)> = Mutex::new((u64::MAX, Duration::ZERO));
    run_with_frame_budget(&SPENT, budget, frame, |left| until_made(p, left));
}

/// Quad mask variants queued and not made yet (part of [`WAITING`]).
static QUAD_WAITING: AtomicU64 = AtomicU64::new(0);

fn parse_wait_budget(raw: Option<&str>) -> Option<Duration> {
    let ms = raw?.trim().parse::<u64>().ok()?;
    (ms > 0).then(|| Duration::from_millis(ms))
}

/// `BOGDY_PIPELINE_SKIP_NEW_MS=<ms>` (opt-in; unset or 0 = V1.8; upstream
/// pull request 5350): in play (the title's render phases built), a draw
/// whose graphics pipeline is new to the cache is skipped while a worker
/// makes it, for up to `<ms>` from its first skip, and waits as before
/// after that. New to the cache: not made for its blob in this run
/// ([`Pending::warmed`]), so its making is likely the driver's full compile
/// (0.1 to 0.7 s on the drawing thread). Lasting pipelines (dispatches,
/// bakes) and those whose programs can store anything besides their
/// targets' pixels ([`may_skip`]) always wait. Each frame first waits up to
/// [`SKIP_NEW_WAIT`] in all for such pipelines, so one the driver has in
/// its own cache still draws. A skipped draw is an object missing for the
/// length of its first compile.
fn skip_new_for() -> Option<Duration> {
    static FOR: OnceLock<Option<Duration>> = OnceLock::new();
    *FOR.get_or_init(|| {
        let limit = parse_wait_budget(std::env::var("BOGDY_PIPELINE_SKIP_NEW_MS").ok().as_deref());
        if let Some(d) = limit {
            tracing::info!(
                limit_ms = d.as_millis() as u64,
                "pipelines: in play, draws with a pipeline new to the cache are skipped while a worker makes it \
                 (BOGDY_PIPELINE_SKIP_NEW_MS)"
            );
            crate::v12::note("PIPELINE_SKIP_NEW_MS", d.as_millis().to_string());
        }
        limit
    })
}

/// What a frame's draws with new pipelines wait, in all, for workers before
/// they are skipped ([`skips_new`]).
const SKIP_NEW_WAIT: Duration = Duration::from_millis(4);

/// Waits up to [`SKIP_NEW_WAIT`] per title frame (all threads) for a worker
/// to finish `p`: a budget of its own.
fn wait_skip_new(p: &Pending, frame: u64) {
    static SPENT: Mutex<(u64, Duration)> = Mutex::new((u64::MAX, Duration::ZERO));
    run_with_frame_budget(&SPENT, SKIP_NEW_WAIT, frame, |left| {
        until_made(p, left);
    });
}

/// Whether skipping a draw is allowed `now_ms` when its pipeline's first
/// skip was `first_ms` (`u64::MAX`: none yet) and skips may last `limit_ms`.
fn skip_window_open(first_ms: u64, now_ms: u64, limit_ms: u64) -> bool {
    first_ms == u64::MAX || now_ms.saturating_sub(first_ms) < limit_ms
}

/// Whether this draw with `p`, not made yet, may be skipped
/// ([`skip_new_for`]) after its short wait.
fn skips_new(p: &Pending) -> bool {
    let Some(limit) = skip_new_for() else { return false };
    if p.base.is_some() || holding_input() || !workers() || !PHASES_DONE.load(Ordering::Relaxed) {
        return false;
    }
    if !may_skip(p) {
        if !p.lasting() && !p.warmed.load(Ordering::Relaxed) && p.shaders.iter().any(|s| s.stores_anything()) {
            note_kept_for_stores(p);
        }
        return false;
    }
    let first = p.skipped_since.load(Ordering::Relaxed);
    skip_window_open(first, crate::host::now_ms(), limit.as_millis() as u64)
}

/// Whether a draw with `p` may be skipped at all while it is made: new to
/// the cache (not [`Pending::warmed`]), not [`Pending::lasting`], and no
/// program of it can store anything ([`Shader::stores_anything`]), so a
/// skipped draw leaves out only its pixels in its targets.
fn may_skip(p: &Pending) -> bool {
    !p.lasting() && !p.warmed.load(Ordering::Relaxed) && !p.shaders.iter().any(|s| s.stores_anything())
}

/// New pipelines whose draws waited, not skipped, because a program of them can store.
static KEPT_FOR_STORES: AtomicU64 = AtomicU64::new(0);

fn note_kept_for_stores(p: &Pending) {
    if p.kept_for_stores.swap(true, Ordering::Relaxed) {
        return;
    }
    let nth = KEPT_FOR_STORES.fetch_add(1, Ordering::Relaxed) + 1;
    if nth <= 16 || nth.is_power_of_two() {
        tracing::info!(shaders = ?p.shaders, nth, "pipeline: draws with a new pipeline wait for it, not skipped: a program of it can store");
    }
}

/// A draw with `p` is skipped: the first one starts its window.
fn note_skipped(p: &Pending) {
    let now = crate::host::now_ms();
    if p.skipped_since.compare_exchange(u64::MAX, now, Ordering::Relaxed, Ordering::Relaxed).is_ok() {
        SKIPPED_NEW.fetch_add(1, Ordering::Relaxed);
    }
}

/// New pipelines whose draws were skipped while a worker made them, and those made since.
static SKIPPED_NEW: AtomicU64 = AtomicU64::new(0);
static SKIPPED_NEW_MADE: AtomicU64 = AtomicU64::new(0);

/// Says (first 16, then at powers of two) how long draws with a new
/// pipeline were skipped before a worker made it.
fn note_made_after_skips(p: &Pending) {
    let first = p.skipped_since.load(Ordering::Relaxed);
    if first == u64::MAX {
        return;
    }
    let nth = SKIPPED_NEW_MADE.fetch_add(1, Ordering::Relaxed) + 1;
    if nth <= 16 || nth.is_power_of_two() {
        tracing::info!(
            ms = crate::host::now_ms().saturating_sub(first),
            shaders = ?p.shaders,
            nth,
            new_pipelines_skipped = SKIPPED_NEW.load(Ordering::Relaxed),
            new_pipelines_kept_for_stores = KEPT_FOR_STORES.load(Ordering::Relaxed),
            "pipeline: draws with a new pipeline were skipped while a worker made it"
        );
    }
}

/// `BOGDY_PIPELINE_DROP_FRAME=1` (default off): a pipeline a budgeted wait dropped this frame is not
/// re-waited or claimed inline again in the same frame (larp #1642, cold-pipeline hitches).
fn drop_frame_on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        let on = std::env::var("BOGDY_PIPELINE_DROP_FRAME").is_ok_and(|v| matches!(v.trim(), "1" | "on"));
        tracing::info!(on, "pipelines: same-frame repeat of a dropped pipeline returns at once (BOGDY_PIPELINE_DROP_FRAME, larp #1642)");
        on
    })
}

/// Whether `dropped` (frame of the budget's drop, `u64::MAX` none) is the current `frame`.
fn same_frame_repeat(dropped: u64, frame: u64) -> bool {
    dropped != u64::MAX && dropped == frame
}

/// Opt-in per-frame wait budget (`BOGDY_PIPELINE_WAIT_MS=<ms>`) for
/// non-lasting graphics pipelines. Unset or 0 keeps the default wait path.
fn pipeline_wait_budget() -> Option<Duration> {
    static BUDGET: OnceLock<Option<Duration>> = OnceLock::new();
    *BUDGET.get_or_init(|| {
        let budget = parse_wait_budget(std::env::var("BOGDY_PIPELINE_WAIT_MS").ok().as_deref());
        if let Some(d) = budget {
            tracing::info!(
                budget_ms = d.as_millis() as u64,
                "pipelines: graphics pipelines use opt-in per-frame wait budget (BOGDY_PIPELINE_WAIT_MS)"
            );
        }
        budget
    })
}

/// Gameplay frames (>= 500 draws) rendered in the current world. Once a world
/// has finished loading (120 gameplay frames), non-lasting graphics pipelines
/// build asynchronously on background workers. Returning to a menu/loading
/// screen (3 consecutive <500-draw windows) resets the counter so a newly
/// loaded world/mission gets synchronous first-frame waits again.
static GAMEPLAY_FRAMES: AtomicU64 = AtomicU64::new(0);
static NON_GAMEPLAY_WINDOWS: AtomicU64 = AtomicU64::new(0);

pub(crate) fn note_gameplay_frames(frames: u64) {
    NON_GAMEPLAY_WINDOWS.store(0, Ordering::Relaxed);
    GAMEPLAY_FRAMES.fetch_add(frames, Ordering::Relaxed);
}

pub(crate) fn note_non_gameplay_window() {
    if NON_GAMEPLAY_WINDOWS.fetch_add(1, Ordering::Relaxed) + 1 >= 3 {
        GAMEPLAY_FRAMES.store(0, Ordering::Relaxed);
    }
}

pub(crate) fn world_loaded() -> bool {
    PHASES_DONE.load(Ordering::Relaxed) && GAMEPLAY_FRAMES.load(Ordering::Relaxed) >= 120
}

fn async_pipelines_opt_in() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        std::env::var("BOGDY_ASYNC_PIPELINES")
            .is_ok_and(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "1" | "true" | "yes" | "on"))
    })
}

fn should_skip_wait_in_play(lasting: bool, loaded: bool, opt_in: bool) -> bool {
    opt_in && !lasting && loaded
}

#[cfg(test)]
mod world_load_tests {
    use super::{
        GAMEPLAY_FRAMES, NON_GAMEPLAY_WINDOWS, PHASES_DONE, note_gameplay_frames, note_non_gameplay_window,
        should_skip_wait_in_play, world_loaded,
    };
    use std::sync::{Mutex, atomic::Ordering};

    static TEST_LOCK: Mutex<()> = Mutex::new(());

    struct ResetGuard {
        prev_frames: u64,
        prev_non_gp: u64,
        prev_phases: bool,
    }

    impl Drop for ResetGuard {
        fn drop(&mut self) {
            GAMEPLAY_FRAMES.store(self.prev_frames, Ordering::Relaxed);
            NON_GAMEPLAY_WINDOWS.store(self.prev_non_gp, Ordering::Relaxed);
            PHASES_DONE.store(self.prev_phases, Ordering::Relaxed);
        }
    }

    #[test]
    fn world_loaded_resets_across_menu_and_world_reload() {
        let _serial = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _guard = ResetGuard {
            prev_frames: GAMEPLAY_FRAMES.swap(0, Ordering::Relaxed),
            prev_non_gp: NON_GAMEPLAY_WINDOWS.swap(0, Ordering::Relaxed),
            prev_phases: PHASES_DONE.swap(false, Ordering::Relaxed),
        };

        // Even >=120 high-draw frames before PHASES_DONE must not unlock async skips.
        note_gameplay_frames(150);
        assert!(!world_loaded());

        PHASES_DONE.store(true, Ordering::Relaxed);
        assert!(world_loaded());

        note_non_gameplay_window();
        note_non_gameplay_window();
        assert!(world_loaded());
        note_non_gameplay_window();
        assert!(!world_loaded());

        note_gameplay_frames(60);
        assert!(!world_loaded());
        note_gameplay_frames(60);
        assert!(world_loaded());
    }

    #[test]
    fn only_opted_in_graphics_pipelines_skip_in_play() {
        assert!(!should_skip_wait_in_play(false, false, true));
        assert!(!should_skip_wait_in_play(true, true, true));
        assert!(!should_skip_wait_in_play(false, true, false));
        assert!(should_skip_wait_in_play(false, true, true));
    }
}

/// Whether a draw or dispatch whose pipeline is being made waits for it,
/// however long that takes: nothing is dropped for a pipeline that is
/// being made. On where the title's watchdog can be fed
/// ([`feed_watchdog_at`]: this build of the title); otherwise the frame's
/// budget ([`wait`]) and the waits past it ([`wait_lasting`]).
///
/// Two cold runs dropped the first frames of work the title
/// sets up once and then carries from frame to frame (hair strands, the
/// sky's and the lights' caches), and stayed wrong minutes after every
/// pipeline was made (hair broken, the scene darker); a warm run,
/// same build, dropped almost nothing and was right. A warm run's late
/// pipeline is rare (18 first drops in all of it) and costs one load or
/// compile (a tenth of a second mostly; graphics ones are made on the
/// waiting thread), so it is waited for too.
fn waits_for_all() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        let on = HEARTBEAT.load(Ordering::Relaxed) != 0;
        tracing::info!(
            on,
            "pipelines: draws and dispatches wait for every pipeline being made, however long (where the title's \
             watchdog is fed)"
        );
        on
    })
}

/// The title's watchdog heartbeat (0: not known for this build).
static HEARTBEAT: AtomicUsize = AtomicUsize::new(0);

/// The title's watchdog heartbeat is at `at` (`bogdy_loader::watchdog_heartbeat`).
pub(crate) fn feed_watchdog_at(at: usize) {
    HEARTBEAT.store(at, Ordering::Relaxed);
    feeder();
}

/// Whether the watchdog is fed for the whole run and not only while a title
/// thread waits for a pipeline: with GPU-based validation on
/// (`BOGDY_D3D12_GBV` with the debug layer; `crate::host`). Validation
/// patches every shader, a pipeline's first use then takes a third of a
/// second to a second with no title thread in [`wait_for`], and the
/// world's first frame outlasts the watchdog's 30 seconds (one run
/// was ended by the watchdog). A frame's time under validation
/// says nothing the watchdog should judge.
fn feeds_always() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        std::env::var_os("BOGDY_D3D12_DEBUG").is_some()
            && std::env::var_os("BOGDY_D3D12_GBV").is_some()
    })
}

/// Title threads waiting in [`wait_for`] now.
static IN_WAIT: AtomicU64 = AtomicU64::new(0);

/// A stretch of time in which title threads waited for pipelines
/// ([`wait_for`]), from the first wait to the last one's end with less
/// than a second between waits.
struct Episode {
    began: Instant,
    frame: u64,
    /// Library loads and compiles so far when it began, and those made by
    /// title threads ([`MADE_HERE`]).
    made: u64,
    here: u64,
    waits: u64,
    longest: Duration,
    /// When the last wait ended (`None` while one is under way).
    ended: Option<Instant>,
    /// When it was last said while under way ([`tell_episode`]).
    told: Option<Instant>,
}

static EPISODE: Mutex<Option<Episode>> = Mutex::new(None);

/// Library loads and compiles so far.
fn made_so_far() -> u64 {
    super::blobs::MADE.load(Ordering::Relaxed) + super::blobs::LOADED.load(Ordering::Relaxed)
}

/// Episodes under a second, and their milliseconds (said in the
/// "host pipelines: all made" line).
static SHORT: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];

/// Waits for `p` until it is made: on this thread if no worker has taken
/// it, else until the worker is done. The watchdog is fed meanwhile
/// ([`feeder`]).
///
/// A compute pipeline is made here too, not put at the front of the queue
/// for a worker: in one cold run a thread that waited hid the title's next
/// dispatch, so one pipeline was made at a time (240 compute
/// pipelines, one or two in flight, 7 of the 8 workers idle). With every
/// pipeline queued at creation ([`created`]) the workers are all busy, and
/// a pipeline put at the front waited for one of them to come free; made
/// here, the title's next need is a compiler of its own beside the
/// workers. (The budgeted waits leave compute to the workers: a compile
/// can take many seconds, and those waits can end.)
fn wait_for(p: &Arc<Pending>, frame: u64) {
    let _zone = bogdy_tracy::zone!("pipeline: wait until made");
    feeder();
    if IN_WAIT.fetch_add(1, Ordering::Relaxed) == 0 {
        let mut episode = EPISODE.lock().unwrap_or_else(|e| e.into_inner());
        match episode.as_mut() {
            Some(e) => e.ended = None,
            None => {
                *episode = Some(Episode {
                    began: Instant::now(),
                    frame,
                    made: made_so_far(),
                    here: MADE_HERE.load(Ordering::Relaxed),
                    waits: 0,
                    longest: Duration::ZERO,
                    ended: None,
                    told: None,
                })
            }
        }
    }
    let started = Instant::now();
    let here = claim(p);
    if here {
        let _noted = crate::stall::doing(crate::stall::Doing::PipelineMake, frame);
        make_here(p);
    } else {
        let _noted = crate::stall::doing(crate::stall::Doing::PipelineWait, frame);
        let (lock, done) = &DONE;
        let _boost = super::boost::waiting_for_pipeline();
        let mut held = lock.lock().unwrap_or_else(|e| e.into_inner());
        let mut said = Duration::from_secs(60);
        // The window's own thread waits in short slices and tells Windows it
        // is alive between them ([`crate::host::keep_window_responsive`]).
        let mut slice = if crate::host::owns_shown_window() { WINDOW_SLICE } else { Duration::from_secs(1) };
        if bump_on() {
            drop(held);
            bump(p);
            held = lock.lock().unwrap_or_else(|e| e.into_inner());
        }
        let grace = grace_for(p);
        if let Some(g) = grace {
            slice = slice.min(g.max(Duration::from_millis(1)));
        }
        let mut compile_seen = None;
        while p.made.get().is_none() {
            if grace_over(p, grace, &mut compile_seen) {
                break;
            }
            held = done.wait_timeout(held, slice).unwrap_or_else(|e| e.into_inner()).0;
            crate::host::keep_window_responsive();
            if started.elapsed() >= said {
                said *= 2;
                tracing::warn!(
                    s = started.elapsed().as_secs(),
                    being_made = waiting(),
                    shaders = ?p.shaders,
                    "pipeline: a draw or dispatch is still waiting for it"
                );
            }
        }
    }
    let waited = started.elapsed();
    if long_in_play(waited, holding_input()) && long_wait_log_on() {
        // Port of gamingwithhomie/larp 5850c546 (#855, GPL-3.0). Said for the
        // first 16 and then at each power of two: which pipeline a frame of the
        // world stood for, and whether this thread made it.
        static SAID: AtomicU64 = AtomicU64::new(0);
        let nth = SAID.fetch_add(1, Ordering::Relaxed) + 1;
        if nth <= 16 || nth.is_power_of_two() {
            tracing::info!(
                ms = waited.as_millis() as u64,
                made_by_this_thread = here,
                compute = p.computes(),
                lasting = p.lasting(),
                shaders = ?p.shaders,
                nth,
                "pipeline: a draw or dispatch waited for its pipeline in play"
            );
        }
    }
    let mut episode = EPISODE.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(e) = episode.as_mut() {
        e.waits += 1;
        e.longest = e.longest.max(waited);
        if IN_WAIT.fetch_sub(1, Ordering::Relaxed) == 1 {
            e.ended = Some(Instant::now());
        }
    } else {
        IN_WAIT.fetch_sub(1, Ordering::Relaxed);
    }
}

/// A wait for a pipeline long enough to be seen as a hitch.
const LONG_WAIT: Duration = Duration::from_millis(250);

/// Whether a wait of `waited` is said in the log ([`wait_for`]): a long one
/// once the title has its input (while it is held at its menu every draw
/// waits for the pipelines being made).
fn long_in_play(waited: Duration, holding: bool) -> bool {
    !holding && waited >= LONG_WAIT
}

/// The log line of [`long_in_play`] waits: on; `BOGDY_PIPELINE_WAIT_LOG=0` turns it off.
fn long_wait_log_on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var("BOGDY_PIPELINE_WAIT_LOG").map_or(true, |v| v.trim() != "0"))
}

#[cfg(test)]
mod long_wait_tests {
    use super::*;

    #[test]
    fn grace_ends_a_wait_only_after_the_compile_began() {
        let p = Pending::new(Vec::new(), None);
        let mut seen = None;
        assert!(!grace_over(&p, None, &mut seen));
        assert!(!grace_over(&p, Some(Duration::ZERO), &mut seen));
        assert!(seen.is_none());
        p.compiling.store(true, Ordering::Relaxed);
        assert!(!grace_over(&p, None, &mut seen));
        assert!(!grace_over(&p, Some(Duration::from_secs(60)), &mut seen));
        assert!(seen.is_some());
        assert!(grace_over(&p, Some(Duration::ZERO), &mut seen));
    }

    #[test]
    fn driver_compile_marks_only_the_pipeline_being_made() {
        let p = Pending::new(Vec::new(), None);
        driver_compile_begins();
        assert!(!p.compiling.load(Ordering::Relaxed));
        {
            let _making = MakingNow::set(&p);
            driver_compile_begins();
        }
        assert!(p.compiling.load(Ordering::Relaxed));
        assert_eq!(MAKING_NOW.get(), 0);
    }

    #[test]
    fn a_wait_is_said_only_when_long_and_in_play() {
        assert!(long_in_play(LONG_WAIT, false));
        assert!(long_in_play(Duration::from_secs(5), false));
        assert!(!long_in_play(LONG_WAIT - Duration::from_millis(1), false));
        assert!(!long_in_play(Duration::from_secs(5), true));
    }
}

/// Ends the episode if no wait is under way and the last ended a second
/// ago or more: said in a line if it took a second or more.
fn end_episode() {
    let mut episode = EPISODE.lock().unwrap_or_else(|e| e.into_inner());
    let Some(e) = episode.as_ref() else { return };
    let Some(ended) = e.ended else { return };
    if IN_WAIT.load(Ordering::Relaxed) != 0 || ended.elapsed() < Duration::from_secs(1) {
        return;
    }
    let took = ended.duration_since(e.began);
    if took >= Duration::from_secs(1) {
        tracing::debug!(
            frames_begun_meanwhile = crate::frame::current().saturating_sub(e.frame),
            first_frame = e.frame,
            s = format_args!("{:.1}", took.as_secs_f64()),
            pipelines_made_meanwhile = made_so_far().saturating_sub(e.made),
            made_by_title_threads = MADE_HERE.load(Ordering::Relaxed).saturating_sub(e.here),
            waits = e.waits,
            longest_s = format_args!("{:.1}", e.longest.as_secs_f64()),
            still_being_made = waiting(),
            "pipelines: title threads waited for pipelines being made"
        );
    } else {
        SHORT[0].fetch_add(1, Ordering::Relaxed);
        SHORT[1].fetch_add(took.as_millis() as u64, Ordering::Relaxed);
    }
    *episode = None;
}

/// Says an episode under way every 30 s (its end is said by
/// [`end_episode`]; in one run it never ended, and no single wait reached
/// the minute that [`wait_for`] warns at): how long so far, the pipelines
/// made meanwhile (by anyone: loaded or compiled), and who is making what.
fn tell_episode() {
    const EVERY: Duration = Duration::from_secs(30);
    let mut episode = EPISODE.lock().unwrap_or_else(|e| e.into_inner());
    let Some(e) = episode.as_mut() else { return };
    if e.told.unwrap_or(e.began).elapsed() < EVERY {
        return;
    }
    e.told = Some(Instant::now());
    let workers = WORKERS.load(Ordering::Relaxed);
    let busy = BUSY.load(Ordering::Relaxed);
    tracing::debug!(
        s = e.began.elapsed().as_secs(),
        first_frame = e.frame,
        frames_begun_meanwhile = crate::frame::current().saturating_sub(e.frame),
        pipelines_made_meanwhile = made_so_far().saturating_sub(e.made),
        made_by_title_threads = MADE_HERE.load(Ordering::Relaxed).saturating_sub(e.here),
        waits_ended = e.waits,
        title_threads_waiting = IN_WAIT.load(Ordering::Relaxed),
        title_threads_making = HERE_NOW.load(Ordering::Relaxed),
        workers_making = busy,
        workers_idle = workers.saturating_sub(busy),
        being_made = waiting(),
        "pipelines: title threads are waiting for pipelines being made (every 30 s while it lasts)"
    );
}

/// Starts, once, the thread that feeds the title's watchdog twice a second
/// while pipelines are queued or being made ([`WAITING`]) or a title thread
/// waits for one, or all the time ([`feeds_always`]) (its heartbeat changes,
/// as when the title advances: the watchdog ends the title after 30 seconds
/// without a change), and ends the wait episodes ([`end_episode`]).
///
/// While the queue is not empty, and not only while a title thread waits
/// in here: at its start the title maps its memory pool for some hundred
/// frames' worth of time without ending a frame, in no call of ours, and
/// that stretch grows with what the workers compile beside it (2.3 s with
/// every pipeline loaded from its blob in one run; with the blobs refused
/// and compiled anew, 88 s in another, and three more were ended by
/// the watchdog 30 s into it with no wait of ours under way).
fn feeder() {
    static STARTED: std::sync::Once = std::sync::Once::new();
    STARTED.call_once(|| {
        let spawned = std::thread::Builder::new().name("bogdy-watchdog-feed".into()).spawn(|| {
            let mut fed = false;
            loop {
                std::thread::sleep(Duration::from_millis(500));
                let at = HEARTBEAT.load(Ordering::Relaxed);
                if at != 0
                    && (WAITING.load(Ordering::Relaxed) != 0
                        || IN_WAIT.load(Ordering::Relaxed) != 0
                        || AT_PHASES.load(Ordering::Relaxed)
                        || feeds_always())
                {
                    // SAFETY: the heartbeat of this build of the title
                    // (`bogdy_loader::watchdog_heartbeat`), an aligned
                    // 8-byte value in its mapped data; the title only
                    // stores times there and compares them.
                    unsafe { (*(at as *const AtomicU64)).fetch_add(1, Ordering::Relaxed) };
                    FEEDS.fetch_add(1, Ordering::Relaxed);
                    if !fed {
                        fed = true;
                        if feeds_always() {
                            tracing::info!("title's watchdog: fed for the whole run (GPU-based validation is on)");
                        } else {
                            tracing::info!("title's watchdog: fed while pipelines are being made");
                        }
                    }
                }
                end_episode();
                tell_episode();
            }
        });
        if let Err(e) = spawned {
            tracing::warn!(error = %e, "title's watchdog: no thread to feed it");
        }
    });
}

/// Times the watchdog was fed ([`feeder`]).
static FEEDS: AtomicU64 = AtomicU64::new(0);

/// The waits past the frame's budget ([`wait_lasting`]) go only to work
/// the title asks for once (as first made they did not):
///
/// - Only in the frame a pipeline is first asked for. A program the title
///   runs every frame asks again in the next one and loses one frame's
///   output; one it runs once has no next frame. At world entry in one cold run
///   753 pipelines' lasting work and 562 others
///   were dropped in one frame; "made after drops" showed most of them
///   running every frame (CS_ComputeImposterTransform: 16,294 dispatches
///   dropped over 54 frames), and 15 of the 17 waits were lost, at
///   4 s a frame, until the 60 s the run had were gone.
/// - The pipeline waited for goes to the front of the queue: it waited
///   behind the 1,145 asked for before it, which a 4 s wait cannot outlast.
/// - In place of 60 s per run: waits bank a quarter of the time that
///   passes, up to this, so later once-work (a character baked as it
///   streams in) still finds some, and frames are held for no more than a
///   quarter of any long stretch.
const LASTING_BANK: Duration = Duration::from_secs(8);

/// Puts `p`, asked for and not taken by a worker yet, at the front of the queue.
fn bump(p: &Arc<Pending>) {
    let mut queue = QUEUE.lock().unwrap_or_else(|e| e.into_inner());
    if p.queue_state.load(Ordering::Relaxed) == REQUESTED {
        // The entry further back is passed over once a worker has taken it.
        queue.requested.push_front(p.clone());
    }
}

/// A draw or dispatch keeps what it would write when its pipeline is still
/// being made:
///
/// - A graphics pipeline no worker has taken yet is made by the title's
///   thread that waits for it, within the frame's wait ([`wait`]), not
///   behind the queued ones. In one run the workers were
///   at the compute programs a change had made new (1,757 queued), and the
///   decoration bake's first draw (`PS_BakeDecorations`) waited
///   its 500 ms for one of them to come free and was dropped: its pipeline
///   was made 0.8 s after its first bind, the driver's part in 11 ms.
///   Graphics pipelines took a driver at most 2.1 s in those runs
///   (90% under 0.45 s); compute pipelines up to 14 s (90% under 2.6 s),
///   and are left to the workers.
/// - A draw or dispatch whose loss lasts ([`Pending::lasting`]) waits on
///   past the frame's wait ([`wait_lasting`]).
///
/// Takes `p` from the queue for the calling thread to make, if it is queued
/// and no worker has taken it ([`Queue::pop`] passes it over then); whether
/// it did.
fn claim(p: &Pending) -> bool {
    let _queue = QUEUE.lock().unwrap_or_else(|e| e.into_inner());
    let state = p.queue_state.load(Ordering::Relaxed);
    if state != QUEUED && state != REQUESTED {
        return false;
    }
    p.queue_state.store(MAKING, Ordering::Relaxed);
    true
}

/// Makes `p` on this thread ([`claim`]ed): counted as a worker counts it,
/// and the last one made says the queue ran out as a worker would (in one run
/// title threads made the last ones of world entry, and the "all
/// made" line after it never came).
fn make_here(p: &Pending) {
    HERE_NOW.fetch_add(1, Ordering::Relaxed);
    p.make();
    HERE_NOW.fetch_sub(1, Ordering::Relaxed);
    MADE_HERE.fetch_add(1, Ordering::Relaxed);
    finished(p);
}

/// Pipelines made by the title's threads that waited for them ([`claim`]).
static MADE_HERE: AtomicU64 = AtomicU64::new(0);
/// Title threads making a pipeline now ([`make_here`]), workers making one
/// now, and workers started ([`workers`]).
static HERE_NOW: AtomicU64 = AtomicU64::new(0);
static BUSY: AtomicU64 = AtomicU64::new(0);
static WORKERS: AtomicU64 = AtomicU64::new(0);

/// Pipelines being made now, by workers and by title threads.
pub(crate) fn making_now() -> u64 {
    BUSY.load(Ordering::Relaxed) + HERE_NOW.load(Ordering::Relaxed)
}

/// What all of a frame's waits past its budget may take ([`wait_lasting`]).
const LASTING_FRAME: Duration = Duration::from_secs(4);

/// Waits on for `p` after the frame's budget ([`wait`]) when what its draw
/// or dispatch writes would be lost for good: up to [`LASTING_FRAME`] for
/// all of a frame's such waits together, and what is banked
/// ([`LASTING_BANK`]), so no frame is held anywhere near the title's watchdog (about 30 s
/// without its main thread advancing, `bogdy-loader` `hooks`). A compute
/// pipeline is waited for, not made here: one can take a driver many
/// seconds, and a wait can end.
fn wait_lasting(p: &Arc<Pending>, frame: u64) {
    let _zone = bogdy_tracy::zone!("pipeline: wait past the frame's budget");
    /// The frame `frame_spent` is of; what was taken of it; what is
    /// banked ([`LASTING_BANK`]) and when that was last counted.
    struct Spent {
        frame: u64,
        frame_spent: Duration,
        bank: Option<(Duration, Instant)>,
    }
    static SPENT: Mutex<Spent> = Mutex::new(Spent {
        frame: u64::MAX,
        frame_spent: Duration::ZERO,
        bank: None,
    });
    let left = {
        let mut spent = SPENT.lock().unwrap_or_else(|e| e.into_inner());
        if spent.frame != frame {
            (spent.frame, spent.frame_spent) = (frame, Duration::ZERO);
        }
        let now = Instant::now();
        let (banked, at) = spent.bank.unwrap_or((LASTING_BANK, now));
        let room = (banked + now.duration_since(at) / 4).min(LASTING_BANK);
        spent.bank = Some((room, now));
        let left = LASTING_FRAME.saturating_sub(spent.frame_spent).min(room);
        spent.frame_spent += left;
        if let Some((banked, _)) = spent.bank.as_mut() {
            *banked = banked.saturating_sub(left);
        }
        left
    };
    if left.is_zero() {
        return;
    }
    let started = Instant::now();
    if !p.computes() && claim(p) {
        make_here(p);
    } else {
        bump(p);
        until_made(p, left);
    }
    let waited = started.elapsed().min(left);
    {
        let mut spent = SPENT.lock().unwrap_or_else(|e| e.into_inner());
        if spent.frame == frame {
            spent.frame_spent = spent.frame_spent.saturating_sub(left - waited);
        }
        if let Some((banked, _)) = spent.bank.as_mut() {
            *banked = (*banked + (left - waited)).min(LASTING_BANK);
        }
    }
    let kept = p.made.get().is_some();
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        tracing::debug!(
            frame,
            ms = waited.as_millis() as u64,
            kept,
            "pipeline: a draw or dispatch whose loss would last waited for it past the frame's budget (the first)"
        );
    });
    KEPT[usize::from(!kept)].fetch_add(1, Ordering::Relaxed);
    KEPT_MS.fetch_add(waited.as_millis() as u64, Ordering::Relaxed);
}

/// Waits past the frames' budgets ([`wait_lasting`]) that ended with the
/// pipeline made, and those that did not; and their milliseconds.
static KEPT: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];
static KEPT_MS: AtomicU64 = AtomicU64::new(0);

/// How long the window's own thread waits between its keep-alive peeks
/// (Windows judges a window hung after 5 s without one).
const WINDOW_SLICE: Duration = Duration::from_millis(100);

/// Waits until `p` is made or `left` has passed.
fn until_made(p: &Pending, left: Duration) {
    until_made_with(p, left, grace_for(p));
}

/// [`until_made`], ending also `grace` after `p`'s driver compile began.
fn until_made_with(p: &Pending, left: Duration, grace: Option<Duration>) {
    let _boost = super::boost::waiting_for_pipeline();
    let started = Instant::now();
    let (lock, done) = &DONE;
    let mut held = lock.lock().unwrap_or_else(|e| e.into_inner());
    let window = crate::host::owns_shown_window();
    let mut compile_seen = None;
    while p.made.get().is_none() {
        let rest = left.saturating_sub(started.elapsed());
        if rest.is_zero() || grace_over(p, grace, &mut compile_seen) {
            break;
        }
        let mut slice = if window { rest.min(WINDOW_SLICE) } else { rest };
        // (The compile's start wakes waiters; a grace past it needs a timed wake.)
        if let Some(g) = grace.filter(|g| !g.is_zero()) {
            slice = slice.min(g);
        }
        held = done.wait_timeout(held, slice).unwrap_or_else(|e| e.into_inner()).0;
        if window {
            crate::host::keep_window_responsive();
        }
    }
}

/// VIctory Bogdy v1.4 (opt-in), idea from JustNowaa/JustCity 6070dd28
/// (GPL-3.0, Darner lineage): `BOGDY_COMPILE_DROP=1` — a draw whose graphics
/// pipeline is not made is never made on the title's thread: it is put at
/// the front of the workers' queue and the draw waits (within the frame's
/// wait) only while the worker loads it from its blob; once the driver's
/// compile begins, or with every worker busy, the draw is dropped until the
/// pipeline is made. Not for pipelines whose loss lasts nor quad variants.
fn compile_drop_on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        let on = bogdy_core::switches::var("BOGDY_COMPILE_DROP").is_some_and(|v| v.trim() == "1");
        if on {
            tracing::info!("pipelines (BOGDY_COMPILE_DROP): draws are dropped while their pipeline is compiled");
        }
        on
    })
}

/// [`compile_drop_on`]'s wait for `p`.
fn wait_drop(p: &Arc<Pending>, frame: u64) {
    let _zone = bogdy_tracy::zone!("pipeline: wait unless compiled");
    static SPENT: Mutex<(u64, Duration)> = Mutex::new((u64::MAX, Duration::ZERO));
    bump(p);
    if no_worker_free_for(p) || p.compiling.load(Ordering::Relaxed) {
        return;
    }
    run_with_frame_budget(&SPENT, WAIT_BUDGET, frame, |left| {
        until_made_with(p, left, Some(Duration::ZERO));
    });
}

/// The key of the quad mask variant of the pipeline with `key`.
fn quad_key(key: &str) -> String {
    blake3::hash(format!("{key} quad mask").as_bytes()).to_hex()[..32].to_owned()
}

/// Title pipelines by key: the title's creation of one the list named
/// gets the one queued or made already, and so does a second creation of
/// the same.
static SHARED: Mutex<Option<HashMap<String, Arc<Pending>>>> = Mutex::new(None);

/// The one pipeline with `p`'s key.
pub(crate) fn shared(p: Pending) -> Arc<Pending> {
    let mut shared = SHARED.lock().unwrap_or_else(|e| e.into_inner());
    shared.get_or_insert_with(HashMap::new).entry(p.key.clone()).or_insert_with(|| Arc::new(p)).clone()
}

/// Hands `p` to the workers unless it is queued or made, or one of its
/// shaders is skipped (`BOGDY_SKIP_PIPELINES`).
fn queue(p: &Arc<Pending>) {
    // One made and released already has its blob: its first draw makes it.
    if p.warmed.load(Ordering::Relaxed) {
        return;
    }
    if super::skipped_shader(&p.shaders).is_none() && !p.shaders.is_empty() {
        start(p, if after_hold(p) { IDLE } else { QUEUED });
    }
}

/// What becomes of the title's ray-tracing resolve compute pipelines
/// (`CS_RaytracingResolve`) when they are created or listed
/// (`BOGDY_RT_RESOLVE`).
#[derive(Clone, Copy, PartialEq, Eq)]
enum RtResolve {
    /// Queued with every other one, inside the hold (bogdy as it was: `eager`).
    Eager,
    /// Made by idle workers after the hold, outside the count the hold and
    /// the render phases wait for; a dispatch asks for one ahead of all
    /// (default: `idle`).
    Idle,
    /// Made only when a dispatch asks for one (`ask`).
    Ask,
}

fn rt_resolve() -> RtResolve {
    static MODE: OnceLock<RtResolve> = OnceLock::new();
    *MODE.get_or_init(|| {
        let mode = match std::env::var("BOGDY_RT_RESOLVE").ok().as_deref().map(str::trim) {
            Some("eager" | "1") => RtResolve::Eager,
            Some("ask" | "0") => RtResolve::Ask,
            _ => RtResolve::Idle,
        };
        tracing::info!(
            mode = match mode {
                RtResolve::Eager => "eager",
                RtResolve::Idle => "idle",
                RtResolve::Ask => "ask",
            },
            "pipelines: CS_RaytracingResolve compute pipelines (BOGDY_RT_RESOLVE=eager|idle|ask)"
        );
        mode
    })
}

/// VIctory Bogdy: whether `p` is left out of the held build ([`IDLE`]). The
/// title creates some 1,000 `CS_RaytracingResolve` compute programs, each a
/// console program of 14,000 to 17,500 instructions (300 to 390 KB of DXIL);
/// AMD's compiler takes 10 to 15 s for each (RX 9060 XT, 2026-12-05: 171 of
/// the 172 pipelines over 2 s in a first start's three minutes), which held
/// the title at its menu for most of the first build. beta22 left them out
/// whenever the structure builder was off.
fn after_hold(p: &Pending) -> bool {
    const NAME: &[u8] = b"CS_RaytracingResolve";
    p.computes()
        && !PREPARING.load(Ordering::Relaxed)
        && rt_resolve() != RtResolve::Eager
        && p.shaders.iter().any(|s| s.container.windows(NAME.len()).any(|w| w == NAME))
}

/// At the title's creation of a pipeline: the one with its key, queued for
/// the workers. The first creation starts the listed ones ([`listed`]).
pub(crate) fn created(p: Pending) -> Arc<Pending> {
    static LISTED: std::sync::Once = std::sync::Once::new();
    LISTED.call_once(listed);
    CREATED[usize::from(p.computes())].fetch_add(1, Ordering::Relaxed);
    let p = shared(p);
    // The world's load (after the menu's hold, before the render phases):
    // kept once made (`BOGDY_KEEP_WORLD_LOAD`, larp PR #967). Otherwise these
    // are made and let go with nothing asking, and the world's first frames
    // make them again at their draws.
    if keep_world_load() && !HOLD.load(Ordering::Relaxed) && !PHASES_DONE.load(Ordering::Relaxed) && !p.computes() {
        p.world.store(true, Ordering::Relaxed);
    }
    queue(&p);
    // `BOGDY_QUAD_PREWARM` (larp PR #970): a creation before the render
    // phases (the menu's set, the world's load) has its quad mask variant
    // (the title's dithered fade-in) queued with it, so the hold and the
    // load make both; otherwise a variant was compiled in world, 3-6 s
    // each, and the object meanwhile drawn whole: a pop instead of a fade.
    // `shared` hands back the one already queued or made.
    if quad_prewarm()
        && !PHASES_DONE.load(Ordering::Relaxed)
        && let Some(g) = p.graphics.as_deref()
        && g.takes_quad_mask()
    {
        let q = shared(Pending::quad_of(&p));
        if q.made.get().is_none() {
            queue(&q);
            QUAD_AT_CREATION.fetch_add(1, Ordering::Relaxed);
        }
    }
    p
}

/// Pipelines made and kept because the title created them during its
/// world's load ([`Pending::world`]).
static WORLD_LOAD_KEPT: AtomicU64 = AtomicU64::new(0);

/// Whether `BOGDY_KEEP_WORLD_LOAD` keeps the pipelines made for the world's
/// load: on unless it is `0`.
fn parse_on_unless_zero(value: Option<&str>) -> bool {
    value.is_none_or(|v| v.trim() != "0")
}

pub(super) fn keep_world_load() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| parse_on_unless_zero(std::env::var("BOGDY_KEEP_WORLD_LOAD").ok().as_deref()))
}

/// `BOGDY_QUAD_PREWARM` (on unless `0`): [`listed`] and [`created`] also
/// prewarm the quad mask variant of every pipeline that can take the mask
/// (`GraphicsState::takes_quad_mask`), not only those a draw asked for in
/// an earlier run. Costs a longer first preparation and more blobs.
pub(super) fn quad_prewarm() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        let on = parse_on_unless_zero(std::env::var("BOGDY_QUAD_PREWARM").ok().as_deref());
        if on {
            tracing::info!("pipelines (BOGDY_QUAD_PREWARM): quad mask variants of every depth-tested triangle pipeline are prewarmed");
        }
        on
    })
}

/// Quad mask variants queued with their pipeline's creation before the
/// render phases ([`quad_prewarm`]).
static QUAD_AT_CREATION: AtomicU64 = AtomicU64::new(0);

/// The title's render phases are built ([`wait_until_all_made`] returned):
/// its creations from then are in play.
static PHASES_DONE: AtomicBool = AtomicBool::new(false);

/// Queues every pipeline the list of earlier runs names
/// (`super::created`), on a thread of its own, and starts the progress
/// ([`progress`]). The title creates its first pipelines in its first
/// seconds, before its menu; from then the workers have the whole set, the
/// second batch included, which the title itself creates only when its
/// world loads.
///
/// Prewarms quad mask variants ([`Pending::quad_of`]) only for pipeline
/// keys a previous draw requested (upstream larp PR #109). Many pipelines
/// share render targets with fading draws but never use the mask. A first
/// request for a new variant is handled at the draw, with its usual cache
/// lookup.
fn listed() {
    HOLD.store(true, Ordering::Relaxed);
    let spawned = std::thread::Builder::new().name("bogdy-pipelines-listed".into()).spawn(|| {
        queue_listed();
        LISTED_QUEUED.store(true, Ordering::Relaxed);
    });
    if let Err(e) = spawned {
        tracing::warn!(error = %e, "pipelines: no thread to queue the listed ones");
        LISTED_QUEUED.store(true, Ordering::Relaxed);
    }
    progress();
}

/// Queues every pipeline of the list ([`listed`]): the list's length, and
/// the pipelines and quad mask variants queued.
fn queue_listed() -> [u64; 3] {
    let began = Instant::now();
    let list = super::created::list();
    let bytes = super::created::container_bytes();
    let mut stored = super::created::ListedShaders::new(&bytes);
    let with_variant = super::created::quads();
    let [mut queued, mut variants, mut without_shader] = [0u64; 3];
    for listed in &list {
        let shaders: Option<Vec<Arc<Shader>>> = listed
            .shaders
            .iter()
            .map(|(stage, hash)| stored.resolve(stage, hash))
            .collect();
        let Some(shaders) = shaders else {
            without_shader += 1;
            continue;
        };
        let p = shared(Pending::new(shaders, listed.graphics()));
        queue(&p);
        queued += 1;
        if let Some(g) = p.graphics.as_deref()
            && (with_variant.contains(p.key()) || (quad_prewarm() && g.takes_quad_mask()))
        {
            queue(&shared(Pending::quad_of(&p)));
            variants += 1;
        }
    }
    tracing::info!(
        listed = list.len(),
        queued,
        quad_mask_variants = variants,
        without_a_stored_shader = without_shader,
        ms = began.elapsed().as_millis() as u64,
        "pipelines: those of the title's creations in earlier runs are queued"
    );
    [list.len() as u64, queued, variants]
}

/// VIctory Bogdy: set by [`prepare`]: every listed pipeline is made, the
/// ones [`after_hold`] leaves out of the hold too.
static PREPARING: AtomicBool = AtomicBool::new(false);

/// What [`prepare`] did.
pub struct Prepared {
    /// Creations in the list, pipelines queued (of them and their quad mask variants).
    pub listed: u64,
    pub queued: u64,
    /// Host pipelines compiled (no blob on disk), created from their blob,
    /// and not created because their blob is on disk (graphics).
    pub compiled: u64,
    pub loaded: u64,
    pub passed_over: u64,
    /// Translations taken from the shader cache, and made.
    pub translations_cached: u64,
    pub translated: u64,
    pub seconds: f64,
}

/// VIctory Bogdy (`bogdy prepare`): without the title, makes every pipeline
/// the list of earlier runs names (`super::created`), as a start's
/// [`listed`] does, the ray-tracing resolve ones included, and waits until
/// all are made and their blobs written. Fills the caches the game reads at
/// its start: the translations (`crate::shader_cache`), the pipelines'
/// blobs (`super::blobs`) and the driver's own cache. `progress` is called
/// about every 5 s with (made, queued).
pub fn prepare(progress: impl Fn(u64, u64)) -> Result<Prepared, String> {
    use super::blobs::{LOADED, MADE, PASSED_OVER};
    if super::blobs::dir().is_none() {
        return Err("no pipeline cache folder (BOGDY_CACHE_DIR)".into());
    }
    if crate::host::host().is_none() {
        return Err("no host D3D12 device".into());
    }
    PREPARING.store(true, Ordering::Relaxed);
    let began = Instant::now();
    let (hits, misses) = crate::shader_cache::counts();
    let finished_before = FINISHED.load(Ordering::Relaxed);
    let [listed, queued, variants] = queue_listed();
    let mut told = Instant::now();
    while WAITING.load(Ordering::Relaxed) > 0 {
        std::thread::sleep(Duration::from_millis(100));
        if told.elapsed() >= Duration::from_secs(5) {
            told = Instant::now();
            let made = FINISHED.load(Ordering::Relaxed) - finished_before;
            progress(made, made + WAITING.load(Ordering::Relaxed));
        }
    }
    // Every blob written (not the 2 s of a run's end).
    while super::blobs::writes_pending() > 0 {
        std::thread::sleep(Duration::from_millis(50));
    }
    super::blobs::end();
    let (hits_now, misses_now) = crate::shader_cache::counts();
    Ok(Prepared {
        listed,
        queued: queued + variants,
        compiled: MADE.load(Ordering::Relaxed),
        loaded: LOADED.load(Ordering::Relaxed),
        passed_over: PASSED_OVER.load(Ordering::Relaxed),
        translations_cached: hits_now - hits,
        translated: misses_now - misses,
        seconds: began.elapsed().as_secs_f64(),
    })
}

/// Whether [`listed`] has queued all it had.
static LISTED_QUEUED: AtomicBool = AtomicBool::new(false);

/// Whether the title is kept at its menu ([`holding_input`]).
static HOLD: AtomicBool = AtomicBool::new(false);

/// Whether the title gets no input yet: from its first creation of a
/// pipeline until the workers' queue has been empty for [`HOLD_EMPTY`]
/// with the listed pipelines queued. The title's menu shows and its world
/// does not start; the menu's own first batch is created within 4 s of
/// the first creation (58,003 graphics pipelines), far
/// faster than the workers make it, so a queue that long empty has no
/// more coming before a button is pressed. Held once: the pipelines the title creates
/// later (the second batch of a first run, with no list; tens in play)
/// are made beside the title.
pub fn holding_input() -> bool {
    HOLD.load(Ordering::Relaxed)
}

const HOLD_EMPTY: Duration = Duration::from_secs(3);

/// Whether the title stands in [`wait_until_all_made`] (its watchdog is
/// fed meanwhile, [`feeder`]).
static AT_PHASES: AtomicBool = AtomicBool::new(false);

/// Returns when no pipeline is queued or being made: called on the
/// title's thread where the title itself waits for all its pipeline jobs,
/// at the end of the routine that builds its render phases
/// (`frame_render_phases_create`).
/// That routine's constructors create the
/// title's second batch, some 23,500 pipelines, after the start is
/// pressed, and then wait with no limit for the console's compiles; here
/// a creation returns at once, so that wait is over at once and the world
/// started 23 s later with the batch still being made. In a run whose
/// list named the batch ([`listed`]) the queue is empty by then, and this
/// returns at once; in a first run the title stands on its loading screen
/// until the batch is made, the count at the top ([`progress`]).
pub fn wait_until_all_made() {
    let began = Instant::now();
    let waiting = WAITING.load(Ordering::Relaxed);
    feeder();
    AT_PHASES.store(true, Ordering::Relaxed);
    // Quad mask variants are not held for unless BOGDY_QUAD_WAIT=1: draws
    // use the base pipeline until they are made.
    let skip_quads = !quad_waits();
    while WAITING.load(Ordering::Relaxed).saturating_sub(if skip_quads { QUAD_WAITING.load(Ordering::Relaxed) } else { 0 }) > 0 {
        std::thread::sleep(Duration::from_millis(50));
        crate::host::keep_window_responsive();
    }
    AT_PHASES.store(false, Ordering::Relaxed);
    PHASES_DONE.store(true, Ordering::Relaxed);
    tracing::info!(
        queued_at_its_start = waiting,
        ms = began.elapsed().as_millis() as u64,
        world_load_kept = WORLD_LOAD_KEPT.load(Ordering::Relaxed),
        quad_variants_at_creation = QUAD_AT_CREATION.load(Ordering::Relaxed),
        "pipelines: the title's render phases are built, it was held until every queued pipeline was made"
    );
}

/// Pipelines made of those ever queued (by workers and by title threads).
static FINISHED: AtomicU64 = AtomicU64::new(0);

/// One left the queue made.
fn finished(p: &Pending) {
    if p.base.is_some() {
        QUAD_WAITING.fetch_sub(1, Ordering::Relaxed);
    }
    FINISHED.fetch_add(1, Ordering::Relaxed);
    if WAITING.fetch_sub(1, Ordering::Relaxed) == 1 {
        say_drained();
    }
}

/// Starts the thread that shows the queue's progress across the top of
/// the picture while pipelines are being made, a bar and "made / of" for
/// the batch since the queue was last empty (while the title is held, and
/// later for a batch of [`SHOWN_FROM`] or more), and that ends the hold.
fn progress() {
    /// A batch smaller than this after the hold is not shown: a handful
    /// made in play would flash the bar.
    const SHOWN_FROM: u64 = 10;
    let spawned = std::thread::Builder::new().name("bogdy-pipelines-progress".into()).spawn(|| {
        // What was finished when the batch began, and since when the queue is empty.
        let mut batch_from = FINISHED.load(Ordering::Relaxed);
        let mut batch_since = Instant::now();
        let mut empty_since: Option<Instant> = None;
        // The count shown, and whether as the centred card (held) or at the top.
        let mut shown: Option<(u64, u64, bool)> = None;
        loop {
            std::thread::sleep(Duration::from_millis(250));
            let waiting = WAITING.load(Ordering::Relaxed);
            let made = FINISHED.load(Ordering::Relaxed).saturating_sub(batch_from);
            let of = made + waiting;
            let hold = HOLD.load(Ordering::Relaxed);
            if waiting == 0 {
                let since = *empty_since.get_or_insert_with(Instant::now);
                if hold && LISTED_QUEUED.load(Ordering::Relaxed) && since.elapsed() >= HOLD_EMPTY {
                    {
                        // (under the lock: a worker that found nothing waits on `AVAILABLE`)
                        let _queue = QUEUE.lock().unwrap_or_else(|e| e.into_inner());
                        HOLD.store(false, Ordering::Relaxed);
                        HOLD_ENDED.store(true, Ordering::Relaxed);
                        AVAILABLE.notify_all();
                    }
                    tracing::info!(
                        made,
                        left_for_idle_workers = IDLE_QUEUED.load(Ordering::Relaxed),
                        "pipelines: every queued one is made, the title gets its input"
                    );
                }
                if !HOLD.load(Ordering::Relaxed) {
                    batch_from = FINISHED.load(Ordering::Relaxed);
                    batch_since = Instant::now();
                    if shown.take().is_some() {
                        crate::overlay::hide_top();
                        crate::overlay::hide_centred();
                    }
                    continue;
                }
            } else {
                empty_since = None;
            }
            if (hold || of >= SHOWN_FROM) && shown != Some((made, of, hold)) {
                let eta = eta_seconds(made, of, batch_since.elapsed());
                if hold {
                    crate::overlay::show_centred(progress_card(made, of, eta));
                    if shown.is_some_and(|s| !s.2) {
                        crate::overlay::hide_top();
                    }
                } else {
                    crate::overlay::show_at_top(progress_compact(made, of, eta));
                    if shown.is_some_and(|s| s.2) {
                        crate::overlay::hide_centred();
                    }
                }
                shown = Some((made, of, hold));
            }
        }
    });
    if let Err(e) = spawned {
        tracing::warn!(error = %e, "pipelines: no thread for their progress, the title is not held at its menu");
        HOLD.store(false, Ordering::Relaxed);
        HOLD_ENDED.store(true, Ordering::Relaxed);
    }
}

/// The seconds left of a batch, from what was made of it in `elapsed`:
/// none until a few seconds and pipelines give a rate to go by.
fn eta_seconds(made: u64, of: u64, elapsed: Duration) -> Option<u64> {
    const LEAST_MADE: u64 = 20;
    const LEAST_TIME: Duration = Duration::from_secs(3);
    if made < LEAST_MADE || elapsed < LEAST_TIME || made >= of {
        return None;
    }
    let per_second = made as f64 / elapsed.as_secs_f64();
    Some(((of - made) as f64 / per_second).ceil() as u64)
}

/// A duration as the overlay gives it: "45 s", "3 min 05 s", "1 h 02 min".
fn duration_text(secs: u64) -> String {
    match secs {
        0..60 => format!("{secs} s"),
        60..3600 => format!("{} min {:02} s", secs / 60, secs % 60),
        _ => format!("{} h {:02} min", secs / 3600, secs / 60 % 60),
    }
}

/// "about 3 min 05 s left", or "estimating time left" with no rate yet.
fn eta_text(eta: Option<u64>) -> String {
    match eta {
        Some(secs) => bogdy_core::i18n::format("overlay.eta_left", &[&duration_text(secs)]),
        None => bogdy_core::i18n::text("overlay.eta_estimating").to_owned(),
    }
}

/// How much of the batch is made: in 65,535ths (a meter's scale) and in
/// whole percent.
fn progress_share(made: u64, of: u64) -> (u16, u64) {
    if of == 0 {
        return (u16::MAX, 100);
    }
    let made = made.min(of);
    ((made * u64::from(u16::MAX) / of) as u16, made * 100 / of)
}

/// The progress as a centred card, while the title is held at its start:
/// the brand, the share made large, the count, what is being done and the
/// time left, and a gold bar.
fn progress_card(made: u64, of: u64, eta: Option<u64>) -> crate::overlay::Panel {
    use crate::overlay::{Band, Chrome, Panel, Row, Span, Tone, theme};
    const COLUMNS: u16 = 44;
    let span = |column: u16, text: String, tone: Tone| Span { column, text, tone };
    let right = |text: String, tone: Tone| {
        let at = COLUMNS.saturating_sub(crate::overlay::columns_of(&text, tone));
        Span { column: at, text, tone }
    };
    let (filled, percent) = progress_share(made, of);
    Panel {
        columns: COLUMNS,
        rows: vec![
            Row {
                band: Band::Plain,
                spans: vec![span(0, "VI".into(), Tone::Mark), span(4, crate::branding::PRODUCT_NAME.into(), Tone::Caps)],
            },
            Row {
                band: Band::Head,
                spans: vec![span(0, format!("{percent}%"), Tone::Heading), right(format!("{made} / {of}"), Tone::Dim)],
            },
            Row {
                band: Band::Plain,
                spans: vec![
                    span(0, bogdy_core::i18n::text("overlay.compiling_pipelines").into(), Tone::Text),
                    right(eta_text(eta), Tone::Dim),
                ],
            },
            Row { band: Band::Meter { parts: vec![(filled, theme::GOLD)], mark: None, thick: 6 }, spans: Vec::new() },
        ],
        chrome: Chrome::Card,
        sidebar: None,
    }
}

/// The progress as a compact card at the top, while the title runs: what
/// is being done, the share and the count, a gold bar, the time left.
fn progress_compact(made: u64, of: u64, eta: Option<u64>) -> crate::overlay::Panel {
    use crate::overlay::{Band, Chrome, Panel, Row, Span, Tone, theme};
    const COLUMNS: u16 = 40;
    let (filled, percent) = progress_share(made, of);
    let count = format!("{made} / {of}");
    let count_at = COLUMNS.saturating_sub(bogdy_core::i18n::display_width(&count) as u16);
    let percent = format!("{percent}%");
    let percent_at = count_at.saturating_sub(bogdy_core::i18n::display_width(&percent) as u16 + 2);
    Panel {
        columns: COLUMNS,
        rows: vec![
            Row {
                band: Band::Plain,
                spans: vec![
                    Span { column: 0, text: bogdy_core::i18n::text("overlay.compiling_pipelines").into(), tone: Tone::Text },
                    Span { column: percent_at, text: percent, tone: Tone::Heading },
                    Span { column: count_at, text: count, tone: Tone::Dim },
                ],
            },
            Row { band: Band::Meter { parts: vec![(filled, theme::GOLD)], mark: None, thick: 4 }, spans: Vec::new() },
            Row { band: Band::Plain, spans: vec![Span { column: 0, text: eta_text(eta), tone: Tone::Dim }] },
        ],
        chrome: Chrome::Hud,
        sidebar: None,
    }
}

#[cfg(test)]
mod progress_tests {
    use std::time::Duration;

    use super::{duration_text, eta_seconds, progress_card, progress_compact, progress_share};

    #[test]
    fn should_give_no_eta_when_too_little_is_made_or_too_soon() {
        assert_eq!(eta_seconds(5, 100, Duration::from_secs(10)), None);
        assert_eq!(eta_seconds(50, 100, Duration::from_secs(1)), None);
        assert_eq!(eta_seconds(100, 100, Duration::from_secs(10)), None);
    }

    #[test]
    fn should_extrapolate_the_rate_when_enough_is_made() {
        // 50 in 10 s: 5 a second, 150 left -> 30 s.
        assert_eq!(eta_seconds(50, 200, Duration::from_secs(10)), Some(30));
    }

    #[test]
    fn should_format_durations_when_seconds_minutes_or_hours() {
        assert_eq!(duration_text(45), "45 s");
        assert_eq!(duration_text(185), "3 min 05 s");
        assert_eq!(duration_text(3720), "1 h 02 min");
    }

    #[test]
    fn should_clamp_the_share_when_made_passes_the_total() {
        assert_eq!(progress_share(0, 0), (u16::MAX, 100));
        assert_eq!(progress_share(5, 4), (u16::MAX, 100));
        assert_eq!(progress_share(1, 4).1, 25);
    }

    #[test]
    fn should_build_both_cards_when_progress_is_shown() {
        assert_eq!(progress_card(10, 40, Some(12)).rows.len(), 4);
        assert_eq!(progress_compact(10, 40, None).rows.len(), 3);
    }

    #[test]
    fn should_fit_the_card_when_the_output_is_720p() {
        assert!(crate::overlay::preview::whole(&progress_card(1234, 2950, Some(185)), 1280, 720).is_some());
    }

    /// Writes PNG previews of the loading card (centred) and the compact
    /// card (top) to `BOGDY_UI_SHOTS`, in English and Spanish; nothing
    /// without it.
    #[test]
    fn should_write_progress_previews_when_asked() {
        use crate::overlay::preview;
        let Some(dir) = std::env::var_os("BOGDY_UI_SHOTS").map(std::path::PathBuf::from) else {
            return;
        };
        std::fs::create_dir_all(&dir).expect("shots folder");
        for lang in ["en", "es"] {
            bogdy_core::i18n::set_language(Some(lang));
            for (w, h, hud, tag) in [(1920u32, 1080u32, 0.75f32, "1080p"), (3840, 2160, 1.5, "4k")] {
                let card = preview::whole(&progress_card(1234, 2950, Some(185)), w, h).expect("fits");
                let mut back = preview::backdrop(w, h);
                preview::lay(&mut back, w, &card, (w - card.width) / 2, (h - card.height) / 2);
                std::fs::write(dir.join(format!("loading-card-{lang}-{tag}.png")), preview::png(w, h, &back))
                    .expect("png");
                let top = preview::at(&progress_compact(212, 640, None), hud);
                let mut back = preview::backdrop(w, h);
                preview::lay(&mut back, w, &top, (w - top.width) / 2, (16.0 * hud).round() as u32);
                std::fs::write(dir.join(format!("loading-compact-{lang}-{tag}.png")), preview::png(w, h, &back))
                    .expect("png");
            }
        }
        bogdy_core::i18n::set_language(Some("en"));
    }
}

/// Title pipelines created (with shaders): graphics and mesh, compute.
static CREATED: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];

/// What a wait of `frame` takes of the budget held in `spent` (frame, spent),
/// and the count updated: [`run_with_frame_budget`]'s rule. `newest`: an
/// older frame than the one held takes nothing and leaves the count.
fn take_frame_budget(spent: &mut (u64, Duration), budget: Duration, frame: u64, newest: bool) -> Duration {
    if newest && spent.0 != u64::MAX && frame < spent.0 {
        return Duration::ZERO;
    }
    if spent.0 != frame {
        *spent = (frame, Duration::ZERO);
    }
    let left = budget.saturating_sub(spent.1);
    spent.1 += left;
    left
}

/// `BOGDY_BUDGET_NEWEST` (V2.1, larp #4283): on unless `=0`.
fn budget_newest() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| {
        let on = bogdy_core::switches::var("BOGDY_BUDGET_NEWEST").is_none_or(|v| v.trim() != "0");
        tracing::info!(on, "pipelines: a wait of an older frame takes none of a newer frame's budget (BOGDY_BUDGET_NEWEST, larp #4283)");
        on
    })
}

/// Waits for `p` while frame `frame` has budget left ([`WAIT_BUDGET`]).
///
/// The frame's budget is one for all threads together: a thread that
/// waits takes what is left of it and gives back what it did not use.
/// Counted only when a wait had ended, the budget was one per thread: each
/// of the title's five recording threads began its first wait of a frame
/// with nothing counted yet and waited the whole half second, 2.5 s of
/// waiting in every frame in which pipelines were being made (several runs:
/// "2504 ms waiting for pipelines" in each such frame).
///
/// VIctory Bogdy V2.1, port of larp #4283 (a17f1384, jfm1894, GPL-3.0; fixes
/// larp #4270): the budget is the newest frame's. A thread still recording
/// an older frame when a newer one has begun gets nothing: reset for it, the
/// count went back to that older frame, the next thread on the newer frame
/// reset it again, and each waited a whole budget (up to twice the budget a
/// frame). `BOGDY_BUDGET_NEWEST=0` brings back the reset on any other frame.
/// `u64::MAX` in the count is "no frame yet".
fn run_with_frame_budget(
    spent_lock: &Mutex<(u64, Duration)>,
    budget: Duration,
    frame: u64,
    f: impl FnOnce(Duration),
) {
    let left = {
        let mut spent = spent_lock.lock().unwrap_or_else(|e| e.into_inner());
        take_frame_budget(&mut spent, budget, frame, budget_newest())
    };
    if left.is_zero() {
        return;
    }
    let started = Instant::now();
    f(left);
    let waited = started.elapsed().min(left);
    {
        let mut spent = spent_lock.lock().unwrap_or_else(|e| e.into_inner());
        // A frame that began meanwhile has its own budget.
        if spent.0 == frame {
            spent.1 = spent.1.saturating_sub(left - waited);
        }
    }
    #[cfg(feature = "diagnostics")]
    crate::copystat::add(
        crate::copystat::C::PipelineWaitUs,
        started.elapsed().as_micros() as u64,
    );
}

fn wait(p: &Arc<Pending>, frame: u64) {
    let _zone = bogdy_tracy::zone!("pipeline: wait in the frame's budget");
    // The frame the budget belongs to, and what was waited of it (or is
    // taken by a thread waiting now).
    static SPENT: Mutex<(u64, Duration)> = Mutex::new((u64::MAX, Duration::ZERO));
    run_with_frame_budget(&SPENT, WAIT_BUDGET, frame, |left| {
        // (A graphics pipeline takes a driver well under the budget mostly;
        // one made here can take longer, and the frame's budget is spent then.)
        if !p.computes() && claim(p) {
            make_here(p);
        } else {
            if bump_on() {
                bump(p);
            }
            until_made(p, left);
        }
    });
}

/// Waits up to `budget` per title frame (shared across all threads) for a
/// worker to finish `p`, never calling `make_here()` on the title thread.
fn wait_budgeted(p: &Arc<Pending>, frame: u64, budget: Duration) {
    let _zone = bogdy_tracy::zone!("pipeline: budgeted worker wait");
    static SPENT: Mutex<(u64, Duration)> = Mutex::new((u64::MAX, Duration::ZERO));
    if bump_on() {
        bump(p);
    }
    if wait_free_on() && no_worker_free_for(p) {
        // Every worker is busy: nothing would take it within the budget.
        return;
    }
    run_with_frame_budget(&SPENT, budget, frame, |left| {
        until_made(p, left);
    });
}

/// Where a pipeline stands with the makers.
const NOT_QUEUED: u8 = 0;
/// Left for the workers when nothing else is queued and the title is not
/// held ([`after_hold`]); not counted in [`WAITING`].
const IDLE: u8 = 1;
/// Listed, or created by the title, and asked for by nothing yet.
const QUEUED: u8 = 2;
/// A draw or dispatch asks for it now ([`ready`]): ahead of the queued.
const REQUESTED: u8 = 3;
const MAKING: u8 = 4;

struct Queue {
    /// Compute pipelines, made ahead of the graphics variants (larp
    /// e168b47): the slowest to make start with every worker free, not as
    /// the last few. `BOGDY_COMPUTE_FIRST=0` queues them with the rest.
    compute_queued: VecDeque<Arc<Pending>>,
    queued: VecDeque<Arc<Pending>>,
    requested: VecDeque<Arc<Pending>>,
    idle: VecDeque<Arc<Pending>>,
    /// Every shader a popped pipeline had ([`Pending::stage_keys`]): the first pipeline with one has the driver compile it.
    started: BTreeSet<usize>,
    /// Of those, the ones the first pipeline is still being made with, and by which worker: until that worker pops
    /// again ([`Queue::done`]).
    compiling: Vec<(usize, usize)>,
}

/// How far into the graphics lane [`Queue::pop_graphics`] looks for a pipeline whose new shaders no other worker is
/// compiling (larp #4434: 4 starts left at 256 against 441 at 64 over a world load's 22,882 pipelines).
const GRAPHICS_SCAN: usize = 256;

/// Whether the graphics lane skips ahead of a pipeline whose new shader another worker is still compiling (the
/// driver compiles a shader at the first pipeline it comes with and reuses it, so several workers on the same new
/// shader compile it once each); on unless `BOGDY_COMPILE_DEDUP=0`.
fn compile_dedup() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var("BOGDY_COMPILE_DEDUP").map_or(true, |v| v.trim() != "0"))
}

/// Whether compute pipelines get their own lane ahead of the graphics ones
/// ([`Queue`]); on unless `BOGDY_COMPUTE_FIRST=0`.
fn compute_first() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var("BOGDY_COMPUTE_FIRST").map_or(true, |v| v.trim() != "0"))
}

impl Queue {
    const fn new() -> Self {
        Self {
            compute_queued: VecDeque::new(),
            queued: VecDeque::new(),
            requested: VecDeque::new(),
            idle: VecDeque::new(),
            started: BTreeSet::new(),
            compiling: Vec::new(),
        }
    }

    /// Worker `worker` made what it popped last (or leaves).
    fn done(&mut self, worker: usize) {
        self.compiling.retain(|&(w, _)| w != worker);
    }

    /// Queues a pipeline, or puts a queued one among those asked for.
    /// Returns whether it is new to the counted queue ([`WAITING`]), or
    /// `None` if nothing changed.
    fn push(&mut self, p: &Arc<Pending>, priority: u8) -> Option<bool> {
        let prev = p.queue_state.load(Ordering::Relaxed);
        if prev >= priority {
            return None;
        }
        p.queue_state.store(priority, Ordering::Relaxed);
        match priority {
            REQUESTED => self.requested.push_back(p.clone()),
            IDLE => {
                self.idle.push_back(p.clone());
                IDLE_QUEUED.fetch_add(1, Ordering::Relaxed);
                return Some(false);
            }
            _ if p.computes() && compute_first() => self.compute_queued.push_back(p.clone()),
            _ => self.queued.push_back(p.clone()),
        }
        Some(prev == NOT_QUEUED || prev == IDLE)
    }

    /// The next pipeline to make, and whether it is counted in [`WAITING`].
    fn pop(&mut self) -> Option<(Arc<Pending>, bool)> {
        self.pop_for(usize::MAX)
    }

    /// The next pipeline for worker `worker` ([`Queue::pop_graphics`] keeps two workers off the same new shader).
    fn pop_for(&mut self, worker: usize) -> Option<(Arc<Pending>, bool)> {
        self.done(worker);
        // A requested entry can have been claimed by a title thread ([`claim`]).
        let requested = std::iter::from_fn(|| self.requested.pop_front())
            .find(|p| p.queue_state.load(Ordering::Relaxed) == REQUESTED);
        // A queued entry can have been asked for since, and claimed.
        let counted = requested
            .or_else(|| {
                std::iter::from_fn(|| self.compute_queued.pop_front())
                    .find(|p| p.queue_state.load(Ordering::Relaxed) == QUEUED)
            })
            .or_else(|| self.pop_graphics());
        let (p, is_counted) = match counted {
            Some(p) => (p, true),
            // (one asked for since sits among the requested too)
            None if !HOLD.load(Ordering::Relaxed) && rt_resolve() == RtResolve::Idle => (
                std::iter::from_fn(|| self.idle.pop_front()).find(|p| p.queue_state.load(Ordering::Relaxed) == IDLE)?,
                false,
            ),
            None => return None,
        };
        for key in p.stage_keys() {
            if self.started.insert(key) {
                self.compiling.push((worker, key));
            }
        }
        p.queue_state.store(MAKING, Ordering::Relaxed);
        Some((p, is_counted))
    }

    /// The first queued graphics pipeline none of whose shaders another worker is compiling for the first time, within
    /// [`GRAPHICS_SCAN`] of the front; else the front one (larp #4434). Only the order changes, never what is made.
    fn pop_graphics(&mut self) -> Option<Arc<Pending>> {
        // A queued entry can have been asked for since, and claimed.
        while self.queued.front().is_some_and(|p| p.queue_state.load(Ordering::Relaxed) != QUEUED) {
            self.queued.pop_front();
        }
        let compiling = &self.compiling;
        let at = if compiling.is_empty() || !compile_dedup() {
            0
        } else {
            self.queued
                .iter()
                .take(GRAPHICS_SCAN)
                .position(|p| {
                    p.queue_state.load(Ordering::Relaxed) == QUEUED && !p.stage_keys().any(|k| compiling.iter().any(|&(_, c)| c == k))
                })
                .unwrap_or(0)
        };
        self.queued.remove(at)
    }
}

/// Pipelines put among the [`IDLE`] ones, and those of them made by idle workers.
static IDLE_QUEUED: AtomicU64 = AtomicU64::new(0);
static IDLE_MADE: AtomicU64 = AtomicU64::new(0);

static QUEUE: Mutex<Queue> = Mutex::new(Queue::new());
static AVAILABLE: Condvar = Condvar::new();

/// Queues `p`, or puts it ahead of the queued for a draw that asks. Queue
/// changes and worker claims happen under the same lock.
fn start(p: &Arc<Pending>, priority: u8) {
    // An ask looks under the lock ([`Queue::push`]): a worker may be about
    // to release the pipeline it is making ([`Pending::make`]).
    if priority != REQUESTED && p.queue_state.load(Ordering::Relaxed) >= priority {
        return;
    }
    if !workers() {
        // (no workers: an idle one waits for a dispatch to ask)
        if priority != IDLE && matches!(p.queue_state.swap(MAKING, Ordering::Relaxed), NOT_QUEUED | IDLE) {
            p.make();
        }
        return;
    }
    let mut queue = QUEUE.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(new) = queue.push(p, priority) {
        if new {
            if p.base.is_some() {
                QUAD_WAITING.fetch_add(1, Ordering::Relaxed);
            }
            PEAK.fetch_max(WAITING.fetch_add(1, Ordering::Relaxed) + 1, Ordering::Relaxed);
        }
        AVAILABLE.notify_one();
    }
}

fn next(worker: usize) -> (Arc<Pending>, bool) {
    let mut queue = QUEUE.lock().unwrap_or_else(|e| e.into_inner());
    loop {
        if let Some(p) = queue.pop_for(worker) {
            return p;
        }
        queue = AVAILABLE.wait(queue).unwrap_or_else(|e| e.into_inner());
    }
}

/// How many workers make pipelines: three quarters of the logical
/// processors, 2 to 24. A worker is busy for the whole of a compile (the
/// driver's compiler runs on the calling thread), and the whole set is
/// made while the title stands at its menu ([`holding_input`]), where it
/// has little to do itself. On a 32-thread PC (16 cores) the
/// driver's compiles run side by side, at a cost each: the 176 compute
/// pipelines over 0.2 s that one run made one or two at a time took 344 s
/// there, 427 s with eight in flight (1.24 times as long each)
/// and 710 s with 24 (an offline warm of that time on an empty cache, our
/// translation on the same threads, 2.06 times): 8 / 1.24 = 6.5 and
/// 24 / 2.06 = 11.7 compiles' worth at once. Offline, 32 threads made the
/// 83,579 listed pipelines anew in 253 s.
///
/// Fewer on a PC with less memory ([`default_workers_for`], larp e168b47,
/// replaces the #528 cap), and more while the title is held at its menu
/// ([`hold_workers_for`]): the second count, of which those past the first
/// leave when the hold ends. `BOGDY_PRELOAD_THREADS` (or `BOGDY_PRELOAD_CPU`)
/// sets one count for both: a number is taken as given; `low`, `medium`,
/// `high` and `max` stay within the memory cap. `BOGDY_HOLD_WORKERS=0`
/// keeps the hold at the steady count.
fn worker_count() -> (usize, usize) {
    let logical = std::thread::available_parallelism().map_or(4, |n| n.get());
    let physical = physical_cores();
    let ram_gib = crate::host::total_physical_ram().map(|b| b >> 30);
    let env_val = std::env::var("BOGDY_PIPELINE_WORKERS")
        .or_else(|_| std::env::var("BOGDY_PRELOAD_THREADS"))
        .or_else(|_| std::env::var("BOGDY_PRELOAD_CPU"))
        .ok();
    let chosen = env_val.as_deref().map(|s| s.trim().to_ascii_lowercase());
    let named = |n: usize| Some(n.min(memory_cap(ram_gib)).max(1));
    let asked = match chosen.as_deref() {
        Some(n) if n.parse::<usize>().is_ok() => n.parse::<usize>().ok().map(|v| v.clamp(1, 32)),
        Some("low") => named((logical / 4).max(1)),
        Some("medium" | "med") => named((logical / 2).max(2)),
        Some("high") => named((logical * 3 / 4).clamp(2, 24)),
        Some("max" | "full") => named(logical.clamp(2, 32)),
        _ => None,
    };
    let hold_extra = std::env::var("BOGDY_HOLD_WORKERS").map_or(true, |v| v.trim() != "0");
    let (workers, while_held) = match asked {
        Some(n) => (n, n),
        None => {
            let steady = steady_workers_for(logical, physical, ram_gib);
            let held = if hold_extra { hold_workers_for(logical, ram_gib).max(steady) } else { steady };
            (steady, held)
        }
    };
    // `BOGDY_AMD_COMPILE_CAP=1`: on AMD at most 8 default workers, its compiler (amdxc64)
    // crashes more under parallel load; a count asked for wins.
    let capped = asked.is_none()
        && bogdy_shader::emit::host_amd_now()
        && std::env::var("BOGDY_AMD_COMPILE_CAP").is_ok_and(|v| v.trim() == "1");
    let (workers, while_held) = if capped { (workers.min(8), while_held.min(8)) } else { (workers, while_held) };
    tracing::info!(
        workers,
        while_held,
        logical,
        physical = ?physical,
        ram_gib = ?ram_gib,
        stack_mib = WORKER_STACK >> 20,
        "host pipeline workers: started"
    );
    (workers, while_held)
}

/// Default pipeline compiler worker count: scaled to CPU threads and capped
/// by physical RAM so concurrent driver compiles (~400-600 MB working set
/// each) do not exhaust system memory on 16-32 GiB PCs (larp e168b47).
fn default_workers_for(logical: usize, ram_gib: Option<u64>) -> usize {
    let cpu_target = (logical * 3 / 4).clamp(2, 24);
    cpu_target.min(memory_cap(ram_gib)).max(2)
}

/// Whether the workers wait below the title's streaming thread, which runs
/// below normal itself (`bogdy_hle` placement lowers the title's idle
/// threads to it; larp PR #996). `BOGDY_PIPELINE_LOWEST=0`: below normal,
/// level with it, as before.
fn pipelines_lowest() -> bool {
    static LOWEST: OnceLock<bool> = OnceLock::new();
    *LOWEST.get_or_init(|| std::env::var("BOGDY_PIPELINE_LOWEST").map_or(true, |v| v.trim() != "0"))
}

/// The workers that take work in world, past the menu's hold and the
/// world's load (the rest wait parked, [`parked`]): `BOGDY_WORLD_WORKERS`
/// as a number, or `half` for half the physical cores (AMD's CPU
/// core-count guidance: the title's own threads want the rest; a 3600X
/// keeps 3), at least 1 and at most `steady`. Unset or `0`: `steady`, as
/// before. The menu's hold, the world's load and the preparation keep
/// every worker (`PLAY_AMD.ps1`'s `max`), so they stay as fast.
fn world_workers(steady: usize, physical: Option<usize>) -> usize {
    world_workers_for(std::env::var("BOGDY_WORLD_WORKERS").ok().as_deref(), steady, physical)
}

/// [`world_workers`] for the switch's value `asked`.
fn world_workers_for(asked: Option<&str>, steady: usize, physical: Option<usize>) -> usize {
    let n = match asked.map(str::trim) {
        Some(v) if v.eq_ignore_ascii_case("half") => physical.map_or(steady, |cores| cores / 2),
        Some(v) => match v.parse::<usize>() {
            Ok(0) | Err(_) => steady,
            Ok(n) => n,
        },
        None => steady,
    };
    n.clamp(1, steady.max(1))
}

/// The steady worker count with no count asked: one per physical core
/// (AMD's CPU core-count guidance: size a pool that runs beside the game
/// by physical cores, its logical twins being the game's), within the
/// memory cap; the hold at the menu still takes every logical processor
/// ([`hold_workers_for`]). `BOGDY_WORKERS_PHYSICAL=0`, or physical cores
/// not known, keeps three quarters of the logical processors
/// ([`default_workers_for`]).
fn steady_workers_for(logical: usize, physical: Option<usize>, ram_gib: Option<u64>) -> usize {
    let by_cores = std::env::var("BOGDY_WORKERS_PHYSICAL").map_or(true, |v| v.trim() != "0");
    match physical {
        Some(cores) if by_cores && cores >= 1 => steady_by_cores(cores.min(logical), ram_gib),
        _ => default_workers_for(logical, ram_gib),
    }
}

/// [`steady_workers_for`] by `cores` physical cores.
fn steady_by_cores(cores: usize, ram_gib: Option<u64>) -> usize {
    cores.clamp(2, 24).min(memory_cap(ram_gib)).max(2)
}

/// The physical processor cores (`GetLogicalProcessorInformationEx`,
/// one record per core), or `None` where the system does not say.
fn physical_cores() -> Option<usize> {
    use windows_sys::Win32::System::SystemInformation::{GetLogicalProcessorInformationEx, RelationProcessorCore};
    let mut size = 0u32;
    // SAFETY: a size query with no buffer.
    unsafe { GetLogicalProcessorInformationEx(RelationProcessorCore, std::ptr::null_mut(), &mut size) };
    if size == 0 {
        return None;
    }
    let mut buffer = vec![0u64; (size as usize).div_ceil(8)];
    // SAFETY: a buffer of `size` bytes, 8-aligned.
    let ok = unsafe { GetLogicalProcessorInformationEx(RelationProcessorCore, buffer.as_mut_ptr().cast(), &mut size) };
    if ok == 0 {
        return None;
    }
    // Each record begins with its relationship and its size in bytes (two u32).
    let bytes = buffer.as_ptr().cast::<u8>();
    let (mut at, mut cores) = (0usize, 0usize);
    while at + 8 <= size as usize {
        // SAFETY: inside the written part of the buffer.
        let record = unsafe { bytes.add(at + 4).cast::<u32>().read_unaligned() } as usize;
        if record == 0 {
            break;
        }
        cores += 1;
        at += record;
    }
    (cores > 0).then_some(cores)
}

/// The stack each pipeline worker gets: the driver's compiler runs on the
/// calling thread, and AMD's RDNA guide says not to compile on threads
/// with small stacks (Rust's default is 2 MiB). `BOGDY_WORKER_STACK_MB`
/// sets another size (1 to 64; 0 keeps Rust's default).
const WORKER_STACK: usize = 8 << 20;

/// [`WORKER_STACK`] or the size `BOGDY_WORKER_STACK_MB` asks for; `None`
/// for Rust's default.
pub(crate) fn worker_stack() -> Option<usize> {
    match std::env::var("BOGDY_WORKER_STACK_MB").ok().and_then(|v| v.trim().parse::<usize>().ok()) {
        Some(0) => None,
        Some(mb) => Some(mb.clamp(1, 64) << 20),
        None => Some(WORKER_STACK),
    }
}

/// `BOGDY_COMPILE_RAM_GUARD=1` (V2.1 test3, off by default; idea from skuza-oss/vodka v0.5.4,
/// 901ec6c, #239, GPL-3.0): a pipeline worker past the first two checks (every 8th job, or each
/// time while held back) the PC's available physical memory and commit headroom; below 2 GiB
/// either, it waits 100 ms and looks again, until both are back above 3 GiB. Two workers always
/// go on, so nothing waits for good. Off: never asked.
fn ram_guard_holds(worker: usize) -> bool {
    const LOW: u64 = 2 << 30;
    const RESUME: u64 = 3 << 30;
    static ON: OnceLock<bool> = OnceLock::new();
    static HELD: AtomicBool = AtomicBool::new(false);
    static SAID: AtomicBool = AtomicBool::new(false);
    static CHECKS: AtomicU64 = AtomicU64::new(0);
    let on = *ON.get_or_init(|| {
        let on = std::env::var("BOGDY_COMPILE_RAM_GUARD").is_ok_and(|v| matches!(v.trim(), "1" | "on"));
        tracing::info!(on, "host pipeline workers: held back while physical memory or commit is short (BOGDY_COMPILE_RAM_GUARD)");
        on
    });
    if !on || worker < 2 {
        return false;
    }
    let held = HELD.load(Ordering::Relaxed);
    if !held && CHECKS.fetch_add(1, Ordering::Relaxed) % 8 != 0 {
        return false;
    }
    use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    // SAFETY: plain data the call fills in.
    let mut m: MEMORYSTATUSEX = unsafe { std::mem::zeroed() };
    m.dwLength = std::mem::size_of::<MEMORYSTATUSEX>() as u32;
    // SAFETY: a sized structure.
    if unsafe { GlobalMemoryStatusEx(&mut m) } == 0 {
        return false;
    }
    let bar = if held { RESUME } else { LOW };
    let short = m.ullAvailPhys < bar || m.ullAvailPageFile < bar;
    HELD.store(short, Ordering::Relaxed);
    if short {
        if !SAID.swap(true, Ordering::Relaxed) {
            tracing::warn!(
                avail_phys_mb = m.ullAvailPhys >> 20,
                avail_commit_mb = m.ullAvailPageFile >> 20,
                "host pipeline workers: memory short; workers past the first two wait (BOGDY_COMPILE_RAM_GUARD)"
            );
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    short
}

/// The most workers a PC's memory lets compile at once.
fn memory_cap(ram_gib: Option<u64>) -> usize {
    // (A PC sold with n GiB reports a little under it: 31 for 32.)
    match ram_gib {
        Some(gb) if gb <= 16 => 4,
        Some(gb) if gb <= 24 => 6,
        Some(gb) if gb <= 32 => 12,
        Some(gb) if gb <= 64 => 16,
        Some(_) => 24,
        None => 8,
    }
}

/// How many workers make pipelines while the title is held at its menu
/// ([`holding_input`]): one for each logical processor, up to 24 and to what
/// the memory lets ([`memory_cap`]).
fn hold_workers_for(logical: usize, ram_gib: Option<u64>) -> usize {
    logical.clamp(2, 24).min(memory_cap(ram_gib)).max(default_workers_for(logical, ram_gib))
}

/// Whether worker `index` leaves: one of those only the hold has
/// ([`hold_workers_for`]), once the hold is over.
fn leaves(index: usize, steady: usize, holding: bool) -> bool {
    index >= steady && !holding
}

/// Whether worker `index` waits without taking work: one past the count
/// for the world ([`world_workers`]) while nothing holds the title for
/// pipelines (`busy`: the menu's hold, the world's load, the preparation).
fn parked(index: usize, world: usize, busy: bool) -> bool {
    index >= world && !busy
}

/// Set once the hold at the menu has ended (or never started for good):
/// until then the hold-only workers stay, even before the hold begins.
static HOLD_ENDED: AtomicBool = AtomicBool::new(false);

/// Starts the workers ([`worker_count`]) on first use.
fn workers() -> bool {
    static RUNNING: OnceLock<bool> = OnceLock::new();
    *RUNNING.get_or_init(|| {
        let mut running = false;
        let (steady, while_held) = worker_count();
        // In world, past the load: fewer work, the rest wait parked
        // ([`world_workers`]); during the world's load (the title held in
        // [`wait_until_all_made`]) and the preparation all of them work.
        let logical = std::thread::available_parallelism().map_or(4, |n| n.get());
        let world = world_workers(steady, physical_cores().map(|c| c.min(logical)));
        tracing::info!(world, steady, "host pipeline workers: in world past the load (BOGDY_WORLD_WORKERS)");
        crate::v12::note("WORLD_WORKERS", format!("{world} in world of {steady}"));
        for i in 0..while_held {
            let mut builder = std::thread::Builder::new().name(format!("bogdy-pipelines-{i}"));
            if let Some(stack) = worker_stack() {
                builder = builder.stack_size(stack);
            }
            let spawned = builder.spawn(move || {
                    // (Its handle is in `boost::WORKERS` for a waiting draw to
                    // raise it, `BOGDY_COMPILE_BOOST`.)
                    crate::cores::ccx_bulk_thread();
                    let registered = super::boost::WORKERS.add_current(i);
                    let mut raised: Option<i32> = None;
                    loop {
                        let holding = holding_input() || !HOLD_ENDED.load(Ordering::Relaxed);
                        if leaves(i, steady, holding) {
                            super::boost::WORKERS.remove(i);
                            QUEUE.lock().unwrap_or_else(|e| e.into_inner()).done(i);
                            WORKERS.fetch_sub(1, Ordering::Relaxed);
                            tracing::debug!(worker = i, "host pipeline workers: a hold-only worker left");
                            return;
                        }
                        if parked(i, world, holding || AT_PHASES.load(Ordering::Relaxed) || PREPARING.load(Ordering::Relaxed)) {
                            std::thread::sleep(Duration::from_millis(200));
                            continue;
                        }
                        // `BOGDY_COMPILE_RAM_GUARD=1`: workers past the first two wait while
                        // the PC's memory is short ([`ram_guard_holds`]).
                        if ram_guard_holds(i) {
                            continue;
                        }
                        let asked = Instant::now();
                        let (p, counted) = next(i);
                        // Below the title's own threads (loading, recording),
                        // but at normal while it is held at its menu if asked
                        // ([`raise_in_hold`]).
                        let want = want_priority();
                        if registered {
                            apply_priorities();
                        } else if raised != Some(want) {
                            raised = Some(want);
                            // SAFETY: a plain call on our own thread.
                            unsafe {
                                use windows::Win32::System::Threading::*;
                                let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY(want));
                            }
                        }
                        let began = Instant::now();
                        BUSY.fetch_add(1, Ordering::Relaxed);
                        p.make();
                        BUSY.fetch_sub(1, Ordering::Relaxed);
                        let ns = |d: Duration| u64::try_from(d.as_nanos()).unwrap_or(u64::MAX);
                        WORKER_NS[0].fetch_add(ns(began - asked), Ordering::Relaxed);
                        WORKER_NS[1].fetch_add(ns(began.elapsed()), Ordering::Relaxed);
                        if counted {
                            finished(&p);
                        } else if IDLE_MADE.fetch_add(1, Ordering::Relaxed) + 1 == IDLE_QUEUED.load(Ordering::Relaxed) {
                            tracing::info!(
                                made = IDLE_QUEUED.load(Ordering::Relaxed),
                                "pipelines: the ones left for idle workers (CS_RaytracingResolve) are made"
                            );
                        }
                    }
                });
            if let Err(e) = spawned {
                tracing::warn!(error = %e, "host pipeline workers: one not started");
            } else {
                WORKERS.fetch_add(1, Ordering::Relaxed);
                running = true;
            }
        }
        running
    })
}

/// Whether the workers run at normal priority while the title is held at
/// its menu ([`holding_input`]), and below normal only from then on.
/// `BOGDY_PIPELINE_HOLD_PRIORITY=normal|below`.
fn raise_in_hold() -> bool {
    static RAISE: OnceLock<bool> = OnceLock::new();
    *RAISE.get_or_init(|| parse_raise_in_hold(std::env::var("BOGDY_PIPELINE_HOLD_PRIORITY").ok().as_deref()))
}

fn parse_raise_in_hold(value: Option<&str>) -> bool {
    match value.map(|v| v.trim().to_ascii_lowercase()).as_deref() {
        Some("normal" | "1") => true,
        Some("below" | "below_normal" | "0") => false,
        _ => RAISE_IN_HOLD_DEFAULT,
    }
}

const RAISE_IN_HOLD_DEFAULT: bool = false;

/// The priority the workers run at now: normal while the title is held at its
/// menu (if asked) or a draw waits for a pipeline (`super::boost`), else
/// lowest (below normal with `BOGDY_PIPELINE_LOWEST=0`).
fn want_priority() -> i32 {
    super::boost::priority(raised_now(holding_input(), raise_in_hold()), super::boost::boosted(), pipelines_lowest())
}

/// Sets every registered worker to [`want_priority`].
pub(super) fn apply_priorities() {
    super::boost::WORKERS.apply(want_priority());
}

/// Whether a worker runs at normal priority for the pipeline it makes next.
fn raised_now(holding: bool, raise_in_hold: bool) -> bool {
    holding && raise_in_hold
}

/// The workers' time since the start, in ns: waiting for a pipeline to
/// make, and making them (of which the translations' and the host's are
/// `TRANSLATION_NS` and the blobs' counts). Read by [`say_drained`].
static WORKER_NS: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];

/// The most pipelines waiting at once since the workers last ran out.
static PEAK: AtomicU64 = AtomicU64::new(0);

/// The workers ran out of work: the "host pipelines: all made" line, after
/// a batch of 10 or more.
fn say_drained() {
    use super::blobs::{LOADED, MADE};
    if PEAK.swap(0, Ordering::Relaxed) >= 10 {
        tracing::debug!(
            made = MADE.load(Ordering::Relaxed),
            loaded = LOADED.load(Ordering::Relaxed),
            made_by_title_threads = MADE_HERE.load(Ordering::Relaxed),
            kept_for_draws = KEPT_FOR_DRAWS.load(Ordering::Relaxed),
            kept_compute = KEPT_COMPUTE.load(Ordering::Relaxed),
            released_unasked = RELEASED.load(Ordering::Relaxed),
            not_made_blob_on_disk = super::blobs::PASSED_OVER.load(Ordering::Relaxed),
            lasting_waits_kept = KEPT[0].load(Ordering::Relaxed),
            lasting_waits_lost = KEPT[1].load(Ordering::Relaxed),
            lasting_wait_ms = KEPT_MS.load(Ordering::Relaxed),
            created_graphics = CREATED[0].load(Ordering::Relaxed),
            created_compute = CREATED[1].load(Ordering::Relaxed),
            short_wait_episodes = SHORT[0].load(Ordering::Relaxed),
            short_wait_episode_ms = SHORT[1].load(Ordering::Relaxed),
            watchdog_feeds = FEEDS.load(Ordering::Relaxed),
            resident_gb = format_args!("{:.1}", crate::host::private_resident() as f64 / 1e9),
            workers_waiting_s = WORKER_NS[0].load(Ordering::Relaxed) / 1_000_000_000,
            workers_making_s = WORKER_NS[1].load(Ordering::Relaxed) / 1_000_000_000,
            translating_s = super::TRANSLATION_NS[0].load(Ordering::Relaxed) / 1_000_000_000,
            waiting_for_translations_s =
                super::TRANSLATION_NS[1].load(Ordering::Relaxed) / 1_000_000_000,
            "host pipelines: all made"
        );
    }
}

/// Breakable-glass alpha prepass pixel shader that crashes AMD's `amdxc64`
/// shader compiler (RX 9060 XT / 9070 XT; RDNA 3 named too). Skipped on every
/// AMD card, as in V2.0 (V2.1 audit: framepace #152's RDNA 4-only skip is not
/// proven on RDNA 2/3); `BOGDY_AMD_GLASS_PREPASS=1` keeps it. The switch has
/// no effect on other vendors' cards, which always compile it.
const AMD_GLASS_PREPASS: &str = "cad3ecfdcdcf2a7d";

/// Shader hashes whose pipelines are skipped via `BOGDY_LEAVE_OUT=<hash>[,...]`.
fn leave_out() -> &'static [String] {
    static HASHES: OnceLock<Vec<String>> = OnceLock::new();
    HASHES.get_or_init(|| {
        std::env::var("BOGDY_LEAVE_OUT")
            .unwrap_or_default()
            .split(',')
            .map(|h| h.trim().to_ascii_lowercase())
            .filter(|h| h.len() == 16 && h.bytes().all(|b| b.is_ascii_hexdigit()))
            .collect()
    })
}

fn amd_glass_left_out(shaders: &[Arc<Shader>]) -> bool {
    static SKIP: OnceLock<bool> = OnceLock::new();
    let skip = *SKIP.get_or_init(|| {
        amd_glass_skip(
            std::env::var("BOGDY_AMD_GLASS_PREPASS").ok().as_deref(),
            crate::host::host().and_then(|h| h.adapter_ids()),
        )
    });
    skip && shaders.iter().any(|s| s.hash.eq_ignore_ascii_case(AMD_GLASS_PREPASS))
}

fn amd_glass_skip(asked: Option<&str>, adapter: Option<(u32, u32)>) -> bool {
    let amd = adapter.is_some_and(|(vendor, _)| vendor == 0x1002);
    amd && asked.map(str::trim) != Some("1")
}

/// Two meshlet-cull compute programs an RDNA 4 card loses the device in.
///
/// VIctory Bogdy beta12 (`VICTORY_RDNA4_CULL_SKIP`), from nazesaria/VIctory
/// 3b80921 (as ported in PastiiJay/klbf-lab 7837a7d), GPL-3.0-or-later: on an
/// RX 9070 XT the device was lost about 170 s into the opening cutscene in
/// about 30 % of runs (4 of 13), each time, DRED says, at an indirect
/// dispatch of one of these two programs, at an address no allocation holds
/// (fxceless/victory-fork#703; Marvisak/VIctory#59). Left out, 64 runs of
/// that cutscene in a row lost nothing, and the captures showed the
/// characters and the scene whole: the meshlets these passes would have
/// culled are drawn.
const RDNA4_CULLS: [&str; 2] = ["0452fc2d2e2fc4c3", "fc5e66f8f873d3bb"];

/// PCI device ids of RDNA 4 cards: Navi 48 (RX 9070 XT, RX 9070) and Navi 44
/// (RX 9060 XT).
const RDNA4: [u32; 3] = [0x7550, 0x7551, 0x7590];

/// Whether [`RDNA4_CULLS`] are left out: on an RDNA 4 card unless
/// `VICTORY_RDNA4_CULL_SKIP=0`, on any card with `=1`.
fn rdna4_culls_left_out() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        let on = rdna4_cull_skip(
            std::env::var("VICTORY_RDNA4_CULL_SKIP").ok().as_deref(),
            crate::host::host().and_then(|h| h.adapter_ids()),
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
        .any(|s| RDNA4_CULLS.iter().any(|h| s.hash.eq_ignore_ascii_case(h)))
        && rdna4_culls_left_out()
    {
        return Some("a meshlet cull an RDNA 4 card loses the device in (VICTORY_RDNA4_CULL_SKIP=0 keeps it)");
    }
    if !leave_out().is_empty() && shaders.iter().any(|s| leave_out().contains(&s.hash)) {
        return Some("named in BOGDY_LEAVE_OUT");
    }
    if amd_glass_left_out(shaders) {
        return Some("AMD amdxc64 breakable-glass prepass crash workaround (BOGDY_AMD_GLASS_PREPASS=1 keeps it)");
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_repeat_only_in_the_frame_of_the_drop() {
        assert!(!same_frame_repeat(u64::MAX, u64::MAX));
        assert!(!same_frame_repeat(u64::MAX, 5));
        assert!(same_frame_repeat(5, 5));
        assert!(!same_frame_repeat(5, 6));
    }

    #[test]
    fn should_give_an_older_frame_nothing_when_budget_newest() {
        let budget = Duration::from_millis(500);
        let mut spent = (u64::MAX, Duration::ZERO);
        assert_eq!(take_frame_budget(&mut spent, budget, 11, true), budget);
        spent.1 = Duration::from_millis(100); // frame 11 gave back what it did not use
        let after_11 = spent;
        assert_eq!(take_frame_budget(&mut spent, budget, 10, true), Duration::ZERO);
        assert_eq!(spent, after_11, "the older frame left the count alone");
        assert_eq!(take_frame_budget(&mut spent, budget, 11, true), Duration::from_millis(400));
        assert_eq!(take_frame_budget(&mut spent, budget, 12, true), budget);
        assert_eq!(spent.0, 12);
    }

    #[test]
    fn should_reset_for_any_other_frame_when_budget_newest_off() {
        let budget = Duration::from_millis(500);
        let mut spent = (11, Duration::from_millis(100));
        assert_eq!(take_frame_budget(&mut spent, budget, 10, false), budget);
        assert_eq!(spent, (10, budget));
    }

    #[test]
    fn should_skip_wait_only_for_quad_variants_unless_quad_wait_set() {
        assert!(skips_wait(true, false));
        assert!(!skips_wait(true, true));
        assert!(!skips_wait(false, false));
        assert!(!skips_wait(false, true));
        assert!(!parse_quad_wait(None));
        assert!(parse_quad_wait(Some(" 1 ")));
        assert!(!parse_quad_wait(Some("0")));
        assert!(!parse_quad_wait(Some("yes")));
    }

    #[test]
    fn should_hold_quad_variant_only_in_first_frames_after_ask() {
        assert!(in_hold_window(100, 100));
        assert!(in_hold_window(100, 103));
        assert!(!in_hold_window(100, 104));
        assert!(!in_hold_window(u64::MAX, 5));
        assert_eq!(parse_wait_budget(Some("3")), Some(Duration::from_millis(3)));
        assert_eq!(parse_wait_budget(Some("0")), None);
        assert_eq!(parse_wait_budget(None), None);
    }

    #[test]
    fn should_keep_only_drawn_quad_variants_unless_all_is_asked() {
        assert_eq!(parse_keep_quad(None), KeepQuad::Drawn);
        assert_eq!(parse_keep_quad(Some("1")), KeepQuad::Drawn);
        assert_eq!(parse_keep_quad(Some(" 0 ")), KeepQuad::Off);
        assert_eq!(parse_keep_quad(Some("off")), KeepQuad::Off);
        assert_eq!(parse_keep_quad(Some("all")), KeepQuad::All);
        assert_eq!(parse_keep_quad(Some("2")), KeepQuad::All);
        assert_eq!(parse_keep_quad(Some("yes")), KeepQuad::Drawn);
    }

    #[test]
    fn should_hold_first_quad_asks_by_default_only_when_drawn_and_unset() {
        assert_eq!(hold_budget_for(None, KeepQuad::Drawn), Some(DRAWN_QUAD_HOLD));
        assert_eq!(hold_budget_for(None, KeepQuad::Off), None);
        assert_eq!(hold_budget_for(None, KeepQuad::All), None);
        assert_eq!(hold_budget_for(Some("0"), KeepQuad::Drawn), None);
        assert_eq!(hold_budget_for(Some("7"), KeepQuad::Off), Some(Duration::from_millis(7)));
    }

    #[test]
    fn should_leave_rdna4_culls_out_only_on_rdna4_unless_asked() {
        assert!(rdna4_cull_skip(None, Some((0x1002, 0x7590))));
        assert!(rdna4_cull_skip(None, Some((0x1002, 0x7550))));
        assert!(!rdna4_cull_skip(None, Some((0x1002, 0x73bf))));
        assert!(!rdna4_cull_skip(None, Some((0x10de, 0x7590))));
        assert!(!rdna4_cull_skip(None, None));
        assert!(!rdna4_cull_skip(Some("0"), Some((0x1002, 0x7590))));
        assert!(rdna4_cull_skip(Some(" 1 "), Some((0x10de, 0x2684))));
        assert!(!rdna4_cull_skip(Some("x"), None));
    }

    #[test]
    fn should_skip_amd_glass_prepass_on_every_amd_card_unless_asked() {
        for device in RDNA4 {
            assert!(amd_glass_skip(None, Some((0x1002, device))));
            assert!(!amd_glass_skip(Some("1"), Some((0x1002, device))));
        }
        assert!(amd_glass_skip(None, Some((0x1002, 0x744c))));
        assert!(amd_glass_skip(Some("0"), Some((0x1002, 0x744c))));
        assert!(!amd_glass_skip(Some("1"), Some((0x1002, 0x744c))));
        // No effect on NVIDIA, whatever the switch says.
        assert!(!amd_glass_skip(None, Some((0x10de, 0x2684))));
        assert!(!amd_glass_skip(Some("0"), Some((0x10de, 0x2684))));
        assert!(!amd_glass_skip(None, None));
    }

    #[test]
    fn rt_resolve_waits_for_idle_workers_and_counts_once_asked() {
        let resolve = Arc::new(Pending::new(
            vec![super::super::shader("compute", b"synthetic CS_RaytracingResolve_0_Wrapped")],
            None,
        ));
        let other = Arc::new(Pending::new(vec![super::super::shader("compute", b"synthetic CS_Other_Wrapped")], None));
        assert!(after_hold(&resolve));
        assert!(!after_hold(&other));
        let mut q = Queue::new();
        // Left for idle workers: not counted, made after the counted ones.
        assert_eq!(q.push(&resolve, IDLE), Some(false));
        assert_eq!(q.push(&other, QUEUED), Some(true));
        let (first, counted) = q.pop().unwrap();
        assert!(Arc::ptr_eq(&first, &other) && counted);
        // A dispatch asks for it: counted from then on, ahead of everything.
        assert_eq!(q.push(&resolve, REQUESTED), Some(true));
        let (next, counted) = q.pop().unwrap();
        assert!(Arc::ptr_eq(&next, &resolve) && counted);
        // Its idle entry is passed over.
        assert!(q.pop().is_none());
        // Idle and never asked for: made uncounted.
        let lone = Arc::new(Pending::new(
            vec![super::super::shader("compute", b"another CS_RaytracingResolve_1_Wrapped")],
            None,
        ));
        assert_eq!(q.push(&lone, IDLE), Some(false));
        // Idle entries wait while the listed ones hold the title's input
        // (HOLD): a test in this process that creates pipelines (the
        // catalog's) starts the listed queue, which sets it once. Released
        // here, again if that start comes after.
        let mut popped = None;
        for _ in 0..200 {
            HOLD.store(false, Ordering::Relaxed);
            popped = q.pop();
            if popped.is_some() {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        let (last, counted) = popped.unwrap();
        assert!(Arc::ptr_eq(&last, &lone) && !counted);
    }

    #[test]
    fn parse_wait_budget_handles_opt_in_values() {
        assert_eq!(parse_wait_budget(None), None);
        assert_eq!(parse_wait_budget(Some("")), None);
        assert_eq!(parse_wait_budget(Some("0")), None);
        assert_eq!(parse_wait_budget(Some(" 0 ")), None);
        assert_eq!(parse_wait_budget(Some("-5")), None);
        assert_eq!(parse_wait_budget(Some("invalid")), None);
        assert_eq!(parse_wait_budget(Some("8")), Some(Duration::from_millis(8)));
        assert_eq!(parse_wait_budget(Some(" 12 ")), Some(Duration::from_millis(12)));
    }

    #[test]
    fn default_workers_are_capped_by_memory_and_never_exceed_the_processors_share() {
        // 12 threads: 9 by the processors, 8 with 32 GiB (reported as 31).
        assert_eq!(default_workers_for(12, Some(31)), 9);
        assert_eq!(default_workers_for(12, Some(32)), 9);
        assert_eq!(default_workers_for(24, Some(31)), 12);
        assert_eq!(default_workers_for(12, Some(15)), 4);
        assert_eq!(default_workers_for(12, Some(23)), 6);
        assert_eq!(default_workers_for(12, Some(63)), 9);
        // By physical cores: a 3600X (6 cores) keeps 6, within the memory cap.
        assert_eq!(steady_by_cores(6, Some(47)), 6);
        assert_eq!(steady_by_cores(6, Some(15)), 4);
        assert_eq!(steady_by_cores(1, Some(47)), 2);
        assert_eq!(steady_by_cores(32, Some(127)), 24);
        // In world: half the physical cores (3600X: 3), an asked count, or 0 for the held count.
        assert_eq!(world_workers_for(Some("half"), 12, Some(6)), 3);
        assert_eq!(world_workers_for(Some("half"), 12, Some(1)), 1);
        assert_eq!(world_workers_for(None, 12, Some(6)), 12);
        assert_eq!(world_workers_for(Some("0"), 12, Some(6)), 12);
        assert_eq!(world_workers_for(Some("5"), 12, Some(6)), 5);
        assert_eq!(world_workers_for(Some("50"), 12, Some(6)), 12);
        assert!(parked(3, 3, false));
        assert!(!parked(3, 3, true));
        assert!(!parked(2, 3, false));
        assert!(parse_on_unless_zero(None));
        assert!(parse_on_unless_zero(Some("1")));
        assert!(!parse_on_unless_zero(Some(" 0 ")));
        assert_eq!(default_workers_for(12, None), 8);
        // A large PC keeps what it had without the cap.
        assert_eq!(default_workers_for(32, Some(63)), 16);
        assert_eq!(default_workers_for(32, Some(127)), 24);
        assert_eq!(default_workers_for(64, Some(255)), 24);
        // Never fewer than 2, and memory never raises the count.
        assert_eq!(default_workers_for(1, Some(7)), 2);
        assert_eq!(default_workers_for(4, Some(127)), 3);
    }

    fn pending(stage: &'static str, name: &str) -> Arc<Pending> {
        let shader = Arc::new(Shader {
            stage,
            hash: name.to_owned(),
            container: Default::default(),
            translated: OnceLock::new(),
            quad: OnceLock::new(),
            stores_any: OnceLock::new(),
        });
        Arc::new(Pending::new(vec![shader], None))
    }

    /// A pipeline of `(stage, hash, stores)` programs.
    fn with_stores(programs: &[(&'static str, &str, bool)]) -> Pending {
        let shaders = programs.iter().map(|&(stage, hash, stores)| {
            Arc::new(Shader {
                stage,
                hash: hash.to_owned(),
                container: Default::default(),
                translated: OnceLock::new(),
                quad: OnceLock::new(),
                stores_any: OnceLock::from(stores),
            })
        });
        Pending::new(shaders.collect(), None)
    }

    #[test]
    fn should_skip_only_new_draws_that_store_nothing() {
        assert!(may_skip(&with_stores(&[("mesh", "m", false), ("pixel", "p", false)])));
        assert!(!may_skip(&with_stores(&[("mesh", "m", false), ("pixel", "p", true)])));
        assert!(!may_skip(&with_stores(&[("mesh", "m", true), ("pixel", "p", false)])));
        // Made for its blob already: made from it in a millisecond, it waits.
        let warmed = with_stores(&[("vertex", "v", false), ("pixel", "p", false)]);
        warmed.warmed.store(true, Ordering::Relaxed);
        assert!(!may_skip(&warmed));
        // Code not known counts as storing.
        assert!(!may_skip(&Pending::new(vec![pending("pixel", "unknown").shaders[0].clone()], None)));
        // Lasting (a dispatch, a bake's pixel program): never skipped.
        assert!(!may_skip(&with_stores(&[("compute", "c", false)])));
        let bake = crate::draw::BAKE_PIXEL_SHADERS[0];
        assert!(!may_skip(&with_stores(&[("vertex", "v", false), ("pixel", bake, false)])));
    }

    #[test]
    fn should_skip_new_pipelines_only_within_their_window() {
        assert!(skip_window_open(u64::MAX, 0, 2000));
        assert!(skip_window_open(10_000, 11_999, 2000));
        assert!(!skip_window_open(10_000, 12_000, 2000));
        assert!(skip_window_open(10_000, 9_000, 2000));
    }

    fn drained(queue: &mut Queue) -> Vec<String> {
        std::iter::from_fn(|| queue.pop()).map(|(p, _)| p.shaders[0].hash.clone()).collect()
    }

    /// Two workers do not start pipelines sharing a new shader at once (larp #4434): the second takes the next one without it.
    #[test]
    fn queue_keeps_workers_off_a_shader_being_compiled() {
        let shader = |name: &str| Arc::new(Shader { stage: "pixel", hash: name.to_owned(), container: Default::default(), translated: OnceLock::new(), quad: OnceLock::new(), stores_any: OnceLock::new() });
        let (a, b) = (shader("a"), shader("b"));
        let [a1, a2, b1] = [Arc::new(Pending::new(vec![a.clone()], None)), Arc::new(Pending::new(vec![a], None)), Arc::new(Pending::new(vec![b], None))];
        let mut queue = Queue::new();
        for p in [&a1, &a2, &b1] {
            assert_eq!(queue.push(p, QUEUED), Some(true));
        }
        let first = queue.pop_for(0).unwrap().0;
        assert!(Arc::ptr_eq(&first, &a1));
        // Worker 1 would start a2 on a shader worker 0 is compiling: it takes b1 instead.
        let second = queue.pop_for(1).unwrap().0;
        assert!(Arc::ptr_eq(&second, &b1));
        // Worker 0 done: a2 is next.
        let third = queue.pop_for(0).unwrap().0;
        assert!(Arc::ptr_eq(&third, &a2));
    }

    #[test]
    fn queue_makes_asked_first_then_compute_then_graphics() {
        let mut queue = Queue::new();
        let [v1, c1, v2, c2] =
            [pending("vertex", "v1"), pending("compute", "c1"), pending("vertex", "v2"), pending("compute", "c2")];
        for p in [&v1, &c1, &v2, &c2] {
            assert_eq!(queue.push(p, QUEUED), Some(true));
        }
        // Queued again changes nothing; asked for, it goes ahead of all.
        assert_eq!(queue.push(&v1, QUEUED), None);
        assert_eq!(queue.push(&v2, REQUESTED), Some(false));
        assert_eq!(drained(&mut queue), ["v2", "c1", "c2", "v1"]);
        assert_eq!(v1.queue_state.load(Ordering::Relaxed), MAKING);
    }

    #[test]
    fn queue_passes_over_one_a_title_thread_claimed() {
        let mut queue = Queue::new();
        let [a, b] = [pending("compute", "a"), pending("compute", "b")];
        queue.push(&a, QUEUED);
        queue.push(&b, QUEUED);
        a.queue_state.store(MAKING, Ordering::Relaxed);
        assert_eq!(drained(&mut queue), ["b"]);
    }

    #[test]
    fn hold_priority_switch_parses() {
        assert!(parse_raise_in_hold(Some("normal")));
        assert!(parse_raise_in_hold(Some(" 1 ")));
        assert_eq!(parse_raise_in_hold(Some("other")), RAISE_IN_HOLD_DEFAULT);
        assert!(!parse_raise_in_hold(Some("Below")));
        assert_eq!(parse_raise_in_hold(None), RAISE_IN_HOLD_DEFAULT);
    }

    #[test]
    fn the_hold_has_a_worker_for_each_processor_within_the_memory_and_the_extra_leave_after() {
        assert_eq!(hold_workers_for(12, Some(31)), 12);
        assert_eq!(hold_workers_for(12, Some(15)), 4);
        assert_eq!(hold_workers_for(12, Some(23)), 6);
        assert_eq!(hold_workers_for(16, Some(31)), 12);
        assert_eq!(hold_workers_for(32, Some(63)), 16);
        assert_eq!(hold_workers_for(64, Some(255)), 24);
        assert_eq!(hold_workers_for(1, None), 2);
        for (logical, ram) in [(1, None), (4, Some(7)), (12, Some(31)), (32, Some(127)), (128, Some(15))] {
            assert!(hold_workers_for(logical, ram) >= default_workers_for(logical, ram), "{logical} {ram:?}");
        }
        // Workers 0..9 stay; 9..12 leave once the hold is over, not before.
        assert!(!leaves(8, 9, false));
        assert!(!leaves(9, 9, true));
        assert!(leaves(9, 9, false));
        assert!(leaves(11, 9, false));
    }

    #[test]
    fn workers_are_raised_only_while_the_title_is_held_and_only_if_asked() {
        assert!(raised_now(true, true));
        assert!(!raised_now(false, true));
        assert!(!raised_now(true, false));
        assert!(!raised_now(false, false));
    }
}
