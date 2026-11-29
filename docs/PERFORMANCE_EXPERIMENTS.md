# Performance comparison runs

`scripts/PLAY_AMD.ps1 -Experiment <name>` starts the same executable with one fixed, named set of runtime switches, so two runs in the same place compare one change. The launcher clears every other `VICTORY_*` variable; the portable profile keeps a value chosen here instead of its own. The set is recorded in the launch metadata (`Experiment`, `LauncherOverrides`). Not for normal play.

| Name | Switches | Compares |
| --- | --- | --- |
| `none` (default) | — | The build as released |
| `ro-off` | `VICTORY_GPU_RO_SKIP=0` | Shader UAV writes declared over read-only GPU pages again (before beta.9) |
| `beta10-extra` | `VICTORY_MERGE_STRIPES=1`, `VICTORY_BURY_THREAD=1`, `VICTORY_TITLE_AFFINITY=ignore` | Beta.10's opt-in changes together: 64-stripe merge lock (VIctory-NVIDIA #1561 part B), COM releases on a thread of their own (#1358), the title's thread affinity calls ignored (Marvisak #3635) |
| `fault-ask-old` | `VICTORY_FAULT_ASK=1` | Write faults ask Windows about a block another thread is opening again, as before foxhound 4349ab56 |
| `stale-old` | `VICTORY_STALE_TEXTURES=start` | Beta.10's stale rule: a written view nulls neighbouring slots whose start falls in its 4 KiB head (beta.11 re-uploads them instead) |
| `textures-extra` | `VICTORY_SMALL_WHEN_FULL=1`, `VICTORY_TEXTURE_PRIORITY=1`, `VICTORY_RECHECK_LAST=1`, `VICTORY_KEPT_SWEEP=120` | Beta.11's opt-in texture changes: small levels instead of waiting when the card is full, high residency priority for texture blocks, periodic rechecks last, lost swaps remade |
| `sky-sharp` | `VICTORY_EARLY_NOT=all`, `VICTORY_UPSCALE_LOD_BIAS=-0.4` | **Changes the picture:** no early pipelines list (a reported cause of blocky skies) and a -0.4 LOD bias for the 1080p scene shown at 1440p; needs `-Picture 1080p-to-1440p`; its first run makes the changed pipelines (hundreds at once) |
| `stale-off` | `VICTORY_STALE_TEXTURES=0` | A view the title writes never makes older neighbouring texture views stale |
| `sky-log` | `VICTORY_SKY_SAMPLERS=1` | Diagnostics: logs each distinct sampler with its filter, anisotropy, LOD values, address modes and the draw's view and target sizes (for the blocky sky) |
| `force-linear` | `VICTORY_FORCE_LINEAR=1` | Experiment that **changes the picture**: point min/mag filters become linear (comparison, min/max and anisotropic untouched); the first run recompiles pipelines |
| `listed-batch` | `VICTORY_LISTED_BATCH=1` | Listed descriptor copies as one scatter `CopyDescriptors` per 64 instead of `CopyDescriptorsSimple` runs (AMD's RDNA guide prefers the simple form) |
| `fewer-threads` | `VICTORY_THIN_THREADS=6`, `VICTORY_PIPELINE_WORKERS=4`, `VICTORY_DSTORAGE_WORKERS=6` | Fewer worker threads on a 6-core/12-thread CPU (defaults 8, 8 and one per logical processor), against oversubscription |
| `beta8-defaults` | `VICTORY_CARD_AWAKE=1`, `VICTORY_PLACED_ORDER=0`, `VICTORY_FAULT_UNLOCKED=0`, `VICTORY_PASSES_HOT=0`, `VICTORY_TEXSPK_PASS_MS=0` | The portable profile as it was before beta.9 adopted the NVIDIA reference's values |

Beta.9's portable profile uses the NVIDIA reference's values (`CARD_AWAKE=0`, `PLACED_ORDER=1`, `FAULT_UNLOCKED=1`, `PASSES_HOT=1`, `TEXSPK_PASS_MS=8`) after a same-place comparison on an RX 9060 XT + 6-core Zen 2 (audit 013). What each trades, from the code's own notes: `CARD_AWAKE=0` stops the compute job kept running between submissions (the reference measured it slower on its card); `PLACED_ORDER=1` refuses a submission for a placed copy only when the copy really sits behind card work; `FAULT_UNLOCKED=1` lets write faults open a guarded block without the guards' lock; `PASSES_HOT=1` keeps helpers awake through a submission; `TEXSPK_PASS_MS=8` caps a frame's passes over index-picked textures at 8 ms, so such a texture may show a frame or more later in a burst. None changes resolution, shaders or textures' quality.

A set becomes a default only after it is measured on the same route against `none`, with the frame line, the submitting thread's split line and errors compared.