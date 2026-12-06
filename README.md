# VIctory Bogdy

[![Source checks](https://github.com/ByBogdy/victory-bogdy/actions/workflows/validate.yml/badge.svg)](https://github.com/ByBogdy/victory-bogdy/actions/workflows/validate.yml) · [Español](README.es.md) · [Website](https://bybogdy.github.io/victory-bogdy/) · [Quick start](docs/QUICK_START.en.md) · [Discord](https://discord.gg/Q2qbVBvW9c)

VIctory Bogdy adapts the open-source VIctory console runtime for Windows x64, with a focus on AMD Ryzen and Radeon hardware. The project tests how changes to shader compilation, texture decoding and frame presentation affect image quality and performance in the supported title. You supply your own authorized game installation and BCPack texture tables.

Independent community project under GPL-3.0-or-later. Not affiliated with or endorsed by any game publisher; all trademarks belong to their owners.

## Choose a download

| Download | When to use it |
| --- | --- |
| [BY BOGDY AMD PORT PC EDITION Launcher 0.5.0](https://github.com/ByBogdy/victory-bogdy/releases/tag/launcher-v0.5.0) | Recommended for a first install. It verifies downloads, keeps installed versions separate and remembers your settings. New in 0.5: **Bogdy Menu** (F2) is the only optional mod menu and installs from the zip a game version brings (V1.1 includes it) with no download; a warning before Play for graphics cards that cannot run the engine (RDNA 1) and for a wrong graphics table or a missing `appdata0.rpf`; the release list now pages past 50 entries. |
| [**Recommended** · **V1.2** · ZIP · **AMD** Ryzen Zen 2 or newer](https://github.com/ByBogdy/victory-bogdy/releases/download/v1.2.0/victory-bogdy-v1.2.0-windows-x64-znver2.zip) | Performance release on top of V1.1: one session of about 10 minutes gave a median of 25.5 FPS against 21.7 (a somewhat lighter scene; not proven). SHA-256 `28ca37fefff152e15639408f24c28dd043ae3f547288c73f1ecb700d4ea67d67`. |
| [Previous · **V1.1** · ZIP · **AMD** Ryzen Zen 2 or newer](https://github.com/ByBogdy/victory-bogdy/releases/download/v1.1.0/victory-bogdy-v1.1.0-windows-x64-znver2.zip) | Improvement update on v1.0.1: a little more FPS (one 14-minute session: median 21.6 against 20.0; not proven), particle fixes, GPU residency priority now opt-in, new default settings and Bogdy Menu included. For manual setup on a modern AMD processor (`znver2`). SHA-256 `43cfe4faa3db54f9840a6f21128dfd0342652f537cb8fff741a2d48d2f11a0b5`. |
| [Previous · **v1.0.1** · ZIP · **AMD** Ryzen Zen 2 or newer](https://github.com/ByBogdy/victory-bogdy/releases/download/v1.0.1/victory-bogdy-v1.0.1-windows-x64-znver2.zip) | The fix update for V1. SHA-256 `64d040937742751065d91d8b2f4ba721cbf3e71911e53df2eda4c7dae396aec9`. |
| [Previous · **V1 (1.0.0)** · ZIP · **AMD** Ryzen Zen 2 or newer](https://github.com/ByBogdy/victory-bogdy/releases/download/v1.0.0/victory-bogdy-v1.0.0-windows-x64-znver2.zip) | The first stable version. Series X picture by default (Series S selectable in the launcher or the F1 picture mode). For manual setup on a modern AMD processor (`znver2`). |
| [Beta 22 · ZIP · **AMD** Ryzen Zen 2 or newer](https://github.com/ByBogdy/victory-bogdy/releases/download/v0.2.0-beta.22/victory-bogdy-v0.2.0-beta.22-windows-x64-znver2.zip) | An earlier beta. For manual setup on a modern AMD processor (`znver2`). Includes the runtime, launch scripts and build manifest. |
| [Beta 22 · ZIP · **Intel** and older AMD](https://github.com/ByBogdy/victory-bogdy/releases/download/v0.2.0-beta.22/victory-bogdy-v0.2.0-beta.22-windows-x64-generic.zip) | For manual setup on an Intel or older AMD processor (`generic`). V1 has no generic build yet. Not played yet, nor tried on an Intel PC. The processor counts, not the graphics card; launcher 0.2.0 chooses by itself. |
| [Beta 21](https://github.com/ByBogdy/victory-bogdy/releases/tag/v0.2.0-beta.21) · [Beta 20](https://github.com/ByBogdy/victory-bogdy/releases/tag/v0.2.0-beta.20) | Earlier betas, for comparison or to go back. |

The runtime and launcher have separate version numbers. V1 lives on the [`engine/v1`](https://github.com/ByBogdy/victory-bogdy/tree/engine/v1) branch; beta 22 was built from [`14a8204`](https://github.com/ByBogdy/victory-bogdy/commit/14a8204). Use this repository’s releases for official downloads. [V1.2 release notes](https://github.com/ByBogdy/victory-bogdy/releases/tag/v1.2.0) · [V1.1 release notes](https://github.com/ByBogdy/victory-bogdy/releases/tag/v1.1.0) · [v1.0.1 release notes](https://github.com/ByBogdy/victory-bogdy/releases/tag/v1.0.1) · [V1 release notes](https://github.com/ByBogdy/victory-bogdy/releases/tag/v1.0.0) · [All releases](https://github.com/ByBogdy/victory-bogdy/releases)

## Before you start

- Windows 10 or 11 (x64), PowerShell 7 and a DirectX 12 Ultimate graphics card with mesh shaders: **AMD Radeon RX 6000 (RDNA 2) or newer**. RX 5000 cards (RDNA 1) are not supported ([why](docs/TROUBLESHOOTING.md#supported-graphics-cards)). The graphical launcher also uses WebView2.
- Keep the complete game in its own folder. The launcher asks for that folder and your authorized BCPack tables file.
- AMD FSR modes use the official FidelityFX SDK v2.4.0 DLLs. The release includes a script to install and verify them.

### First run with the launcher

1. Open `VIctory-Bogdy-Launcher.exe`. Under **Settings**, select the folder containing `game_scarlett_master.exe` and your BCPack tables file.
2. Under **Versions → Betas**, install V1. The launcher checks the ZIP against GitHub’s SHA-256 digest and checks the extracted executable against `build-info.json`.
3. Open **My PC** to review the suggested picture mode, FSR quality and texture settings. Select **Apply** to use them.
4. Open **Play**, select V1 and let the first shader and pipeline preparation finish. The launcher tracks preparation per version and mode.
5. Press **F1** in game to adjust the picture or frame generation. Save your game before choosing **Save and restart**. After exiting, open **Performance** to compare sessions or return to an earlier beta.

### Manual setup with the ZIP

**V1:** extract the complete ZIP to a new folder, then from PowerShell 7 run `pwsh -NoProfile -File .\scripts\PREPARE_AMD.ps1` once and `pwsh -NoProfile -File .\scripts\PLAY_AMD.ps1` to play. The steps below are for the beta 22 ZIP.

Extract the complete archive to a new folder. Keep the executable, `build-info.json`, the `.cmd` files and `scripts` together. From that folder, open PowerShell 7 and run the following commands, replacing the example path with your tables file.

```powershell
pwsh -NoProfile -File .\scripts\INSTALL_AMD_FSR.ps1
$env:VICTORY_BCPACK_TABLES = 'D:\BCPack\bcpack-tables.bin'
.\PLAY_AMD_FSR.cmd
```

Enter the game folder when prompted. The environment variable applies to this terminal session. For 2560×1440 output with a 1920×1080 scene, you can start `PLAY_AMD_1440P.cmd` instead. Opening `victory-amd.exe` by itself displays command-line help.

To verify the V1 archive manually, run the command below in your download folder and compare the result with the published SHA-256.

```powershell
Get-FileHash .\victory-bogdy-v1.0.0-windows-x64-znver2.zip -Algorithm SHA256
```

V1 AMD (`znver2`): `00b7e5b9c731eb86977a2e38f71baa7da3dc0c761e2a38b1de6a401f969bba8d`

Beta 22 AMD (`znver2`): `c8626db31b115a94c9d92a58f53da69f5efe6283d842e5698b9ac4981b35d287`

Beta 22 Intel and older AMD (`generic`): `ee4309f5a5cc4a3788d8ab8ed09d5512a9e92a4b1c9eb7d1610adbd9382cd402`

## Performance on the test PC

Components, Windows and AMD Adrenalin settings of the test PC: **[test PC](docs/TEST_PC.md)**.

**Beta 22** (same PC, Series S + FSR Quality + 2× frame generation, base frames only; medians of the log's 5-second lines grouped by draws per frame, same area, about 3 minutes each): 23.0 / 18.4 / 15.4 / 13.6 base FPS at 1,000–3,000 / 3,000–5,000 / 5,000–8,000 / 8,000+ draws, against 23.8 / 18.7 / 14.1 / 9.3 for beta 21. Light scenes run about the same and the busiest are clearly faster. 0 errors. The overall median (17.0) depends on the mix of scenes, so it is not compared with beta 21's. Short runs on one PC: an indication.

**Beta 21** (same PC, Series S + FSR Quality + 2× frame generation, base frames only; medians of the log's 5-second lines on the same route, about 3 minutes each): 19.8 base FPS against 18.4 for beta 20; 19.2 against 16.3 at 4,000–6,000 draws and 20.4 against about 18.5 at 2,000–4,000; CPU preparation about 24 ms a frame against about 30. A confirmation run on the published build gave a 20.7 median with 0 errors. Short runs on one PC: an indication.

**Beta 20** (same PC, no frame generation, test build of the same settings; the same fit): 23.1 / 17.1 base FPS at 2,500 / 4,000 draws per frame in a session of about 3.5 minutes that stayed under 4,700 draws (8,000 not measured). Different routes and one PC: an indication.

**Beta 19** (same PC, no frame generation, with the test build of the same code; the same fit): 22.3 / 18.5 / 12.7 base FPS at 2,500 / 4,000 / 8,000 draws per frame in a session of about 9 minutes; beta 18 gave 19.0 / 16.0 / 11.3 the same afternoon and 19.9 / 16.8 / 11.8 at noon. A short session of the same beta 19 set gave 18.3 / 16.3 / 12.6. Different routes and one PC: an indication, not a strict comparison.

**Beta 18** (same PC, no frame generation, with the test build of the same code; a fit over the log's 5-second lines): 18.8 / 16.7 / 12.8 base FPS at 2,500 / 4,000 / 8,000 draws per frame. Beta 17 gave 17.3 / 15.7 / 12.5 from fewer samples. Short sessions on routes that were not identical: an indication, not a strict comparison. The published executable is a new build of that code that has not been played.

The maintainer tested the beta 16 release executable on a Ryzen 5 3600X, Radeon RX 9060 XT 16 GB (Adrenalin 26.11.2), 64 GB DDR4-2666 and a SATA SSD under Windows 11, using a 2560×1440 display. The following observations use the Series S picture mode with AMD FSR Quality and 2× frame generation. **Base FPS counts frames rendered by the game** and excludes generated frames.

| Test | Observation |
| --- | --- |
| Cutscenes | About 27.5 base FPS, with peaks of 28–29 |
| In-world gameplay | 19.7–21.6 base FPS depending on the area |
| Separate `b16-normal` comparison run | Median 24.1 base FPS, 41.5 ms median frame time and 70.9 ms at the 95th percentile |

Scene and settings affect each run. Sustained 30 base FPS, long-session stability and save/reload reliability remain open test goals.

## What is new in V1.2

- **More FPS.** Test PC (Ryzen 5 3600X + RX 9060 XT): one session of about 10 minutes, median 25.5 FPS and p10 20.8 against 21.7 and 15.5 on V1.1. The scene was somewhat lighter; one session, not proven.
- **Higher priority** for the threads that prepare drawing and for background loading, and **a faster heap** for our own code (mimalloc).
- **Less CPU work** per frame.
- The first start takes long again: shaders are translated again. It happens once. [Notes](https://github.com/ByBogdy/victory-bogdy/releases/tag/v1.2.0)

## What was new in V1.1

- **A little more FPS.** Test PC (Ryzen 5 3600X + RX 9060 XT, 16 GB): one 14-minute session in the world, median 21.6 FPS and p10 15.5 against 20.0 and 13.8 on v1.0.1. One session on one PC: not proven.
- **Particle effects** (rain, smoke) and texture fixes.
- **GPU residency priority is now opt-in** (off by default): it stopped the start on an RX 9060 XT.
- **New default settings** when you have no `settings.ini`: 2560x1440, full screen, FSR quality, sharpening 1 and a 60 FPS cap.
- **Bogdy Menu 0.1.1 included** (F2, optional): launcher 0.5.0 installs it from the version, with no download.
- The first start takes long again: shaders are translated again for this version. It happens once. [Notes](https://github.com/ByBogdy/victory-bogdy/releases/tag/v1.1.0)

## What was new in v1.0.1

- **A fix update for V1.** It aims at the crashes reported on V1. Test PC (Ryzen 5 3600X + RX 9060 XT, 16 GB): one 23-minute session (about 18-20 min in the world), no GPU hang, normal exit, median 22.9 FPS. The in-world hang is not yet proven fixed with longer sessions.
- **In-world GPU hang on RDNA 4 and RDNA 2** (`device removed` / `device hung`): several shader and descriptor fixes target it. It is **not confirmed fixed yet**.
- **"Not responding" white window** while entering the world: the loading screen should now stay visible while pipelines are made.
- **Cards with up to 8 GB** get a smaller texture budget automatically when started with `scripts\PLAY_AMD.ps1` or the launcher, and the log names the real cause when the card is lost before a `WaterTarget` stop.
- Keeps the last complete save if the newest one is broken, keeps textures when a mip upload fails, and a new dark look for the F1 menu and F9 overlay.
- Crashing? See **[crashes and exit codes](docs/TROUBLESHOOTING.md#crashes-and-exit-codes-v1)** and report the last lines of `crashes.log`. [Notes](https://github.com/ByBogdy/victory-bogdy/releases/tag/v1.0.1)

## What's new in V1 (1.0.0)

- **V1 is the new recommended release**, the first stable one (developed as beta 23), in place of beta 22. New engine base (credits in `NOTICE.md` on `engine/v1`) with the VIctory Bogdy layer on top.
- **Series X by default**; **Series S** can be chosen in the launcher or in the F1 menu's picture mode.
- **Default F1 settings:** AMD FSR 4 upscaler, FSR frame generation and a 60 fps cap. Applied on the first start only, never over your own settings.
- **Much higher FPS:** on Series X, a median of about 19-21 real FPS against about 12.7 on beta 22 (one PC, short runs; an indication). 0 errors in the test runs.
- **Prepare the pipelines before you play** (launcher preparation step or `scripts\PREPARE_AMD.ps1`). The **first-ever start compiles in the game**: a black screen counts down; let it finish. Later starts are fast.
- AMD RDNA 4 fixes, PlayStation pads through SDL3, optional AMD Anti-Lag 2 and intro skip. Only a `znver2` build: Intel and older AMD stay on beta 22 generic. [Notes](https://github.com/ByBogdy/victory-bogdy/releases/tag/v1.0.0)

## What was new in beta.22

- **Beta 22 is the new recommended release** (marked *Release* in the launcher), in place of beta 21.
- **Sharper far trees (default):** the world detail distance now really reaches the game, at the game's own value, and the Series S texture and tree quality levels go up to 2.
- **More FPS in busy streets (default):** small far objects are left out, far cars use simpler models and grass casts no shadows. Adapted from VIctory-xmem, ReVictory-RDNA3 and ReVIctory ([credits](https://github.com/ByBogdy/victory-bogdy/blob/experiment/amd-preload/docs/PROVENANCE.md)).
- **F1 menu:** FPS limit, a mouse camera that can be switched off, INTERIOR LIGHT and the AMD FSR version (auto, 3.1 or 4).
- **Tip:** with a 12-16 GB card, try F1 → PICTURE → 1080p + FSR for much sharper far trees. On the test PC that picture ran at a 12.7 base FPS median.
- On Series S, far trees still look somewhat soft, and some textures may still flicker or load late. Not verified: 8 GB cards with the new quality levels, long sessions, NVIDIA and Intel, and the generic build in game.
- Worse on your PC, or out of memory? `-Experiment b21m` starts with the beta.21 values. [Notes](https://github.com/ByBogdy/victory-bogdy/releases/tag/v0.2.0-beta.22) · [audit 026](https://github.com/ByBogdy/victory-bogdy/blob/14a8204787cb2758d2dac3db342be4615f5b79a1/docs/reports/AUDIT_026_BETA22_SOURCE.md)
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

With Discord desktop open, a running game can show **BY BOGDY 6 PC EDITION** with the project logo. No account, bot token or setup is needed, and your Discord privacy settings apply. Turn it off in the F1 menu, with `-NoDiscordPresence` on the `PLAY_AMD.ps1` line or `VICTORY_DISCORD_PRESENCE=0`. [Details](https://github.com/ByBogdy/victory-bogdy/blob/experiment/amd-preload/docs/DISCORD_RICH_PRESENCE.md).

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
