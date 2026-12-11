//! Fences: a 64-bit value and the events waiting for it. Nothing runs on a
//! GPU yet, so only signals (the title's, later our queues') move one.
#![allow(clippy::not_unsafe_ptr_arg_deref)]

use std::ffi::c_void;
use std::sync::{Condvar, Mutex, OnceLock};
use std::sync::atomic::{AtomicU64, Ordering};

use crate::object::{self, FENCE, HRESULT, Iid, Object, S_OK, Table, This, guid};
use crate::resource::PAGEABLE_IIDS;

pub(crate) const FENCE_IIDS: [Iid; 4] = [
    guid(
        0x0a753dcf,
        0xc4d8,
        0x4b91,
        [0xad, 0xf6, 0xbe, 0x5a, 0x60, 0xd9, 0x5a, 0x76],
    ),
    PAGEABLE_IIDS[0],
    PAGEABLE_IIDS[1],
    PAGEABLE_IIDS[2],
];

#[repr(C)]
struct Fence {
    object: Object,
    /// Titles also read it straight from memory, at the fence's GPU
    /// address.
    value: AtomicU64,
    flags: u32,
    /// Events to set once the value reaches theirs (handles as integers).
    waiters: Mutex<Vec<(u64, usize)>>,
    /// Signalled whenever [`set`] publishes a new fence value so null-event
    /// blocking callers of `SetEventOnCompletion` wake without lost signals.
    changed: Condvar,
}

fn fence<'a>(this: This) -> &'a Fence {
    // SAFETY: called from fence methods only.
    unsafe { &*this.cast::<Fence>() }
}

pub(crate) extern "system" fn create(
    _: This,
    initial: u64,
    flags: u32,
    iid: *const Iid,
    out: *mut This,
) -> HRESULT {
    tracing::debug!(initial, flags, "fence: made");
    let fence = Box::new(Fence {
        object: Object::new(&FUNCTIONS),
        value: AtomicU64::new(initial),
        flags,
        waiters: Mutex::new(Vec::new()),
        changed: Condvar::new(),
    });
    object::hand_out(FENCE, fence, iid, &FENCE_IIDS, out)
}

fn set_event(event: usize) {
    // SAFETY: the title passed an event handle.
    unsafe { windows_sys::Win32::System::Threading::SetEvent(event as *mut c_void) };
}

type WakeAddress = unsafe extern "system" fn(*const c_void);
type WaitAddress = unsafe extern "system" fn(*const c_void, *const c_void, usize, u32) -> i32;

struct AddressWait {
    wake: Option<WakeAddress>,
    wait: Option<WaitAddress>,
}

fn address_wait() -> &'static AddressWait {
    use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress, LoadLibraryW};

    static API: OnceLock<AddressWait> = OnceLock::new();
    API.get_or_init(|| {
        let name = windows::core::w!("api-ms-win-core-synch-l1-2-0.dll");
        // SAFETY: NUL-terminated library and procedure names. A loaded
        // API set remains available for the life of the process.
        unsafe {
            let mut module = GetModuleHandleW(name.as_ptr());
            if module.is_null() {
                module = LoadLibraryW(name.as_ptr());
            }
            if module.is_null() {
                return AddressWait { wake: None, wait: None };
            }
            type Procedure = unsafe extern "system" fn() -> isize;
            AddressWait {
                wake: GetProcAddress(module, c"WakeByAddressAll".as_ptr().cast())
                    .map(|proc| std::mem::transmute::<Procedure, WakeAddress>(proc)),
                wait: GetProcAddress(module, c"WaitOnAddress".as_ptr().cast())
                    .map(|proc| std::mem::transmute::<Procedure, WaitAddress>(proc)),
            }
        }
    })
}

pub(crate) fn wake_address(addr: *const c_void) {
    if !crate::perf_flags::opt_fence_wait() {
        return;
    }
    if let Some(wake) = address_wait().wake {
        // SAFETY: the live address is a key for waking blocked threads.
        unsafe { wake(addr) };
    }
}

/// Wait for a value change, or the timeout if address waits are unavailable (larp #4477).
///
/// # Safety
///
/// `addr` and `cmp` must be valid, readable, and properly aligned for `size`
/// bytes for the full duration of the call, and `size` must be one of the
/// widths accepted by `WaitOnAddress` (1, 2, 4, or 8 bytes).
pub unsafe fn wait_on_address(addr: *const c_void, cmp: *const c_void, size: usize, timeout_ms: u32) -> bool {
    if let Some(wait) = address_wait().wait {
        // SAFETY: the caller passes live equally sized values.
        unsafe { wait(addr, cmp, size, timeout_ms) != 0 }
    } else {
        std::thread::sleep(std::time::Duration::from_millis(u64::from(timeout_ms)));
        false
    }
}

/// `BOGDY_CORE_WAITS=1` (V2.1 core W2): the fence qwords the title's fence
/// wait (`apps/bogdy` hooks, +0x4FB0AD0) sleeps on, so that a value landed
/// by a list (`WriteValue32/64` -> `queue::Written::write`) wakes it as
/// `fence::set` does; before, only `set` woke and the other writers left
/// the waiter to its timeout (the lost wakes of larp #4477). A slot holds
/// an 8-aligned address or 0. Writers read [`WAITED_COUNT`] only, one
/// relaxed load, while nobody waits (always, with the switch off).
const WAITED_SLOTS: usize = 64;
static WAITED: [std::sync::atomic::AtomicUsize; WAITED_SLOTS] =
    [const { std::sync::atomic::AtomicUsize::new(0) }; WAITED_SLOTS];
static WAITED_COUNT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
/// Waiters woken by a landed write ([`stored`]), not by `set`.
static STORED_WAKES: AtomicU64 = AtomicU64::new(0);

/// Registers `addr` as waited on before the caller reads it and sleeps on
/// it; the slot to give to [`waited_done`], or `None` when the table is full
/// (the caller then relies on its timeout).
pub fn waited_begin(addr: usize) -> Option<usize> {
    let key = addr & !7;
    if key == 0 {
        return None;
    }
    for (i, slot) in WAITED.iter().enumerate() {
        if slot.compare_exchange(0, key, Ordering::SeqCst, Ordering::Relaxed).is_ok() {
            WAITED_COUNT.fetch_add(1, Ordering::SeqCst);
            return Some(i);
        }
    }
    None
}

/// Ends the wait [`waited_begin`] registered.
pub fn waited_done(slot: usize) {
    if let Some(s) = WAITED.get(slot) {
        s.store(0, Ordering::Release);
        WAITED_COUNT.fetch_sub(1, Ordering::Release);
    }
}

/// Waiters woken by a landed write so far.
pub fn stored_wakes() -> u64 {
    STORED_WAKES.load(Ordering::Relaxed)
}

/// A value just landed at `at` (a list's bottom-of-pipe write): wakes a
/// fence wait sleeping on that qword. One relaxed load while nobody waits.
/// A store racing the waiter's registration may miss it; the waiter's short
/// timeout (at most 4 ms) covers that, as it covers the title's own stores.
#[inline]
pub(crate) fn stored(at: *const u8) {
    if WAITED_COUNT.load(Ordering::Relaxed) == 0 {
        return;
    }
    stored_slow(at as usize & !7);
}

#[cold]
fn stored_slow(key: usize) {
    std::sync::atomic::fence(Ordering::SeqCst);
    if WAITED.iter().any(|slot| slot.load(Ordering::Acquire) == key)
        && let Some(wake) = address_wait().wake
    {
        STORED_WAKES.fetch_add(1, Ordering::Relaxed);
        // SAFETY: the address is only a key for waking blocked threads.
        unsafe { wake(key as *const c_void) };
    }
}

extern "system" fn query(this: This, iid: *const Iid, out: *mut This) -> HRESULT {
    object::answer(
        FENCE,
        iid,
        object::is(iid, &FENCE_IIDS).then_some(this),
        out,
    )
}
extern "system" fn release(this: This) -> u32 {
    object::release_boxed::<Fence>(this)
}

/// `BOGDY_FENCE_HOLD` (V1.5, default on; `0` = as before, the address only):
/// a wait or signal a queue holds back, and a signal set behind the flights
/// in the air (`host::late_signal`), keep a reference to their fence, so a
/// title that releases the fence first does not leave them reading or
/// setting freed memory. [larpcity/larp 6e1c82a2 (#3033), GPL-3.0]
fn hold_refs() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| crate::lean::on_off(bogdy_core::switches::var("BOGDY_FENCE_HOLD").as_deref(), true))
}

/// A fence named by a held wait or signal: a reference of its own with
/// [`hold_refs`] (released when dropped), else its address only.
pub(crate) struct FenceRef {
    this: usize,
    owned: bool,
}

impl FenceRef {
    /// `this`, a live fence, taken with a reference of its own ([`hold_refs`]).
    pub(crate) fn retain(this: This) -> Self {
        Self::retain_if(this, hold_refs())
    }

    fn retain_if(this: This, owned: bool) -> Self {
        if owned {
            object::add_ref(this);
        }
        Self { this: this as usize, owned }
    }

    pub(crate) fn as_this(&self) -> This {
        self.this as This
    }

    pub(crate) fn addr(&self) -> usize {
        self.this
    }
}

impl Drop for FenceRef {
    fn drop(&mut self) {
        if self.owned {
            release(self.as_this());
        }
    }
}

/// The title's call: the value.
extern "system" fn completed(this: This) -> u64 {
    let _zone = bogdy_tracy::zone_fine!("fence: completed value");
    fence(this).value.load(Ordering::Acquire)
}
/// The value, for the layer's own looks.
pub(crate) fn value(this: This) -> u64 {
    fence(this).value.load(Ordering::Acquire)
}
impl Fence {
    /// Blocks until `self.value` reaches at least `value` (`SetEventOnCompletion`
    /// with a null event handle). Invokes `settle` once without holding
    /// `self.waiters` when `value` has not been reached yet, then waits on
    /// `self.changed` under `self.waiters` so signals from [`set`] cannot be lost.
    fn wait_null_event_with(&self, value: u64, settle: impl FnOnce()) -> HRESULT {
        if self.value.load(Ordering::Acquire) >= value {
            return S_OK;
        }
        settle();
        let waiters = self.waiters.lock().unwrap_or_else(|e| e.into_inner());
        let _waiters = self
            .changed
            .wait_while(waiters, |_| self.value.load(Ordering::Acquire) < value)
            .unwrap_or_else(|e| e.into_inner());
        S_OK
    }
}

extern "system" fn set_event_on_completion(this: This, value: u64, event: *mut c_void) -> HRESULT {
    let _zone = bogdy_tracy::zone!("fence: SetEventOnCompletion");
    let _titles = crate::submittimes::call(crate::submittimes::Call::FenceWait);
    let fence = fence(this);
    if event.is_null() {
        return fence.wait_null_event_with(value, || {
            // With submissions sent to the card and not waited for
            // (`crate::host::late`) the signal may be behind them: settle
            // them without holding `fence.waiters` before blocking, only
            // until this fence reaches `value` (not every flight).
            if crate::host::late() {
                // (`BOGDY_SETTLE_NARROW` off: every flight, as before PR #153.)
                if crate::perf_flags::settle_narrow() {
                    crate::host::settle_for_fence_value(this, value);
                } else {
                    crate::host::settle_for_fence();
                }
            }
        });
    }
    let mut waiters = fence.waiters.lock().unwrap_or_else(|e| e.into_inner());
    if fence.value.load(Ordering::Acquire) >= value {
        set_event(event as usize);
        return S_OK;
    }
    waiters.push((value, event as usize));
    #[cfg(feature = "diagnostics")]
    crate::copystat::fence_asked(event as usize);
    S_OK
}
/// Moves the fence to `value` and sets the events that waited for it.
pub(crate) fn set(this: This, value: u64) {
    let fence = fence(this);
    let mut waiters = fence.waiters.lock().unwrap_or_else(|e| e.into_inner());
    fence.value.store(value, Ordering::Release);
    wake_address((&raw const fence.value).cast());
    crate::framewaits::reached(this as usize, value);
    waiters.retain(|&(wanted, event)| {
        let reached = wanted <= value;
        if reached {
            set_event(event);
            #[cfg(feature = "diagnostics")]
            crate::copystat::fence_set(event);
        }
        !reached
    });
    drop(waiters);
    fence.changed.notify_all();
}
pub(crate) extern "system" fn signal(this: This, value: u64) -> HRESULT {
    set(this, value);
    // A queue may have waited for it: what it held runs now.
    crate::queue::release_held(false, crate::queue::Releaser::Fence);
    S_OK
}

extern "system" fn creation_flags(this: This) -> u32 {
    fence(this).flags
}
/// Where the value lives (GPU addresses are CPU addresses).
extern "system" fn gpu_address(this: This) -> u64 {
    (&raw const fence(this).value) as u64
}

/// IUnknown 3, object 4, device child 1, fence 3, fence 1 (2, a console
/// one among them).
static FUNCTIONS: Table<24> = {
    let mut f = object::d3d12_object(object::missing_table::<FENCE, 24>());
    f[0] = query as *const ();
    f[2] = release as *const ();
    f[7] = object::parent_device as *const (); // 0x38
    f[8] = completed as *const (); // 0x40
    f[9] = set_event_on_completion as *const (); // 0x48
    f[10] = signal as *const (); // 0x50
    f[11] = creation_flags as *const (); // 0x58
    f[12] = gpu_address as *const (); // 0x60
    Table(f)
};

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, AtomicUsize};
    use std::time::{Duration, Instant};

    #[test]
    fn should_wake_a_registered_waiter_when_a_list_write_lands() {
        let word = Arc::new(AtomicU64::new(5));
        let addr = Arc::as_ptr(&word) as usize;
        let slot = waited_begin(addr).expect("a free slot");
        let w = Arc::clone(&word);
        let writer = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(20));
            w.store(6, Ordering::SeqCst);
            stored(Arc::as_ptr(&w).cast());
        });
        let before = stored_wakes();
        let observed = 5u64;
        let start = Instant::now();
        let mut woken = false;
        while word.load(Ordering::SeqCst) == observed && start.elapsed() < Duration::from_secs(5) {
            // SAFETY: a live aligned qword and a local of the same width.
            woken = unsafe { wait_on_address((&raw const *word).cast(), (&raw const observed).cast(), 8, 2000) };
        }
        writer.join().unwrap();
        waited_done(slot);
        assert!(woken, "woken before the 2 s timeout");
        assert!(stored_wakes() > before);
    }

    struct TestFence(This);
    // SAFETY: `Fence` synchronizes all mutable fields via atomics, `Mutex`, and `Condvar`.
    unsafe impl Send for TestFence {}
    unsafe impl Sync for TestFence {}

    impl TestFence {
        fn new(initial: u64) -> Self {
            let mut out: This = std::ptr::null();
            let hr = create(std::ptr::null(), initial, 0, &FENCE_IIDS[0], &mut out);
            assert_eq!(hr, S_OK);
            assert!(!out.is_null());
            Self(out)
        }

        fn ptr(&self) -> This {
            self.0
        }
    }

    /// `BOGDY_FENCE_HOLD`: a held fence outlives the title's release and is
    /// freed with the hold; without it only the address is kept.
    #[test]
    fn a_held_fence_outlives_the_titles_release() {
        let mut out: This = std::ptr::null();
        assert_eq!(create(std::ptr::null(), 0, 0, &FENCE_IIDS[0], &mut out), S_OK);
        let refs = |this: This| {
            let n = object::add_ref(this);
            release(this);
            n - 1
        };
        let held = FenceRef::retain_if(out, true);
        assert_eq!(refs(out), 2);
        // The title lets its reference go: the fence lives on for the hold.
        assert_eq!(release(out), 1);
        set(held.as_this(), 5);
        assert_eq!(value(held.as_this()), 5);
        assert_eq!(held.addr(), out as usize);
        drop(held);
        let plain = TestFence::new(0);
        let address_only = FenceRef::retain_if(plain.ptr(), false);
        assert_eq!(refs(plain.ptr()), 1);
        drop(address_only);
        assert_eq!(refs(plain.ptr()), 1);
    }

    impl Drop for TestFence {
        fn drop(&mut self) {
            release(self.0);
        }
    }

    fn wait_until_true(flag: &AtomicBool, timeout: Duration) -> bool {
        let deadline = Instant::now() + timeout;
        while !flag.load(Ordering::Acquire) {
            if Instant::now() >= deadline {
                return false;
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        true
    }

    #[test]
    fn null_event_returns_immediately_when_value_already_reached() {
        let f = TestFence::new(5);
        assert_eq!(set_event_on_completion(f.ptr(), 5, std::ptr::null_mut()), S_OK);
        assert_eq!(set_event_on_completion(f.ptr(), 3, std::ptr::null_mut()), S_OK);
    }

    #[test]
    fn null_event_blocks_until_set_reaches_target_value() {
        let f = Arc::new(TestFence::new(0));
        let done = Arc::new(AtomicBool::new(false));
        let f_w = Arc::clone(&f);
        let done_w = Arc::clone(&done);

        let waiter = std::thread::spawn(move || {
            let hr = set_event_on_completion(f_w.ptr(), 5, std::ptr::null_mut());
            done_w.store(true, Ordering::Release);
            hr
        });

        // Intermediate value below target must not unblock the waiter.
        set(f.ptr(), 3);
        std::thread::sleep(Duration::from_millis(20));
        assert!(!done.load(Ordering::Acquire));

        set(f.ptr(), 5);
        assert!(wait_until_true(&done, Duration::from_secs(2)));
        assert_eq!(waiter.join().unwrap(), S_OK);
    }

    #[test]
    fn null_event_wakes_multiple_waiters_at_their_respective_thresholds() {
        let f = Arc::new(TestFence::new(0));
        let done_3 = Arc::new(AtomicBool::new(false));
        let done_5_a = Arc::new(AtomicBool::new(false));
        let done_5_b = Arc::new(AtomicBool::new(false));

        let spawn_waiter = |target: u64, flag: &Arc<AtomicBool>| {
            let f = Arc::clone(&f);
            let flag = Arc::clone(flag);
            std::thread::spawn(move || {
                let hr = set_event_on_completion(f.ptr(), target, std::ptr::null_mut());
                flag.store(true, Ordering::Release);
                hr
            })
        };

        let w3 = spawn_waiter(3, &done_3);
        let w5a = spawn_waiter(5, &done_5_a);
        let w5b = spawn_waiter(5, &done_5_b);

        set(f.ptr(), 3);
        assert!(wait_until_true(&done_3, Duration::from_secs(2)));
        std::thread::sleep(Duration::from_millis(20));
        assert!(!done_5_a.load(Ordering::Acquire));
        assert!(!done_5_b.load(Ordering::Acquire));

        set(f.ptr(), 5);
        assert!(wait_until_true(&done_5_a, Duration::from_secs(2)));
        assert!(wait_until_true(&done_5_b, Duration::from_secs(2)));
        assert_eq!(w3.join().unwrap(), S_OK);
        assert_eq!(w5a.join().unwrap(), S_OK);
        assert_eq!(w5b.join().unwrap(), S_OK);
    }

    #[test]
    fn null_event_does_not_lose_signal_between_initial_check_and_wait() {
        // Exercises the window between the initial unlocked check and entering
        // `Condvar::wait` (including confirming `settle` runs without holding
        // `waiters`, so calling `set` inside or concurrently with `settle`
        // cannot deadlock or lose the wakeup).
        let f = Arc::new(TestFence::new(0));
        let settle_calls = AtomicUsize::new(0);
        let ptr = f.ptr();
        let hr = fence(ptr).wait_null_event_with(7, || {
            settle_calls.fetch_add(1, Ordering::Relaxed);
            set(ptr, 7);
        });
        assert_eq!(hr, S_OK);
        assert_eq!(settle_calls.load(Ordering::Relaxed), 1);

        // Repeated concurrent check-to-wait stress rounds: signaller races
        // directly against the waiter entering `wait_null_event_with`.
        for round in 1..=64u64 {
            let target = 10 + round;
            let f_s = Arc::clone(&f);
            let signaller = std::thread::spawn(move || {
                set(f_s.ptr(), target);
            });
            let hr = fence(f.ptr()).wait_null_event_with(target, || {
                std::thread::yield_now();
            });
            assert_eq!(hr, S_OK);
            signaller.join().unwrap();
        }
    }

    #[test]
    fn non_null_event_registration_and_signal_behavior_unchanged() {
        use windows_sys::Win32::Foundation::{CloseHandle, WAIT_OBJECT_0, WAIT_TIMEOUT};
        use windows_sys::Win32::System::Threading::{CreateEventW, WaitForSingleObject};

        let f = TestFence::new(1);
        // SAFETY: creating an unnamed manual-reset Win32 event.
        let ev_already = unsafe { CreateEventW(std::ptr::null(), 1, 0, std::ptr::null()) };
        let ev_later = unsafe { CreateEventW(std::ptr::null(), 1, 0, std::ptr::null()) };
        assert!(!ev_already.is_null() && !ev_later.is_null());

        assert_eq!(set_event_on_completion(f.ptr(), 1, ev_already), S_OK);
        assert_eq!(unsafe { WaitForSingleObject(ev_already, 0) }, WAIT_OBJECT_0);

        assert_eq!(set_event_on_completion(f.ptr(), 4, ev_later), S_OK);
        assert_eq!(unsafe { WaitForSingleObject(ev_later, 0) }, WAIT_TIMEOUT);

        set(f.ptr(), 4);
        assert_eq!(unsafe { WaitForSingleObject(ev_later, 1000) }, WAIT_OBJECT_0);

        unsafe {
            CloseHandle(ev_already);
            CloseHandle(ev_later);
        }
    }
}
