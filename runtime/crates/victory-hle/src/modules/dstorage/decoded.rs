//! A bounded cache of decoded DirectStorage requests
//! (`VICTORY_DSTORAGE_DECODED_CACHE=1`; off by default).
//!
//! While the camera turns, the title asks for the same pieces of its packages
//! again and again (the same file, offset, sizes and codec every second or
//! two), and every time a worker reads them and inflates or unpacks them
//! anew. Here a request's decoded bytes are kept, from the second time it is
//! seen, and a later request with the same key gets a copy of them instead.
//! The key is everything the result depends on: the file (by its path, the
//! packages are read only), the offset, the source, intermediate and
//! destination sizes and the codec bits of the options. Requests from title
//! memory are never kept (their bytes can change under the same address).
//!
//! Size: 1536 MB at first; when full, 256 MB more while the system has at
//! least 6 GiB of commit left, up to 4096 MB; past that the least recently
//! used entries go. Every 5 s a line gives hits, misses and bytes.
//!
//! Our own code. The idea (keep decoded pieces, start 1.5 GB, grow to 4 GB
//! while commit is free) was read in VIctory-lap `133b952` and `b18124a`.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::{Arc, Mutex, OnceLock};

const MB: u64 = 1 << 20;
/// What the cache holds at first, the step it grows by, and its most.
const START: u64 = 1536 * MB;
const STEP: u64 = 256 * MB;
const MOST: u64 = 4096 * MB;
/// Commit the system must have left for the cache to grow.
const COMMIT_FLOOR: u64 = 6 << 30;
/// Larger results are not kept (one would push out hundreds of others).
const LARGEST: usize = 64 << 20;
/// Keys seen once, before they are forgotten (a generation is dropped whole).
const SEEN_MOST: usize = 1 << 18;

/// What a decoded result depends on.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(super) struct Key {
    pub file: u64,
    pub offset: u64,
    pub source_size: u32,
    pub intermediate_size: u32,
    pub destination_size: u32,
    pub codec: u64,
}

struct Entry {
    bytes: Arc<[u8]>,
    used: u64,
}

#[derive(Default)]
struct Counts {
    hits: u64,
    misses: u64,
    hit_bytes: u64,
    kept_bytes: u64,
    dropped_bytes: u64,
}

struct Inner {
    entries: HashMap<Key, Entry>,
    /// Entries by when they were last used (oldest first).
    by_use: BTreeMap<u64, Key>,
    tick: u64,
    held: u64,
    budget: u64,
    /// Keys seen once: kept the second time.
    seen: HashSet<Key>,
    counts: Counts,
    since: Option<std::time::Instant>,
    last_grow_look: Option<std::time::Instant>,
}

pub(super) struct Cache {
    inner: Mutex<Inner>,
    /// What tells the system's free commit (a test gives its own).
    commit_left: fn() -> u64,
}

impl Cache {
    pub(super) fn new(budget: u64, commit_left: fn() -> u64) -> Cache {
        Cache {
            inner: Mutex::new(Inner {
                entries: HashMap::new(),
                by_use: BTreeMap::new(),
                tick: 0,
                held: 0,
                budget,
                seen: HashSet::new(),
                counts: Counts::default(),
                since: None,
                last_grow_look: None,
            }),
            commit_left,
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The decoded bytes of `key`, if kept (and a miss counted if not).
    /// Returns whether a miss should keep its result ([`Cache::keep`]).
    pub(super) fn get(&self, key: &Key) -> Result<Arc<[u8]>, bool> {
        let mut inner = self.lock();
        inner.tick += 1;
        let tick = inner.tick;
        let found = inner.entries.get_mut(key).map(|e| {
            let old = std::mem::replace(&mut e.used, tick);
            (old, e.bytes.clone())
        });
        let result = match found {
            Some((old, bytes)) => {
                inner.by_use.remove(&old);
                inner.by_use.insert(tick, *key);
                inner.counts.hits += 1;
                inner.counts.hit_bytes += bytes.len() as u64;
                Ok(bytes)
            }
            None => {
                inner.counts.misses += 1;
                if inner.seen.len() >= SEEN_MOST {
                    inner.seen.clear();
                }
                // Seen before: keep it this time.
                Err(!inner.seen.insert(*key))
            }
        };
        inner.report();
        result
    }

    /// Keeps `bytes` as `key`'s result, making room as said above.
    #[cfg(test)]
    pub(super) fn keep(&self, key: Key, bytes: &[u8]) {
        self.keep_shared(key, Arc::from(bytes));
    }

    /// As [`Cache::keep`], with the bytes already shared.
    pub(super) fn keep_shared(&self, key: Key, bytes: Arc<[u8]>) {
        let size = bytes.len() as u64;
        if bytes.len() > LARGEST {
            return;
        }
        let mut inner = self.lock();
        if inner.entries.contains_key(&key) {
            return;
        }
        if inner.held + size > inner.budget && inner.budget < MOST {
            // Looked at most every 2 s: GlobalMemoryStatusEx is not free.
            let look = inner
                .last_grow_look
                .is_none_or(|t| t.elapsed() >= std::time::Duration::from_secs(2));
            if look {
                inner.last_grow_look = Some(std::time::Instant::now());
                if (self.commit_left)() >= COMMIT_FLOOR {
                    inner.budget = (inner.budget + STEP).min(MOST);
                    tracing::info!(
                        mb = inner.budget / MB,
                        "dstorage: decoded cache grows (VICTORY_DSTORAGE_DECODED_CACHE)"
                    );
                }
            }
        }
        while inner.held + size > inner.budget {
            let Some((_, oldest)) = inner.by_use.pop_first() else {
                break;
            };
            if let Some(gone) = inner.entries.remove(&oldest) {
                inner.held -= gone.bytes.len() as u64;
                inner.counts.dropped_bytes += gone.bytes.len() as u64;
            }
        }
        if inner.held + size > inner.budget {
            return;
        }
        inner.tick += 1;
        let tick = inner.tick;
        inner.by_use.insert(tick, key);
        inner.entries.insert(key, Entry { bytes, used: tick });
        inner.held += size;
        inner.counts.kept_bytes += size;
        inner.seen.remove(&key);
    }

    #[cfg(test)]
    pub(super) fn held(&self) -> (u64, u64, usize) {
        let inner = self.lock();
        (inner.held, inner.budget, inner.entries.len())
    }
}

impl Inner {
    /// Every 5 s, what the cache did.
    fn report(&mut self) {
        let since = *self.since.get_or_insert_with(std::time::Instant::now);
        let elapsed = since.elapsed();
        if elapsed.as_secs() < 5 {
            return;
        }
        let c = std::mem::take(&mut self.counts);
        let asked = (c.hits + c.misses).max(1);
        tracing::info!(
            hits = c.hits,
            misses = c.misses,
            hit_rate = format_args!("{:.1}%", c.hits as f64 * 100.0 / asked as f64),
            hit_mb = c.hit_bytes / MB,
            kept_mb = c.kept_bytes / MB,
            dropped_mb = c.dropped_bytes / MB,
            held_mb = self.held / MB,
            budget_mb = self.budget / MB,
            entries = self.entries.len(),
            "dstorage: decoded cache, last {:.1} s",
            elapsed.as_secs_f64()
        );
        self.since = None;
    }
}

/// The system's commit left, in bytes.
#[cfg(windows)]
fn system_commit_left() -> u64 {
    use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    // SAFETY: a zeroed MEMORYSTATUSEX with its size set, as the call wants.
    let mut m: MEMORYSTATUSEX = unsafe { std::mem::zeroed() };
    m.dwLength = size_of::<MEMORYSTATUSEX>() as u32;
    // SAFETY: as above.
    if unsafe { GlobalMemoryStatusEx(&mut m) } == 0 {
        return 0;
    }
    m.ullAvailPageFile
}

#[cfg(not(windows))]
fn system_commit_left() -> u64 {
    0
}

/// The process's cache, if `VICTORY_DSTORAGE_DECODED_CACHE=1`.
pub(super) fn global() -> Option<&'static Cache> {
    static CACHE: OnceLock<Option<Cache>> = OnceLock::new();
    CACHE
        .get_or_init(|| {
            let on = std::env::var_os("VICTORY_DSTORAGE_DECODED_CACHE").is_some_and(|v| v == "1");
            if on {
                tracing::info!(
                    start_mb = START / MB,
                    most_mb = MOST / MB,
                    "dstorage: decoded cache on (VICTORY_DSTORAGE_DECODED_CACHE)"
                );
            }
            on.then(|| Cache::new(START, system_commit_left))
        })
        .as_ref()
}

/// A number for each file path the title opens (the same path, the same
/// number, also when opened again), for [`Key::file`].
pub(super) fn file_number(path: &str) -> u64 {
    static NUMBERS: Mutex<Option<HashMap<String, u64>>> = Mutex::new(None);
    let mut numbers = NUMBERS.lock().unwrap_or_else(|e| e.into_inner());
    let numbers = numbers.get_or_insert_with(HashMap::new);
    let next = numbers.len() as u64 + 1;
    *numbers
        .entry(path.replace('/', "\\").to_lowercase())
        .or_insert(next)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(file: u64, offset: u64) -> Key {
        Key {
            file,
            offset,
            source_size: 10,
            intermediate_size: 0,
            destination_size: 100,
            codec: 1,
        }
    }

    fn plenty() -> u64 {
        u64::MAX
    }

    fn none() -> u64 {
        0
    }

    #[test]
    fn should_keep_a_result_from_its_second_request() {
        let cache = Cache::new(MB, none);
        let k = key(1, 0);
        assert_eq!(cache.get(&k), Err(false), "first time: not kept");
        assert_eq!(cache.get(&k), Err(true), "second time: kept");
        cache.keep(k, &[7; 100]);
        assert_eq!(&*cache.get(&k).unwrap(), &[7u8; 100][..]);
        assert!(
            cache.get(&key(2, 0)).is_err(),
            "another file is another key"
        );
    }

    #[test]
    fn should_drop_the_least_recently_used_when_full() {
        let cache = Cache::new(300, none);
        for i in 0..3 {
            cache.keep(key(1, i), &[i as u8; 100]);
        }
        assert!(cache.get(&key(1, 0)).is_ok()); // now the newest
        cache.keep(key(1, 3), &[3; 100]);
        assert!(
            cache.get(&key(1, 1)).is_err(),
            "the least recently used went"
        );
        assert!(cache.get(&key(1, 0)).is_ok());
        assert!(cache.get(&key(1, 2)).is_ok());
        assert!(cache.get(&key(1, 3)).is_ok());
        assert_eq!(cache.held(), (300, 300, 3));
    }

    #[test]
    fn should_grow_by_a_step_only_while_commit_is_left() {
        let cache = Cache::new(150, plenty);
        cache.keep(key(1, 0), &[0; 100]);
        cache.keep(key(1, 1), &[1; 100]);
        assert_eq!(cache.held(), (200, 150 + STEP, 2));
        let tight = Cache::new(150, none);
        tight.keep(key(1, 0), &[0; 100]);
        tight.keep(key(1, 1), &[1; 100]);
        assert_eq!(tight.held(), (100, 150, 1), "no commit left: no growth");
    }

    #[test]
    fn should_give_one_number_per_path_whatever_its_case_or_slashes() {
        let a = file_number("D:/Game/Data/Pack0.rpf");
        assert_eq!(a, file_number("d:\\game\\data\\pack0.rpf"));
        assert_ne!(a, file_number("D:/Game/Data/Pack1.rpf"));
    }
}
