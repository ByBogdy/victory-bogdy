// SPDX-License-Identifier: GPL-3.0-or-later
//! What the player has prepared so far, for the Play page: read from the newest
//! preparation log that finished (the runtime's own lines, the same ones the
//! progress bar follows) and from the pipeline library's file. Read only: the
//! launcher never writes to or deletes from the cache folder.

use serde::Serialize;
use std::path::Path;

/// What a finished preparation said of itself.
#[derive(Serialize, Debug, PartialEq, Default, Clone)]
pub struct Prepared {
    /// Translated shaders in the cache.
    pub shaders: u64,
    /// Shaders of the game that do not translate (not an error of this PC).
    pub untranslated: u64,
    /// Pipelines recorded while playing so far.
    pub pipelines_known: u64,
    /// Those already made on this PC (before this preparation and by it).
    pub pipelines_ready: u64,
    /// Those kept in the pipeline library (the loading and slow ones).
    pub library: u64,
    /// "plain", or "rt" for a ray tracing preparation.
    pub kind: String,
}

fn leading_number(text: &str) -> Option<u64> {
    let digits: String = text.trim_start().chars().take_while(char::is_ascii_digit).collect();
    digits.parse().ok()
}

/// The number right before `what` in `line` (`"83819 made before"` -> 83819).
fn number_before(line: &str, what: &str) -> Option<u64> {
    let head = line[..line.find(what)?].trim_end();
    let start = head.rfind(|c: char| !c.is_ascii_digit()).map_or(0, |i| i + 1);
    head[start..].parse().ok()
}

/// A preparation log's summary; `None` unless it ran to its end (`prepared for ...`).
pub fn parse_log(text: &str) -> Option<Prepared> {
    let mut out = Prepared::default();
    let mut made_before = 0;
    let mut made_now = 0;
    let mut finished = false;
    for line in text.lines() {
        let line = line.trim();
        if let Some(rest) = line.strip_prefix("prepared for ") {
            finished = true;
            out.kind = rest.trim().rsplit('-').next().unwrap_or_default().chars().filter(char::is_ascii_alphanumeric).take(16).collect();
            continue;
        }
        if let Some(rest) = line.strip_prefix("into the pipeline library: ") {
            out.library = leading_number(rest).unwrap_or(0);
            continue;
        }
        let Some(first) = leading_number(line) else { continue };
        if !line.starts_with(|c: char| c.is_ascii_digit()) {
            continue;
        }
        let rest = &line[first.to_string().len()..];
        if rest.starts_with(" shaders in the cache") {
            out.shaders = first;
            out.untranslated = number_before(rest, " do not translate").unwrap_or(0);
        } else if rest.starts_with(" pipelines known") {
            out.pipelines_known = first;
            made_before = number_before(rest, " made before").unwrap_or(0);
            made_now = 0;
        } else if rest.starts_with(" made in ") {
            made_now = first;
        }
    }
    out.pipelines_ready = made_before + made_now;
    finished.then_some(out)
}

#[derive(Serialize, Debug, Default)]
pub struct CacheState {
    /// The newest finished preparation, and when it ended (seconds since 1970).
    pub last: Option<Prepared>,
    pub last_when: u64,
    /// The pipeline library's file: its size and when the game last saved it (0: none yet).
    pub library_bytes: u64,
    pub library_when: u64,
    /// Whether there is a shader cache at all.
    pub shaders_kept: bool,
}

fn secs(time: std::io::Result<std::time::SystemTime>) -> u64 {
    time.ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs())
}

/// The newest logs first: a preparation the player stopped has no summary.
const LOGS_TRIED: usize = 6;
const LOG_MOST: u64 = 16 << 20;

/// Reads `home` (the runtime's `amd-preload-v1` folder).
pub fn read(home: &Path) -> CacheState {
    let mut out = CacheState::default();
    let pipelines = home.join("cache").join("pipelines");
    if let Ok(m) = std::fs::metadata(pipelines.join("host-pipelines.bin")) {
        out.library_bytes = m.len();
        out.library_when = secs(m.modified());
    }
    out.shaders_kept = std::fs::read_dir(home.join("cache").join("shaders")).is_ok_and(|mut d| d.next().is_some());
    let mut logs: Vec<(u64, std::path::PathBuf)> = std::fs::read_dir(home.join("logs"))
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().ends_with("-prepare.log"))
        .filter_map(|e| {
            let m = e.metadata().ok()?;
            (m.is_file() && m.len() <= LOG_MOST).then(|| (secs(m.modified()), e.path()))
        })
        .collect();
    logs.sort_by(|a, b| b.0.cmp(&a.0));
    for (when, path) in logs.into_iter().take(LOGS_TRIED) {
        let Ok(bytes) = std::fs::read(&path) else { continue };
        if let Some(p) = parse_log(&String::from_utf8_lossy(&bytes)) {
            out.last = Some(p);
            out.last_when = when;
            break;
        }
    }
    out
}

/// Reads the cache of the versions that make their pipelines in the game (beta.23 on):
/// `cache\pipelines\created-pipelines.bin` (what the game made and keeps) and `cache\shaders`.
/// There is no preparation log: `last` stays `None`.
pub fn read_engine(cache: &Path) -> CacheState {
    let mut out = CacheState::default();
    if let Ok(m) = std::fs::metadata(cache.join("pipelines").join("created-pipelines.bin")) {
        out.library_bytes = m.len();
        out.library_when = secs(m.modified());
    }
    out.shaders_kept = std::fs::read_dir(cache.join("shaders")).is_ok_and(|mut d| d.next().is_some());
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_sum_up_a_first_preparation_when_no_pipeline_is_known_yet() {
        let log = "Launcher preparation of v0.2.0-beta.20, mode normal: 33 files\n1000 shaders in the cache, 12 s\n25786 shaders in the cache, 1878 do not translate, 308 s\n0 pipelines known, 0 made before (8e389c32e8a889b1), 0 bad; 0 to make, 2 processes\nno host pipeline library yet; starting an empty one\nprepared for f5b24b2f6a509a11-plain\n";
        let p = parse_log(log).unwrap();
        assert_eq!(p, Prepared { shaders: 25786, untranslated: 1878, pipelines_known: 0, pipelines_ready: 0, library: 0, kind: "plain".into() });
    }

    #[test]
    fn should_count_the_pipelines_made_before_and_now_when_a_later_preparation_ends() {
        let log = "25786 shaders in the cache, 4 do not translate, 8 s\r\n83898 pipelines known, 83819 made before (0ff801f7fc20f9c4), 73 bad; 6 to make, 2 processes\r\n6 made in 3 s (0 have no host pipeline, 0 ended their process); ms each: median 5.4\r\n5500 of 5856 in the library, 3 s\r\ninto the pipeline library: 5856 pipelines (loading and slow ones), 8 threads\r\n5856 of 5856 in the pipeline library in 4 s\r\nprepared for a1d035470d8bf4e4-rt\r\n";
        let p = parse_log(log).unwrap();
        assert_eq!((p.shaders, p.untranslated, p.pipelines_known, p.pipelines_ready, p.library, p.kind.as_str()), (25786, 4, 83898, 83825, 5856, "rt"));
    }

    #[test]
    fn should_say_nothing_of_a_preparation_that_did_not_finish() {
        assert_eq!(parse_log("12000 shaders in the cache, 40 s\nLauncher: the preparation ended, exit code Some(1), cancelled true\n"), None);
        assert_eq!(parse_log(""), None);
    }

    #[test]
    fn should_read_the_newest_finished_log_and_the_library_when_the_folder_has_them() {
        let home = std::env::temp_dir().join(format!("victory-launcher-cache-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        assert!(read(&home).last.is_none() && !read(&home).shaders_kept);
        std::fs::create_dir_all(home.join("logs")).unwrap();
        std::fs::create_dir_all(home.join("cache/pipelines")).unwrap();
        std::fs::create_dir_all(home.join("cache/shaders/00")).unwrap();
        std::fs::write(home.join("cache/pipelines/host-pipelines.bin"), [0u8; 10]).unwrap();
        std::fs::write(home.join("logs/20261201-000000-prepare.log"), "7 shaders in the cache, 1 s\nprepared for abc-plain\n").unwrap();
        std::fs::write(home.join("logs/launcher-2-prepare.log"), "9 shaders in the cache, 1 s\n").unwrap();
        std::fs::write(home.join("logs/20261201-000000-runtime.log"), "8 shaders in the cache, 1 s\nprepared for abc-plain\n").unwrap();
        let state = read(&home);
        assert_eq!(state.last.as_ref().map(|p| p.shaders), Some(7));
        assert!(state.last_when > 0 && state.library_when > 0 && state.shaders_kept);
        assert_eq!(state.library_bytes, 10);
        std::fs::remove_dir_all(&home).unwrap();
    }

    #[test]
    fn should_read_the_games_own_pipelines_file_when_the_version_makes_them_in_the_game() {
        let cache = std::env::temp_dir().join(format!("victory-launcher-engine-cache-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&cache);
        let empty = read_engine(&cache);
        assert_eq!((empty.library_bytes, empty.shaders_kept, empty.last.is_none()), (0, false, true));
        std::fs::create_dir_all(cache.join("pipelines")).unwrap();
        std::fs::create_dir_all(cache.join("shaders/ab")).unwrap();
        std::fs::write(cache.join("pipelines/created-pipelines.bin"), [0u8; 12]).unwrap();
        let state = read_engine(&cache);
        assert_eq!(state.library_bytes, 12);
        assert!(state.library_when > 0 && state.shaders_kept && state.last.is_none());
        std::fs::remove_dir_all(&cache).unwrap();
    }
}
