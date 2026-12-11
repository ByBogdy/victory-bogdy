//! The card's memory as one budget for the whole layer: what the system
//! allows, what the layer aims to stay under, and what each pool may be
//! asked to give up for it.
//!
//! The system accounts a budget of the card's own memory to the process and
//! does not refuse what goes past it: it moves the excess to the PC's
//! memory, the card then reads it from there, and frames take seconds until
//! the device is removed (two release runs on a card with a budget of
//! 7.1 GB, as a Series S: 11.8 and 13.6 GB in use at the removal). Nothing
//! of the title's sizes itself by the host's card (its budgets are constants
//! by console), so the bound is the layer's to keep. `crate::hostmem` is
//! the account of what each pool holds; this module is what is done with it.
//!
//! **The figures.** The system's budget and use ([`figures`]) are asked once
//! a frame and held: every reader in a frame goes by the same figures, and
//! a copy made on a title thread costs no call into the system. The launch
//! may name a lower budget (`bogdy run --card-budget`, [`ask`]): for a
//! card other programs share, and for a run on a large card that is to
//! behave as a small one.
//!
//! **The target** is the budget less a margin ([`Figures::target`]): the
//! system's budget moves by hundreds of MB while a title runs, and what no
//! pool names (the runtime's and the driver's own) grows with it. The layer
//! aims to keep the use at or under the target.
//!
//! **The classes.** A pool is of one class ([`Class`]), which says what is
//! done with it when the use nears the target, in this order:
//! - a cache is dropped (the kept mip textures, `crate::mips` `Store::trim`;
//!   free space of the layer's heaps);
//! - what can be placed in the PC's memory instead is placed there
//!   ([`may_place`], asked when a copy is made);
//! - the title's own demand is left to the title, which bounds it by its
//!   stream budget: that budget stepped down while the world ran had the
//!   title retry refused loads tens of thousands of times a frame and shed
//!   slowly, so nothing here moves it; the player can ask for coarser
//!   streamed textures (the texture detail, [`ask_texture_drop`]), which the
//!   title then streams by its own level choice;
//! - the rest is required and is never refused.
//!
//! What was given up is counted in every build and said with the account's
//! line ([`line`]).

use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::time::{Duration, Instant};

use crate::hostmem::Pool;

/// What may be done with a pool's memory when the use nears the target
/// (module comment), in the order it is done.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(usize)]
pub(crate) enum Class {
    /// Held to save work, made again from what the title or the layer still
    /// has: dropped first.
    Cache = 0,
    /// On the card for speed, with a variant in the PC's memory.
    Placeable,
    /// What the title streams, bounded by its own stream budget.
    TitleDemand,
    /// What the title's frame cannot do without.
    Required,
}

/// Every class, in [`Class`]'s order, with its name in the line.
pub(crate) const CLASSES: [(Class, &str); 4] = [
    (Class::Cache, "cache"),
    (Class::Placeable, "placeable"),
    (Class::TitleDemand, "the title's streaming"),
    (Class::Required, "required"),
];

/// The class of `pool`'s memory on the card. The streamed textures are two
/// classes in one pool: the kept ones are a cache, counted apart by the
/// caller (`crate::mips::kept_bytes`).
pub(crate) fn class(pool: Pool) -> Class {
    match pool {
        Pool::Streamed | Pool::Geometry => Class::TitleDemand,
        Pool::Copies | Pool::Bind => Class::Placeable,
        Pool::Textures
        | Pool::FedHeap
        | Pool::RayTracing
        | Pool::FrameGen
        | Pool::Sharpen
        | Pool::Upload
        | Pool::ReadBack
        | Pool::Diagnostics
        | Pool::AliasPool => Class::Required,
    }
}

/// The budget the launch asked for, in bytes; 0: the system's.
static ASKED: AtomicU64 = AtomicU64::new(0);

/// The launch names a budget of the card's memory (`bogdy run
/// --card-budget`), in bytes: it takes the place of the system's where it
/// is lower. Call before the title runs.
pub fn ask(budget: Option<u64>) {
    ASKED.store(budget.unwrap_or(0), Relaxed);
    if let Some(b) = budget {
        tracing::info!("card memory: budget {} MB (--card-budget); the lower of it and the system's holds", b >> 20);
    }
}

/// The card's memory as the layer goes by it, in bytes.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Figures {
    /// The budget: the system's, or the launch's where that is lower.
    pub(crate) budget: u64,
    /// The system's own budget.
    pub(crate) system: u64,
    /// The card's own memory in use, by the system's count.
    pub(crate) used: u64,
}

impl Figures {
    /// What the layer aims to stay under: the budget less a sixteenth of
    /// it, at least [`MARGIN_LEAST`].
    pub(crate) fn target(&self) -> u64 {
        let target = self.budget.saturating_sub((self.budget / 16).max(MARGIN_LEAST));
        // V2.1 VRAM guard: an asked share is held at 88% at most.
        let asked = target_percent().map(|pct| if guard_on() { pct.min(GUARD_TARGET_MOST) } else { pct });
        match asked
            .or_else(|| small_card_percent(self.system).filter(|_| small_card_asked()))
            .or_else(amd_target_percent)
        {
            Some(pct) => target.min(self.budget / 100 * pct),
            None => target,
        }
    }

    /// The free space the streamed textures' heaps are held at while the
    /// use is near the target (`crate::mips` `Store::trim`): what the
    /// textures of the next frames take with no heap made. A sixteenth of
    /// the budget, between [`RESERVE_LEAST`] and [`RESERVE_MOST`].
    pub(crate) fn reserve(&self) -> u64 {
        (self.budget / 16).clamp(RESERVE_LEAST, RESERVE_MOST)
    }
}

/// The target of a card of 8 GB or less (system budget up to
/// [`SMALL_CARD`]), as a share of the budget, where none is asked for:
/// 85%. Larger cards: none.
fn small_card_percent(system: u64) -> Option<u64> {
    (system > 0 && system <= SMALL_CARD).then_some(85)
}

/// [`small_card_percent`] is opt-in here: `BOGDY_SMALL_CARD_TARGET=1`.
fn small_card_asked() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("BOGDY_SMALL_CARD_TARGET").is_ok_and(|v| v.trim() == "1"))
}

/// The largest system budget [`small_card_percent`] holds at.
const SMALL_CARD: u64 = 8704 << 20;

/// A lower target as a share of the budget (`BOGDY_VRAM_TARGET_PCT`, 50 to
/// 95; AMD advises staying under 80%). Unset: the target above, or
/// [`small_card_percent`]'s. A lower target drops the kept mip textures
/// sooner; 95 keeps the usual target on a small card.
fn target_percent() -> Option<u64> {
    static PCT: std::sync::OnceLock<Option<u64>> = std::sync::OnceLock::new();
    *PCT.get_or_init(|| {
        std::env::var("BOGDY_VRAM_TARGET_PCT").ok()?.trim().parse::<u64>().ok().map(|p| p.clamp(50, 95))
    })
}

/// V2.1 VRAM guard (`BOGDY_VRAM_GUARD`): on by default on an AMD card, `=0`
/// off, `=1` on any card. Players' crashes (DEVICE_HUNG on RX 9070 XT at 97%
/// with shared-memory spill, RX 6800 XT at 95-96%) came with the card's
/// memory at the edge of the system's budget. With the guard on, a use above
/// [`GUARD_ENTER_PCT`] of the budget drops the kept mip textures (a cache:
/// they are read again when needed) to [`GUARD_FLOOR`] and gives back empty
/// texture heaps until the use is under [`GUARD_LEAVE_PCT`]
/// (`crate::mips` `Store::trim`); and `BOGDY_VRAM_TARGET_PCT` (the
/// launcher's texture room) cannot ask for more than [`GUARD_TARGET_MOST`].
pub(crate) fn guard_on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| {
        // The card is the one `crate::vendor::card` settles on once (the
        // adapter's pick, then the device's: the same card).
        let asked = parse_guard(bogdy_core::switches::var("BOGDY_VRAM_GUARD").as_deref());
        let on = asked.unwrap_or_else(|| crate::vendor::card_vendor() == Some(crate::vendor::AMD));
        tracing::info!(
            on,
            enter_pct = GUARD_ENTER_PCT,
            leave_pct = GUARD_LEAVE_PCT,
            floor_mb = GUARD_FLOOR >> 20,
            "card memory: VRAM guard (BOGDY_VRAM_GUARD; default on on AMD) - over the enter line the kept mip \
             textures drop to the floor and empty texture heaps are given back"
        );
        crate::v12::note("VRAM_GUARD", if on { "on" } else { "off" });
        on
    })
}

/// `BOGDY_VRAM_GUARD`: `0`/`off` off, `1`/`on` on; anything else (or unset): by the card (AMD on).
fn parse_guard(value: Option<&str>) -> Option<bool> {
    match value?.trim().to_ascii_lowercase().as_str() {
        "0" | "off" | "false" | "no" => Some(false),
        "1" | "on" | "true" | "yes" => Some(true),
        _ => None,
    }
}

/// The use, as a share of the budget, over which the guard acts.
pub(crate) const GUARD_ENTER_PCT: u64 = 90;
/// The use under which the guard stops.
pub(crate) const GUARD_LEAVE_PCT: u64 = 85;
/// The most kept mip textures the guard leaves.
pub(crate) const GUARD_FLOOR: u64 = 256 << 20;
/// The highest `BOGDY_VRAM_TARGET_PCT` with the guard on.
pub(crate) const GUARD_TARGET_MOST: u64 = 88;

/// Guard events (entries over the line) so far.
pub(crate) static GUARD_EVENTS: AtomicU64 = AtomicU64::new(0);

/// The guard's next state from `active` and the figures: (active now,
/// entered just now). Enters above [`GUARD_ENTER_PCT`], leaves below
/// [`GUARD_LEAVE_PCT`]; a budget of 0 leaves it as it was.
pub(crate) fn guard_step(active: bool, used: u64, budget: u64) -> (bool, bool) {
    if budget == 0 {
        return (active, false);
    }
    let pct = u128::from(used) * 100 / u128::from(budget);
    if !active && pct > u128::from(GUARD_ENTER_PCT) {
        (true, true)
    } else if active && pct < u128::from(GUARD_LEAVE_PCT) {
        (false, false)
    } else {
        (active, false)
    }
}

/// VIctory Bogdy V2.1 (GPU hangs #127/#138/#123: AMD cards hung with the
/// use at 89-98% of the budget and GBs demoted to the PC's memory): on an
/// AMD card, where no other target is asked for, the target is 88% of the
/// budget instead of 93.75%. `BOGDY_AMD_VRAM_PCT=<50-95>` names another
/// share, `=0` keeps 93.75%. Other vendors: unchanged.
fn amd_target_percent() -> Option<u64> {
    static PCT: std::sync::OnceLock<Option<u64>> = std::sync::OnceLock::new();
    *PCT.get_or_init(|| {
        let pct = amd_percent_of(
            crate::vendor::card_vendor(),
            bogdy_core::switches::var("BOGDY_AMD_VRAM_PCT").as_deref(),
        );
        if let Some(pct) = pct {
            tracing::info!(pct, "card memory: AMD card, target {pct}% of the budget (BOGDY_AMD_VRAM_PCT, 0 = 93.75%)");
        }
        pct
    })
}

/// [`amd_target_percent`]'s rule: the card's vendor and the switch's value.
fn amd_percent_of(vendor: Option<u32>, asked: Option<&str>) -> Option<u64> {
    if vendor != Some(crate::vendor::AMD) {
        return None;
    }
    match asked.map(str::trim).and_then(|v| v.parse::<u64>().ok()) {
        Some(0) => None,
        Some(p) => Some(p.clamp(50, 95)),
        None => Some(AMD_TARGET_PCT),
    }
}

/// The AMD card's default target share ([`amd_target_percent`]).
const AMD_TARGET_PCT: u64 = 88;

/// The most looks [`BudgetMean`] averages.
const BUDGET_MEAN_MOST: usize = 32;

/// VIctory Bogdy v1.4 (opt-in), idea from JustNowaa/JustCity e4016e7d
/// (GPL-3.0, Darner lineage): `BOGDY_VRAM_BUDGET_MEAN=<n>` (2 to 32; JustCity
/// uses 32) — the budget the layer goes by rises only as the mean of the
/// system's last `n` budgets does, so a budget that swings up and down does
/// not make the kept textures shed and grow back. A lower budget is taken
/// at once (never above the system's current one). Unset: the system's.
fn budget_mean_looks() -> usize {
    static N: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
    *N.get_or_init(|| {
        let n = bogdy_core::switches::var("BOGDY_VRAM_BUDGET_MEAN")
            .and_then(|v| v.trim().parse::<usize>().ok())
            .map_or(0, |n| if n < 2 { 0 } else { n.min(BUDGET_MEAN_MOST) });
        if n != 0 {
            tracing::info!(looks = n, "card memory: budget smoothed over the last looks (BOGDY_VRAM_BUDGET_MEAN)");
        }
        n
    })
}

/// The system's budget at the last looks, oldest overwritten.
struct BudgetMean {
    budgets: [u64; BUDGET_MEAN_MOST],
    len: usize,
    next: usize,
}

impl BudgetMean {
    const fn new() -> BudgetMean {
        BudgetMean { budgets: [0; BUDGET_MEAN_MOST], len: 0, next: 0 }
    }

    /// Notes `system` and returns the budget to go by over the last `n`
    /// looks: the lower of `system` and their mean. `n == 0`: `system`.
    fn smoothed(&mut self, system: u64, n: usize) -> u64 {
        if n == 0 {
            return system;
        }
        let n = n.min(BUDGET_MEAN_MOST);
        self.budgets[self.next % n] = system;
        self.next = (self.next + 1) % n;
        self.len = (self.len + 1).min(n);
        let sum: u128 = self.budgets[..self.len].iter().map(|&b| u128::from(b)).sum();
        let mean = (sum / self.len as u128) as u64;
        system.min(mean)
    }
}

/// The least margin between the budget and the target.
const MARGIN_LEAST: u64 = 256 << 20;
/// The bounds of [`Figures::reserve`].
const RESERVE_LEAST: u64 = 256 << 20;
const RESERVE_MOST: u64 = 1 << 30;

/// How long figures are held when no frame begins (a load).
const HELD: Duration = Duration::from_millis(50);

/// The last look at the system: the frame and the time of it, what it
/// gave, and the bytes of the streamed textures' heaps then.
struct Look {
    frame: u64,
    at: Option<Instant>,
    figures: Option<Figures>,
    heaps: u64,
    /// The system's budget at the last looks ([udget_mean_looks]).
    budgets: BudgetMean,
}

static LOOK: Mutex<Look> =
    Mutex::new(Look { frame: 0, at: None, figures: None, heaps: 0, budgets: BudgetMean::new() });

/// The figures of this frame and the streamed textures' heaps' bytes at the
/// look that gave them; the system is asked at the first call of a frame
/// (and after [`HELD`] where none begins). `None`: the system reports none.
fn look() -> (Option<Figures>, u64) {
    let frame = crate::frame::current();
    let mut l = LOOK.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if l.at.is_some_and(|at| l.frame == frame && at.elapsed() < HELD) {
        return (l.figures, l.heaps);
    }
    let asked = ASKED.load(Relaxed);
    let l = &mut *l;
    let budgets = &mut l.budgets;
    l.figures = crate::host::host().and_then(|h| h.video_memory()).map(|[system, used, ..]| Figures {
        budget: {
            let system = budgets.smoothed(system, budget_mean_looks());
            if asked == 0 { system } else { system.min(asked) }
        },
        system,
        used,
    });
    l.heaps = crate::texheap::bytes().map_or(0, |[heaps, _]| heaps);
    PLACED_SINCE.store(0, Relaxed);
    (l.frame, l.at) = (frame, Some(Instant::now()));
    add(LOOKS, 1);
    if l.figures.is_some_and(|f| f.used > f.target()) {
        add(LOOKS_OVER, 1);
    }
    (l.figures, l.heaps)
}

/// The card's memory as the layer goes by it this frame; `None`: the
/// system reports no figures.
pub(crate) fn figures() -> Option<Figures> {
    look().0
}

/// The texture detail the player asked for (`bogdy_game` `settings.rs`
/// `Target::TextureDetail`): how many levels below the title's choice every
/// streamed texture is asked for, 0 to 2. The title's own band choice is
/// replaced whole by one that takes this many bands off its answer
/// (`apps/bogdy` `hooks.rs` `stream_band`); the title then drops the
/// levels through its own jobs and sets its own views. Textures loaded
/// whole with their resource have no bands and keep every level.
static TEXTURE_DROP: AtomicU64 = AtomicU64::new(0);

/// Whether the title's band choice is the layer's (`stream_band` placed).
static TEXTURE_DROP_PLACED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// The player's texture detail: `levels` below the title's choice.
pub fn ask_texture_drop(levels: u32) {
    let levels = levels.min(MOST_TEXTURE_DROP);
    if TEXTURE_DROP.swap(u64::from(levels), Relaxed) != u64::from(levels) {
        tracing::info!("card memory: streamed textures {levels} levels below the title's choice");
    }
}

/// The most levels [`ask_texture_drop`] takes: the bands are four, and the
/// coarsest stays.
const MOST_TEXTURE_DROP: u32 = 2;

/// The levels below the title's choice; read at every band the title
/// chooses.
pub fn texture_drop() -> u32 {
    TEXTURE_DROP.load(Relaxed) as u32
}

/// The title's band choice is the layer's: [`ask_texture_drop`] reaches it.
pub fn texture_drop_placed() {
    TEXTURE_DROP_PLACED.store(true, Relaxed);
}

/// The texture detail's line for the menu: empty when it takes effect.
pub fn texture_drop_status() -> String {
    if TEXTURE_DROP_PLACED.load(Relaxed) {
        String::new()
    } else {
        bogdy_core::i18n::text("status.texture_drop_inactive").to_owned()
    }
}

/// Whether the streamed textures' heaps may grow by `bytes`: the use, with
/// what those heaps grew by since the frame's look, stays at or under the
/// target. With no figures, they may.
pub(crate) fn may_grow(bytes: u64) -> bool {
    let (Some(f), at_look) = look() else { return true };
    let grown = crate::texheap::bytes().map_or(0, |[heaps, _]| heaps.saturating_sub(at_look));
    f.used + grown + bytes <= f.target()
}

/// Whether a copy of title memory of `bytes` may be made in the card's
/// memory instead of the PC's (`crate::shadow`): with it the use stays
/// under four fifths of the budget. Copies are made as the world loads,
/// before its textures and targets are on the card: the fifth is theirs.
/// With no figures, it may. What was allowed since the frame's look is
/// counted with the use: a load makes many copies between two looks.
pub(crate) fn may_place(bytes: u64) -> bool {
    let Some(f) = figures() else { return true };
    reserve_placement(&PLACED_SINCE, f.used, f.budget / 10 * 8, bytes)
}

/// Takes `bytes` of the placement budget (`limit` less `used`) in one atomic step, so that
/// threads racing for the last bytes cannot both take them (larp-amd b53f699e, pull request 727).
fn reserve_placement(placed: &AtomicU64, used: u64, limit: u64, bytes: u64) -> bool {
    placed
        .fetch_update(Relaxed, Relaxed, |current| {
            let next = current.checked_add(bytes)?;
            (next <= limit.checked_sub(used)?).then_some(next)
        })
        .is_ok()
}

/// Whether the host copies of the title's alias pool share memory as the
/// title's resources share pages (`crate::poolheap`): on a card whose
/// budget is under [`SHARE_UNDER`]. Sharing saves memory and nothing else,
/// so a card with room keeps a host copy of its own for each resource.
/// `BOGDY_ALIAS_SHARE=1` or `0` says it for the run, whatever the card.
pub(crate) fn share_pool() -> bool {
    static ASKED: std::sync::LazyLock<Option<bool>> =
        std::sync::LazyLock::new(|| match std::env::var("BOGDY_ALIAS_SHARE").as_deref() {
            Ok("1") => Some(true),
            Ok("0") => Some(false),
            _ => None,
        });
    // By the first figures there are, and then for the run: the budget
    // moves while the title runs, and a pool laid out is not taken apart.
    static BY_BUDGET: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    ASKED.unwrap_or_else(|| match BY_BUDGET.get() {
        Some(&share) => share,
        None => figures().is_some_and(|f| *BY_BUDGET.get_or_init(|| f.budget < SHARE_UNDER)),
    })
}

/// The budget under which the alias pool's host copies share memory
/// ([`share_pool`]): as a Series S, with a host copy each, the layer held
/// 9.4 to 9.7 GB on the card. (The system's budget is under the card's
/// size: a card of 10 GB has about 9.)
const SHARE_UNDER: u64 = 10 << 30;

/// The bytes [`may_place`] allowed since the last look at the system.
static PLACED_SINCE: AtomicU64 = AtomicU64::new(0);

// What was given up and what went past the target, since the last line.
const LOOKS: usize = 0;
const LOOKS_OVER: usize = 1;
/// Kept textures dropped for the target, and their bytes.
pub(crate) const KEPT_DROPPED: usize = 2;
pub(crate) const KEPT_DROPPED_BYTES: usize = 3;
/// Textures placed in a heap made past the target (no room in the heaps
/// there were), and textures larger than a heap, given one of their own.
pub(crate) const PAST_TARGET: usize = 4;
pub(crate) const OWN_HEAP: usize = 5;
/// Streamed textures placed; those of them placed on 4 KiB, and the bytes
/// that took less than the default alignment would have
/// (`crate::texheap`).
pub(crate) const PLACED: usize = 6;
pub(crate) const PLACED_SMALL: usize = 7;
pub(crate) const PLACED_SMALL_SAVED: usize = 8;
const COUNTS: usize = 9;

static COUNT: [AtomicU64; COUNTS] = [const { AtomicU64::new(0) }; COUNTS];

/// Counts `n` of `what` (one of the constants above).
pub(crate) fn add(what: usize, n: u64) {
    COUNT[what].fetch_add(n, Relaxed);
}

/// The budget's part of the account's line (`crate::hostmem` `line`), with
/// `kept` bytes of kept textures and the account `a`; the counts are since
/// the last call.
pub(crate) fn line(a: &crate::hostmem::Account, kept: u64) -> String {
    let c: [u64; COUNTS] = std::array::from_fn(|i| COUNT[i].swap(0, Relaxed));
    let mb = |b: u64| b >> 20;
    let Some(f) = figures() else {
        return "; the card's budget: the system reports no figures, so nothing is bounded".to_owned();
    };
    let mut by = [0u64; CLASSES.len()];
    for (pool, bytes) in a.largest(crate::hostmem::Place::Card) {
        by[class(pool) as usize] += bytes;
    }
    // The kept textures are the streamed pool's cache; the heaps' free
    // space is nobody's.
    let kept = kept.min(by[Class::TitleDemand as usize]);
    by[Class::TitleDemand as usize] -= kept;
    by[Class::Cache as usize] += kept + a.free[crate::hostmem::Place::Card as usize];
    let named: u64 = by.iter().sum();
    by[Class::Required as usize] += f.used.saturating_sub(named);
    let classes = CLASSES.iter().map(|&(class, name)| format!("{name} {}", mb(by[class as usize]))).collect::<Vec<_>>().join(", ");
    let heaps = crate::texheap::blocks().map_or(String::new(), |[blocks, pooled, all]| {
        format!(
            "; the streamed textures' heaps: {blocks} of {} MB, {} MB in heaps of one texture",
            mb(crate::texheap::BLOCK),
            mb(all.saturating_sub(pooled))
        )
    });
    format!(
        "; the card's budget: target {} of a budget of {}{}, the use {} it by {}; by class: {classes} (what no pool names \
         is with the required){heaps}; since the last line: {} of {} looks over the target, {} kept textures dropped for \
         it ({} MB), {} textures placed in a heap made past it, {} given a heap of their own; of {} streamed textures \
         placed {} on 4 KiB, {} MB less than at 64 KiB",
        mb(f.target()),
        mb(f.budget),
        if f.budget < f.system { " (--card-budget)" } else { "" },
        if f.used > f.target() { "over" } else { "under" },
        mb(f.used.abs_diff(f.target())),
        c[LOOKS_OVER],
        c[LOOKS],
        c[KEPT_DROPPED],
        mb(c[KEPT_DROPPED_BYTES]),
        c[PAST_TARGET],
        c[OWN_HEAP],
        c[PLACED],
        c[PLACED_SMALL],
        mb(c[PLACED_SMALL_SAVED]),
    )
}

#[cfg(test)]
mod amd_target_tests {
    use super::*;
    use crate::vendor::{AMD, NVIDIA};

    #[test]
    fn should_target_88_when_amd_and_nothing_asked() {
        assert_eq!(amd_percent_of(Some(AMD), None), Some(88));
    }

    #[test]
    fn should_keep_the_usual_target_when_zero_or_not_amd() {
        assert_eq!(amd_percent_of(Some(AMD), Some("0")), None);
        assert_eq!(amd_percent_of(Some(NVIDIA), None), None);
        assert_eq!(amd_percent_of(None, None), None);
    }

    #[test]
    fn should_clamp_an_asked_share_when_amd() {
        assert_eq!(amd_percent_of(Some(AMD), Some(" 85 ")), Some(85));
        assert_eq!(amd_percent_of(Some(AMD), Some("99")), Some(95));
        assert_eq!(amd_percent_of(Some(AMD), Some("x")), Some(88));
    }
}

#[cfg(test)]
mod budget_mean_tests {
    use super::*;

    #[test]
    fn off_gives_the_system_budget() {
        let mut m = BudgetMean::new();
        assert_eq!(m.smoothed(100, 0), 100);
        assert_eq!(m.smoothed(50, 0), 50);
    }

    #[test]
    fn rises_with_the_mean_and_drops_at_once() {
        let mut m = BudgetMean::new();
        assert_eq!(m.smoothed(100, 4), 100);
        assert_eq!(m.smoothed(200, 4), 150);
        assert_eq!(m.smoothed(200, 4), 166);
        assert_eq!(m.smoothed(200, 4), 175);
        assert_eq!(m.smoothed(200, 4), 200);
        assert_eq!(m.smoothed(80, 4), 80);
    }
}

#[cfg(test)]
mod vram_guard_tests {
    use super::*;

    #[test]
    fn should_parse_the_guard_switch_and_leave_unset_to_the_card() {
        assert_eq!(parse_guard(None), None);
        assert_eq!(parse_guard(Some("")), None);
        assert_eq!(parse_guard(Some(" 0 ")), Some(false));
        assert_eq!(parse_guard(Some("off")), Some(false));
        assert_eq!(parse_guard(Some("1")), Some(true));
        assert_eq!(parse_guard(Some("maybe")), None);
    }

    #[test]
    fn should_enter_over_90_and_leave_under_85_percent() {
        assert_eq!(guard_step(false, 90, 100), (false, false));
        assert_eq!(guard_step(false, 91, 100), (true, true));
        assert_eq!(guard_step(true, 97, 100), (true, false));
        assert_eq!(guard_step(true, 85, 100), (true, false));
        assert_eq!(guard_step(true, 84, 100), (false, false));
        assert_eq!(guard_step(false, 5, 0), (false, false));
        assert_eq!(guard_step(true, 5, 0), (true, false));
        // 16 GB in bytes: no overflow.
        let budget = 15_400u64 << 20;
        assert_eq!(guard_step(false, budget / 100 * 97, budget), (true, true));
    }
}

#[cfg(test)]
mod placement_budget_tests {
    use super::*;

    #[test]
    fn only_one_racing_request_can_take_the_last_bytes() {
        let placed = AtomicU64::new(0);
        let barrier = std::sync::Barrier::new(8);
        let winners = std::thread::scope(|s| {
            let workers: Vec<_> = (0..8)
                .map(|_| {
                    s.spawn(|| {
                        barrier.wait();
                        reserve_placement(&placed, 16, 24, 8)
                    })
                })
                .collect();
            workers.into_iter().map(|w| usize::from(w.join().unwrap())).sum::<usize>()
        });
        assert_eq!(winners, 1);
        assert_eq!(placed.load(Relaxed), 8);
        assert!(!reserve_placement(&placed, 25, 24, 0));
        assert!(!reserve_placement(&placed, 0, u64::MAX, u64::MAX));
        assert_eq!(placed.load(Relaxed), 8);
    }
}
