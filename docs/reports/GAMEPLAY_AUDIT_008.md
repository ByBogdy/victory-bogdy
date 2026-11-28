# Audit 008 — beta.5 gameplay and beta.6 experiments

2026-11-28. Sanitized aggregates; no title assets, tables, private logs or machine identifiers.

## Beta.5 observation

The operator ran published beta.5, exact clean application source `4ca00219f59998ecef8fea0366fffa7736de6052`, then closed it normally with exit 0 after approximately 244 seconds. The requested 180-second monitor observed 152.610 seconds and 136 process samples before closure; sample timestamps span 151.448 seconds. This is not three completed minutes of capture or a long stability test.

Of 29 frame-rate intervals, the explicit two-draw transition at 338.5 FPS is excluded. The remaining 28 span 12.5–25.8 base FPS, median 19.45, with 1,361–5,286 draws/frame. The final fifteen intervals span 16.4–20.5, median 18.9, with 2,955–4,345 draws/frame. These changing scenes are not a matched benchmark against beta.4. The operator considers beta.4 steadier and it remains the preferred reference; do not describe beta.5 as an established performance improvement.

Generation remained OFF: 5,114 off presents, zero on, zero prepare failures in the capture. No ERROR/device-removal line was observed. No missing external-table warning was observed. Warning absence does not prove full decoding or complete textures. Rate-limited diagnostics demonstrate that the submission-time guard actually suppressed stale deferred uploads; the logged counter reached at least sixteen. This is not an exact suppression total or independent visual proof.

Across 148 descriptor summaries, median sync time was 18.605 ms/frame, including 9.165 making, 3.675 reading/comparing, 3.57 asking and 1.135 waiting. Whole-capture median preparation was 39.4 ms, copies 18.3 and copy-back 12.6; these overlap and must not be added as independent phases. Machine-normalized CPU median was approximately 81%; median working set approximately 20,965 MiB. Runtime summaries are not raw frame-time percentiles or independent displayed-frame measurements.

## Beta.6 queue experiment

The texture queue originally stores each `Waiting` record in a B-tree. Every locked census follows those nodes; descriptor updates also search the tree. The selected change uses a contiguous vector and a sparse slot-to-position hash map, retaining all existing metadata, write identities, queue transitions and held-entry handling. Memory scales with live entries, not the largest slot number. Swap removal updates the moved slot's position. Service order is still sorted by unique write identity; diagnostic slot output is sorted after releasing the lock.

This selectively follows the contiguous-storage idea in NVIDIA `28f87efc4fb49e6c1a6b3ed0feafadbbade56f3b`, rather than importing its broad batching/queue rewrite. Deterministic tests compare 8,192 replacements/removals with the old ordered reference and verify service order after removals. The same three optimized cases pass before and after the storage change.

Rust 1.98.1, release/znver2, same flags, single build job, no competing game/preparation: 12,000 synthetic slots, 128 full queue scans and 128,000 mixed descriptor updates per sample, seven samples after warmup. Scan fixtures include fresh, partial, retry and checked entries. Updates use a separate queue so timing does not change the scan fixture.

| Measurement | Original source `646d6e9` median (range), ms | Candidate `837a006` median (range), ms |
| --- | --- | --- |
| 128 scans | 60.4391 (58.9041–61.7326) | 54.726 (49.846–57.418) |
| 128,000 mixed updates | 14.3168 (14.242–14.7295) | 1.7408 (1.7154–1.9328) |

Measured median reductions: 9.45% for scans and 87.84% for updates. These are isolated CPU costs, not FPS gains or an 87.84% reduction in the entire descriptor phase. One original scan costs approximately 0.472 ms; it does not explain all 18.605 ms of descriptor work.

## Beta.6 shader correctness

Microsoft's [DXIL CalculateLOD contract](https://github.com/microsoft/DirectXShaderCompiler/blob/main/docs/DXIL.rst#calculatelod) uses one spatial coordinate for Texture1DArray and two for Texture2DArray. Their array-layer coordinate is not an input to LOD calculation; unused coordinates must be undefined.

The new synthetic pixel-shader regression lowers actual machine instructions, exports both clamped and unclamped LOD results and requires a native DXIL validator. It failed before the fix on 1DArray with `out of bound coord must be undef`. The minimal correction sets only the unused array coordinates to undefined. Afterward native validation passes for 1DArray, 2DArray, 1D, 2D and 3D. Credit NVIDIA `a30a2281ab3d2c6363ad5689358fa0d475213c2f`, ported there from VItoriaBr `18df163`.

The existing AMD buffer-size index/handle identity protection is preserved. This shader change requires a new translator cache fingerprint and preparation using the new executable; old binaries/cache entries remain available. Repairing invalid DXIL can affect mip selection or pipeline acceptance, but no claim that it fixes every flicker, improves beta.6 gameplay or reaches 30 real FPS is established.

## Reviewed alternatives and remaining gates

Beta.6 source now also implements optional title-scoped Discord Rich Presence with configured public application ID and asset `logo`. Isolated protocol/lifetime/error tests pass, and a real connection-only handshake reached READY without publishing activity. Source validation after this addition passes 99 selected Rust/twelve launcher cases, eleven explicit omissions, plus the isolated presence suite. No render-thread Discord work, new crate/SDK dependency, account token or global setting. See [the presence contract](../DISCORD_RICH_PRESENCE.md); actual title acknowledgement and visual profile/artwork confirmation remain separate.

The complete NVIDIA optimizer/renderer merge is not imported. The AVX2 copy-back fallback candidate is bypassed by the current default safe-copy path. Allocation-only texture-readback deduplication can lose an earlier valid write; it is not adopted. The frame's copy-back counter excludes texture landing, so it does not justify the earlier proposed texture-readback parallelization.

NVIDIA's `KEEP_SHOWN=checked` first/last-page heuristic was reviewed: same sampled endpoints do not establish whole-texture identity. It is not enabled or imported in this candidate. Pooled-only alias barriers and larger signature/wave changes remain separate candidates requiring targeted evidence. No render pass, texture quality, shader or licensing check is disabled to claim speed.

Required source checks, preservation of native AMD/WARP regressions, exact application build/probes/icon, shader/pipeline preparation, signed CI, release verification and a same-scene gameplay comparison are separate gates. The operator must still assess texture completeness, flicker and longer-session stability. No 30-real-FPS or complete 1080p claim.

## Published beta.6 artifact and preparation

Exact clean signed application source: 8b8eda142f50794ed128530377e5358eccbf8b4b. Executable SHA-256: da81370952f59108f7b9d6bedd6c153f7ff35712dd86aa91923a1ab0edc24e2b. ZIP SHA-256: 5dcd3259e1b3634b7e8a15afddc57fe1c19f41001ab5d51479aa04287b20c171. Source PR15 merged normally as 33bd8c6 after both proposal checks passed; release tag points to the exact application commit. All five uploaded asset digests match local files and the ZIP contains exactly eleven reviewed files, including the embedded-worker executable; no separate helper installation is needed.

The optimized Rust 1.98.1/znver2 build passed in 3m31, as did binary privacy, exact SDK/help/inspection/no-execute binding, unchanged game hash, source-matching original VI icon and requested caption checks. Offline probes did not publish presence. Native array LOD/query tests and required 99 Rust/twelve launcher cases plus isolated IPC suite pass, eleven explicit omissions.

Preparation using this exact executable: 33 carriers, 25,782 shaders cached/203 not translated in 288 seconds; bounded 512 used pipelines all made in 6 seconds, zero missing host pipelines or terminated workers in that batch. The 70 prior bad markers were retained; no full 83,600-pipeline/library completion is claimed. Preserve beta.4/5 and old cache entries. Actual beta.6 gameplay FPS, texture/flicker stability, title activity acknowledgement and visible Discord image remain unverified.
