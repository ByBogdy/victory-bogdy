# Gameplay audit 004 — beta.2 peaks, incomplete textures and crash

Date: 2026-11-28. This is an exploratory operator-driven session, not a matched benchmark. The operator reports playable peaks approaching 20 FPS, partly loaded textures, and a sudden crash. Independent visual observation was unavailable.

## Release identity and recommendation

The tested [v0.2.0-beta.2](https://github.com/ByBogdy/victory-bogdy/releases/tag/v0.2.0-beta.2) executable is from clean signed source `c620b6af327e476b408baf041b4a149e6b3900e0`, SHA-256 `063503f3c5ea59fce49174a9dfb854716a364aa3323c5260c5483c8378639543`. ZIP SHA-256: `d1bd2dc883c48690cb8c9245f5d2983eff8a20e7cee9f0b5677cc2693c9347b6`. Eleven package entries and server digest were checked. No game/SDK binaries, caches, symbols or private logs are distributed.

Keep [v0.2.0-beta.1](https://github.com/ByBogdy/victory-bogdy/releases/tag/v0.2.0-beta.1), source `1cf15ca`, as the more stable observed reference so far. Its earlier operator-reported constant 15–16 FPS session closed normally; [audit 003](GAMEPLAY_AUDIT_003.md) records its limits. This recommendation does not establish general stability or complete rendering. Beta.2 is retained as a traceable experiment, not promoted as its stable replacement. No new runtime binary is produced by this report.

## Conditions and interval evidence

Series S, portable profile, quality upscaling, explicit texture room 80, profile recording, direct-file output. Generation was requested ready but initially off; immediate presentation and the direct-recording experiment were not selected. Offline preparation was skipped for the existing warmed cache. A new executable path may still incur driver warmup. The operator actively played rather than holding a fixed camera/scene.

A requested 60-second process/GPU capture contains 43 process samples, 11:52:11.021–11:53:10.785 UTC (59.764-second sample span), and twelve runtime interval averages:

| Interval ending UTC | Base FPS | Draws/frame | Missing host pipelines/frame |
| --- | ---: | ---: | ---: |
| 11:52:11 | 18.8 | 2,624 | 282 |
| 11:52:16 | 18.7 | 2,670 | 262 |
| 11:52:21 | 18.1 | 2,824 | 245 |
| 11:52:26 | 17.7 | 2,624 | 225 |
| 11:52:31 | 18.1 | 3,549 | 220 |
| 11:52:37 | 17.8 | 2,845 | 222 |
| 11:52:42 | 15.6 | 2,102 | 305 |
| 11:52:47 | 16.8 | 2,026 | 224 |
| 11:52:52 | 26.3 | 969 | 74 |
| 11:52:57 | 202.9 | 2 | 0 |
| 11:53:02 | 378.8 | 3 | 0 |
| 11:53:08 | 8.8 | 6,887 | 2,235 |

The eight intervals before the large workload transition span 15.6–18.8 FPS, median 17.95. This explicitly selected segment is not the whole minute's result or a sustained-session average. The sparse-drawing 26.3/202.9/378.8 intervals do not establish world FPS; their UI/loading cause was not independently observed. The final heavier interval fell to 8.8, and a later run interval at 11:55:30 was 7.8. These changing workloads prevent a matched speedup claim against beta.1's 13.0–15.2 diagnostic intervals, which involved substantially different draw counts. Interval statistics are not per-frame percentiles.

Median process CPU was 71.4% of machine capacity over 42 samples after excluding the initial delta. Working set ranged 21,016–23,472 MiB; private memory 27,906–29,682 MiB. Two available GPU-memory samples reported 11,600–11,681 MiB dedicated and 10,196–10,219 MiB shared usage; unavailable samples are not zeros. These counters do not establish physical residency, spill or a summed GPU utilization. Sampling adds diagnostic overhead; temperatures were unavailable. Preparation/copy/readback intervals overlap and must not be added as independent costs.

Missing pipelines, deliberately omitted indirect/ray-tracing draws, texture upload waiting/unmapped records and card-capacity messages remain. The operator's texture report is therefore an unresolved correctness issue. Faster intervals with reduced work do not establish a valid optimization or a complete picture.

## Generation and failure

All 49 recorded generation-summary windows report generation OFF: 23,938 off presents, zero on, zero failed prepare dispatches. All 49 generation callback summaries report zero calls, accepted dispatches, requested outputs and failures. Counter coverage ends with the last emitted summaries, not necessarily the final frame. This session never validates active interpolation, generated display throughput or physical presentation rate.

The runtime launched at 11:46:58 UTC and exited at 11:55:44 UTC with signed exit `-1073741819`, hex `0xC0000005`, after approximately 8m46s wall time. Private title crash handling ran shortly before exit. No ERROR or GPU-device-removal entry was observed in the runtime log. The exit code identifies an access violation; it does not locate the faulty instruction or establish whether title/runtime/resource lifetime caused it. Generation was off, but its initialized SDK swapchain remained present, so absence of callback work does not exclude that component. Partial textures and crash proximity do not establish causation. Private crash context/dump and machine identifiers are deliberately excluded.

## Validation and next step

The clean optimized Rust 1.98.1/znver2 application, binary privacy scan, exact provider probe (4.1.2 upscaler, analytical 3.1.6 generator, 3.1.7 swapchain), hash-verified inspection and no-execute binding passed. Required source checks passed 80 selected Rust cases/ten synthetic launcher cases with nine explicit format omissions; one separate real D3D12 alias-lifetime case passed. Signed [PR #6](https://github.com/ByBogdy/victory-bogdy/pull/6) merged as `d418ac4`; [post-merge CI](https://github.com/ByBogdy/victory-bogdy/actions/runs/46141317667) passed validate and separate Spanish/English 0011 notification requests. These checks do not override the observed crash.

Preserve beta.1 and both exact binary paths/caches. Diagnose the crash and texture completeness first, then repeat one scene with one control changed at a time. Compare active generation only after stability permits it, and keep rendered FPS separate from callback work and measured display throughput. No global Windows/driver/BIOS/security/power changes were performed.
