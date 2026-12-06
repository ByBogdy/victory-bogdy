// SPDX-License-Identifier: GPL-3.0-or-later
//! Test-only guard: every Tauri API the window's script uses has its permission in the capability,
//! and no browser dialog (confirm/alert/prompt) is left. Launcher 0.4.0 used `confirm()`, which the
//! dialog plugin routes to `plugin:dialog|message` (not granted, so it failed) and turns into a
//! promise (so a bare `if (!confirm(..))` never stopped anything).

const CAPABILITY: &str = include_str!("../capabilities/default.json");
const APP_JS: &str = include_str!("../../ui/app.js");
const INDEX_HTML: &str = include_str!("../../ui/index.html");

/// What the script may call and the permission each one needs. Any `T.<ns>.<fn>` not listed fails
/// the test, so a new API cannot be used without deciding its permission here.
const API_PERMISSIONS: &[(&str, &[&str])] = &[
    ("T.core.invoke", &["core:default"]),
    ("T.event.listen", &["core:default"]),
    ("T.window.getCurrentWindow", &["core:default"]),
    ("T.dialog.open", &["dialog:allow-open"]),
    ("T.dialog.save", &["dialog:allow-save"]),
    // ask/confirm/message all reach `plugin:dialog|message`; allow-ask/allow-confirm are its aliases.
    ("T.dialog.confirm", &["dialog:allow-message", "dialog:allow-confirm", "dialog:allow-ask"]),
    ("T.dialog.ask", &["dialog:allow-message", "dialog:allow-ask", "dialog:allow-confirm"]),
    ("T.dialog.message", &["dialog:allow-message"]),
    ("win.minimize(", &["core:window:allow-minimize"]),
    ("win.toggleMaximize(", &["core:window:allow-toggle-maximize"]),
    ("win.close(", &["core:window:allow-close"]),
];

fn granted() -> Vec<String> {
    let v: serde_json::Value = serde_json::from_str(CAPABILITY).expect("capability JSON");
    v["permissions"]
        .as_array()
        .expect("permissions array")
        .iter()
        .filter_map(|p| p.as_str().map(str::to_owned))
        .collect()
}

/// The script without whole-line `//` comments (they may name the forbidden calls on purpose).
fn code_lines(src: &str) -> impl Iterator<Item = (usize, &str)> {
    src.lines().enumerate().filter(|(_, l)| !l.trim_start().starts_with("//")).map(|(i, l)| (i + 1, l))
}

/// Byte offsets where `name(` is called as a free function (not `x.name(` and not `othername(`).
fn free_calls(line: &str, name: &str) -> Vec<usize> {
    let needle = format!("{name}(");
    line.match_indices(&needle)
        .map(|(i, _)| i)
        .filter(|&i| {
            let before = line[..i].chars().next_back();
            !matches!(before, Some(c) if c.is_alphanumeric() || c == '_' || c == '$' || c == '.')
        })
        .collect()
}

#[test]
fn every_tauri_api_the_ui_uses_is_granted_by_the_capability() {
    let granted = granted();
    let mut missing = Vec::new();
    for (api, perms) in API_PERMISSIONS {
        if APP_JS.contains(api) && !perms.iter().any(|p| granted.iter().any(|g| g == p)) {
            missing.push(format!("{api} needs one of {perms:?}"));
        }
    }
    if INDEX_HTML.contains("data-tauri-drag-region") && !granted.iter().any(|g| g == "core:window:allow-start-dragging") {
        missing.push("data-tauri-drag-region needs core:window:allow-start-dragging".into());
    }
    assert!(missing.is_empty(), "capabilities/default.json lacks: {missing:#?}");
}

#[test]
fn the_ui_uses_no_unlisted_tauri_api() {
    let mut unknown = Vec::new();
    for (n, line) in code_lines(APP_JS) {
        for (i, _) in line.match_indices("T.") {
            if i > 0 && line[..i].chars().next_back().is_some_and(|c| c.is_alphanumeric() || c == '_' || c == '.') {
                continue;
            }
            let rest = &line[i..];
            let end = rest.find(|c: char| !(c.is_alphanumeric() || c == '.' || c == '_')).unwrap_or(rest.len());
            let api = rest[..end].trim_end_matches('.');
            if api.matches('.').count() >= 2 && !API_PERMISSIONS.iter().any(|(a, _)| *a == api) {
                unknown.push(format!("app.js:{n}: {api}"));
            }
        }
        if line.contains("plugin:") {
            unknown.push(format!("app.js:{n}: direct plugin command"));
        }
    }
    assert!(unknown.is_empty(), "add these to API_PERMISSIONS with their permission: {unknown:#?}");
}

#[test]
fn the_ui_uses_no_browser_dialogs() {
    let mut found = Vec::new();
    for (n, line) in code_lines(APP_JS) {
        for name in ["confirm", "alert", "prompt"] {
            if !free_calls(line, name).is_empty() || line.contains(&format!("window.{name}(")) {
                found.push(format!("app.js:{n}: {name}()"));
            }
        }
    }
    assert!(found.is_empty(), "use ask()/askText() instead: {found:#?}");
}

#[test]
fn every_question_is_awaited() {
    // ask() is async: without await the promise is truthy and the question never stops anything.
    let mut bare = Vec::new();
    for (n, line) in code_lines(APP_JS) {
        for i in free_calls(line, "ask") {
            let before = line[..i].trim_end();
            if !(before.ends_with("await") || before.ends_with("function")) {
                bare.push(format!("app.js:{n}"));
            }
        }
    }
    assert!(bare.is_empty(), "ask() without await: {bare:#?}");
}

#[test]
fn the_guards_catch_the_040_mistakes() {
    assert_eq!(free_calls("if (!confirm(t('x'))) return;", "confirm").len(), 1);
    assert!(free_calls("T.dialog.confirm(m)", "confirm").is_empty());
    assert_eq!(free_calls("  if (!ask(t('x'))) return;", "ask").len(), 1);
    assert!(free_calls("await askText(x)", "ask").is_empty());
    assert!(code_lines("// confirm(x)\nalert(1)").all(|(n, _)| n == 2));
}
