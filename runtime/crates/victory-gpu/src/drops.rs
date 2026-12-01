//! Why draws and dispatches are dropped, in every build: the frame line's
//! "dropped N without a host pipeline" counts draws whose pipeline was not
//! there (left out on purpose, still being made, a shader that does not
//! translate, refused by the host) together with draws whose pipeline was
//! there but that could not be bound (a table without free slots, title
//! memory without a view heap, no index buffer copy, rectangles not
//! expanded). Diagnostics builds name each pipeline (`pipeline::note_drop`);
//! release builds said nothing more.
//!
//! `VICTORY_DROP_REASONS` (on; `0`: off): each frame line is followed by one
//! line of drops per frame by reason and the pipelines (their shader hashes)
//! behind the most, so a play run tells which pipelines never get made and
//! why. A drop costs one short lock; the table is emptied at each line.

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

/// Why a draw, mesh dispatch or dispatch was not run on the host.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) enum Why {
    /// No pipeline was set.
    NoPipeline,
    /// Left out on purpose (`pipeline::make::left_out`): ray-tracing passes
    /// without the structure builder, `VICTORY_LEAVE_OUT`, ...
    LeftOut,
    /// A stage of the ray-tracing structure builder while it is off or rests.
    BuilderOff,
    /// Being made, not at the driver's compiler yet (translation, library
    /// load, or queued behind others) past the frame's wait budget.
    Queued,
    /// Being made: the driver compiles it.
    Compiling,
    /// Refused for want of memory, asked for again later.
    OutOfMemory,
    /// One of its shaders does not translate.
    Untranslated,
    /// Its shaders translate but the host gave no pipeline (a hull, domain or
    /// geometry stage, root signature or pipeline refused).
    Refused,
    /// Its host pipeline is there; the draw could not be bound or prepared.
    NotBound,
}

impl Why {
    const ALL: [Why; 9] = [
        Why::NoPipeline,
        Why::LeftOut,
        Why::BuilderOff,
        Why::Queued,
        Why::Compiling,
        Why::OutOfMemory,
        Why::Untranslated,
        Why::Refused,
        Why::NotBound,
    ];

    fn label(self) -> &'static str {
        match self {
            Why::NoPipeline => "no pipeline set",
            Why::LeftOut => "left out on purpose",
            Why::BuilderOff => "structure builder off",
            Why::Queued => "being made (translating or queued)",
            Why::Compiling => "being made (driver compiling)",
            Why::OutOfMemory => "refused for memory, retried later",
            Why::Untranslated => "a shader does not translate",
            Why::Refused => "host refused the pipeline",
            Why::NotBound => "pipeline there, draw not bound",
        }
    }
}

/// `VICTORY_DROP_REASONS` (on; `0`: off).
pub(crate) fn on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("VICTORY_DROP_REASONS").is_none_or(|v| v != "0"))
}

/// What one interval saw: per (reason, title pipeline), how many and the
/// pipeline's shaders (named at its first drop).
#[derive(Default)]
struct Book {
    counts: HashMap<(Why, usize), (u64, String)>,
}

static BOOK: Mutex<Option<Book>> = Mutex::new(None);

/// [`Why::BuilderOff`] drops, without the lock: with ray tracing off the
/// structure builder's dispatches are thousands a frame, all of one cause.
static BUILDER_OFF: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Counts one drop of title pipeline `pipeline` for `why`; `names` gives its
/// shaders (hashes, `+` between) the first time the pair is seen.
pub(crate) fn note(why: Why, pipeline: usize, names: impl FnOnce() -> String) {
    if !on() {
        return;
    }
    if why == Why::BuilderOff {
        BUILDER_OFF.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        return;
    }
    let mut book = BOOK.lock().unwrap_or_else(|e| e.into_inner());
    let book = book.get_or_insert_with(Book::default);
    book.counts
        .entry((why, pipeline))
        .or_insert_with(|| (0, names()))
        .0 += 1;
}

/// The drops since the last call: totals by reason, and the `top` pipelines
/// that dropped most, each with its reason and shaders. Pure but for the
/// table it empties.
fn take(top: usize) -> (Vec<(Why, u64)>, Vec<(Why, u64, String)>) {
    let book = BOOK.lock().unwrap_or_else(|e| e.into_inner()).take();
    let mut counts = book.map(|b| b.counts).unwrap_or_default();
    let builder = BUILDER_OFF.swap(0, std::sync::atomic::Ordering::Relaxed);
    if builder > 0 {
        counts.insert(
            (Why::BuilderOff, 0),
            (builder, "structure builder stages".to_owned()),
        );
    }
    summarize(counts, top)
}

fn summarize(
    counts: HashMap<(Why, usize), (u64, String)>,
    top: usize,
) -> (Vec<(Why, u64)>, Vec<(Why, u64, String)>) {
    let mut totals: Vec<(Why, u64)> = Why::ALL
        .iter()
        .map(|&w| {
            let n = counts
                .iter()
                .filter(|((why, _), _)| *why == w)
                .map(|(_, (n, _))| n)
                .sum();
            (w, n)
        })
        .filter(|&(_, n)| n > 0)
        .collect();
    totals.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    // Pipelines of the same shaders and reason (a title pipeline made again
    // at another address) count as one.
    let mut by_name: HashMap<(Why, String), u64> = HashMap::new();
    for ((why, _), (n, names)) in counts {
        *by_name.entry((why, names)).or_default() += n;
    }
    let mut worst: Vec<(Why, u64, String)> = by_name
        .into_iter()
        .map(|((why, names), n)| (why, n, names))
        .collect();
    worst.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)).then(a.2.cmp(&b.2)));
    worst.truncate(top);
    (totals, worst)
}

/// The interval's line (after the frame line): drops per frame by reason,
/// then the pipelines behind the most.
pub(crate) fn line(frames: f64) {
    if !on() {
        return;
    }
    let (totals, worst) = take(8);
    if totals.is_empty() {
        return;
    }
    let frames = frames.max(1.0);
    let by_reason: Vec<String> = totals
        .iter()
        .map(|(w, n)| format!("{} {:.1}", w.label(), *n as f64 / frames))
        .collect();
    let pipelines: Vec<String> = worst
        .iter()
        .map(|(w, n, names)| format!("{:.1} {} [{}]", *n as f64 / frames, w.label(), names))
        .collect();
    tracing::info!(
        "drops per frame by reason (VICTORY_DROP_REASONS=0: off): {}; the pipelines behind most, per frame: {}",
        by_reason.join(", "),
        pipelines.join("; ")
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drops_are_summed_by_reason_and_by_shaders() {
        let mut counts = HashMap::new();
        counts.insert((Why::Untranslated, 1), (5, "a+b".to_owned()));
        // The same shaders at another title pipeline: one entry.
        counts.insert((Why::Untranslated, 2), (3, "a+b".to_owned()));
        counts.insert((Why::Compiling, 3), (7, "c+d".to_owned()));
        counts.insert((Why::LeftOut, 4), (1, "e".to_owned()));
        let (totals, worst) = summarize(counts, 2);
        assert_eq!(
            totals,
            [
                (Why::Untranslated, 8),
                (Why::Compiling, 7),
                (Why::LeftOut, 1)
            ]
        );
        assert_eq!(
            worst,
            [
                (Why::Untranslated, 8, "a+b".to_owned()),
                (Why::Compiling, 7, "c+d".to_owned())
            ]
        );
        let (totals, worst) = summarize(HashMap::new(), 8);
        assert!(totals.is_empty() && worst.is_empty());
    }
}
