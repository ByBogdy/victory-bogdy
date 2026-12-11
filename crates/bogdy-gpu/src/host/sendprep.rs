//! Group-wise submission pipelining (`sendprep`): splits a large title
//! submission's command lists at safe closed prefix boundaries so each group
//! goes to the host GPU queue as soon as it is prepared while the CPU prepares
//! the next group in parallel.
//!
//! A cut between `lists[..j]` and `lists[j..]` is taken only when the suffix
//! cannot invalidate or depend on the prefix's preparation:
//! - No `Step::Run` (arbitrary title memory write) in the suffix;
//! - No title buffer copy (`Step::Copy`) in the suffix overlapping any range
//!   read by the prefix;
//! - No read in the suffix overlapping any write (GPU write, readback, or
//!   in-flight card copy) produced by the prefix (with same-copy refreshes
//!   distinguished via `touches_other`).
//!
//! Port of larpcity/larp PR #3326 (larping-clanker, GPL-3.0; author's A/B:
//! GPU idle "submission not yet sent" 5.24 -> 3.28 ms, p99 96 -> 88 ms) to
//! this tree. V1.4 FINAL: the first stage of the async-submit plan.
//!
//! Adaptive by default (`BOGDY_SENDPREP` unset, `1` or `auto`): a submission
//! is split only while the target host queue has no work in flight, since
//! splitting only helps when the card is idle waiting for the first draws and
//! otherwise just multiplies the per-submit cost. `BOGDY_SENDPREP=always`
//! splits every heavy submission (the old behaviour, for A/B);
//! `BOGDY_SENDPREP=0` sends the lists before the first cut as one group.

use crate::object::This;

/// Number of target groups for a large submission (3 groups -> cuts at 25% and 50%).
const PARTS: usize = 3;
/// Minimum total submission weight before splitting is worthwhile.
const MIN_WEIGHT: u64 = 32;
/// Maximum failed cut checks before sending the remainder as one group.
const MAX_TRIES: usize = 4;

const K_REFRESH: u8 = 0;
const K_COPY: u8 = 1;
const K_FILL: u8 = 2;
const K_HOST: u8 = 3;

#[derive(Default)]
struct Summary {
    weight: u64,
    /// A step that may write title memory anywhere (`Step::Run`).
    run: bool,
    /// What its steps read: `(copy_ptr for Refresh/Exact else 0, from, to, kind)`.
    reads: Vec<(usize, usize, usize, u8)>,
    /// What it writes for later preparation to see: `(owner_copy_ptr else 0, from, to)`.
    writes: Vec<(usize, usize, usize)>,
    /// Title memory ranges its buffer copies write: `(from, to)`.
    title_writes: Vec<(usize, usize)>,
}

fn summary(
    hosts: &[&super::HostList],
    line: Option<(&[(usize, usize)], &[(usize, usize, usize)])>,
) -> Summary {
    use super::Step;
    let mut s = Summary::default();
    for h in hosts {
        let d = h.deferred();
        s.weight += 1;
        for step in &d.copies {
            s.weight += 1;
            match step {
                &Step::Copy(dst, src, len, _) => {
                    s.weight += (len >> 16) as u64;
                    s.reads.push((0, src, src + len, K_COPY));
                    s.reads.push((0, dst, dst + len, K_COPY));
                    s.title_writes.push((dst, dst + len));
                    if let Some((w, _)) = line
                        && (super::touches(w, src, src + len) || super::touches(w, dst, dst + len))
                    {
                        s.writes.push((0, dst, dst + len));
                    }
                }
                &Step::Fill(_, src, len, _) => {
                    s.weight += (len >> 16) as u64;
                    s.reads.push((0, src, src + len, K_FILL));
                }
                &Step::HostRead(src, len, _) => s.reads.push((0, src, src + len, K_HOST)),
                Step::Refresh(copy, address, len, _) | Step::Exact(copy, address, len, _) => {
                    let (from, to) = (*address, *address + *len);
                    let mine = std::sync::Arc::as_ptr(copy) as usize;
                    s.reads.push((mine, from, to, K_REFRESH));
                    if matches!(step, Step::Refresh(..))
                        && let Some((w, by)) = line
                        && super::touches_other(w, by, mine, from, to)
                    {
                        for &(o, a, b) in by.iter().filter(|&&(o, a, b)| o != mine && a < to && from < b) {
                            s.writes.push((o, a.max(from), b.min(to)));
                        }
                    }
                }
                Step::GpuWrite(copy, address, len) => {
                    s.writes.push((std::sync::Arc::as_ptr(copy) as usize, *address, *address + *len));
                }
                Step::Run(_) => s.run = true,
                Step::Host(_) => {}
            }
        }
        for &(_, at, [row, rows, pitch]) in d.backs.iter() {
            if row > 0 && rows > 0 {
                let span = rows.saturating_sub(1).saturating_mul(pitch).saturating_add(row);
                s.writes.push((0, at, at.saturating_add(span)));
            }
        }
    }
    s
}

#[derive(Default)]
struct Prefix {
    written: Vec<(usize, usize)>,
    by_copy: Vec<(usize, usize, usize)>,
    read: Vec<(usize, usize)>,
}

impl Prefix {
    fn take(&mut self, s: &Summary) {
        super::join_ranges(&mut self.written, s.writes.iter().map(|&(_, a, b)| (a, b)));
        super::join_copy_ranges(&mut self.by_copy, s.writes.iter().copied());
        super::join_ranges(&mut self.read, s.reads.iter().map(|&(_, a, b, _)| (a, b)));
    }
}

/// Returns `true` if `rest` is closed against `p` (safe to cut before `rest`).
fn is_cut_safe(p: &Prefix, rest: &[Summary]) -> bool {
    if rest.iter().any(|s| s.run) {
        return false;
    }
    if rest.iter().flat_map(|s| s.title_writes.iter()).any(|&(a, b)| super::touches(&p.read, a, b)) {
        return false;
    }
    if p.written.is_empty() {
        return true;
    }
    for s in rest {
        for &(copy, a, b, kind) in &s.reads {
            let hit = match kind {
                K_REFRESH => super::touches_other(&p.written, &p.by_copy, copy, a, b),
                _ => super::touches(&p.written, a, b),
            };
            if hit {
                return false;
            }
        }
    }
    true
}

/// Computes group boundaries `[0, ..., sums.len()]` for `sums`.
fn plan_bounds(sums: &[Summary]) -> Vec<usize> {
    let n = sums.len();
    if n < 2 {
        return vec![0, n];
    }
    let total: u64 = sums.iter().map(|s| s.weight).sum();
    if total < MIN_WEIGHT {
        return vec![0, n];
    }
    let targets: [u64; PARTS - 1] = [total >> 2, total >> 1];
    let mut bounds = vec![0];
    let mut t = 0;
    let mut weight = 0u64;
    let mut prefix = Prefix::default();
    let mut tries = 0;
    for j in 1..n {
        weight += sums[j - 1].weight;
        prefix.take(&sums[j - 1]);
        if t >= targets.len() || weight < targets[t] {
            continue;
        }
        if is_cut_safe(&prefix, &sums[j..]) {
            bounds.push(j);
            while t < targets.len() && weight >= targets[t] {
                t += 1;
            }
        } else {
            tries += 1;
            if tries >= MAX_TRIES {
                break;
            }
        }
    }
    bounds.push(n);
    bounds
}

/// Splits `lists` into safe closed groups when worthwhile and sends each group
/// through `Host::execute_late` as soon as it is prepared.
pub(crate) fn execute(host: &super::Host, lists: &[This], queue: usize) {
    let n = lists.len();
    let split = n >= 2 && splits(mode(), || host.has_flights(queue, 0));
    let bounds = if !split || (1..n).any(|i| !lists[i].is_null() && lists[..i].contains(&lists[i])) {
        vec![0, n]
    } else {
        let hosts: Vec<Vec<&super::HostList>> = lists.iter().map(|&l| crate::list::host_lists_of(l)).collect();
        let (written, by_copy) = {
            let line = super::line();
            (line.written.clone(), line.by_copy.clone())
        };
        let sums: Vec<Summary> = hosts.iter().map(|h| summary(h, Some((&written, &by_copy)))).collect();
        plan_bounds(&sums)
    };
    for pair in bounds.windows(2) {
        let (taken, order) = crate::list::detach(&lists[pair[0]..pair[1]]);
        host.execute_late(taken, order, queue, [0; 2]);
    }
}

/// How `BOGDY_SENDPREP` chooses whether to split a submission.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mode {
    /// Never split (`0`/`off`/`false`/`no`).
    Off,
    /// Split only while the target host queue has nothing in flight
    /// (default; unset, `1`, `auto`, or anything else).
    Auto,
    /// Always split heavy submissions (`always`; the old behaviour, for A/B).
    Always,
}

fn parse_mode(value: Option<&str>) -> Mode {
    match value.map(|v| v.trim().to_ascii_lowercase()) {
        Some(v) if matches!(v.as_str(), "0" | "off" | "false" | "no") => Mode::Off,
        Some(v) if v == "always" => Mode::Always,
        _ => Mode::Auto,
    }
}

/// Whether to plan a split under `mode`; `busy` (whether the target queue
/// already has work in flight) is only asked in [`Mode::Auto`]. With work in
/// flight the card is not waiting for the first group, so splitting would
/// only multiply the per-submit cost.
fn splits(mode: Mode, busy: impl FnOnce() -> bool) -> bool {
    match mode {
        Mode::Off => false,
        Mode::Always => true,
        Mode::Auto => !busy(),
    }
}

/// `BOGDY_SENDPREP` (`auto`; `always`, the default unless BOGDY_SUBMIT153; `0` off).
fn mode() -> Mode {
    static MODE: std::sync::OnceLock<Mode> = std::sync::OnceLock::new();
    *MODE.get_or_init(|| {
        // Unset: `auto` with BOGDY_SUBMIT153 (framepace PR #153), else `always` (V1.4 FINAL,
        // measured); `1`/`on` keeps its old meaning, `always`.
        let set = std::env::var("BOGDY_SENDPREP").ok().filter(|v| !v.trim().is_empty());
        let mode = match set.as_deref().map(|v| v.trim().to_ascii_lowercase()) {
            None if crate::perf_flags::submit153() => Mode::Auto,
            None => Mode::Always,
            Some(v) if matches!(v.as_str(), "1" | "on" | "true" | "yes") => Mode::Always,
            Some(v) => parse_mode(Some(&v)),
        };
        tracing::info!(
            ?mode,
            "perf: large submissions sent in closed groups (BOGDY_SENDPREP auto|always|0, larp #3326)"
        );
        mode
    })
}

#[cfg(test)]
mod tests {
    use super::{K_COPY, K_REFRESH, Mode, Summary, parse_mode, plan_bounds, splits};

    #[test]
    fn parses_mode() {
        assert_eq!(parse_mode(None), Mode::Auto);
        assert_eq!(parse_mode(Some("1")), Mode::Auto);
        assert_eq!(parse_mode(Some(" auto ")), Mode::Auto);
        assert_eq!(parse_mode(Some("ALWAYS")), Mode::Always);
        for off in ["0", "off", "False", "no"] {
            assert_eq!(parse_mode(Some(off)), Mode::Off);
        }
    }

    #[test]
    fn auto_mode_splits_only_when_queue_idle() {
        assert!(splits(Mode::Auto, || false));
        assert!(!splits(Mode::Auto, || true));
        assert!(splits(Mode::Always, || true));
        assert!(!splits(Mode::Off, || false));
        // `busy` is not queried outside auto mode.
        assert!(splits(Mode::Always, || unreachable!()));
        assert!(!splits(Mode::Off, || unreachable!()));
    }

    #[test]
    fn splits_independent_heavy_lists_into_groups() {
        let sums: Vec<Summary> = (0..8)
            .map(|_| Summary { weight: 10, ..Default::default() })
            .collect();
        let bounds = plan_bounds(&sums);
        assert_eq!(bounds, vec![0, 2, 4, 8]);
    }

    #[test]
    fn refuses_cut_when_suffix_has_run_or_overlapping_write() {
        // Suffix with `Step::Run` blocks all cuts before it.
        let mut sums: Vec<Summary> = (0..8)
            .map(|_| Summary { weight: 10, ..Default::default() })
            .collect();
        sums[7].run = true;
        assert_eq!(plan_bounds(&sums), vec![0, 8]);

        // Suffix title write overlapping prefix read blocks the cut.
        let mut sums2: Vec<Summary> = (0..4)
            .map(|_| Summary { weight: 16, ..Default::default() })
            .collect();
        sums2[0].reads.push((0, 0x1000, 0x2000, K_COPY));
        sums2[3].title_writes.push((0x1800, 0x2800));
        assert_eq!(plan_bounds(&sums2), vec![0, 4]);

        // Suffix refresh of another copy overlapping prefix GPU write blocks cut,
        // while same-copy refresh allows cut.
        let mut sums3: Vec<Summary> = (0..4)
            .map(|_| Summary { weight: 16, ..Default::default() })
            .collect();
        sums3[0].writes.push((0xAAA, 0x4000, 0x5000));
        sums3[3].reads.push((0xBBB, 0x4000, 0x5000, K_REFRESH));
        assert_eq!(plan_bounds(&sums3), vec![0, 4]);

        sums3[3].reads[0].0 = 0xAAA;
        assert!(plan_bounds(&sums3).len() > 2);
    }
}
