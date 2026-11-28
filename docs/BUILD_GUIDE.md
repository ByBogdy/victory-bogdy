# Experimental runtime — installation, building and testing

## Current alpha / Estado actual

The Windows x64 runtime compiles from source. The initial local tests successfully inspected the authorized title executable and prepared/mapped/bound its imports with zero unresolved imports, without executing title code. **Gameplay, rendered frames, FSR and 30 FPS are not verified.**

El `.exe` ya compila y ha superado la inspección y el enlace del ejecutable local con cero imports sin resolver. La prueba aún no ha ejecutado el juego. Es una alpha de diagnóstico, no una versión jugable verificada.

## Install a published package

1. Download the complete ZIP from [Releases](https://github.com/ByBogdy/victory-bogdy/releases), and extract it to a new folder you own.
2. Keep `victory-amd.exe`, `PLAY_AMD.cmd`, `scripts/PLAY_AMD.ps1`, `build-info.json`, LICENSE and the third-party notices together.
3. Install PowerShell 7 for the launcher. The initial CPU-specific binary targets Zen 2 (`znver2`) on Windows x64. A different CPU can use a source build with `-CpuTarget generic`.
4. Use only an installation you are authorized to access. No game content or proprietary DLL is supplied.
5. For a diagnostic inspection before launch, run:

```powershell
pwsh -NoProfile -ExecutionPolicy RemoteSigned -File ./scripts/PLAY_AMD.ps1 -InspectOnly
```

The script asks for the local game folder if none is configured. To attempt startup, open `PLAY_AMD.cmd` and supply the folder when prompted, or invoke the same PowerShell script without `-InspectOnly`. This first alpha may fail at unsupported licensing, codec or rendering operations. Do not assume a menu proves gameplay performance.

El ZIP se extrae en una carpeta nueva. `PLAY_AMD.cmd` solicita la instalación local y conserva los registros en el perfil privado del usuario. Para probar primero solo la inspección, utiliza el comando anterior. No cambies archivos originales ni descargues otro juego para esta prueba.

## Build the application

Use the [toolchain prerequisites](INSTALLATION.md), then:

```powershell
pwsh -NoProfile -ExecutionPolicy RemoteSigned -File ./scripts/BUILD_AMD.ps1 -Diagnostic
pwsh -NoProfile -ExecutionPolicy RemoteSigned -File ./scripts/BUILD_AMD.ps1 -CpuTarget znver2
```

The script builds the `victory-amd` binary in the imported runtime workspace using the committed lockfile. It sets compiler flags for that process only, remaps source/registry/toolchain paths, restores inherited environment values, and writes each artifact set to a fresh folder under `build/artifacts/`. Build logs stay local. The manifest records source commit, dirty status, target, toolchain, CPU target, binary SHA-256 and verification limits. It does not contain personal paths.

No table file, game installation or FidelityFX SDK is required for compilation. Runtime dependencies are fetched through Cargo as locked source packages. MSVC and Windows SDK are prerequisites, not silently installed by this script.

## Important runtime limits

- The inherited BCPack binary data is not embedded or redistributed. `VICTORY_BCPACK_TABLES` can identify an externally supplied authorized table file; the parser validates its structure. Without it, BCPack decoding reports an error. The project does not provide a download source for unverified data.
- The original unconditional game-ownership assertion was removed. The current offline store interface returns no active entitlement. A supported verification provider remains a technical dependency; changing the project's name cannot establish game ownership.
- The inherited FidelityFX upscaler bridge is not configured or visually verified here. No FSR/Frame Generation mode is advertised as working. The inherited 4K display preset is not a verified 1080p integration.
- Dynamic-resolution policy is not connected to GPU timestamps or renderer resource resizing yet.
- No gameplay FPS, GPU temperature or stability result is inferred from successful binding.

## Logs and original files

The launcher preserves process environment values and does not change global Windows settings. It uses a private `VIctoryBogdy` directory under Local AppData for caches, persistent data and logs. Raw logs can include file paths, addresses or title details; review and sanitize before sharing. There is no automatic raw-log upload.

## Publish a tested experimental build — maintainers

Commit reviewed source, verify the exact commit's independent CI, then build from that clean commit. Use a fresh prerelease tag and reviewed notes:

```powershell
pwsh -NoProfile -ExecutionPolicy RemoteSigned -File ./scripts/PUBLISH_RELEASE.ps1 -BuildDirectory ./build/artifacts/BUILD_FOLDER -Tag v0.1.0-alpha.1 -NotesFile ./docs/releases/v0.1.0-alpha.1.md
```

`BUILD_FOLDER` is the actual unique artifact folder printed by the build command. GitHub CLI must be installed/authenticated; portable installations can be supplied with `-GitHubCli`. The publisher rejects dirty/mismatched source, a changed binary hash or non-passing independent CI. It packages only the application, launcher, manifest and license/notice material. PDBs, build logs, game files and private settings are excluded. Uploads are prereleases, not stable gameplay claims.
