# AMD gameplay observation and upstream review — audit 003

Date: 2026-11-28. This records one operator-reported gameplay session and a bounded diagnostic capture. It is not a controlled before/after benchmark or proof of complete rendering.

## Artifact and conditions

- Actual released application: [v0.2.0-beta.1](https://github.com/ByBogdy/victory-bogdy/releases/tag/v0.2.0-beta.1).
- Exact clean executable source: `1cf15caa4c8e738b94e16c0395d5334eb1d84196`.
- Executable SHA-256: `c73c6bd9795c6bfa85e507692d6444ebd6dc317ffb821da771b0cf0f82825f64`.
- Series S, portable submission/copy/texture profile, native PC FSR quality, analytical FSR generation requested, prepared cache, same final executable path as preparation.
- The operator reported **15–16 FPS constant in gameplay**, then closed the game. Exact scene, camera, traversal, visual correctness and frame pacing were not independently observed.
- The runtime started at 10:36:06 UTC and ended at 10:41:31 UTC with exit code 0. This does not establish long-term stability.

The monitor requested 60 seconds and ran for 60.340 seconds, collecting 45 process samples. Their timestamps span 10:38:50.933–10:39:50.002 UTC (59.069 seconds). Eleven host FPS summaries fall inside that span. Sampling overhead is present. Generation was switched off at 10:39:10.629 UTC and back on at 10:39:12.007 UTC; therefore this is a mixed observational capture, not a clean off/on comparison.

## Runtime interval summaries

These are statistics of eleven approximately five-second runtime summaries, not individual frame samples. Their medians are not frame-time percentiles or a precise whole-minute average.

| Metric | Minimum | Median | Maximum |
| --- | ---: | ---: | ---: |
| Base FPS | 13.0 | 14.4 | 15.2 |
| Mean frame time within each interval, ms | 65.8 | 69.3 | 77.2 |
| Host preparation, ms/frame | 50.3 | 52.3 | 60.3 |
| Copy preparation, ms/frame | 26.8 | 30.3 | 35.0 |
| Texture preparation, ms/frame | 1.1 | 1.3 | 1.8 |
| Copying back, ms/frame | 16.6 | 20.1 | 25.3 |
| Draws/frame | 4,999 | 5,166 | 5,868 |
| Draws/frame without a host pipeline | 271 | 284 | 305 |
| Pipelines being made at summary time | 0 | 0 | 0 |
| Indirect/ray-tracing draws deliberately omitted per frame | 552 | 591 | 630 |

The operator's 15–16 FPS reading and the captured 13.0–15.2 interval range are separate observations. Preparation/copy work is the largest reported CPU-side component; copies and readbacks are the next profiling targets. These nested or potentially overlapping timings must not be added as independent costs. Missing host pipelines with zero currently being compiled are not evidence that more background warmup alone will restore those draws. Existing unsupported pipeline-method and depth-plane warnings remain. A visually complete or correct frame is not established.

Excluding the first short-delta CPU sample, median process CPU was 77.0% of the machine, range 61.1–84.7%. Process working set was 21,890–22,091 MiB; private allocation 28,893–29,186 MiB. Four of six GPU-counter snapshots were available: dedicated usage 11,686–11,747 MiB and shared usage 11,165–11,242 MiB. The other two queries failed. These are Windows counter observations, not a diagnosis of residency or a summed GPU utilization percentage. Temperatures were unavailable. No raw counter identifiers are published.

## FSR evidence and presentation limit

This session advanced beyond the previous initialization-only smoke. The log contains a successful first-use **PC FSR temporal upscale recorded** message, analytical generator context/preparation evidence and presents with generation enabled. A first-use message is not a per-frame dispatch count. Five generation summary lines timestamped within the capture report a total of 727 presents with it on, 68 off and zero failed prepare dispatches. Their counter windows are not exactly aligned with the process-capture boundaries.

Those counters establish the active bridge/configuration path, not independently measured generated display throughput. The inherited `streamline/fsr.rs::shown_per_frame` returns the nominal multiplier two while FSR is on; title/panel generated-FPS text based on that multiplier is an estimate. No verified doubling, 30 generated FPS, 30 real FPS, interpolation image quality or input-latency result is claimed. The brief off/on toggle does not establish a generation speedup.

The full inspected runtime log had no `ERROR` or GPU-device-removal entries and ended at operator closure with code 0. Warnings and rendering omissions above still apply.

## Completed offline preparation

The final observer confirmed preparation process exit 0 before this session:

- 34 supported carriers, eight files over 2 GiB excluded; originals read only.
- 25,782 cached shader containers; 203 unsupported; shader phase 330 seconds. Unsupported: 198 without a supported stage, five descriptor-read-as-data cases.
- 83,585 known PSO recipes visited. Replay produced 83,515 processed results, including five without a host pipeline; 70 recipes ended their isolated worker. Thus 83,510 reported host-pipeline successes, five refusals and 70 isolated crashes; these are not 83,585 successfully warmed pipelines.
- Replay wall time 4,110 seconds. Then 3,160 of 3,160 startup/slow pipelines entered the host library in 738 seconds.

This is offline preparation, not rendered frames. Earlier slow-run comparisons used different memory pressure and an incompletely prepared cache, among other changes; no isolated causal speedup is assigned to one setting.

## Console startup observation

A preceding visible PowerShell/Tee launch stopped advancing its log shortly after startup while the runtime continued consuming CPU. The operator could open Notepad but could not open PowerShell/Terminal. Backend PowerShell commands still ran. A local diagnostic relaunch used the same executable/profile with `CreateNoWindow` and asynchronous direct stdout/stderr file copies, bypassing the terminal output path; this progressed into the reported gameplay session.

This is a working local bypass and a suspected console/output problem, not a proven Windows Terminal root cause. No Windows setting, driver or security policy was changed. The private diagnostic wrapper is not included in the published beta or installed as a service. The public launcher still uses the original console/Tee path; robust launcher logging is a follow-up. No raw logs or local paths are distributed.

## Upstream review

GitHub default-branch heads and pinned comparisons were queried on 2026-11-28. These are source references; their README performance claims are not local benchmarks.

| Repository | Current reviewed head | Change since prior review |
| --- | --- | --- |
| [VIctory-NVIDIA](https://github.com/trustno1-coder/VIctory-NVIDIA/commit/63b902fe1720a5188ee79d94a88c8de0470f6349) | `63b902fe1720a5188ee79d94a88c8de0470f6349` | One new commit beyond last surveyed `8fc2254`; 56 beyond integrated `64d4931` |
| [DexNom/VIctory](https://github.com/DexNom/VIctory/commit/4ad869278a348826516e9c3255ff3fd5a947c7c7) | `4ad869278a348826516e9c3255ff3fd5a947c7c7` | Unchanged |
| [eikkapine/victory-amd](https://github.com/eikkapine/victory-amd/commit/def438032d5ca49969d8f6fbac5c89ddc4080104) | `def438032d5ca49969d8f6fbac5c89ddc4080104` | Unchanged |
| [MrSkelee AMD](https://github.com/MrSkelee/VIctory-MrSkele-AMD/commit/edb370c34de799b7412c7dcc341a1e4737e2fbc0) | `edb370c34de799b7412c7dcc341a1e4737e2fbc0` | Unchanged |
| [Grimkaaah](https://github.com/Grimkaaah/Victory-Grimkaaah/commit/7dbe79318f5a3f624b917f1d6ab59b78a13250f8) | `7dbe79318f5a3f624b917f1d6ab59b78a13250f8` | Unchanged |
| [AMD megafork](https://github.com/rorodev6/victory-megafork-amd/commit/8e0002e38bec1120ed758741d84fe0648fb386cc) | `8e0002e38bec1120ed758741d84fe0648fb386cc` | Unchanged |
| [Official AMD SDK](https://github.com/GPUOpen-LibrariesAndSDKs/FidelityFX-SDK/commit/7539ae8b6568ad29ed78a753404351daf3b5cca7) | `7539ae8b6568ad29ed78a753404351daf3b5cca7` | Unchanged, v2.4.0 |

The new NVIDIA commit re-enables `VICTORY_SLOT_EVICT`, `VICTORY_ALLOCATOR_TRIM` and `VICTORY_BUDGET_PACK` in its launcher and adds Series S picture choices coupled to DLSS. The memory controls are candidates for separate implementation review and measured experiments, not defaults enabled here. The commit specifically reports a title division-by-zero failure at 540p through guest FidelityFX without DLSS, so its resolution menu must not be transplanted blindly into AMD's path. No new upstream renderer code or settings were imported for this audit.

## Reproduction and next work

Private evidence retains the exact launch metadata, separate runtime output, final preparation aggregates and `MONITOR_PERFORMANCE.ps1 -DurationSeconds 60` capture. Source inspection identifies the nominal FSR display multiplier; public values above are sanitized aggregates. Required source validation accompanies publication; it is not a gameplay benchmark.

Preserve the tested executable/cache. First improve launcher output isolation with a tested optional path, then profile copies/readback in a reproducible scene and examine missing-pipeline causes. Compare generation off/on in the same session with sufficiently long fixed-scene arms and independent presentation telemetry. Separate upscaler-only and generation CLI launches request texture budgets 90/80, respectively, so those convenience profiles change more than generation. No new application binary was built or substituted for this report.
