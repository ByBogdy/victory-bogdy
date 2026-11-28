# Architecture

## Implemented foundation

The Cargo workspace currently contains one dependency-free Rust library, `crates/bogdy-performance`. It is deliberately independent of a graphics API so its policy can be tested before renderer integration.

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

## Runtime integration still pending

The references provide a console loader, API compatibility, shader translation and Direct3D 12 command/resource translation. Those are distinct requirements; a renderer alone cannot execute a console title. Their source is under review and has not yet been imported into this foundation.

Next integration decisions require a pinned source baseline, license/provenance review, reproducible build, diagnostics and a controlled launch. FSR needs actual depth, motion vectors, jitter, exposure and resource-state integration. Frame Generation needs separate timing and validation. No flags or menu entries are published for these unimplemented features.
