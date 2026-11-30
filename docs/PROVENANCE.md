# Source provenance and credits

## Optional local Discord presence

Original Bogdy Rust lifecycle wrapper, embedded PowerShell/.NET asynchronous IPC helper, private aggregate diagnostics and isolated fake-pipe tests. Protocol behavior was checked against [Discord's unauthenticated Rich Presence documentation](https://github.com/discord/discord-api-docs/blob/main/developers/discord-social-sdk/development-guides/setting-rich-presence.mdx) and the official [discord-rpc framing/serialization reference](https://github.com/discord/discord-rpc). No SDK/DLL, implementation source or new crate from that repository is redistributed. Only the maintainer's public application ID and asset key are configured; no Discord credential is required.

## Beta.6 queue storage and array LOD

The contiguous queue-storage experiment selectively follows [NVIDIA 28f87efc4fb49e6c1a6b3ed0feafadbbade56f3b](https://github.com/trustno1-coder/VIctory-NVIDIA/commit/28f87efc4fb49e6c1a6b3ed0feafadbbade56f3b), GPL-3.0-or-later. Bogdy retains the existing complete `Waiting` metadata and transition logic, adds a small vector/position-map adapter, preserves diagnostic sorting outside the lock, and adds ordered-reference/service-order regressions and the reproducible seven-sample lab. Upstream's full hot/cold metadata split, delayed batching and lock changes are not imported.

Array CalculateLOD coordinates selectively adapt [NVIDIA a30a2281ab3d2c6363ad5689358fa0d475213c2f](https://github.com/trustno1-coder/VIctory-NVIDIA/commit/a30a2281ab3d2c6363ad5689358fa0d475213c2f), credited there to uiliannn/VItoriaBr `18df163`, GPL notices preserved. Bogdy adds an actual synthetic pixel-program/native-DXIL-validator regression, reproducing the failure before the fix and validating five dimensions after it. [Microsoft's DXIL specification](https://github.com/microsoft/DirectXShaderCompiler/blob/main/docs/DXIL.rst#calculatelod) independently defines the coordinate contract. No title shader is included. See [audit 008](reports/GAMEPLAY_AUDIT_008.md) for timings, credits, rejected alternatives and limits.

## Deferred texture host-write correction and native readback lab

The submission-time host-written recheck selectively adapts [trustno1-coder/VIctory-NVIDIA 3f6ba0116fd1bce95f78e66b5ad00558768a0501](https://github.com/trustno1-coder/VIctory-NVIDIA/commit/3f6ba0116fd1bce95f78e66b5ad00558768a0501), GPL-3.0-or-later. Existing notices remain. Bogdy adds the isolated claim helper, deterministic before/after regression, ordinary/legacy/staging-state assertions and rate-limited suppression diagnostics. This is not a wholesale renderer/optimizer update or a verified gameplay repair.

The synthetic D3D12 readback fixture, byte/padding/order/invalid-ticket checks and repeatable timing lab are Bogdy additions using existing attributed format tiling and host APIs. [XaviFortes/VIctory-RDNA e4250eb5771a6cd492bb50d2feddbddfa529959c](https://github.com/XaviFortes/VIctory-RDNA/commit/e4250eb5771a6cd492bb50d2feddbddfa529959c) and lifetime follow-up `af65a791ba3ab0f97cf9108f83649b5fb9735cb1` were reviewed as leads; their parallelization/deduplication code is not imported. Production readback behavior is unchanged. [Audit 007](reports/GAMEPLAY_AUDIT_007.md) distinguishes the actual frame timer from the isolated texture-readback lab and records the configured-table reference.

## Scalar-code bounds correction and texture investigation

The minimal shader-IR tracking-table correction and synthetic regression selectively adapt [fxceless/victory-fork 8ddcf358306835dd4ac95bea6d4672a65b4ab9a5](https://github.com/fxceless/victory-fork/commit/8ddcf358306835dd4ac95bea6d4672a65b4ab9a5), GPL-3.0, credited there to illuminatedfellow, Vice-Tay `00eaf47c77431830c0342bb87f88de8bf2e4fb06` and avatarmanz/VIctory-7900XTX #325. Bogdy reproduced the panic before the fix and tested the corrected path. The source contains synthetic words, not title assets.

Explicit CLI/launcher exposure of the existing target reserve and its argument/metadata tests are Bogdy changes motivated by private aggregate texture-queue evidence. The broader fxceless `2eade68` memory-budget patch was reviewed but not imported; its measured over-budget condition is not established here. Static sampler ordering already comes from the existing NVIDIA pin. No ray-guide omission or additional shader hash skip is adopted as a speedup. The earlier skornuta `57fb136` pin/credits remain; its current license-removal-only update is not imported. A Belobug source lookup returned 404 and supplies no imported code.

## AMD buffer-size compiler experiment and visible identity

Adapted imjustprism's [Marvisak/VIctory PR 2122](https://github.com/Marvisak/VIctory/pull/2122), open head `bf526d765fc16ac3ae190deee355fb83acdafd77`: dedicated size-query handles and the synthetic wave32 buffer-size/load fixture, paths crates/victory-shader/src/emit/lower.rs and size_tests.rs in that head. This older NVIDIA-derived Lower architecture lacks the newer entry/join caches, so the local change adds its own size cache. GPL notices and upstream credits are retained. Cache separation alone did not fix the local reproduction. Bogdy adds scoped index/handle identity protection through the existing REUSE optimizer, two optimizer regressions, explicit AMD/WARP verification and test-only optional synthetic DXIL output. Existing record-count semantics are retained; audit 005 documents the failed attempts and fixture correction. No title shader, dump or other proprietary input is published.

Exact visible caption, generated geometric VI icon, resource compilation, top-level caption enforcement/child regression and launcher diagnostics are project changes. They do not remove upstream author/license/provenance text or modify immutable historical releases. No external bitmap/title-company artwork or new package dependency is used.

Reviewed fxceless/victory-fork `368967f8fea2a982cea134c5a051b2afe7d9fc8f` on 2026-11-28 at 13:32 UTC; the 40-file change resets toward NVIDIA `959dcaf` and enables ray-tracing/water settings. No code from that change is imported in this iteration. Older credited scalar/sampler work remains separately attributed below.

## AMD generation comparison iteration

Title-window selection adapts trustno1-coder/VIctory-NVIDIA `3f054e46778d4348b312f9aef02c4772f15007d0` (host.rs/lifecycle.rs). Alias-source ownership adapts `74d6f2408bd9f0a6b99fb72b6583623f95e7e5d9`, preserving CwWwWwW/fxceless PR #1336 and CuteBooty/victory-8gb credits, across resource/object/draw/external/texture-ahead call sites. Bogdy adds overflow/concurrency checks and an explicitly executed GPU lifetime test without a silent unavailable-host pass. Optional DXGI presentation adapts the host.rs portion of NVIDIA `8fc22547c81a0ae6e2e9d0669f776854016fb8a1`; it remains opt-in here. No unrelated frontend, shader or mod paths are imported.

Generation callback layout follows official AMD SDK `7539ae8b6568ad29ed78a753404351daf3b5cca7`, Kits/FidelityFX/framegeneration/include/ffx_framegeneration.h. New recording counters measure accepted SDK command recording, not displayed frames. CLI/launcher comparison controls, direct output drain tests and honest base-rate labels are original Bogdy changes. The direct-recording experiment selects existing attributed core paths and retains asynchronous submission for native generation. These references do not establish an AMD FPS gain.

## AMD PC FSR experiment

The optional native PC upscaler in runtime/crates/victory-gpu/src/streamline/pc_fsr.rs uses the API layouts/context approach reviewed in DexNom/VIctory 4ad869278a348826516e9c3255ff3fd5a947c7c7 modules/fidelityfx.rs and AMD SDK v2.4.0 headers. It runs on the existing attributed NVIDIA ordered host-list/resource/temporal-input bridge; it does not transplant a second renderer. Analytical-provider selection adapts eikkapine/victory-amd def438032d5ca49969d8f6fbac5c89ddc4080104 framegen.rs, GPL-3.0. Original provider validation, resource checks, retained resized-context lifetime, CLI/profile/installer and tests are documented in AMD_FSR_EXPERIMENT.md. AMD DLLs remain external and subject to their separate license; they are fetched only from official commit 7539ae8b6568ad29ed78a753404351daf3b5cca7 with pinned identity and signature checks. Other surveyed forks are credited in that report; no unrelated binary/mod path is imported.

## Current original work

The initial `bogdy-performance` library, validation/publication scripts, CI configuration and project-specific documentation were developed for VIctory Bogdy. No precompiled compatibility executable was renamed or included.

The standard GNU GPL version 3 license text is preserved unchanged in `LICENSE`; it is not claimed as original project work. The package declares `GPL-3.0-or-later`.

## Mandatory technical references

These public source repositories were cloned for review on 2026-11-28:

| Repository | Reviewed checkout commit | License declared by that checkout | Integration state |
| --- | --- | --- | --- |
| [DexNom/VIctory](https://github.com/DexNom/VIctory) | `4ad869278a348826516e9c3255ff3fd5a947c7c7` | GPL-3.0-or-later | Source imported under `runtime/`; no binary tables imported |
| [trustno1-coder/VIctory-NVIDIA](https://github.com/trustno1-coder/VIctory-NVIDIA) | `64d4931b3dd90305134512b805fc98f04119fb6e` | GPL-3.0-or-later | Portable core and shader/PSO preparation imported on experiment/amd-preload |
| [stellarr-studio/kelvaroq](https://github.com/stellarr-studio/kelvaroq) | `92606ea7f5da5bab74e4eee7f3045b060c7020a8` | GPL-3.0-or-later | Runtime not yet imported |

Credits belong to these projects and their upstream authors for the referenced compatibility, graphics and research work. VIctory Bogdy is independently maintained and does not imply their endorsement.

## Runtime import and Bogdy modifications

The `experiment/amd-preload` update follows the pinned NVIDIA checkout's core `crates/`, workspace/build fingerprints and selected application helpers: census, inspect, run, shader, translate, native_1440p and warm. Full-state graphics capture/replay derives from victory-gpu/src/pipeline/known.rs and apps/victory/src/warm.rs. Existing AMD contributions by upstream authors, including Belobug, retain credit. The D3D12 matching/export helper is adapted from that reference entry point. No proprietary DLL downloader/play frontend or MFG unlocker is exposed by the new frontend.

Bogdy retains external BCPack loading, inactive store entitlement responses and canonical source-output policy. Original additions include minimal CLI/preload orchestration, worker validation, process-only AMD profile, automatic carrier discovery, private preparation inventories and launcher/packaging/documentation. Optional inherited GPU bridge source does not imply active DLSS or verified FSR. The initial alpha provenance below remains historical.

195 tracked text source/manifests/license files were imported from the pinned DexNom checkout: `crates/`, `apps/`, `xtask/`, synthetic fixtures and workspace configuration. Credit also belongs to VIctory's original upstream authors, including the Marvisak/VIctory project. No precompiled runtime, game file or binary format table was imported. Existing source notices are preserved.

Bogdy changes: Windows binary target/CLI branding `victory-amd`; integration of the original `bogdy-performance` library through the `frame-stats` command; external runtime loading of BCPack tables instead of embedding them; inactive/unverified store entitlement responses instead of an automatic ownership assertion; explicit external-data test annotations; a generic synthetic path comment sanitized without changing behavior; source formatting; build/path-remapping, launcher and release tooling.

The asset-policy helper additionally uses canonicalized source-tree markers at runtime instead of embedding the developer's workspace path. The original compiled-path helper is retained only for tests; all four policy regression cases passed.

The format tests that need undistributed tables are explicitly ignored by default, rather than reported as executed. No third-party author is removed or replaced by the Bogdy name. [Dependency license texts](THIRD_PARTY_NOTICES.md) cover the 85 resolved registry packages inventoried for this build.

Beta.8 adapts, each under GPL-3.0-or-later with local changes and tests recorded in [audit 012](reports/AUDIT_012_BETA8_SOURCE.md): crossducking/RAZDA4A-XEN `75333d7` (list-slot raw twins), elaboratecl/VIctory-AMD-4K `94a1aedfcf` (stand-in alpha), trustno1-coder/VIctory-NVIDIA `a296b0560c` and `260e446162` (word compares), heayr/victory_patch `611101b60` and `cd8a1f636` (pending flag, wide count). The AMD settings menu replaces the inherited NVIDIA menu's items in `host/menu.rs`.

Beta.9 adapts, under GPL-3.0-or-later with local changes recorded in [audit 013](reports/AUDIT_013_BETA9_SOURCE.md): trustno1-coder/VIctory-NVIDIA PR #1014 by mikael-jarvinen (merge `2d53cf8e074021f4eddb2fb948ee2eec28d6950d`, head `0575055309ab001d88bf6fd4fbf30c128d056c69`): read-only GPU page protections recorded from `XMemVirtualAlloc`/`VirtualProtect` and subtracted from shader UAV write declarations (`VICTORY_GPU_RO_SKIP`, `VICTORY_GPU_RO_CHECK`). Eight hunks were applied by hand to this tree's layout; its documentation files were not taken.

Beta.10 adapts, each under GPL-3.0-or-later with local changes and tests recorded in [audit 014](reports/AUDIT_014_BETA10_SOURCE.md): crossducking/RAZDA4A-XEN `032732a` and `eb3057f7` (placed-texture cache, host-written marks); elaboratecl/VIctory-AMD-4K `7ecfaf90`, `1fa1d591` and `39ed628d` (shape caches, listed descriptor copies, `keep_ref`, per-draw atomics); XaviFortes/VIctory-RDNA `4e3a4d2a` (snapshot copies, same idea); trustno1-coder/VIctory-NVIDIA PRs #1322 and #1345 (qlfu), #1637 (Bazovsky), #1561 (mikael-jarvinen), #2116 (OGShotz), #1358 (qlfu), #1114 (mrp1no); readmet3xt-lab/foxhound `4349ab56` (`VICTORY_FAULT_ASK`); Marvisak/VIctory PR #3635 (TG0000, title affinity). Exact patch texts with their headers are kept with the maintainer.

Beta.11 adapts, each under GPL-3.0-or-later with local changes and tests recorded in [audit 015](reports/AUDIT_015_BETA11_SOURCE.md): MTrv0/VIctory-AMD-UM `0074263a` (staged levels, due neighbours) and `d18d8ad9` (kept sweep); trustno1-coder/VIctory-NVIDIA PRs #2411 and #2349 (NemesisDawn), #2465, #2493 (cxchhh), #1298 (NexiaMoe), #1562 (mikael-jarvinen, recheck tier); Marvisak/VIctory PRs #3715 (Moon0755), #2648 and #2649 (chaseb64), #3010, #1004, #2031; fixafail/VIctory-FixaFail-Fidelity `ac079e19`; Dathinel/victory-4gb `7682d863` (early-not); elaboratecl/VIctory-AMD-4K `c825a488` (ask gap). Patch texts with their headers are kept with the maintainer.

Beta.15 adapts, each under GPL-3.0-or-later with local changes and tests recorded in [audit 019](reports/AUDIT_019_BETA15_SOURCE.md): trustno1-coder/VIctory-NVIDIA #2580, #2414, #2616, #3913, #3999, #3844, #3894, #2462, #2421 (fixes Marvisak/VIctory#3766), #2479, #2487, #3850, #4027; readmet3xt-lab/foxhound PR #116; FiveNine/victory-proton `ae1624b6` and `f7ace5b8` (opt-in ray-tracing sets).

Beta.14 adapts, each under GPL-3.0-or-later with local changes and tests recorded in [audit 018](reports/AUDIT_018_BETA14_SOURCE.md): readmet3xt-lab/foxhound `662ed959` (submit split, = trustno1-coder/VIctory-NVIDIA #1418 and Biskwit/VIctory-reloaded `d5bd9d8`), PR #89, PR #83, `dd8c48ab`, `39e33eb0`, `97f379ee` and PR #54; VIctory-NVIDIA #3881 (Biskwit `4d3eae2`), #3523, #3476, #3514, #3840, #3858, #3754, #3711, #3478, #3780; elaboratecl/VIctory-AMD-4K `88b714c2` (BCPack decoder, adapted for Zen 2); DoubleGhosty/cool_fox PR #166.

Beta.13 adapts, each under GPL-3.0-or-later with local changes and tests recorded in [audit 017](reports/AUDIT_017_BETA13_SOURCE.md): ReTerryDavis/ReVIctory `81a5b56a` (presented FPS), `da9a8083` (aliasing barriers), `57aa7d10`, `5e22f833`, `59143e23`, `caaa1354`, `d6b7c52d`; trustno1-coder/VIctory-NVIDIA #2834, #3109, #3067, #3063, #2993, #2392 and the #2192/#2842 switch set via PastiiJay/klbf-lab `2ab64043` (also `c58e7cbb`); readmet3xt-lab/foxhound `97f379ee`, `cdacce26` and PR #54 `b90bb90c`; monte-alt/vesper v0.7.0 (ReBAR staging) and `23d3cc21` (BVH reclaim); eikkapine/victory-amd `2b88c2e8` (compiler guard, after DexNom/VIctory #45 and Marvisak/VIctory #3292) and #13 with DoubleGhosty/cool_fox #139 (upload pool).

Beta.12 adapts, each under GPL-3.0-or-later with local changes and tests recorded in [audit 016](reports/AUDIT_016_BETA12_SOURCE.md): DoubleGhosty/cool_fox `f7b7da39` as carried by Dathinel/victory-4gb PR #53 (`767d909`, `9830fef`) (pipelines of earlier runs at first use); nazesaria/VIctory `3b80921` as carried by PastiiJay/klbf-lab `7837a7d` (RDNA 4 meshlet culls); Marvisak/VIctory `9d598fff7` via PastiiJay/klbf-lab `de7b274` (heads' blend-shape map); PastiiJay/KLBF `d5bae849` (CCD placement, after LibsMQG/hle-d3d12-amd `31e5615`); readmet3xt-lab/foxhound `4349ab5` (plane pin, real room) and PR #36 by Dilim0n (`6c67166d`, through VIctory-NVIDIA #2812 and #2813); trustno1-coder/VIctory-NVIDIA PRs #2371 (Sil3ntGam3r), #2746 (nick0451), #2745 (gabrielecabrini), #2813, #2812 and #2814 (Nosheboo), #2656 (0x4e454f, shadow part), #2697 (vilaris), #2676 and #2678 (masteraapjes); crossducking/RAZDA4A-XEN `6dcc3202` and `d0bbec96` (safe diff sends, XMA fast path, listed-batch ranges); elaboratecl/VIctory-AMD-4K `cabb4a7f` and `ba23df8b` (lane core); BackseatDrivers-Unbound/VIctory-AMD-RT `9492b0dc` and `34cc30ff` (ray tracing builder calls, sizes, inputs, seam loads; itself after Kemerd/VIctory-NVIDIA-RT `685f4c08`); fixafail/VIctory-FixaFail-Fidelity `865614e2`, `03504aea`, `086d6407` and `edd54ebb` (gathers, compute LOD, cube arrays, sampler words, plane twin barrier). Patch texts with their headers are kept with the maintainer.

Before importing a component, record its repository, exact commit, original path, notices, applicable license and any local modifications. Review provenance of data tables and SDK assets separately; a source repository's license must not be treated as proof that unrelated proprietary files are redistributable.

Official technical sources consulted include [AMD GPUOpen](https://gpuopen.com/), [AMD FSR SDK](https://gpuopen.com/amd-fsr-sdk/), [Microsoft Direct3D 12](https://learn.microsoft.com/windows/win32/direct3d12/direct3d-12-graphics) and [Rust](https://doc.rust-lang.org/). No SDK integration is claimed by listing these sources.
