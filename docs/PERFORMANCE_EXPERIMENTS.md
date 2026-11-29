# Performance comparison runs

`scripts/PLAY_AMD.ps1 -Experiment <name>` starts the same executable with one fixed, named set of runtime switches, so two runs in the same place compare one change. The launcher clears every other `VICTORY_*` variable; the portable profile keeps a value chosen here instead of its own. The set is recorded in the launch metadata (`Experiment`, `LauncherOverrides`). Not for normal play.

| Name | Switches | Compares |
| --- | --- | --- |
| `none` (default) | — | The build as released |
| `ro-off` | `VICTORY_GPU_RO_SKIP=0` | Shader UAV writes declared over read-only GPU pages again (before beta.9) |
| `beta8-defaults` | `VICTORY_CARD_AWAKE=1`, `VICTORY_PLACED_ORDER=0`, `VICTORY_FAULT_UNLOCKED=0`, `VICTORY_PASSES_HOT=0`, `VICTORY_TEXSPK_PASS_MS=0` | The portable profile as it was before beta.9 adopted the NVIDIA reference's values |

Beta.9's portable profile uses the NVIDIA reference's values (`CARD_AWAKE=0`, `PLACED_ORDER=1`, `FAULT_UNLOCKED=1`, `PASSES_HOT=1`, `TEXSPK_PASS_MS=8`) after a same-place comparison on an RX 9060 XT + 6-core Zen 2 (audit 013). What each trades, from the code's own notes: `CARD_AWAKE=0` stops the compute job kept running between submissions (the reference measured it slower on its card); `PLACED_ORDER=1` refuses a submission for a placed copy only when the copy really sits behind card work; `FAULT_UNLOCKED=1` lets write faults open a guarded block without the guards' lock; `PASSES_HOT=1` keeps helpers awake through a submission; `TEXSPK_PASS_MS=8` caps a frame's passes over index-picked textures at 8 ms, so such a texture may show a frame or more later in a burst. None changes resolution, shaders or textures' quality.

A set becomes a default only after it is measured on the same route against `none`, with the frame line, the submitting thread's split line and errors compared.