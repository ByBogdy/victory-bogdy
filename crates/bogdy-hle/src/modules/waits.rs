//! The title's `Sleep`, passed to the host with the call's place in the
//! title noted for the frame's waits (`bogdy_gpu::framewaits`): its
//! polls sleep where its render thread ends a frame and where one of its
//! pools has run out, and only the place tells those apart.
//!
//! The optional `BOGDY_WAIT_SPIN_US` setting lets all title-imported non-alertable single-object waits poll briefly
//! before blocking; it has no caller-RVA filter. It is off by default; see the FAQ before enabling it.
//! `BOGDY_WAIT_SPIN_CHEAP` (default on; `=0` the V1.5 spin) makes that spin
//! poll every ~16 us and read the clock once per run of spin hints.
#![allow(non_snake_case)]

use std::hint::spin_loop;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::{HANDLE, WAIT_TIMEOUT};
use windows_sys::Win32::System::Threading::{
    SwitchToThread, WaitForSingleObject as host_wait_for_single_object,
    WaitForSingleObjectEx as host_wait_for_single_object_ex,
};

use super::waitstats::Api;
use crate::{HleModule, hle_export, runtime};

/// `Sleep(ms)`: the return address is the place, and it is on the stack
/// only here, before any frame of ours.
#[unsafe(naked)]
extern "system" fn Sleep(_ms: u32) {
    core::arch::naked_asm!("mov rdx, [rsp]", "jmp {from}", from = sym sleep_from)
}

/// `Sleep(ms)` called from `caller`.
extern "system" fn sleep_from(ms: u32, caller: usize) {
    // An offset past the image's end is a caller above the title, and
    // reads as one.
    let place = runtime::main_image()
        .and_then(|base| caller.checked_sub(base))
        .unwrap_or(0);
    bogdy_gpu::framewaits::title_sleep(place, ms, || match (ms, sleep0()) {
        // SAFETY: plain yield.
        (0, Sleep0::Switch) => unsafe {
            SwitchToThread();
        },
        (0, Sleep0::Micros(us)) => wait_micros(us),
        // SAFETY: plain wait.
        _ => unsafe { windows_sys::Win32::System::Threading::Sleep(ms) },
    });
}

/// What the title's `Sleep(0)` does (`BOGDY_SLEEP0`, default `host` = V1.8).
/// Its render thread spins on `Sleep(0)` where it ends a frame; the host's
/// `Sleep(0)` gives the processor only to a ready thread of the same priority
/// or above, so on 6 cores a high-priority spinner can keep it from the
/// title's lower-priority workers that the frame waits for.
/// - `host`: the host's `Sleep(0)`.
/// - `switch`: `SwitchToThread`, any ready thread on this processor, of any
///   priority; the spin goes on at once when none is.
/// - 1 to 1000: waits that many microseconds on a high-resolution timer.
///
/// The idea is from the anxity-stack Zen 3 performance fork upstream.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Sleep0 {
    Host,
    Switch,
    Micros(u32),
}

fn sleep0() -> Sleep0 {
    static ZERO: OnceLock<Sleep0> = OnceLock::new();
    *ZERO.get_or_init(|| {
        let value = std::env::var("BOGDY_SLEEP0").unwrap_or_default();
        let zero = parse_sleep0(&value);
        if zero != Sleep0::Host {
            tracing::info!("title Sleep(0): BOGDY_SLEEP0={value:?} -> {zero:?}");
            bogdy_gpu::v12::note("SLEEP0", format!("{zero:?}"));
        }
        zero
    })
}

fn parse_sleep0(value: &str) -> Sleep0 {
    match value.trim().to_ascii_lowercase().as_str() {
        "" | "host" | "0" | "off" => Sleep0::Host,
        "switch" | "1" | "on" => Sleep0::Switch,
        other => match other.parse::<u32>() {
            Ok(us @ 2..=1000) => Sleep0::Micros(us),
            _ => {
                tracing::warn!("BOGDY_SLEEP0={other:?} is not host, switch or 2 to 1000 microseconds: host");
                Sleep0::Host
            }
        },
    }
}

thread_local! {
    /// This thread's high-resolution timer for [`Sleep0::Micros`] (null: not made yet).
    static SLEEP0_TIMER: std::cell::Cell<HANDLE> = const { std::cell::Cell::new(std::ptr::null_mut()) };
}

/// Waits `us` microseconds on this thread's high-resolution timer; the
/// host's `Sleep(0)` where none can be made.
fn wait_micros(us: u32) {
    use windows_sys::Win32::System::Threading::{
        CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, CreateWaitableTimerExW, INFINITE, SetWaitableTimer, TIMER_ALL_ACCESS,
    };
    SLEEP0_TIMER.with(|timer| {
        let mut handle = timer.get();
        if handle.is_null() {
            // SAFETY: plain call; a null result is handled.
            handle = unsafe {
                CreateWaitableTimerExW(
                    std::ptr::null(),
                    std::ptr::null(),
                    CREATE_WAITABLE_TIMER_HIGH_RESOLUTION,
                    TIMER_ALL_ACCESS,
                )
            };
            if handle.is_null() {
                // SAFETY: plain wait.
                return unsafe { windows_sys::Win32::System::Threading::Sleep(0) };
            }
            timer.set(handle);
        }
        // Relative due time in 100 ns units.
        let due: i64 = -(i64::from(us) * 10);
        // SAFETY: the handle is this thread's live timer.
        unsafe {
            if SetWaitableTimer(handle, &due, 0, None, std::ptr::null(), 0) != 0 {
                host_wait_for_single_object(handle, INFINITE);
            } else {
                windows_sys::Win32::System::Threading::Sleep(0);
            }
        }
    });
}

#[cfg(test)]
#[test]
fn should_keep_host_sleep0_unless_switch_or_micros_asked() {
    assert_eq!(parse_sleep0(""), Sleep0::Host);
    assert_eq!(parse_sleep0("host"), Sleep0::Host);
    assert_eq!(parse_sleep0("0"), Sleep0::Host);
    assert_eq!(parse_sleep0(" Switch "), Sleep0::Switch);
    assert_eq!(parse_sleep0("1"), Sleep0::Switch);
    assert_eq!(parse_sleep0("50"), Sleep0::Micros(50));
    assert_eq!(parse_sleep0("1000"), Sleep0::Micros(1000));
    assert_eq!(parse_sleep0("5000"), Sleep0::Host);
    assert_eq!(parse_sleep0("fast"), Sleep0::Host);
}

/// Maximum spin window accepted from the environment. Longer windows
/// have already shown diminishing returns and can steal time from workers.
const MAX_WAIT_SPIN_US: u32 = 200;

/// Poll cadence while the title's wait is in its short spin window.
const WAIT_POLL_INTERVAL: Duration = Duration::from_micros(1);

/// Poll cadence of the cheap spin (`BOGDY_WAIT_SPIN_CHEAP`, default on):
/// each `wait(0)` is a real syscall, so the cheap spin makes one every
/// ~16 us instead of every 1 us.
const CHEAP_POLL_INTERVAL: Duration = Duration::from_micros(16);

/// The cheap spin reads the clock (QueryPerformanceCounter) once per this
/// many `spin_loop` hints instead of on every one.
const CHEAP_SPINS_PER_CLOCK_READ: u32 = 32;

/// `BOGDY_WAIT_SPIN_CHEAP`: `0` keeps the V1.5 spin (a poll every 1 us and a
/// clock read every iteration); anything else, or unset, the cheap one.
fn parse_wait_spin_cheap(raw: Option<&str>) -> bool {
    raw.is_none_or(|value| value.trim() != "0")
}

/// The spin's form is fixed at first use, like its window.
fn wait_spin_cheap() -> bool {
    static CHEAP: OnceLock<bool> = OnceLock::new();
    *CHEAP.get_or_init(|| parse_wait_spin_cheap(std::env::var("BOGDY_WAIT_SPIN_CHEAP").ok().as_deref()))
}

/// Parse the opt-in spin window, keeping malformed values and unset values off.
fn parse_wait_spin_us(raw: Option<&str>) -> u32 {
    raw.and_then(|value| value.trim().parse::<u32>().ok())
        .unwrap_or(0)
        .min(MAX_WAIT_SPIN_US)
}

/// The spin window is fixed at module initialization, before title imports are resolved.
fn wait_spin_us() -> u32 {
    static SPIN_US: OnceLock<u32> = OnceLock::new();
    *SPIN_US.get_or_init(|| {
        let raw = std::env::var("BOGDY_WAIT_SPIN_US").ok();
        let requested = raw
            .as_deref()
            .and_then(|value| value.trim().parse::<u32>().ok());
        let spin_us = parse_wait_spin_us(raw.as_deref());

        if let Some(requested) = requested {
            if requested > MAX_WAIT_SPIN_US {
                tracing::warn!(
                    requested_us = requested,
                    max_us = MAX_WAIT_SPIN_US,
                    "BOGDY_WAIT_SPIN_US was clamped"
                );
            }
        } else if raw.is_some() {
            tracing::warn!("invalid BOGDY_WAIT_SPIN_US; wait polling remains disabled");
        }

        if spin_us != 0 {
            tracing::info!(
                spin_us,
                "opt-in title wait polling enabled (non-alertable single-object waits)"
            );
        }
        spin_us
    })
}

/// Poll a waitable object briefly before making the requested blocking wait.
///
/// A zero-timeout wait is not a peek: if the object is signaled, the call
/// performs the normal acquisition/auto-reset and that result belongs to
/// the caller. Only WAIT_TIMEOUT is safe to retry. If the object is signaled
/// after the last poll, it remains signaled for the final blocking wait.
///
/// A finite timeout can be extended by the spin window plus one in-flight poll;
/// INFINITE remains infinite because internal WAIT_TIMEOUT results are never returned.
#[inline]
fn wait_with_spin(timeout_ms: u32, spin_us: u32, wait: impl FnMut(u32) -> u32) -> u32 {
    spin_then_wait(timeout_ms, spin_us, wait_spin_cheap(), wait)
}

/// [`wait_with_spin`] with the spin's form explicit (`cheap`: see
/// `BOGDY_WAIT_SPIN_CHEAP`). Both forms keep the same contract: the first
/// poll always happens, only WAIT_TIMEOUT is retried, and the last wait
/// carries the caller's timeout.
#[inline]
fn spin_then_wait(timeout_ms: u32, spin_us: u32, cheap: bool, mut wait: impl FnMut(u32) -> u32) -> u32 {
    if timeout_ms == 0 || spin_us == 0 {
        return wait(timeout_ms);
    }
    if cheap {
        return cheap_spin_then_wait(timeout_ms, spin_us, wait);
    }

    let deadline = Instant::now() + Duration::from_micros(u64::from(spin_us));
    let mut first_poll = true;
    loop {
        if !first_poll && Instant::now() >= deadline {
            break;
        }
        first_poll = false;

        let result = wait(0);
        if result != WAIT_TIMEOUT {
            return result;
        }

        let now = Instant::now();
        if now >= deadline {
            break;
        }

        let next_poll = now + WAIT_POLL_INTERVAL;
        while {
            let now = Instant::now();
            now < next_poll && now < deadline
        } {
            spin_loop();
        }
    }

    wait(timeout_ms)
}

/// The cheap spin: a `wait(0)` every [`CHEAP_POLL_INTERVAL`] and, between
/// polls, runs of [`CHEAP_SPINS_PER_CLOCK_READ`] `spin_loop` hints with one
/// clock read after each run. The window and final wait are as in the V1.5
/// form; the window can overshoot by one run of hints (well under 1 us).
#[inline]
fn cheap_spin_then_wait(timeout_ms: u32, spin_us: u32, mut wait: impl FnMut(u32) -> u32) -> u32 {
    let deadline = Instant::now() + Duration::from_micros(u64::from(spin_us));
    loop {
        let result = wait(0);
        if result != WAIT_TIMEOUT {
            return result;
        }

        let now = Instant::now();
        if now >= deadline {
            break;
        }
        let next_poll = (now + CHEAP_POLL_INTERVAL).min(deadline);
        let spun_to = loop {
            for _ in 0..CHEAP_SPINS_PER_CLOCK_READ {
                spin_loop();
            }
            let now = Instant::now();
            if now >= next_poll {
                break now;
            }
        };
        if spun_to >= deadline {
            break;
        }
    }

    wait(timeout_ms)
}

/// Alertable waits are passed straight through so APC delivery remains exactly
/// the host API's responsibility.
#[inline]
fn wait_ex_with_spin(
    timeout_ms: u32,
    spin_us: u32,
    alertable: i32,
    mut wait: impl FnMut(u32, i32) -> u32,
) -> u32 {
    if alertable != 0 {
        return wait(timeout_ms, alertable);
    }

    wait_with_spin(timeout_ms, spin_us, |timeout| wait(timeout, alertable))
}

/// The title's WaitForSingleObject, with the optional poll-before-block path.
extern "system" fn WaitForSingleObject(handle: HANDLE, timeout_ms: u32) -> u32 {
    wait_with_spin(timeout_ms, wait_spin_us(), |timeout| unsafe {
        host_wait_for_single_object(handle, timeout)
    })
}

/// The title's WaitForSingleObjectEx; alertable waits are never polled.
extern "system" fn WaitForSingleObjectEx(handle: HANDLE, timeout_ms: u32, alertable: i32) -> u32 {
    wait_ex_with_spin(
        timeout_ms,
        wait_spin_us(),
        alertable,
        |timeout, alertable| unsafe { host_wait_for_single_object_ex(handle, timeout, alertable) },
    )
}

/// The caller's offset in the title (0: outside it).
fn place_of(caller: usize) -> usize {
    runtime::main_image().and_then(|base| caller.checked_sub(base)).unwrap_or(0)
}

/// `WaitForSingleObject` with `BOGDY_WAIT_STATS=1`: the return address is
/// passed as a third argument (as `Sleep` does).
#[unsafe(naked)]
extern "system" fn counted_wait(_handle: HANDLE, _timeout_ms: u32) -> u32 {
    core::arch::naked_asm!("mov r8, [rsp]", "jmp {from}", from = sym counted_wait_from)
}

extern "system" fn counted_wait_from(handle: HANDLE, timeout_ms: u32, caller: usize) -> u32 {
    super::waitstats::counted(place_of(caller), Api::Single, timeout_ms, || WaitForSingleObject(handle, timeout_ms))
}

/// `WaitForSingleObjectEx` with `BOGDY_WAIT_STATS=1` (return address as a fourth argument).
#[unsafe(naked)]
extern "system" fn counted_wait_ex(_handle: HANDLE, _timeout_ms: u32, _alertable: i32) -> u32 {
    core::arch::naked_asm!("mov r9, [rsp]", "jmp {from}", from = sym counted_wait_ex_from)
}

extern "system" fn counted_wait_ex_from(handle: HANDLE, timeout_ms: u32, alertable: i32, caller: usize) -> u32 {
    super::waitstats::counted(place_of(caller), Api::Single, timeout_ms, || {
        WaitForSingleObjectEx(handle, timeout_ms, alertable)
    })
}

// V2.1 core W1: the multiple-object and signal-and-wait calls, counted
// only (`BOGDY_WAIT_STATS=1`), passed to the host as they are. Their
// return address is the fifth (sixth) argument, so these shims make a
// frame of their own: 0x20 of home space, two stack arguments, alignment.

/// `WaitForMultipleObjects` with `BOGDY_WAIT_STATS=1`.
#[unsafe(naked)]
extern "system" fn counted_wait_multiple(_count: u32, _handles: *const HANDLE, _all: i32, _timeout_ms: u32) -> u32 {
    core::arch::naked_asm!(
        "mov rax, [rsp]",
        "sub rsp, 0x38",
        "mov [rsp + 0x20], rax",
        "call {from}",
        "add rsp, 0x38",
        "ret",
        from = sym counted_wait_multiple_from
    )
}

extern "system" fn counted_wait_multiple_from(
    count: u32,
    handles: *const HANDLE,
    all: i32,
    timeout_ms: u32,
    caller: usize,
) -> u32 {
    super::waitstats::counted(place_of(caller), Api::Multiple, timeout_ms, || {
        // SAFETY: the title's own arguments, passed on.
        unsafe { windows_sys::Win32::System::Threading::WaitForMultipleObjects(count, handles, all, timeout_ms) }
    })
}

/// `WaitForMultipleObjectsEx` with `BOGDY_WAIT_STATS=1`.
#[unsafe(naked)]
extern "system" fn counted_wait_multiple_ex(
    _count: u32,
    _handles: *const HANDLE,
    _all: i32,
    _timeout_ms: u32,
    _alertable: i32,
) -> u32 {
    core::arch::naked_asm!(
        "mov rax, [rsp]",
        "mov r10, [rsp + 0x28]",
        "sub rsp, 0x38",
        "mov [rsp + 0x20], r10",
        "mov [rsp + 0x28], rax",
        "call {from}",
        "add rsp, 0x38",
        "ret",
        from = sym counted_wait_multiple_ex_from
    )
}

extern "system" fn counted_wait_multiple_ex_from(
    count: u32,
    handles: *const HANDLE,
    all: i32,
    timeout_ms: u32,
    alertable: i32,
    caller: usize,
) -> u32 {
    super::waitstats::counted(place_of(caller), Api::Multiple, timeout_ms, || {
        // SAFETY: the title's own arguments, passed on.
        unsafe {
            windows_sys::Win32::System::Threading::WaitForMultipleObjectsEx(count, handles, all, timeout_ms, alertable)
        }
    })
}

/// `SignalObjectAndWait` with `BOGDY_WAIT_STATS=1`.
#[unsafe(naked)]
extern "system" fn counted_signal_and_wait(_signal: HANDLE, _wait: HANDLE, _timeout_ms: u32, _alertable: i32) -> u32 {
    core::arch::naked_asm!(
        "mov rax, [rsp]",
        "sub rsp, 0x38",
        "mov [rsp + 0x20], rax",
        "call {from}",
        "add rsp, 0x38",
        "ret",
        from = sym counted_signal_and_wait_from
    )
}

extern "system" fn counted_signal_and_wait_from(
    signal: HANDLE,
    wait: HANDLE,
    timeout_ms: u32,
    alertable: i32,
    caller: usize,
) -> u32 {
    super::waitstats::counted(place_of(caller), Api::SignalAndWait, timeout_ms, || {
        // SAFETY: the title's own arguments, passed on.
        unsafe { windows_sys::Win32::System::Threading::SignalObjectAndWait(signal, wait, timeout_ms, alertable) }
    })
}

pub(crate) fn module() -> HleModule {
    let mut exports = vec![hle_export!(Sleep)];
    // Do not install wait hooks at all unless explicitly enabled. The default
    // path therefore adds no per-wait branch or atomic read.
    if super::waitstats::on() {
        // The counting hooks call the spin path (itself a plain wait when
        // `BOGDY_WAIT_SPIN_US` is 0).
        exports.push(crate::HleExport { name: "WaitForSingleObject", address: counted_wait as *const () as usize });
        exports.push(crate::HleExport { name: "WaitForSingleObjectEx", address: counted_wait_ex as *const () as usize });
        exports.push(crate::HleExport {
            name: "WaitForMultipleObjects",
            address: counted_wait_multiple as *const () as usize,
        });
        exports.push(crate::HleExport {
            name: "WaitForMultipleObjectsEx",
            address: counted_wait_multiple_ex as *const () as usize,
        });
        exports.push(crate::HleExport {
            name: "SignalObjectAndWait",
            address: counted_signal_and_wait as *const () as usize,
        });
    } else if wait_spin_us() != 0 {
        exports.push(hle_export!(WaitForSingleObject));
        exports.push(hle_export!(WaitForSingleObjectEx));
    }

    HleModule {
        name: "waits",
        dlls: &["kernel32.dll", "kernelbase.dll", "api-ms-win-core-synch-*"],
        exports,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows_sys::Win32::Foundation::{CloseHandle, WAIT_OBJECT_0, WAIT_TIMEOUT};
    use windows_sys::Win32::System::Threading::{
        CreateEventW, CreateMutexW, ReleaseMutex, SetEvent,
    };

    #[test]
    fn spin_setting_is_off_by_default_and_bounded() {
        assert_eq!(parse_wait_spin_us(None), 0);
        assert_eq!(parse_wait_spin_us(Some("0")), 0);
        assert_eq!(parse_wait_spin_us(Some(" 50 ")), 50);
        assert_eq!(parse_wait_spin_us(Some("200")), 200);
        assert_eq!(parse_wait_spin_us(Some("201")), MAX_WAIT_SPIN_US);
        assert_eq!(parse_wait_spin_us(Some("not-a-number")), 0);
    }

    #[test]
    fn cheap_spin_is_on_unless_set_to_zero() {
        assert!(parse_wait_spin_cheap(None));
        assert!(parse_wait_spin_cheap(Some("1")));
        assert!(!parse_wait_spin_cheap(Some("0")));
        assert!(!parse_wait_spin_cheap(Some(" 0 ")));
    }

    #[test]
    fn both_spin_forms_keep_the_contract() {
        for cheap in [false, true] {
            for original_timeout in [17, u32::MAX] {
                let mut calls = Vec::new();
                let result = spin_then_wait(original_timeout, 30, cheap, |timeout| {
                    calls.push(timeout);
                    if timeout == 0 { WAIT_TIMEOUT } else { WAIT_OBJECT_0 }
                });
                assert_eq!(result, WAIT_OBJECT_0);
                assert_eq!(calls.first(), Some(&0));
                assert_eq!(calls.last(), Some(&original_timeout));
            }
            let mut calls = Vec::new();
            assert_eq!(spin_then_wait(0, 50, cheap, |t| { calls.push(t); WAIT_TIMEOUT }), WAIT_TIMEOUT);
            assert_eq!(calls, [0]);
            let mut calls = Vec::new();
            assert_eq!(spin_then_wait(100, 50, cheap, |t| { calls.push(t); WAIT_OBJECT_0 }), WAIT_OBJECT_0);
            assert_eq!(calls, [0]);
        }
    }

    #[test]
    fn cheap_spin_polls_at_most_every_16_us() {
        // Polls start at least 16 us apart, so a 50 us window holds at most
        // four zero-timeout polls (0, 16, 32, 48 us) before the final wait.
        let mut polls = 0;
        let result = spin_then_wait(17, 50, true, |timeout| {
            if timeout == 0 {
                polls += 1;
                WAIT_TIMEOUT
            } else {
                WAIT_OBJECT_0
            }
        });
        assert_eq!(result, WAIT_OBJECT_0);
        assert!((1..=4).contains(&polls), "{polls} polls");
    }

    #[test]
    fn signaled_poll_result_is_returned_without_a_second_wait() {
        let mut calls = Vec::new();
        let result = wait_with_spin(100, 50, |timeout| {
            calls.push(timeout);
            WAIT_OBJECT_0
        });

        assert_eq!(result, WAIT_OBJECT_0);
        assert_eq!(calls, [0]);
    }

    #[test]
    fn zero_timeout_is_not_extended_by_the_spin_window() {
        let mut calls = Vec::new();
        let result = wait_with_spin(0, 50, |timeout| {
            calls.push(timeout);
            WAIT_TIMEOUT
        });

        assert_eq!(result, WAIT_TIMEOUT);
        assert_eq!(calls, [0]);
    }

    #[test]
    fn disabled_spin_uses_the_original_timeout_once() {
        let mut calls = Vec::new();
        let result = wait_with_spin(17, 0, |timeout| {
            calls.push(timeout);
            WAIT_TIMEOUT
        });

        assert_eq!(result, WAIT_TIMEOUT);
        assert_eq!(calls, [17]);
    }

    #[test]
    fn final_wait_keeps_the_callers_original_timeout() {
        for original_timeout in [17, u32::MAX] {
            let mut calls = Vec::new();
            let result = wait_with_spin(original_timeout, 1, |timeout| {
                calls.push(timeout);
                if timeout == 0 {
                    WAIT_TIMEOUT
                } else {
                    WAIT_OBJECT_0
                }
            });

            assert_eq!(result, WAIT_OBJECT_0);
            assert_eq!(calls.first(), Some(&0));
            assert_eq!(calls.last(), Some(&original_timeout));
        }
    }

    #[test]
    fn non_timeout_statuses_are_returned_without_retrying() {
        for status in [0x80, u32::MAX] {
            let mut calls = 0;
            let result = wait_with_spin(17, 50, |_| {
                calls += 1;
                status
            });

            assert_eq!(result, status);
            assert_eq!(calls, 1);
        }
    }

    #[test]
    fn alertable_waits_bypass_polling() {
        let mut calls = Vec::new();
        let result = wait_ex_with_spin(17, 50, 1, |timeout, alertable| {
            calls.push((timeout, alertable));
            WAIT_TIMEOUT
        });

        assert_eq!(result, WAIT_TIMEOUT);
        assert_eq!(calls, [(17, 1)]);
    }

    #[test]
    fn auto_reset_event_poll_consumes_the_signal_exactly_once() {
        // SAFETY: create and close an event owned by this test.
        let event = unsafe { CreateEventW(std::ptr::null(), 0, 0, std::ptr::null()) };
        assert!(!event.is_null());
        // SAFETY: event is valid and owned by this test.
        assert_ne!(unsafe { SetEvent(event) }, 0);

        let result = wait_ex_with_spin(u32::MAX, 50, 0, |timeout, alertable| unsafe {
            host_wait_for_single_object_ex(event, timeout, alertable)
        });
        assert_eq!(result, WAIT_OBJECT_0);

        // The successful poll was the caller's wait and consumed the auto-reset
        // signal; it must not be consumed a second time.
        // SAFETY: event remains valid until CloseHandle below.
        assert_eq!(
            unsafe { host_wait_for_single_object(event, 0) },
            WAIT_TIMEOUT
        );
        // SAFETY: close the handle created above.
        assert_ne!(unsafe { CloseHandle(event) }, 0);
    }

    #[test]
    fn abandoned_mutex_result_is_returned_and_ownership_is_granted_once() {
        // SAFETY: create and close a mutex owned by this test.
        let mutex = unsafe { CreateMutexW(std::ptr::null(), 0, std::ptr::null()) };
        assert!(!mutex.is_null());

        let mutex_handle = mutex as usize;
        let owner = std::thread::spawn(move || {
            // SAFETY: the parent keeps the mutex handle open until this thread joins.
            assert_eq!(
                unsafe { host_wait_for_single_object(mutex_handle as HANDLE, u32::MAX) },
                WAIT_OBJECT_0
            );
            // Exiting while owning the mutex deliberately makes it abandoned.
        });
        owner.join().expect("mutex owner thread");

        let mut calls = Vec::new();
        let result = wait_ex_with_spin(1_000, 50, 0, |timeout, alertable| {
            calls.push(timeout);
            // SAFETY: the mutex remains valid and is not owned by another thread.
            unsafe { host_wait_for_single_object_ex(mutex, timeout, alertable) }
        });

        assert_eq!(result, 0x80); // WAIT_ABANDONED_0
        assert_eq!(calls, [0]);
        // SAFETY: WAIT_ABANDONED granted ownership to this thread.
        assert_ne!(unsafe { ReleaseMutex(mutex) }, 0);
        // SAFETY: close the mutex created above.
        assert_ne!(unsafe { CloseHandle(mutex) }, 0);
    }

    #[test]
    fn counted_multiple_and_signal_waits_pass_arguments_and_results_through() {
        // SAFETY: events owned by this test, closed below.
        let (a, b) = unsafe {
            (CreateEventW(std::ptr::null(), 0, 0, std::ptr::null()), CreateEventW(std::ptr::null(), 0, 0, std::ptr::null()))
        };
        assert!(!a.is_null() && !b.is_null());
        let both = [a, b];
        // Nothing signaled: the timeouts come back as they are.
        assert_eq!(counted_wait_multiple(2, both.as_ptr(), 0, 0), WAIT_TIMEOUT);
        assert_eq!(counted_wait_multiple_ex(2, both.as_ptr(), 0, 1, 0), WAIT_TIMEOUT);
        // SAFETY: a live event.
        assert_ne!(unsafe { SetEvent(b) }, 0);
        assert_eq!(counted_wait_multiple(2, both.as_ptr(), 0, 0), WAIT_OBJECT_0 + 1);
        assert_ne!(unsafe { SetEvent(a) }, 0);
        assert_eq!(counted_wait_multiple_ex(2, both.as_ptr(), 0, 5, 0), WAIT_OBJECT_0);
        // Signals `a`, waits on `a`: the auto-reset signal is taken at once.
        assert_eq!(counted_signal_and_wait(a, a, 100, 0), WAIT_OBJECT_0);
        assert_eq!(counted_signal_and_wait(b, a, 0, 0), WAIT_TIMEOUT);
        // SAFETY: `b` was signaled by the call above and is auto-reset.
        assert_eq!(unsafe { host_wait_for_single_object(b, 0) }, WAIT_OBJECT_0);
        // SAFETY: close the handles created above.
        unsafe {
            CloseHandle(a);
            CloseHandle(b);
        }
    }

    #[test]
    fn signal_after_the_spin_window_is_seen_by_the_final_wait() {
        // SAFETY: create an event shared with the signaling test thread.
        let event = unsafe { CreateEventW(std::ptr::null(), 0, 0, std::ptr::null()) };
        assert!(!event.is_null());

        let signal_handle = event as usize;
        let signaler = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(5));
            // SAFETY: the parent keeps the event alive until this thread joins.
            assert_ne!(unsafe { SetEvent(signal_handle as HANDLE) }, 0);
        });

        let result = wait_ex_with_spin(1_000, 50, 0, |timeout, alertable| unsafe {
            host_wait_for_single_object_ex(event, timeout, alertable)
        });
        assert_eq!(result, WAIT_OBJECT_0);
        signaler.join().expect("event signaler thread");

        // SAFETY: close the handle created above after the signaler has joined.
        assert_ne!(unsafe { CloseHandle(event) }, 0);
    }
}
