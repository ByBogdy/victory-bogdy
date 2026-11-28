# Changelog

## Easy startup and beta.4 gameplay audit — 2026-11-28

- Added English/Spanish beginner guides with separate runtime/game folder layouts, full ZIP download, PowerShell/SDK/external BCPack configuration and common error messages.
- Reproduced the no-argument EXE help/exit-2 behavior; published release-page instructions without changing historical binary assets.
- Recorded beta.4's operator around20-FPS report, normal 4m41s closure, variable-workload capture and delayed/missing-texture findings in audit 006. No complete-rendering or prolonged-stability claim.

## Beta.4 landing documentation — 2026-11-28

- Point the English/Spanish landing pages to beta.4's exact compiled source/hash and verified compiler reproduction, visible identity and preparation results.
- Preserve beta.3's separate gameplay/crash evidence and all unverified stability/FPS limits. No experimental runtime promotion to main.

## Current experimental README update — 2026-11-28

- Updated English/Spanish landing documentation with beta.1/2/3 releases, actual FPS observations, texture/stability limits and beta.3's later crash.
- Added save-write/preparation evidence, current experimental source links and paired public update0014. Main's runtime is unchanged; no new stable build or measured speedup.

## Unreleased — 2026-11-28

### Implemented

- Independent VIctory Bogdy source repository and GPL-3.0-or-later license.
- Dependency-free frame-time statistics, CPU-aware resolution policy and comparable-benchmark promotion logic.
- Five passing unit tests, format and lint checks.
- Source/privacy checks and PowerShell parsing before publication.
- Repository-local automatic publication after successful validation; independent GitHub Actions checks.
- Separate Spanish and English Discord notifications with mentions disabled and the webhook stored as an Actions secret.
- English/Spanish installation and update instructions, architecture, provenance, legal/asset policies, contribution templates and continuation rules.
- Public project Discord: <https://discord.gg/Q2qbVBvW9c>.

### Verified limits and resolved setup issues

- GitHub initially rejected workflow upload without `workflow` scope; authorization was corrected and the source push then succeeded.
- Independent validation and both Discord notification requests completed successfully in run `46088958891`.
- No playable runtime, FSR, Frame Generation or gameplay FPS result is claimed.

### Next

- Review and select a reference runtime, preserve its provenance and prepare the first reproducible runtime build and controlled launch test.

## Experimental runtime integration — 2026-11-28

- Imported attributed DexNom source at the pinned commit into a separate runtime workspace.
- Added the actual victory-amd Windows binary target and original frame-statistics command integration.
- Built the first optimized Zen 2 application; help, authorized image inspection and mapping/import binding returned success with zero missing imports. Title code was not executed.
- Removed embedded BCPack table data and automatic active-entitlement assertions. Added explicit external-data test annotations.
- Selected checks: original policy tests, 22 synthetic format tests, inactive-entitlement regression and command integration passed. Eight format tests remain explicitly omitted.
- Added traceable build/release scripts, private launcher logging and notices for 85 dependencies.
- Found an embedded developer workspace path in an unpublished draft binary; removed the production compile-time path and added binary path scanning and private symbol-path handling.
- Source-directory markers continue to protect game-derived output paths.
- Corrected a publication-guard false positive: reviewed Markdown notes under docs/releases are allowed; root binary-release folders and binary extensions remain blocked from source Git history.
- Actual gameplay, FSR/FG and FPS remain unverified. First distribution is an experimental prerelease.

## First actual startup audit

- Published v0.1.0-alpha.1 and preserved its clean source/build identity.
- Recorded menus/loading near 30 FPS followed by severe multi-second stalls, pipeline backlog and texture/memory pressure. Sustained gameplay was not verified.
- Added a sanitized report, explicit operator-observation limits and independent process-counter aggregates. No raw logs or personal paths are uploaded.
- Documented where release users and source builders specify the build directory, runtime executable and game directory.
- Prioritized NVIDIA-reference shader/PSO preparation and portable resource management for the next AMD experiment.
