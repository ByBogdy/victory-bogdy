# Gameplay audit 005 — beta.3 and the next compiler experiment

## Observed application

Released beta.3, clean source `f2b591de777dd4de1ba188c152656eeeaa8ecdda`, executable SHA-256 `3d6597c6806384868e6f423afaef8ca10e255b21cb2b70ed8e85cb6fa90d18ba`. Series S, portable profile, FSR quality, texture room 80, target reserve 3072 MiB, generation initialized but OFF, private direct-file output. The operator reported stationary peaks of 21–22 FPS and their best visual experience so far, then explored other scenes. They later reported flickering textures and a crash. This supersedes the earlier relative visual preference, not the stability limitations.

One requested 60-second capture has 47 process samples spanning 59.658 seconds. Its eleven base-FPS interval summaries range 14.5–20.2, median 16.7; draws range 2240–6174, median 3768. Missing host pipelines range 276–471, median 416; no pipeline was being made in those intervals. Deliberately omitted indirect work remains present (549–614 per frame), so these are incomplete-rendering performance observations. Median process CPU is 84.6%. The scene was not fixed or independently observed. These are interval aggregates, not frame-time percentiles.

A second capture has 53 samples spanning 59.493 seconds. Eleven raw interval summaries range 9.1–246.3 FPS, median 13.0, with 2–8787 draws per frame. The sparse two-draw transition outlier is not world performance; neither the maximum nor the whole-capture median is a matched-scene benchmark. No causal speedup over beta.2 is established. Generation counters remain OFF in both captures, with zero prepare failures; no active-generation or independently measured display-rate result.

The process exited with `0xC0000005` after 12m49.921s wall time. The last two world intervals fell to 14.0 and 3.1 FPS; one pipeline was being made in the last interval. The last texture-room report still indicated room. Both beta.2 and beta.3 private dumps identify an invalid read at `amdxc64.dll+0x861b9f`, address 0x8. This is evidence of the faulting compiler instruction, not a complete symbolized root-cause diagnosis. Flicker preceded closure according to the operator; causation is unproven. Private dumps, full logs and title-specific content are not published.

## Save durability

Existing XGameSave persistence wrote a committed version during gameplay. A read-only snapshot copied nine files across three committed containers (265848 bytes), with source-before/copy/source-after hashes equal. Staging versions and dumps were excluded; live saves were untouched. This proves a durable write and backup, not semantic checkpoint progress, save-anywhere support or successful Continue/reload. Existing shared save storage is separate from shader caches and reused across these betas.

## Reproduced shader compiler defect

Reviewed [Marvisak/VIctory PR 2122](https://github.com/Marvisak/VIctory/pull/2122), open head `bf526d765fc16ac3ae190deee355fb83acdafd77`. A synthetic size-query plus buffer-load shader reproduced a native access violation on actual AMD hardware in this fork. The dedicated size-handle cache alone did not fix it; protecting handle calls alone also failed. Optimizer mask comparison isolated REUSE bit 4: masks 0/1/2/8/16/27 passed and 4/31/29/15 faulted. DXC disassembly showed the remaining shared index chain.

Local checkpoint `b0b8476` scopes identity protection to the new size-query index/handle instructions while retaining folding, dead-code elimination and ordinary reuse. Two pure regressions cover retained ordinary reuse and removal of unused protected queries. The exact synthetic wave32 fixture now creates pipelines and verifies all output on both AMD hardware and WARP under default optimization. Its expected result is forty four-byte records under this fork's existing descriptor semantics; the initial 160 expectation represented bytes and was corrected after WARP exposed the mismatch. No runtime descriptor semantics were changed to fit that expectation.

All nine native size/image cases passed, including the explicitly requested hardware/WARP regression, with no silent unavailable-host pass. This repairs the minimal reproduction; full-title stability and flickering textures still require gameplay. No shader skipping, blanket optimization disabling or new FPS claim.

## Next measurement

Recent descriptor synchronization summaries cost roughly 24–29 ms/frame, including 12–14 ms making views. These are profiling candidates, not additive independent CPU/GPU times or measured savings. First compare beta.4 in the same scene/camera, quality, reserve and generation-OFF conditions, excluding preparation; check texture correctness and crash recurrence before more performance changes. Thirty real FPS requires about 33.3 ms/frame; neither stable 30 FPS nor complete native 1080p rendering has been demonstrated.
