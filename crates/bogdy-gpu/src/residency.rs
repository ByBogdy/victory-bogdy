//! Residency priorities and the card-memory figures of the frame line.
//!
//! When the process goes past its budget of the card's memory the system
//! moves memory to the PC's, lowest residency priority first. Everything
//! is made at normal priority, so a render target was as likely to be moved
//! as a texture nobody reads this frame; a moved target costs every pass
//! that draws into it. AMD (RDNA performance guide, residency notes) asks
//! for high priority on render targets and the descriptor heaps the shaders
//! read: [`high`] gives it to the alias pool's heaps (the title's targets),
//! the shader-visible view and sampler heaps and the committed target and
//! depth textures. It changes nothing while the use is under the budget.
//! Off by default; `BOGDY_RESIDENCY_PRIORITY=1` turns it on.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

use windows::Win32::Graphics::Direct3D12::{
    D3D12_RESIDENCY_PRIORITY, D3D12_RESIDENCY_PRIORITY_HIGH, ID3D12Device1, ID3D12Pageable,
};
use windows::core::Interface;

/// Whether priorities are set. Off by default (with it on the device was removed with INVALID_CALL at start on an RX 9060 XT,
/// v1.0.2 test): `BOGDY_RESIDENCY_PRIORITY=1` turns them all on, `targets`
/// or `heaps` one kind only (to find which one the device refuses).
pub(crate) fn on() -> bool {
    chosen() != (false, false)
}

/// What an object is for, as the switch chooses between them.
#[derive(Clone, Copy)]
pub(crate) enum Kind {
    /// Render target and depth memory.
    Targets,
    /// Descriptor heaps.
    Heaps,
}

/// Whether targets and descriptor heaps are raised.
fn chosen() -> (bool, bool) {
    static ON: OnceLock<(bool, bool)> = OnceLock::new();
    *ON.get_or_init(|| parse(std::env::var("BOGDY_RESIDENCY_PRIORITY").ok().as_deref()))
}

fn parse(raw: Option<&str>) -> (bool, bool) {
    match raw.map(str::trim) {
        Some("1") => (true, true),
        Some("targets") => (true, false),
        Some("heaps") => (false, true),
        _ => (false, false),
    }
}

/// Objects given high priority since the start, and calls refused.
static SET: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];

/// The host device as `ID3D12Device1`, cast once.
fn device1() -> Option<&'static ID3D12Device1> {
    struct Device(Option<ID3D12Device1>);
    // SAFETY: D3D12 devices are free-threaded.
    unsafe impl Send for Device {}
    unsafe impl Sync for Device {}
    static DEVICE: OnceLock<Device> = OnceLock::new();
    DEVICE.get_or_init(|| Device(crate::host::host().and_then(|h| h.device.cast::<ID3D12Device1>().ok()))).0.as_ref()
}

/// `object` (a heap or a committed resource) gets high residency priority
/// ([`on`]). A placed resource takes its heap's: not for those.
pub(crate) fn high(object: &impl Interface, kind: Kind) {
    let (targets, heaps) = chosen();
    if !match kind {
        Kind::Targets => targets,
        Kind::Heaps => heaps,
    } {
        return;
    }
    let Some(device) = device1() else {
        SET[1].fetch_add(1, Relaxed);
        return;
    };
    let Ok(pageable) = object.cast::<ID3D12Pageable>() else {
        SET[1].fetch_add(1, Relaxed);
        return;
    };
    let objects = [Some(pageable)];
    let priorities: [D3D12_RESIDENCY_PRIORITY; 1] = [D3D12_RESIDENCY_PRIORITY_HIGH];
    // SAFETY: one live pageable object and its priority.
    match unsafe { device.SetResidencyPriority(1, objects.as_ptr(), priorities.as_ptr()) } {
        Ok(()) => SET[0].fetch_add(1, Relaxed),
        Err(_) => SET[1].fetch_add(1, Relaxed),
    };
}

/// For the frame line: the card's memory in use against the budget the
/// layer goes by (`crate::cardmem::figures`, asked once a frame), with the
/// share AMD advises staying under (80%), and the priorities set.
pub(crate) fn line() -> String {
    let [set, refused] = SET.each_ref().map(|c| c.load(Relaxed));
    let priorities = if on() { format!("{set} high-priority objects ({refused} refused)") } else { "priorities off".into() };
    match crate::cardmem::figures() {
        Some(f) if f.budget > 0 => format!(
            "card memory {} of {} MB budget ({:.0}%, AMD advises <= 80%), {priorities}",
            f.used >> 20,
            f.budget >> 20,
            f.used as f64 * 100.0 / f.budget as f64
        ),
        _ => format!("card memory: no figures, {priorities}"),
    }
}
