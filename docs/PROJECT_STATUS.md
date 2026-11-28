# Project status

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
