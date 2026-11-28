//! Optional local IPC helper, isolated from rendering and title memory.
//! Uses the already required PowerShell 7 / .NET named-pipe implementation.
use std::process::{Child, Command, Stdio};

pub(crate) fn enabled(execute: bool, disabled: bool, process_setting: Option<&str>) -> bool {
    execute && !disabled && process_setting != Some("0")
}

pub(crate) struct Presence(Child);

impl Presence {
    #[cfg(windows)]
    pub(crate) fn start(disabled: bool) -> Option<Self> {
        use std::os::windows::process::CommandExt;
        let setting = std::env::var("VICTORY_DISCORD_PRESENCE").ok();
        if !enabled(true, disabled, setting.as_deref()) {
            return None;
        }
        // The script is embedded from reviewed source. Only this numeric PID
        // is substituted; no shell path, account data or title input is used.
        let script = format!(
            "& {{ {} }} -RuntimePid {}",
            include_str!("discord_presence.ps1"),
            std::process::id()
        );
        let child = Command::new("pwsh")
            .args(["-NoProfile", "-NonInteractive", "-Command", &script])
            .creation_flags(0x0800_0000) // CREATE_NO_WINDOW: owned background helper.
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
        match child {
            Ok(child) => {
                eprintln!(
                    "Discord Rich Presence: optional local helper started; acknowledgement recorded privately"
                );
                Some(Self(child))
            }
            Err(_) => {
                eprintln!("Discord Rich Presence unavailable; title continues");
                None
            }
        }
    }
}

impl Drop for Presence {
    fn drop(&mut self) {
        // No join/wait on the render or title thread. Closing the connection
        // clears the activity. The helper also watches for abrupt parent exit.
        let _ = self.0.kill();
    }
}

#[cfg(test)]
mod discord_presence_tests {
    #[test]
    fn presence_only_runs_for_enabled_title_execution() {
        for execute in [false, true] {
            for disabled in [false, true] {
                assert_eq!(
                    super::enabled(execute, disabled, None),
                    execute && !disabled
                );
                assert!(!super::enabled(execute, disabled, Some("0")));
            }
        }
    }
}
