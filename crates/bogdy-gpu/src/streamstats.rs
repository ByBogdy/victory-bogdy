//! `BOGDY_STREAM_STATS=1` (V2.1 test3, off by default; road-trees C1): two
//! release-build log lines every 5 s, to tell "the title asked late" from
//! "it arrived late because of us" without the diagnostics build:
//!
//! - `stream stats: mips`: changes of loaded/mip handles resolved in the
//!   window (read from storage, or found in the kept store), and the time
//!   from a change's opening (the title asking for levels) to its exchange
//!   (the new texture published): median, 99th percentile and worst, in ms.
//! - `stream stats: samplers`: sampler descriptors and root signatures'
//!   static samplers made in the window, by filter (anisotropic, trilinear,
//!   bilinear with point mips, point, comparison/min/max), with the
//!   anisotropy the anisotropic ones end with.
//!
//! - `stream stats: mip classes` (V2.1 trees): the same exchanges by resource
//!   class (block-compressed 8 or 16 bytes a block, or not; the texture's full
//!   size 256 / 512 / 1K / 2K / 4K and over): how many, the share that brought
//!   the finest level the title has (level 0), the mean first level brought,
//!   and the median and 99th percentile latency. Far trees, imposter atlases
//!   and foliage cards are small block-compressed textures, roads and
//!   buildings large ones: a class that is slow or never reaches level 0 while
//!   the card has room is where the sharpness is lost.
//!
//! Off, every hook is one relaxed load of a resolved flag and nothing else;
//! nothing here changes what is drawn or streamed.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::{Mutex, OnceLock};
use std::time::Instant;

/// Whether the switch is on (resolved once, said in the log).
pub(crate) fn on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        let on = crate::lean::on_off(bogdy_core::switches::var("BOGDY_STREAM_STATS").as_deref(), false);
        tracing::info!(on, "stream stats: mip change latency and sampler filters every 5 s (BOGDY_STREAM_STATS)");
        on
    })
}

/// The time a change opens, if the switch is on.
#[inline]
pub(crate) fn opened() -> Option<Instant> {
    on().then(Instant::now)
}

/// Latency samples kept per window at most (the rest only counted).
const SAMPLES: usize = 1 << 16;

struct Window {
    micros: Vec<u32>,
    resolved: u64,
    found: u64,
    classes: [ClassWindow; CLASSES],
}

/// One resource class's exchanges in the window.
struct ClassWindow {
    n: u64,
    finest: u64,
    first_sum: u64,
    micros: Vec<u32>,
}

const EMPTY_CLASS: ClassWindow = ClassWindow { n: 0, finest: 0, first_sum: 0, micros: Vec::new() };

static WINDOW: Mutex<Window> =
    Mutex::new(Window { micros: Vec::new(), resolved: 0, found: 0, classes: [EMPTY_CLASS; CLASSES] });

/// Block formats (8-byte blocks, 16-byte blocks, not block-compressed) and
/// sizes (largest side of level 0: up to 256, 512, 1024, 2048, over).
const FORMATS: usize = 3;
const SIZES: usize = 5;
const CLASSES: usize = FORMATS * SIZES;
/// Latency samples kept per class and window at most.
const CLASS_SAMPLES: usize = 1 << 13;

/// What an exchange brought, to class it: the texture's full description
/// (`bogdy_formats::texture::Desc`) and the first title level it holds.
#[derive(Clone, Copy)]
pub(crate) struct Brought {
    pub width: u32,
    pub height: u32,
    pub block: u32,
    pub element_bytes: u32,
    pub first: u32,
}

impl Brought {
    fn class(self) -> usize {
        let format = match (self.block > 1, self.element_bytes) {
            (true, 0..=8) => 0,
            (true, _) => 1,
            _ => 2,
        };
        let side = self.width.max(self.height);
        let size = match side {
            0..=256 => 0,
            257..=512 => 1,
            513..=1024 => 2,
            1025..=2048 => 3,
            _ => 4,
        };
        format * SIZES + size
    }

    fn name(class: usize) -> String {
        let format = ["BC8", "BC16", "raw"][class / SIZES];
        let size = ["<=256", "512", "1K", "2K", ">=4K"][class % SIZES];
        format!("{format}/{size}")
    }
}

/// A change opened at `opened` is exchanged now; `found`: from the kept
/// store (no storage read).
pub(crate) fn exchanged(opened: Option<Instant>, found: bool, brought: Brought) {
    let Some(opened) = opened else { return };
    let micros = u32::try_from(opened.elapsed().as_micros()).unwrap_or(u32::MAX);
    {
        let mut w = WINDOW.lock().unwrap_or_else(|e| e.into_inner());
        w.resolved += 1;
        w.found += u64::from(found);
        if w.micros.len() < SAMPLES {
            w.micros.push(micros);
        }
        let c = &mut w.classes[brought.class()];
        c.n += 1;
        c.finest += u64::from(brought.first == 0);
        c.first_sum += u64::from(brought.first);
        if c.micros.len() < CLASS_SAMPLES {
            c.micros.push(micros);
        }
    }
    maybe_report();
}

/// Sampler kinds counted.
const ANISO: usize = 0;
const TRILINEAR: usize = 1;
const BILINEAR: usize = 2;
const POINT: usize = 3;
const REDUCED: usize = 4;
const KINDS: usize = 5;
/// Descriptors, then static samplers.
static SAMPLERS: [[AtomicU64; KINDS]; 2] = [const { [const { AtomicU64::new(0) }; KINDS] }; 2];
/// Anisotropic samplers by their final anisotropy (index = anisotropy, 0..=16).
static ANISO_LEVELS: [AtomicU64; 17] = [const { AtomicU64::new(0) }; 17];

/// The kind of a D3D12 filter value.
fn kind(filter: u32) -> usize {
    if filter >> 7 != 0 {
        return REDUCED;
    }
    match filter {
        0x55 | 0x54 => ANISO,
        0x15 => TRILINEAR,
        0x14 => BILINEAR,
        _ => POINT,
    }
}

/// A sampler made with `filter` and (final) `anisotropy`; `fixed`: a root
/// signature's static sampler.
#[inline]
pub(crate) fn sampler(filter: u32, anisotropy: u32, fixed: bool) {
    if !on() {
        return;
    }
    let k = kind(filter);
    SAMPLERS[usize::from(fixed)][k].fetch_add(1, Relaxed);
    if k == ANISO {
        ANISO_LEVELS[anisotropy.min(16) as usize].fetch_add(1, Relaxed);
    }
    maybe_report();
}

/// Says both lines once 5 s have passed since the last time.
fn maybe_report() {
    static START: OnceLock<Instant> = OnceLock::new();
    static LAST_MS: AtomicU64 = AtomicU64::new(0);
    static BUSY: AtomicBool = AtomicBool::new(false);
    let start = *START.get_or_init(Instant::now);
    let now = start.elapsed().as_millis() as u64;
    let last = LAST_MS.load(Relaxed);
    if now < last + 5_000 || LAST_MS.compare_exchange(last, now, Relaxed, Relaxed).is_err() {
        return;
    }
    if BUSY.swap(true, Relaxed) {
        return;
    }
    let (mut micros, resolved, found, mut classes) = {
        let mut w = WINDOW.lock().unwrap_or_else(|e| e.into_inner());
        let micros = std::mem::take(&mut w.micros);
        let r = (micros, w.resolved, w.found, std::mem::replace(&mut w.classes, [EMPTY_CLASS; CLASSES]));
        w.resolved = 0;
        w.found = 0;
        r
    };
    let mut line: Vec<String> = Vec::new();
    let mut order: Vec<usize> = (0..CLASSES).filter(|&c| classes[c].n > 0).collect();
    order.sort_by_key(|&c| std::cmp::Reverse(classes[c].n));
    for c in order {
        let w = &mut classes[c];
        let (median, p99, _) = percentiles(&mut w.micros);
        line.push(format!(
            "{} n={} finest={}% mean_first={:.1} median_ms={median} p99_ms={p99}",
            Brought::name(c),
            w.n,
            w.finest * 100 / w.n,
            w.first_sum as f64 / w.n as f64
        ));
    }
    if !line.is_empty() {
        tracing::info!("stream stats: mip classes (full size, share at level 0): {}", line.join("; "));
    }
    let (median, p99, worst) = percentiles(&mut micros);
    tracing::info!(
        resolved,
        found_kept = found,
        median_ms = median,
        p99_ms = p99,
        worst_ms = worst,
        "stream stats: mips: changes exchanged in 5 s, open -> exchange latency"
    );
    let take = |fixed: usize| -> [u64; KINDS] { std::array::from_fn(|k| SAMPLERS[fixed][k].swap(0, Relaxed)) };
    let (d, s) = (take(0), take(1));
    let levels: Vec<String> = (0..17)
        .filter_map(|a| {
            let n = ANISO_LEVELS[a].swap(0, Relaxed);
            (n > 0).then(|| format!("{a}x:{n}"))
        })
        .collect();
    tracing::info!(
        "stream stats: samplers made in 5 s (descriptors / static): anisotropic {}/{}, trilinear {}/{}, bilinear \
         {}/{}, point {}/{}, comparison/min/max {}/{}; anisotropic by anisotropy [{}]",
        d[ANISO],
        s[ANISO],
        d[TRILINEAR],
        s[TRILINEAR],
        d[BILINEAR],
        s[BILINEAR],
        d[POINT],
        s[POINT],
        d[REDUCED],
        s[REDUCED],
        levels.join(" ")
    );
    BUSY.store(false, Relaxed);
}

/// Median, 99th percentile and worst of `micros`, in ms (0 if none).
fn percentiles(micros: &mut [u32]) -> (f64, f64, f64) {
    if micros.is_empty() {
        return (0.0, 0.0, 0.0);
    }
    micros.sort_unstable();
    let at = |q: f64| f64::from(micros[((micros.len() - 1) as f64 * q).round() as usize]) / 1000.0;
    (at(0.5), at(0.99), at(1.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn percentiles_of_samples() {
        assert_eq!(percentiles(&mut []), (0.0, 0.0, 0.0));
        let mut v: Vec<u32> = (1..=100).rev().map(|n| n * 1000).collect();
        let (m, p, w) = percentiles(&mut v);
        assert_eq!((m.round(), p, w), (51.0, 99.0, 100.0));
    }

    #[test]
    fn filter_kinds() {
        assert_eq!(kind(0x55), ANISO);
        assert_eq!(kind(0x54), ANISO);
        assert_eq!(kind(0x15), TRILINEAR);
        assert_eq!(kind(0x14), BILINEAR);
        assert_eq!(kind(0x00), POINT);
        assert_eq!(kind(0xD5), REDUCED);
        assert_eq!(kind(0x155), REDUCED);
    }
}
