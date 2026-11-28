# Startup audit 001 — alpha.1

Date: 2026-11-28. Tested source: `bd71936ffde08d2e75823cf4bc2f96e555453176`. Binary SHA-256 and build conditions are supplied in the matching release manifest. This report contains sanitized aggregates; raw logs, screenshots and machine identifiers are not published.

## Result

The title executable was inspected and bound with zero unresolved imports, then executed. The operator reached menus/loading and reported approximately 30 FPS there. The run subsequently stalled severely while loading progressed and was closed manually. **No sustained playable scene or 30-real-FPS gameplay result was verified.**

The final observed shutdown exited with code 0 after the window-close path; the runtime logged a suspension timeout during shutdown. This is not evidence of a clean gameplay session, nor a confirmed access-violation crash.

## Evidence

The runtime log contains 21 interval-averaged presentation samples. Those samples span changing workloads; they are not a per-frame capture and must not be averaged as an equivalent gameplay benchmark.

| Stage | Observed runtime telemetry | Interpretation |
| --- | --- | --- |
| Menus/loading UI | Around 30 FPS, about 33.3 ms per presentation interval | Corroborates the operator's menu/loading observation |
| Streaming transition | 2.2–2.3 FPS, about 428–459 ms | Severe loss of progress; not usable gameplay |
| Heavier submitted batches | 0.0–0.3 rounded FPS; reported intervals about 2.95–24.18 seconds | Multi-second stalls; `0.0` is rounded telemetry, not proof that no work ran |
| Pipeline backlog | Hundreds being built; one sample reported 930 pending and 942 dropped draws | Pipeline compilation/availability is a demonstrated problem |
| Texture management | Allocator reached its configured VRAM texture budget; thousands of queued textures | Resource pressure/backlog, not proof of physical GPU memory exhaustion by itself |
| Host work | One sample reported about 478 MB copied and 560 ms of preparation per interval | Large CPU-side transfers/preparation coexist with the stalls |

Independent process observation covered about 45.5 seconds with 40 samples, until manual closure:

| Metric | Observed value |
| --- | ---: |
| Time-weighted process CPU use, share of whole machine | About 50.5% |
| Peak working set | About 11,235 MiB |
| Peak private committed bytes | About 25,761 MiB |
| Peak process dedicated GPU memory counter | About 12.32 GiB |
| Peak process shared GPU memory counter | About 5.03 GiB |

GPU counters were available for four snapshots; one query was unavailable. Peaks are independent and need not be simultaneous. Shared GPU memory does not by itself identify a fault. Sampling overhead was present. Temperature, effective clocks, power, end-to-end latency, 1% lows and 0.1% lows were not captured reliably and are not invented.

Logs also recorded deferred storage requests awaiting their page arrays and a small number of invalid/unresolved resource-view warnings. No improvement is attributed to a Windows tweak; no global tuning was applied.

## Bottleneck hypotheses and next experiments

1. Record and prebuild full graphics/compute pipeline recipes rather than only translating shader bytes. The current inherited `warm` path can create compute pipelines; it does not reproduce all graphics PSO state.
2. Adapt the reference NVIDIA runtime's known-pipeline recorder, isolated precompile workers and resumable fingerprinted cache. Review the matched module interfaces before transplanting code.
3. Compare texture residency, memory transfers, descriptor handling and budget management with that reference's portable/AMD code paths. Change one coherent component or baseline at a time.
4. Repeat the same loading route with cold and warm caches, recording pipeline backlog and resource pressure separately from menu FPS.
5. Frame Generation is a separate integration requiring valid temporal inputs and presentation synchronization. It cannot make multi-second base-render stalls playable.

The operator recalls about 15 FPS in gameplay using an earlier NVIDIA-reference build on Radeon. That is historical user testimony, not a reproduced A/B benchmark. No improvement percentage is calculated from it.

## Known preparation difference

The NVIDIA reference's `apps/victory/src/warm.rs` records known pipeline descriptions, warms them in bounded child processes and resumes using a fingerprint that includes the device/driver identity and program path. Its GPU/shader build scripts fingerprint translation source and relevant switches. These are real implementation paths under review, not a menu toggle already implemented in this alpha.

Its FSR Frame Generation module requires signed AMD libraries, depth/motion vectors from a valid upscaling path and a compatible submission/swapchain path. Base rendered FPS, generated FPS and presented FPS must remain separate. No frame-generation improvement is claimed in this report.
