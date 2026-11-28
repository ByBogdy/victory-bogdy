# Project status

## Published AMD FSR beta — 2026-11-28

The experimental application is published as [v0.2.0-beta.1](https://github.com/ByBogdy/victory-bogdy/releases/tag/v0.2.0-beta.1), exact clean source `1cf15caa4c8e738b94e16c0395d5334eb1d84196`, executable SHA-256 `c73c6bd9795c6bfa85e507692d6444ebd6dc317ffb821da771b0cf0f82825f64`. Required validation passed: 71 selected Rust cases, seven synthetic launcher cases, nine explicit omissions. The optimized build, binary privacy scan and release inventory passed; the previous alpha remains available.

The exact optimized `fsr-check` passed on Radeon: PC upscaler 4.1.2, analytical generator 3.1.6 and swapchain 3.1.7. Hash-verified inspection passed. Binding with Series S/portable/FSR quality/generation requested also exited 0 with zero unresolved title/DLL imports, without executing title code. These checks establish provider initialization and binding, not interpolation correctness or gameplay performance.

Signed PR #3 merged into `experiment/amd-preload` at `cc59daae94dffca258442dfb8c26e4d257a600f9`. Post-merge [CI run 46101648680](https://github.com/ByBogdy/victory-bogdy/actions/runs/46101648680) passed validation and the separate Spanish/English notification requests. Protected branches remain protected; signed API commits and reviewed PRs were used.

Expanded preparation against the same final executable/profile found 34 supported carriers and eight oversized exclusions. Shader preparation completed with 25,782 cached containers and 203 unsupported; 83,585 previously recorded full PSOs were discovered and their preparation is in progress. Do not describe the whole catalog as warmed before completion. A stale local diagnostic consuming excessive memory was stopped before the successful optimized build; earlier FPS observations therefore need a fresh matched comparison. No global Windows or driver settings changed.

Next: record the bounded actual-startup outcome, finish or explicitly checkpoint the resumable pipeline preparation, and compare the same gameplay scene with native FSR generation off/on. UI scene navigation remains unavailable in this session. No new gameplay FPS gain, generated-frame count or visual correctness is established.

## Current AMD FSR development checkpoint — 2026-11-28

The previously pending texture diagnosis is now published through signed commit a400f86 and merged PR #2, merge commit 1ad8ffb. Both PR CI validation jobs passed. The merged-branch CI/paired-notification result must be checked separately.

The operator's subsequent no-wait runs still stalled (final transition intervals 1.4 and 1.2 FPS), although measured texture-memory lock waits fell to zero. New work adds optional portable submission/copy/texture settings, a signed AMD PC upscaler, optional analytical FSR 3 generation independent of DLSS, and an official pinned SDK installer. See [AMD FSR experiment](AMD_FSR_EXPERIMENT.md).

Development checks so far: two PC API layout/bounds tests and two CLI-contract tests passed; seven synthetic launcher cases passed. Real Radeon debug probes created FSR 4.1.2 at 1280x720 to 1920x1080 and loaded the frame-generation DLLs; the second selected analytical generator 3.1.6 and swapchain 3.1.7, exit 0. Required pinned-toolchain validation passed: 71 selected Rust cases, nine explicit external/benchmark omissions, seven synthetic launcher cases, privacy/parser/fmt/check/clippy, no failures. The optimized artifact remains a separate pending check. No new gameplay FPS or interpolation correctness is established. No new releasable binary yet at this checkpoint.

Next: finish analytical-provider probe and required validation, save focused source checkpoints, build/inspect a clean exact-commit application, and publish a traceable experimental package after signed PR/CI. Preserve the alpha, existing beta and privacy boundaries. No global tuning or driver changes.

## Latest diagnosis — 2026-11-28

The operator has now tested clean beta 610da42: menus about 30 FPS, game about 3–4 FPS. The latest private log corroborates 2.7–3.2 FPS in its final world-workload summaries and ends with host GPU device removal (0x887A0006). Texture-refresh aggregates show substantial title-memory waits. This supersedes older pending-title-test notes.

The AMD profile omits NVIDIA's nonblocking texture-refresh setting and 16 ms/no-catch-up staging configuration. Added optional `-TextureNoWait` to isolate the first setting, artifact-verified private launch metadata and five passing synthetic launcher cases. No new application binary or measured speedup. See [audit 002](reports/STARTUP_AUDIT_002.md).

The operator's NVIDIA 15 FPS used Series X and requested DLL/FG options. Exact binary, equivalent scene/output, provider activation and rendered-versus-generated FPS are unknown. This is not a matched baseline.

Next: compare the same beta/Series S/cache/scene with only TextureNoWait enabled, checking waits, FPS, textures and stability. Budget/submission changes, wider preparation, PSO replay and prerelease completion remain pending.


## Current experimental checkpoint — 2026-11-28 (supersedes older sections)

Branch: `experiment/amd-preload`, based on main `d4e7f09`. Runtime version 0.2.0. Coherent portable core, shader preparation and full-state graphics PSO recording/replay are integrated from the pinned NVIDIA reference at `64d4931b3dd90305134512b805fc98f04119fb6e`; preserve all upstream attribution. Bogdy retains external BCPack tables, inactive entitlement responses and canonical output safeguards. The frontend excludes the proprietary downloader and MFG unlocker. DLSS and frame generation are disabled.

Optimized application build and binary path scan passed. Selected validation: 54 tests passed, nine explicitly ignored external/reference/benchmark cases; runtime compilation, formatting, policy-library clippy and publication checks passed. Filtered imported tests are not claimed run; upstream warnings remain visible.

Actual first Radeon preparation completed: **25,701 shaders cached, 203 unsupported, 380 seconds; zero known full PSOs**. The 203 comprise 198 containers without a supported stage and five descriptor-read-as-data cases. Exit 0 means the preparation completed, not that every shader translated. No gameplay improvement is established. The previously tested alpha remains unchanged.

Automatic preparation now discovers supported carriers recursively, excludes links and files over 2 GiB, and keeps inventories/cache/logs private. Diagnostic: 33 eligible files, eight oversized files excluded. `PLAY_AMD.ps1` prepares before a beta run; `-SkipPreparation` skips the offline pass, while pipeline recording remains active. Beta helper defaults to Series S; use `-Console series-x` to retain the older console setting for comparison. Neither observed output resolution nor gameplay FPS is verified.

Next: build the clean checkpoint, inspect it, run the expanded automatic scan, then perform a monitored title test. A first title run must record full PSO recipes; run preparation again afterward to replay them. Use the same executable path for preparation and play because driver warmup is path-sensitive. Publish a traceable prerelease only after exact-commit CI passes. Update actual test counts, reports, paired public updates and these existing continuity documents. No caches, raw logs, game assets or credentials may be published.

The inspected GDKX folder is a signed Microsoft installer bundle; no SDK component was installed, imported or redistributed. No global system tuning was applied. FSR, frame generation and 30 real FPS in gameplay remain unverified. The following sections retain earlier alpha history.

Project: VIctory Bogdy. Stage: experimental runtime build, loader checks and first prerelease preparation.

Source repository: https://github.com/ByBogdy/victory-bogdy

Local source checks passed: five Rust tests, rustfmt, clippy and publication hygiene. A repository-local post-commit hook now reruns the checks and pushes successful commits; no Windows startup task or global publisher was installed. GitHub Actions independently validates pushes. The Discord webhook is held as an encrypted GitHub Actions secret, not in the source.

Implemented: frame-time summary, dynamic-resolution controller, comparable-benchmark promotion gate, local source validation, CI and guarded source publishing.

Integrated experimentally: attributed DexNom runtime and D3D12 backend source, original frame-statistics CLI integration, external codec-table loading and inactive-entitlement responses. A Windows executable has compiled and passed help, inspection and binding smoke tests.

Title execution now reaches menus/loading. About 30 FPS there is followed by severe stalls during loading. Sustained gameplay, FSR, frame generation, reliable per-frame capture, full graphics PSO warmup and 30 real FPS in gameplay remain unverified. See reports/STARTUP_AUDIT_001.md.

The pinned DexNom source is included under runtime/ with provenance and preserved notices. Other references remain review sources. No prior installation or precompiled runtime is used. Texts for 85 registry dependency licenses are recorded. Undistributed codec tables remain an external dependency.

The private workspace contains system audit evidence, settings exports and three bounded CPU/RAM/SSD baseline trials. These results do not establish gameplay FPS. No global operating-system tuning has been applied.

## Continuation checkpoint — 2026-11-28

Repository publication and the post-commit automatic push were verified. Independent CI and both bilingual Discord notification requests passed in run 46088958891. The public community invite is https://discord.gg/Q2qbVBvW9c.

Installation and update guides are available in English and Spanish. Architecture, provenance, asset/license policies, contribution/issue templates and the changelog describe the actual early-stage implementation. `AGENTS.md` requires updating GitHub and the test record after meaningful experiments and publishing actual application builds as traceable Releases.

The tested alpha package is published as v0.1.0-alpha.1. Its source is bd71936; compiler path scanning and independent CI passed. Two startup attempts were observed; the detailed loading test was closed manually with process exit 0 after severe stalls. The report preserves the pipeline and memory evidence without raw logs.

Next concrete action: adapt the NVIDIA reference's shader preparation, known-PSO recording/replay and portable memory/descriptor paths into an AMD experimental version, preserving the tested alpha. Compare under equivalent conditions; do not confuse frame generation with higher base FPS or assert that 15 FPS from an older user-reported build is a reproduced benchmark.
