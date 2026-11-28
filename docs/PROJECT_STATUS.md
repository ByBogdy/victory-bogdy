# Project status

## Current beta.4 gameplay and beginner instructions — 2026-11-28

The operator reports substantially better performance around 20 FPS and delayed texture loading. The exact a245251 application closed normally after about 4m41s. Audit 006 records nine non-sparse intervals 15.3–25.5 FPS/median 20.9, variable drawing workload, two excluded two-draw transitions, texture time-limit/backlog evidence and a distinct missing external BCPack-table configuration. An existing private table file passed four explicit decoder/table-consistency cases after the unconfigured parser case failed; no table is redistributed. Gameplay with that configuration, complete textures, sustained 30 FPS, a controlled speedup and prolonged stability remain unverified.

Standalone no-argument execution reproduces help/exit code 2, consistent with testers reporting that the EXE opens and closes. English/Spanish quick-start guides show the full ZIP layout, separate original game directory, PowerShell 7/AMD SDK/table-file setup and the exact folder to enter. Release-page guidance is already updated without altering assets/hashes. A visible no-argument guide in a future binary is pending; no such change is claimed in beta.4. [Audit 006](reports/GAMEPLAY_AUDIT_006.md), [Spanish setup](QUICK_START.es.md), [English setup](QUICK_START.en.md).

Prior main PR #11 postmerge run 46174310122 completed successful validate and separate 0016 Spanish/English notification requests. This update remains documentation only; the experimental runtime is not promoted to main. Official Discord documentation confirms optional local Rich Presence is feasible; the maintainer's future rule awaits a public application ID and implementation, and current binaries have no presence integration.

## Beta.4 application landing update — 2026-11-28

Main documentation points to the compiled experimental beta.4 from exact clean source `a245251ca9823c50ac927db208227cd18181e339`, SHA-256 `5523750540c5f63da826407085163b51e958993eb2d536c060b605a4af885986`. PR #10 merged into the experimental branch as `2228176`. Both proposal checks passed; actual optimized build/probes/embedded-icon verification and bounded preparation completed. Nine native size/image cases passed on AMD and WARP; application-source validation passed 85 selected Rust/twelve launcher cases, nine omissions. These counts are not main's older-runtime test coverage. Main's runtime remains unchanged.

Beta.4's FPS, full-game stability, flicker and Continue/reload are unverified. Beta.3 retains the operator's best visual/21–22-peak report and later crash. [Experimental current records](https://github.com/ByBogdy/victory-bogdy/blob/experiment/amd-preload/docs/PROJECT_STATUS.md) and [actual release](https://github.com/ByBogdy/victory-bogdy/releases/tag/v0.2.0-beta.4) hold the separate source/application evidence. New application caption/icon are checked in source/native fixtures and the binary resource; visual gameplay observation is pending.

## Current published experiment — 2026-11-28

The latest application is v0.2.0-beta.3, exact source f2b591de777dd4de1ba188c152656eeeaa8ecdda on experiment/amd-preload. Main's runtime snapshot is older. Updated English/Spanish READMEs report all beta observations and preserve the distinction. Beta.3 had operator-reported peaks21–22 FPS/best visual experience, changing-workload interval measurements and a later access-violation crash after about12m50s; no stable release or sustained20 FPS claim. Current technical continuation remains in the experimental branch's PROJECT_STATUS/TEST_RESULTS; the records below describe the earlier main snapshot.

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
