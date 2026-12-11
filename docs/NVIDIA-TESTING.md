# NVIDIA testing guide (V2.1, experimental)

VIctory-AMD is built and measured on AMD (Ryzen 5 3600X + RX 9060 XT). There is no NVIDIA test PC, so every
NVIDIA-side change in V2.1 is **off by default** or does nothing unless the card is NVIDIA's, and needs
testers' logs before it can become a default. AMD and NVIDIA stay separate: nothing below is read on a Radeon.

`scripts\PLAY_AMD.ps1` is AMD only. Do not use it for an NVIDIA run and do not copy its defaults. There is no
`PLAY_NVIDIA.ps1` yet; until one exists (it would live in its own file and set only the variables below), set
the variables yourself in the shell that starts `bogdy.exe` (or the launcher's environment), for example
`$env:BOGDY_NV_ALIAS_TILES = '1'`. A variable already set always wins.

## What V2.1 does on NVIDIA with nothing set

V2.0 behaviour, except the shared engine fixes listed in `backups\v21-research\nvidia-audit.md` (bug fixes, no
default-on performance change: `BOGDY_MIP_LOCK_SPLIT` and `BOGDY_MEMO_RANGED` are off on NVIDIA unless set to `1`).
The V2.0 NVIDIA-only behaviours stay: opaque-ray builds of the RT replacements (`BOGDY_OPAQUE_RAYS`), the skip of
shadow replacement `191ecaed66eea3b1` on drivers 616.00-620.99 (`BOGDY_NVIDIA_SHADOW_REPLACE`), static sampler order.

### Shader-translator switches that are AMD-only by default

framepace's translator changes of V2.1 were measured on a Radeon only, so they are **off on NVIDIA** (V2.0
translations; the AMD key and its 28 GB cache are untouched by the gate) and on only on an AMD host: `BOGDY_NATIVE_F16_MATH`,
`BOGDY_NATIVE_F16_RNE`, `BOGDY_LIMIT_EXITS`, `BOGDY_VEC_SBUFFER`, `BOGDY_SPLIT_WAVE64` (also needs a 64-lane card) and
`BOGDY_SKIP_PROCEDURAL`. A tester may set any of them to `1` on NVIDIA (the cache then keys on it: first run translates
everything again, about an hour); `0` is always off. Try them one at a time after Round 1 and report shader build
errors, flicker or RT artefacts.

## Round 1 (stability, one at a time, 10 minutes in the dense city each)

| Variable | Value | What to watch |
|---|---|---|
| `BOGDY_NVIDIA_REPLACE` | `1` | RTX 50 on driver 616-620: no pipeline-creation out-of-memory; shadows look the same (larp #5603). Log: `NVIDIA: replacement taken from the NVIDIA-only set`. Other cards: it only loads the file if the folder `shader-replace\nvidia` exists. |
| `BOGDY_NV_ALIAS_TILES` | `1` | Alias pool 499 -> 389 MB on a 6 GB laptop card (larp #5693); no flicker or device removal. |
| `BOGDY_DLSS_REACTIVE` | `1` | DLSS ghosting/over-sharpening against off (the title's reactive mask as DLSS bias). |
| `BOGDY_MIP_LOCK_SPLIT` | `1` | Fewer long stalls when textures stream (larp #4448). Same bytes as before. |
| `BOGDY_MEMO_RANGED` | `1` | Lower CPU in the draw recording; no wrong draws. |

## Round 2 (CPU and submission; AMD-measured, vendor neutral, NVIDIA unknown)

| Variable | Value | Note |
|---|---|---|
| `BOGDY_SUBMIT153` | `1` | framepace PR #153 submission set (narrow settles, pieces last, LATE_MOST 384...). Taken from framepace's PR; not measured on Radeon (V2.1 test3), not measured by us on NVIDIA. |
| `BOGDY_VODKA_CPU` | `1` | vodka's per-draw CPU ports (a NVIDIA-origin project). |
| `BOGDY_FEED_QUEUES` | `1` | gellhorn's fed-heap queues. |
| `BOGDY_FILL_BATCH` | `1` | larp #5409 table-fill batching. |
| `BOGDY_HEAP_RETRY` | `1` | Retry placed-buffer heaps after an out-of-memory pause (8 GB cards). |
| `BOGDY_CORE_THREADS` | `main` | The title's main thread gets a core of its own (soft CPU set). |

## Other NVIDIA switches that already exist

`BOGDY_CVV=1` (CPU-visible VRAM, Resizable BAR), `BOGDY_MFG_UNLOCKER=1` (RTX 30 frame generation), `BOGDY_OPAQUE_RAYS=0`
(turn the RT opaque-ray builds off), `BOGDY_NVIDIA_SHADOW_REPLACE=1` (force the shadow replacement on 616-620),
`bogdy.exe nv-profile --mb 2048` (driver shader heap), `BOGDY_NO_ADVISOR=1` (silence warnings). Do not use any
`BOGDY_AMD_*` or `BOGDY_FSR_HUDLESS` variable.

## What to send back

The log of the run (lines with `perf:` and `NVIDIA:`), the card, driver version, resolution, upscaler and frame
generation mode, average and 1% low FPS with and without the variable, and any crash text (exit code,
`DXGI_ERROR_DEVICE_HUNG` or removed). One variable per run; the same route and time of day for the comparison.
