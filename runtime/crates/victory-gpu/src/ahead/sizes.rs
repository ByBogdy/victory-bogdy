//! Small buffers of other sizes made ahead (`VICTORY_AHEAD_SIZES=1`, off; independent work).
//!
//! The store of [`super`] holds buffers of 64 KiB alone. A recorded list also makes buffers of
//! its own (the budget of its indirect work, the batches of clamped records), each a committed
//! resource waited for until its memory is there: 28,600 waits of 14.9 s in all in 3.5 minutes
//! of play (2026-12-02, Ryzen 5 3600X + RX 9060 XT), most on the threads that record lists.
//!
//! The sizes asked for often are learned, and a thread keeps a few of each in store. A buffer
//! from here is what the caller would have made itself: new, zeroed, of that very size, used
//! once and never given back.

use std::collections::HashMap;
use std::sync::{Condvar, Mutex, OnceLock};

use windows::Win32::Graphics::Direct3D12::ID3D12Resource;

/// Larger buffers are made when they are asked for.
const LARGEST: u64 = 1 << 20;
/// Asked for this often in vain, a size is kept in store.
const OFTEN: u32 = 16;
/// The most of one size, and the most bytes of one size and of all.
const MOST: usize = 64;
const MOST_BYTES: u64 = 16 << 20;
const MOST_ALL: u64 = 64 << 20;

/// A buffer and, if the CPU maps it, where.
struct Made(ID3D12Resource, usize);

// SAFETY: D3D12 objects are free-threaded; the address is of the buffer's own mapping, which
// lives as long as it does.
unsafe impl Send for Made {}

/// What is kept of one size.
struct Kind<T> {
    missed: u32,
    taken: u64,
    store: Vec<T>,
}

/// All sizes, by whether the CPU maps them and their bytes.
struct Sizes<T>(HashMap<(bool, u64), Kind<T>>);

impl<T> Sizes<T> {
    fn take(&mut self, key: (bool, u64)) -> Option<T> {
        let kind = self.0.entry(key).or_insert_with(|| Kind {
            missed: 0,
            taken: 0,
            store: Vec::new(),
        });
        let got = kind.store.pop();
        match got {
            Some(_) => kind.taken += 1,
            None => kind.missed = kind.missed.saturating_add(1),
        }
        got
    }

    fn held(&self) -> u64 {
        self.0
            .iter()
            .map(|(key, kind)| memory(key.1) * kind.store.len() as u64)
            .sum()
    }

    /// The size to make one more of: the emptiest store of those asked for often.
    fn next(&self) -> Option<(bool, u64)> {
        let held = self.held();
        self.0
            .iter()
            .filter(|((_, size), kind)| {
                kind.missed >= OFTEN
                    && kind.store.len() < most(*size)
                    && held + memory(*size) <= MOST_ALL
            })
            .min_by_key(|(key, kind)| (kind.store.len(), **key))
            .map(|(key, _)| *key)
    }
}

/// What a committed buffer is counted as here: whole blocks of 256 KiB, the step saltdam36/VIctibard
/// cc178ec9 reports for an RX 7800 XT (64 KiB is what the buffer itself needs).
fn memory(size: u64) -> u64 {
    size.max(1).next_multiple_of(1 << 18)
}

fn most(size: u64) -> usize {
    MOST.min((MOST_BYTES / memory(size)) as usize)
}

static SIZES: OnceLock<Mutex<Sizes<Made>>> = OnceLock::new();
static ASKED: Condvar = Condvar::new();

fn on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("VICTORY_AHEAD_SIZES").is_some_and(|v| v == "1"))
}

fn sizes() -> &'static Mutex<Sizes<Made>> {
    SIZES.get_or_init(|| Mutex::new(Sizes(HashMap::new())))
}

fn take(mapped: bool, size: u64) -> Option<Made> {
    if !on() || size == 0 || size > LARGEST {
        return None;
    }
    let (got, start) = {
        let mut all = sizes().lock().unwrap_or_else(|e| e.into_inner());
        let got = all.take((mapped, size));
        (got, all.next().is_some())
    };
    if start {
        static STARTED: std::sync::Once = std::sync::Once::new();
        STARTED.call_once(|| {
            let thread = std::thread::Builder::new().name("victory-sizes".into());
            if thread.spawn(fill).is_err() {
                tracing::warn!("no thread for the small buffers made ahead (VICTORY_AHEAD_SIZES)");
            }
        });
        ASKED.notify_one();
    }
    got
}

/// A buffer the CPU maps of exactly `size` bytes, if one is in store.
pub(crate) fn shared(size: u64) -> Option<(ID3D12Resource, *mut u8)> {
    take(true, size).map(|m| (m.0, m.1 as *mut u8))
}

/// A buffer in the card's memory of exactly `size` bytes, if one is in store.
pub(crate) fn card(size: u64) -> Option<ID3D12Resource> {
    take(false, size).map(|m| m.0)
}

fn fill() {
    let Some(host) = crate::host::host() else {
        return;
    };
    let mut made = 0u64;
    loop {
        let (mapped, size) = {
            let mut all = sizes().lock().unwrap_or_else(|e| e.into_inner());
            loop {
                if let Some(key) = all.next() {
                    break key;
                }
                all = ASKED.wait(all).unwrap_or_else(|e| e.into_inner());
            }
        };
        // As in `super`: a store on the card must not take what textures need.
        let room = mapped
            || host
                .video_memory()
                .is_none_or(|[budget, used, ..]| used + size <= budget / 100 * 90);
        let one = if !room {
            None
        } else if mapped {
            host.shared_buffer_now(size)
                .map(|(b, data)| Made(b, data as usize))
        } else {
            host.uav_buffer_now(size).map(|b| Made(b, 0))
        };
        let Some(one) = one else {
            std::thread::sleep(std::time::Duration::from_millis(200));
            continue;
        };
        let mut all = sizes().lock().unwrap_or_else(|e| e.into_inner());
        if let Some(kind) = all.0.get_mut(&(mapped, size)) {
            kind.store.push(one);
        }
        made += 1;
        if made == 1 || made.is_multiple_of(2000) {
            let mut often: Vec<_> = all.0.iter().filter(|(_, k)| k.missed >= OFTEN).collect();
            often.sort_by_key(|(_, k)| std::cmp::Reverse(k.taken + u64::from(k.missed)));
            let text: Vec<String> = often
                .iter()
                .take(8)
                .map(|((mapped, size), k)| {
                    let side = if *mapped { "mapped" } else { "card" };
                    format!(
                        "{size:#x} {side}: {} from the store, {} not",
                        k.taken, k.missed
                    )
                })
                .collect();
            tracing::info!(
                "small buffers made ahead (VICTORY_AHEAD_SIZES=1), {made} since the start: {}",
                text.join("; ")
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_keep_a_size_when_it_is_asked_for_often() {
        let mut all: Sizes<u8> = Sizes(HashMap::new());
        for _ in 1..OFTEN {
            assert!(all.take((true, 256)).is_none());
        }
        assert_eq!(all.next(), None);
        assert!(all.take((true, 256)).is_none());
        assert_eq!(all.next(), Some((true, 256)));
        // Not the same size on the other side.
        assert!(all.take((false, 256)).is_none());
        all.0.get_mut(&(true, 256)).unwrap().store.push(7);
        assert_eq!(all.take((true, 256)), Some(7));
    }

    #[test]
    fn should_stop_at_the_bounds_when_a_store_is_full() {
        assert_eq!((most(256), most(1 << 20)), (64, 16));
        let mut all: Sizes<u8> = Sizes(HashMap::new());
        for size in [1u64 << 20, 1 << 19, 1 << 18, 1 << 17, 256, 512] {
            for side in [true, false] {
                (0..OFTEN).for_each(|_| assert!(all.take((side, size)).is_none()));
            }
        }
        while let Some(key) = all.next() {
            all.0.get_mut(&key).unwrap().store.push(0);
        }
        let held = all.held();
        assert!(held <= MOST_ALL && held > MOST_ALL / 2, "{held}");
        assert!(all.0.iter().all(|(k, v)| v.store.len() <= most(k.1)));
    }
}
