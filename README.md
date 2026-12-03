# VIctory Bogdy

[![Source checks](https://github.com/ByBogdy/victory-bogdy/actions/workflows/validate.yml/badge.svg)](https://github.com/ByBogdy/victory-bogdy/actions/workflows/validate.yml) · [Español](README.es.md) · [Website](https://bybogdy.github.io/victory-bogdy/) · [Quick start](docs/QUICK_START.en.md) · [Discord](https://discord.gg/Q2qbVBvW9c)

VIctory Bogdy adapts the open-source VIctory console runtime for Windows x64, with a focus on AMD Ryzen and Radeon hardware. The project tests how changes to shader compilation, texture decoding and frame presentation affect image quality and performance in GTA 6. You supply your own authorized game installation and BCPack texture tables.

Independent community project under GPL-3.0-or-later. Rockstar Games, Take-Two, Microsoft and AMD have no affiliation with the project.

## Choose a download

| Download | When to use it |
| --- | --- |
| [VIctory Bogdy Launcher 0.1.7](https://github.com/ByBogdy/victory-bogdy/releases/tag/launcher-v0.1.7) | Recommended for a first install. It verifies downloads, keeps installed betas separate and remembers your settings. |
| [Beta 18 · ZIP · **AMD** Ryzen 3000 or newer](https://github.com/ByBogdy/victory-bogdy/releases/download/v0.2.0-beta.18/victory-bogdy-v0.2.0-beta.18-windows-x64-znver2.zip) | For manual setup on a modern AMD processor (`znver2`). Includes the runtime, launch scripts and build manifest. |
| [Beta 18 · ZIP · **Intel** and older AMD](https://github.com/ByBogdy/victory-bogdy/releases/download/v0.2.0-beta.18/victory-bogdy-v0.2.0-beta.18-windows-x64-generic.zip) | For manual setup on an Intel or older AMD processor (`generic`). Not played yet, nor tried on an Intel PC. The processor counts, not the graphics card; launcher 0.1.7 chooses by itself. |

The runtime and launcher have separate version numbers. The beta 18 runtime was built from [`d64dcf7`](https://github.com/ByBogdy/victory-bogdy/commit/d64dcf7). Use this repository’s releases for official downloads. [Release notes](https://github.com/ByBogdy/victory-bogdy/releases/tag/v0.2.0-beta.18) · [All releases](https://github.com/ByBogdy/victory-bogdy/releases)

## Before you start

- Windows 10 or 11 (x64), PowerShell 7 and a Direct3D 12 GPU with Shader Model 6.6 or later. The graphical launcher also uses WebView2.
- Keep the complete game in its own folder. The launcher asks for that folder and your authorized BCPack tables file.
- AMD FSR modes use the official FidelityFX SDK v2.4.0 DLLs. The release includes a script to install and verify them.

### First run with the launcher

1. Open `VIctory-Bogdy-Launcher.exe`. Under **Settings**, select the folder containing `game_scarlett_master.exe` and your BCPack tables file.
2. Under **Versions → Betas**, install beta 18. The launcher checks the ZIP against GitHub’s SHA-256 digest and checks the extracted executable against `build-info.json`.
3. Open **My PC** to review the suggested picture mode, FSR quality and texture settings. Select **Apply** to use them.
4. Open **Play**, select beta 18 and let the first shader and pipeline preparation finish. The launcher tracks preparation per version and mode.
5. Press **F1** in game to adjust the picture or frame generation. Save your game before choosing **Save and restart**. After exiting, open **Performance** to compare sessions or return to an earlier beta.

### Manual setup with the ZIP

Extract the complete archive to a new folder. Keep the executable, `build-info.json`, the `.cmd` files and `scripts` together. From that folder, open PowerShell 7 and run the following commands, replacing the example path with your tables file.

```powershell
pwsh -NoProfile -File .\scripts\INSTALL_AMD_FSR.ps1
$env:VICTORY_BCPACK_TABLES = 'D:\BCPack\bcpack-tables.bin'
.\PLAY_AMD_FSR.cmd
```

Enter the game folder when prompted. The environment variable applies to this terminal session. For 2560×1440 output with a 1920×1080 scene, you can start `PLAY_AMD_1440P.cmd` instead. Opening `victory-amd.exe` by itself displays command-line help.

To verify the beta 18 archive manually, run the command below in your download folder and compare the result with the published SHA-256.

```powershell
Get-FileHash .\victory-bogdy-v0.2.0-beta.18-windows-x64-znver2.zip -Algorithm SHA256
```

AMD (`znver2`): `c5d2228992c6747c59655febe071f72943cd9bd7e3a61a1a6ab32ee148421a01`

Intel and older AMD (`generic`): `d157c2080a7f2914669c764b8fb8e1a2278b6ff787e51e98e1e2ab59c86c855f`

## Performance on the test PC

**Beta 18** (same PC, no frame generation, with the test build of the same code; a fit over the log's 5-second lines): 18.8 / 16.7 / 12.8 base FPS at 2,500 / 4,000 / 8,000 draws per frame. Beta 17 gave 17.3 / 15.7 / 12.5 from fewer samples. Short sessions on routes that were not identical: an indication, not a strict comparison. The published executable is a new build of that code that has not been played.

The maintainer tested the beta 16 release executable on a Ryzen 5 3600X, Radeon RX 9060 XT 16 GB (Adrenalin 26.11.2), 64 GB DDR4-2666 and a SATA SSD under Windows 11, using a 2560×1440 display. The following observations use the Series S picture mode with AMD FSR Quality and 2× frame generation. **Base FPS counts frames rendered by the game** and excludes generated frames.

| Test | Observation |
| --- | --- |
| Cutscenes | About 27.5 base FPS, with peaks of 28–29 |
| In-world gameplay | 19.7–21.6 base FPS depending on the area |
| Separate `b16-normal` comparison run | Median 24.1 base FPS, 41.5 ms median frame time and 70.9 ms at the 95th percentile |

Scene and settings affect each run. Sustained 30 base FPS, long-session stability and save/reload reliability remain open test goals.

## What's new in beta.18

- **Textures (default):** missing ones are looked at again sooner and show gray instead of black until they arrive. The tester finds them "much better" than in beta.17.
- **New F1 menu and F3 panel**, painted only when something changes.
- **CPU and memory:** a faster heap and less repeated work, with ideas from Darner, jaxe and foxhound ([credits](https://github.com/ByBogdy/victory-bogdy/blob/experiment/amd-preload/docs/PROVENANCE.md)).
- **Distant detail drops sooner** to ease the processor; `-Experiment lod-full` keeps all of it.
- **Taken out:** the changes beta.17 brought from projects GitHub has closed, and the larger Series S budgets with them. Motion blur is back.
- Driving, textures ahead can load late. Long sessions and 8 GB cards are not verified.
- Worse on your PC? `-Experiment b18-off` removes these defaults. [Notes](https://github.com/ByBogdy/victory-bogdy/releases/tag/v0.2.0-beta.18) · [audit 022](https://github.com/ByBogdy/victory-bogdy/blob/experiment/amd-preload/docs/reports/AUDIT_022_BETA18_SOURCE.md)

Earlier betas and measured results: **[history](docs/HISTORY.md)**.

## Troubleshooting and reporting an issue

**[All common errors and fixes](docs/TROUBLESHOOTING.md)** · [Security](SECURITY.md)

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
