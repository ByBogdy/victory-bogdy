# VIctory Bogdy Launcher

A small Windows app (Tauri: Rust + WebView2) that installs, configures and starts this project's releases. Source: [`launcher/`](../launcher). Licence GPL-3.0-or-later. It never ships or downloads game files, texture tables or the AMD SDK.

## What it does

- **Versions:** lists this repository's GitHub releases in *Releases* (stable) and *Betas* (prereleases) tabs, or those already installed. Installing downloads the release's complete ZIP and keeps it only if its SHA-256 equals the digest GitHub publishes for that asset and if `victory-amd.exe` equals the SHA-256 in the release's `build-info.json`; archive entries that would leave the version's folder are refused. Versions go to `%LOCALAPPDATA%\VIctoryBogdy\launcher\versions\<tag>`. Versions are listed newest first by version number (beta.11 before beta.9); the newest carries a **LATEST** badge, and *Play* offers to install it when a newer version than the installed ones exists.
- **Settings:** the same choices as the in-game F1 menu (picture, AMD FSR quality, frame generation, texture filtering, FPS line, stats panel, fullscreen, mouse capture, English keyboard, Discord presence), written to the same file, `%LOCALAPPDATA%\VIctoryBogdy\amd-settings.txt`, with the same allow-list `scripts/PLAY_AMD.ps1` applies. **Test mode (advanced):** one of the chosen version's own comparison sets (`PLAY_AMD.ps1 -Experiment`), only those that version names; *None* plays normally. Also the game folder (checked for `game_scarlett_master.exe`), your BCPack tables file, texture room, VRAM reserve and skipping shader preparation. **Ray tracing (experimental)** (launcher 0.1.2, off by default): starts a version whose `PLAY_AMD.ps1` names the `rt-lite` set with `-Experiment rt-lite`, over the test mode (the settings page says so when both are chosen). Better light, shadows and reflections for about 5 FPS on the test PC. Its first two starts of each version prepare first, even with *skip shader preparation* on: the first prepares with the set's own switches, the second the ray tracing pipelines the first run recorded (a run without ray tracing never makes them, so the very first RT start on a PC can still show a dark start of about a minute while they are made). Picture **1440p (1080p scene) + AMD FSR (+FG)** (`1080p-fsr`): the Series X 1440p output with its 1080p scene upscaled by AMD FSR; frame generation as set below. Launcher 0.1.3 counts a ray tracing preparation only once it finishes, falls back to the plain picture when a PC FSR picture finds no FidelityFX SDK, and shows the chosen FSR quality in the F1 menu.
- **Play:** starts the chosen version's own `scripts/PLAY_AMD.ps1` through the installed PowerShell 7 (found by absolute path, never from the current folder), in a console of its own, exactly as the release's `.cmd` launchers do.
- **News:** the newest notice the project posted to Discord. **Updates:** says when a newer launcher (`launcher-vX.Y.Z` release) exists, by version number, each time it opens.
- Links to the Discord community and this repository. Spanish and English.

## Install

1. Download `VIctory-Bogdy-Launcher.exe` from the [launcher release](https://github.com/ByBogdy/victory-bogdy/releases) (tag `launcher-v…`) and check its SHA-256 against the release notes (`Get-FileHash .\VIctory-Bogdy-Launcher.exe`).
2. Put it in any folder and open it. Windows SmartScreen may warn about a new unsigned program: *More info → Run anyway*. It needs Windows 10/11 with WebView2 (built into Windows 11) and [PowerShell 7](https://learn.microsoft.com/powershell/scripting/install/install-powershell-on-windows).
3. **Settings:** choose your authorized game folder and your BCPack tables file.
4. **Versions:** install a release or beta. **Play:** choose it and press PLAY. The first start of a version prepares its shaders and pipelines.

## Español

App de Windows que instala, configura y arranca las versiones del proyecto. Descarga `VIctory-Bogdy-Launcher.exe` de la release `launcher-v…` y comprueba su SHA-256. Si SmartScreen avisa: «Más información» → «Ejecutar de todas formas». En **Ajustes** elige la carpeta de tu juego y tus tablas BCPack (no se incluyen). En **Versiones** instala una release o beta: solo se guarda si su SHA-256 coincide con el que publica GitHub y el del EXE con su build-info.json. En **Jugar** pulsa JUGAR. Las versiones salen de la más nueva a la más antigua; si hay una más nueva que las instaladas, Jugar ofrece instalarla. Al abrirse avisa si hay un launcher más nuevo. En Ajustes, «Modo de prueba (avanzado)» activa un conjunto de comparación de la versión elegida; déjalo en «Ninguno» para jugar normal. Los ajustes son los mismos que el menú F1 y se guardan en el mismo archivo. Launcher 0.1.2: imagen «1440p (escena 1080p) + AMD FSR (+FG)» y, en Ajustes, «Ray tracing (experimental)», apagado por defecto: más calidad de luz, sombras y reflejos; cuesta unos 5 FPS. Usa el conjunto `rt-lite` de la versión (si lo tiene) y manda sobre el modo de prueba. Sus dos primeros arranques de cada versión preparan antes sus shaders y pipelines, aunque esté marcado «Saltar preparación»; el primer arranque con ray tracing en un PC puede verse oscuro alrededor de un minuto mientras se crean por primera vez. Launcher 0.1.3: una preparación de ray tracing solo cuenta cuando termina, si falta el SDK de FSR usa la imagen normal y el menú F1 muestra tu calidad de FSR. Necesitas tu propia copia autorizada del juego y PowerShell 7.

## Build from source

```powershell
Set-Location launcher
npm ci
npx tauri build --no-bundle   # launcher\src-tauri\target\release\victory-bogdy-launcher.exe
```

Requires Rust (stable), Node.js 22 and the Microsoft C++ Build Tools.
