//! `VICTORY_BVH_INPUTS_AT_SUBMIT` (off by default; an internal review
//! of 2026-11-28, finding F2, mechanism 2): the pages
//! of arenas a dispatch of the structure builder named (what [`super::ready`]
//! and [`known`] make ready for it: geometry, instance arrays, scratch, any
//! root view outside title buffers) are taken from title memory again when
//! the list is submitted, not only when it is recorded.
//!
//! Without it such a page is taken by [`Memory::bring`] once a frame, when
//! the first list of the frame that names it is recorded (`looked == frame`).
//! The title's queue may write the memory after that and before the list
//! runs (streaming, its CPU's writes, a copy of an earlier submission):
//! title buffers' copies are refreshed at the submission, an arena's page is
//! not, and the builder reads the old bytes, a structure with a healthy
//! header and stale geometry.
//!
//! With it every builder dispatch's newly named arena pages (once per list
//! and page) get a step of the list's own, at the submission, in the order
//! of its other steps: a page the write watch says the title wrote since it
//! was last taken is merged as `bring` does (the dwords that differ), and the
//! copy's refresh after the step sends them. Left alone: pages the builder
//! was given to write (`known`'s builder-wrote mark: what the builder made
//! of them is on the card only), and pages of packed structures (`land` sends
//! those at the submission already). `VICTORY_BVH_INPUTS_AT_SUBMIT=all`
//! compares every page named, whatever the write watch says, and counts the
//! pages that differ although it said not written.
//!
//! Every five seconds a line: steps, pages named, re-taken (written since
//! taken), and of those with bytes that changed since they were last taken
//! (at the list's recording or earlier in its frame), by how many frames the
//! submission came after the recording. That count is the evidence for
//! mechanism 2: 0 over a run that shows black patches rules it out.
//!
//! shortcut: with `VICTORY_JOIN_PARTS` above 1 or `VICTORY_REFRESH_FRONT=1`
//! every copy is refreshed in front of the steps and a later refresh of the
//! same span is dropped (`crate::host`, `refresh_front`): the bytes taken
//! here then go up with the next submission, as `land`'s do, unless
//! `VICTORY_MEMORY_LAND_SENT=1` ([`super::land_sent`]) refreshes them after
//! the steps.

use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

use super::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Mode {
    Off,
    /// The pages the write watch says were written.
    Watch,
    /// Every page named, compared.
    All,
}

pub(super) fn mode() -> Mode {
    static MODE: OnceLock<Mode> = OnceLock::new();
    *MODE.get_or_init(|| {
        let mode = parse(std::env::var("VICTORY_BVH_INPUTS_AT_SUBMIT").ok().as_deref());
        if mode != Mode::Off {
            tracing::info!(
                ?mode,
                "VICTORY_BVH_INPUTS_AT_SUBMIT: the arena pages the structure builder's dispatches name are taken from title memory again at each submission"
            );
        }
        mode
    })
}

fn parse(value: Option<&str>) -> Mode {
    match value.map(str::trim) {
        Some("1") => Mode::Watch,
        Some("all") => Mode::All,
        _ => Mode::Off,
    }
}

pub(super) fn on() -> bool {
    mode() != Mode::Off
}

/// `pages` (sorted) as runs of consecutive pages: index ranges into it.
fn runs(pages: &[u64]) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < pages.len() {
        let mut j = i + 1;
        while j < pages.len() && pages[j] == pages[j - 1] + 1 {
            j += 1;
        }
        out.push((i, j));
        i = j;
    }
    out
}

/// A key for once per list ([`HostList::first_use`]).
const LIST: usize = usize::MAX - (10 << 33);
/// Lists kept track of, at most (a list is a pool's; past it all are let go).
const LISTS_MOST: usize = 4096;
/// Seconds between report lines.
const EVERY: f64 = 5.0;

/// Pages named by the builder's dispatches of the lists being recorded.
#[derive(Default)]
pub(super) struct AtSubmit {
    /// While a builder dispatch is being made ready: the arena pages
    /// [`Memory::bring`] was asked for.
    pub(super) collecting: Option<Vec<u64>>,
    /// By list (its address): the pages that have a step already.
    lists: HashMap<usize, HashSet<u64>>,
    tally: Tally,
}

/// Since the last report line.
#[derive(Default)]
struct Tally {
    from: Option<std::time::Instant>,
    /// Steps recorded; steps run; pages they named.
    steps: u64,
    ran: u64,
    named: u64,
    /// Left alone: given back since, the builder's, a packed structure's,
    /// no longer committed title memory.
    gone: u64,
    uncommitted: u64,
    marked: u64,
    packed: u64,
    /// Written since taken (the write watch), compared.
    written: u64,
    /// Of the pages compared: with bytes that differed, by frames between
    /// recording and submission (0, 1, 2 or more); the bytes; first takes.
    changed: [u64; 3],
    bytes: u64,
    first: u64,
    /// (`=all`.) Pages compared that the watch said were not written, and
    /// of them those that differed all the same.
    unwatched: u64,
    missed: u64,
    micros: u64,
}

impl Memory {
    /// After a builder dispatch was made ready in `list` (recorded in
    /// `frame`): a step at the list's submission for the arena pages it
    /// named that no earlier dispatch of the list named, and their copies'
    /// refreshes after it.
    pub(super) fn at_submit_step(&mut self, list: &HostList, frame: u64) {
        let Some(mut named) = self.at_submit.collecting.take() else {
            return;
        };
        let key = std::ptr::from_ref(list) as usize;
        if list.first_use(LIST) {
            if self.at_submit.lists.len() >= LISTS_MOST {
                self.at_submit.lists.clear();
            }
            self.at_submit.lists.insert(key, HashSet::new());
        }
        let seen = self.at_submit.lists.entry(key).or_default();
        named.retain(|&page| seen.insert(page));
        if named.is_empty() {
            return;
        }
        self.at_submit.tally.steps += 1;
        let places: Vec<(usize, usize)> = named
            .iter()
            .filter_map(|p| self.pages.get(p).map(|h| (h.copy, h.at)))
            .collect();
        list.defer_host(move || {
            if let Some(m) = MEMORY.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
                m.watch_ctx("inputs at a submission (VICTORY_BVH_INPUTS_AT_SUBMIT)");
                m.retake(&named, frame);
                m.watch_ctx("");
            }
        });
        // (Pending in the submission's batch until a step that writes title
        // memory flushes it: these come after the step whatever came before.)
        for (copy, at) in places {
            self.copies[copy].refresh(list, at as u64, PAGE);
        }
    }

    /// At a submission: `pages` (a list's step, recorded in `recorded`) from
    /// title memory again where it wrote them since they were last taken.
    fn retake(&mut self, pages: &[u64], recorded: u64) {
        let started = std::time::Instant::now();
        let all = mode() == Mode::All;
        let lag = (crate::frame::current().saturating_sub(recorded) as usize).min(2);
        let mut pages = pages.to_vec();
        pages.sort_unstable();
        self.at_submit.tally.ran += 1;
        for (i, j) in runs(&pages) {
            let (first, end) = (pages[i], pages[j - 1] + 1);
            let answer = crate::watch::writes((first * PAGE) as usize, (end * PAGE) as usize, true);
            let now = answer.as_ref().map_or(1, |a| a.0);
            for &page in &pages[i..j] {
                let t = &mut self.at_submit.tally;
                t.named += 1;
                let Some(held) = self.pages.get_mut(&page) else {
                    t.gone += 1;
                    continue;
                };
                if held.wrote {
                    t.marked += 1;
                    continue;
                }
                if held.owners > 0 {
                    t.packed += 1;
                    continue;
                }
                // (Taken at the recording; given back by the title since.)
                if !crate::texture::committed((page * PAGE) as *const u8, PAGE as usize) {
                    t.uncommitted += 1;
                    continue;
                }
                let wrote = answer.as_ref().map(|(_, w)| {
                    w.binary_search_by_key(&(page as usize), |w| w.0)
                        .map_or(0, |k| w[k].1)
                });
                let stale = held.taken == 0 || wrote.is_none_or(|w| w > held.taken);
                if !stale && !all {
                    continue;
                }
                let never = held.taken == 0;
                if stale {
                    held.taken = now.max(1);
                    t.written += 1;
                } else {
                    t.unwatched += 1;
                }
                let changed = self.retake_page(page, never);
                let t = &mut self.at_submit.tally;
                if never {
                    t.first += 1;
                } else if changed > 0 {
                    t.changed[lag] += 1;
                    t.bytes += changed;
                    if !stale {
                        t.missed += 1;
                    }
                }
            }
        }
        self.at_submit.tally.micros += started.elapsed().as_micros() as u64;
    }

    /// `page` from title memory into its arena's page, the dwords that differ
    /// (all of it if `never` taken); the pieces written are told to the write
    /// watch, so the refreshes after this step send them. The bytes changed.
    fn retake_page(&mut self, page: u64, never: bool) -> u64 {
        let Some(held) = self.pages.get(&page) else {
            return 0;
        };
        let (at, copy) = (held.at, held.copy);
        let mut title = [0u8; PIECE];
        let mut changed = 0u64;
        for piece in (0..PAGE as usize).step_by(PIECE) {
            crate::host::copy_mapped(
                title.as_mut_ptr(),
                ((page * PAGE) as usize + piece) as *const u8,
                PIECE,
                false,
            );
            // SAFETY: a page of an arena of ours, under the mutex.
            let ours = unsafe { std::slice::from_raw_parts_mut((at + piece) as *mut u8, PIECE) };
            let n = merge(&title, ours, never);
            if n > 0 {
                crate::watch::wrote(at + piece, PIECE);
                changed += n as u64 * 4;
                // (`VICTORY_MEMORY_LAND_SENT`: up with this submission.)
                super::land_sent::note_landed(
                    &self.copies[copy],
                    at + piece,
                    at + piece + PIECE,
                    n * 4,
                );
            }
        }
        if never {
            let shadow = &self.copies[copy];
            let base = at - shadow.span().0 as usize;
            shadow.resend(base, base + PAGE as usize);
        }
        // (`VICTORY_BVH_LATE`.)
        if super::late::on() {
            self.late.stored(
                super::late::Kind::Other,
                &self.copies[copy],
                at,
                at + PAGE as usize,
            );
        }
        changed
    }

    /// Every five seconds, with the switch on: the line.
    pub(super) fn report_at_submit(&mut self) {
        if !on() {
            return;
        }
        let now = std::time::Instant::now();
        let since = *self.at_submit.tally.from.get_or_insert(now);
        let seconds = now.duration_since(since).as_secs_f64();
        if seconds < EVERY {
            return;
        }
        let t = std::mem::take(&mut self.at_submit.tally);
        self.at_submit.tally.from = Some(now);
        tracing::info!(
            "bvh inputs at submit (VICTORY_BVH_INPUTS_AT_SUBMIT {:?}) in the last {seconds:.1} s: steps recorded {}, run {}; pages named {}; \
             left alone: given back {}, builder-wrote {}, packed (land's) {}, not committed {}; re-taken (written since taken) {}; with changed bytes since last taken \
             {} ({} KB): submitted in the recording's frame {}, one frame later {}, two or more {}; first takes {}; compared though not written {}, \
             of them changed (the watch missed) {}; {:.2} ms",
            mode(),
            t.steps,
            t.ran,
            t.named,
            t.gone,
            t.marked,
            t.packed,
            t.uncommitted,
            t.written,
            t.changed.iter().sum::<u64>(),
            t.bytes >> 10,
            t.changed[0],
            t.changed[1],
            t.changed[2],
            t.first,
            t.unwatched,
            t.missed,
            t.micros as f64 / 1000.0
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_switch_has_two_modes() {
        assert_eq!(parse(None), Mode::Off);
        assert_eq!(parse(Some("0")), Mode::Off);
        assert_eq!(parse(Some("1")), Mode::Watch);
        assert_eq!(parse(Some(" all ")), Mode::All);
    }

    #[test]
    fn pages_go_by_runs() {
        assert!(runs(&[]).is_empty());
        assert_eq!(runs(&[5]), vec![(0, 1)]);
        assert_eq!(runs(&[5, 6, 7, 9, 10, 20]), vec![(0, 3), (3, 5), (5, 6)]);
    }
}
