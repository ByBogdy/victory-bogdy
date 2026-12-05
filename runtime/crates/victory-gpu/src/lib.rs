//! D3D12.X on host D3D12.
//!
//! D3D12.X records commands from code inlined into the title, which writes
//! packets into the command list while its put pointer is below a limit and
//! calls the list's method otherwise. Our lists keep the limits at zero, so
//! every command arrives here as a call, to be run on host D3D12. The
//! title's GPU addresses are CPU addresses (console memory is unified).
//!
//! [`device`] is the device object titles create, [`dxgi`] its adapter side,
//! [`resource`] heaps and resources, [`fence`] fences, [`queue`] command
//! queues, [`list`] command allocators and lists, [`descriptor`]
//! descriptor heaps, [`root`] root signatures, [`query`] query heaps,
//! [`signature`] command signatures, [`pipeline`] pipeline states,
//! [`frame`] frame pacing, [`object`] what all console graphics objects
//! share, [`console`] which console model the title sees. Planned:
//! `present` (swap chain).

#[cfg(windows)]
mod ahead;
mod ambient;
// From ReTerryDavis/ReVIctory b1d65e8bd3/81a5b56a3c: their stand-in, chosen with
// `VICTORY_AMBIENT_RV=1`, and the switches it reads while the title runs.
#[cfg(windows)]
mod ambient_rv;
#[cfg(all(windows, feature = "diagnostics"))]
mod book;
pub mod branding;
#[cfg(all(windows, feature = "diagnostics"))]
mod capture;
// From ReTerryDavis/ReVIctory cac3d3c7: DirectStorage writes in flight
// (VICTORY_COMING_WAITS).
mod coming;
#[cfg(windows)]
mod compose;
pub mod console;
#[cfg(all(windows, feature = "diagnostics"))]
mod copystat;
#[cfg(windows)]
mod cores;
pub mod descriptor;
pub mod device;
#[cfg(windows)]
mod draw;
#[cfg(windows)]
mod drops;
pub mod dxgi;
#[cfg(windows)]
mod external;
#[cfg(all(windows, feature = "diagnostics"))]
mod faultbook;
pub mod fence;
mod fg_camera;
pub mod frame;
#[cfg(windows)]
mod heap_marks;
#[cfg(windows)]
mod heap_twin;
#[cfg(windows)]
mod host;
#[cfg(all(windows, not(feature = "diagnostics")))]
mod own_heap;
/// The F1 settings menu is shown (`host/menu.rs`): the title gets no keyboard meanwhile
/// (read by the input module).
pub static SETTINGS_MENU_OPEN: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);
#[cfg(all(windows, feature = "diagnostics"))]
mod ab;
#[cfg(windows)]
mod indirect;
#[cfg(windows)]
mod inplace;
#[cfg(windows)]
mod land;
pub mod list;
#[cfg(windows)]
mod live;
#[cfg(windows)]
mod memory;
pub mod object;
#[cfg(windows)]
mod picked;
pub mod pipeline;
#[cfg(windows)]
mod pool;
#[cfg(all(windows, feature = "diagnostics"))]
mod popwatch;
#[cfg(windows)]
mod port;
#[cfg(windows)]
mod primitive;
pub mod query;
pub mod queue;
#[cfg(windows)]
mod refresh_policy;
#[cfg(all(windows, feature = "diagnostics"))]
pub mod replay;
#[cfg(windows)]
mod residency;
pub mod resource;
pub mod root;
#[cfg(windows)]
mod safecopy;
#[cfg(windows)]
mod sampler;
#[cfg(windows)]
pub mod shader_cache;
mod shadow;
pub mod signature;
/// The small-card profile (`VICTORY_SMALL_CARD`).
#[cfg(windows)]
pub mod small_card;
#[cfg(windows)]
pub mod streamline;
#[cfg(windows)]
mod sweeping;
mod switch;
#[cfg(windows)]
mod tdr;
#[cfg(windows)]
mod texback;
#[cfg(windows)]
mod texture;
#[cfg(windows)]
mod tiles;
pub mod timeline;
#[cfg(windows)]
pub mod titlewrite;
#[cfg(windows)]
mod upload;
#[cfg(windows)]
mod watch;

#[cfg(windows)]
pub use host::on_failure;
/// Reserves the address space for memory shaders read by address; call it
/// first thing, before the process's other allocations can fill [4 GiB, 2^37).
#[cfg(windows)]
pub use upload::reserve_space as reserve_upload_space;

/// Whether `switch` is on now, if it is one of those `VICTORY_AB` turns on and
/// off while the title runs (`ab`).
#[cfg(all(windows, feature = "diagnostics"))]
pub fn switched(switch: &str) -> Option<bool> {
    ab::pick(switch)
}

/// What the frame is at (`copystat::phase`), for the sampling profiler.
#[cfg(all(windows, feature = "diagnostics"))]
pub fn frame_phase() -> u32 {
    copystat::phase()
}

/// Frames the title has begun (its frame waits that ended), for logs.
pub fn frames_begun() -> u64 {
    frame::current()
}
// The title's calls of its ray-tracing structure builder (`victory_hle`'s
// `bvh_builder`, `VICTORY_RT_NATIVE`; from BackseatDrivers-Unbound/VIctory-AMD-RT
// 9492b0dc).
/// The known build's graphics heap (`VICTORY_HEAP_TWIN`, [`heap_twin`]): how the title asks for
/// it, and the bytes of its first parts, which get no twin. Without this the switch does nothing.
#[cfg(windows)]
pub fn heap_twin_layout(total: usize, prefix: usize, kind: u32) {
    heap_twin::set_layout(heap_twin::Layout {
        total,
        prefix,
        kind,
    });
}
/// The heap to make private memory, when asked for: the kind and size the title asks with.
#[cfg(windows)]
pub fn heap_twin_wanted() -> Option<(u32, usize)> {
    heap_twin::wanted().map(|l| (l.kind, l.total))
}
/// Whether the title's constant buffers are to start on 256 bytes (`VICTORY_CBV_ALIGN=1` with
/// `VICTORY_HEAP_TWIN=1`).
#[cfg(windows)]
pub fn cbv_align_asked() -> bool {
    heap_twin::cbv_align()
}
/// The title's graphics heap is private memory at `[at, at + len)`: its twin is made.
#[cfg(windows)]
pub fn title_heap_private(at: usize, len: usize) {
    heap_twin::heap_private(at, len);
}
pub use coming::{Coming, coming_waits, title_memory_coming};
#[cfg(windows)]
pub use inplace::{
    title_memory_freeing, title_memory_section, title_memory_section_gone, title_memory_view,
};
#[cfg(windows)]
pub use memory::{
    build_input, inputs_on, size_answered, sizes_cpu, structure_copied, structure_copied_answered,
    structure_extent, structure_extent_from, structure_rehydrated, top_level_instances,
};
/// Whether the ray-tracing structure builder's programs may run at all
/// (`VICTORY_BVH_BUILDER=1` or `VICTORY_RT_NATIVE=1`): without it every
/// dispatch the builder records is dropped (`victory_hle`'s `bvh_builder`,
/// `VICTORY_BVH_SKIP`).
#[cfg(windows)]
pub fn structure_builder_asked() -> bool {
    memory::builder_asked()
}
#[cfg(windows)]
pub use shadow::{
    title_memory_gpu_readonly, title_memory_gpu_writable, title_memory_write_combined,
};
#[cfg(windows)]
pub use watch::{
    SoftViews, kernel_writing, soft_view_guards, title_memory_allocated, title_memory_freed,
    title_memory_made_real, title_memory_notes_gathered, title_memory_reading,
    title_memory_remapped, title_memory_remapping, title_memory_splitting, title_memory_unmapping,
    title_memory_written, use_lazy_views, use_soft_views, writing as kernel_will_write,
};
