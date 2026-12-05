// SPDX-License-Identifier: GPL-3.0-or-later
//! The settings file the F1 menu and the launcher share
//! (`%LOCALAPPDATA%\VIctoryBogdy\amd-settings.txt`, `KEY=value` lines).
//!
//! One table says which keys and values exist: the `$menuAllowed` block of a
//! version's own `scripts/PLAY_AMD.ps1`, which is what that version applies at
//! each start (the runtime's F1 menu is tied to it by a test of its own). The
//! launcher reads it from the chosen version, so the settings page offers what
//! that version takes; its built-in table is the same block of the script it
//! was built beside.
//!
//! A save changes only the keys it is given: every other line of the file
//! stays, also keys and values this launcher does not know (a newer F1 menu's).

use std::collections::BTreeMap;

/// Keys and the values each takes, in the script's order.
pub type Table = Vec<(String, Vec<String>)>;

const MOST_LINES: usize = 200;

fn key_ok(key: &str) -> bool {
    key.len() <= 48 && key.strip_prefix("VICTORY_").is_some_and(|r| !r.is_empty() && r.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_'))
}

fn value_ok(value: &str) -> bool {
    value.len() <= 32 && value.chars().all(|c| c.is_ascii_alphanumeric() || "._-".contains(c))
}

/// The `$menuAllowed = [ordered]@{ KEY = @('a','b'); ... }` block of a `PLAY_AMD.ps1`;
/// empty for a script without one. Anything that is not a plain key with plain quoted
/// values is left out.
pub fn table_of_script(script: &str) -> Table {
    let head = "$menuAllowed = [ordered]@{";
    let Some(at) = script.find(head) else { return Table::new() };
    let mut out = Table::new();
    for line in script[at + head.len()..].lines().take(64) {
        let line = line.split('#').next().unwrap_or_default();
        if line.trim() == "}" {
            break;
        }
        for entry in line.split(';') {
            let Some((key, list)) = entry.split_once('=') else { continue };
            let key = key.trim();
            let Some(list) = list.trim().strip_prefix("@(").and_then(|l| l.strip_suffix(')')) else { continue };
            let values: Option<Vec<String>> = list
                .split(',')
                .map(|v| v.trim().strip_prefix('\'').and_then(|v| v.strip_suffix('\'')).filter(|v| value_ok(v)).map(str::to_string))
                .collect();
            let Some(values) = values else { continue };
            if key_ok(key) && !values.is_empty() && !out.iter().any(|(k, _)| k == key) {
                out.push((key.to_string(), values));
            }
        }
    }
    out
}

pub fn table_of(fixed: &[(&str, &[&str])]) -> Table {
    fixed.iter().map(|(k, vs)| ((*k).to_string(), vs.iter().map(|v| (*v).to_string()).collect())).collect()
}

pub fn allows(table: &Table, key: &str, value: &str) -> bool {
    table.iter().any(|(k, vs)| k == key && vs.iter().any(|v| v == value))
}

/// Every `VICTORY_...=value` line of the file, in its order; a key written twice
/// keeps its place and takes its last value (as `PLAY_AMD.ps1` reads it).
pub fn lines_of(text: &str) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    for line in text.lines().take(MOST_LINES) {
        let Some((k, v)) = line.split_once('=') else { continue };
        let (k, v) = (k.trim().trim_start_matches('\u{feff}'), v.trim());
        if !key_ok(k) || v.len() > 64 || v.chars().any(char::is_control) {
            continue;
        }
        match out.iter_mut().find(|(key, _)| key == k) {
            Some(slot) => slot.1 = v.to_string(),
            None => out.push((k.to_string(), v.to_string())),
        }
    }
    out
}

/// The saved choices one of `tables` takes (what the settings page shows).
pub fn known(text: &str, tables: &[&Table]) -> BTreeMap<String, String> {
    lines_of(text).into_iter().filter(|(k, v)| tables.iter().any(|t| allows(t, k, v))).collect()
}

/// The file's text with `changes` put over it. A change must be a key and value one of
/// `tables` takes; every other line of the file is kept as it is.
pub fn merged(text: &str, changes: &BTreeMap<String, String>, tables: &[&Table]) -> Result<String, String> {
    let mut lines = lines_of(text);
    for (key, value) in changes {
        if !tables.iter().any(|t| allows(t, key, value)) {
            return Err(format!("{key}: value not allowed"));
        }
        match lines.iter_mut().find(|(k, _)| k == key) {
            Some(slot) => slot.1 = value.clone(),
            None => lines.push((key.clone(), value.clone())),
        }
    }
    let mut out = String::from("# Saved by the F1 menu or the VIctory Bogdy launcher; applied at every start (an empty value: unset).\n");
    for (k, v) in lines {
        out.push_str(&format!("{k}={v}\n"));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCRIPT: &str = include_str!("../../../scripts/PLAY_AMD.ps1");

    fn map(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
        pairs.iter().map(|(k, v)| ((*k).to_string(), (*v).to_string())).collect()
    }

    #[test]
    fn should_read_the_scripts_table_when_it_has_one() {
        let table = table_of_script(SCRIPT);
        assert!(allows(&table, "VICTORY_MENU_PICTURE", "series-s-fsr"));
        assert!(allows(&table, "VICTORY_MOUSE_SENSITIVITY", "1.5"));
        assert!(allows(&table, "VICTORY_KEY_A", "") && allows(&table, "VICTORY_PAD_Y", "X"));
        assert!(!allows(&table, "VICTORY_MENU_PICTURE", "8k"));
        assert!(table_of_script("param([string]$GameDirectory)").is_empty());
    }

    #[test]
    fn should_leave_out_entries_that_are_not_plain_when_reading_a_table() {
        let script = "$menuAllowed = [ordered]@{\n  VICTORY_A = @('1','two'); VICTORY_B = @('', '0') # note; x = @('1')\n  other = @('1')\n  VICTORY_C = @('a b')\n  VICTORY_D = @($env:X)\n}\nVICTORY_E = @('1')\n";
        let table = table_of_script(script);
        assert_eq!(table, vec![("VICTORY_A".to_string(), vec!["1".to_string(), "two".to_string()]), ("VICTORY_B".to_string(), vec![String::new(), "0".to_string()])]);
    }

    #[test]
    fn should_keep_unknown_keys_and_values_when_saving_one_setting() {
        let table = table_of_script(SCRIPT);
        // What an F1 menu newer than this launcher may have saved, with Windows line ends.
        let file = "# Saved by the F1 menu\r\nVICTORY_MENU_PICTURE=series-s\r\nVICTORY_NEW_THING=7\r\nVICTORY_MOUSE_CAPTURE=later\r\nVICTORY_KEY_A=32\r\n";
        let text = merged(file, &map(&[("VICTORY_FPS_LINE", "0"), ("VICTORY_MENU_PICTURE", "series-x")]), &[&table]).unwrap();
        let lines: Vec<&str> = text.lines().skip(1).collect();
        assert_eq!(lines, ["VICTORY_MENU_PICTURE=series-x", "VICTORY_NEW_THING=7", "VICTORY_MOUSE_CAPTURE=later", "VICTORY_KEY_A=32", "VICTORY_FPS_LINE=0"]);
        // The page shows only what the table takes.
        let shown = known(&text, &[&table]);
        assert_eq!(shown, map(&[("VICTORY_MENU_PICTURE", "series-x"), ("VICTORY_KEY_A", "32"), ("VICTORY_FPS_LINE", "0")]));
    }

    #[test]
    fn should_refuse_a_value_no_table_takes_when_saving() {
        let table = table_of_script(SCRIPT);
        assert!(merged("", &map(&[("VICTORY_MENU_PICTURE", "8k")]), &[&table]).is_err());
        assert!(merged("", &map(&[("VICTORY_HOME", "x")]), &[&table]).is_err());
        // A value the chosen version does not take yet, but the launcher's own table does.
        let newer: Table = vec![("VICTORY_FPS_CAP".to_string(), vec![String::new(), "60".to_string()])];
        assert!(merged("", &map(&[("VICTORY_FPS_CAP", "60")]), &[&table, &newer]).is_ok());
    }

    #[test]
    fn should_take_the_last_value_when_a_key_is_written_twice() {
        assert_eq!(lines_of("VICTORY_PANEL=0\nnot a setting\nPATH=x\nVICTORY_PANEL=1\n"), vec![("VICTORY_PANEL".to_string(), "1".to_string())]);
    }
}
