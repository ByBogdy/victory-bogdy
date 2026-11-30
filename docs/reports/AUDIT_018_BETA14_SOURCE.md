# Audit 018 — beta.14: submissions sent by their own thread, lighter guarding, faster BCPack decoding, texture fixes

2026-11-30. Source-level record with sanitized aggregates; no title assets, tables, private logs, saves or machine identifiers. Test PC: Ryzen 5 3600X (6C/12T, Zen 2), 64 GB DDR4 at 2666 MHz, RX 9060 XT 16 GB (Adrenalin 26.11.2), Windows 11. Starting point: beta.13 ([audit 017](AUDIT_017_BETA13_SOURCE.md)).

## Why

Beta.13 ran at about the same real FPS as beta.12: one submitting thread (about 37 ms per frame) limits a 6-core CPU. The operator asked for many more real FPS, cutscenes toward 30 and textures in time. A survey of the public forks (VIctory-NVIDIA pull requests, readmet3xt-lab/foxhound, elaboratecl, DoubleGhosty/cool_fox, ReTerryDavis/ReVIctory, eikkapine/victory-amd and others) ranked the candidates; three groups ported them and every change was played on the test PC before it became a default.

## On by default

| Change | Origin (GPL-3.0-or-later) | Switch |
| --- | --- | --- |
| A prepared submission is sent by a thread of its own while the next one is prepared; fence values, present order and ray tracing submissions keep their order | readmet3xt-lab/foxhound `662ed959` (= VIctory-NVIDIA #1418), with the before-hash snapshot of VIctory-NVIDIA #3881 (Biskwit `4d3eae2`) | `VICTORY_SUBMIT_SPLIT=0`, `VICTORY_RELAY_COPY=0`, `VICTORY_SPLIT_BEFORES=0` |
| The state preludes are recorded on a thread of their own and placed in order (also in published submissions) | foxhound PR #89 | `VICTORY_PRELUDE_AWAY=0` |
| A submission's view refreshes are guarded in one pass | foxhound `dd8c48ab` (VIctory-NVIDIA PR #80) | `VICTORY_GUARD_BATCH=0` |
| The guards' lock is retried 50 µs before sleeping | VIctory-NVIDIA #3523 | `VICTORY_GUARD_SPIN=0` |
| Texture-queue notes are posted when its lock is busy and made by the holder | VIctory-NVIDIA #3476 (first half) | `VICTORY_QUEUE_POST=0` |
| BCPack decoding up to about twice as fast, byte-identical, without PDEP/PEXT on Zen 2 (CPUID-gated) | elaboratecl `88b714c2` | `VICTORY_BCPACK_OLD=1`, `VICTORY_BCPACK_SIMD=0` |
| Slot writes without placed views skip the spans lock (exact) | VIctory-NVIDIA #3514 (first half) | `VICTORY_SPANS_QUICK=0` |
| Deferred texture flips are pinned to the record that was uploaded | VIctory-NVIDIA #3840 | `VICTORY_PIN_FLIPS=0` |
| Small unordered-access textures (terrain page table) get host copies with their views | foxhound `39e33eb0` | `VICTORY_UNORDERED_NOW_KB=0` |

## Opt-in

| Change | Origin | Switch |
| --- | --- | --- |
| Hash turns of unchanged guarded textures back off up to N frames | foxhound PR #83 | `VICTORY_TEXTURE_TURN_MAX=64` (set `tex-turns`) |
| Bounded, spread once-a-second sweep | VIctory-NVIDIA #3858 | `VICTORY_SWEEP_BOUNDED=1`, `VICTORY_SWEEP_SPREAD=1` |
| Beta.13's texture-room switches reworked so they never cut admission of new textures; room by blocks at eviction; holes only in held blocks; global best fit | VIctory-NVIDIA #3754, #3711; cool_fox PR #166; foxhound `97f379ee`, PR #54 | `VICTORY_RESTING_NOT_ROOM`, `VICTORY_ROOM_BY_BLOCKS`, `VICTORY_PC_HOLES`, `VICTORY_POOL_TIGHT_FIT` |
| Three times the texture pass time for a backlog | VIctory-NVIDIA #3478 | `VICTORY_TEXSPK_BACKLOG=1` |
| Gray stand-ins for 1D, 3D and cube slots | VIctory-NVIDIA #3780 | `VICTORY_NEUTRAL_ALL_KINDS=1` |
| Ray tracing A/Bs | Project-VC measurements | sets `rt-lite-rays-off`, `rt-lite-water-off` |

Not taken: VIctory-NVIDIA #3705 (our refresh already sifts on the worker pool), #3832 (needs per-slot visibility marks), the rest of #3514 and #3476 (different queue), ReVIctory `30f351de` (needs a video memory module), eikkapine MESH_ONE_DIM (mesh dispatches already run as x,1,1) and PRESSURE_LEVELS (`VICTORY_SMALL_WHEN_FULL` exists), the #3809 companions LAZY_COMPARE_MB / LAZY_NARROW / TABLE_SAME and #3103 (SETTLE_UNLOCKED with the split: do not combine them).

## Tests

Required source validation passes. Library tests: `victory-gpu` 607, `victory-hle` 196, `victory-shader` 306, `victory-loader` 46, `victory-formats` 49 (new: BCPack decoders compared byte for byte on generated tables and streams for every format and BC7 mode; pool range index against a full walk; flip pinning; stand-in kinds). `victory-gpu` also passes with the split, posted notes, preludes away and batched guards all set. Launcher script 42 cases. No unit test drives the split send path itself (it needs a device and the relay): it was checked in play.

## Observed gameplay (test build, same PC, Series S + AMD FSR quality + FSR 3 frame generation x2, room 80 %, short sessions)

| Configuration | Real FPS at 2,000–2,999 / 3,000–3,999 draws | Submitting thread | Cutscenes |
| --- | --- | --- | --- |
| beta.13 release | 17.3 / 17.4 | 36.9 ms | 24–26 |
| beta.14, only the first defaults (batched guards) | 17.3 / 16.5 | 40.3 ms | 25–27 |
| + split | — / 17.7 | 35.4 ms | about 24 |
| + split, posted notes, preludes away, guard spin, texture turns (`split-all`) | **20.0 / 19.5** | **31.9 ms** | 24–26 (preparing 23–26 ms; another limit there) |
| `split-all` + `rt-lite` | 16.4 / 16.5 (beta.13 rt-lite: — / 15.8) | 44.3 ms (51.1) | 21–23 |

0 errors and 0 device removals in every session. The release defaults are `split-all` without the texture turns (with ray tracing, textures looked a little slower to load; the texture queue's median was 31 slots due against 52 in beta.13). 30 real FPS, complete HD textures everywhere and long sessions are not verified.
