//! V2.1 switches for the per-draw CPU ports from skuza-oss/vodka (GPL-3.0),
//! each off by default, each with the old path left as it was.
//!
//! `BOGDY_VODKA_CPU=1` turns on, together, the recording-side ones
//! (`HostList::uses` MRU, standing-table fast path, vertex and
//! index set dedup, lock-free `make_from`, memo spans) for an easy A/B. A
//! switch set to `0` stays off under the umbrella. (The per-list byte
//! views cache, vodka 2d1dc51, is not here: framepace PR #153's
//! `Built::byte_views` does it, with its owed-work check.)

use std::sync::OnceLock;

/// Whether `value` turns a switch on.
fn truthy(value: &str) -> bool {
    matches!(value.trim(), "1" | "on" | "true" | "yes")
}

/// `BOGDY_VODKA_CPU=1`: the umbrella for the recording-side ports.
pub(crate) fn umbrella() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        let on = std::env::var("BOGDY_VODKA_CPU").is_ok_and(|v| truthy(&v));
        tracing::info!(on, "vodka CPU pack: uses MRU, standing fast path, input dedup, make_from fast, memo spans (BOGDY_VODKA_CPU)");
        crate::v12::note("VODKA_CPU", crate::v12::on_off(on));
        on
    })
}

/// A switch's value: its own variable when set, else the umbrella when
/// `in_umbrella`.
fn resolve(name: &'static str, in_umbrella: bool) -> bool {
    match std::env::var(name) {
        Ok(v) => truthy(&v),
        Err(_) => in_umbrella && umbrella(),
    }
}

macro_rules! switch {
    ($(#[$doc:meta])* $fn:ident, $var:literal, $note:literal, $umbrella:expr, $what:literal) => {
        $(#[$doc])*
        pub(crate) fn $fn() -> bool {
            #[cfg(test)]
            if let Some(on) = FORCE.with(std::cell::Cell::get) {
                return on;
            }
            static ON: OnceLock<bool> = OnceLock::new();
            *ON.get_or_init(|| {
                let on = resolve($var, $umbrella);
                tracing::info!(on, concat!($what, " (", $var, ")"));
                crate::v12::note($note, crate::v12::on_off(on));
                on
            })
        }
    };
}

// Tests: every switch of this module forced for this thread.
#[cfg(test)]
thread_local! {
    pub(crate) static FORCE: std::cell::Cell<Option<bool>> = const { std::cell::Cell::new(None) };
}

switch!(
    /// `BOGDY_USES_MRU=1`: a host list's texture use that repeats the one
    /// noted at its place returns with no lock (`HostList::uses`), and a
    /// list that named no texture skips that lock at its clear (vodka
    /// 45c0aaf).
    uses_mru, "BOGDY_USES_MRU", "USES_MRU", true,
    "host lists: repeated texture uses found with no lock"
);

switch!(
    /// `BOGDY_STAND_FAST=1`: a bind whose table list stands with nothing
    /// owed by the entries its stage reads is found before
    /// `State::stand` (no lend of the list, no call; vodka 6ccc959).
    stand_fast, "BOGDY_STAND_FAST", "STAND_FAST", true,
    "draw: standing table lists found before stand"
);

switch!(
    /// `BOGDY_INPUT_DEDUP=1`: a title vertex or index buffer set that
    /// leaves the views as they were keeps the host list's recording of
    /// them (vodka 2d1dc51).
    input_dedup, "BOGDY_INPUT_DEDUP", "INPUT_DEDUP", true,
    "draw: vertex and index sets that change nothing keep the host recording"
);

switch!(
    /// `BOGDY_MAKE_FROM_FAST=1`: a draw's look at a title slot whose
    /// record is the one its last finished making used returns the view
    /// with no stripe lock (`HostHeap::make_from`; vodka 43d60e8).
    make_from_fast, "BOGDY_MAKE_FROM_FAST", "MAKE_FROM_FAST", true,
    "views: unchanged title slots found by draws with no lock"
);

switch!(
    /// `BOGDY_MEMO_SPANS=1`: a draw state's memo keeps the span over which
    /// a found copy answers (`shadow::find_with_span`), so another offset
    /// into the same buffer needs no find (vodka 8d16ed3).
    memo_spans, "BOGDY_MEMO_SPANS", "MEMO_SPANS", true,
    "draw: memo spans answer any offset inside a found buffer"
);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn truthy_values() {
        for v in ["1", "on", "true", " yes "] {
            assert!(truthy(v), "{v}");
        }
        for v in ["0", "", "off", "no", "2"] {
            assert!(!truthy(v), "{v}");
        }
    }
}
