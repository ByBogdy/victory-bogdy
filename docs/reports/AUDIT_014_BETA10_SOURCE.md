# Audit 014 — beta.10: lock cuts in list translation, card and copy paths, and same-place comparisons

2026-11-29. Source-level record with sanitized aggregates; no title assets, tables, private logs, saves or machine identifiers. Test PC: Ryzen 5 3600X (6C/12T, Zen 2), 64 GB DDR4 at 2666 MHz, RX 9060 XT 16 GB (Adrenalin 26.11.2), Windows 11. Starting point: beta.9 ([audit 013](AUDIT_013_BETA9_SOURCE.md)), submitting thread 37.1 ms per frame.

## Sources

Three read-only surveys fed this beta: the public VIctory forks (new work since beta.9), official documentation (AMD GPUOpen RDNA performance guide and Ryzen guidance, Microsoft D3D12 and Windows docs), and our own code study of the submitting thread. Every adopted change came with its upstream author's reasoning and was rebuilt on our tree; each patch header records origin, switch, why it is exact and its tests. An independent review of all changes found no correctness bug.

## Changes on by default (same commands, bytes and synchronization as before)

| Change | Origin (GPL-3.0-or-later) | Switch |
| --- | --- | --- |
| Placed-texture lookups answered from a per-thread cache before the global table (the table only grows) | crossducking/RAZDA4A-XEN `032732a` | — |
| Host-written texture marks under a read-write lock; uploads checked against the list's own set first; clean claims return early | RAZDA4A-XEN `032732a`, `eb3057f7` | — |
| Placed-view shapes cached per thread (shapes only grow) | elaboratecl/VIctory-AMD-4K `7ecfaf90` | — |
| Listed descriptor copies held per table and made as `CopyDescriptorsSimple` runs over consecutive slots (AMD's RDNA guide: "Prefer using CopyDescriptorsSimple … over CopyDescriptors"); `keep_ref` skips an AddRef/Release pair for an unchanged slot | elaboratecl `1fa1d591`, `7ecfaf90`; XaviFortes/VIctory-RDNA `4e3a4d2a` | `VICTORY_LISTED_BATCH=1`: one scatter copy instead |
| Per-draw atomics read before swapping; host signatures under a read-write lock | elaboratecl `39ed628d` | — |
| Card compare state split out of the card-work lock; relay gathers pieces from the results | trustno1-coder/VIctory-NVIDIA #1322 (qlfu) | `VICTORY_RELAY_GATHER=0`: old scan |
| Shader-write declarations once per submission; one-pass take of submission bytes; in-place range joins; rehash skip | VIctory-NVIDIA #1345 (qlfu) | `VICTORY_GPU_WRITE_DEDUP=0` |
| Fused AVX2 compare-and-update of 32-byte words | VIctory-NVIDIA #1637 (Bazovsky) | `VICTORY_FUSED_RUNS=0` |
| Copies under 1 KiB by SSE2/8/4-byte moves instead of `rep movsb` (slow to start on Zen 2), inside the same fault-safe range; a 4-byte tail stays one write | VIctory-NVIDIA #2116 (OGShotz) | `VICTORY_SMALL_COPY=<bytes>`, `0`: old |
| Constant slots of a part resolved under one heaps read lock | VIctory-NVIDIA #1561 part A (mikael-jarvinen) | — |
| A write fault on a block another thread is opening waits for that opening instead of asking Windows (bounded retries) | readmet3xt-lab/foxhound `4349ab56` | `VICTORY_FAULT_ASK=1`: old path |

## Opt-in only (default unchanged)

`VICTORY_MERGE_STRIPES=1` (64-stripe merge lock, #1561 part B), `VICTORY_BURY_THREAD=1` (COM releases on a thread of their own, #1358), `VICTORY_TITLE_AFFINITY=ignore` and `VICTORY_CCD_SPLIT=1` (Marvisak/VIctory PR #3635; a 3600X's two 6-thread L3 halves are below the split threshold), `VICTORY_LIBRARY_STATIC_SAMPLERS=primed` (#1114; needs a driver check first), diagnostics `VICTORY_SKY_SAMPLERS=1` and the picture-changing experiment `VICTORY_FORCE_LINEAR=1`. Launcher comparison sets: `fewer-threads`, `listed-batch`, `beta10-extra`, `fault-ask-old`, `sky-log`, `force-linear` ([performance comparison runs](../PERFORMANCE_EXPERIMENTS.md)).

Not taken: VIctory-NVIDIA #2188 (its admission deferral does not exist here), #2174 (fixes code we lack; one atomic publish not exact), #2175 (lock-free epochs without established happens-before), the TextureQueue part of #1675 (needs a large upstream base).

## Same-place comparisons (one executable, three sessions)

Executable `7cacec84…8e71` from local `d4c290d`, Series X 1080p→1440p, 16x filtering, texture room 80%, reserve 3,072 MiB, generation off, the same forest area. Base FPS medians of 5-second intervals:

| Draws/frame | Beta.10 as built | `fewer-threads` | `beta10-extra` |
| --- | --- | --- | --- |
| 3,000–3,999 | **18.6** | 18.0 | 17.4 |
| 4,000–4,999 | **17.4** | 16.5 | 15.1 |
| 5,000–5,999 | 12.3 (2 intervals) | 14.5 | 14.3 |
| Submitting thread, median ms | **33.1** | 38.4 | 36.3 |
| Errors / device removals / null raw twins | 0 / 0 / 0 | 0 / 0 / 0 | 0 / 0 / 0 |

Beta.9 gave 37.1 ms, 17.8 and 17.0 FPS at the first two loads. Fewer worker threads slowed the work the submitting thread spreads over them, and the opt-in set was slower too: both stay off. In one forest area a hillside showed black while the texture queue was near its room (10.6 GB of an 11.2 GB line, about 200 slots due and 200 waiting for memory) — a candidate for a larger texture room next. Short, unmatched sessions; 30 real FPS is not reached.

## Tests

Required source validation passes; `victory-gpu` 489 and `victory-hle` 190 library tests pass; launcher 31 cases. Three `watch` tests fail intermittently only when the suite runs in parallel, on beta.9 as on beta.10 (shared global guard state), and always pass serially; their isolation is open work.
