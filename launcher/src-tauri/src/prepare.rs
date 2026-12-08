// SPDX-License-Identifier: GPL-3.0-or-later
//! Auto-prepare: before the first start of a version in a mode (normal or a
//! comparison set such as `rt-lite`), the launcher runs the runtime's own
//! preparation (`victory-amd preload`) exactly as `scripts/PREPARE_AMD.ps1`
//! does (same scanned files, same folders, the mode's runtime switches) and
//! shows its progress. The runtime has no "already prepared" query, so the
//! launcher keeps a marker per executable SHA-256 and mode.

use serde::Serialize;
use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

/// The files `PREPARE_AMD.ps1` scans: its extensions, at most 2 GiB, no links.
const EXTENSIONS: &[&str] = &["rpf", "exe", "dll", "sgd5", "dxbc", "cso", "bin"];
const MAX_INPUT: u64 = 2 << 30;
const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;

pub fn scan_inputs(game: &Path) -> Vec<PathBuf> {
    use std::os::windows::fs::MetadataExt;
    let mut out = Vec::new();
    let mut stack = vec![game.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else { continue };
        for e in entries.flatten() {
            let Ok(meta) = e.metadata() else { continue };
            if meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
                continue;
            }
            let path = e.path();
            if meta.is_dir() {
                stack.push(path);
            } else if meta.is_file()
                && meta.len() <= MAX_INPUT
                && path.extension().and_then(|x| x.to_str()).is_some_and(|x| EXTENSIONS.iter().any(|e| x.eq_ignore_ascii_case(e)))
            {
                out.push(path);
            }
        }
    }
    out.sort_by_key(|p| p.display().to_string().to_lowercase());
    out
}

/// The runtime switches `PLAY_AMD.ps1`'s `Get-ExperimentSwitches` gives a set:
/// its `'name' { return [ordered]@{ KEY = 'value'; ... } }` line. Only keys and
/// values `PREPARE_AMD.ps1` accepts; `None` when the script does not name the set.
pub fn switches_of(script: &str, set: &str) -> Option<Vec<(String, String)>> {
    let head = format!("'{set}' {{ return [ordered]@{{");
    let line = script.lines().find(|l| l.trim_start().starts_with(&head))?;
    let body = &line.trim_start()[head.len()..];
    pairs_of(&body[..body.find('}')?])
}

/// `KEY = 'value'; ...` of the script, as far as `PREPARE_AMD.ps1` accepts them.
fn pairs_of(body: &str) -> Option<Vec<(String, String)>> {
    let reserved = ["VICTORY_HOME", "VICTORY_GAME_DIR", "VICTORY_CACHE_DIR", "VICTORY_DATA_DIR"];
    let mut out = Vec::new();
    for pair in body.split(';') {
        let Some((k, v)) = pair.split_once('=') else { continue };
        let (k, v) = (k.trim(), v.trim().trim_matches('\''));
        let key_ok = k.len() <= 68
            && k.strip_prefix("VICTORY_").is_some_and(|r| !r.is_empty() && r.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_'))
            && !reserved.contains(&k);
        let value_ok = v.len() <= 64 && v.chars().all(|c| c.is_ascii_alphanumeric() || "._+,-".contains(c));
        if !key_ok || !value_ok {
            return None;
        }
        out.push((k.to_string(), v.to_string()));
    }
    Some(out)
}

/// The switches a start in `mode` runs with and the preparation needs: the
/// script's own defaults (`Get-DefaultSwitches`; `VICTORY_LOOP_GUARD` is in the
/// shader cache key) under the set's. Without them the launcher prepared
/// shaders the game then never asked for. `None`: the script does not name the set.
pub fn run_switches(script: &str, mode: &str) -> Option<Vec<(String, String)>> {
    let mut out = if mode == "normal" { Vec::new() } else { switches_of(script, mode)? };
    let traced = out.iter().any(|(k, _)| k == "VICTORY_BVH_BUILDER" || k == "VICTORY_RT_NATIVE");
    let head = "$defaults = [ordered]@{";
    let defaults = script
        .lines()
        .find_map(|l| l.trim_start().strip_prefix(head))
        .and_then(|b| pairs_of(&b[..b.find('}')?]))
        .unwrap_or_default();
    for (k, v) in defaults {
        if !out.iter().any(|(o, _)| *o == k) && !(traced && k == "VICTORY_BVH_SKIP") {
            out.push((k, v));
        }
    }
    Some(out)
}

/// A progress line of the preparation: `N shaders in the cache` (no total),
/// `N of M, 13 s` (pipelines compiled, the long part) or `N of M in the library`.
#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Step {
    Shaders(u64),
    Compiling(u64, u64),
    Pipelines(u64, u64),
}

pub fn parse_step(line: &str) -> Option<Step> {
    let line = line.trim();
    let first: u64 = line.split(' ').next()?.parse().ok()?;
    if line.starts_with(&format!("{first} pipelines known")) {
        let total: u64 = line.split("; ").find_map(|p| p.split_once(" to make"))?.0.parse().ok()?;
        return (total > 0).then_some(Step::Compiling(0, total));
    }
    if let Some(rest) = line.strip_prefix(&format!("{first} of ")) {
        if let Some((total, time)) = rest.split_once(", ") {
            if let (Ok(total), true) = (total.parse::<u64>(), time.ends_with(" s")) {
                return (total > 0).then_some(Step::Compiling(first.min(total), total));
            }
        }
        let total: u64 = rest.split(' ').next()?.parse().ok()?;
        if rest.contains("in the") && total > 0 {
            return Some(Step::Pipelines(first.min(total), total));
        }
    }
    line.strip_prefix(&format!("{first} shaders in the cache")).map(|_| Step::Shaders(first))
}

/// Seconds left from the progress so far (none until there is some).
pub fn eta(done: u64, total: u64, elapsed_s: f64) -> Option<u64> {
    (done > 0 && total > done && elapsed_s > 0.5).then(|| ((total - done) as f64 * elapsed_s / done as f64).round() as u64)
}

fn markers_file() -> Result<PathBuf, String> {
    Ok(crate::launcher_dir()?.join("prepared.json"))
}

fn read_markers() -> BTreeMap<String, u64> {
    markers_file().ok().and_then(|p| std::fs::read_to_string(p).ok()).and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

fn marker_key(sha: &str, mode: &str) -> String {
    format!("{sha}:{mode}")
}

/// The version's executable SHA-256, as its build manifest names it (checked at install).
pub fn exe_sha(version_dir: &Path) -> Option<String> {
    let text = std::fs::read_to_string(version_dir.join("build-info.json")).ok()?;
    let v: serde_json::Value = serde_json::from_str(&text).ok()?;
    let sha = v.get("sha256")?.as_str()?.to_ascii_lowercase();
    (sha.len() == 64 && sha.chars().all(|c| c.is_ascii_hexdigit())).then_some(sha)
}

pub fn is_prepared(version_dir: &Path, mode: &str) -> bool {
    prepared_when(version_dir, mode).is_some()
}

/// When the launcher finished preparing this version for `mode` (seconds since 1970).
pub fn prepared_when(version_dir: &Path, mode: &str) -> Option<u64> {
    read_markers().get(&marker_key(&exe_sha(version_dir)?, mode)).copied()
}

fn mark_prepared(version_dir: &Path, mode: &str) -> Result<(), String> {
    let sha = exe_sha(version_dir).ok_or("the version has no build manifest")?;
    let mut m = read_markers();
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    m.insert(marker_key(&sha, mode), now);
    crate::write_atomic(&markers_file()?, serde_json::to_string_pretty(&m).map_err(|e| e.to_string())?.as_bytes())
}

/// The marks of programs that are not installed any more: a mark is `<exe sha256>:<mode>`,
/// so one whose SHA-256 is no installed version's belongs to a version that is gone.
pub fn orphans_of(marks: &BTreeMap<String, u64>, installed: &[String]) -> Vec<String> {
    marks.keys().filter(|k| !k.split_once(':').is_some_and(|(sha, _)| installed.iter().any(|i| i == sha))).cloned().collect()
}

/// The SHA-256 of every installed version's program (the folders of `versions` with a build manifest).
fn installed_shas(versions: &Path) -> Vec<String> {
    std::fs::read_dir(versions).into_iter().flatten().flatten().filter_map(|e| exe_sha(&e.path())).collect()
}

/// How many "prepared" marks belong to versions that are not installed any more.
pub fn orphan_marks(versions: &Path) -> usize {
    orphans_of(&read_markers(), &installed_shas(versions)).len()
}

/// Forgets every mark (the older versions' cache was deleted): each version prepares again.
pub fn forget_all_marks() -> Result<(), String> {
    let file = markers_file()?;
    if file.exists() {
        std::fs::remove_file(&file).map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// Forgets those marks (the caches themselves stay); how many went.
pub fn forget_orphan_marks(versions: &Path) -> Result<usize, String> {
    let mut marks = read_markers();
    let gone = orphans_of(&marks, &installed_shas(versions));
    if gone.is_empty() {
        return Ok(0);
    }
    marks.retain(|k, _| !gone.contains(k));
    crate::write_atomic(&markers_file()?, serde_json::to_string_pretty(&marks).map_err(|e| e.to_string())?.as_bytes())?;
    Ok(gone.len())
}

#[derive(Serialize, Clone)]
pub struct Progress {
    pub tag: String,
    /// "start", "shaders", "compiling", "pipelines", "done".
    pub stage: &'static str,
    pub done: u64,
    pub total: u64,
    pub eta_s: Option<u64>,
}

pub fn game_running() -> bool {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let Some(root) = std::env::var_os("SystemRoot").map(PathBuf::from) else { return false };
    std::process::Command::new(root.join("System32").join("tasklist.exe"))
        .args(["/FI", "IMAGENAME eq victory-amd.exe", "/NH", "/FO", "CSV"])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .is_ok_and(|o| String::from_utf8_lossy(&o.stdout).to_ascii_lowercase().contains("victory-amd.exe"))
}

/// A preparation of the launcher's own is under way ([`run`]).
static RUNNING: AtomicBool = AtomicBool::new(false);

pub fn running() -> bool {
    RUNNING.load(Ordering::Relaxed)
}

/// Says "not running" again however [`run`] ends.
pub(crate) struct Running;
impl Running {
    /// A preparation starts (this one or the package's own, `engineprep`): not cancelled yet.
    pub(crate) fn start() -> Self {
        CANCEL.store(false, Ordering::Relaxed);
        RUNNING.store(true, Ordering::Relaxed);
        Self
    }
}
impl Drop for Running {
    fn drop(&mut self) {
        RUNNING.store(false, Ordering::Relaxed);
    }
}

/// The player asked the running preparation to stop.
pub(crate) static CANCEL: AtomicBool = AtomicBool::new(false);
pub const CANCELLED: &str = "cancelled";

pub fn cancel() {
    CANCEL.store(true, Ordering::Relaxed);
}

/// Ends the preparation and the processes it compiles in.
pub(crate) fn end_tree(child: &mut std::process::Child) {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    if let Some(root) = std::env::var_os("SystemRoot").map(PathBuf::from) {
        let _ = std::process::Command::new(root.join("System32").join("taskkill.exe"))
            .args(["/PID", &child.id().to_string(), "/T", "/F"])
            .creation_flags(CREATE_NO_WINDOW)
            .output();
    }
    let _ = child.kill();
}

/// Every line, whatever its encoding: a reader that stopped at a line that is
/// not UTF-8 closed the pipe, and the preparation failed at its next line.
fn send_lines(from: impl std::io::Read, tx: &std::sync::mpsc::Sender<String>) {
    let mut from = BufReader::new(from);
    let mut line = Vec::new();
    while from.read_until(b'\n', &mut line).is_ok_and(|n| n > 0) {
        let _ = tx.send(String::from_utf8_lossy(&line).trim_end().to_string());
        line.clear();
    }
}

/// What the preparation's exit code says, for the player.
pub fn reason(code: Option<i32>) -> String {
    let Some(code) = code else { return "the preparation ended without an exit code".into() };
    let why = match code as u32 {
        0xC000_0135 => "a DLL is missing: install Microsoft Visual C++ 2015-2022 x64 and try again",
        0xC000_0139 => "a system DLL is too old: update Windows and the graphics driver",
        0xC000_001D => "this processor does not have an instruction this version uses: choose a build for your processor",
        0xC000_0005 => "the preparation crashed (often the graphics driver): update the driver and try again",
        0xC000_0017 | 0xC000_012D => "Windows ran out of memory: close other programs or enlarge the page file",
        0xC000_0409 => "the preparation stopped itself after an internal error",
        1 | 101 => "the preparation reported an error: its log says which",
        _ => "the preparation failed",
    };
    format!("{why} (code {code}, 0x{:08X}). What was finished is kept.", code as u32)
}

/// Runs the preparation; `emit` gets its progress. Blocking: call it off the UI thread.
pub fn run(tag: &str, version_dir: &Path, game_dir: &Path, mode: &str, switches: &[(String, String)], emit: &dyn Fn(Progress)) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let _running = Running::start();
    let exe = version_dir.join("victory-amd.exe");
    if !exe.is_file() {
        return Err("this version is not installed".into());
    }
    if !game_dir.join("shaders.rpf").is_file() || !game_dir.join("game_scarlett_master.exe").is_file() {
        return Err("the game folder has no shaders.rpf or game_scarlett_master.exe".into());
    }
    if game_running() {
        return Err("close the game before preparing".into());
    }
    let inputs = scan_inputs(game_dir);
    if inputs.is_empty() {
        return Err("no shader files were found in the game folder".into());
    }
    let private = crate::local_app_data()?.join("VIctoryBogdy");
    let home = private.join("amd-preload-v1");
    let logs = home.join("logs");
    std::fs::create_dir_all(&logs).map_err(|e| e.to_string())?;
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let mut log = std::fs::File::create(logs.join(format!("launcher-{stamp}-prepare.log"))).map_err(|e| e.to_string())?;
    let mut cmd = std::process::Command::new(&exe);
    cmd.arg("preload").args(&inputs).args(["--shader-jobs", "4", "--pipeline-jobs", "2", "--performance-profile", "portable"]);
    // The same environment PREPARE_AMD.ps1 gives it: no other VICTORY_ switch, its folders, the mode's switches.
    for (k, _) in std::env::vars_os() {
        if k.to_string_lossy().to_ascii_uppercase().starts_with("VICTORY_") {
            cmd.env_remove(k);
        }
    }
    cmd.env("VICTORY_HOME", &home)
        .env("VICTORY_GAME_DIR", game_dir)
        .env("VICTORY_CACHE_DIR", home.join("cache"))
        .env("VICTORY_DATA_DIR", private.join("data"))
        .env("NoDefaultCurrentDirectoryInExePath", "1");
    for (k, v) in switches {
        cmd.env(k, v);
    }
    cmd.current_dir(version_dir)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .creation_flags(CREATE_NO_WINDOW);
    let _ = writeln!(log, "Launcher preparation of {tag}, mode {mode}: {} files", inputs.len());
    emit(Progress { tag: tag.into(), stage: "start", done: 0, total: 0, eta_s: None });
    let mut child = cmd.spawn().map_err(|e| e.to_string())?;
    let (tx, rx) = std::sync::mpsc::channel::<String>();
    let mut readers = Vec::new();
    if let Some(out) = child.stdout.take() {
        let tx = tx.clone();
        readers.push(std::thread::spawn(move || send_lines(out, &tx)));
    }
    if let Some(err) = child.stderr.take() {
        let tx = tx.clone();
        readers.push(std::thread::spawn(move || send_lines(err, &tx)));
    }
    drop(tx);
    let mut compiling_started: Option<std::time::Instant> = None;
    let mut pipelines_started: Option<std::time::Instant> = None;
    let mut last_emit = std::time::Instant::now();
    let mut cancelled = false;
    loop {
        if !cancelled && CANCEL.load(Ordering::Relaxed) {
            cancelled = true;
            end_tree(&mut child);
        }
        let line = match rx.recv_timeout(std::time::Duration::from_millis(300)) {
            Ok(line) => line,
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => continue,
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
        };
        let _ = writeln!(log, "{line}");
        let Some(step) = parse_step(&line) else { continue };
        let progress = match step {
            Step::Shaders(n) => Progress { tag: tag.into(), stage: "shaders", done: n, total: 0, eta_s: None },
            Step::Compiling(done, total) => {
                let start = *compiling_started.get_or_insert_with(std::time::Instant::now);
                Progress { tag: tag.into(), stage: "compiling", done, total, eta_s: eta(done, total, start.elapsed().as_secs_f64()) }
            }
            Step::Pipelines(done, total) => {
                let start = *pipelines_started.get_or_insert_with(std::time::Instant::now);
                Progress { tag: tag.into(), stage: "pipelines", done, total, eta_s: eta(done, total, start.elapsed().as_secs_f64()) }
            }
        };
        if last_emit.elapsed().as_millis() >= 200 || progress.done == progress.total || progress.done == 0 {
            last_emit = std::time::Instant::now();
            emit(progress);
        }
    }
    for r in readers {
        let _ = r.join();
    }
    let status = child.wait().map_err(|e| e.to_string())?;
    let _ = writeln!(log, "Launcher: the preparation ended, exit code {:?}, cancelled {cancelled}", status.code());
    if cancelled {
        return Err(CANCELLED.into());
    }
    if !status.success() {
        return Err(reason(status.code()));
    }
    mark_prepared(version_dir, mode)?;
    // As PLAY_AMD.ps1 does after a completed preparation with a set: the launcher counts ray tracing preparations from it.
    if mode != "normal" {
        let marker = version_dir.join("prepared-sets.txt");
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(marker) {
            let _ = writeln!(f, "{mode}");
        }
    }
    emit(Progress { tag: tag.into(), stage: "done", done: 1, total: 1, eta_s: Some(0) });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_call_a_mark_orphan_only_when_no_installed_program_has_its_sha() {
        let (a, b) = ("a".repeat(64), "b".repeat(64));
        let marks = BTreeMap::from([(format!("{a}:normal"), 1), (format!("{a}:rt-lite"), 2), (format!("{b}:normal"), 3), ("odd".to_string(), 4)]);
        assert_eq!(orphans_of(&marks, std::slice::from_ref(&a)), [format!("{b}:normal"), "odd".to_string()]);
        assert!(orphans_of(&marks, &[a.clone(), b.clone()]).iter().all(|k| k == "odd"));
        // Nothing installed: every mark is one of a version that is gone.
        assert_eq!(orphans_of(&marks, &[]).len(), 4);
        assert!(orphans_of(&BTreeMap::new(), &[a]).is_empty());
    }

    #[test]
    fn progress_lines_are_read() {
        assert_eq!(parse_step("500 of 4794 in the library, 0 s"), Some(Step::Pipelines(500, 4794)));
        assert_eq!(parse_step("4794 of 4794 in the pipeline library in 3 s"), Some(Step::Pipelines(4794, 4794)));
        assert_eq!(parse_step("12000 shaders in the cache, 2 s"), Some(Step::Shaders(12000)));
        // The long part, which the bar once stood still through (at 25000 shaders).
        assert_eq!(parse_step("83773 pipelines known, 0 made before (8e389c32e8a889b1), 70 bad; 83703 to make, 2 processes"), Some(Step::Compiling(0, 83703)));
        assert_eq!(parse_step("1000 of 83703, 13 s"), Some(Step::Compiling(1000, 83703)));
        assert_eq!(parse_step("0 pipelines known, 0 made before (8e389c32e8a889b1), 0 bad; 0 to make, 2 processes"), None);
        assert_eq!(parse_step("2026-11-29T23:33:52Z  INFO victory_gpu::pipeline: shader translated"), None);
        assert_eq!(parse_step("structured   3 of 4 (1 vector instructions"), None);
    }

    #[test]
    fn the_eta_follows_the_rate() {
        assert_eq!(eta(500, 4794, 10.0), Some(86));
        assert_eq!(eta(0, 4794, 10.0), None);
        assert_eq!(eta(4794, 4794, 10.0), None);
    }

    #[test]
    fn a_line_that_is_not_utf8_does_not_end_the_reading() {
        let (tx, rx) = std::sync::mpsc::channel();
        send_lines(&b"one\r\n\xff\xfe\n1000 of 5000, 3 s\n"[..], &tx);
        drop(tx);
        let lines: Vec<String> = rx.iter().collect();
        assert_eq!((lines.len(), lines[0].as_str(), lines[2].as_str()), (3, "one", "1000 of 5000, 3 s"));
    }

    #[test]
    fn exit_codes_are_explained() {
        assert!(reason(Some(-1073741515)).contains("Visual C++"));
        assert!(reason(Some(-1073741795)).contains("processor"));
        assert!(reason(Some(7)).contains("code 7"));
    }

    #[test]
    fn a_normal_start_is_prepared_with_the_scripts_defaults() {
        let script = include_str!("../../../scripts/PLAY_AMD.ps1");
        let guard = ("VICTORY_LOOP_GUARD".to_string(), "0".to_string());
        let normal = run_switches(script, "normal").unwrap();
        assert!(normal.contains(&guard) && normal.iter().any(|(k, _)| k == "VICTORY_BVH_SKIP"), "{normal:?}");
        let rt = run_switches(script, "rt-lite").unwrap();
        assert!(rt.contains(&guard) && !rt.iter().any(|(k, _)| k == "VICTORY_BVH_SKIP"), "{rt:?}");
        let old = run_switches(script, "b16-normal").unwrap();
        assert_eq!(old.iter().filter(|(k, _)| k == "VICTORY_LOOP_GUARD").collect::<Vec<_>>(), [&("VICTORY_LOOP_GUARD".to_string(), "1".to_string())]);
        assert!(run_switches(script, "b17-light").is_some(), "a value with a comma");
        // Versions before the defaults: nothing added.
        assert_eq!(run_switches("", "normal"), Some(Vec::new()));
    }

    #[test]
    fn switches_come_from_the_script() {
        let script = include_str!("../../../scripts/PLAY_AMD.ps1");
        let rt = switches_of(script, "rt-lite").expect("rt-lite set");
        assert!(rt.contains(&("VICTORY_RT_NATIVE".into(), "1".into())), "{rt:?}");
        assert!(rt.contains(&("VICTORY_BVH_HELD_MB".into(), "1536".into())), "{rt:?}");
        assert!(switches_of(script, "no-such-set").is_none());
        // A folder the preparation sets itself is never taken from a set.
        assert!(switches_of("'x' { return [ordered]@{ VICTORY_HOME = 'a' } }", "x").is_none());
        assert!(switches_of("'x' { return [ordered]@{ VICTORY_A = 'a b' } }", "x").is_none());
    }

    #[test]
    fn the_scan_takes_the_scripts_files_only() {
        let dir = std::env::temp_dir().join(format!("victory-launcher-scan-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("sub")).unwrap();
        for f in ["shaders.rpf", "game_scarlett_master.exe", "sub/a.BIN", "readme.txt", "sub/b.dll.bak"] {
            std::fs::write(dir.join(f), b"x").unwrap();
        }
        let names: Vec<String> = scan_inputs(&dir).iter().map(|p| p.file_name().unwrap().to_string_lossy().into_owned()).collect();
        assert_eq!(names, ["game_scarlett_master.exe", "shaders.rpf", "a.BIN"]);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
