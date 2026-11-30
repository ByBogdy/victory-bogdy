# Audit 017 — beta.13: audit bug fixes, real and generated FPS, CPU ports, ray tracing memory and speed, stability guards

2026-11-30. Source-level record with sanitized aggregates; no title assets, tables, private logs, saves or machine identifiers. Test PC: Ryzen 5 3600X (6C/12T, Zen 2), 64 GB DDR4 at 2666 MHz, RX 9060 XT 16 GB (Adrenalin 26.11.2), Windows 11. Starting point: beta.12 ([audit 016](AUDIT_016_BETA12_SOURCE.md)).

## Why

After beta.12 the operator asked for: the generated FPS shown next to the real FPS when FSR 3 frame generation is on; lighter ray tracing memory (with `rt`, about 900 textures waited for memory and trees loaded late); less CPU time on the submitting thread; and the fixes of a read-only bug audit of the beta.12 tree. Beta.13 also starts closing the stability gaps needed before a first non-beta version. A survey of the public VIctory forks (VIctory-NVIDIA pull requests, ReTerryDavis/ReVIctory, monte-alt/vesper, PastiiJay/klbf-lab, readmet3xt-lab/foxhound) came first.

## On by default

| Change | Origin (GPL-3.0-or-later) | Switch |
| --- | --- | --- |
| The FPS line and panel show real and generated FPS with FSR 3 frame generation, e.g. `FPS 35.6 (REAL 17.8 - GENERACION X2)`, from the swap chain's present count (estimated, marked `EST`, when the count is not usable); the panel's "FRAME GEN OFF" while it was on is fixed | ReTerryDavis/ReVIctory `81a5b56a` (`framegen.rs` presented rate) | — |
| An aliasing barrier only for textures cut from a pool block on their first upload (one naming a committed texture is invalid; E_INVALIDARG on Close is fatal), in the prelude and in title lists | ReVIctory `da9a8083` (also foxhound `cdacce26`, klbf-lab `c58e7cbb`); title-list site found by our audit | `VICTORY_ALIAS_COMMITTED=1`: old |
| CPU-answered BVH sizes are kept out of the default landing relay (the builder's late store overwrote the answer) | this project (audit F2) | `VICTORY_LAND_KEEP_ANSWERED=0` |
| No frame-latency wait is owed for a Present that failed; the present copy list is made before the latency object (no handle leak if it fails) | this project (audit F3, F4) | `VICTORY_LATENCY_OWED=0` |
| Title ranges whose end wraps past 2^64 are refused in the BVH builder callbacks and RT input reads (checked arithmetic) | this project (audit F5) | — |
| Live pipeline compiles are guarded against AMD driver compiler access violations: the pipeline is marked not made and a replacement worker starts, instead of the process ending | eikkapine/victory-amd `2b88c2e8`, after DexNom/VIctory #45 and Marvisak/VIctory #3292 | `VICTORY_COMPILER_GUARD=0` |
| The XMA audio decoder thread runs time-critical | after the AMD/Windows audio guidance in the beta.13 web notes | `VICTORY_XMA_PRIORITY=0` |
| Write-watch refusals are kept instead of asking the kernel again (exact) | trustno1-coder/VIctory-NVIDIA #2834 | `VICTORY_REFUSED_KEEP=0` |
| The present's own list goes without a round of the heaps' records (exact) | ReVIctory `57aa7d10` | `VICTORY_PRESENT_ALONE=0` |
| With ray tracing, BVH arenas go on the card only while 512 MB stay under the texture queue's line, else in the PC's memory (textures first); an RT memory line every 10 s | this project | `VICTORY_RT_TEXTURES_FIRST=0`, `VICTORY_RT_TEXTURE_RESERVE_MB` |
| BVH pages whose title memory was released are given back after 4 frames of quarantine | monte-alt/vesper `23d3cc21` | `VICTORY_BVH_RECLAIM=0` |
| A 128-byte box node's second half is read through its first half's copy (exact; ray tracing programs only) | ReVIctory `d6b7c52d` | `VICTORY_BVH_PAGE_REUSE=0` |

## Opt-in (not measured on this card, or changed the picture in tests)

| Change | Origin | Switch |
| --- | --- | --- |
| Rays miss inverted boxes as the console's slab test does (upstream RTX 5090: 20.0 → 31.4 FPS with RT) | VIctory-NVIDIA #3067 | `VICTORY_BVH_INVERTED_MISS=1` |
| BVH builder views coherent only where they load or store past the wave cache; per-program loop limits for the two BVH rehydration programs (upstream: 27.4 → 31.4 FPS, frames over 100 ms 46 → 4) | VIctory-NVIDIA #3063 | `VICTORY_BVH_COHERENT_GLC=1`, `VICTORY_SHADER_LOOP_LIMIT_OF` |
| Joins fed by a scalar load are data on a retry (the RT shadow pass translates) | VIctory-NVIDIA #2993 | `VICTORY_LOADED_JOINS_DATA=1` |
| Spreading thread waits awake for helpers; settle without the submission lock | klbf-lab `2ab64043` (VIctory-NVIDIA #2192/#2842) | `VICTORY_WAIT_SPIN=<us>`, `VICTORY_SETTLE_UNLOCKED=1` |
| Fills behind a copy read the copy's source; title writes invalidate only the caches they meet; title cache-flush list merged into neighbouring list calls | ReVIctory `5e22f833`; VIctory-NVIDIA #3109; ReVIctory `59143e23` + `caaa1354` | `VICTORY_PLACED_THROUGH=1`, `VICTORY_SCOPED_WRITES=1`, `VICTORY_TITLE_SUBMIT_MERGE=1` |
| Texture staging in resizable-BAR card memory (under 85 % VRAM) | monte-alt/vesper v0.7.0 | `VICTORY_REBAR_STAGING=1` |
| Upload buffers placed in pooled upload blocks | eikkapine/victory-amd #13, DoubleGhosty/cool_fox #139 | `VICTORY_UPLOAD_POOL=1` |
| Textures without room made in free space of existing blocks; tightest-fit pool pieces; resting pieces not counted as room; pagefile growth counted as commit left; the old `warm-bad.txt` list read in play | foxhound `97f379ee`, foxhound PR #54 (`b90bb90c`), VIctory-NVIDIA #2392 | `VICTORY_PC_HOLES=1`, `VICTORY_POOL_TIGHT_FIT=1`, `VICTORY_RESTING_NOT_ROOM=1`, `VICTORY_COMMIT_GROWTH=1`, `VICTORY_WARM_BAD=1` (set `b13-tex-new`) |

The last row was on in the first beta.13 test build. In play, textures showed late: the texture queue held up to 18,770 slots due and about 810 waiting for memory (beta.12: 0–350 and about 260). With those switches off they loaded as in beta.12, so they are opt-in until reworked in beta.14. Texture flicker reported in the same session followed the FSR quality setting (balanced), not a beta.13 change: with FSR quality it did not appear.

Not taken: VIctory-NVIDIA #2504 (no matching infrastructure; deadlock risk), #3108 (about 1,400 lines of lock-free code on another tree), ReVIctory BAKE_PICKS (picture risk), HEAP_HOOKS (title code-site tables). FSR 3 frame generation beyond x2: not possible with FidelityFX SDK 2.4.0 (the swap chain generates one frame); the display follows the SDK's count if AMD adds more.

## Tests

Required source validation passes. Library tests: `victory-gpu` 583, `victory-hle` 196, `victory-shader` 306, `victory-loader` 46, `victory-formats` 41; launcher app 7; launcher script 42 cases. The write-watch tests now run one at a time (they shared process-wide state and failed now and then in parallel). Exact-executable probes pass (help, FSR probe, inspect, no-execute bind; window caption and VI icon present).

## Observed gameplay

Same PC, Series S + AMD FSR (quality) + FSR 3 frame generation x2, texture room 80 %, the first beta.13 test build with the configuration that became the default, a short session (about 4 minutes in the world): real FPS 18.9 at 3,000–3,999 draws per frame (beta.12: 17.9), 17.6 at 2,000–2,999 (18.3), 15.1 at 4,000–4,999 (15.4); submitting thread median 40.5 ms over all intervals including loading (beta.12: 36.4 over a longer session); 0 errors, 0 device removals; textures loaded in time and no flicker with FSR quality. The release executable's confirmation session is recorded in the release notes. 30 real FPS, complete HD textures everywhere and long sessions are not verified.
