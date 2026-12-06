//! The pipeline workers' priority while a draw waits for a pipeline.
//!
//! The workers run below normal (lowest by default, `BOGDY_PIPELINE_LOWEST`)
//! so that the title's own threads (loading, recording) are never made to
//! wait for a compile. A draw or dispatch whose pipeline is not made waits
//! for a worker, though, and with the CPU full of the title's threads the
//! worker at lowest got little of it: in one V1.1 session 10 pipelines took
//! 2.5-9.0 s each in the driver (5-20 times a compile that has a core), and a
//! draw waited 0.25-2.7 s for eleven of them, the frames of 1-3 s.
//!
//! While any draw waits ([`waiting_for_pipeline`]) every worker runs at
//! normal priority, and goes back to what it ran at once the last waiting
//! draw is done. The pipelines made are the same ones, so is the picture:
//! only when they are done differs. `BOGDY_COMPILE_BOOST=0` turns it off.
//!
//! The workers' thread handles are kept here (each worker adds its own at
//! its start), so that a waiting draw changes the priority of a worker that
//! is in the middle of a compile too; the priority each was last set to is
//! kept with it, and a change is made under the registry's lock only.

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Mutex, OnceLock};

use windows_sys::Win32::Foundation::{CloseHandle, DUPLICATE_SAME_ACCESS, DuplicateHandle, HANDLE};
use windows_sys::Win32::System::Threading::{
    GetCurrentProcess, GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_BELOW_NORMAL, THREAD_PRIORITY_LOWEST,
    THREAD_PRIORITY_NORMAL,
};

/// Whether waiting draws raise the workers (on unless
/// `BOGDY_COMPILE_BOOST=0`).
pub(super) fn on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var("BOGDY_COMPILE_BOOST").map_or(true, |v| !matches!(v.trim(), "0" | "off")))
}

/// The priority a worker runs at: normal where the title is held at its menu
/// (`raised`) or a draw waits (`boosted`), else lowest, or below normal where
/// `BOGDY_PIPELINE_LOWEST=0`.
pub(super) fn priority(raised: bool, boosted: bool, lowest: bool) -> i32 {
    if raised || boosted {
        THREAD_PRIORITY_NORMAL
    } else if lowest {
        THREAD_PRIORITY_LOWEST
    } else {
        THREAD_PRIORITY_BELOW_NORMAL
    }
}

/// Draws waiting for a pipeline now.
static WAITING: AtomicU32 = AtomicU32::new(0);

/// Whether a draw waits for a pipeline now and boosting is on.
pub(super) fn boosted() -> bool {
    on() && WAITING.load(Ordering::Relaxed) > 0
}

/// While it lives, its thread is a draw waiting for a pipeline: the workers
/// are at normal priority ([`boosted`]).
pub(super) struct Waiting(bool);

/// A draw starts waiting for a pipeline a worker makes; the workers are
/// raised if it is the first.
pub(super) fn waiting_for_pipeline() -> Waiting {
    if !on() {
        return Waiting(false);
    }
    if WAITING.fetch_add(1, Ordering::AcqRel) == 0 {
        super::make::apply_priorities();
    }
    Waiting(true)
}

impl Drop for Waiting {
    fn drop(&mut self) {
        if self.0 && WAITING.fetch_sub(1, Ordering::AcqRel) == 1 {
            super::make::apply_priorities();
        }
    }
}

struct Entry {
    index: usize,
    /// A handle of ours to the worker's thread.
    handle: usize,
    /// The priority it was last set to (`i32::MIN`: none yet).
    set: i32,
}

/// The workers' threads.
pub(super) struct Registry(Mutex<Vec<Entry>>);

/// The pipeline workers of this process.
pub(super) static WORKERS: Registry = Registry::new();

impl Registry {
    pub(super) const fn new() -> Self {
        Registry(Mutex::new(Vec::new()))
    }

    /// Adds the calling thread as worker `index`; false if its handle could
    /// not be made (it keeps whatever priority it sets for itself).
    pub(super) fn add_current(&self, index: usize) -> bool {
        let mut handle: HANDLE = std::ptr::null_mut();
        // SAFETY: plain calls: a real handle of our own for the calling
        // thread (the pseudo handle stands for whichever thread uses it).
        let made = unsafe {
            DuplicateHandle(
                GetCurrentProcess(),
                GetCurrentThread(),
                GetCurrentProcess(),
                &mut handle,
                0,
                0,
                DUPLICATE_SAME_ACCESS,
            )
        };
        if made == 0 || handle.is_null() {
            return false;
        }
        self.0.lock().unwrap_or_else(|e| e.into_inner()).push(Entry { index, handle: handle as usize, set: i32::MIN });
        true
    }

    /// Takes worker `index` out (it is leaving) and closes our handle.
    pub(super) fn remove(&self, index: usize) {
        let mut list = self.0.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(at) = list.iter().position(|e| e.index == index) {
            let entry = list.swap_remove(at);
            // SAFETY: the handle `add_current` made.
            unsafe { CloseHandle(entry.handle as HANDLE) };
        }
    }

    /// Sets every worker not at `want` to it.
    pub(super) fn apply(&self, want: i32) {
        let mut list = self.0.lock().unwrap_or_else(|e| e.into_inner());
        for entry in list.iter_mut().filter(|e| e.set != want) {
            // SAFETY: a plain call on the handle `add_current` made.
            if unsafe { SetThreadPriority(entry.handle as HANDLE, want) } != 0 {
                entry.set = want;
            }
        }
    }

    #[cfg(test)]
    fn priorities(&self) -> Vec<i32> {
        use windows_sys::Win32::System::Threading::GetThreadPriority;
        let list = self.0.lock().unwrap_or_else(|e| e.into_inner());
        // SAFETY: plain calls on handles `add_current` made.
        list.iter().map(|e| unsafe { GetThreadPriority(e.handle as HANDLE) }).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_choose_normal_only_when_raised_or_boosted() {
        assert_eq!(priority(false, false, true), THREAD_PRIORITY_LOWEST);
        assert_eq!(priority(false, false, false), THREAD_PRIORITY_BELOW_NORMAL);
        assert_eq!(priority(true, false, true), THREAD_PRIORITY_NORMAL);
        assert_eq!(priority(false, true, true), THREAD_PRIORITY_NORMAL);
        assert_eq!(priority(true, true, false), THREAD_PRIORITY_NORMAL);
    }

    /// A worker thread in the middle of its (stand-in) compile is raised and
    /// put back from another thread.
    #[test]
    fn should_raise_a_running_thread_and_put_it_back() {
        let registry: &'static Registry = Box::leak(Box::new(Registry::new()));
        let (ready_tx, ready_rx) = std::sync::mpsc::channel();
        let (stop_tx, stop_rx) = std::sync::mpsc::channel::<()>();
        let worker = std::thread::spawn(move || {
            assert!(registry.add_current(7));
            ready_tx.send(()).unwrap();
            stop_rx.recv().unwrap();
            registry.remove(7);
        });
        ready_rx.recv().unwrap();
        registry.apply(THREAD_PRIORITY_LOWEST);
        assert_eq!(registry.priorities(), vec![THREAD_PRIORITY_LOWEST]);
        registry.apply(THREAD_PRIORITY_NORMAL);
        assert_eq!(registry.priorities(), vec![THREAD_PRIORITY_NORMAL]);
        registry.apply(THREAD_PRIORITY_LOWEST);
        assert_eq!(registry.priorities(), vec![THREAD_PRIORITY_LOWEST]);
        stop_tx.send(()).unwrap();
        worker.join().unwrap();
        assert!(registry.priorities().is_empty());
    }
}