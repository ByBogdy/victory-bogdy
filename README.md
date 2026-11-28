# VIctory Bogdy

[![Source checks](https://github.com/ByBogdy/victory-bogdy/actions/workflows/validate.yml/badge.svg)](https://github.com/ByBogdy/victory-bogdy/actions/workflows/validate.yml) · [Español](README.es.md) · [Community](https://discord.gg/Q2qbVBvW9c)

Experimental AMD-focused Windows x64 compatibility runtime, with attributed upstream source, traceable application builds and measured results.

## Latest application and actual gameplay — 28 November 2026

**[Download v0.2.0-beta.3](https://github.com/ByBogdy/victory-bogdy/releases/tag/v0.2.0-beta.3)**. Download the complete ZIP and retain its build-info.json. All application releases remain experimental prereleases.

| Version | Operator observation | Measured limits |
| --- | --- | --- |
| beta.1 | Reported constant 15–16 FPS; its observed session closed normally | Eleven base-rate interval summaries 13.0–15.2, median 14.4; not a matched benchmark |
| beta.2 | Reported playable peaks near 20 FPS; incomplete textures | Eight explicitly selected pre-transition intervals 15.6–18.8, median 17.95; later drops and an access-violation crash |
| beta.3 | Reported peaks 21–22 FPS and the best visual/stability experience so far | First moving-scene capture: eleven base intervals 14.5–20.2, median 16.7; a second capture included lower rates and sparse-draw transitions. The session later showed texture flicker and crashed after about 12m50s |

**These are different sessions/workloads, not proof of an isolated speedup, sustained 20 FPS or general stability.** The latest crash is recorded as 0xC0000005. Its cause remains under investigation; nearby texture flicker does not establish causation. The next application will be evaluated as a candidate for stable 15–20 FPS, not labelled stable before testing.

The goal remains **30 actual rendered FPS with stable, complete HD imagery**. That goal has not been achieved. Deliberately omitted ray-tracing/indirect passes, missing host pipelines, incomplete textures and CPU/copy/descriptor costs remain.

## What beta.3 includes

- A reproduced shader IR scalar-code bounds panic corrected with a credited upstream regression; all eleven local IR tests passed.
- An explicit render-target reserve control: `--texture-target-reserve-mb` / `-TextureTargetReserveMB`, preserving defaults when omitted.
- Native AMD PC FSR integration and generation controls inherited from the earlier beta, direct-file logging and separate rendered/generation counters.
- Required validation: **82 selected Rust tests and 12 launcher cases**, nine explicit format omissions. Build, binary privacy scan, exact-artifact provider probe, inspection, no-execute binding and signed-source CI passed.
- Local preparation for this test: **25,782 shaders cached / 203 unsupported**, and a bounded **512 used pipelines** prepared with zero refusals/crashes. This is not a full PSO/library completion claim.

Beta.3 executable source: `f2b591de777dd4de1ba188c152656eeeaa8ecdda`.
Executable SHA-256: `3d6597c6806384868e6f423afaef8ca10e255b21cb2b70ed8e85cb6fa90d18ba`.
The release manifest and asset digests identify the actual application; documentation commits do not replace its binary.

Generation was **OFF** throughout both beta.3 diagnostic captures. Earlier beta.1 logs recorded native FSR/generation activity, but independent generated display throughput is unmeasured. Generated frames never count toward the 30-real-FPS goal.

## Try it and keep progress

Extract the complete ZIP. Use PowerShell 7, compatible D3D12 hardware and your authorized local title installation with the required external codec tables. Install the pinned signed AMD SDK with `scripts/INSTALL_AMD_FSR.ps1` if needed, then use `PLAY_AMD_FSR.cmd`. It starts generation OFF. Prepare with the final executable path after translator changes; exclude first-use compilation from FPS comparisons.

All current beta launchers share persistent title data separately from shader caches. A real save write and a private copy of committed save files were verified during beta.3 gameplay; loading that exact progress after this crash is still pending. The title's checkpoints control when progress is saved. Keep saves/private backups out of source history; do not delete the data folder when refreshing caches.

The next build is also being prepared to use the exact requested caption **GRAND THEFT AUTO 6 - BY BOGDY** and an original VI/Bogdy icon. The already published beta.3 does not include that branding change.

## Current source, audits and development

Active experimental source is on [experiment/amd-preload](https://github.com/ByBogdy/victory-bogdy/tree/experiment/amd-preload). The default main branch can contain an older runtime snapshot; its timestamp is not the latest application's publication date. This README reports the latest published experiment without promoting all experimental runtime changes to main.

For current source builds:

```powershell
git clone --branch experiment/amd-preload https://github.com/ByBogdy/victory-bogdy.git
Set-Location -LiteralPath ./victory-bogdy
pwsh -NoProfile -File ./scripts/BUILD_AMD.ps1 -CpuTarget znver2
```

Install the pinned Rust 1.98.1 toolchain, Microsoft C++ Build Tools and Windows SDK first. The builder prints the exact artifact folder. Pass our compiled victory-amd.exe as `-Executable` and the authorized title directory as `-GameDirectory`; do not confuse the two executables. A generic CPU target is available for source builds.

[Current status](https://github.com/ByBogdy/victory-bogdy/blob/experiment/amd-preload/docs/PROJECT_STATUS.md) · [Verified tests](https://github.com/ByBogdy/victory-bogdy/blob/experiment/amd-preload/docs/TEST_RESULTS.md) · [Audit 003](https://github.com/ByBogdy/victory-bogdy/blob/experiment/amd-preload/docs/reports/GAMEPLAY_AUDIT_003.md) · [Audit 004](https://github.com/ByBogdy/victory-bogdy/blob/experiment/amd-preload/docs/reports/GAMEPLAY_AUDIT_004.md) · [Build guide](https://github.com/ByBogdy/victory-bogdy/blob/experiment/amd-preload/docs/BUILD_GUIDE.md)

## Latest work / novedades

We are diagnosing the repeated AMD-module access violation, texture flicker and the measured descriptor/copy costs before another stability test. Upstream repositories are reviewed at experiment boundaries and periodically during active development; selected patches retain their licenses/credits and require local validation. No unattended continuous repository watcher is claimed.

**Español:** beta.3 publicada, picos reportados de 21–22 FPS y mejora visual observada por el usuario; captura de escenas variables con mediana de intervalos de 16,7 FPS. Después hubo parpadeos y crash. Seguimos preparando una candidata de 15–20 FPS estables; todavía no hay versión estable ni 30 FPS reales verificados. [Resumen completo en español](README.es.md).

## Credits and privacy

GPL-3.0-or-later. Original runtime and reused contributions retain their upstream authorship: [provenance](https://github.com/ByBogdy/victory-bogdy/blob/experiment/amd-preload/docs/PROVENANCE.md), [dependency notices](https://github.com/ByBogdy/victory-bogdy/blob/experiment/amd-preload/docs/THIRD_PARTY_NOTICES.md). No title assets, SDK DLLs, codec tables, caches, saves, raw dumps, machine identifiers or credentials are supplied. The runtime does not grant a game entitlement.

Independent community project, unaffiliated with Rockstar Games, Take-Two, Microsoft or AMD. **Community: https://discord.gg/Q2qbVBvW9c**.
