//! Our implementation of the Xbox system API surface.
//!
//! A title imports from three kinds of DLLs, and each gets its own policy:
//!
//! | kind | examples | handled by |
//! |------|----------|------------|
//! | Windows API sets the console shares with PC | `api-ms-win-core-synch-*`, `ws2_32.dll` | host pass-through, overridden here where console behaviour differs (paths, memory) |
//! | console-only system APIs | `xgameruntime.dll`, `xmem.dll`, `d3d12_xs.dll` | implemented here, in [`modules`] |
//! | anything else | | an unimplemented-import stub from the loader |
//!
//! Resolution order for every import: an implementation in [`modules`],
//! then the host if [`HostPolicy`] allows that DLL, then `Missing`.

/// Asserts a struct's size and field offsets against the Xbox console ABI.
#[cfg(test)]
macro_rules! assert_layout {
    ($t:ty, $size:expr, { $($field:ident: $offset:expr),* $(,)? }) => {{
        assert_eq!(::core::mem::size_of::<$t>(), $size, "size of {}", stringify!($t));
        $(
            assert_eq!(
                ::core::mem::offset_of!($t, $field),
                $offset,
                "{}.{}",
                stringify!($t),
                stringify!($field)
            );
        )*
    }};
}

pub mod cpureport;
pub mod discord;
pub mod firstperson;
mod host;
pub mod population;
pub mod mousehook;
pub mod modules;
mod registry;
pub mod rainrange;
pub mod vehicle;
pub mod runtime;
pub mod mapmouse;
pub mod menu_hold;
pub mod settings;

pub use host::HostPolicy;
pub use registry::{HleExport, HleModule, registry};
pub use bogdy_gpu::bvh;
pub use bogdy_gpu::device_removed_summary;
pub use bogdy_gpu::cardmem;
pub use bogdy_gpu::cardzones;
pub use bogdy_gpu::dlss;
pub use bogdy_gpu::dlssfg;
pub use bogdy_gpu::ffx;
pub use bogdy_gpu::fsr;
pub use bogdy_gpu::sharpen;
pub use bogdy_gpu::console;
pub use bogdy_gpu::unsupported;
pub use bogdy_gpu::copyback;
pub use bogdy_gpu::descriptor::translate_as_host;
pub use bogdy_gpu::reflex;
/// VIctory Bogdy V2.0: the card's real vendor (NVIDIA paths, AMD unchanged).
pub use bogdy_gpu::vendor;
pub use bogdy_gpu::{fence::wait_on_address, opt_fence_wait};
/// V2.1 core W2 (`BOGDY_CORE_WAITS`): waited fence qwords woken by landed writes.
pub use bogdy_gpu::{core_waits, fence::{stored_wakes, waited_begin, waited_done}};
pub use bogdy_gpu::antilag;
pub use modules::xmem::alias_pool_pages;
pub use bogdy_gpu::title_wc_heap;
pub use bogdy_gpu::wcdemand;
pub use bogdy_gpu::descriptor::view_slot_freed;
pub use bogdy_gpu::descriptor::view_slot_freeing;
pub use bogdy_gpu::heapfeed;
pub use bogdy_gpu::mips;
pub use bogdy_gpu::slotfree;
#[cfg(feature = "diagnostics")]
pub use bogdy_gpu::tableslots;
pub use bogdy_gpu::rootsize;
pub use bogdy_gpu::pager;
pub use bogdy_gpu::v12;
pub use bogdy_gpu::pieces;
pub use bogdy_gpu::streamed;
pub use bogdy_gpu::tablefill;
pub use bogdy_gpu::texevents;
pub use bogdy_gpu::wcheap;

use bogdy_loader::{ImportResolver, Provenance, Resolution};
use bogdy_pe::ImportSymbol;

/// Resolves a title's imports against our runtime and the host.
#[derive(Debug, Default)]
pub struct HleResolver {
    pub host: HostPolicy,
}

impl HleResolver {
    pub fn new(host: HostPolicy) -> Self {
        HleResolver { host }
    }

    /// Where an import would come from, without binding anything.
    pub fn classify(&self, dll: &str, symbol: &ImportSymbol) -> Option<Provenance> {
        match self.resolve(dll, symbol) {
            Resolution::Found { provenance, .. } => Some(provenance),
            Resolution::Missing => None,
        }
    }
}

impl ImportResolver for HleResolver {
    fn resolve(&self, dll: &str, symbol: &ImportSymbol) -> Resolution {
        // Ordinal imports look up `#n`.
        if let Some(address) = registry::lookup(dll, &symbol.to_string()) {
            return Resolution::Found {
                address,
                provenance: Provenance::Hle,
            };
        }
        match self.host.resolve(dll, symbol) {
            Some(address) => Resolution::Found {
                address,
                provenance: Provenance::Host,
            },
            None => Resolution::Missing,
        }
    }
}
