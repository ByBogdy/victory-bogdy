// SPDX-License-Identifier: GPL-3.0-or-later
//! How much room the port's folders take, and what of it the launcher may delete.
//!
//! Only what can be tied to a version for certain is ever deleted: a version's own
//! folder under `launcher\versions`, the launcher's "prepared" marks of programs that
//! are no longer installed, unfinished downloads and old log files. The shader and
//! pipeline caches are shared by every version and keyed by the translator, the
//! driver and the program's path, none of which the launcher can work out from a
//! file's name; so they are measured and shown, and never deleted here. Saved games
//! and the settings file are never touched.

use serde::Serialize;
use std::path::{Component, Path};

/// One folder's size. `rule` says what the clean-up does with it: "shared" (kept: it cannot
/// be told which version a file is for), "list" (the items of the list below, each by choice)
/// or "never" (saved games and their copies).
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Part {
    pub id: &'static str,
    pub bytes: u64,
    pub files: u64,
    pub rule: &'static str,
}

/// Bytes and files under `path`; links and junctions are counted as they are, not followed.
pub fn measure(path: &Path) -> (u64, u64) {
    let mut total = (0, 0);
    let mut todo = vec![path.to_path_buf()];
    while let Some(dir) = todo.pop() {
        for e in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
            let Ok(kind) = e.file_type() else { continue };
            if kind.is_dir() && !kind.is_symlink() {
                todo.push(e.path());
            } else {
                total.0 += e.metadata().map_or(0, |m| m.len());
                total.1 += 1;
            }
        }
    }
    total
}

/// The cache folder of the versions that make their pipelines in the game (beta.23 on), under
/// `private`: `bogdy-cache`; the engine's earlier name (`larp-cache`) when only that one exists
/// (the start and prepare scripts rename it in place the next time they run).
pub fn engine_cache_in(private: &Path) -> std::path::PathBuf {
    let current = private.join("bogdy-cache");
    let earlier = private.join("larp-cache");
    if !current.is_dir() && earlier.is_dir() {
        earlier
    } else {
        current
    }
}

/// The folders of `%LOCALAPPDATA%\VIctoryBogdy` (`private`) the player may want to know the size
/// of. Blocking, and slow with hundreds of thousands of shader files: call it off the UI thread.
pub fn parts(private: &Path) -> Vec<Part> {
    let cache = private.join("amd-preload-v1").join("cache");
    [
        ("shaders", cache.join("shaders"), "shared"),
        ("pipelines", cache.join("pipelines"), "shared"),
        ("images", cache.join("images"), "shared"),
        // The shaders and pipelines of the versions that make them in the game (beta.23 on).
        ("engine", engine_cache_in(private), "shared"),
        ("logs", private.join("amd-preload-v1").join("logs"), "list"),
        ("versions", private.join("launcher").join("versions"), "list"),
        ("saves", private.join("data"), "never"),
        ("copies", private.join("launcher").join("saves"), "never"),
    ]
    .into_iter()
    .map(|(id, path, rule)| {
        let (bytes, files) = measure(&path);
        Part { id, bytes, files, rule }
    })
    .collect()
}

/// Whether the clean-up may delete `target`: only an entry directly inside
/// `launcher\versions` (a version's folder or an unfinished download) or directly inside
/// `amd-preload-v1\logs` (a log file). Anything else under `private` is refused, whatever
/// asked for it: the caches, `data` (saved games), the launcher's copies of them, the settings.
pub fn may_delete(target: &Path, private: &Path) -> bool {
    let Ok(rest) = target.strip_prefix(private) else { return false };
    let names: Option<Vec<&std::ffi::OsStr>> = rest
        .components()
        .map(|c| match c {
            Component::Normal(n) => Some(n),
            _ => None,
        })
        .collect();
    let is = |name: &std::ffi::OsStr, what: &str| name.eq_ignore_ascii_case(what);
    matches!(names.as_deref(), Some([a, b, _]) if (is(a, "launcher") && is(b, "versions")) || (is(a, "amd-preload-v1") && is(b, "logs")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("victory-launcher-size-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn should_refuse_everything_but_versions_and_log_files_when_asked_to_delete() {
        let private = Path::new(r"D:\port\VIctoryBogdy");
        for ok in [r"launcher\versions\v0.2.0-beta.20", r"launcher\versions\v0.2.0-beta.21.zip.part", r"amd-preload-v1\logs\20261001-runtime.log"] {
            assert!(may_delete(&private.join(ok), private), "{ok}");
        }
        for no in [
            r"data\7952987A\saves",
            r"data\7952987A\saves\slot",
            r"data",
            r"launcher\saves\copy-1",
            r"launcher\versions",
            r"launcher\versions\v0.2.0-beta.20\victory-amd.exe",
            r"launcher\config.json",
            r"amd-settings.txt",
            r"amd-preload-v1\cache\shaders\ab",
            r"amd-preload-v1\cache\pipelines\warm-done.txt",
            r"amd-preload-v1\cache",
            r"amd-preload-v1\logs",
            r"launcher\versions\..\saves",
            r"amd-preload-v1\logs\..\cache",
            "",
        ] {
            assert!(!may_delete(&private.join(no), private), "{no}");
        }
        // Not under the port's folder at all.
        assert!(!may_delete(Path::new(r"C:\Windows\launcher\versions\x"), private));
    }

    #[test]
    fn should_measure_every_folder_and_mark_the_caches_as_kept() {
        let private = scratch("parts");
        let put = |rel: &str, bytes: usize| {
            let p = private.join(rel);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, vec![0u8; bytes]).unwrap();
        };
        put(r"amd-preload-v1\cache\shaders\ab\cdef", 100);
        put(r"amd-preload-v1\cache\shaders\cd\0123", 50);
        put(r"amd-preload-v1\cache\pipelines\warm-done.txt", 7);
        put(r"amd-preload-v1\logs\a-runtime.log", 3);
        put(r"launcher\versions\v0.2.0-beta.20\victory-amd.exe", 11);
        put(r"data\7952987A\saves\slot\file", 5);
        put(r"larp-cache\pipelines\created-pipelines.bin", 13);
        let list = parts(&private);
        let of = |id: &str| list.iter().find(|p| p.id == id).cloned().expect("the part");
        assert_eq!((of("shaders").bytes, of("shaders").files, of("shaders").rule), (150, 2, "shared"));
        assert_eq!((of("pipelines").bytes, of("pipelines").rule), (7, "shared"));
        assert_eq!((of("images").bytes, of("images").files, of("images").rule), (0, 0, "shared"));
        assert_eq!((of("logs").bytes, of("versions").bytes), (3, 11));
        assert_eq!((of("saves").bytes, of("saves").rule, of("copies").rule), (5, "never", "never"));
        // Only the cache of the engine's earlier name: that one is measured.
        assert_eq!((of("engine").bytes, of("engine").rule), (13, "shared"));
        // Once renamed (or made new) under its current name, that one.
        put(r"bogdy-cache\pipelines\created-pipelines.bin", 21);
        assert_eq!(parts(&private).iter().find(|p| p.id == "engine").map(|p| p.bytes), Some(21));
        let _ = std::fs::remove_dir_all(private);
    }

    #[test]
    fn should_pick_the_current_engine_cache_and_fall_back_to_the_earlier_name_only_when_it_is_alone() {
        let private = scratch("engine");
        // Neither yet: the current name (where the scripts make it).
        assert_eq!(engine_cache_in(&private), private.join("bogdy-cache"));
        std::fs::create_dir_all(private.join("larp-cache")).unwrap();
        assert_eq!(engine_cache_in(&private), private.join("larp-cache"));
        std::fs::create_dir_all(private.join("bogdy-cache")).unwrap();
        assert_eq!(engine_cache_in(&private), private.join("bogdy-cache"));
        let _ = std::fs::remove_dir_all(private);
    }
}
