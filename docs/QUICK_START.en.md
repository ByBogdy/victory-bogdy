# Starting V2.1, step by step

**V2.1** ([notes](https://github.com/ByBogdy/victory-bogdy/releases/tag/v2.1.0)) is the recommended release. The AMD Radeon path has been tested in gameplay; the NVIDIA GeForce path is experimental and untested on NVIDIA hardware. Older versions stay on the releases page as pre-releases.

You need Windows 10 or 11 x64, PowerShell 7, the x64 Visual C++ Redistributable, a CPU with AVX2/BMI2/FMA (any Ryzen, or Intel since Haswell), a compatible DirectX 12 graphics card, your authorized local game installation and the required external data. The download does not include the game or the BCPack tables. It does include the AMD FSR DLLs, Microsoft's `D3D12Core.dll`, `SDL3.dll` and the Visual C++ runtime DLLs. Working on the maintainer's PC does not establish compatibility with every system.

## Easiest: the launcher

1. Download [Launcher 1.4.1](https://github.com/ByBogdy/victory-bogdy/releases/download/launcher-v1.4.1/VIctory-Bogdy-Launcher.exe) ([notes](https://github.com/ByBogdy/victory-bogdy/releases/tag/launcher-v1.4.1)). An older launcher updates itself; if it does not, download it again from that link.
2. Open `VIctory-Bogdy-Launcher.exe`. Under **Settings**, select the folder containing `game_scarlett_master.exe` and your BCPack tables file.
3. Under **Versions**, install **V2.1**. The launcher checks the ZIP's SHA-256 and the extracted executable against `build-info.json`. Launcher 1.4.1 does not repair missing files of V2.1 by itself; the V2.1 scripts do (see step 2 of the manual setup). A launcher update with full repair will be a separate release.
4. Open **My PC** to review the suggested settings for your PC and select **Apply** if you want them.
5. Open **Play**, select V2.1 and choose **AMD** or **NVIDIA** (the launcher detects your GPU). On AMD, select **Nitidez** to use the tested texture profile. **The first start prepares the shaders and takes a long time** (about 40 minutes on the test PC); later starts are quick. Let it finish. **Bogdy Menu (F2)** is optional: turn it on in the launcher.

In the game, **F1** opens the settings menu. Save in the game before choosing **Save and restart**.

## Manual setup with the ZIP

### 1. Download and extract the complete ZIP

[Download the V2.1 ZIP](https://github.com/ByBogdy/victory-bogdy/releases/download/v2.1.0/victory-bogdy-v2.1.0-windows-x64-x86-64-v3.zip). To verify it, run `Get-FileHash .\victory-bogdy-v2.1.0-windows-x64-x86-64-v3.zip -Algorithm SHA256` and compare with `a52d0c3ad9eb4ff156eb0585729b5eb98cf8ea40fee20b1e3b03c9da3c34d045`.

Right-click the ZIP → **Extract all** into a new folder such as `C:\VIctory-Bogdy`. These files must stay together:

```text
C:\VIctory-Bogdy\
    victory-amd.exe
    build-info.json
    SDL3.dll
    D3D12\D3D12Core.dll, fsr\*.dll, msvcp140.dll, vcruntime140*.dll
    LICENSE, NOTICE.md, README.md, licenses\
    JUGAR.cmd, PLAY.cmd, PREPARAR.cmd
    scripts\
        default-settings.ini
        PLAY_AMD.ps1
        PREPARE_AMD.ps1
        CHECK_DEPS_AMD.ps1
        START_PACKAGE.cmd
```

`victory-amd.exe` is a command-line runtime. With no arguments it prints help and exits with code 2; double-clicking it can make the console disappear immediately. Start it with the launcher or `PLAY_AMD.ps1`.

### 2. The AMD FSR and Microsoft DLLs (included, repaired automatically)

The V2.1 ZIP includes them. If one goes missing (for example an antivirus removes it), `PLAY_AMD.ps1` and `PREPARE_AMD.ps1` run `scripts\CHECK_DEPS_AMD.ps1`, which downloads only the missing file from its maker and checks a pinned SHA-256 before using it. Set `VICTORY_NO_AUTO_DEPS=1` to turn downloads off. They must sit beside `victory-amd.exe`:

```text
C:\VIctory-Bogdy\
    victory-amd.exe
    fsr\
        amd_fidelityfx_loader_dx12.dll
        amd_fidelityfx_upscaler_dx12.dll
        amd_fidelityfx_framegeneration_dx12.dll
    D3D12\
        D3D12Core.dll
```

- **AMD FSR:** the three signed DLLs of the official AMD FidelityFX SDK, from [`Kits/FidelityFX/signedbin`](https://github.com/GPUOpen-LibrariesAndSDKs/FidelityFX-SDK/tree/7539ae8b6568ad29ed78a753404351daf3b5cca7/Kits/FidelityFX/signedbin).
- **Microsoft D3D12Core:** DirectX Agility SDK 1.620.2, NuGet package [Microsoft.Direct3D.D3D12 1.620.2](https://www.nuget.org/packages/Microsoft.Direct3D.D3D12/1.620.2). Download the package, rename the `.nupkg` to `.zip`, extract it and copy `build/native/bin/x64/D3D12Core.dll`.

### 3. Install the Visual C++ Redistributable and PowerShell 7

Install the [x64 Visual C++ Redistributable](https://learn.microsoft.com/cpp/windows/latest-supported-vc-redist) and [PowerShell 7 from Microsoft](https://learn.microsoft.com/powershell/scripting/install/install-powershell-on-windows). Windows PowerShell 5.1 is a different version.

### 4. Keep the complete game in its own folder

Keep the original executable and its name. Your existing installation can stay where it is, for example:

```text
D:\Games\Title\
    game_scarlett_master.exe
    ... all other original game files and folders ...
```

Copying only the game's EXE into the runtime folder does not make a complete game installation.

### 5. Set your BCPack tables file and play

You need a compatible, authorized table file you already have. This project neither includes it nor supplies a download link. Textures requiring BCPack cannot decode without it.

Right-click an empty area inside `C:\VIctory-Bogdy` → **Open in Terminal** (or run `Set-Location -LiteralPath 'C:\VIctory-Bogdy'`). Replace the example with your real table-file path:

```powershell
$env:VICTORY_BCPACK_TABLES = 'D:\My data\bcpack-tables.bin'
pwsh -NoProfile -File .\scripts\PLAY_AMD.ps1
```

The variable belongs to that terminal; repeat both commands after opening a new one. At `Folder containing your authorized local game installation`, enter the folder containing `game_scarlett_master.exe` (for example `D:\Games\Title`), not the EXE itself or `C:\VIctory-Bogdy`.

The first start prepares shaders and **takes a long time** (about 40 minutes on the test PC); later starts are quick. On a clean PC `PREPARE_AMD.ps1` has nothing to prepare until the game has started once, so the first start prepares them inside the game. Exclude preparation and initial loading from FPS comparisons.

## Troubleshooting

- **PLAY_AMD.ps1 … is not digitally signed:** almost always the source code was downloaded with **Code → Download ZIP** (the folder is named `victory-bogdy-main` and has no `victory-amd.exe`, so it cannot start the game). Download the release ZIP or use the launcher. If the release ZIP shows it: right-click the ZIP → **Properties** → **Unblock** → OK, and extract it again into a new folder. There is no need to change Windows' execution policy.
- **PowerShell 7 is required:** install PowerShell 7 and reopen the terminal.
- **Missing DLLs:** the AMD FSR DLLs or `D3D12Core.dll` are not beside `victory-amd.exe`. Run `scripts\PLAY_AMD.ps1` again (it downloads the missing file, checked against a pinned SHA-256), or extract the complete ZIP again. For V2.0, update to Launcher 1.4.1. If the game does not start at all, also install the x64 Visual C++ Redistributable.
- **The required local title executable is missing:** check the folder entered in step 5 and keep the original filename.
- **external format tables are not configured / cannot read configured external format tables:** check the BCPack file in the launcher **Settings** or the `VICTORY_BCPACK_TABLES` variable from step 5.
- **Selected runtime does not match its build manifest:** extract the complete ZIP into a new folder, keeping its EXE and `build-info.json` together.
- For other failures, [report a bug](https://github.com/ByBogdy/victory-bogdy/issues/new?template=bug_report.yml) with the **exact error/code**, CPU, GPU, driver and Windows version. For FPS results, [send a performance report](https://github.com/ByBogdy/victory-bogdy/issues/new?template=performance-report.yml). Keep raw logs, saves and personal paths private.

Download only from the official releases page; there is no official installer that includes the game.

## Optional Discord presence

With Discord desktop open, title execution automatically requests BY BOGDY 6 PC EDITION and the logo asset. No bot, token or application setup is required for players. Discord privacy/activity settings apply. [Details](DISCORD_RICH_PRESENCE.md).
