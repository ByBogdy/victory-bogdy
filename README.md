# VIctory Bogdy

[![Source checks](https://github.com/ByBogdy/victory-bogdy/actions/workflows/validate.yml/badge.svg)](https://github.com/ByBogdy/victory-bogdy/actions/workflows/validate.yml) · [Español](README.es.md) · [Community Discord](https://discord.gg/Q2qbVBvW9c)

**An AMD-focused, experimental Windows x64 build of the open-source VIctory console runtime (GPL-3.0-or-later)**, with credited upstream work, traceable releases and published measurements. It ships no game files: you need your own authorized installation.

> Independent community project, not affiliated with Rockstar Games, Take-Two, Microsoft or AMD. Every release is an experimental prerelease.

## Download

| | |
| --- | --- |
| **Latest: [v0.2.0-beta.14](https://github.com/ByBogdy/victory-bogdy/releases/tag/v0.2.0-beta.14)** | [Complete ZIP (Windows x64, znver2)](https://github.com/ByBogdy/victory-bogdy/releases/download/v0.2.0-beta.14/victory-bogdy-v0.2.0-beta.14-windows-x64-znver2.zip) · source `c4dbea2` · EXE SHA-256 `95da4b80…a2e2` · ZIP SHA-256 `56f9a3d3…e8ee` |
| Previous | [beta.13](https://github.com/ByBogdy/victory-bogdy/releases/tag/v0.2.0-beta.13) · [beta.12](https://github.com/ByBogdy/victory-bogdy/releases/tag/v0.2.0-beta.12) · [beta.11](https://github.com/ByBogdy/victory-bogdy/releases/tag/v0.2.0-beta.11) · [beta.10](https://github.com/ByBogdy/victory-bogdy/releases/tag/v0.2.0-beta.10) · [beta.9](https://github.com/ByBogdy/victory-bogdy/releases/tag/v0.2.0-beta.9) · [beta.8.1](https://github.com/ByBogdy/victory-bogdy/releases/tag/v0.2.0-beta.8.1) · [beta.7](https://github.com/ByBogdy/victory-bogdy/releases/tag/v0.2.0-beta.7) · [beta.6](https://github.com/ByBogdy/victory-bogdy/releases/tag/v0.2.0-beta.6) · [beta.5](https://github.com/ByBogdy/victory-bogdy/releases/tag/v0.2.0-beta.5) · [beta.4](https://github.com/ByBogdy/victory-bogdy/releases/tag/v0.2.0-beta.4) · [all releases](https://github.com/ByBogdy/victory-bogdy/releases) |

**Download only from this repository's releases page.** There is no official installer that includes the game and no official third-party launcher. Look-alike GitHub organizations, videos and sites offering "complete" packages have circulated; treat them as unsafe.

## Launcher (recommended)

The **[VIctory Bogdy Launcher 0.1.3](https://github.com/ByBogdy/victory-bogdy/releases/tag/launcher-v0.1.3)** (release tag `launcher-v…`; older launchers offer the update when opened) installs any release or beta from this page, checks each download's SHA-256 against GitHub's digest and the executable against its build manifest, keeps the F1 menu's settings, asks for your game folder and tables once and starts the game with one button. Its settings include the **1440p (1080p scene) + AMD FSR (+FG)** picture and an optional **Ray tracing (experimental)** switch. It ships no game files. [Guide](https://github.com/ByBogdy/victory-bogdy/blob/experiment/amd-preload/docs/LAUNCHER.md).

## Test PC

Every measurement on this page comes from the maintainer's PC: **AMD Ryzen 5 3600X** (6 cores / 12 threads, Zen 2), **64 GB DDR4** (4×16 GB at 2666 MHz), **AMD Radeon RX 9060 XT 16 GB** (Adrenalin 26.11.2), SATA SSD, **2560×1440 240 Hz** OLED monitor, Windows 11, PowerShell 7. Other hardware is untested; faster CPUs (especially X3D parts) are reported to run this kind of runtime much faster.

## What's new in beta.14

- **More real FPS:** the thread that limits FPS on a 6-core CPU now hands each prepared submission to a thread of its own and starts the next one meanwhile (foxhound / VIctory-NVIDIA), with state preludes recorded on another thread, lighter memory guarding and posted texture-queue notes.
- **Textures:** BCPack decoding up to about twice as fast with the same result, safe on Zen 2 (elaboratecl); texture flips pinned to what was uploaded; the terrain's page table made in time.
- **Ray tracing (optional):** better too, with textures in time.
- If it runs worse on your PC, `-Experiment b14-cpu-off` returns to beta.13's CPU path (please report it).

**Observed (test PC, Series S + AMD FSR quality + frame generation x2, real FPS, release EXE):** 19.2 at 2,000–3,000 draws and 19.6 at 3,000–4,000 (beta.13: 17.3 / 17.4), median 18.8 (16.5), submitting thread 34.5 ms (36.9), cutscenes about 25–26, 0 errors; with `rt-lite` 19.0 / 15.9, cutscenes about 22. Details: [release notes](https://github.com/ByBogdy/victory-bogdy/releases/tag/v0.2.0-beta.14) · [audit 018](https://github.com/ByBogdy/victory-bogdy/blob/experiment/amd-preload/docs/reports/AUDIT_018_BETA14_SOURCE.md).

## Beta.13 (previous)

- **FPS line with frame generation:** shows the shown and the real FPS, e.g. `FPS 35.6 (REAL 17.8 - GENERACION X2)`. More than x2 is not possible with AMD's current SDK; nothing is faked.
- **Fixes and stability:** the bugs of a review of beta.12 (barriers, ray tracing sizes, frame pacing after a failed Present, a handle leak, overflow checks), and live pipeline compiles survive AMD driver compiler crashes instead of closing the game.
- **Ray tracing (optional):** textures get the card's memory before ray tracing structures, and unused ones are given back: about 16 real FPS at medium load with `rt-lite` (beta.12: 13) and textures in time.
- Exact CPU cuts, many opt-in comparison sets, and launcher 0.1.3. Tip: use AMD FSR **quality**; balanced or performance can make vegetation and fine detail flicker.

**Observed (test PC, Series S + AMD FSR quality + frame generation x2, real FPS, release EXE):** 17.4 at 3,000–4,000 draws (beta.12: 17.9), 16.6 at 4,000–5,000 (15.4), submitting thread 36.9 ms (36.4), 0 errors: about the same as beta.12 without ray tracing, better under heavy load and with ray tracing. Details: [release notes](https://github.com/ByBogdy/victory-bogdy/releases/tag/v0.2.0-beta.13) · [audit 017](https://github.com/ByBogdy/victory-bogdy/blob/experiment/amd-preload/docs/reports/AUDIT_017_BETA13_SOURCE.md).

## Beta.12 (earlier)

- **Sky and cutscenes:** pipelines of earlier runs are made when first used (the banded/blocky sky), RDNA 4 cards skip two meshlet culls that lost the device in the opening cutscene, lock-free plane reads in cutscenes, and heads' blend-shape map made in time (faces).
- **CPU and frame generation:** exact cuts on the thread that limits FPS, and AMD FSR frame generation's presenter sleeps instead of spinning; no more cracks behind blurred menus with generation on.
- **New picture:** 1440p (1080p scene) + AMD FSR, frame generation optional. **Ray tracing (experimental, off by default):** `-Experiment rt-lite` or the launcher's switch; it costs about 5 FPS and its first start prepares its shaders.
- Shader and texture fixes (VIctory-NVIDIA, fixafail) and 26 new comparison sets.

**Observed (test PC, Series S + AMD FSR + frame generation x2, real FPS):** cutscenes 24–26 (beta.11: 22–25), 17.9 at 3,000–4,000 draws (17.2), submitting thread 36.4 ms (40.2), 0 errors. Details: [release notes](https://github.com/ByBogdy/victory-bogdy/releases/tag/v0.2.0-beta.12) · [audit 016](https://github.com/ByBogdy/victory-bogdy/blob/experiment/amd-preload/docs/reports/AUDIT_016_BETA12_SOURCE.md).

## Beta.9 (previous)

- **Faster CPU path by default:** the NVIDIA reference fork's portable settings are now ours. In the same forest area the thread that limits FPS went from 41.2 to 37.1 ms per frame, with better heavy-load frames.
- **Read-only GPU pages:** memory the game marks GPU-read-only is no longer treated as written by shaders (adapted from VIctory-NVIDIA), removing most extra fills on the card.
- **Less lock contention:** the queue of retired objects is split by thread.
- **Comparison runs:** `PLAY_AMD.ps1 -Experiment` starts the same build with a named set of switches, for fair A/B tests.

**Observed (6-core Zen 2 + RX 9060 XT, 1080p→1440p, 16x):** about 17–18 base FPS at 3,000–5,000 draws per frame, 0 errors, no forest flicker. Details: [release notes](https://github.com/ByBogdy/victory-bogdy/releases/tag/v0.2.0-beta.9) · [audit 013](https://github.com/ByBogdy/victory-bogdy/blob/experiment/amd-preload/docs/reports/AUDIT_013_BETA9_SOURCE.md).

## Beta.8.1 (previous)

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
| beta.8.1 | Forest flicker gone; 1440p; F1 menu | about 16 at 3,000–5,000 draws, 11–13 heavy (1080p→1440p) |
| beta.9 | NVIDIA reference defaults | 17–18 at 3,000–5,000 draws (1080p→1440p) |
| beta.10 | Lock and work cuts from five forks; submitting thread 33 ms | 18.6 at 3,000–4,000 draws, 17.4 at 4,000–5,000 (1080p→1440p) |
| beta.11 | Texture correctness: no black close-ups, BC7/BCPack and sampling fixes | 18.5 at 3,000–4,000 draws, 16.6 at 4,000–5,000 (1080p→1440p) |
| beta.12 | Sky, cutscenes, CPU, FSR frame generation; opt-in ray tracing | cutscenes 24–26; 17.9 at 3,000–4,000 draws (Series S + FSR + FG) |
| beta.13 | Real + generated FPS, audit fixes, compiler guard; lighter ray tracing memory | 17.4 at 3,000–4,000, 16.6 at 4,000–5,000; rt-lite 15.8 (Series S + FSR + FG) |
| **beta.14** | **Submissions sent by their own thread, faster BCPack decoding, texture fixes** | 19.2 / 19.6 at 2,000–4,000 draws, submitting 34.5 ms; rt-lite 19.0 / 15.9 (Series S + FSR + FG) |

## Known limitations

Not yet achieved: 30 real FPS, complete HD textures, flicker-free image in every scene, long sessions, verified save/reload. The limit on a 6-core CPU is one submitting thread (about 33–55 ms per frame preparing) while the GPU waits; beta.15 targets fluid cutscenes, shader and pipeline work, better textures and more real FPS. Public reports put other 6-core non-X3D CPUs in the same 8–20 FPS range. Ray tracing is experimental and off by default; it costs about 5 FPS, and its full set uses more card memory (textures can load late). Nothing here lowers quality to gain FPS: presets that cut LOD, shadows or resolution are rejected.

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
