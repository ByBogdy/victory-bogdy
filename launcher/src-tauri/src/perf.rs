// SPDX-License-Identifier: GPL-3.0-or-later
//! The FPS summary of a session, read from the runtime's own log after the game
//! closes, its history per version, and the sanitized performance report. All
//! local: nothing here sends anything anywhere.

use serde::{Deserialize, Serialize};

/// One 5-second window of the runtime's log: its `frame times:` line and, when
/// the next statistics line has it, the draws per frame.
#[derive(Debug, Clone, PartialEq)]
pub struct Window {
    pub frames: u32,
    pub median_ms: f64,
    pub over_100: u32,
    pub draws: Option<f64>,
    pub seconds: Option<u32>,
}

/// Below this many draws per frame a window is a loading screen or a menu.
pub const LOADING_DRAWS: f64 = 50.0;
/// Up to this many draws per frame a window is counted as cutscene-like (a close,
/// light scene); above it, the open world. A rough line from the test PC's logs.
pub const LIGHT_DRAWS: f64 = 2500.0;

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Summary {
    /// Median real FPS of the cutscene-like windows, of the world windows and of all played windows.
    pub light_fps: Option<f64>,
    pub world_fps: Option<f64>,
    pub all_fps: Option<f64>,
    pub windows: u32,
    pub long_frames: u32,
    pub errors: u32,
    pub minutes: f64,
    /// How many of the played windows were cutscene-like and how many open world.
    pub light_windows: u32,
    pub world_windows: u32,
    /// The real FPS nine played windows of ten stay above; `None` for a short session.
    pub low_fps: Option<f64>,
    pub warnings: u32,
}

/// `HH:MM:SS` of a tracing line's timestamp, as seconds of the day.
fn seconds_of(line: &str) -> Option<u32> {
    let t = line.get(11..19)?;
    let mut it = t.split(':').map(|p| p.parse::<u32>().ok());
    Some(it.next()?? * 3600 + it.next()?? * 60 + it.next()??)
}

fn number_after<'a>(text: &'a str, key: &str) -> Option<&'a str> {
    let at = text.find(key)? + key.len();
    let rest = text[at..].trim_start();
    let end = rest.find(|c: char| !(c.is_ascii_digit() || c == '.')).unwrap_or(rest.len());
    Some(&rest[..end])
}

/// The number just before `suffix` (`1393 draws/frame` -> 1393).
fn number_before(text: &str, suffix: &str) -> Option<f64> {
    let at = text.find(suffix)?;
    let head = text[..at].trim_end();
    let start = head.rfind(|c: char| !(c.is_ascii_digit() || c == '.')).map_or(0, |i| i + 1);
    head[start..].parse().ok()
}

/// The line without terminal colour codes (`ESC [ ... m`), which a console run's log keeps.
fn strip_ansi(line: &str) -> std::borrow::Cow<'_, str> {
    if !line.contains('\x1b') {
        return line.into();
    }
    let mut out = String::with_capacity(line.len());
    let mut chars = line.chars();
    while let Some(c) = chars.next() {
        if c == '\x1b' {
            if chars.clone().next() == Some('[') {
                chars.next();
                for d in chars.by_ref() {
                    if ('@'..='~').contains(&d) {
                        break;
                    }
                }
            }
            continue;
        }
        out.push(c);
    }
    out.into()
}

/// A tracing line's level (`INFO`, `WARN`, `ERROR`...): the word after its timestamp.
fn level_of(line: &str) -> Option<&str> {
    let mut words = line.split_ascii_whitespace();
    let stamp = words.next()?;
    (stamp.len() >= 20 && stamp.ends_with('Z') && stamp.as_bytes()[0].is_ascii_digit()).then(|| words.next()).flatten()
}

/// Reads a runtime log a line at a time, so a log of tens of megabytes is never held whole:
/// its 5-second windows (one small entry each) and its counts of errors and warnings.
#[derive(Default)]
pub struct Scanner {
    windows: Vec<Window>,
    errors: u32,
    warnings: u32,
}

impl Scanner {
    /// One line of the log, with or without its colour codes.
    pub fn line(&mut self, raw: &str) {
        let line = strip_ansi(raw);
        let line = line.as_ref();
        match level_of(line) {
            Some("ERROR") => self.errors += 1,
            Some("WARN") => self.warnings += 1,
            Some(_) => {}
            // A line without a timestamp (the console's copy): the word alone.
            None if line.contains(" ERROR ") => self.errors += 1,
            None => {}
        }
        if let Some(at) = line.find("frame times: ") {
            let text = &line[at..];
            let frames = number_after(text, "frame times:").and_then(|n| n.parse().ok());
            let median = number_after(text, "median").and_then(|n| n.parse().ok());
            let (Some(frames), Some(median_ms)) = (frames, median) else { return };
            let over_100 = number_before(text, " over 100 ms").map_or(0, |n| n as u32);
            self.windows.push(Window { frames, median_ms, over_100, draws: None, seconds: seconds_of(line) });
        } else if line.contains(" draws/frame") {
            if let Some(w) = self.windows.last_mut().filter(|w| w.draws.is_none()) {
                w.draws = number_before(line, " draws/frame");
            }
        }
    }

    pub fn finish(self) -> Summary {
        let Self { windows, errors, warnings } = self;
        // Played windows only: loading screens and menus run at hundreds of FPS.
        let played: Vec<&Window> = windows
            .iter()
            .filter(|w| w.frames >= 5 && w.median_ms > 0.0)
            .filter(|w| match w.draws {
                Some(d) => d >= LOADING_DRAWS,
                None => w.median_ms >= 4.0,
            })
            .collect();
        let fps = |w: &&Window| 1000.0 / w.median_ms;
        let light: Vec<f64> = played.iter().filter(|w| w.draws.is_some_and(|d| d <= LIGHT_DRAWS)).map(fps).collect();
        let world: Vec<f64> = played.iter().filter(|w| w.draws.is_some_and(|d| d > LIGHT_DRAWS)).map(fps).collect();
        let minutes = match (windows.first().and_then(|w| w.seconds), windows.last().and_then(|w| w.seconds)) {
            (Some(a), Some(b)) => f64::from((b + 86_400 - a) % 86_400) / 60.0,
            _ => 0.0,
        };
        Summary {
            light_windows: light.len() as u32,
            world_windows: world.len() as u32,
            low_fps: tenth(played.iter().map(fps).collect()),
            light_fps: median(light),
            world_fps: median(world),
            all_fps: median(played.iter().map(fps).collect()),
            windows: played.len() as u32,
            long_frames: played.iter().map(|w| w.over_100).sum(),
            errors,
            warnings,
            minutes: (minutes * 10.0).round() / 10.0,
        }
    }
}

#[cfg(test)]
pub fn parse_windows(log: &str) -> (Vec<Window>, u32) {
    let mut s = Scanner::default();
    log.lines().for_each(|l| s.line(l));
    (s.windows, s.errors)
}

fn median(mut v: Vec<f64>) -> Option<f64> {
    if v.is_empty() {
        return None;
    }
    v.sort_by(f64::total_cmp);
    let m = v.len() / 2;
    let value = if v.len() % 2 == 1 { v[m] } else { (v[m - 1] + v[m]) / 2.0 };
    Some((value * 10.0).round() / 10.0)
}

/// The FPS nine windows of ten stay above (the slow moments); `None` below ten windows.
fn tenth(mut v: Vec<f64>) -> Option<f64> {
    if v.len() < 10 {
        return None;
    }
    v.sort_by(f64::total_cmp);
    Some((v[v.len() / 10] * 10.0).round() / 10.0)
}

/// The summary of a log held whole (the tests' way; the launcher streams: [`summarize_file`]).
#[cfg(test)]
pub fn summarize(log: &str) -> Summary {
    let mut s = Scanner::default();
    log.lines().for_each(|l| s.line(l));
    s.finish()
}

/// The longest piece of a line that is looked at; the rest of a longer line is skipped.
const LINE_MOST: u64 = 64 << 10;

/// [`summarize`] of a stream, read a line at a time (bytes that are not UTF-8 are replaced).
pub fn summarize_stream(mut from: impl std::io::BufRead) -> std::io::Result<Summary> {
    use std::io::{BufRead, Read};
    let mut s = Scanner::default();
    let mut buf = Vec::with_capacity(1024);
    let mut whole = true;
    loop {
        buf.clear();
        if from.by_ref().take(LINE_MOST).read_until(b'\n', &mut buf)? == 0 {
            break;
        }
        let starts_a_line = whole;
        whole = buf.last() == Some(&b'\n');
        if starts_a_line {
            s.line(String::from_utf8_lossy(&buf).trim_end_matches(['\r', '\n']));
        }
    }
    Ok(s.finish())
}

/// [`summarize`] of a log file, streamed. Blocking: call it off the UI thread.
pub fn summarize_file(path: &std::path::Path) -> std::io::Result<Summary> {
    summarize_stream(std::io::BufReader::with_capacity(256 << 10, std::fs::File::open(path)?))
}

/// What changed from the session before to this one (this one minus the one before).
#[derive(Serialize, Clone, Debug, Default, PartialEq)]
pub struct Delta {
    pub all_fps: Option<f64>,
    pub world_fps: Option<f64>,
    pub light_fps: Option<f64>,
    pub low_fps: Option<f64>,
    /// Frames over 100 ms a played minute, this one minus the one before.
    pub long_per_minute: Option<f64>,
    pub errors: i64,
    /// "better", "worse" or "same" by the real FPS of all that was played; empty without both numbers.
    pub verdict: &'static str,
}

/// A change of real FPS below this share is "the same" (run-to-run noise).
pub const SAME_SHARE: f64 = 0.03;

/// Frames over 100 ms a played minute (a window is 5 seconds).
fn long_per_minute(s: &Summary) -> Option<f64> {
    (s.windows > 0).then(|| f64::from(s.long_frames) / (f64::from(s.windows) * 5.0 / 60.0))
}

pub fn delta(now: &Summary, before: &Summary) -> Delta {
    let round = |v: f64| (v * 10.0).round() / 10.0;
    let diff = |a: Option<f64>, b: Option<f64>| Some(round(a? - b?));
    let verdict = match (now.all_fps, before.all_fps) {
        (Some(a), Some(b)) if b > 0.0 => match (a - b) / b {
            share if share > SAME_SHARE => "better",
            share if share < -SAME_SHARE => "worse",
            _ => "same",
        },
        _ => "",
    };
    Delta {
        all_fps: diff(now.all_fps, before.all_fps),
        world_fps: diff(now.world_fps, before.world_fps),
        light_fps: diff(now.light_fps, before.light_fps),
        low_fps: diff(now.low_fps, before.low_fps),
        long_per_minute: diff(long_per_minute(now), long_per_minute(before)),
        errors: i64::from(now.errors) - i64::from(before.errors),
        verdict,
    }
}

/// One finished session, kept per version.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Session {
    pub tag: String,
    /// "normal", or the comparison set it ran with (such as `rt-lite`).
    pub mode: String,
    pub picture: String,
    /// Seconds since 1970 (UTC).
    pub when: u64,
    pub summary: Summary,
}

pub const HISTORY_MAX: usize = 300;

/// One row of the comparison table: the sessions of a version and mode.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct CompareRow {
    pub tag: String,
    pub mode: String,
    pub sessions: u32,
    pub light_fps: Option<f64>,
    pub world_fps: Option<f64>,
    pub all_fps: Option<f64>,
    pub long_frames: f64,
    pub errors: f64,
    pub last: u64,
}

/// Medians of each version's sessions (by version and mode), newest version first.
pub fn compare(history: &[Session]) -> Vec<CompareRow> {
    let mut keys: Vec<(String, String)> = history.iter().map(|s| (s.tag.clone(), s.mode.clone())).collect();
    keys.sort();
    keys.dedup();
    let mut rows: Vec<CompareRow> = keys
        .into_iter()
        .map(|(tag, mode)| {
            let of: Vec<&Session> = history.iter().filter(|s| s.tag == tag && s.mode == mode && s.summary.windows > 0).collect();
            let n = of.len().max(1) as f64;
            CompareRow {
                sessions: of.len() as u32,
                light_fps: median(of.iter().filter_map(|s| s.summary.light_fps).collect()),
                world_fps: median(of.iter().filter_map(|s| s.summary.world_fps).collect()),
                all_fps: median(of.iter().filter_map(|s| s.summary.all_fps).collect()),
                long_frames: (of.iter().map(|s| f64::from(s.summary.long_frames)).sum::<f64>() / n * 10.0).round() / 10.0,
                errors: (of.iter().map(|s| f64::from(s.summary.errors)).sum::<f64>() / n * 10.0).round() / 10.0,
                last: of.iter().map(|s| s.when).max().unwrap_or(0),
                tag,
                mode,
            }
        })
        .filter(|r| r.sessions > 0)
        .collect();
    rows.sort_by(|a, b| crate::version_key(&b.tag).cmp(&crate::version_key(&a.tag)).then(a.mode.cmp(&b.mode)));
    rows
}

/// Removes what could identify the player: the values of the folders and names
/// given (user profile, local app data, game folder, user and machine name),
/// any `C:\Users\<name>` left, and long hexadecimal identifiers.
pub fn sanitize(text: &str, secrets: &[String]) -> String {
    let mut out = text.to_string();
    let mut secrets: Vec<&String> = secrets.iter().filter(|s| s.trim().len() >= 3).collect();
    // Longest first: a folder before the user name inside it.
    secrets.sort_by_key(|s| std::cmp::Reverse(s.len()));
    for s in secrets {
        out = replace_ignore_case(&out, s, "<hidden>");
    }
    // Any user folder left: the name after `\Users\` becomes `<user>`.
    let lower = out.to_ascii_lowercase();
    let mut result = String::with_capacity(out.len());
    let mut i = 0;
    while let Some(found) = lower[i..].find("\\users\\") {
        let start = i + found + "\\users\\".len();
        result.push_str(&out[i..start]);
        let end = out[start..].find(['\\', '/', ' ', '\n', '"', '\'']).map_or(out.len(), |e| start + e);
        result.push_str("<user>");
        i = end;
    }
    result.push_str(&out[i..]);
    // Long hexadecimal runs (machine or device identifiers, GUIDs' parts).
    let mut clean = String::with_capacity(result.len());
    let mut run = String::new();
    for c in result.chars().chain(std::iter::once(' ')) {
        if c.is_ascii_hexdigit() {
            run.push(c);
            continue;
        }
        if run.len() >= 16 && run.chars().any(|c| c.is_ascii_alphabetic()) {
            clean.push_str("<id>");
        } else {
            clean.push_str(&run);
        }
        run.clear();
        clean.push(c);
    }
    clean.pop();
    clean
}

fn replace_ignore_case(text: &str, what: &str, with: &str) -> String {
    let (lt, lw) = (text.to_lowercase(), what.to_lowercase());
    if lt.len() != text.len() || lw.is_empty() {
        return text.replace(what, with);
    }
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while let Some(at) = lt[i..].find(&lw) {
        out.push_str(&text[i..i + at]);
        out.push_str(with);
        i += at + lw.len();
    }
    out.push_str(&text[i..]);
    out
}

fn fps_text(v: Option<f64>) -> String {
    v.map_or_else(|| "-".into(), |f| format!("{f:.1}"))
}

/// The report's facts (already free of paths; still sanitized when built).
pub struct ReportInput<'a> {
    pub launcher: &'a str,
    pub session: Option<&'a Session>,
    pub pc: Option<&'a crate::advice::PcInfo>,
    pub settings: &'a std::collections::BTreeMap<String, String>,
    pub texture_room: u32,
    /// The version chosen in the launcher (named when nothing was played), and what the version
    /// reported on was built for.
    pub selected: &'a str,
    pub build: &'a str,
}

pub fn report(input: &ReportInput, secrets: &[String]) -> String {
    let mut t = String::new();
    let s = input.session;
    t += "## Version / Versión\n";
    let chosen = if input.selected.is_empty() { "-" } else { input.selected };
    t += &format!("- {} (launcher {}, build {})\n\n", s.map_or(chosen, |s| s.tag.as_str()), input.launcher, input.build);
    t += "## PC / Equipo\n";
    if let Some(pc) = input.pc {
        t += &format!("- GPU and driver / GPU y driver: {} ({} MB VRAM), driver {}\n", pc.gpu, pc.vram_mb, if pc.driver.is_empty() { "-" } else { &pc.driver });
        t += &format!("- CPU (cores/threads): {} ({}/{})\n", pc.cpu, pc.cores, pc.threads);
        t += &format!("- RAM / VRAM: {} MB / {} MB\n", pc.ram_mb, pc.vram_mb);
        t += &format!("- Windows build: {}\n", if pc.windows_build.is_empty() { "-" } else { &pc.windows_build });
        t += &format!("- Monitor: {}x{} @ {} Hz\n\n", pc.width, pc.height, pc.refresh);
    } else {
        t += "- (Analyse my PC was not run / no se usó Analizar mi PC)\n\n";
    }
    t += "## Mode / Modo\n";
    let get = |k: &str| input.settings.get(k).map(String::as_str).filter(|v| !v.is_empty()).unwrap_or("-");
    t += &format!(
        "- Picture {}, FSR {}, frame generation {}, mode {}, texture room {} %\n\n",
        s.map_or_else(|| get("VICTORY_MENU_PICTURE").to_string(), |s| s.picture.clone()),
        get("VICTORY_MENU_FSR_QUALITY"),
        get("VICTORY_MENU_FRAMEGEN"),
        s.map_or("-", |s| s.mode.as_str()),
        input.texture_room
    );
    t += "## Numbers / Cifras\n";
    if let Some(s) = s {
        let m = &s.summary;
        t += &format!("- In-world FPS (real) / FPS en juego (reales): {}\n", fps_text(m.world_fps));
        t += &format!("- Cutscenes FPS (cutscene-like windows) / FPS en cinemáticas: {}\n", fps_text(m.light_fps));
        t += &format!("- All played windows / Todo lo jugado: {}\n", fps_text(m.all_fps));
        t += &format!("- Session length / Duración de la sesión: {:.1} min\n", m.minutes);
        t += &format!("- Frames over 100 ms / Fotogramas de más de 100 ms: {}\n", m.long_frames);
        t += &format!("- Log errors / Errores en el registro: {}\n\n", m.errors);
    } else {
        t += "- (no session recorded yet / aún no hay sesiones)\n\n";
    }
    t += "Measured by the VIctory Bogdy launcher from the runtime's own log (median of 5-second windows; cutscene-like = few draws per frame). No paths or identifiers.\n";
    sanitize(&t, secrets)
}

#[cfg(test)]
mod tests {
    use super::*;

    const LOG: &str = "\
2026-11-30T21:10:00.000000Z  INFO victory_gpu::host: frame times: 1900 frames, median 2.1 ms, p95 2.6, p99 2.7, longest 3.1; 0 over 16.7 ms, 0 over 20 ms, 0 over 25 ms, 0 over 33.4 ms, 0 over 50 ms, 0 over 100 ms, 0 pairs in a row over 33.4 ms, 0 over 66.7 ms
2026-11-30T21:10:00.000100Z  INFO victory_gpu::host: 448.0 fps, 1.8 ms/frame (0.0 preparing), 3 draws/frame, dropped 0
2026-11-30T21:10:05.000000Z  INFO victory_gpu::host: frame times: 128 frames, median 39.4 ms, p95 50.0, p99 60.0, longest 80.0; 100 over 16.7 ms, 90 over 20 ms, 80 over 25 ms, 60 over 33.4 ms, 5 over 50 ms, 0 over 100 ms, 3 pairs in a row over 33.4 ms, 0 over 66.7 ms
2026-11-30T21:10:05.000100Z  INFO victory_gpu::host: 26.9 fps, 37.1 ms/frame (5.0 preparing), 1393 draws/frame, dropped 0
2026-11-30T21:10:10.000000Z  INFO victory_gpu::host: frame times: 100 frames, median 50.0 ms, p95 70.0, p99 90.0, longest 120.0; 100 over 16.7 ms, 90 over 20 ms, 80 over 25 ms, 60 over 33.4 ms, 5 over 50 ms, 2 over 100 ms, 3 pairs in a row over 33.4 ms, 0 over 66.7 ms
2026-11-30T21:10:10.000100Z ERROR victory_gpu::host: something failed
2026-11-30T21:10:10.000200Z  INFO victory_gpu::host: 20.0 fps, 50.0 ms/frame (5.0 preparing), 3626 draws/frame, dropped 0
2026-11-30T21:15:10.000000Z  INFO victory_gpu::host: frame times: 80 frames, median 62.5 ms, p95 70.0, p99 90.0, longest 150.0; 100 over 16.7 ms, 90 over 20 ms, 80 over 25 ms, 60 over 33.4 ms, 5 over 50 ms, 4 over 100 ms, 3 pairs in a row over 33.4 ms, 0 over 66.7 ms
2026-11-30T21:15:10.000100Z  INFO victory_gpu::host: 16.0 fps, 62.5 ms/frame (5.0 preparing), 5418 draws/frame, dropped 0
";

    #[test]
    fn windows_are_read_with_their_draws() {
        let (w, errors) = parse_windows(LOG);
        assert_eq!(w.len(), 4);
        assert_eq!(errors, 1);
        assert_eq!(w[1], Window { frames: 128, median_ms: 39.4, over_100: 0, draws: Some(1393.0), seconds: Some(21 * 3600 + 10 * 60 + 5) });
        assert_eq!(w[2].over_100, 2);
        assert_eq!(w[3].draws, Some(5418.0));
    }

    #[test]
    fn the_summary_splits_cutscene_like_and_world_windows() {
        let s = summarize(LOG);
        // The loading screen (3 draws/frame, 476 FPS) is left out.
        assert_eq!(s.windows, 3);
        assert_eq!(s.light_fps, Some(25.4));
        assert_eq!(s.world_fps, Some(18.0));
        assert_eq!(s.all_fps, Some(20.0));
        assert_eq!((s.long_frames, s.errors), (6, 1));
        assert_eq!(s.minutes, 5.2);
    }

    #[test]
    fn colour_codes_are_ignored() {
        let log = "\x1b[2m2026-11-30T20:10:17.743493Z\x1b[0m \x1b[32m INFO\x1b[0m \x1b[2mvictory_gpu::host\x1b[0m: frame times: 100 frames, median 50.0 ms, p95 1, p99 1, longest 1; 3 over 100 ms,\n\x1b[2m2026-11-30T20:12:17.743493Z\x1b[0m \x1b[31mERROR\x1b[0m x: failed\n";
        let (w, errors) = parse_windows(log);
        assert_eq!((w.len(), w[0].over_100, w[0].seconds, errors), (1, 3, Some(20 * 3600 + 10 * 60 + 17), 1));
    }

    #[test]
    fn a_log_without_frame_times_has_no_numbers() {
        let s = summarize("2026-11-30T21:10:00Z  INFO x: started\n");
        assert_eq!((s.all_fps, s.windows), (None, 0));
    }

    #[test]
    fn versions_compare_by_their_sessions() {
        let session = |tag: &str, mode: &str, fps: f64| Session {
            tag: tag.into(),
            mode: mode.into(),
            when: 1,
            summary: Summary { all_fps: Some(fps), world_fps: Some(fps), windows: 10, errors: 2, ..Default::default() },
            ..Default::default()
        };
        let h = [session("v0.2.0-beta.9", "normal", 15.0), session("v0.2.0-beta.15", "normal", 20.0), session("v0.2.0-beta.15", "normal", 22.0), session("v0.2.0-beta.15", "rt-lite", 17.0)];
        let rows = compare(&h);
        assert_eq!(rows.len(), 3);
        assert_eq!((rows[0].tag.as_str(), rows[0].mode.as_str(), rows[0].sessions, rows[0].all_fps), ("v0.2.0-beta.15", "normal", 2, Some(21.0)));
        assert_eq!(rows[1].mode, "rt-lite");
        assert_eq!(rows[2].tag, "v0.2.0-beta.9");
        assert_eq!(rows[0].errors, 2.0);
    }

    #[test]
    fn reports_hide_names_paths_and_identifiers() {
        // Built at run time: the source itself must hold no profile path or machine name.
        let users = |name: &str| format!("C:{0}Users{0}{name}", '\\');
        let machine = ["DESK", "TOP-ABC123"].concat();
        let secrets = vec![users("Pepe"), "Pepe".to_string(), machine.clone(), "D:\\Juegos\\GTA6".to_string()];
        let text = format!("log {}\\AppData\\x.log on {machine}, game d:\\juegos\\gta6\\a.exe, other {}\\y, id 0123456789abcdef0123, pepe said hi, fps 20.5", users("Pepe"), users("Ana"));
        let clean = sanitize(&text, &secrets);
        for bad in ["Pepe", "pepe", "DESKTOP", "Juegos", "juegos", "Ana", "0123456789abcdef0123"] {
            assert!(!clean.contains(bad), "{bad} left in {clean}");
        }
        assert!(clean.contains("fps 20.5"), "{clean}");
        assert!(clean.contains("C:\\Users\\<user>\\y"), "{clean}");
    }

    #[test]
    fn the_report_follows_the_issue_template() {
        let session = Session { tag: "v0.2.0-beta.15".into(), mode: "normal".into(), picture: "series-s-fsr".into(), when: 1, summary: summarize(LOG) };
        let pc = crate::advice::PcInfo { gpu: "AMD Radeon RX 9060 XT".into(), cpu: "Ryzen 5 3600X".into(), cores: 6, threads: 12, ..Default::default() };
        let settings = std::collections::BTreeMap::from([("VICTORY_MENU_FSR_QUALITY".to_string(), "quality".to_string())]);
        let text = report(&ReportInput { launcher: "0.1.5", session: Some(&session), pc: Some(&pc), settings: &settings, texture_room: 80, selected: "v0.2.0-beta.18", build: "znver2" }, &[]);
        for part in ["## Version / Versión", "v0.2.0-beta.15", "## PC / Equipo", "RX 9060 XT", "(6/12)", "## Mode / Modo", "FSR quality", "## Numbers / Cifras", "18.0", "Log errors / Errores en el registro: 1"] {
            assert!(text.contains(part), "{part} missing:\n{text}");
        }
    }

    #[test]
    fn should_give_the_same_summary_when_the_log_is_streamed() {
        // Windows line ends, a line that is not UTF-8 and one far longer than is looked at.
        let mut bytes = LOG.replace('\n', "\r\n").into_bytes();
        bytes.extend_from_slice(b"2026-11-30T21:15:11.000000Z  WARN x: \xff\xfe odd bytes\r\n");
        bytes.extend_from_slice(format!("2026-11-30T21:15:12.000000Z  WARN x: {} ERROR frame times: 9 frames, median 1.0 ms\n", "y".repeat(3 * LINE_MOST as usize)).as_bytes());
        let streamed = summarize_stream(std::io::BufReader::with_capacity(64, bytes.as_slice())).unwrap();
        let whole = summarize(LOG);
        assert_eq!(Summary { warnings: 0, ..streamed.clone() }, whole);
        // The long line counts once, by its level, and what is past the limit is not read as a line of its own.
        assert_eq!((streamed.warnings, streamed.errors), (2, 1));
    }

    #[test]
    fn should_count_errors_by_the_level_of_the_line_when_it_has_a_timestamp() {
        let log = "2026-11-30T21:10:00.000000Z  INFO x: the last start said ERROR twice\n2026-11-30T21:10:01.000000Z  WARN x: slow\n2026-11-30T21:10:02.000000Z ERROR x: failed\nno timestamp ERROR here\n";
        let s = summarize(log);
        assert_eq!((s.errors, s.warnings), (2, 1));
    }

    #[test]
    fn should_break_the_session_down_when_it_is_long_enough() {
        let mut log = String::new();
        // Ten world windows at 20 FPS, one slow one at 10 FPS, nine light ones at 40 FPS.
        for (i, (ms, draws)) in std::iter::repeat_n((50.0, 4000), 10).chain([(100.0, 4000)]).chain(std::iter::repeat_n((25.0, 800), 9)).enumerate() {
            log += &format!("2026-11-30T21:{:02}:{:02}.000000Z  INFO x: frame times: 100 frames, median {ms:.1} ms, p95 1, p99 1, longest 1; 1 over 100 ms,\n", i * 5 / 60, i * 5 % 60);
            log += &format!("2026-11-30T21:{:02}:{:02}.000100Z  INFO x: 20.0 fps, {draws} draws/frame\n", i * 5 / 60, i * 5 % 60);
        }
        let s = summarize(&log);
        assert_eq!((s.windows, s.world_windows, s.light_windows), (20, 11, 9));
        assert_eq!((s.world_fps, s.light_fps, s.all_fps), (Some(20.0), Some(40.0), Some(20.0)));
        // Nine windows of ten are above this: the 20 FPS ones, not the single slow one.
        assert_eq!(s.low_fps, Some(20.0));
        assert_eq!(summarize(LOG).low_fps, None);
    }

    #[test]
    fn should_call_a_run_better_or_worse_only_beyond_the_noise() {
        let run = |fps: f64, long: u32, errors: u32| Summary { all_fps: Some(fps), world_fps: Some(fps - 2.0), windows: 120, long_frames: long, errors, ..Default::default() };
        let d = delta(&run(22.0, 5, 3), &run(20.0, 25, 1));
        assert_eq!((d.all_fps, d.world_fps, d.light_fps, d.errors, d.verdict), (Some(2.0), Some(2.0), None, 2, "better"));
        // 120 windows are 10 minutes: 0.5 against 2.5 long frames a minute.
        assert_eq!(d.long_per_minute, Some(-2.0));
        assert_eq!(delta(&run(19.0, 0, 0), &run(20.0, 0, 0)).verdict, "worse");
        assert_eq!(delta(&run(20.5, 0, 0), &run(20.0, 0, 0)).verdict, "same");
        assert_eq!(delta(&Summary::default(), &run(20.0, 0, 0)).verdict, "");
    }

    /// A real runtime log (run with --ignored and VICTORY_TEST_LOG set to its path): streamed
    /// and read whole give the same summary.
    #[test]
    #[ignore]
    fn summarizes_a_real_log() {
        let path = std::env::var("VICTORY_TEST_LOG").expect("VICTORY_TEST_LOG");
        let started = std::time::Instant::now();
        let s = summarize_file(std::path::Path::new(&path)).unwrap();
        println!("{s:?} in {:?}", started.elapsed());
        assert!(s.windows > 0);
        assert_eq!(s, summarize(&String::from_utf8_lossy(&std::fs::read(path).unwrap())));
    }
}