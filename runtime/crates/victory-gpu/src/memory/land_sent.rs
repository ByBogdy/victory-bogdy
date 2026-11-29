//! `VICTORY_MEMORY_LAND_SENT=1` (off by default): what [`Memory::land`],
//! [`Memory::place`], [`Memory::gone`] at a submission and the re-takes of
//! `VICTORY_BVH_INPUTS_AT_SUBMIT` ([`super::at_submit`]) store at a
//! submission reaches that submission's sends. Ported from
//! another private NVIDIA build (a switch of the same name; also in
//! Kemerd/VIctory-NVIDIA-RT), extended to the re-takes, which neither has.
//!
//! Where the bytes are: title memory -> the arena (our memory, the copy's
//! "title memory") -> the copy's CPU side -> the submission's send memory
//! -> the card. With `VICTORY_JOIN_PARTS` above 1 (every test run) or
//! `VICTORY_REFRESH_FRONT=1` the submission refreshes every copy in front of
//! its steps (`refresh_front` in `crate::host`), and a later refresh of the
//! same span in that submission is dropped (`Batch::add`). `land` runs as a
//! step, after that refresh: what it stores into an arena (a packed
//! structure streamed in between recording and submission, a directory
//! entry of a page placed then) is in the arena, not in the CPU side the
//! sends are taken from, so the submission sends the old bytes and the right
//! ones follow with the next refresh, after the builder's dispatch read the
//! old ones (and over what it made of them). With the switch the pages
//! stored at a submission are noted here ([`landed`]) and the submission
//! refreshes them once more after its steps and before its sends, as it did
//! before refreshes ran in front. No hop is added: the refresh the next
//! submission would have done moves into this one. If "stored at
//! submissions" on the line stays 0 over a streaming run, the case does not
//! happen.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

use super::*;

pub(super) fn land_sent() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| {
        let on = std::env::var_os("VICTORY_MEMORY_LAND_SENT").is_some_and(|v| v == "1");
        if on {
            tracing::info!(
                "VICTORY_MEMORY_LAND_SENT=1: what a submission's steps store into arenas and the directory goes up with that submission"
            );
        }
        on
    })
}

/// With [`land_sent`]: the copies and whole pages of them stored at
/// submissions, for the submission to refresh after its steps. Apart from
/// the mutex: the submitting thread drains it without taking that.
static LANDED: Mutex<Vec<(Arc<Shadow>, usize, usize)>> = Mutex::new(Vec::new());
static LANDED_ANY: AtomicBool = AtomicBool::new(false);
/// Since the last report: bytes stored at submissions by `land`, `place`,
/// `gone` and the re-takes, and bytes the submissions then read into the CPU
/// side for them (pages read, not bytes that differed).
static LANDED_BYTES: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];

/// `[from, to)` rounded out to whole pages and cut to the copy's span
/// `[first, first + len)`: a page refreshed whole is noted as taken, one
/// refreshed in part is read again by the next refresh.
fn whole_pages(from: usize, to: usize, first: usize, len: usize) -> Option<(usize, usize)> {
    let page = PAGE as usize;
    let (a, b) = (
        (from / page * page).max(first),
        to.div_ceil(page).saturating_mul(page).min(first + len),
    );
    (from < to && a < b).then_some((a, b))
}

/// Runs by copy (`key`), those of one copy that overlap or touch as one.
fn joined<T: Clone>(mut runs: Vec<(usize, T, usize, usize)>) -> Vec<(T, usize, usize)> {
    runs.sort_by_key(|r| (r.0, r.2));
    let mut out: Vec<(usize, T, usize, usize)> = Vec::with_capacity(runs.len());
    for run in runs {
        match out.last_mut() {
            Some(last) if last.0 == run.0 && run.2 <= last.3 => last.3 = last.3.max(run.3),
            _ => out.push(run),
        }
    }
    out.into_iter().map(|(_, t, a, b)| (t, a, b)).collect()
}

/// Notes title addresses `[from, to)` of `copy` as stored at a submission
/// ([`land_sent`]); `bytes` count as stored.
pub(super) fn note_landed(copy: &Arc<Shadow>, from: usize, to: usize, bytes: usize) {
    if !land_sent() {
        return;
    }
    LANDED_BYTES[0].fetch_add(bytes as u64, Relaxed);
    let (first, len) = copy.span();
    let Some((a, b)) = whole_pages(from, to, first as usize, len as usize) else {
        return;
    };
    LANDED
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .push((copy.clone(), a, b));
    LANDED_ANY.store(true, std::sync::atomic::Ordering::Release);
}

/// Whether the CPU side of `copy` lacks what its memory holds at title
/// addresses `[from, to)`: a list thread's `bring` may have stored them
/// after the refresh in front of the steps, and then a take of the same
/// bytes changes nothing while the CPU side still holds the old ones.
pub(super) fn side_differs(copy: &Shadow, from: usize, to: usize) -> bool {
    let side = copy.card_data();
    let base = copy.span().0 as usize;
    side.is_null()
        || from < base
        // SAFETY: `[from, to)` lies in the copy's memory (an arena page or
        // directory entry of ours) and the CPU side holds the same offsets;
        // nothing refreshes this copy while the submission is landing.
        || unsafe {
            std::slice::from_raw_parts(from as *const u8, to - from)
                != std::slice::from_raw_parts(side.add(from - base), to - from)
        }
}

/// On the submitting thread, after a submission's steps: the pages of
/// copies stored at it ([`land_sent`]), whole pages, joined by copy. Empty
/// without the switch; takes no lock while nothing was noted.
pub(crate) fn landed() -> Vec<(Arc<Shadow>, usize, usize)> {
    if !land_sent() || !LANDED_ANY.swap(false, std::sync::atomic::Ordering::Acquire) {
        return Vec::new();
    }
    let noted = std::mem::take(&mut *LANDED.lock().unwrap_or_else(|e| e.into_inner()));
    joined(
        noted
            .into_iter()
            .map(|(copy, a, b)| (Arc::as_ptr(&copy) as usize, copy, a, b))
            .collect(),
    )
}

/// The bytes a submission read into a CPU side for [`landed`]'s pages.
pub(crate) fn landed_read(bytes: usize) {
    LANDED_BYTES[1].fetch_add(bytes as u64, Relaxed);
}

/// The report line's text over `frames` frames (with the switch), and the
/// counts set back.
pub(super) fn report_line(frames: f64) -> Option<String> {
    if !land_sent() {
        return None;
    }
    let [stored, read] = [0, 1].map(|i| LANDED_BYTES[i].swap(0, Relaxed) as f64 / 1e6 / frames);
    Some(format!(
        "title memory by address, per frame (VICTORY_MEMORY_LAND_SENT=1): {stored:.2} MB stored at submissions by \
         landing, {read:.2} MB of stale pages read into the CPU side behind it for the same submission's sends"
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_landing_is_refreshed_by_whole_pages_of_its_copy() {
        let page = PAGE as usize;
        // Inside one page; across two; cut to the copy's span.
        assert_eq!(
            whole_pages(page + 8, page + 16, 0, 4 * page),
            Some((page, 2 * page))
        );
        assert_eq!(
            whole_pages(page - 4, page + 4, 0, 4 * page),
            Some((0, 2 * page))
        );
        assert_eq!(whole_pages(10, 20, 8, 100), Some((8, 108)));
        // Nothing stored, or outside the copy.
        assert_eq!(whole_pages(16, 16, 0, page), None);
        assert_eq!(whole_pages(2 * page, 2 * page + 4, 0, page), None);
    }

    #[test]
    fn runs_of_one_copy_that_touch_go_as_one() {
        let runs = vec![
            (2, 'b', 0, 4),
            (1, 'a', 8, 12),
            (1, 'a', 0, 4),
            (1, 'a', 4, 6),
            (2, 'b', 10, 12),
        ];
        assert_eq!(
            joined(runs),
            vec![('a', 0, 6), ('a', 8, 12), ('b', 0, 4), ('b', 10, 12)]
        );
    }
}
