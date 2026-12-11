# VIctory Bogdy

<p align="center"><img src="site/logo.svg" alt="BY BOGDY logo" width="180" height="180"></p>

[![Source checks](https://github.com/ByBogdy/victory-bogdy/actions/workflows/validate.yml/badge.svg)](https://github.com/ByBogdy/victory-bogdy/actions/workflows/validate.yml) · [Español](README.es.md) · [Website](https://bybogdy.github.io/victory-bogdy/) · [Quick start](docs/QUICK_START.en.md) · [Discord](https://discord.gg/Q2qbVBvW9c)

VIctory Bogdy adapts the open-source VIctory console runtime for Windows x64. V2.1 offers paths for **AMD Radeon** and **NVIDIA GeForce**. Gameplay has been tested on AMD Radeon; the NVIDIA path is experimental and has not been tested on NVIDIA hardware. Use your own authorized game installation.

Independent community project under GPL-3.0-or-later. Not affiliated with or endorsed by any game publisher; all trademarks belong to their owners.

## Choose a download

| Download | When to use it |
| --- | --- |
| [**Launcher 1.4.1**](https://github.com/ByBogdy/victory-bogdy/releases/download/launcher-v1.4.1/VIctory-Bogdy-Launcher.exe) | Detects the GPU, verifies downloads and offers AMD/NVIDIA selection. It installs V2.1; a launcher update with full dependency repair for V2.1 will be a separate release. |
| [**Recommended · V2.1** · ZIP](https://github.com/ByBogdy/victory-bogdy/releases/download/v2.1.0/victory-bogdy-v2.1.0-windows-x64-x86-64-v3.zip) | AMD Radeon (gameplay tested) and NVIDIA GeForce (experimental, untested on NVIDIA hardware). Self-contained: the FSR, Direct3D 12 and SDL3 files are included, and the scripts download them again, checked against a pinned SHA-256, if one goes missing. Any Ryzen or Intel since Haswell. SHA-256 `a52d0c3ad9eb4ff156eb0585729b5eb98cf8ea40fee20b1e3b03c9da3c34d045`. |

Found a problem? [Report a bug](https://github.com/ByBogdy/victory-bogdy/issues/new?template=bug_report.yml) or [send a performance report](https://github.com/ByBogdy/victory-bogdy/issues/new?template=performance-report.yml).

V2.1 is the only recommended release. Older versions (V2.0, V1.8 and earlier) and betas stay on the releases page, marked as pre-releases; the launcher lists them under Betas: [all releases](https://github.com/ByBogdy/victory-bogdy/releases).

## Before you start

- Windows 10 or 11 (x64), PowerShell 7 and a DirectX 12 Ultimate graphics card with mesh shaders. The AMD path targets **Radeon RX 6000 (RDNA 2) or newer**. The NVIDIA path requires compatible hardware and remains experimental. The graphical launcher uses WebView2.
- Keep the complete game in its own folder. The launcher asks for that folder and your authorized BCPack tables file.
- **The first start prepares the shaders and takes a long time** (about 40 minutes on the test PC); later starts are quick. Let it finish.
- V2.1 ships the AMD FidelityFX DLLs, Microsoft's `D3D12Core.dll` and `SDL3.dll`. If one is missing (for example removed by an antivirus), `scripts\CHECK_DEPS_AMD.ps1` downloads it from its maker and checks a pinned SHA-256. Set `VICTORY_NO_AUTO_DEPS=1` to turn downloads off. The Visual C++ runtime DLLs are included; `START_PACKAGE.cmd` can offer to install PowerShell 7 with winget.

### First run with the launcher

1. Open `VIctory-Bogdy-Launcher.exe`. Under **Settings**, select the folder containing `game_scarlett_master.exe` and your BCPack tables file.
2. Under **Versions**, choose V2.1. The launcher checks the ZIP against GitHub’s SHA-256 digest and checks the extracted executable against `build-info.json`.
3. Open **My PC** to review the suggested picture mode, FSR quality and texture settings. Select **Apply** to use them.
4. Open **Play**, select the installed version and let the first shader and pipeline preparation finish (long, once). Choose AMD or NVIDIA. **Bogdy Menu (F2)** is optional: turn it on in the launcher.
5. Press **F1** in game to adjust the picture or frame generation. Save your game before choosing **Save and restart**. After exiting, open **Performance** to compare sessions.

### Manual setup with the ZIP

Extract the complete ZIP to a new folder (or double-click `JUGAR.cmd` / `PLAY.cmd`, which asks for the game folder once). From that folder, in PowerShell 7, prepare once and then play:

```powershell
pwsh -NoProfile -File .\scripts\PREPARE_AMD.ps1
pwsh -NoProfile -File .\scripts\PLAY_AMD.ps1
```

On a clean PC `PREPARE_AMD.ps1` has nothing to prepare until the game has started once; the first start then prepares the shaders inside the game. Details in the [quick start](docs/QUICK_START.en.md).

To verify the V2.1 archive, run this in your download folder and compare the result with `a52d0c3ad9eb4ff156eb0585729b5eb98cf8ea40fee20b1e3b03c9da3c34d045`.

```powershell
Get-FileHash .\victory-bogdy-v2.1.0-windows-x64-x86-64-v3.zip -Algorithm SHA256
```

## Performance on the test PC

Components, Windows and AMD Adrenalin settings: **[test PC](docs/TEST_PC.md)**. Sustained 30 base FPS remains an open goal. Numbers below are from one PC (Ryzen 5 3600X + RX 9060 XT, 2560x1440, FSR 4.1), with few windows in the dense zones; they are not a promise for other PCs.

| Zone (draw calls) | V2.0 | V2.1 |
| --- | --- | --- |
| Light | 27.6-31.2 | 32.8 |
| Medium | 23.7-25.0 | 28.3 |
| Dense | 19.5-20.8 | 25.2 (few windows) |
| 8,000+ | 17.1-17.3 | 19.6 (few windows; other runs 18.6-22.6) |
| Graphics memory peak | 94-95% | 65% |

## What is new in V2.1

- **Less CPU work:** per-thread queues, a dedicated main thread, larp ports (#4169, #4371, #4448, #5409, #4620), vodka CPU ports and libdeflate. About 170 frames over 50 ms against 875-1,355 for V2.0 in comparable runs; 0 hangs and 0 errors in the tests (longest stable run 22 minutes).
- **AMD-only shader improvements** (framepace #154, #155, #157), measured by their author on RDNA3 and not by the author on RDNA4; we saw no visual issues. **VRAM control**, HDR10, FSR 4.1 with frame generation.
- **Automatic dependency check** and a self-contained ZIP. Bogdy Menu (F2) stays optional through the launcher.
- NVIDIA stays a separate experimental path, untested on NVIDIA hardware; see [NVIDIA testing](https://github.com/ByBogdy/victory-bogdy/blob/engine/v1/docs/NVIDIA-TESTING.md).
- **Known issue:** far-distance vision looks blurry, especially trees, and roads at speed can look blurry in patches. We investigated streaming, sampler bias, render resolution and detail distances without a fix yet and keep working on it. See [V2.1 notes](docs/releases/v2.1.0.md) and [the known issue](docs/TROUBLESHOOTING.md).
- [Send a performance report](https://github.com/ByBogdy/victory-bogdy/issues/new?template=performance-report.yml) with your hardware, settings, and a sanitized log.

## What was new in V2.0

- AMD and experimental NVIDIA paths, live keyboard and controller prompts, configurable vehicle camera centering and the optional AMD **Nitidez** profile. [Notes](docs/releases/v2.0.0.md)

## What is new in V1.8

- **Automatic HDR**: HDR10 when Windows shows the display in HDR, otherwise SDR; turn it off in F1 or in the launcher. Black screen fixed.
- **Quality picture mode** (native, F1 `native` choice): much sharper, costs about 6 FPS in mid zones. Default stays Performance (AMD FSR).
- **Automatic VRAM saving on 8 GB cards or less** (peak about 3 GB lower).
- **FPS mode** in F1 (off by default), more stability (larp ports), and the launcher's Play choices now reach the game.
- FPS are the same as V1.7: in a very dense city the title's main thread on the CPU is the limit.

## What is new in V1.7

- Optional Intel XeSS frame generation (AMD FSR stays the default); choose it in F1 or in the launcher, it applies at the next start.
- AMD-only F1 menu: no NVIDIA options.
- Less CPU while shaders are prepared (larp #4434 port).

## What is new in V1.6

- **Far fewer stutters.** The title's threads have a priority cap (on by default): in a 4-minute test only 2% of frames went over 50 ms, against 13-28% in the other variants tried.
- **Longer detail distance.** The object detail distance goes from 0.75 to 1.5, so trees, objects and characters appear farther away. It costs some FPS in empty streets; change it in the F1 menu ("Object detail distance").
- **More FPS in dense traffic.** About 20 FPS at 6,000-8,000 objects a frame against 15 in V1.5. Measured in a 10-minute session (RX 9060 XT + Ryzen 5 3600X, max quality, ray tracing, FSR 4 quality and frame generation): 26.4 / 23.2 / 20.5 / 19.0 FPS at 2,500-4,500 / 4,500-6,000 / 6,000-8,000 / over 8,000 objects (V1.5: 25.1 / 22.3 / 15.0 from other sessions, so the comparison is approximate).
- Less CPU (cheaper waits, much faster audio reverb), larp fixes (#687, #1256, #3986, #1434, water shader) and larp-amd fixes (compiler guard, memory reservation, tile order, phone photo copies). In the launcher V1.6 and V1.5 are both under Releases. [Notes](https://github.com/ByBogdy/victory-bogdy/releases/tag/v1.6.0)

## What was new in V1.5

- **Smoother frame generation.** RX 9000 cards use AMD's own FSR 4 frame generation swap chain by default: frames shown late drop from 5-6 a second to 0.
- **Fewer stutters.** Frames over 100 ms go from 0.9% to about 0.2%.
- **Less graphics card memory.** About 16,500 unused pipeline variants are no longer kept (1.2 to 1.5 GB less), and textures are released gradually instead of all at once.
- **Measured** at max quality with ray tracing, FSR 4 quality and FSR frame generation at 1440p (RX 9060 XT + Ryzen 5 3600X): 24-25 FPS in light scenes (V1.4: 22.2) and 22-23 in medium ones (V1.4: 18.8); very dense traffic is similar to V1.4.
- Memory and ray tracing fixes ported from larp (#3700, #3571, #3568, #3569, #3629, #2282, #3033, #3043) and Bogdy Menu 0.3.0 (F2) with the new logo. [Notes](https://github.com/ByBogdy/victory-bogdy/releases/tag/v1.5.0)

## What was new in V1.4

- **More FPS in traffic.** The object detail distance now holds (the game reset it about 40 seconds in) and is 0.75 by default: about 2,000 fewer objects a frame. Pick 0.85, 0.9, 1 or more in F1 to see further.
- **Less CPU work** sending work to the graphics card (joined submissions, removed waits).
- **Frame generation fixed:** no more flicker with FSR and much steadier frame pacing.
- **Measured** in the same traffic area: 19.0 FPS average and p10 14.6, against 16.5 and 12.9 on V1.3; 1 to 4 FPS more at the same number of objects.
- The first start can take long while shaders are prepared. It happens once. [Notes](https://github.com/ByBogdy/victory-bogdy/releases/tag/v1.4.0)

## What was new in V1.3

- **Textures.** They unpack faster (AVX2; about 1.6 times faster in an isolated benchmark) and texture reads that could come out wrong are fixed.
- **Trees and small props** no longer build up in front of you: we stopped forcing the settings that caused it.
- **Picture and crash fixes** from larp and larp-amd. Shadows and reflections start at medium (raise them in F1). F1 adds 120 and unlimited FPS caps.
- **FPS: about the same as V1.2.** One session of about 7 minutes: median 24.1 FPS, p10 19.5, in a heavier scene than the V1.2 session (25.5 and 20.8).
- The first start takes long again: shaders are translated again. It happens once. [Notes](https://github.com/ByBogdy/victory-bogdy/releases/tag/v1.3.0)

## Troubleshooting and reporting an issue

**[All common errors and fixes](docs/TROUBLESHOOTING.md)** · [Security](SECURITY.md)

| Symptom | What to check |
| --- | --- |
| The executable prints help and closes | Start the game from the launcher or with `scripts\PLAY_AMD.ps1` from the complete ZIP. |
| "Missing DLLs" when starting V2.1 | The ZIP includes them and `scripts\CHECK_DEPS_AMD.ps1` downloads a missing one (pinned SHA-256). If it cannot (offline, `VICTORY_NO_AUTO_DEPS=1`), extract the complete ZIP again. For V2.0, update to Launcher 1.4.1. |
| Far-distance blur, trees appear late | Known and not fixed in V2.1; see [Troubleshooting](docs/TROUBLESHOOTING.md). |
| Textures are missing or an external tables error appears | Check that your BCPack file is readable and that Settings or `VICTORY_BCPACK_TABLES` points to the file. |
| The executable does not match the manifest | Extract the same release ZIP into an empty folder. Keep its executable and manifest together. |
| The screen stays black on the first ray-tracing start | Compiling ray-tracing shaders can take several minutes. Ray tracing is experimental and uses additional VRAM. |
| Thin lines flicker in cutscene letterbox bars | Try the `fg-bars` experiment and compare the same sequence. |

When reporting a regression, include the version, area or cutscene, picture mode, FSR quality and whether frame generation or ray tracing was enabled. Add your CPU, GPU, driver version and the exact error message, if present. Under **Performance**, you can review and copy a report before submitting it. Keep personal paths and game files private. [Open an issue](https://github.com/ByBogdy/victory-bogdy/issues) · [Quick start guide](docs/QUICK_START.en.md)

The first cutscene can stutter. On the test PC, the CPU thread preparing GPU submissions still limits performance, and some frames take over 100 ms.

## Discord Rich Presence

With Discord desktop open, a running game can show **BY BOGDY 6 PC EDITION** with the project logo. No account, bot token or setup is needed, and your Discord privacy settings apply. Turn it off in the F1 menu, with `-NoDiscordPresence` on the `PLAY_AMD.ps1` line or `VICTORY_DISCORD_PRESENCE=0`. [Details](https://github.com/ByBogdy/victory-bogdy/blob/experiment/amd-preload/docs/DISCORD_RICH_PRESENCE.md).

## Build from source

The current engine is on the [`engine/v1`](https://github.com/ByBogdy/victory-bogdy/tree/engine/v1) branch; `main` holds this README and an older runtime snapshot.

```powershell
git clone --branch engine/v1 https://github.com/ByBogdy/victory-bogdy.git
Set-Location -LiteralPath ./victory-bogdy
pwsh -NoProfile -File ./scripts/BUILD_AMD.ps1 -CpuTarget znver2   # or -CpuTarget generic
```

Requires the pinned Rust 1.98.1 toolchain, Microsoft C++ Build Tools and the Windows SDK. [Build guide](https://github.com/ByBogdy/victory-bogdy/blob/experiment/amd-preload/docs/BUILD_GUIDE.md).

## Documentation

[Project status](https://github.com/ByBogdy/victory-bogdy/blob/experiment/amd-preload/docs/PROJECT_STATUS.md) · [Verified tests](https://github.com/ByBogdy/victory-bogdy/blob/experiment/amd-preload/docs/TEST_RESULTS.md) · [Changelog](https://github.com/ByBogdy/victory-bogdy/blob/experiment/amd-preload/CHANGELOG.md) · [Audits](https://github.com/ByBogdy/victory-bogdy/tree/experiment/amd-preload/docs/reports) · [Provenance](https://github.com/ByBogdy/victory-bogdy/blob/experiment/amd-preload/docs/PROVENANCE.md)

## Credits, licence and privacy

GPL-3.0-or-later. The original runtime and every reused contribution keep their upstream authorship and licences: [provenance](https://github.com/ByBogdy/victory-bogdy/blob/experiment/amd-preload/docs/PROVENANCE.md) · [third-party notices](https://github.com/ByBogdy/victory-bogdy/blob/experiment/amd-preload/docs/THIRD_PARTY_NOTICES.md). Releases contain no game assets, SDK DLLs, codec tables, caches, saves, private logs, machine identifiers or credentials. The runtime does not grant or assert a game licence.

Community: **https://discord.gg/Q2qbVBvW9c**
