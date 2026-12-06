//! Lock-wait counters (v1.0.2 fork2 U5 prelude). Off by default.
//!
//! `BOGDY_LOCK_STATS=1`: the sites below count their calls, the calls that
//! found the lock taken (`try_lock` failed), the time those waited and the
//! longest wait, and the layer logs the figures of the last interval about
//! every five seconds ("lock waits"). With it off, a site costs one load of a
//! cached flag more than a plain `lock()`. Hold times are not measured.
//!
//! The idea of measuring first, and of the sites, is from VIctoryART's
//! `VICTORY_LOCK_STATS` (Arthiyart/VIctoryART, commit f0916ba3, GPL-3.0; as
//! read in logs/v102-fork-threads.md): its code was not read, this is our own.
//! `Site::Views` is for `descriptor.rs` (`VIEWS`), which another worktree owns:
//! wire it when that lands (`crate::lockwait::lock(Site::Views, &VIEWS)`).

use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::{Mutex, MutexGuard, OnceLock, RwLock, RwLockReadGuard, RwLockWriteGuard, TryLockError};
use std::time::Instant;

/// What a counted lock is.
#[derive(Clone, Copy, Debug)]
#[repr(usize)]
pub(crate) enum Site {
    /// `descriptor.rs` `VIEWS` (not wired here: that file is another worktree's).
    #[allow(dead_code)]
    Views,
    /// `bufobj.rs` `OBJECTS`, read side.
    ObjectsRead,
    /// `bufobj.rs` `OBJECTS`, write side.
    ObjectsWrite,
    /// `shadow.rs` `LOOSE`.
    Loose,
    /// `texevents.rs` `QUEUE`.
    TexQueue,
}

const NAMES: [&str; 5] = ["views", "objects-read", "objects-write", "loose", "texture-queue"];

struct Counts {
    calls: AtomicU64,
    waits: AtomicU64,
    wait_ns: AtomicU64,
    max_ns: AtomicU64,
}

impl Counts {
    const fn new() -> Self {
        Self { calls: AtomicU64::new(0), waits: AtomicU64::new(0), wait_ns: AtomicU64::new(0), max_ns: AtomicU64::new(0) }
    }
}

static COUNTS: [Counts; NAMES.len()] = [const { Counts::new() }; NAMES.len()];
/// Milliseconds since the first call at which the next report is due.
static NEXT_REPORT_MS: AtomicU64 = AtomicU64::new(0);
const INTERVAL_MS: u64 = 5_000;

fn on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var("BOGDY_LOCK_STATS").is_ok_and(|v| v.trim() == "1"))
}

fn clock_ms() -> u64 {
    static START: OnceLock<Instant> = OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_millis() as u64
}

fn call(site: Site) {
    let calls = COUNTS[site as usize].calls.fetch_add(1, Relaxed);
    if calls.is_multiple_of(4096) {
        maybe_report();
    }
}

fn waited(site: Site, since: Instant) {
    let ns = since.elapsed().as_nanos() as u64;
    let c = &COUNTS[site as usize];
    c.waits.fetch_add(1, Relaxed);
    c.wait_ns.fetch_add(ns, Relaxed);
    c.max_ns.fetch_max(ns, Relaxed);
    maybe_report();
}

/// Logs and resets the counters if the interval is over (one thread does).
fn maybe_report() {
    let now = clock_ms();
    let due = NEXT_REPORT_MS.load(Relaxed);
    if now < due || NEXT_REPORT_MS.compare_exchange(due, now + INTERVAL_MS, Relaxed, Relaxed).is_err() {
        return;
    }
    for (name, c) in NAMES.iter().zip(COUNTS.iter()) {
        let calls = c.calls.swap(0, Relaxed);
        let waits = c.waits.swap(0, Relaxed);
        let wait_ns = c.wait_ns.swap(0, Relaxed);
        let max_ns = c.max_ns.swap(0, Relaxed);
        if calls == 0 {
            continue;
        }
        tracing::info!(
            lock = *name,
            calls,
            waits,
            wait_ms = wait_ns as f64 / 1.0e6,
            max_us = max_ns / 1_000,
            "lock waits, last interval (BOGDY_LOCK_STATS=1)"
        );
    }
}

/// `m` locked (a poisoned lock is taken as it is), counted if
/// `BOGDY_LOCK_STATS=1`.
pub(crate) fn lock<T>(site: Site, m: &Mutex<T>) -> MutexGuard<'_, T> {
    if !on() {
        return m.lock().unwrap_or_else(|e| e.into_inner());
    }
    call(site);
    match m.try_lock() {
        Ok(g) => g,
        Err(TryLockError::Poisoned(e)) => e.into_inner(),
        Err(TryLockError::WouldBlock) => {
            let since = Instant::now();
            let g = m.lock().unwrap_or_else(|e| e.into_inner());
            waited(site, since);
            g
        }
    }
}

/// [`lock`] for the read side of a `RwLock`.
pub(crate) fn read<T>(site: Site, m: &RwLock<T>) -> RwLockReadGuard<'_, T> {
    if !on() {
        return m.read().unwrap_or_else(|e| e.into_inner());
    }
    call(site);
    match m.try_read() {
        Ok(g) => g,
        Err(TryLockError::Poisoned(e)) => e.into_inner(),
        Err(TryLockError::WouldBlock) => {
            let since = Instant::now();
            let g = m.read().unwrap_or_else(|e| e.into_inner());
            waited(site, since);
            g
        }
    }
}

/// [`lock`] for the write side of a `RwLock`.
pub(crate) fn write<T>(site: Site, m: &RwLock<T>) -> RwLockWriteGuard<'_, T> {
    if !on() {
        return m.write().unwrap_or_else(|e| e.into_inner());
    }
    call(site);
    match m.try_write() {
        Ok(g) => g,
        Err(TryLockError::Poisoned(e)) => e.into_inner(),
        Err(TryLockError::WouldBlock) => {
            let since = Instant::now();
            let g = m.write().unwrap_or_else(|e| e.into_inner());
            waited(site, since);
            g
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_lock_and_unlock_when_stats_are_off() {
        let m = Mutex::new(5u32);
        *lock(Site::Loose, &m) += 1;
        assert_eq!(*lock(Site::Loose, &m), 6);
        let r = RwLock::new(1u32);
        *write(Site::ObjectsWrite, &r) += 1;
        assert_eq!(*read(Site::ObjectsRead, &r), 2);
    }

    #[test]
    fn should_name_every_site_when_listed() {
        assert_eq!(NAMES[Site::TexQueue as usize], "texture-queue");
        assert_eq!(NAMES[Site::Views as usize], "views");
    }
}
