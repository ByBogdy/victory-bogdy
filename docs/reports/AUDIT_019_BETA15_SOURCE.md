# Audit 019 — beta.15: smoother FSR presentation, shorter pipeline waits, shader fixes, read-back pool

2026-12-01. Source-level record with sanitized aggregates; no title assets, tables, private logs, saves or machine identifiers. Test PC: Ryzen 5 3600X (6C/12T, Zen 2), 64 GB DDR4 at 2666 MHz, RX 9060 XT 16 GB, Windows 11. Starting point: beta.14 ([audit 018](AUDIT_018_BETA14_SOURCE.md), `4ce773e`).

## Why

Beta.14 cutscenes stayed near 25 FPS with uneven pacing (about a quarter of FSR presents more than two refreshes late), new pipelines stalled draws while the driver compiled them, and a few shader translations differed from the console. Four groups ported candidates from the public forks; each change was played behind its own switch (`BETA15A` sets) before the defaults were chosen.

## On by default

| Change | Origin (GPL-3.0-or-later) | Switch |
| --- | --- | --- |
| FSR swap chain from the newest FidelityFX provider available (`auto`) | local; providers logged per VIctory-NVIDIA #3913 | `VICTORY_FSR_PROVIDER=3` restores beta.14 (`fsr-3`) |
| Draw waits end when the driver compile begins; dispatches still wait in full (black shadows on an empty cache, NVIDIA reverted #2580 for compute) | VIctory-NVIDIA #2580, #2414 | `VICTORY_PIPELINE_WAIT_COMPILES=1` (`pipe-wait`); `VICTORY_PIPELINE_CUT_DISPATCHES=1` (`pipe-nowait-all`) |
| Pipelines refused for want of memory asked for again after 1 s | VIctory-NVIDIA #2616 | `VICTORY_PIPELINE_OOM_RETRIES=0` |
| Shader: fixed-trip loops, dword alignment, `v_cmp_class` bits, wave64 UAV order, mesh group stride, SCC carry | VIctory-NVIDIA #3844, #3894, #2462, #2421, #2479, #2487 | one switch each; `shader-legacy` turns all off |
| Read-back buffers kept (at most 64 buffers / 256 MiB, oldest let go first) | foxhound PR #116 | `VICTORY_READBACK_POOL=0` |
| Copies beside the guards open a block without the lock | VIctory-NVIDIA #4027 | `VICTORY_COPY_OPEN_UNLOCKED=0` |
| Frame-times and FSR cadence lines in the log | VIctory-NVIDIA #3999, #3913 | diagnostics only |

Opt-in: `map-once` (#3850), ray-tracing sets `rt-lite-b15`, `rt-lite-geometry`, `rt-lite-b14rt` (victory-proton `ae1624b6`, `f7ace5b8`: builder barrier, late slot copies, geometry first).

## Review findings fixed before release

An internal read-only audit of `bc454f9` against `4ce773e` (14 findings, none critical) led to: F4 the read-back pool had no byte limit and never let buffers go → capped, oldest first, test added; F6 a pipeline retried after an out-of-memory refusal kept its "at the compiler" mark → reset; F3 FSR `auto` checked on a real run (swap chain 4.0.0, frame generation context 3.1.6, generation on every present). F1 (builder barrier per dispatch) is the main suspect for the ray-tracing slowdown and stays opt-in; batched barriers are beta.16 work.

## Observed gameplay (Series S + FSR quality + FG x2, room 80 %, short sessions, 0 errors each)

| Run | Cutscenes (median) | 2k draws | 3k draws | Submitting thread | Notes |
| --- | --- | --- | --- | --- | --- |
| beta.14 | 24–26 | 20.0 | 19.5 | 31.9 ms | reference |
| beta.15 defaults of the test build | 25.6 | 19.6 | 19.4 | 30.7 ms | ~25 % of presents > 2 refreshes late |
| + FSR `auto` | 25.3 | 20.8 | 20.2 | 31.0 ms | late presents 8 of 103 → smoother |
| + waits end at compile | 26.5 | 20.0 | 18.5 | 30.4 ms | operator: cutscenes more fluid, faces better |
| rt-lite | ~20.2 | 17.8 | 16.9 | 43.5 ms | beta.14 rt-lite: ~22 / 19.0 / 15.9 |

The final defaults combine the two improvements; that combination is confirmed in a same-mode session before the release is published (recorded in [test results](../TEST_RESULTS.md)).

## Known limits

Internal render resolution in the recommended mode is 1280×720 upscaled to 1920×1080, so textures look soft; ~135–190 draws per frame in cutscenes are still dropped without a host pipeline; 203 of 25,782 shaders do not translate. All three are beta.16 work. Not verified: 30 real FPS, long sessions.
