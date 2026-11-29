# Audit 016 — beta.12: sky pipelines, RDNA 4 cutscene device loss, FSR pacing and frame generation, CPU cuts, opt-in ray tracing

2026-11-29. Source-level record with sanitized aggregates; no title assets, tables, private logs, saves or machine identifiers. Test PC: Ryzen 5 3600X (6C/12T, Zen 2), 64 GB DDR4 at 2666 MHz, RX 9060 XT 16 GB (Adrenalin 26.11.2), Windows 11. Starting point: beta.11 ([audit 015](AUDIT_015_BETA11_SOURCE.md)).

## Why

After beta.11 the operator's preferred setup became Series S + AMD FSR (quality) + FSR 3 frame generation x2, and the open items were the banded or blocky sky, cutscene stability on RDNA 4, the frame generation presenter's cost, the submitting thread's time and ray tracing. A read-only survey of the public VIctory forks (VIctory-NVIDIA pull requests, DoubleGhosty/cool_fox, Dathinel, nazesaria and PastiiJay/KLBF, readmet3xt-lab/foxhound, crossducking, elaboratecl, BackseatDrivers-Unbound/VIctory-AMD-RT, fixafail) and of AMD and Microsoft documentation found fixes our tree still lacked. Four teams rebuilt them on our tree, each change with a code comment naming its origin, a switch and tests; changes that alter the picture, risk device loss or lack measurement stay opt-in and are reachable as launcher comparison sets.

## On by default

| Change | Origin (GPL-3.0-or-later) | Switch |
| --- | --- | --- |
| Pipelines of earlier runs are made at first use, not started while the title loads (warm starts drew the sky banded, without clouds, with posterised skin); preparation still makes them ahead | DoubleGhosty/cool_fox `f7b7da39` as carried by Dathinel/victory-4gb PR #53 (`767d909`, `9830fef`) | `VICTORY_EARLY_LIST=1` (or `VICTORY_EARLY_ALL=1`): old |
| The two meshlet culls RDNA 4 loses the device in during the opening cutscene are left out on RDNA 4 cards (upstream, RX 9070 XT: about 30 % of runs lost the device; without them, 64 runs in a row without a loss) | nazesaria/VIctory `3b80921` as carried by PastiiJay/klbf-lab `7837a7d` | `VICTORY_RDNA4_CULL_SKIP=0` keeps them; `=1` on any card |
| The heads' blend-shape map pipeline is made at creation, first in the queue (faces lost their skin when it was still being made) | Marvisak/VIctory `9d598fff7` via PastiiJay/klbf-lab `de7b274` | `VICTORY_HEAD_MAP_EARLY=0`: old |
| CPU-written plane uploads are read without the mapping lock first (a missed page is read again under it) | readmet3xt-lab/foxhound `4349ab5` | `VICTORY_PLANE_PIN=1`: always the lock |
| The FSR 3 frame generation presenter sleeps and waits on its fence instead of spinning (about a core back); picture unchanged | trustno1-coder/VIctory-NVIDIA PR #2371 (Sil3ntGam3r) | `VICTORY_FSR_PACING=spin`: old |
| Frame generation history restarts while a menu's full-screen blur is drawn (weapon wheel smearing) | VIctory-NVIDIA PR #2746 (nick0451) | `VICTORY_FG_BLUR_RESET=0` |
| Unguarded write-watch askings of guarded view memory are answered without the kernel (same answer) | VIctory-NVIDIA PR #2745 (gabrielecabrini) | `VICTORY_UNGUARDED_VIEW_SKIP=0` |
| Address hash for a command list's texture states, twins and textures (same entries) | VIctory-NVIDIA PR #2813 (Nosheboo), after foxhound PR #36 | — |
| Exact `v_cvt_rpi` rounding; constant z offsets of 3D pixel samples | VIctory-NVIDIA PRs #2678, #2676 (masteraapjes) | `VICTORY_CVT_RPI_EXACT=0`, `VICTORY_SAMPLE_Z_OFFSET=0` |
| A UAV barrier on a depth texture covers its stencil plane twin | fixafail/VIctory-FixaFail-Fidelity `edd54ebb` | `VICTORY_PLANE_TWIN_BARRIER=0` |
| `image_gather4_l` at a level on 2D arrays, and texels past the edge sampled with the title's sampler | fixafail `865614e2`, `03504aea` | `VICTORY_GATHER_L_ARRAYS=0`, `VICTORY_GATHER_L_BORDER=0` |
| One log line per set of console sampler words the host has no field for | fixafail `086d6407` | `VICTORY_SAMPLER_WORDS_LOG=0` |
| New picture `1080p-fsr`: Series X 1440p output, its 1080p scene upscaled by AMD's PC FSR at 1.33x (ultra-quality scale 0.75), frame generation optional; F1 menu and launcher entry | this project, on the PC FSR path of VIctory-NVIDIA PR #1236 | chosen only (`-Picture 1080p-fsr`) |
| Preparation before play runs with the start's comparison set (`rt` changes the shader cache key; ray tracing records pipelines a run without it never makes) | this project | `-SkipPreparation` |

The shader translator changed (rounding, offsets, gathers), so the first start of this version translates shaders and prepares pipelines again; the launcher's preparation does it before play.

## Opt-in (default unchanged)

- Pacing: `VICTORY_FPS_CAP=<n>` (even cadence on a high-resolution waitable timer), `VICTORY_FRAME_LATENCY=<n>` (waitable swap chain; not on the FSR frame generation swap chain). No cutscene-only cap: the runtime has no reliable cheap cutscene signal.
- Memory: `VICTORY_ROOM_REAL=1` (no texture room within 256 MB of the card budget; foxhound `4349ab5`, on by default there, unmeasured here).
- CPU: `VICTORY_PLAN_LEAN=1` (#2812, Nosheboo; exact, 20,000 random step lists give the same plan), `VICTORY_XMA_FAST=1` (crossducking/RAZDA4A-XEN `6dcc3202`; exact), `VICTORY_OPEN_WAIT_FAST=1` (#2814, Nosheboo), `VICTORY_GAPS_ONE_ASK=1` (#2656 shadow part, 0x4e454f), `VICTORY_SAFE_DIFF_SEND=1` (crossducking `6dcc3202` with the root UAV tracking of `d0bbec96`), `VICTORY_LISTED_BATCH` destination ranges (crossducking `6dcc3202`), `VICTORY_AHEAD_ADMIT=1` (#2697, vilaris), `VICTORY_LANE_CORE=1` (elaboratecl/VIctory-AMD-4K `cabb4a7f`, `ba23df8b`; needs `VICTORY_ASYNC_SUBMIT=1`), `VICTORY_CCD_PLACE=near|far` (PastiiJay/KLBF `d5bae849`, after LibsMQG/hle-d3d12-amd `31e5615`; applies to the 3600X's two 16 MB halves).
- Shaders: `VICTORY_COMPUTE_LOD=1` (levels of implicit-level compute samples from quad gradients; changes the mips of about 700 compute passes), `VICTORY_CUBE_ARRAYS=1` (fixafail `865614e2`, `03504aea`).
- Ray tracing (BackseatDrivers-Unbound/VIctory-AMD-RT `9492b0dc`, after Kemerd/VIctory-NVIDIA-RT `685f4c08`): `VICTORY_RT_NATIVE=1` (the title's structure builder calls through an interposer; asks for the builder as `VICTORY_BVH_BUILDER=1`), `VICTORY_RT_SIZES_CPU`, `VICTORY_RT_UPDATE_KEEPS`, `VICTORY_REHYDRATE_INPUTS`, `VICTORY_RT_INPUTS`, `VICTORY_BVH_AHEAD`, `VICTORY_SEAM_LOADS` (keys the shader cache), and this project's `VICTORY_BVH_HELD_MB=<256..3072>` cap on the pages ray tracing holds (3 GiB unset).

Launcher comparison sets: `cutscene-24`, `cap-20`, `cap-30`, `latency-2`, `room-real`, `early-list-old`, `rdna4-cull-keep`, `plane-pin-old`, `head-map-old`, `pool-pipelines4`, `pool-thin4`, `pool-under3`, `pool-land2`, `cpu-exact`, `watch-gaps`, `safe-diff-send`, `ccd-near`, `ccd-far`, `unguarded-old`, `fsr-spin`, `fg-blur-off`, `fg-hud-off`, `fsr1080-bias`, `rt`, `rt-lite`, `fidelity-extra` ([performance comparison runs](../PERFORMANCE_EXPERIMENTS.md)). Launcher 0.1.2 offers *Ray tracing (experimental)* in Settings, off by default, as `rt-lite`.

Not taken: from #2813 the table batch, `list6` and `transition_copy` (we have `VICTORY_LISTED_BATCH`; our transition already moves the handle); from #2812 the larger step bound (changes card work) and batched constant slots (our slot writes differ); from #2656 the parallel preludes and the `ASK_FIRST` fix (our host has neither); the rest of crossducking `d0bbec96` (their table path) and their upload-pool leak fix (our tree has no such leak); the XMA ended-voice skip (needs a refill path we lack); VIctory-AMD-RT's diagnostic-build modules, capture and ambient tint work, `VICTORY_LAYOUT_64KB` and its RDNA 4 size-handle file (our tree has its own fix, DexNom PR 62 equivalent); fixafail A3.1c, A3.4f (pipeline state resets mid-list) and A2.9a (no 16-bit integer varyings in the title); per-pool thread sizing from #2783 as defaults (the switches already exist; offered as sets only). `VICTORY_RAY_TRACING` / `--rt` remain inert: the real switch is the structure builder.

## Same-mode sessions against beta.11

Series S + AMD FSR (quality) + FSR 3 frame generation x2, texture room 80 % (beta.11: 89 %), the same cutscene and forest area. Real (base) FPS medians of 5-second intervals, generated frames excluded. Beta.12 executable `435105b7…ff5b`, local `3949086`.

| | Beta.11 | Beta.12 | Beta.12 `rt-lite` | Beta.12 `rt` |
| --- | --- | --- | --- | --- |
| Cutscenes | 22–25 | 24–26 | 18–20 | 17–18.6 |
| 2,000–2,999 draws | 17.3 | 18.3 | — | — |
| 3,000–3,999 draws | 17.2 | 17.9 | 13.0 | — |
| 4,000–4,999 draws | 16.2 | 15.4 (1 interval) | 12.4 | — |
| 5,000–5,999 draws | 15.7 | 15.0 | — | — |
| In-world, all loads | — | — | — | about 13–15.7 |
| Submitting thread, median ms | 40.2 | 36.4 | about 50 | — |
| Card memory in use of its budget | — | — | 84.5 % | 89.7 % |
| Errors / device removals | 0 / 0 | 0 / 0 | 0 / 0 | 0 / 0 |

Beta.12 as built is a little faster at medium load and in cutscenes, with about 4 ms less on the submitting thread per frame; heavy-load intervals are about the same (few intervals; beta.11 had more texture room). The operator saw better-looking textures and called it the best beta so far. Ray tracing costs about 5 FPS: `rt-lite`'s first start made about 1,000 ray tracing pipelines during play (about a minute of a dark cutscene at 3–5 FPS) because they had never been prepared; `rt`, prepared beforehand with its own switches (after `rt-lite`'s run had recorded those pipelines), made none during play. Hence the preparation change: before play it now runs with the start's set, and launcher 0.1.2 prepares the first two ray tracing starts of each version. `rt` without the held-pages cap reached 89.7 % of the card budget with about 900 textures waiting for memory, so trees and objects loaded late; `rt-lite` (cap 1,536 MB) stayed at 84.5 % with textures as normal. The operator found the ray-traced picture better and liked it with frame generation. The launcher option therefore uses `rt-lite`; `rt` stays a test mode. AMD advises at least 30 base FPS for frame generation; it stays the player's choice.

Scripts and launcher changed after the played executable (preparation with the comparison set, launcher 0.1.2); the runtime did not.

## Tests

Required source validation; `victory-gpu` 558, `victory-hle` 196, `victory-shader` 302 (intermittent only in parallel, passes rerun), `victory-formats` 41 library tests pass; launcher script 42 cases; launcher app 6 tests. Exact-executable probes and used-pipeline preparation (25,782 shaders, 203 untranslatable, as beta.11) pass.
