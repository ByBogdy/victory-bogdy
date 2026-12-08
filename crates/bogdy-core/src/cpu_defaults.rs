//! V1.4 FINAL: the switch set that won the 2026-12-08 same-route test
//! ("C": 19.2 fps against 17.8 with none, frames over 50 ms 52 % against 65 %,
//! Ryzen 5 3600X + RX 9060 XT) is the default on processors with at most
//! [`SMALL_CPU_MAX_CORES`] physical cores.
//!
//! Applied once at the start of `main`, after the `LARP_*` names are copied
//! and before any thread is started or any switch is read: each name of
//! [`SMALL_CPU_SET`] the environment does not set gets the set's value. A name
//! the user sets keeps the user's value, so every switch stays overridable:
//! `=0` turns a yes/no switch off, and for the switches that take a number or
//! a word (`DSTORAGE_WORKERS`, `DSTORAGE_FILE_READS`, `WORLD_WORKERS`)
//! `=0` is removed from the environment so that the engine's earlier default
//! applies (their readers would otherwise take `0` as a count of one, or as an
//! unknown word).
//!
//! `BOGDY_CPU_DEFAULTS=0` applies nothing (every switch as before V1.4 FINAL);
//! `BOGDY_CPU_DEFAULTS=1` applies the set on any processor.

/// The most physical cores a processor has for [`SMALL_CPU_SET`] to apply.
pub const SMALL_CPU_MAX_CORES: usize = 8;

/// The set, by `BOGDY_*` name, with the value it takes.
///
/// Trimmed after the regression hunt (2026-12-08): the whole "C" set measured
/// the same as none at 6-8k draws, so only the parts with a reason of their
/// own stay: fewer DirectStorage and pipeline threads beside the title on a
/// small processor (AMD's core-count guidance), the capped archive reads
/// (streaming spikes, larp-amd 40a2ad98) and the AVX2 compare (same result,
/// fewer instructions). `NULL_RELEASED` (holds released textures 2 s and
/// walks every heap slot under locks), `CORES=ccx`, `HIGH_QOS`, `LEAN_STEPS`
/// and `FTZ` stay opt-in.
pub const SMALL_CPU_SET: [(&str, &str); 4] = [
    ("BOGDY_DSTORAGE_WORKERS", "6"),
    ("BOGDY_DSTORAGE_FILE_READS", "4"),
    ("BOGDY_WORLD_WORKERS", "half"),
    ("BOGDY_SHADOW_AVX2", "1"),
];

/// The names of the set whose `0` is removed rather than passed on.
const ZERO_CLEARS: [&str; 3] = ["BOGDY_DSTORAGE_WORKERS", "BOGDY_DSTORAGE_FILE_READS", "BOGDY_WORLD_WORKERS"];

/// What [`plan`] asks of the environment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    /// Set the variable to the value.
    Set(&'static str, &'static str),
    /// Remove the variable (the user's `0` for the engine's earlier default).
    Clear(&'static str),
}

/// Whether the set applies: `master` is `BOGDY_CPU_DEFAULTS`, `physical` the
/// physical cores (`None`: not known, taken as a small processor, the one
/// the set was measured on being the common case of the players).
pub fn applies(master: Option<&str>, physical: Option<usize>) -> bool {
    match master.map(str::trim) {
        Some("0" | "off") => false,
        Some("1" | "on") => true,
        _ => physical.is_none_or(|c| c <= SMALL_CPU_MAX_CORES),
    }
}

/// The changes to the environment for `physical` cores, `get` reading a
/// variable as the environment has it.
pub fn plan(physical: Option<usize>, get: impl Fn(&str) -> Option<String>) -> Vec<Action> {
    let mut out = Vec::new();
    let on = applies(get("BOGDY_CPU_DEFAULTS").as_deref(), physical);
    for (name, value) in SMALL_CPU_SET {
        match get(name) {
            Some(v) if v.trim() == "0" && ZERO_CLEARS.contains(&name) => out.push(Action::Clear(name)),
            Some(_) => {}
            None if on => out.push(Action::Set(name, value)),
            None => {}
        }
    }
    out
}

/// The line `main` logs: what was applied and why.
pub fn describe(physical: Option<usize>, actions: &[Action]) -> String {
    let set: Vec<String> = actions
        .iter()
        .filter_map(|a| match a {
            Action::Set(n, v) => Some(format!("{}={v}", n.trim_start_matches("BOGDY_"))),
            Action::Clear(_) => None,
        })
        .collect();
    let cores = physical.map_or_else(|| "unknown".to_owned(), |c| c.to_string());
    if set.is_empty() {
        format!("V1.4 CPU defaults: none applied (physical cores {cores})")
    } else {
        format!("V1.4 CPU defaults (physical cores {cores}): {}", set.join(" "))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env<'a>(pairs: &'a [(&'a str, &'a str)]) -> impl Fn(&str) -> Option<String> + 'a {
        move |n| pairs.iter().find(|(k, _)| *k == n).map(|(_, v)| (*v).to_owned())
    }

    #[test]
    fn should_set_the_whole_set_when_six_cores_and_nothing_set() {
        let actions = plan(Some(6), env(&[]));
        assert_eq!(actions.len(), SMALL_CPU_SET.len());
        assert!(actions.contains(&Action::Set("BOGDY_WORLD_WORKERS", "half")));
        assert!(actions.contains(&Action::Set("BOGDY_DSTORAGE_WORKERS", "6")));
    }

    #[test]
    fn should_set_nothing_when_more_than_eight_cores() {
        assert!(plan(Some(12), env(&[])).is_empty());
        assert!(!plan(Some(8), env(&[])).is_empty());
    }

    #[test]
    fn should_keep_the_users_value_when_a_switch_is_set() {
        let actions = plan(Some(6), env(&[("BOGDY_SHADOW_AVX2", "0"), ("BOGDY_WORLD_WORKERS", "2")]));
        assert!(!actions.iter().any(|a| matches!(a, Action::Set("BOGDY_SHADOW_AVX2" | "BOGDY_WORLD_WORKERS", _))));
        assert!(!actions.contains(&Action::Clear("BOGDY_SHADOW_AVX2")));
    }

    #[test]
    fn should_clear_a_zero_of_a_numeric_or_word_switch() {
        let actions = plan(Some(6), env(&[("BOGDY_DSTORAGE_WORKERS", "0"), ("BOGDY_WORLD_WORKERS", " 0 ")]));
        assert!(actions.contains(&Action::Clear("BOGDY_DSTORAGE_WORKERS")));
        assert!(actions.contains(&Action::Clear("BOGDY_WORLD_WORKERS")));
    }

    #[test]
    fn should_follow_the_master_switch() {
        assert!(plan(Some(6), env(&[("BOGDY_CPU_DEFAULTS", "0")])).is_empty());
        assert_eq!(plan(Some(16), env(&[("BOGDY_CPU_DEFAULTS", "1")])).len(), SMALL_CPU_SET.len());
        assert!(applies(None, None));
    }

    #[test]
    fn should_describe_the_applied_values() {
        let text = describe(Some(6), &plan(Some(6), env(&[])));
        assert!(text.contains("DSTORAGE_FILE_READS=4"), "{text}");
        assert!(describe(Some(16), &[]).contains("none applied"));
    }
}
