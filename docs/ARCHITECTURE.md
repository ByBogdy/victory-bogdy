# Architecture

## Implemented foundation

The outer Cargo workspace contains the dependency-free `crates/bogdy-performance` library. The separate `runtime/` workspace imports the attributed DexNom compatibility modules and links this original library into the Windows command-line application. Dynamic-resolution policy remains independent of actual GPU integration.

| API | Behavior | Limits |
| --- | --- | --- |
| `summarize` | Real FPS from total frame duration; 1% and 0.1% lows from the slowest frame-time samples | Caller must supply rendered-frame durations, excluding generated frames |
| `ResolutionController` | GPU-time smoothing, hysteresis, bounded scale changes and an eight-sample cooldown | GPU timestamps and renderer resource resizing are not integrated |
| `sample(cpu_ms, gpu_ms)` | Avoids reducing resolution when the CPU exceeds the frame target and dominates the GPU | Simultaneous bottlenecks need real profiling |
| `internal_1080p` | Computes internal dimensions aligned to eight pixels for a 1920×1080 output | Does not allocate textures or activate an upscaler |
| `may_promote` | Compares repeated, matching benchmark scenarios | Screening logic; cannot independently verify that a capture came from gameplay |

The promotion policy requires at least three trials per version and 60-second scenarios, at least 5% improvement in median real FPS and no more than 2% regression in median 1% lows. Scene, settings, resolution, environment label, cache state and generated-frame setting must match. It does not certify universal stability or the 30-FPS goal.

## Development flow

Reviewed source → local commit → format/tests/lint/publication checks → GitHub push → independent Actions validation → separate Spanish/English Discord notifications.

Automatic publication uses a repository-local Git hook. Private system diagnostics live outside this public source checkout. A failed publication retains the local commit. No process continuously installs releases on the user's computer.

## Experimental runtime integration

The pinned DexNom source now supplies the console loader, API compatibility, shader translation and Direct3D 12 command/resource translation under `runtime/`. These are distinct requirements; a renderer alone cannot execute a console title. Application compilation, executable inspection and import binding have passed locally. Title execution/rendering are not yet verified.

Bogdy removes embedded binary format tables and automatic ownership assertions, adds traceable build/release tooling and its frame-statistics command, and prevents build-machine paths being embedded by the asset policy. Source-tree markers still prevent derived-data writes into either source workspace. External data tests are explicit rather than silently represented as run.

Next is a controlled launch. FSR still needs verified depth, motion vectors, jitter, exposure and resource-state handling. Frame Generation needs separate implementation, timing and validation. No working FSR/FG mode is claimed.
