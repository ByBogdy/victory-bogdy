//! VIctory Bogdy v1.2: what a test run needs to be read back.
//!
//! One info line with the resolved state of every v1.2 switch (written at the
//! start, and again whenever a value changes: a switch that is resolved late,
//! such as the settings file's or the title's own threads', is noted when its
//! owner knows it), and one line every five seconds with the counters that
//! tell which of the new paths ran: the copy slab, the BC7 dictionary reading,
//! quad mask variants drawn whole, kept textures dropped, the streamed-memory
//! pager's refusals and how full the title's own pool stands. Every counter is
//! one relaxed add on a path that is not per draw, or a sum of numbers the
//! layer already keeps; nothing is added to the recording threads' work.
//!
//! The switch values come from the functions that decide them, not from a
//! second reading of the environment, so the line cannot disagree with what
//! ran. `LARP_*` names are copied to their `BOGDY_*` twins before anything
//! reads the environment (`apps/bogdy` `main.rs`), so this line also confirms
//! that a `LARP_X=1` of a `.cmd` file reached the engine.

use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::time::Duration;

/// Host copies of buffer objects placed in a heap of ours (`BOGDY_COPY_SLAB`),
/// and those that asked for it and got a committed buffer.
pub static COPY_SLAB_TAKEN: AtomicU64 = AtomicU64::new(0);
pub static COPY_SLAB_COMMITTED: AtomicU64 = AtomicU64::new(0);
/// Draws that asked for a quad mask variant not made yet and went on with the
/// base pipeline, drawn whole: the hard pop in place of the dithered fade.
pub static QUAD_WHOLE: AtomicU64 = AtomicU64::new(0);
/// Kept mip textures dropped for the card's budget or the kept cap.
pub static KEPT_DROPPED: AtomicU64 = AtomicU64::new(0);

/// Loads the title's stream budget refused and refused for room in the arena,
/// summed since the last line.
static PAGER_REFUSED_BUDGET: AtomicU64 = AtomicU64::new(0);
static PAGER_REFUSED_ROOM: AtomicU64 = AtomicU64::new(0);
/// The title's stream pool, in bytes: now, its most since the last line, and
/// its budget.
static PAGER_USED: AtomicU64 = AtomicU64::new(0);
static PAGER_USED_PEAK: AtomicU64 = AtomicU64::new(0);
static PAGER_BUDGET: AtomicU64 = AtomicU64::new(0);

/// Values other crates resolve late, by name (see [`note`]).
static NOTED: Mutex<Vec<(&'static str, String)>> = Mutex::new(Vec::new());
/// The last switch line said.
static LAST: Mutex<String> = Mutex::new(String::new());

/// The order of the line.
const ORDER: [&str; 26] = [
    "LOW4G_CUSHION",
    "BC7_DICT_FIX",
    "COPY_SLAB",
    "SMALL_COPY_SSE2",
    "PLANNED_FASTHASH",
    "DRAW_COUNTERS",
    "INDIRECT_LEAN",
    "MEMO_BORROW",
    "FF_DEDUPE",
    "MESH_INDIRECT_FIX",
    "IO_HALF_FIX",
    "ROOT_REACH_KB",
    "COMPILE_BOOST",
    "TAA_BYPASS",
    "DSTORAGE_PRIORITY",
    "DSTORAGE_WORKERS",
    "SUBRENDER_WORKERS",
    "TITLE_PRIORITIES",
    "RECORD_PRIORITY",
    "QUAD_HOLD",
    "QUAD_WAIT",
    "KEPT_MIPS_MB",
    "KEEP_WORLD_LOAD",
    "QUAD_PREWARM",
    "WORLD_WORKERS",
    "CORES",
];

/// A switch's value as the owner crate resolved it, for the line. A later note
/// of the same name replaces the earlier one.
pub fn note(name: &'static str, value: impl Into<String>) {
    let value = value.into();
    let mut noted = NOTED.lock().unwrap_or_else(|e| e.into_inner());
    match noted.iter_mut().find(|(n, _)| *n == name) {
        Some(slot) => slot.1 = value,
        None => noted.push((name, value)),
    }
}

/// `on` or `off`.
pub fn on_off(on: bool) -> String {
    if on { "on" } else { "off" }.to_owned()
}

/// `off`, or the milliseconds of a wait budget.
pub fn ms(budget: Option<Duration>) -> String {
    budget.map_or_else(|| "off".to_owned(), |d| format!("{} ms", d.as_millis()))
}

/// The line's text: each name of `order` with its value from `values`, `pending`
/// where no crate has said it yet, then the names `values` has beyond `order`.
fn render(order: &[&str], values: &[(&str, String)]) -> String {
    let mut out: Vec<String> = order
        .iter()
        .map(|name| {
            let value = values
                .iter()
                .rev()
                .find(|(n, _)| n == name)
                .map_or("pending", |(_, v)| v.as_str());
            format!("{name}={value}")
        })
        .collect();
    out.extend(
        values
            .iter()
            .filter(|(n, _)| !order.contains(n))
            .map(|(n, v)| format!("{n}={v}")),
    );
    out.join(" ")
}

/// The switches this crate resolves.
fn resolved() -> Vec<(&'static str, String)> {
    let mut v: Vec<(&'static str, String)> = Vec::new();
    v.push((
        "BC7_DICT_FIX",
        on_off(bogdy_formats::bcpack::bc7_dict_fix()),
    ));
    v.push(("COPY_SLAB", on_off(crate::shadow::copy_slab_on())));
    #[cfg(target_arch = "x86_64")]
    v.push((
        "SMALL_COPY_SSE2",
        match crate::safecopy::small_copy_max() {
            0 => "off".to_owned(),
            n => format!("on (up to {n} B)"),
        },
    ));
    v.push(("PLANNED_FASTHASH", on_off(crate::host::planned_fasthash())));
    v.push((
        "DRAW_COUNTERS",
        if crate::draw::counters_shared() {
            "shared"
        } else {
            "striped"
        }
        .to_owned(),
    ));
    v.push(("INDIRECT_LEAN", on_off(crate::draw::indirect_lean())));
    v.push(("MEMO_BORROW", on_off(crate::draw::memo_borrow())));
    v.push(("FF_DEDUPE", on_off(crate::draw::ff_dedupe())));
    v.push(("MESH_INDIRECT_FIX", on_off(crate::indirect::mesh_indirect_fix())));
    v.push(("IO_HALF_FIX", on_off(bogdy_shader::io::io_half_fix())));
    v.push(("ROOT_REACH_KB", crate::shadow::root_reach_kb().map_or_else(|| "off".to_owned(), |kb| kb.to_string())));
    v.push((
        "KEPT_MIPS_MB",
        crate::mips::kept_cap().map_or_else(|| "none".to_owned(), |b| (b >> 20).to_string()),
    ));
    v.push(("CORES", crate::cores::mode_name().to_owned()));
    v.push(("LEAN_STEPS", on_off(crate::lean::steps())));
    v.push(("FTZ", on_off(crate::lean::ftz())));
    v.push(("SHADOW_AVX2", crate::shadow::avx2_name().to_owned()));
    v.push(("TRIM_ONCE", on_off(crate::mips::trim_once())));
    v.push(("SUBMIT_TIMES", on_off(crate::submittimes::on())));
    v.push(("RT_REFIT_EVERY", crate::rt::refit_every().to_string()));
    crate::pipeline::switches(&mut v);
    v
}

/// The switch line, if it differs from the last one said (the first call
/// says it): the state at the start, and again where a late value arrived.
pub fn report_switches() {
    let mut values = resolved();
    values.extend(
        NOTED
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .iter()
            .cloned(),
    );
    let text = render(&ORDER, &values);
    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    if *last != text {
        tracing::info!("v1.2 switches (resolved): {text}");
        *last = text;
    }
}

/// The streamed-memory pager's second: `refused_*` loads refused in it, the
/// title's pool `used` and `budget` in bytes (`crate::pager::line`).
pub(crate) fn pager_second(refused_budget: u64, refused_room: u64, used: u64, budget: u64) {
    PAGER_REFUSED_BUDGET.fetch_add(refused_budget, Relaxed);
    PAGER_REFUSED_ROOM.fetch_add(refused_room, Relaxed);
    PAGER_USED.store(used, Relaxed);
    PAGER_USED_PEAK.fetch_max(used, Relaxed);
    PAGER_BUDGET.store(budget, Relaxed);
}

/// What one counter line says, from its numbers.
struct Counts {
    slab: u64,
    slab_committed: u64,
    bc7_dict_blocks: u64,
    quad_whole: u64,
    kept_dropped: u64,
    ff_skipped: u64,
    ff_made: u64,
    refits_skipped: u64,
    refused_budget: u64,
    refused_room: u64,
    pool_used: u64,
    pool_peak: u64,
    pool_budget: u64,
}

impl Counts {
    fn text(&self) -> String {
        let mb = |b: u64| b >> 20;
        let pct = if self.pool_budget == 0 {
            0
        } else {
            self.pool_peak.saturating_mul(100) / self.pool_budget
        };
        format!(
            "copy slab {} taken, {} committed instead; BC7 blocks through the dictionary {}; quad variants drawn whole {}; \
             kept textures dropped {}; fixed-function calls skipped {} of {}; ray-tracing refits left for a later frame {}; stream loads refused {} for the title's budget, {} for room in the arena; title's \
             stream pool {} MB now, {} MB most ({pct}%) of {} MB",
            self.slab,
            self.slab_committed,
            self.bc7_dict_blocks,
            self.quad_whole,
            self.kept_dropped,
            self.ff_skipped,
            self.ff_skipped + self.ff_made,
            self.refits_skipped,
            self.refused_budget,
            self.refused_room,
            mb(self.pool_used),
            mb(self.pool_peak),
            mb(self.pool_budget),
        )
    }
}

/// The counters since the last call, as one info line (every five seconds).
pub fn report_counters() {
    let ff = crate::draw::ff_counts_take();
    let c = Counts {
        slab: COPY_SLAB_TAKEN.swap(0, Relaxed),
        slab_committed: COPY_SLAB_COMMITTED.swap(0, Relaxed),
        bc7_dict_blocks: bogdy_formats::bcpack::dict_blocks_take(),
        quad_whole: QUAD_WHOLE.swap(0, Relaxed),
        kept_dropped: KEPT_DROPPED.swap(0, Relaxed),
        ff_skipped: ff.0,
        ff_made: ff.1,
        refits_skipped: crate::rt::refits_skipped_take(),
        refused_budget: PAGER_REFUSED_BUDGET.swap(0, Relaxed),
        refused_room: PAGER_REFUSED_ROOM.swap(0, Relaxed),
        pool_used: PAGER_USED.load(Relaxed),
        pool_peak: PAGER_USED_PEAK.swap(0, Relaxed),
        pool_budget: PAGER_BUDGET.load(Relaxed),
    };
    tracing::info!("v1.2 counters (last 5 s): {}", c.text());
}

/// Both lines, from the frame meter's five-second report.
pub(crate) fn report() {
    report_switches();
    report_counters();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_render_each_name_in_order_with_pending_where_unsaid() {
        let values = [("B", "on".to_owned()), ("A", "off".to_owned())];
        assert_eq!(render(&["A", "B", "C"], &values), "A=off B=on C=pending");
    }

    #[test]
    fn should_append_names_outside_the_order_and_prefer_the_latest_value() {
        let values = [
            ("A", "1".to_owned()),
            ("X", "7".to_owned()),
            ("A", "2".to_owned()),
        ];
        assert_eq!(render(&["A"], &values), "A=2 X=7");
    }

    #[test]
    fn should_say_off_or_milliseconds_for_a_wait_budget() {
        assert_eq!(ms(None), "off");
        assert_eq!(ms(Some(Duration::from_millis(4))), "4 ms");
        assert_eq!(on_off(true), "on");
        assert_eq!(on_off(false), "off");
    }

    #[test]
    fn should_replace_a_noted_value_of_the_same_name() {
        note("V12_TEST_ONLY", "a");
        note("V12_TEST_ONLY", "b");
        let noted = NOTED.lock().unwrap();
        let mine: Vec<_> = noted
            .iter()
            .filter(|(n, _)| *n == "V12_TEST_ONLY")
            .collect();
        assert_eq!(mine.len(), 1);
        assert_eq!(mine[0].1, "b");
    }

    #[test]
    fn should_print_every_counter_with_the_pool_share() {
        let c = Counts {
            slab: 3,
            slab_committed: 1,
            bc7_dict_blocks: 4096,
            quad_whole: 2,
            kept_dropped: 5,
            ff_skipped: 8,
            ff_made: 2,
            refits_skipped: 0,
            refused_budget: 6,
            refused_room: 7,
            pool_used: 512 << 20,
            pool_peak: 768 << 20,
            pool_budget: 1024 << 20,
        };
        let text = c.text();
        assert!(
            text.contains("copy slab 3 taken, 1 committed instead"),
            "{text}"
        );
        assert!(text.contains("dictionary 4096"), "{text}");
        assert!(text.contains("drawn whole 2"), "{text}");
        assert!(text.contains("fixed-function calls skipped 8 of 10"), "{text}");
        assert!(
            text.contains("refused 6 for the title's budget, 7 for room"),
            "{text}"
        );
        assert!(
            text.contains("512 MB now, 768 MB most (75%) of 1024 MB"),
            "{text}"
        );
    }

    #[test]
    fn should_not_divide_by_a_pool_budget_of_zero() {
        let c = Counts {
            slab: 0,
            slab_committed: 0,
            bc7_dict_blocks: 0,
            quad_whole: 0,
            kept_dropped: 0,
            ff_skipped: 0,
            ff_made: 0,
            refits_skipped: 0,
            refused_budget: 0,
            refused_room: 0,
            pool_used: 0,
            pool_peak: 0,
            pool_budget: 0,
        };
        assert!(c.text().contains("(0%) of 0 MB"));
    }
}
