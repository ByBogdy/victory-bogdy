# Audit 015 — beta.11: texture correctness (black surfaces, missing levels, BC7/BCPack), shader sampling fixes and same-place sessions

2026-11-29. Source-level record with sanitized aggregates; no title assets, tables, private logs, saves or machine identifiers. Test PC: Ryzen 5 3600X (6C/12T, Zen 2), 64 GB DDR4 at 2666 MHz, RX 9060 XT 16 GB (Adrenalin 26.11.2), Windows 11. Starting point: beta.10 ([audit 014](AUDIT_014_BETA10_SOURCE.md)).

## Why

The operator reported textures that still lacked detail, surfaces turning black near the camera while correct further away (a hillside, flags, walls), and a blocky sky. Read-only surveys of the public VIctory forks (Marvisak/VIctory upstream, more than 85 AMD forks, VIctory-NVIDIA) and of official documentation found several texture and sampling bugs our tree still had. Every adopted change was rebuilt on our tree with tests; each patch header records origin, switch and exactness; an independent review found no blocking bug.

## On by default (correctness fixes)

| Change | Origin (GPL-3.0-or-later) | Switch |
| --- | --- | --- |
| A picked-by-index slot counts as uploaded only if its staging covers the slot's first level ("black close by, right further off") | MTrv0/VIctory-AMD-UM `0074263a` | `VICTORY_TABLED_LEVELS=0`: old |
| A written view makes neighbouring slots within its 4 KiB head due for re-upload instead of nulling them (black flags, walls) | MTrv0/VIctory-AMD-UM `0074263a` | `VICTORY_STALE_TEXTURES=start`: old rule |
| BC7 and packed RGB copy footprints placed relative to their base | trustno1-coder/VIctory-NVIDIA #2411 | — |
| A transient `E_OUTOFMEMORY` no longer discards a pending texture; it is retried | VIctory-NVIDIA #2349 | `VICTORY_OOM_RETRY=0` |
| `MIP_FILTER_NONE` samplers read LOD (0,0) like the hardware; inverted static ranges keep their minimum | Marvisak/VIctory PR #3715 | `VICTORY_MIP_NONE_BASE=0` |
| BCPack rANS lane fixes (a valid stream refused; wrong lane records accepted) | Marvisak/VIctory PRs #2648, #2649 | — |
| Shader translation: a16/g16 split, d16 integer formats, offsets' z | fixafail/VIctory-FixaFail-Fidelity `ac079e19` | — |
| Cube `resinfo` reports 6 faces; `get_lod` on cubes in pixel programs | Marvisak/VIctory PRs #3010, #1004 | — |
| Static-sampler MipLODBias clamped to the D3D12 range | VIctory-NVIDIA #2465 | — |
| Anisotropic filters keep point mips where the device supports it (`OPTIONS19`) | Marvisak/VIctory PR #2031 | `VICTORY_ANISO_POINT_MIP=0` |
| Landings moved off the submitting thread to its helper (bounded at 64 flights) | VIctory-NVIDIA #1298 (land part) | `VICTORY_LAND_HELPER=0` |
| 1 ms timer and no EcoQoS for the process (switches); write-watch ask gap switch, default unchanged | this project; elaboratecl/VIctory-AMD-4K `c825a488` | `VICTORY_TIMER_1MS`, `VICTORY_NO_ECOQOS`, `VICTORY_ASK_GAP_KB` |
| Log lines: DXGI video memory budget every 5 s, device feature tiers at start | this project | `VICTORY_VRAM_LINE=0` |

The shader translator changed (a16/g16, cube queries), so the first start of this version translates shaders and prepares pipelines again; the launcher's preparation does it before play.

## Opt-in (default unchanged)

`VICTORY_SMALL_WHEN_FULL=1` (small levels instead of waiting when the card is full, VIctory-NVIDIA #2493), `VICTORY_TEXTURE_PRIORITY=1` (high residency priority for texture blocks), `VICTORY_RECHECK_LAST=1` (#1562 recheck tier), `VICTORY_KEPT_SWEEP=<frames>` (MTrv0 `d18d8ad9`), `VICTORY_EARLY_NOT=<list|all>` (Dathinel), `VICTORY_UPSCALE_LOD_BIAS=<bias>` (with the 1080p scene only). Launcher comparison sets: `stale-old`, `stale-off`, `textures-extra`, `sky-sharp` ([performance comparison runs](../PERFORMANCE_EXPERIMENTS.md)).

Not taken: NVIDIA #2504 (needs lock-free epochs we lack), eikkapine `803a301c` (same idea as #2493, one mechanism kept), fixafail `865614e2`, Marvisak #3523, #3493, #3436 (sRGB UAV stores), #3647 (needs a bindless base), #2404 (contradicts our documented console tiling).

## Same-place sessions (executable `44e5ab3a…69ff`, local `8bbeb05`)

Series X 1080p→1440p, 16x filtering, texture room 80%, reserve 3,072 MiB, generation off, forest area. Base FPS medians of 5-second intervals:

| Draws/frame | Beta.11 as built | `textures-extra` |
| --- | --- | --- |
| 3,000–3,999 | 11.5 (2 intervals) | 16.6 |
| 4,000–4,999 | 15.6 | — |
| 5,000–5,999 | 15.2 | 14.5 |
| 7,000–7,999 | 13.9 | — |
| Submitting thread, median ms | 41.4 | 35.8 |
| Texture queue due (median / max) | 533 / 18,432 | 506 / 21,782 |
| Card memory in use of its budget | 85 % | 89 % |
| Errors / device removals | 0 / 0 | 0 / 0 |

The routes differed (the first session's median was about 5,000 draws per frame against about 3,900 in beta.10's sessions), so FPS are not directly comparable; heavy-load intervals held 14–15 FPS. The texture fixes re-upload much more (the queue's due slots peak in the tens of thousands), which costs CPU. The operator saw the two sessions as looking the same and no black surfaces were reported; the defaults stay as built. `sky-sharp` changes every static sampler and skips the early list, so in its first run about 700 pipelines were made at once (about 3 FPS in cutscenes): it is not usable as a default and its sky question moves to the next beta.

## Tests

Required source validation; `victory-gpu` 510, `victory-hle` 191, `victory-shader` 294, `victory-formats` 39 library tests pass; launcher 31 cases. Exact-executable probes and full preparation pass.
