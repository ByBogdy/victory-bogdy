# VIctory Bogdy

[![Source checks](https://github.com/ByBogdy/victory-bogdy/actions/workflows/validate.yml/badge.svg)](https://github.com/ByBogdy/victory-bogdy/actions/workflows/validate.yml) · [Español](README.es.md) · [Community Discord](https://discord.gg/Q2qbVBvW9c)

**An AMD-focused, experimental Windows x64 build of the open-source VIctory console runtime (GPL-3.0-or-later)**, with credited upstream work, traceable releases and published measurements. It ships no game files: you need your own authorized installation.

> Independent community project, not affiliated with Rockstar Games, Take-Two, Microsoft or AMD. Every release is an experimental prerelease.

## Download

| | |
| --- | --- |
| **Latest: [v0.2.0-beta.8.1](https://github.com/ByBogdy/victory-bogdy/releases/tag/v0.2.0-beta.8.1)** | [Complete ZIP (Windows x64, znver2)](https://github.com/ByBogdy/victory-bogdy/releases/download/v0.2.0-beta.8.1/victory-bogdy-v0.2.0-beta.8.1-windows-x64-znver2.zip) · source `55a367e` · EXE SHA-256 `b127f504…3aca` · ZIP SHA-256 `23ada9d8…40a7` |
| Previous | [beta.7](https://github.com/ByBogdy/victory-bogdy/releases/tag/v0.2.0-beta.7) · [beta.6](https://github.com/ByBogdy/victory-bogdy/releases/tag/v0.2.0-beta.6) · [beta.5](https://github.com/ByBogdy/victory-bogdy/releases/tag/v0.2.0-beta.5) · [beta.4](https://github.com/ByBogdy/victory-bogdy/releases/tag/v0.2.0-beta.4) · [all releases](https://github.com/ByBogdy/victory-bogdy/releases) |

**Download only from this repository's releases page.** There is no official installer that includes the game and no official third-party launcher. Look-alike GitHub organizations, videos and sites offering "complete" packages have circulated; treat them as unsafe.

## What's new in beta.8.1

- **Forest flicker fixed:** buffer views the game places off 16-byte boundaries keep a working copy instead of being blanked (adapted from crossducking/RAZDA4A-XEN). In play, 0 blanked views in a whole session; beta.7 made about 600 per frame where the forest flickered.
- **Official 1440p:** `PLAY_AMD_1440P.cmd` draws the scene at 1920×1080 and shows it at 2560×1440 with the game's own temporal pass, the best-looking mode so far on a 1440p screen.
- **AMD settings menu (F1):** picture mode, AMD FSR quality, frame generation, texture filtering, FPS line, stats panel, fullscreen, mouse capture, keyboard and Discord presence. Choices are saved; **Save and restart** reopens the game with them (save in the game first).
- **Optional 16x texture filtering** where the game already filters anisotropically (it uses 2x–8x): sharper ground at a distance, GPU cost only. Off by default.
- **CPU:** 32-byte compares when refreshing title memory, fewer locks and waits on the submitting path, and a whole-program optimized (LTO) build. Leaves alpha-tested foliage clear while its texture loads.

**Observed (one session, 6-core Zen 2 + RX 9060 XT, 1080p→1440p, 16x):** no forest flicker; F1 save-and-restart works; about 16 base FPS at 3,000–5,000 draws per frame, 11–13 in the heaviest places. The limit is still one CPU thread. Details: [release notes](https://github.com/ByBogdy/victory-bogdy/releases/tag/v0.2.0-beta.8.1) · [audit 012](https://github.com/ByBogdy/victory-bogdy/blob/experiment/amd-preload/docs/reports/AUDIT_012_BETA8_SOURCE.md).

## Requirements

- Windows 10/11 x64, a D3D12 GPU with Shader Model 6.6+ (developed on AMD Radeon RDNA4), PowerShell 7.
- Your own authorized game installation, kept in its own folder.
- The official AMD FidelityFX SDK v2.4.0 DLLs, installed and verified by `scripts/INSTALL_AMD_FSR.ps1`.
- Your authorized external BCPack texture tables, pointed to by `VICTORY_BCPACK_TABLES` (not included or redistributed).

## Quick start

1. Extract the complete ZIP into a **new, empty folder**; keep the EXE, `build-info.json`, the `.cmd` launchers and `scripts` together.
2. Run `scripts/INSTALL_AMD_FSR.ps1` once if the AMD SDK is missing.
3. Set `VICTORY_BCPACK_TABLES` to your tables file.
4. Start `PLAY_AMD_1440P.cmd` (best picture on a 1440p screen) or `PLAY_AMD_FSR.cmd` (Series S + AMD FSR) and give it the **game folder** (not the game EXE). The first start prepares shaders and pipelines for this executable; let it finish.
5. In the game, **F1** opens the AMD settings menu; F1 or Esc closes it.
6. Opening `victory-amd.exe` directly only prints help and exits.

Illustrated folder layout and troubleshooting: **[Quick start guide](docs/QUICK_START.en.md)**.

## Measured history

Results from the maintainer's sessions on one PC. Scenes differ between versions, so these are observations, not controlled benchmarks; base FPS excludes generated frames.

| Version | Observation | Base FPS (in-world) |
| --- | --- | --- |
| beta.1 | First playable; normal close | 13–15 |
| beta.2 | Peaks near 20; incomplete textures; crash | 15.6–18.8 |
| beta.3 | Best visuals at the time; flicker; crash after ~13 min | 14.5–20.2 |
| beta.4 | Steadier, around 20; late textures | 15.3–25.5 (median 20.9) |
| beta.5 | Short normal session; variable scenes | 12.5–25.8 (median 19.45) |
| beta.6 | Steadiest so far; Discord presence acknowledged | 17.7–19.4 |
| beta.7 | Much better, non-glitching textures | 19.1–20.1 typical, 14–18 heavy |
| **beta.8.1** | **Forest flicker gone; 1440p; F1 menu** | about 16 at 3,000–5,000 draws, 11–13 heavy (1080p→1440p) |

## Known limitations

Not yet achieved: 30 real FPS, complete HD textures, flicker-free image in every scene, long sessions, verified save/reload. The limit on a 6-core CPU is one submitting thread (about 40–57 ms per frame preparing) while the GPU waits; that is the focus of beta.9. Ray-tracing passes are skipped (no structure builder). Nothing here lowers quality to gain FPS: presets that cut LOD, shadows or resolution are rejected.

## Discord Rich Presence

With Discord desktop open, a running game can show **JUGANDO EN PC - GTA 6 BY BOGDY** with the project logo. No account, bot token or setup is needed, and your Discord privacy settings apply. Turn it off in the F1 menu, with `-NoDiscordPresence` on the `PLAY_AMD.ps1` line or `VICTORY_DISCORD_PRESENCE=0`. [Details](https://github.com/ByBogdy/victory-bogdy/blob/experiment/amd-preload/docs/DISCORD_RICH_PRESENCE.md).

## Build from source

Active development is on [`experiment/amd-preload`](https://github.com/ByBogdy/victory-bogdy/tree/experiment/amd-preload); `main` holds this README and an older runtime snapshot.

```powershell
git clone --branch experiment/amd-preload https://github.com/ByBogdy/victory-bogdy.git
Set-Location -LiteralPath ./victory-bogdy
pwsh -NoProfile -File ./scripts/BUILD_AMD.ps1 -CpuTarget znver2   # or -CpuTarget generic
```

Requires the pinned Rust 1.98.1 toolchain, Microsoft C++ Build Tools and the Windows SDK. [Build guide](https://github.com/ByBogdy/victory-bogdy/blob/experiment/amd-preload/docs/BUILD_GUIDE.md).

## Documentation

[Project status](https://github.com/ByBogdy/victory-bogdy/blob/experiment/amd-preload/docs/PROJECT_STATUS.md) · [Verified tests](https://github.com/ByBogdy/victory-bogdy/blob/experiment/amd-preload/docs/TEST_RESULTS.md) · [Changelog](https://github.com/ByBogdy/victory-bogdy/blob/experiment/amd-preload/CHANGELOG.md) · [Audits](https://github.com/ByBogdy/victory-bogdy/tree/experiment/amd-preload/docs/reports) · [Provenance](https://github.com/ByBogdy/victory-bogdy/blob/experiment/amd-preload/docs/PROVENANCE.md)

## Credits, licence and privacy

GPL-3.0-or-later. The original runtime and every reused contribution keep their upstream authorship and licences: [provenance](https://github.com/ByBogdy/victory-bogdy/blob/experiment/amd-preload/docs/PROVENANCE.md) · [third-party notices](https://github.com/ByBogdy/victory-bogdy/blob/experiment/amd-preload/docs/THIRD_PARTY_NOTICES.md). Releases contain no game assets, SDK DLLs, codec tables, caches, saves, private logs, machine identifiers or credentials. The runtime does not grant or assert a game licence.

Community: **https://discord.gg/Q2qbVBvW9c**
