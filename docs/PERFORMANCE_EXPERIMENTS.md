# Performance comparison runs

`scripts/PLAY_AMD.ps1 -Experiment <name>` starts the same executable with one fixed, named set of runtime switches, so two runs in the same place compare one change. The launcher clears every other `VICTORY_*` variable; the portable profile keeps a value chosen here instead of its own. The set is recorded in the launch metadata (`Experiment`, `LauncherOverrides`). Since beta.12 the preparation before play (unless `-SkipPreparation`) runs with the same switches, so a set that changes shaders or records new pipelines is prepared before it starts. Not for normal play, except `rt-lite`, which launcher 0.1.2 offers as *Ray tracing (experimental)*.

| Name | Switches | Compares |
| --- | --- | --- |
| `none` (default) | — | The build as released |
| `b18-off` (also `b17-off`) | `VICTORY_TITLE_USED_MB=0` and none of the beta.18 defaults | Beta.18's defaults against the same executable without them |
| `b18m` | see `scripts/PLAY_AMD.ps1` | The beta.18 defaults, by name; the way back from beta.19 |
| `b19c` | beta.18 defaults and `VICTORY_TEXTURE_LOOK_BACKOFF=1`, `VICTORY_INDEX_HEAP_SPANS=1`, `VICTORY_LAZY_BACKS=1`, `VICTORY_LIST_POOL_MOST=192` | Beta.19 without the graphics heap twin |
| `b19d` | `b19c` and `VICTORY_HEAP_TWIN=1` | The defaults of beta.19, by name (without ray tracing) |
| `b20c` | `VICTORY_TWIN_JOIN=1`, `VICTORY_BC_HISTORY_REUSE=1` over beta.19 | Better textures, some black buildings |
| `b20e` | `b20c` and `VICTORY_TITLE_BOOST=1`, `VICTORY_PRESENT_RELEASE=2`, `VICTORY_UPLOAD_AHEAD=0` | Black textures in front |
| `b20h` | `b20e` and `VICTORY_DSTORAGE_PRIORITY=0` | Flicker, black textures unchanged |
| `b20i` | `b20c` and `VICTORY_TEXSPK_PASS_MS=16` | The defaults of beta.20, by name |
| `b19e` | `b19d` and `VICTORY_CBV_ALIGN=1` | Constant buffers read at 256 bytes: the whole picture flickered, do not use |
| `lod-full` | `VICTORY_LOD_SCALE=1` over the defaults | The title's own distant detail against beta.18's shorter one |
| `b17-tex`, `b17-light`, `b17-best` | see `scripts/PLAY_AMD.ps1` | One half of beta.17's defaults alone, or both, without the parts removed in beta.18 |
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
| `cutscene-24` | `VICTORY_FPS_CAP=24` | Even 24 FPS cadence (high-resolution timer) for the whole run, aimed at cutscenes' pacing |
| `cap-20` | `VICTORY_FPS_CAP=20` | Even 20 FPS cadence in-world |
| `cap-30` | `VICTORY_FPS_CAP=30` | Even 30 FPS cadence (a ceiling, not a measured rate) |
| `latency-2` | `VICTORY_FRAME_LATENCY=2` | Waitable swap chain with at most two frames queued (not on the FSR frame generation swap chain) |
| `room-real` | `VICTORY_ROOM_REAL=1` | No texture room counted within 256 MB of the card budget (foxhound) |
| `early-list-old` | `VICTORY_EARLY_LIST=1` | Beta.11's start of earlier runs' pipelines at creation (the banded sky) |
| `rdna4-cull-keep` | `VICTORY_RDNA4_CULL_SKIP=0` | The two meshlet culls kept on RDNA 4 (device loss risk in cutscenes) |
| `plane-pin-old` | `VICTORY_PLANE_PIN=1` | Plane uploads always under the mapping lock, as before |
| `head-map-old` | `VICTORY_HEAD_MAP_EARLY=0` | The heads' blend-shape map pipeline made at first use, as before |
| `pool-pipelines4` | `VICTORY_PIPELINE_WORKERS=4` | Four pipeline workers (default 8 on 12 threads) |
| `pool-thin4` | `VICTORY_THIN_THREADS=4` | Four list-translating threads (default 8) |
| `pool-under3` | `VICTORY_UNDER_THREADS=3` | Three under-threads (default 6) |
| `pool-land2` | `VICTORY_LAND_THREADS=2` | Two landing threads (default 3) |
| `cpu-exact` | `VICTORY_PLAN_LEAN=1`, `VICTORY_XMA_FAST=1`, `VICTORY_OPEN_WAIT_FAST=1` | Beta.12's exact opt-in CPU cuts together: lean card planning (#2812), table-driven XMA reading (crossducking), clock-free open-wait spin (#2814) |
| `watch-gaps` | `VICTORY_GAPS_ONE_ASK=1` | One write-watch asking for the gaps around shader writes (#2656) |
| `safe-diff-send` | `VICTORY_SAFE_DIFF_SEND=1` | Only changed dwords sent for card copies no shader can write (crossducking) |
| `ccd-near` | `VICTORY_CCD_PLACE=near` | List-translating threads on the L3 half without processor 0, the others beside the title (KLBF) |
| `ccd-far` | `VICTORY_CCD_PLACE=far` | All of the runtime's threads on the L3 half without processor 0 |
| `unguarded-old` | `VICTORY_UNGUARDED_VIEW_SKIP=0` | Unguarded askings of guarded view memory go to the kernel again (before #2745) |
| `fsr-spin` | `VICTORY_FSR_PACING=spin` | FidelityFX's spinning frame generation presenter, as before #2371 |
| `fg-blur-off` | `VICTORY_FG_BLUR_RESET=0` | No history restart under a menu's full-screen blur (before #2746) |
| `fg-hud-off` | `VICTORY_FRAMEGEN_HUDLESS=0` | Frame generation without the HUD-less picture |
| `fsr1080-bias` | `VICTORY_UPSCALE_LOD_BIAS=-0.4` | **Changes the picture:** a -0.4 LOD bias for the 1080p scene (with `1080p-to-1440p` or `1080p-fsr`) |
| `rt` | `VICTORY_RT_NATIVE=1`, `VICTORY_RT_SIZES_CPU=1`, `VICTORY_RT_UPDATE_KEEPS=1`, `VICTORY_REHYDRATE_INPUTS=1`, `VICTORY_RT_INPUTS=1`, `VICTORY_BVH_AHEAD=1`, `VICTORY_SEAM_LOADS=1`, `VICTORY_D3D12_DRED=0`, `VICTORY_EARLY_DEPTH=0` | **Changes the picture:** the full ray tracing recipe of VIctory-AMD-RT; changes the shader cache key. Measured about 5 FPS slower and 89.7 % of a 16 GB card's budget (trees and objects late) |
| `rt-lite` | `VICTORY_RT_NATIVE=1`, `VICTORY_RT_SIZES_CPU=1`, `VICTORY_RT_UPDATE_KEEPS=1`, `VICTORY_BVH_HELD_MB=1536`, `VICTORY_D3D12_DRED=0` | **Changes the picture:** ray tracing with the held pages capped at 1,536 MB (84.5 % of the budget measured); about 5 FPS slower. The launcher's ray tracing option |
| `fidelity-extra` | `VICTORY_COMPUTE_LOD=1`, `VICTORY_CUBE_ARRAYS=1` | **Changes the picture:** compute sample levels from quad gradients and cube arrays (fixafail); changes the shader cache key |
| `fg-debug-pacing` | `VICTORY_FSR_FRAMEGEN_DEBUG=1` | FSR frame generation pacing log (diagnostics) |
| `cpu-b13-off` | `VICTORY_REFUSED_KEEP=0`, `VICTORY_PRESENT_ALONE=0` | Beta.13's two default CPU cuts off (VIctory-NVIDIA #2834, ReVIctory `57aa7d10`) |
| `cpu-b13` | `VICTORY_PLACED_THROUGH=1`, `VICTORY_SCOPED_WRITES=1`, `VICTORY_TITLE_SUBMIT_MERGE=1`, `VICTORY_WAIT_SPIN=500` | Beta.13's opt-in CPU ports together (ReVIctory `5e22f833`, #3109, ReVIctory `59143e23`+`caaa1354`, klbf-lab `2ab64043`) |
| `cpu-b13-settle` | `cpu-b13` + `VICTORY_SETTLE_UNLOCKED=1` | The same with settle outside the submission lock |
| `rebar` | `VICTORY_REBAR_STAGING=1` | Texture staging in resizable-BAR card memory (monte-alt/vesper) |
| `heap-set-partial` | `VICTORY_WAIT_SPIN=500`, `VICTORY_SETTLE_UNLOCKED=1`, `VICTORY_FILL_TITLE=1` | The part of the VIctory-NVIDIA #2842 heap set that exists here |
| `upload-pool` | `VICTORY_UPLOAD_POOL=1` | Upload buffers placed in pooled upload blocks |
| `guards-off` | `VICTORY_COMPILER_GUARD=0`, `VICTORY_COMMIT_GROWTH=0` | Beta.13's compiler guard off (comparison only) |
| `rt-textures-old` | `rt-lite` + `VICTORY_RT_TEXTURES_FIRST=0`, `VICTORY_PC_HOLES=0`, `VICTORY_BVH_RECLAIM=0`, `VICTORY_POOL_TIGHT_FIT=0`, `VICTORY_RESTING_NOT_ROOM=0` | `rt-lite` with beta.12's memory order (BVH arenas before textures) |
| `rt-lite-b13` | `rt-lite` + `VICTORY_RT_INPUTS=1`, `VICTORY_REHYDRATE_INPUTS=1`, `VICTORY_BVH_INVERTED_MISS=1`, `VICTORY_BVH_COHERENT_GLC=1`, `VICTORY_SHADER_LOOP_LIMIT_OF=caa78b8ca62bc3d6:32,28918b7150a7aad5:32` | **Changes the picture (ray tracing):** faster RT shader switches (VIctory-NVIDIA #3067, #3063, #3265); changes the shader cache key |
| `rt-b13` | `rt` + the same + `VICTORY_LOADED_JOINS_DATA=1` | **Changes the picture:** full RT with the RT shadow pass translated (#2993); changes the shader cache key |
| `b13-tex-old` | `VICTORY_PC_HOLES=0`, `VICTORY_POOL_TIGHT_FIT=0`, `VICTORY_RESTING_NOT_ROOM=0`, `VICTORY_COMMIT_GROWTH=0`, `VICTORY_WARM_BAD=0` | The release defaults written out (as the test that chose them) |
| `b13-tex-new` | the same five `=1` | Beta.13's texture-room changes on: textures loaded late in tests; for beta.14 work |
| `b13-defaults-off` | `b13-tex-old` + `VICTORY_COMPILER_GUARD=0`, `VICTORY_REFUSED_KEEP=0`, `VICTORY_PRESENT_ALONE=0`, `VICTORY_XMA_PRIORITY=0`, `VICTORY_LATENCY_OWED=0`, `VICTORY_ALIAS_COMMITTED=1`, `VICTORY_LAND_KEEP_ANSWERED=0` | Every beta.13 default change off (bisection) |
| `b14-cpu-off` | `VICTORY_SUBMIT_SPLIT=0`, `VICTORY_RELAY_COPY=0`, `VICTORY_QUEUE_POST=0`, `VICTORY_PRELUDE_AWAY=0`, `VICTORY_GUARD_SPIN=0` | Beta.14's default CPU path off (beta.13's) |
| `split`, `split-post`, `split-all`, `split-rtlite`, `split-all-rtlite` | the split and its companions (split-all adds `VICTORY_TEXTURE_TURN_MAX=64`) | The beta.14 test runs; now mostly the defaults |
| `queue-post`, `guard-spin`, `prelude-away` | one switch each | Now defaults |
| `guard-batch-off` | `VICTORY_GUARD_BATCH=0` | Per-refresh guarding as before |
| `tex-turns` | `VICTORY_TEXTURE_TURN_MAX=64` | Unchanged textures hashed less often (foxhound #83); a write through another view can be seen up to 64 frames late |
| `sweep-bounded` | `VICTORY_SWEEP_BOUNDED=1`, `VICTORY_SWEEP_SPREAD=1` | Bounded once-a-second sweep (#3858) |
| `b14-bcpack-old`, `b14-bcpack-nosimd` | `VICTORY_BCPACK_OLD=1`; `VICTORY_BCPACK_SIMD=0` | The old BCPack decoder; the new one without AVX2 |
| `b14-tex-evict`, `b14-tex-blocks`, `b14-tex-holes`, `b14-tex-tight`, `b14-tex-backlog`, `b14-tex-small`, `b14-tex-allkinds` | one texture switch each | Reworked texture-room switches, backlog pass time, small levels when full, gray stand-ins (**changes the picture**) |
| `b14-unordered-off`, `b14-pinflips-off`, `b14-spans-off` | one switch `=0` each | Beta.14's texture defaults off |
| `rt-lite-rays-off`, `rt-lite-water-off` | `rt-lite` + `VICTORY_ACTIVATE_RAYS=0`; + `VICTORY_WATER_LIGHT=0` | **Changes the picture (ray tracing)** |
| `port-constants` | `VICTORY_PORT_CONSTANTS=1` | The title's constants heap in place (AMD reports disagree) |
| `fsr-3`, `fsr-newest`, `fsr-cadence-raw` | `VICTORY_FSR_PROVIDER=3`; `=newest`; `VICTORY_FSR_PRESENT_STATS=2` | Beta.14's FSR swap chain provider; newest only; raw cadence log |
| `pipe-wait`, `pipe-nowait-all`, `pipe-nowait-100` | `VICTORY_PIPELINE_WAIT_COMPILES=1`; `VICTORY_PIPELINE_CUT_DISPATCHES=1`; grace 100 ms | Beta.14's full waits; dispatches also stop waiting (black shadows on an empty cache); a grace |
| `shader-legacy`, `brdf-old`, `uav-order-off` | beta.15 shader switches `=0` | Beta.14's translations (**changes the picture**) |
| `map-once`, `readback-pool-ab`, `copy-beside` | `VICTORY_MAP_ONCE=1`; `VICTORY_READBACK_POOL=ab`; `VICTORY_COPY_BESIDE=1` | Beta.15 team D A/Bs |
| `rt-lite-b15`, `rt-lite-geometry`, `rt-lite-b14rt`, `rt-lite-glass`, `rt-lite-faults`, `rt-lite-exact` | rt-lite + victory-proton switches | **Changes the picture (ray tracing)**; rt-lite-b15 was slower on the test PC |
| `b16-normal`, `b16-best` | `VICTORY_BVH_SKIP=0`, `ASK_FIRST=0`, `BATCH_TRUST=0`, `BATCH_EXACT=0`, `GUARD_REST=3000`, `LOOP_GUARD=1`; the beta.16 defaults | Beta.16 test build's values (median 24.1 FPS, cutscenes ~27); `b16-best` = the release defaults (cutscenes 27.5) |
| `b18-cpu` | b17-best and `VICTORY_MAPPED_APART=1` | Waits for new card memory go beside each other instead of one behind another; not measured yet |
| `b18-tex` | b17-best, `VICTORY_KEEP_SHOWN=2`, `VICTORY_TEXTURE_STAGE_MS=24` | Textures keep what they showed until the new one is there, longer texture passes; not measured yet |
| `b18-bar` | b17-best and `VICTORY_WINDOWS_BAR_MB=1024` | Windows of title memory in card memory the CPU maps; needs Resizable BAR; not measured yet |
| `b18b` | b17-best, `VICTORY_SIFT_MANY=1`, `VICTORY_MAPPED_APART=1`, `VICTORY_PRESSURE_RELATIVE=1` | CPU round: very many refreshes sifted first; not measured yet |
| `b18c` | `b18b`, `VICTORY_KEEP_COPIED_LEVELS=1`, `VICTORY_KEEP_SHOWN=2`, `VICTORY_TEXTURE_STAGE_MS=24`, `VICTORY_FG_ML=1` | Textures and AMD's ML frame generation with the title's camera; not measured yet |
| `tex-off`, `fg-nosnap`, `fg-min28`, `fg-bars` | `VICTORY_FSR_MIP_BIAS=0` + `SHARPNESS`/`ANISOTROPY=title`; `VICTORY_FG_SNAPSHOT=0`; `VICTORY_FG_MIN_FPS=28`; `VICTORY_FG_BARS=1` | Beta.15's textures (**changes the picture**); FG without the snapshot; FG off below 28 real FPS; bars kept out of FG |
| `loopguard-off`, `packed-off`, `mesh-old`, `held-copy-off`, `copyfit-off` | one beta.16 switch `=0` each | Beta.15's shader or copy behaviour |
| `rtoff-skip`, `askfirst`, `batch-trust`, `guardrest500`, `map-aside`, `pace-free`, `sections64`, `mem-peel`, `composer`, `rt-lite-b16`, `rt-lite-bound`, `rt-lite-ambcap` and the other beta.16 sets | see [audit 020](reports/AUDIT_020_BETA16_SOURCE.md) | Ports kept opt-in; RT sets **change the picture** |

Beta.9's portable profile uses the NVIDIA reference's values (`CARD_AWAKE=0`, `PLACED_ORDER=1`, `FAULT_UNLOCKED=1`, `PASSES_HOT=1`, `TEXSPK_PASS_MS=8`) after a same-place comparison on an RX 9060 XT + 6-core Zen 2 (audit 013). What each trades, from the code's own notes: `CARD_AWAKE=0` stops the compute job kept running between submissions (the reference measured it slower on its card); `PLACED_ORDER=1` refuses a submission for a placed copy only when the copy really sits behind card work; `FAULT_UNLOCKED=1` lets write faults open a guarded block without the guards' lock; `PASSES_HOT=1` keeps helpers awake through a submission; `TEXSPK_PASS_MS=8` caps a frame's passes over index-picked textures at 8 ms, so such a texture may show a frame or more later in a burst. None changes resolution, shaders or textures' quality.

A set becomes a default only after it is measured on the same route against `none`, with the frame line, the submitting thread's split line and errors compared.