// SPDX-License-Identifier: GPL-3.0-or-later
//! Play from a phone: the game runs on this PC, Sunshine (LizardByte, GPL-3.0,
//! installed by the player) sends the picture to the Moonlight app and the
//! phone's controls come back as a virtual gamepad. The launcher only looks
//! for Sunshine, adds one entry to it through Sunshine's own local API with
//! the login the player types (never saved), and starts the game for it with
//! `--play`, waiting until the game closes so the stream ends with it.
//! It installs nothing: no Sunshine, no driver.

use serde::Serialize;
use serde_json::{json, Value};
use std::path::Path;

/// Sunshine's own web interface and API, on this PC only.
const SUNSHINE_API: &str = "https://127.0.0.1:47990";
const SUNSHINE_PORT: u16 = 47990;
/// The entry the phone shows in Moonlight.
pub const APP_NAME: &str = "BY BOGDY AMD PORT PC EDITION";

#[derive(Serialize)]
pub struct MobileState {
    /// `sunshine.exe` in its usual folder.
    installed: bool,
    /// Its web interface answers on this PC (Sunshine is running).
    running: bool,
    /// The free ViGEmBus virtual gamepad driver is installed (Sunshine's paid driver is not looked for).
    vigem: bool,
    /// What Moonlight will start, for the player to see.
    command: String,
}

/// The folder Sunshine's installer uses.
fn sunshine_exe() -> Option<std::path::PathBuf> {
    let base = std::env::var_os("ProgramFiles")?;
    let p = Path::new(&base).join("Sunshine").join("sunshine.exe");
    p.is_file().then_some(p)
}

fn sunshine_listening() -> bool {
    let addr = std::net::SocketAddr::from(([127, 0, 0, 1], SUNSHINE_PORT));
    std::net::TcpStream::connect_timeout(&addr, std::time::Duration::from_millis(300)).is_ok()
}

/// The command line Sunshine runs: this launcher with `--play`, quoted.
pub fn play_command(launcher: &Path) -> String {
    format!("\"{}\" --play", launcher.display())
}

pub fn state(launcher: &Path) -> MobileState {
    MobileState {
        installed: sunshine_exe().is_some(),
        running: sunshine_listening(),
        vigem: crate::pcinfo::service_present("ViGEmBus"),
        command: play_command(launcher),
    }
}

/// The app entry as Sunshine's `POST /api/apps` takes it: not detached, so
/// the stream ends when `--play` returns, that is when the game closes.
pub fn app_entry(command: &str, index: i64) -> Value {
    json!({
        "name": APP_NAME,
        "output": "",
        "cmd": command,
        "index": index,
        "exclude-global-prep-cmd": false,
        "elevated": false,
        "auto-detach": true,
        "wait-all": true,
        "exit-timeout": 5,
        "prep-cmd": [],
        "detached": [],
        "image-path": ""
    })
}

/// Where our entry already is in Sunshine's list (`GET /api/apps`), to update it instead of adding a second.
pub fn existing_index(list: &Value) -> Option<i64> {
    list.get("apps")?.as_array()?.iter().position(|a| a.get("name").and_then(Value::as_str) == Some(APP_NAME)).map(|i| i as i64)
}

/// A login worth sending: not empty, no line breaks, not huge.
pub fn login_ok(user: &str, pass: &str) -> bool {
    let fine = |s: &str| !s.is_empty() && s.len() <= 256 && !s.chars().any(char::is_control);
    fine(user) && fine(pass)
}

/// Sunshine's certificate is its own, made on this PC; the address is fixed to
/// 127.0.0.1, so the request never leaves the PC.
fn local_client() -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .danger_accept_invalid_certs(true)
        .no_proxy()
        .timeout(std::time::Duration::from_secs(10))
        .build()
        .map_err(|e| e.to_string())
}

fn answer_error(status: reqwest::StatusCode) -> String {
    match status.as_u16() {
        401 | 403 => "mobile.badLogin".into(),
        _ => format!("Sunshine: HTTP {}", status.as_u16()),
    }
}

/// Adds (or updates) the "BY BOGDY AMD PORT PC EDITION" entry in Sunshine.
pub async fn add_to_sunshine(user: &str, pass: &str, command: &str) -> Result<(), String> {
    if !login_ok(user, pass) {
        return Err("mobile.noLogin".into());
    }
    if !sunshine_listening() {
        return Err("mobile.notRunning".into());
    }
    let c = local_client()?;
    let r = c.get(format!("{SUNSHINE_API}/api/apps")).basic_auth(user, Some(pass)).send().await.map_err(|e| e.to_string())?;
    if !r.status().is_success() {
        return Err(answer_error(r.status()));
    }
    let list: Value = r.json().await.map_err(|e| e.to_string())?;
    let entry = app_entry(command, existing_index(&list).unwrap_or(-1));
    let r = c.post(format!("{SUNSHINE_API}/api/apps")).basic_auth(user, Some(pass)).json(&entry).send().await.map_err(|e| e.to_string())?;
    if !r.status().is_success() {
        return Err(answer_error(r.status()));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_quote_the_launcher_path_and_ask_for_play() {
        let p = Path::new(r"D:\Games\VIctory Bogdy\VIctory-Bogdy-Launcher.exe");
        assert_eq!(play_command(p), r#""D:\Games\VIctory Bogdy\VIctory-Bogdy-Launcher.exe" --play"#);
    }

    #[test]
    fn should_make_an_entry_that_is_not_detached() {
        let e = app_entry("\"x.exe\" --play", -1);
        assert_eq!(e["name"], APP_NAME);
        assert_eq!(e["cmd"], "\"x.exe\" --play");
        assert_eq!(e["index"], -1);
        assert_eq!(e["detached"], json!([]));
        assert_eq!(e["elevated"], false);
    }

    #[test]
    fn should_find_our_entry_to_update_it() {
        let list = json!({"apps": [{"name": "Desktop"}, {"name": "Steam Big Picture"}, {"name": APP_NAME}]});
        assert_eq!(existing_index(&list), Some(2));
        assert_eq!(existing_index(&json!({"apps": [{"name": "Desktop"}]})), None);
        assert_eq!(existing_index(&json!({})), None);
    }

    #[test]
    fn should_refuse_an_empty_or_odd_login() {
        assert!(login_ok("bogdy", "secret"));
        assert!(!login_ok("", "secret"));
        assert!(!login_ok("bogdy", ""));
        assert!(!login_ok("bo\ngdy", "secret"));
        assert!(!login_ok("bogdy", &"x".repeat(300)));
    }

    #[test]
    fn should_tell_a_wrong_login_apart() {
        assert_eq!(answer_error(reqwest::StatusCode::UNAUTHORIZED), "mobile.badLogin");
        assert_eq!(answer_error(reqwest::StatusCode::INTERNAL_SERVER_ERROR), "Sunshine: HTTP 500");
    }
}
