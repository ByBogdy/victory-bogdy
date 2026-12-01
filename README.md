# VIctory Bogdy

[![Source checks](https://github.com/ByBogdy/victory-bogdy/actions/workflows/validate.yml/badge.svg)](https://github.com/ByBogdy/victory-bogdy/actions/workflows/validate.yml) · [Español](README.es.md) · [Community Discord](https://discord.gg/Q2qbVBvW9c)

**An AMD-focused, experimental Windows x64 build of the open-source VIctory console runtime (GPL-3.0-or-later)**, with credited upstream work, traceable releases and published measurements. It ships no game files: you need your own authorized installation.

> Independent community project, not affiliated with Rockstar Games, Take-Two, Microsoft or AMD. Every release is an experimental prerelease.

## Download

| | |
| --- | --- |
| **Latest: [v0.2.0-beta.16](https://github.com/ByBogdy/victory-bogdy/releases/tag/v0.2.0-beta.16)** | [Complete ZIP (Windows x64, znver2)](https://github.com/ByBogdy/victory-bogdy/releases/download/v0.2.0-beta.16/victory-bogdy-v0.2.0-beta.16-windows-x64-znver2.zip) · source `4e1be9a` · EXE SHA-256 `35185cf5…9417` · ZIP SHA-256 `2062763e…bc49` |
| Previous | [beta.15](https://github.com/ByBogdy/victory-bogdy/releases/tag/v0.2.0-beta.15) · [beta.14](https://github.com/ByBogdy/victory-bogdy/releases/tag/v0.2.0-beta.14) · [beta.13](https://github.com/ByBogdy/victory-bogdy/releases/tag/v0.2.0-beta.13) · [beta.12](https://github.com/ByBogdy/victory-bogdy/releases/tag/v0.2.0-beta.12) · [beta.11](https://github.com/ByBogdy/victory-bogdy/releases/tag/v0.2.0-beta.11) · [beta.10](https://github.com/ByBogdy/victory-bogdy/releases/tag/v0.2.0-beta.10) · [beta.9](https://github.com/ByBogdy/victory-bogdy/releases/tag/v0.2.0-beta.9) · [beta.8.1](https://github.com/ByBogdy/victory-bogdy/releases/tag/v0.2.0-beta.8.1) · [beta.7](https://github.com/ByBogdy/victory-bogdy/releases/tag/v0.2.0-beta.7) · [beta.6](https://github.com/ByBogdy/victory-bogdy/releases/tag/v0.2.0-beta.6) · [beta.5](https://github.com/ByBogdy/victory-bogdy/releases/tag/v0.2.0-beta.5) · [beta.4](https://github.com/ByBogdy/victory-bogdy/releases/tag/v0.2.0-beta.4) · [all releases](https://github.com/ByBogdy/victory-bogdy/releases) |

**Download only from this repository's releases page.** There is no official installer that includes the game and no official third-party launcher. Look-alike GitHub organizations, videos and sites offering "complete" packages have circulated; treat them as unsafe.

## Launcher (recommended)

The **[VIctory Bogdy Launcher 0.1.5](https://github.com/ByBogdy/victory-bogdy/releases/tag/launcher-v0.1.5)** (release tag `launcher-v…`; older launchers offer the update when opened) installs any release or beta from this page, checks each download's SHA-256 against GitHub's digest and the executable against its build manifest, keeps the F1 menu's settings, asks for your game folder and tables once and starts the game with one button. Its settings include the **1440p (1080p scene) + AMD FSR (+FG)** picture and an optional **Ray tracing (experimental)** switch. It ships no game files. [Guide](https://github.com/ByBogdy/victory-bogdy/blob/experiment/amd-preload/docs/LAUNCHER.md).

**New in 0.1.5:** *My PC* reads your CPU, graphics card (VRAM, driver), RAM, display, Resizable BAR/SAM, hardware GPU scheduling, Game Mode and free space and recommends picture, FSR quality, frame generation, ray tracing and texture room with a reason for each (*Apply*); a system check with how-to-fix texts; the first start of each mode prepares shaders with a progress bar; an FPS summary when the game closes, kept per beta, and a *Performance* tab to compare betas and go back to one in a click; an anonymous performance report you can copy or open as a prefilled GitHub issue (nothing is sent automatically); profiles and *Free space*. `VIctory-Bogdy-Launcher.exe` SHA-256: `9b180955cdf7b982f16baf8655b6c33834adab138d4236a3f011f074d3937d66`.

## Test PC

Every measurement on this page comes from the maintainer's PC: **AMD Ryzen 5 3600X** (6 cores / 12 threads, Zen 2), **64 GB DDR4** (4×16 GB at 2666 MHz), **AMD Radeon RX 9060 XT 16 GB** (Adrenalin 26.11.2), SATA SSD, **2560×1440 240 Hz** OLED monitor, Windows 11, PowerShell 7. Other hardware is untested; faster CPUs (especially X3D parts) are reported to run this kind of runtime much faster.

## What's new in beta.16

- **Sharper textures:** while the scene is upscaled, textures use an FSR mip bias of −0.5, FSR sharpening 0.4 and 16x anisotropic filtering (launcher and F1 menu: 16x or the title's value), with no FPS lost in our test.
- **No double images with frame generation:** FSR 3 frame generation reads depth and motion copied at the upscaling, before the minimap is drawn, so a fast speedboat no longer shows twice (VIctory-NVIDIA PR #3690).
- **Smoother cutscenes by default:** the tester's preferred best-of set (eikkapine/victory-amd, foxhound): structure-builder calls return at once with ray tracing off, earlier write-watch asking, lighter guarding.
- **Shader and copy fixes from the forks** (foxhound, VIctory-NVIDIA, Marvisak, eikkapine, ReVIctory), including black terrain from indirect mesh records; RT preparation now stores the RT-only pipelines.
- If it runs worse on your PC, `-Experiment b16-normal` (test build values), `tex-off` (beta.15 textures) or `fg-nosnap` returns to earlier behaviour (please report it). Flickering lines in cutscene bars: try `-Experiment fg-bars`.

**Observed (test PC, Series S + AMD FSR quality + frame generation x2, real FPS, release EXE):** cutscenes about 27.5 with peaks of 28–29 (beta.15: about 26), 19.7–21.6 in the world depending on the area, 0 errors, 0 device removals; `b16-normal` median 24.1 (41.5 ms; beta.15 same mode 22.8), p95 70.9 ms, cutscenes about 27. Details: [release notes](https://github.com/ByBogdy/victory-bogdy/releases/tag/v0.2.0-beta.16) · [audit 020](https://github.com/ByBogdy/victory-bogdy/blob/experiment/amd-preload/docs/reports/AUDIT_020_BETA16_SOURCE.md).

## Beta.15 (previous)

- **Smoother cutscenes:** the FSR swap chain now comes from the newest FidelityFX provider available; late presents fell from about a quarter to under a tenth in our cutscene test.
- **Shorter waits for new pipelines:** a draw stops waiting once the driver starts compiling its pipeline (VIctory-NVIDIA #2580, #2414); compute dispatches still wait in full, so shadows are not black on an empty shader cache. Pipelines refused for want of memory are asked for again (#2616).
- **Shader fixes from VIctory-NVIDIA** (loops, alignment, comparisons, wave order, mesh groups, carries) and lighter texture read-backs (foxhound #116, VIctory-NVIDIA #4027).
- **Ray tracing (optional):** same launcher switch; extra opt-in sets `rt-lite-b15` and `rt-lite-b14rt` for comparison.
- If it runs worse on your PC, `-Experiment fsr-3` (beta.14 presentation) or `-Experiment pipe-wait` (beta.14 waits) returns to beta.14's behaviour (please report it).

**Observed (test PC, Series S + AMD FSR quality + frame generation x2, real FPS, release EXE):** cutscenes about 26 (25.2–27; beta.14: 24–26), 19–23 in the world, at most 1–2 frames over 100 ms per 5 s, 0 errors; with `rt-lite` cutscenes about 20–21, 15–17 in the world, no black first start (`rt-lite-b14rt` the same, about 20.2). Details: [release notes](https://github.com/ByBogdy/victory-bogdy/releases/tag/v0.2.0-beta.15) · [audit 019](https://github.com/ByBogdy/victory-bogdy/blob/experiment/amd-preload/docs/reports/AUDIT_019_BETA15_SOURCE.md).

## Beta.14 (earlier)

- **More real FPS:** the thread that limits FPS on a 6-core CPU now hands each prepared submission to a thread of its own and starts the next one meanwhile (foxhound / VIctory-NVIDIA), with state preludes recorded on another thread, lighter memory guarding and posted texture-queue notes.
- **Textures:** BCPack decoding up to about twice as fast with the same result, safe on Zen 2 (elaboratecl); texture flips pinned to what was uploaded; the terrain's page table made in time.
- **Ray tracing (optional):** better too, with textures in time.
- If it runs worse on your PC, `-Experiment b14-cpu-off` returns to beta.13's CPU path (please report it).

**Observed (test PC, Series S + AMD FSR quality + frame generation x2, real FPS, release EXE):** 19.2 at 2,000–3,000 draws and 19.6 at 3,000–4,000 (beta.13: 17.3 / 17.4), median 18.8 (16.5), submitting thread 34.5 ms (36.9), cutscenes about 25–26, 0 errors; with `rt-lite` 19.0 / 15.9, cutscenes about 22. Details: [release notes](https://github.com/ByBogdy/victory-bogdy/releases/tag/v0.2.0-beta.14) · [audit 018](https://github.com/ByBogdy/victory-bogdy/blob/experiment/amd-preload/docs/reports/AUDIT_018_BETA14_SOURCE.md).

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
| beta.14 | Submissions sent by their own thread, faster BCPack decoding, texture fixes | 19.2 / 19.6 at 2,000–4,000 draws, submitting 34.5 ms; rt-lite 19.0 / 15.9 (Series S + FSR + FG) |
| beta.15 | Steadier FSR presentation, shorter pipeline waits, shader fixes, lighter read-backs | cutscenes about 26 (25.2–27), 19–23 in the world; rt-lite cutscenes 20–21, world 15–17 (Series S + FSR + FG) |
| **beta.16** | **Sharper textures, no frame-generation double images, smoother cutscenes, fork shader fixes** | cutscenes about 27.5 (peaks 29), 19.7–21.6 in the world; b16-normal median 24.1 (Series S + FSR + FG) |

## Known limitations

Not yet achieved: 30 real FPS, complete HD textures, flicker-free image in every scene, long sessions, verified save/reload. The limit on a 6-core CPU is one submitting thread (about 30–55 ms per frame preparing) while the GPU waits. The first cutscene of a session is laggy; thin lines can flicker in the cutscene letterbox bars (opt-in fix `fg-bars`); the first ray-tracing start can compile live (black screen up to minutes) because the RT preparation does not yet translate RT shaders; frames over 100 ms remain. Beta.17 targets stable 30 FPS in cutscenes, less CPU and RAM for mid-range PCs, the RT preparation fix, the first-cutscene lag, the letterbox flicker fix and an F1 keyboard fix. Public reports put other 6-core non-X3D CPUs in the same 8–20 FPS range. Ray tracing is experimental and off by default, and its full set uses more card memory (textures can load late). Nothing here lowers quality to gain FPS: presets that cut LOD, shadows or resolution are rejected.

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
