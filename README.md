# VIctory Bogdy

[![Source checks](https://github.com/ByBogdy/victory-bogdy/actions/workflows/validate.yml/badge.svg)](https://github.com/ByBogdy/victory-bogdy/actions/workflows/validate.yml) · [Español](README.es.md) · [Quick start](docs/QUICK_START.en.md) · [Discord](https://discord.gg/Q2qbVBvW9c)

VIctory Bogdy adapts the open-source VIctory console runtime for Windows x64, with a focus on AMD Ryzen and Radeon hardware. The project tests how changes to shader compilation, texture decoding and frame presentation affect image quality and performance in GTA 6. You supply your own authorized game installation and BCPack texture tables.

Independent community project under GPL-3.0-or-later. Rockstar Games, Take-Two, Microsoft and AMD have no affiliation with the project.

## Choose a download

| Download | When to use it |
| --- | --- |
| [VIctory Bogdy Launcher 0.1.6](https://github.com/ByBogdy/victory-bogdy/releases/tag/launcher-v0.1.6) | Recommended for a first install. It verifies downloads, keeps installed betas separate and remembers your settings. |
| [Beta 17 · ZIP · **AMD** Ryzen 3000 or newer](https://github.com/ByBogdy/victory-bogdy/releases/download/v0.2.0-beta.17/victory-bogdy-v0.2.0-beta.17-windows-x64-znver2.zip) | For manual setup on a modern AMD processor (`znver2`). Includes the runtime, launch scripts and build manifest. |
| [Beta 17 · ZIP · **Intel** and older AMD](https://github.com/ByBogdy/victory-bogdy/releases/download/v0.2.0-beta.17/victory-bogdy-v0.2.0-beta.17-windows-x64-generic.zip) | For manual setup on an Intel or older AMD processor (`generic`). Not played yet, nor tried on an Intel PC. The processor counts, not the graphics card; launcher 0.1.6 chooses by itself. |

The runtime and launcher have separate version numbers. The beta 17 runtime was built from [`d5dbc8c`](https://github.com/ByBogdy/victory-bogdy/commit/d5dbc8c). Use this repository’s releases for official downloads. [Release notes](https://github.com/ByBogdy/victory-bogdy/releases/tag/v0.2.0-beta.17) · [All releases](https://github.com/ByBogdy/victory-bogdy/releases)

## Before you start

- Windows 10 or 11 (x64), PowerShell 7 and a Direct3D 12 GPU with Shader Model 6.6 or later. The graphical launcher also uses WebView2.
- Keep the complete game in its own folder. The launcher asks for that folder and your authorized BCPack tables file.
- AMD FSR modes use the official FidelityFX SDK v2.4.0 DLLs. The release includes a script to install and verify them.

### First run with the launcher

1. Open `VIctory-Bogdy-Launcher.exe`. Under **Settings**, select the folder containing `game_scarlett_master.exe` and your BCPack tables file.
2. Under **Versions → Betas**, install beta 17. The launcher checks the ZIP against GitHub’s SHA-256 digest and checks the extracted executable against `build-info.json`.
3. Open **My PC** to review the suggested picture mode, FSR quality and texture settings. Select **Apply** to use them.
4. Open **Play**, select beta 17 and let the first shader and pipeline preparation finish. The launcher tracks preparation per version and mode.
5. Press **F1** in game to adjust the picture or frame generation. Save your game before choosing **Save and restart**. After exiting, open **Performance** to compare sessions or return to an earlier beta.

### Manual setup with the ZIP

Extract the complete archive to a new folder. Keep the executable, `build-info.json`, the `.cmd` files and `scripts` together. From that folder, open PowerShell 7 and run the following commands, replacing the example path with your tables file.

```powershell
pwsh -NoProfile -File .\scripts\INSTALL_AMD_FSR.ps1
$env:VICTORY_BCPACK_TABLES = 'D:\BCPack\bcpack-tables.bin'
.\PLAY_AMD_FSR.cmd
```

Enter the game folder when prompted. The environment variable applies to this terminal session. For 2560×1440 output with a 1920×1080 scene, you can start `PLAY_AMD_1440P.cmd` instead. Opening `victory-amd.exe` by itself displays command-line help.

To verify the beta 17 archive manually, run the command below in your download folder and compare the result with the published SHA-256.

```powershell
Get-FileHash .\victory-bogdy-v0.2.0-beta.17-windows-x64-znver2.zip -Algorithm SHA256
```

AMD (`znver2`): `9b23d30ac6c5f25907b6502403b49e0379189e7726c71fdbf64c0739dbda5a4e`

Intel and older AMD (`generic`): `d9b95678db7375394f807ad4e88530c1d90de300c108e766ea68610614e0ed0f`

## Performance on the test PC

**Beta 17** (same PC and mode, two to three minute sessions in a lit interior, with the test build of the same code): 18.8–19.9 base FPS at about 2,000–2,700 draws per frame and 16.0–16.7 at 3,300–4,500; 0 errors. **No FPS gain over beta 16 was demonstrated**, and the published executable is a new build of that code that has not been played.

The maintainer tested the beta 16 release executable on a Ryzen 5 3600X, Radeon RX 9060 XT 16 GB (Adrenalin 26.11.2), 64 GB DDR4-2666 and a SATA SSD under Windows 11, using a 2560×1440 display. The following observations use the Series S picture mode with AMD FSR Quality and 2× frame generation. **Base FPS counts frames rendered by the game** and excludes generated frames.

| Test | Observation |
| --- | --- |
| Cutscenes | About 27.5 base FPS, with peaks of 28–29 |
| In-world gameplay | 19.7–21.6 base FPS depending on the area |
| Separate `b16-normal` comparison run | Median 24.1 base FPS, 41.5 ms median frame time and 70.9 ms at the 95th percentile |

Scene and settings affect each run. Sustained 30 base FPS, long-session stability and save/reload reliability remain open test goals.

## What's new in beta.17

- **Lit interiors (default):** a stand-in for the indirect light and reflections the title traces rays for (ReTerryDavis/ReVIctory). The tester found the interior "much, much better".
- **Sharper textures (default):** the title no longer thinks it is almost out of memory, and Series S gets a larger budget. Tester: "much better".
- **No motion blur**, which smeared below 30 FPS. BC7 texture fixes and CPU changes.
- The first entry after installing can be very slow (about 3 FPS for half a minute in one session; the next start did not repeat it). Exteriors, long sessions and 8 GB cards are not verified.
- Worse on your PC? `-Experiment b17-off` removes these defaults. [Notes](https://github.com/ByBogdy/victory-bogdy/releases/tag/v0.2.0-beta.17) · [audit 021](https://github.com/ByBogdy/victory-bogdy/blob/experiment/amd-preload/docs/reports/AUDIT_021_BETA17_SOURCE.md)

## Beta.16 (previous)

- **Sharper textures:** while the scene is upscaled, textures use an FSR mip bias of −0.5, FSR sharpening 0.4 and 16x anisotropic filtering (launcher and F1 menu: 16x or the title's value), with no FPS lost in our test.
- **No double images with frame generation:** FSR 3 frame generation reads depth and motion copied at the upscaling, before the minimap is drawn, so a fast speedboat no longer shows twice (VIctory-NVIDIA PR #3690).
- **Smoother cutscenes by default:** the tester's preferred best-of set (eikkapine/victory-amd, foxhound): structure-builder calls return at once with ray tracing off, earlier write-watch asking, lighter guarding.
- **Shader and copy fixes from the forks** (foxhound, VIctory-NVIDIA, Marvisak, eikkapine, ReVIctory), including black terrain from indirect mesh records; RT preparation now stores the RT-only pipelines.
- If it runs worse on your PC, `-Experiment b16-normal` (test build values), `tex-off` (beta.15 textures) or `fg-nosnap` returns to earlier behaviour (please report it). Flickering lines in cutscene bars: try `-Experiment fg-bars`.

## Troubleshooting and reporting an issue

| Symptom | What to check |
| --- | --- |
| The executable prints help and closes | Start the game from the launcher or a `.cmd` file from the complete ZIP. |
| Textures are missing or an external tables error appears | Check that your BCPack file is readable and that Settings or `VICTORY_BCPACK_TABLES` points to the file. |
| The executable does not match the manifest | Extract the same release ZIP into an empty folder. Keep its executable and manifest together. |
| The screen stays black on the first ray-tracing start | Compiling ray-tracing shaders can take several minutes. Ray tracing is experimental and uses additional VRAM. |
| Thin lines flicker in cutscene letterbox bars | Try the `fg-bars` experiment and compare the same sequence. |

When reporting a regression, include the beta, area or cutscene, picture mode, FSR quality and whether frame generation or ray tracing was enabled. Add your CPU, GPU, driver version and the exact error message, if present. Under **Performance**, you can review and copy a report before submitting it. Keep personal paths and game files private. [Open an issue](https://github.com/ByBogdy/victory-bogdy/issues) · [Quick start guide](docs/QUICK_START.en.md)

The first cutscene can stutter. On the test PC, the CPU thread preparing GPU submissions still limits performance, and some frames take over 100 ms.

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

<details>
<summary>Performance history and earlier beta changes</summary>

## Beta.15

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
| beta.16 | Sharper textures, no frame-generation double images, smoother cutscenes, fork shader fixes | cutscenes about 27.5 (peaks 29), 19.7–21.6 in the world; b16-normal median 24.1 (Series S + FSR + FG) |
| **beta.17** | **Lit interiors, sharper textures, no motion blur** | interior 18.8–19.9 (2,000–2,700 draws); no FPS gain demonstrated (Series S + FSR + FG) |

</details>
