# Automatic local shader and pipeline preparation

Available in `experiment/amd-preload` source and matching experimental packages; older alpha.1 packages do not contain these helpers. Community: https://discord.gg/Q2qbVBvW9c.

Extract a matching complete ZIP with victory-amd.exe, PLAY_AMD.cmd, PREPARE_AMD.cmd, scripts/, build-info.json and license notices. PowerShell 7 is required. Open PLAY_AMD.cmd and enter the authorized game **directory** containing game_scarlett_master.exe. Preparation runs before the title. PREPARE_AMD.cmd prepares without launching. The first pass may take several minutes.

For a source build, use the exact application path printed by BUILD_AMD.ps1:

```powershell
$runtimeExe = Read-Host 'Full path to compiled victory-amd.exe'
$gameFolder = Read-Host 'Authorized local game directory'
./scripts/PREPARE_AMD.ps1 -Executable $runtimeExe -GameDirectory $gameFolder -Diagnostic
./scripts/PREPARE_AMD.ps1 -Executable $runtimeExe -GameDirectory $gameFolder
./scripts/PLAY_AMD.ps1 -Executable $runtimeExe -GameDirectory $gameFolder -SkipPreparation
```

The helper scans supported RPF, EXE, DLL, SGD5, DXBC, CSO and BIN carriers recursively up to 2 GiB per file. Larger archives are counted and excluded because the current decoder reads a file whole. Links are excluded/not followed. AdditionalPaths accepts other authorized local carriers/directories with the same limits. This is not universal resource extraction or texture preconversion; inaccessible or unsupported formats remain unsupported.

Content hashes eliminate duplicate containers. Translations are keyed by translator source/settings and host capabilities; incompatible/damaged entries are rebuilt. Full PSO states and shader references are recorded when the title creates pipelines. A later preparation replays known states in bounded subprocesses with persistent completion/failure records. Unknown first-use pipelines can still stall. Keep preparation and play on the same executable path for driver caching.

Private caches, input inventories and logs stay under Local AppData/VIctoryBogdy/amd-preload-v1 and are never uploaded automatically. No game-derived cache is distributed. The helper restores inherited process environment and changes no global Windows/driver settings. PLAY defaults to experimental Series S mode; pass -Console series-x for the prior console setting. CLI default remains Series X. -SkipPreparation skips only the offline pass, not recording. Output resolution and FPS still require observation.

Actual first development preparation: 25,701 containers cached, 203 unsupported, 380 seconds; zero PSOs on a fresh profile. The success counter includes reusable entries; exit 0 does not mean every shader is supported. See TEST_RESULTS.md and PROJECT_STATUS.md for pending checks. No FPS improvement, FSR or frame-generation result is claimed.

## Texture-wait comparison

`PLAY_AMD.ps1 -TextureNoWait` enables the imported nonblocking texture-refresh path. Compare with the same command without that switch, keeping executable path, cache, console, scene and preparation choice identical. No other NVIDIA profile setting or frame generation is enabled. Inspect texture correctness and stability as well as FPS; no speedup is measured yet. See [audit 002](reports/STARTUP_AUDIT_002.md).

Private `*.launch.json` files record the artifact hash/source manifest and experiment switch. A mismatched manifest is rejected; missing identity is unverified. Do not upload raw logs/metadata.

## Español

PLAY_AMD.cmd prepara automáticamente los shaders locales y pipelines ya registrados antes de iniciar la versión experimental. PREPARE_AMD.cmd permite hacerlo por separado. Indica la carpeta del juego; -Executable señala nuestro victory-amd.exe. Tras una prueba del título, la siguiente preparación aprovechará los estados gráficos nuevos que se hayan registrado. La caché permanece en cada PC, sin subir recursos del juego a GitHub. Se excluyen expresamente archivos de más de 2 GiB. El primer ensayo preparó 25.701 shaders y detectó 203 incompatibles; falta comprobar su efecto en gameplay.
