//! Optional local IPC helper, isolated from rendering and title memory.
//! Uses the already required PowerShell 7 / .NET named-pipe implementation.
use std::process::{Child, Command, Stdio};

pub(crate) fn enabled(execute: bool, disabled: bool, process_setting: Option<&str>) -> bool {
    execute && !disabled && process_setting != Some("0")
}

/// PowerShell 7 by absolute path from `path` (the PATH value): the first
/// absolute entry holding `pwsh.exe` (a file or the Store's execution alias,
/// a reparse point: `present`), never the runtime's own folder `own_dir` nor a
/// relative entry. A bare `pwsh` is looked for in the executable's folder
/// first, where a file left beside an extracted release would run instead.
pub(crate) fn find_pwsh(
    path: Option<&std::ffi::OsStr>,
    own_dir: Option<&std::path::Path>,
    present: impl Fn(&std::path::Path) -> bool,
) -> Option<std::path::PathBuf> {
    let same = |a: &std::path::Path, b: &std::path::Path| {
        let norm = |p: &std::path::Path| {
            p.to_string_lossy()
                .trim_end_matches(['\\', '/'])
                .to_ascii_lowercase()
        };
        norm(a) == norm(b)
    };
    std::env::split_paths(path?)
        .filter(|dir| dir.is_absolute())
        .filter(|dir| own_dir.is_none_or(|own| !same(dir, own)))
        .map(|dir| dir.join("pwsh.exe"))
        .find(|candidate| present(candidate))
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
        let own_dir = std::env::current_exe()
            .ok()
            .and_then(|exe| exe.parent().map(std::path::Path::to_path_buf));
        let Some(pwsh) = find_pwsh(
            std::env::var_os("PATH").as_deref(),
            own_dir.as_deref(),
            |p| std::fs::symlink_metadata(p).is_ok(),
        ) else {
            eprintln!(
                "Discord Rich Presence unavailable (PowerShell 7 not found on PATH); title continues"
            );
            return None;
        };
        let child = Command::new(pwsh)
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

    /// PowerShell is found by absolute path on PATH, never in the runtime's
    /// own folder (however it is spelled) nor through a relative entry.
    #[test]
    fn presence_helper_never_runs_a_pwsh_beside_the_runtime() {
        use std::path::{Path, PathBuf};
        let own = Path::new(r"D:\Games\victory-beta7");
        let path = std::env::join_paths([
            r"D:\Games\victory-beta7\",
            r"d:\games\VICTORY-BETA7",
            ".",
            r"tools",
            r"E:\Profile\Microsoft\WindowsApps",
            r"C:\Program Files\PowerShell\7",
        ])
        .expect("join");
        let everywhere = |_: &Path| true;
        assert_eq!(
            super::find_pwsh(Some(&path), Some(own), everywhere),
            Some(PathBuf::from(r"E:\Profile\Microsoft\WindowsApps\pwsh.exe"))
        );
        let only_installed = |p: &Path| p.starts_with(r"C:\Program Files");
        assert_eq!(
            super::find_pwsh(Some(&path), Some(own), only_installed),
            Some(PathBuf::from(r"C:\Program Files\PowerShell\7\pwsh.exe"))
        );
        let only_beside = |p: &Path| p.starts_with(r"D:\Games");
        assert_eq!(super::find_pwsh(Some(&path), Some(own), only_beside), None);
        assert_eq!(super::find_pwsh(None, Some(own), everywhere), None);
    }
}
