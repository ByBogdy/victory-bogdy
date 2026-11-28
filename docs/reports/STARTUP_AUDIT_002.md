# Startup audit 002 — AMD preload regression investigation

Date: 2026-11-28. Application: clean 0.2.0 experimental build of `610da422aaae39c3e431ca91ad0f223a3fdab56c`, SHA-256 `29fef0a753575261c3faf5507369784d6e36a75d519545c47a469f49ae61e6c9`. Two private beta runtime logs were reviewed; their association with this artifact is based on the saved launcher, not an embedded build identifier in those older captures. New captures verify the selected executable against its manifest. No raw logs or machine identifiers are published.

## Observed result

The operator reports about 30 FPS in menus and 3–4 FPS inside the game. They report about 15 FPS with the original GitHub NVIDIA package, Series X, DLLs/options and frame generation requested. Its exact binary/version, scene, output resolution, effective provider activation and rendered-versus-generated FPS were not captured here. This is not a matched A/B result.

The later beta log corroborates the large slowdown. These are changing-workload interval averages, not frame-time percentiles:

| Selected interval | FPS | ms/frame | Preparing | Buffer-copy component | Texture component | GPU-wait component | Copying back |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Menu-like, four draws | 30.8 | 32.5 | 3.5 ms | 1.1 ms | 0.8 ms | 0.9 ms | 0.6 ms |
| World workload, 5,436 draws | 2.7 | 373.6 | 141.6 ms | 72.3 ms | 31.3 ms | 39.1 ms | 51.5 ms |
| World workload, 4,908 draws | 2.7 | 367.3 | 255.6 ms | 71.0 ms | 148.5 ms | 27.1 ms | 46.0 ms |
| World workload, 4,804 draws | 3.2 | 311.4 | 118.0 ms | 62.7 ms | 47.0 ms | 16.0 ms | 56.2 ms |

Components overlap or cover different threads; do not sum them as a frame decomposition. Earlier streaming intervals reached 0.2 FPS / 4,799.2 ms and hundreds of pending pipelines. The final three world-workload summaries had 17, 2 and 2 pipelines being made, so a large compilation backlog alone does not explain the later slowdown. Missing-pipeline draws and indirect work omissions still occurred.

Texture-refresh instrumentation, aggregated across threads, reports 468.0 ms/frame in one late interval, 424.4 ms of it waiting for title-memory remapping. Another reports 250.7 ms, 209.3 ms of it on that wait. These aggregates are not independent critical-path timings. The queue-clock instrumentation also reports long periods with no runtime GPU work queued; it is not a hardware whole-GPU utilization measurement.

The final beta run ended with **host GPU device removal, error 0x887A0006**. It must not be described as a clean, stable gameplay run. This investigation does not establish which command caused the failure.

## Confirmed configuration differences

The reviewed pinned NVIDIA `scripts/play-foxhound.ps1` explicitly enables `VICTORY_TEXTURE_NO_WAIT=1`, uses `VICTORY_TEXTURE_STAGE_MS=16` and `VICTORY_TEXTURE_CATCHUP=0`. The beta AMD profile contains none of these settings. In the imported core, texture refresh waits by default; the staging budget defaults to 250 ms and can triple to 750 ms with a backlog. These are ceilings/branch settings, not guaranteed actual per-frame costs.

The NVIDIA launcher also enables several submission/copy options absent from the minimal AMD profile. Some core features already default on, so absence alone is not proof that every such feature is disabled. In this beta log, submission joining and buffer-copy joining are explicitly inactive. The console differs too: beta used Series S, while the user reports Series X for NVIDIA. Requested FG/DLL settings do not demonstrate that the corresponding provider actually activated on Radeon.

The immediate falsifiable hypothesis is that blocking texture refresh contributes substantially to the stall. The budget and submission differences remain separate follow-ups. This is not evidence that the GPU hardware is too slow or that all missing settings can be enabled safely together.

## Isolated next experiment

The launcher now accepts `-TextureNoWait`. It sets only `VICTORY_TEXTURE_NO_WAIT=1` after clearing inherited runtime switches. The existing AMD binary does not overwrite this setting. The executable, console selection, shader settings, cache paths and disabled FG remain the same as the baseline invocation.

For the first local comparison, preserve Series S and the exact existing executable path from `PLAY_AMD_PRELOAD.cmd`; the private `PLAY_AMD_NO_WAIT.cmd` differs only by this switch. Do not rebuild, clear caches, add a preparation pass, enable FG or change the console for this pair. Revisit the same saved scene/camera for comparable intervals; run baseline/trial in alternating order and distinguish initial streaming from a settled scene. Cache warming/order can still bias the result. Stop and retain logs if GPU failure recurs. Inspect textures for late/missing updates as well as frame rate.

A later Series X comparison must give both arms the same output/profile/provider settings and report rendered and presented frames separately. Budget changes, submission joining and warm PSO replay are separate experiments after this pair.

Private launch JSON now records the executable SHA-256, verified build-manifest source identity, console, cache profile and experiment switch. The private monitor no longer hardcodes the alpha commit; it verifies the running artifact manifest/hash. Neither process counters nor launcher tests establish FPS.

Five synthetic launcher cases passed: baseline isolation/restoration, the one-switch trial and matching artifact/console, manifest-mismatch rejection, environment restoration after runtime failure, and unknown identity for a missing manifest. No title code or GPU workload ran in these tests. The real artifact passed a hash-verified `-InspectOnly` PE inspection (exit 0); this did not bind or execute title code. **No post-change gameplay improvement is claimed; the next trial requires operator scene interaction.**
