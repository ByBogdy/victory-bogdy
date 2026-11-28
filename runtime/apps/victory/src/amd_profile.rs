// SPDX-License-Identifier: GPL-3.0-or-later
// Portable preparation/submission settings reviewed in the pinned NVIDIA
// reference's Play profile; proprietary upscaler/mod download paths are absent.
#[cfg(windows)]
pub fn apply() {
    // Apply identically to precompile workers and title runs, so the cache
    // fingerprints describe the same translator/resource settings.
    const SETTINGS: &[(&str, &str)] = &[
        ("VICTORY_PIPELINE_BOOK", "1"),
        ("VICTORY_THIN", "1"),
        ("VICTORY_TEXTURE_POOL", "1"),
        ("VICTORY_HEAP_SYNC_FIRST", "1"),
        ("VICTORY_SYNC_IN_PLACE", "1"),
        ("VICTORY_SPANS_QUICK", "1"),
        ("VICTORY_SYNC_FINE", "1"),
        ("VICTORY_HEAP_SYNC_AT_SUBMIT", "1"),
        ("VICTORY_DLSS", "0"),
        ("VICTORY_FRAMEGEN", "0"),
        ("VICTORY_FSR_FRAMEGEN", "0"),
    ];
    for (key, value) in SETTINGS {
        // SAFETY: Windows supports process environment updates, and this
        // initializer runs before the GPU/runtime workers are started.
        unsafe { std::env::set_var(key, value) };
    }
}
