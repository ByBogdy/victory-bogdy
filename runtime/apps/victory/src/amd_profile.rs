// SPDX-License-Identifier: GPL-3.0-or-later
// Portable preparation/submission settings reviewed in the pinned NVIDIA
// reference's Play profile; proprietary upscaler/mod download paths are absent.
#[cfg(windows)]
pub fn apply(portable: bool) {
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
        ("VICTORY_PC_FSR", "0"),
        ("VICTORY_FSR_PATH", "0"),
        ("VICTORY_FRAMEGEN_X", "0"),
    ];
    for (key, value) in SETTINGS {
        // SAFETY: Windows supports process environment updates, and this
        // initializer runs before the GPU/runtime workers are started.
        unsafe { std::env::set_var(key, value) };
    }
    if portable {
        // Pinned NVIDIA play-foxhound profile: portable copy/submission and
        // texture scheduling only. No DLSS, mods or hash-based pass omissions.
        for (key, value) in [
            ("VICTORY_JOIN_PARTS", "8"),
            ("VICTORY_RELAY", "2"),
            ("VICTORY_RELAY_COPY", "1"),
            ("VICTORY_WIDE_BACK", "1"),
            ("VICTORY_CARD_REHASH_RUNS", "1"),
            ("VICTORY_JOIN_COPIES", "1"),
            ("VICTORY_CARD_STEPS", "2"),
            // Beta.9: the NVIDIA reference's defaults, measured in one session
            // each on an RX 9060 XT + 6-core Zen 2 (submitting thread 41.2 ->
            // 37.6 ms median; audit 013). `-Experiment beta8-defaults` restores
            // the beta.8 values for comparison.
            ("VICTORY_CARD_AWAKE", "0"),
            ("VICTORY_PLACED_ORDER", "1"),
            ("VICTORY_FAULT_UNLOCKED", "1"),
            ("VICTORY_PASSES_HOT", "1"),
            ("VICTORY_TEXSPK_PASS_MS", "8"),
            ("VICTORY_CARD_BUFFERS_MIN_KB", "64"),
            ("VICTORY_INDIRECT_WINDOW", "1"),
            ("VICTORY_INDIRECT_BATCH", "2"),
            ("VICTORY_UPLOAD_AHEAD", "1"),
            ("VICTORY_SHOW_AFTER", "1"),
            ("VICTORY_MAP_THREADS", "1"),
            ("VICTORY_WC_NO_BACK", "1"),
            ("VICTORY_WC_NO_BACK_MIN_KB", "1024"),
            ("VICTORY_SOFT_VIEWS", "copies"),
            ("VICTORY_RIPE_BLOCKS", "0"),
            ("VICTORY_TEXTURE_NO_WAIT", "1"),
            ("VICTORY_TEXTURE_CATCHUP", "0"),
            ("VICTORY_TEXTURE_STAGE_MS", "16"),
            ("VICTORY_LEVELS_ON_DEMAND", "0"),
            ("VICTORY_PRELUDE_UPLOADS", "1"),
            ("VICTORY_SHOW_NEW_LATER", "1"),
            ("VICTORY_POOL_SMALL", "0"),
            ("VICTORY_TABLED_REREAD", "1"),
            ("VICTORY_QUEUE_HOST_TEXTURES", "0"),
            ("VICTORY_EARLY_DEPTH", "1"),
            ("VICTORY_FRAME_INTERVAL_US", "1000"),
        ] {
            // A value the launcher already chose (its allow-listed comparison
            // sets; it clears every other VICTORY_* variable) is kept.
            if std::env::var_os(key).is_some() {
                continue;
            }
            // SAFETY: selected before starting runtime threads; process state only.
            unsafe { std::env::set_var(key, value) };
        }
    }
}
