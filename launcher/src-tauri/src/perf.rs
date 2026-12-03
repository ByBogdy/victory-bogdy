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

pub fn parse_windows(log: &str) -> (Vec<Window>, u32) {
    let mut windows: Vec<Window> = Vec::new();
    let mut errors = 0;
    for line in log.lines() {
        let line = strip_ansi(line);
        let line = line.as_ref();
        if line.contains(" ERROR ") {
            errors += 1;
        }
        if let Some(at) = line.find("frame times: ") {
            let text = &line[at..];
            let frames = number_after(text, "frame times:").and_then(|n| n.parse().ok());
            let median = number_after(text, "median").and_then(|n| n.parse().ok());
            let (Some(frames), Some(median_ms)) = (frames, median) else { continue };
            let over_100 = number_before(text, " over 100 ms").map_or(0, |n| n as u32);
            windows.push(Window { frames, median_ms, over_100, draws: None, seconds: seconds_of(line) });
        } else if line.contains(" draws/frame") {
            if let Some(w) = windows.last_mut().filter(|w| w.draws.is_none()) {
                w.draws = number_before(line, " draws/frame");
            }
        }
    }
    (windows, errors)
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

pub fn summarize(log: &str) -> Summary {
    let (windows, errors) = parse_windows(log);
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
    let light = played.iter().filter(|w| w.draws.is_some_and(|d| d <= LIGHT_DRAWS)).map(fps).collect();
    let world = played.iter().filter(|w| w.draws.is_some_and(|d| d > LIGHT_DRAWS)).map(fps).collect();
    let minutes = match (windows.first().and_then(|w| w.seconds), windows.last().and_then(|w| w.seconds)) {
        (Some(a), Some(b)) => f64::from((b + 86_400 - a) % 86_400) / 60.0,
        _ => 0.0,
    };
    Summary {
        light_fps: median(light),
        world_fps: median(world),
        all_fps: median(played.iter().map(fps).collect()),
        windows: played.len() as u32,
        long_frames: played.iter().map(|w| w.over_100).sum(),
        errors,
        minutes: (minutes * 10.0).round() / 10.0,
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

    /// A real runtime log (run with --ignored and VICTORY_TEST_LOG set to its path).
    #[test]
    #[ignore]
    fn summarizes_a_real_log() {
        let path = std::env::var("VICTORY_TEST_LOG").expect("VICTORY_TEST_LOG");
        let s = summarize(&String::from_utf8_lossy(&std::fs::read(path).unwrap()));
        println!("{s:?}");
        assert!(s.windows > 0);
    }
}