# VIctory Bogdy

[![Source checks](https://github.com/ByBogdy/victory-bogdy/actions/workflows/validate.yml/badge.svg)](https://github.com/ByBogdy/victory-bogdy/actions/workflows/validate.yml) · [Español](README.es.md) · [Community](https://discord.gg/Q2qbVBvW9c)

Experimental AMD-focused Windows x64 compatibility runtime, with attributed upstream source, traceable application builds and measured results.

## New AMD beta.6: textures, shaders and Discord

**[Experimental beta.6 download](https://github.com/ByBogdy/victory-bogdy/releases/tag/v0.2.0-beta.6)**. Preserve beta.4 as the preferred reference: beta.6 still needs gameplay comparison. The texture queue lowers isolated CPU costs (scan −9.45%, mixed updates −87.84%); **these are not measured gameplay FPS gains**. An array-LOD correction repairs a synthetic DXIL validation failure. [Audit 008](docs/reports/GAMEPLAY_AUDIT_008.md).

**Optional automatic Rich Presence:** playing with Discord desktop open requests JUGANDO EN PC - GTA 6 BY BOGDY and asset logo. All players share the configured application; no bot/account token or application setup is required. User privacy settings apply. Connection/protocol tests pass; actual title/profile/artwork verification remains pending gameplay. [Behavior and opt-out](docs/DISCORD_RICH_PRESENCE.md).

Application source: **99 selected Rust /12 launcher cases**, eleven explicit omissions, isolated Discord suite and separate native checks. Requested caption/icon and official AMD providers retained. **Prepare shaders with this new executable**, preserving older caches/betas. No 30-real-FPS, complete-texture or flicker/crash-free claim.

Beta.5 closed normally in a short session, with 28 variable-workload intervals 12.5–25.8 base FPS, median 19.45. The operator considers beta.4 steadier. Configured-table beta.4 gave 19.1–20.3 base FPS in twelve final intervals; this is not general stability or an isolated speedup either.

## Start here: EXE opens and closes?

**[Download the complete beta.6 ZIP](https://github.com/ByBogdy/victory-bogdy/releases/download/v0.2.0-beta.6/victory-bogdy-v0.2.0-beta.6-windows-x64-znver2.zip)** and extract everything into a new folder. Keep `victory-amd.exe`, `build-info.json`, the `.cmd` launchers and `scripts` together. Keep the original game EXE with its complete game installation. Start through `PLAY_AMD_FSR.cmd` and give it the **game folder**, not the EXE filename.

The standalone runtime prints help and exits with code 2 when opened without arguments; this was reproduced on the exact beta.4 binary. PowerShell 7, the external AMD SDK and your authorized external BCPack tables are required for the documented FSR/texture path. **[Follow the illustrated folder layout and five steps](docs/QUICK_START.en.md)** · [Guía en español](docs/QUICK_START.es.md).

## Beta.4 reference and earlier gameplay — 28 November 2026

**[Download v0.2.0-beta.4](https://github.com/ByBogdy/victory-bogdy/releases/tag/v0.2.0-beta.4)**. Download the complete ZIP and retain its build-info.json. All application releases remain experimental prereleases.

| Version | Operator observation | Measured limits |
| --- | --- | --- |
| beta.1 | Reported constant 15–16 FPS; its observed session closed normally | Eleven base-rate interval summaries 13.0–15.2, median 14.4; not a matched benchmark |
| beta.2 | Reported playable peaks near 20 FPS; incomplete textures | Eight explicitly selected pre-transition intervals 15.6–18.8, median 17.95; later drops and an access-violation crash |
| beta.3 | Reported peaks 21–22 FPS and the best visual/stability experience so far | First moving-scene capture: eleven base intervals 14.5–20.2, median 16.7; a second capture included lower rates and sparse-draw transitions. The session later showed texture flicker and crashed after about 12m50s |
| beta.4 | Operator reports substantially better performance around 20 FPS; normal 4m41s closure, textures load late | Nine non-sparse intervals 15.3–25.5, median 20.9, variable workload; missing BCPack-table configuration and time-budget backlog found. Complete textures/prolonged stability unverified |

**These are different sessions/workloads, not proof of an isolated speedup, sustained 20 FPS or general stability.** Beta.3 ended with 0xC0000005; the two later short beta.4 sessions closed normally. The longer-session fault is not proven fixed. Nearby texture flicker does not establish its cause.

The goal remains **30 actual rendered FPS with stable, complete HD imagery**. That goal has not been achieved. Deliberately omitted ray-tracing/indirect passes, missing host pipelines, incomplete textures and CPU/copy/descriptor costs remain.

## What beta.4 adds

A synthetic buffer-size/load shader that crashed the native AMD compiler now passes with every output verified on AMD hardware and WARP. The fix separates query handles and preserves their index chain through common-subexpression reuse, retaining the other optimizations. It adapts [Marvisak PR 2122](https://github.com/Marvisak/VIctory/pull/2122); this fork required additional index-chain protection. All nine native size/image cases and required **85 selected Rust / 12 launcher cases** passed, with nine explicit format omissions. These application-source counts are separate from main's older-runtime CI coverage.

The optimized application, binary privacy scan, exact-artifact SDK/inspection/no-execute binding and embedded original icon checks passed. Exact source: `a245251ca9823c50ac927db208227cd18181e339`; executable SHA-256: `5523750540c5f63da826407085163b51e958993eb2d536c060b605a4af885986`. Signed PR #10 merged as `2228176`; source tests do not establish repaired full-game flicker/crashes or higher FPS. Prepare shaders for this exact executable before a matched-scene comparison. [Instructions and limits](https://github.com/ByBogdy/victory-bogdy/blob/experiment/amd-preload/docs/releases/v0.2.0-beta.4.md).

Additional exact-artifact replay created host pipelines for **all 70 recipes whose earlier worker processes failed**, one isolated process per recipe, with zero refusals/crashes/timeouts. The prior exclusion file is hash-verified unchanged. This primes the driver's cache; it is not complete host-library preparation, proof that one fix accounts for every previous failure, or a visual/gameplay result. The separate bounded 512-used-pipeline preparation also passed; shader preparation cached 25,782 with 203 unsupported.

## Earlier beta.3 foundation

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

Beta.4 includes the exact requested caption **GRAND THEFT AUTO 6 - BY BOGDY** and an original embedded VI icon. Top-level caption and child-label regression checks passed; gameplay observation remains pending. Older beta.3 is unchanged and does not contain this branding.

## Current source, audits and development

Active experimental source is on [experiment/amd-preload](https://github.com/ByBogdy/victory-bogdy/tree/experiment/amd-preload). The default main branch can contain an older runtime snapshot; its timestamp is not the latest application's publication date. This README reports the latest published experiment without promoting all experimental runtime changes to main.

For current source builds:

```powershell
git clone --branch experiment/amd-preload https://github.com/ByBogdy/victory-bogdy.git
Set-Location -LiteralPath ./victory-bogdy
pwsh -NoProfile -File ./scripts/BUILD_AMD.ps1 -CpuTarget znver2
```

Install the pinned Rust 1.98.1 toolchain, Microsoft C++ Build Tools and Windows SDK first. The builder prints the exact artifact folder. Pass our compiled victory-amd.exe as `-Executable` and the authorized title directory as `-GameDirectory`; do not confuse the two executables. A generic CPU target is available for source builds.

[Current status](https://github.com/ByBogdy/victory-bogdy/blob/experiment/amd-preload/docs/PROJECT_STATUS.md) · [Verified tests](https://github.com/ByBogdy/victory-bogdy/blob/experiment/amd-preload/docs/TEST_RESULTS.md) · [Audit 005](https://github.com/ByBogdy/victory-bogdy/blob/experiment/amd-preload/docs/reports/GAMEPLAY_AUDIT_005.md) · [Build guide](https://github.com/ByBogdy/victory-bogdy/blob/experiment/amd-preload/docs/BUILD_GUIDE.md)

## Latest work / novedades

We are diagnosing the repeated AMD-module access violation, texture flicker and the measured descriptor/copy costs before another stability test. Upstream repositories are reviewed at experiment boundaries and periodically during active development; selected patches retain their licenses/credits and require local validation. No unattended continuous repository watcher is claimed.

**Español:** beta.4 publicada para probar la corrección reproducida del compilador y el nombre/icono. Los picos reportados de 21–22 FPS y la mejora visual pertenecen a beta.3, que después falló. Todavía no hay versión estable ni 30 FPS reales verificados. [Resumen completo en español](README.es.md).

## Credits and privacy

GPL-3.0-or-later. Original runtime and reused contributions retain their upstream authorship: [provenance](https://github.com/ByBogdy/victory-bogdy/blob/experiment/amd-preload/docs/PROVENANCE.md), [dependency notices](https://github.com/ByBogdy/victory-bogdy/blob/experiment/amd-preload/docs/THIRD_PARTY_NOTICES.md). No title assets, SDK DLLs, codec tables, caches, saves, raw dumps, machine identifiers or credentials are supplied. The runtime does not grant a game entitlement.

Independent community project, unaffiliated with Rockstar Games, Take-Two, Microsoft or AMD. **Community: https://discord.gg/Q2qbVBvW9c**.
