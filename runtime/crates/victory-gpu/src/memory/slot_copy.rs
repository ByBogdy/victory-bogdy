//! Ray tracing on (the structure builder runs): copies out of the slots the
//! builder was asked structures' compacted sizes into are made once the list
//! has run (`VICTORY_SLOT_COPY_LATE`).
//!
//! From FiveNine/victory-proton ae1624b6 (2026-11-28): the title asks the
//! builder for each structure's compacted size (a dispatch of one thread
//! stores it into a slot of a small title buffer), copies the slot into
//! read-back memory with a buffer copy behind that dispatch, reads it there
//! once told the submission ran, reserves that much for the structure's
//! compacted copy and clones into it. A copy into memory without a host copy
//! (the read-back) is done at submission on the CPU (`crate::list`
//! `buffer_copy`, `HostList::defer_copy`), before any dispatch of the
//! submission ran: the read-back got the slot's previous answer, the title
//! reserved too little, and the clone ran over the structures behind its
//! target (speckled, darkened interiors). FiveNine's run on an RX 9070 XT
//! (Jason's house): clones longer than their target 56 -> 0, broken
//! structures in a dump 202 -> 1. Here the copy becomes a value written when
//! the list has run (`crate::queue::Written::CopyOf`), in order with the
//! list's other bottom-of-pipe writes, after its shader writes have landed.
//!
//! With `VICTORY_RT_SIZES_CPU=1` (the `rt` and `rt-lite` sets) the CPU stores
//! each answer into the slot when the build is recorded, so the copy at
//! submission already reads the answer, and a copy made later could read the
//! answer for a newer build into the same slot: there the copies stay at
//! submission unless `VICTORY_SLOT_COPY_LATE=1` asks.
//!
//! Switch (read once): `VICTORY_SLOT_COPY_LATE` unset: on when the builder
//! runs without `VICTORY_RT_SIZES_CPU`; `0`: never (as before); `1`: also with
//! `VICTORY_RT_SIZES_CPU`. Without the builder no slot is ever noted, so
//! nothing changes.
//!
//! Memory: at most [`SLOTS_MOST`] slots (8 bytes each); past it they are let
//! go and noted again as the title asks.

use std::collections::HashSet;
use std::sync::OnceLock;
use std::sync::RwLock;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

/// Slots the builder was asked sizes into (8-byte aligned addresses).
static SLOTS: RwLock<Option<HashSet<u64>>> = RwLock::new(None);
/// Whether any slot was noted (a copy before the first asks no lock).
static ANY: AtomicBool = AtomicBool::new(false);
const SLOTS_MOST: usize = 1 << 16;
/// The longest copy looked at (the title copies a few answers at a time).
const COPY_MOST: u64 = 4096;
/// Copies made late since the start, for the line.
static LATE: AtomicU64 = AtomicU64::new(0);

/// What `VICTORY_SLOT_COPY_LATE` says.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Mode {
    Off,
    /// Unless the CPU answers the sizes.
    Default,
    Always,
}

fn parse(v: Option<&str>) -> Mode {
    match v.map(str::trim) {
        Some("0") => Mode::Off,
        Some("1") => Mode::Always,
        _ => Mode::Default,
    }
}

/// Whether the copies out of slots are made late (see the module).
fn on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        let mode = parse(std::env::var("VICTORY_SLOT_COPY_LATE").ok().as_deref());
        let on = match mode {
            Mode::Off => false,
            Mode::Default => !super::calls::sizes_cpu(),
            Mode::Always => true,
        };
        if super::builder_asked() {
            tracing::info!(
                ?mode,
                on,
                "ray tracing: copies out of the builder's size slots made once their list has run (VICTORY_SLOT_COPY_LATE; \
                 from FiveNine/victory-proton ae1624b6)"
            );
        }
        on
    })
}

/// The builder was asked a structure's size into `slot` (a dispatch of its
/// size program, `super::asks_size`).
pub(super) fn noted(slot: u64) {
    if !on() {
        return;
    }
    let mut set = SLOTS.write().unwrap_or_else(|e| e.into_inner());
    let set = set.get_or_insert_with(HashSet::new);
    if set.len() >= SLOTS_MOST {
        set.clear();
    }
    set.insert(slot & !7);
    ANY.store(true, Relaxed);
}

/// Whether `[at, at + len)` holds a slot the builder was asked a size into
/// (a copy out of it is to be made once its list has run).
pub(crate) fn is_size_slot(at: u64, len: u64) -> bool {
    if !ANY.load(Relaxed) || len == 0 || len > COPY_MOST {
        return false;
    }
    let set = SLOTS.read().unwrap_or_else(|e| e.into_inner());
    let hit = set.as_ref().is_some_and(|s| holds(s, at, len));
    if hit {
        let n = LATE.fetch_add(1, Relaxed) + 1;
        if n == 1 || (n.is_power_of_two() && n >= 1024) {
            tracing::info!(
                n,
                "ray tracing: copies out of size slots made once their list had run (VICTORY_SLOT_COPY_LATE)"
            );
        }
    }
    hit
}

/// Whether a slot of `set` lies in `[at, at + len)` (slots are 8-byte
/// aligned; one that starts before `at` but reaches into it counts).
fn holds(set: &HashSet<u64>, at: u64, len: u64) -> bool {
    let Some(end) = at.checked_add(len) else {
        return false;
    };
    (at & !7..end).step_by(8).any(|a| set.contains(&a))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_switch_is_read() {
        assert_eq!(parse(None), Mode::Default);
        assert_eq!(parse(Some(" 0 ")), Mode::Off);
        assert_eq!(parse(Some("1")), Mode::Always);
        assert_eq!(parse(Some("yes")), Mode::Default);
    }

    #[test]
    fn a_copy_holding_a_slot_is_found() {
        let set: HashSet<u64> = [0x5_0000_1008u64, 0x5_0000_2000].into_iter().collect();
        assert!(holds(&set, 0x5_0000_1008, 8));
        assert!(holds(&set, 0x5_0000_1000, 16));
        // (A copy starting inside the slot.)
        assert!(holds(&set, 0x5_0000_100C, 4));
        assert!(holds(&set, 0x5_0000_1F00, 0x200));
        assert!(!holds(&set, 0x5_0000_1010, 8));
        assert!(!holds(&set, 0x5_0000_1000, 8));
        assert!(!holds(&set, u64::MAX - 3, 8));
    }

    /// Without the builder (the test process has no switch) no slot is
    /// noted, and no copy is made late.
    #[test]
    fn nothing_is_late_before_a_slot_is_noted() {
        assert!(!is_size_slot(0x5_0000_1008, 8));
        assert!(!is_size_slot(0x5_0000_1008, 0));
    }
}
