//! A run ended from outside through the console (its window closed, Ctrl+C,
//! Ctrl+Break, log-off, shut-down) leaves no crash report and no Windows
//! event: the system ends the process a few seconds after the handler
//! returns. v1.0.1-test run 20261206-025430 stopped mid-log with nothing
//! anywhere; this names that case in the run's log and in `crashes.log`,
//! so "silent" deaths tell an outside close from a fault.

/// What a console control event is called in the log.
fn event_name(ctrl: u32) -> &'static str {
    match ctrl {
        0 => "Ctrl+C",
        1 => "Ctrl+Break",
        2 => "the console window closed",
        5 => "the user logged off",
        6 => "the system shutting down",
        _ => "an unknown console event",
    }
}

#[cfg(windows)]
unsafe extern "system" fn on_ctrl(ctrl: u32) -> windows_sys::core::BOOL {
    let what = event_name(ctrl);
    tracing::warn!(event = ctrl, "process: ended from outside through the console ({what})");
    bogdy_loader::log_crash(&format!(
        "bogdy: the process is ended from outside through the console ({what}, event {ctrl}); not a crash"
    ));
    // Not handled: the system's own handler ends the process as before.
    0
}

/// Installs the handler (once per run, before the title starts).
pub(crate) fn watch() {
    #[cfg(windows)]
    {
        // SAFETY: registers a handler that only logs; it does not unregister
        // anything and keeps the default handler after it.
        let added = unsafe { windows_sys::Win32::System::Console::SetConsoleCtrlHandler(Some(on_ctrl), 1) };
        if added == 0 {
            tracing::debug!("process: no console control handler (console closes are not named in the log)");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::event_name;

    #[test]
    fn should_name_console_close_when_event_is_2() {
        assert_eq!(event_name(2), "the console window closed");
        assert_eq!(event_name(0), "Ctrl+C");
        assert_eq!(event_name(42), "an unknown console event");
    }
}
