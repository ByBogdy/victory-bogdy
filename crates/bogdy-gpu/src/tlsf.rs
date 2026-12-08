//! `BOGDY_TLSF_QUICK_REFUSE` (V1.5, default on; `0` turns it off): a
//! texture heap with no room for a placement says so at once.
//!
//! Each placed texture asks the pool's heaps in turn, fullest first. In the
//! allocator's TLSF search (`BlockMetadata_TLSF::CreateAllocationRequest`,
//! d3d12ma/D3D12MemAlloc.cpp) the list indices started at 0, so a heap whose
//! larger size classes held no block ended in the "full search" over every
//! free block it has, each too small for the request. Starting them at the
//! list count (VulkanMemoryAllocator's fix 59734bb, its issue #343) skips
//! that walk; the block and offset found are the same.
//! Port of larpcity/larp PR #3700 (GPL-3.0; the vendored D3D12MA is MIT).

unsafe extern "C" {
    /// Non-zero (as built): the search's list indices start at the list count.
    static mut bogdy_d3d12ma_quick_refuse: u32;
}

pub(crate) fn quick_refuse() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| {
        crate::lean::on_off(bogdy_core::switches::var("BOGDY_TLSF_QUICK_REFUSE").as_deref(), true)
    })
}

/// Hands the switch to the allocator; called once, before the first texture.
pub(crate) fn apply() {
    let on = quick_refuse();
    // SAFETY: a plain store of a word the allocator reads; made before the first texture is placed.
    unsafe {
        bogdy_d3d12ma_quick_refuse = u32::from(on);
    }
    if !on {
        tracing::info!("placed textures: a full heap walks its free list before it refuses (BOGDY_TLSF_QUICK_REFUSE=0)");
    }
}
