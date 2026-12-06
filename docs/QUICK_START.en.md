# Starting beta.22, step by step

> **V1 (1.0.0) is now the recommended release:** see the [README](../README.md#whats-new-in-v1-100) and the [V1 notes](https://github.com/ByBogdy/victory-bogdy/releases/tag/v1.0.0). This guide is for beta.22.

You need Windows x64, PowerShell 7, compatible hardware, your authorized local game installation and the required external data. This experimental runtime download does not include the game, BCPack tables or AMD SDK. Working on the maintainer's PC does not establish compatibility with every system.

> **Easiest:** the [VIctory Bogdy Launcher](https://github.com/ByBogdy/victory-bogdy/blob/experiment/amd-preload/docs/LAUNCHER.md) ([0.4.1](https://github.com/ByBogdy/victory-bogdy/releases/tag/launcher-v0.4.1)) does steps 1, 4 and 5 for you, checks every download's SHA-256, prepares shaders on the first start of each mode and recommends settings for your PC (*My PC*). The steps below are the manual way.

## 1. Download and extract the complete ZIP

[Download the beta.22 ZIP](https://github.com/ByBogdy/victory-bogdy/releases/download/v0.2.0-beta.22/victory-bogdy-v0.2.0-beta.22-windows-x64-znver2.zip).

Right-click the ZIP → **Extract all**. Use a new folder such as `C:\VIctory-Bogdy`. Open the extracted folder; these files must stay together:

```text
C:\VIctory-Bogdy\
    victory-amd.exe
    PLAY_AMD_1440P.cmd
    PLAY_AMD_FSR.cmd
    PLAY_AMD.cmd
    PREPARE_AMD.cmd
    build-info.json
    scripts\
        PLAY_AMD.ps1
        PREPARE_AMD.ps1
        INSTALL_AMD_FSR.ps1
```

The separate `victory-amd.exe` asset is a command-line runtime. With no arguments it prints help and exits with code 2; double-clicking it can make the console disappear immediately. **Start with the full ZIP and the `.cmd` launcher.**

## 2. Keep the complete game in its own folder

Keep the original executable and its name. Your existing installation can stay where it is, for example:

```text
D:\Games\GTA6\
    game_scarlett_master.exe
    ... all other original game files and folders ...
```

Keep `victory-amd.exe` in `C:\VIctory-Bogdy`. Keep `game_scarlett_master.exe` with the rest of the game. Copying only the game's EXE into the runtime folder does not make a complete game installation.

## 3. Install PowerShell 7 and the AMD provider

Install [PowerShell 7 from Microsoft](https://learn.microsoft.com/powershell/scripting/install/install-powershell-on-windows). Windows PowerShell 5.1 is a different version.

Right-click an empty area inside `C:\VIctory-Bogdy` → **Open in Terminal**. If unavailable, open PowerShell and run `Set-Location -LiteralPath 'C:\VIctory-Bogdy'`. Then run:

```powershell
pwsh -NoProfile -File .\scripts\INSTALL_AMD_FSR.ps1
```

The installer fetches the pinned official AMD SDK and verifies identities/signatures. It uses VIctory Bogdy's local application data; copying those DLLs into the game directory is unnecessary.

## 4. Configure your external BCPack table file

You need a compatible, authorized table file you already have. This project neither includes it nor supplies a download link. Textures requiring BCPack cannot decode without it; the game EXE and AMD SDK do not replace it.

In the same terminal, replace this example with your actual table-file path:

```powershell
$env:VICTORY_BCPACK_TABLES = 'D:\My data\bcpack-tables.bin'
.\PLAY_AMD_FSR.cmd
```

This setting belongs to that terminal and its child process. Repeat these two commands after opening a new terminal. If the variable is already configured in your environment, you can open `PLAY_AMD_FSR.cmd` directly.

## 5. Enter the game directory when asked

At `Folder containing your authorized local game installation`, enter the directory containing the original executable:

```text
D:\Games\GTA6
```

Press Enter. Enter the folder containing `game_scarlett_master.exe`, rather than the EXE file itself or `C:\VIctory-Bogdy`.

First preparation can take time. The launcher prepares shaders and then attempts to start the game. Frame generation starts OFF. Exclude preparation and initial loading from FPS comparisons.

## Troubleshooting

- **PLAY_AMD.ps1 … is not digitally signed:** almost always the source code was downloaded with **Code → Download ZIP** (the folder is named `victory-bogdy-main` and has no `victory-amd.exe`, so it cannot start the game). Download the release ZIP or use the launcher. If the release ZIP shows it: right-click the ZIP → **Properties** → **Unblock** → OK, and extract it again into a new folder. There is no need to change Windows' execution policy.
- **PowerShell 7 is required:** install PowerShell 7 and reopen the terminal.
- **The required local title executable is missing:** check the directory in step 5 and retain the original filename.
- **AMD PC SDK is missing:** repeat step 3 from the extracted runtime directory.
- **external format tables are not configured / cannot read configured external format tables:** check the variable and file from step 4.
- **Selected runtime does not match its build manifest:** extract the complete ZIP into a new folder, keeping its EXE and `build-info.json` together.
- For other failures, report the **exact error/code**, CPU, GPU and Windows version. Keep raw logs, saves and personal paths private.

Beta.19 is experimental and targets `znver2`. Startup and performance on every CPU/GPU are unverified. `PLAY_AMD_1440P.cmd` gives the best picture on a 1440p screen; `PLAY_AMD_FSR.cmd` is the Series S + AMD FSR mode, and both prepare the same way. In the game, **F1** opens the AMD settings menu: save in the game before using "SAVE AND RESTART NOW". The maintainer's about 18 FPS in-world at 1440p without forest flicker is one local observation; prolonged stability, full image quality and save/reload remain pending. Download only from the official releases page; there is no official installer that includes the game.

## Optional Discord presence

With Discord desktop open, title execution automatically requests JUGANDO EN PC - GTA 6 BY BOGDY and the logo asset. No bot, token or application setup is required for players. Discord privacy/activity settings apply. [Details](DISCORD_RICH_PRESENCE.md).
