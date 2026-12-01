# Audit 020 — beta.16: sharper textures, frame-generation snapshot, shader and copy fixes

2026-12-01. Source-level record with sanitized aggregates; no title assets, tables, private logs, saves or machine identifiers. Test PC: Ryzen 5 3600X (6C/12T, Zen 2), 64 GB DDR4 at 2666 MHz, RX 9060 XT 16 GB, Windows 11. Starting point: beta.15 ([audit 019](AUDIT_019_BETA15_SOURCE.md), `9f30187`). Runtime source: `97097db` (`perf/amd-beta16`), the executable the operator played (`BETA16B`); the release changes only the start scripts, which now apply the operator's preferred best-of set (`b16-best`) by default.

## Why

Beta.15 left textures soft in the recommended mode (1280×720 before FSR), a fast object (speedboat) showed twice in generated frames, and some shader translations and title copies still differed from the console. A fresh survey of the public forks (VIctory-NVIDIA, foxhound, Marvisak/VIctory, eikkapine/victory-amd, Biskwit/VIctory-reloaded, ReVIctory, vesper, sureVI and others) gave about forty candidates; each was ported behind its own switch and the A/B sets (`BETA16A`) were played before the defaults were chosen.

## On by default

| Change | Origin (GPL-3.0-or-later) | Switch |
| --- | --- | --- |
| Texture set: FSR mip bias −0.5 while upscaled, FSR sharpening 0.4, anisotropy 16 (launcher / F1 menu: 16x or title) | local, after AMD FSR guidance | `VICTORY_FSR_MIP_BIAS=0`, `VICTORY_FSR_SHARPNESS=title`, `VICTORY_ANISOTROPY=title` (`tex-off`) |
| Frame generation reads depth and motion copied at the upscaling (ring of 3), only while FSR 3 makes frames | VIctory-NVIDIA PR #3690 (`2abba8ef`) | `VICTORY_FG_SNAPSHOT=0` (`fg-nosnap`) |
| Best-of set, applied by `PLAY_AMD.ps1` and `PREPARE_AMD.ps1` unless a set names the switch: builder calls return at once with ray tracing off (not with an RT set), write-watch asking begun first, indirect batches trust declared writes and remember exact ranges, guard rest 500 µs, loop guard off (in the shader cache key, so the preparation uses the same value) | eikkapine/victory-amd #58 and `803a301`; foxhound `1af17ab` (VIctory-NVIDIA `edbf86e8`), PR #138 | `b16-normal` restores the earlier values (`BVH_SKIP=0`, `ASK_FIRST=0`, `BATCH_TRUST=0`, `BATCH_EXACT=0`, `GUARD_REST=3000`, `LOOP_GUARD=1`); `b16-best` = the defaults |
| Loop guard (runtime default on; the scripts turn it off, `b16-normal` back on): empty-EXEC skips kept where a loop can cycle; falls back to the old walk when its budget runs out | foxhound PR #70 (VIctory-NVIDIA #888) | `VICTORY_LOOP_GUARD` |
| Packed words stored as integers into integer views (float views keep the float store) | VIctory-NVIDIA #4003 | `VICTORY_PACKED_STORE=0` (`packed-off`) |
| VOP3 abs/neg on the `v_fmac`/`v_mac` accumulator | foxhound #213 (VIctory-NVIDIA #2387) | `VICTORY_MAC_ACC_MODS=0` |
| `readlane`/`writelane` lane selects masked to the wave | Marvisak/VIctory #3917 | `VICTORY_LANE_MASK=0` |
| Heap buffer addresses read as data (5 traced-shadow programs translate); table written only once a shader reads it | VIctory-NVIDIA #1809 | `VICTORY_HEAP_VIEW_ADDRESSES=0` |
| Indirect mesh records `(n,0,0)` run as `(n,1,1)` (black terrain) | eikkapine/victory-amd `803a301` (ReVIctory `f165475`) | `VICTORY_MESH_ONE_DIM=0` (`mesh-old`) |
| Title copy subresources mapped onto held host copies; copy boxes fitted to the host's subresources | VIctory-NVIDIA PR #3062 (and #4126) | `VICTORY_HELD_COPY_LEVELS=0`, `VICTORY_COPY_FIT=0` |
| Placed-copy buffers returned to COMMON | VIctory-NVIDIA #4589 | `VICTORY_PLACE_BARRIERS=0` |
| Geometry-only containers reported as not drawable instead of failures | local (VIctory-NVIDIA issue #3831) | `VICTORY_PREPARE_UNDRAWABLE=0` |
| RT preparation puts RT-only pipelines in the library; completed preparations marked per build, driver and set | local; VIctory-NVIDIA `e1251c31` (#4176) | `VICTORY_PREPARE_RT=0` |
| Diagnostics: drop reasons, mip census, slow frames, compile time-box, device-removal report counts unfinished submissions | local; eikkapine #49; VIctory-NVIDIA #4594, issue #4591 | `VICTORY_DROP_REASONS=0`, `VICTORY_MIP_LINE=0`, `VICTORY_SLOW_FRAMES=0`, `VICTORY_COMPILE_TIMEBOX=0` |

Shader-cache keys include every translator switch that is set, so the first start after updating rebuilds translations once.

## Opt-in (sets in `PLAY_AMD.ps1 -Experiment`)

`VICTORY_FG_BARS` (sureVI `f4f2412e`, set `fg-bars`), `VICTORY_FG_MIN_FPS` (`fg-min28`), `VICTORY_ASK_PRIORITY` / `OFF_LINE` (foxhound PR #93, `1af17ab`), `VICTORY_GUARD_REST_AB` (foxhound PR #138), `VICTORY_CLAMP_FENCED` (eikkapine `803a301`), `VICTORY_MEMORY_PEEL` / `MEMORY_UINT4` (eikkapine PR #39), `VICTORY_PAGE_MAP_ASIDE` (Biskwit `ba4528a6` and following), `VICTORY_SECTION_MB` (ReVIctory PR #3), `VICTORY_SPLIT_MIN_CORES`, `VICTORY_FRAME_PACE=free` (vesper #5), `VICTORY_BVH_BARRIER=batch`, `VICTORY_GPU_TIMES`, `VICTORY_COMPOSER_ASIDE` (foxhound `c040952`, VIctory-NVIDIA `5dde8828`), `VICTORY_FSSM_PLAIN` (foxhound PR #104), `VICTORY_MESH_LINK` (VIctory-NVIDIA `8fdfef0e`), `VICTORY_STENCIL_GATHER` (Marvisak #3918), `VICTORY_LDS_NEG_CAS` (VIctory-NVIDIA #4595), `VICTORY_COMPACT_SPARSE` (VIctory-NVIDIA #4581), `VICTORY_TEXTURE_COLD_START` (VIctory-NVIDIA PR #4509), `VICTORY_REFRESH_ADAPTIVE` (Marvisak PR #3916), `VICTORY_DETILE_BANDS` (VIctory-NVIDIA PR #4545), `VICTORY_RT_REFLECT_BOUND` (El1xr `889a5f8f`, `bbc1ca4f`), `VICTORY_AMBIENT_RT` (eikkapine `803a301`), `VICTORY_FSR_QUALITY`.

## Review findings

An internal read-only audit of `adbf057` against `9f30187` (13 findings, none critical). Fixed before release: F1 the loop guard kept skips when its 20,000-state budget ran out → only a found cycle keeps them, else the beta.15 walk; F2 packed stores declared integer views into float views → integer only where the view is integer; F3 the view-address table was written on every slow-path call → only once a shader reads it; F5 frame-generation copies ran with generation off → only when FSR 3 makes frames; F6 `VICTORY_AMBIENT_RT` was dead code with the builder → routed, unit-tested; F10 page-mapping aside could run held work on unmapped pages → refused batches remapped, waits never give up while the thread lives; F12 three translator switches missing from the cache key → added while set; F13 small notes. Open: F4 placed-copy barriers assume the before-state (one or two extra barrier batches per placed copy); F7 the view-address table is written in place under frames in flight; F8 one global lock per dropped draw while counting reasons; F9 a held copy that must grow leaves out its whole copy the first time; F11 static samplers with the new texture defaults change root signatures (one-time pipeline cost). None showed an error in play.

## Observed gameplay (Series S + FSR quality + FG x2, room 80 %, short sessions, 0 errors, 0 device removals)

| Run | Frame median | Real FPS | p95 | Frames > 100 ms | Cutscenes |
| --- | --- | --- | --- | --- | --- |
| beta.15 release | 43.9 ms | 22.8 | 70.7 ms | 26 | ~26 |
| beta.16 runtime defaults (`BETA16B`, now `b16-normal`) | 41.5 ms | 24.1 | 70.9 ms | 17 | ~27 (peaks 27–29) |
| beta.16 release defaults (`b16-best`) | — | 19.7 in the world (possibly another area) | — | 36 | 27.5 (peaks 29) |

Operator: very fluid, sharper textures, more motion in trees, the fast-boat double image is gone; the operator preferred the best-of set and chose it as the release default. Its world figure and slow frames come from one short session, possibly in a heavier area, and are not a same-place comparison; `b16-normal` returns to the `BETA16B` values.

## Known limits

The first cutscene of a session is laggy; thin flickering lines in the letterbox bars of cutscenes (`VICTORY_FG_BARS=1` fixes them, planned default for beta.17); the first `rt-lite` start can still compile live (black screen up to minutes) because the RT preparation does not yet translate RT shaders; about 4 frames per 5 s still exceed 100 ms (more in the best-of session). Shader caches prepared by beta.16 test builds without `VICTORY_LOOP_GUARD=0` are translated again once. Not verified: 30 real FPS, long sessions.
