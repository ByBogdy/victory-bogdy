# VIctory Bogdy

**AMD preload experiment:** `experiment/amd-preload` adds automatic local shader preparation and recording/warmup of full graphics pipelines. First Radeon preparation: **25,701 shaders cached, 203 unsupported, 380 s; zero recorded PSOs initially**. This is not a gameplay FPS result. The older alpha package does not include the new helpers. [Automatic setup / Preparación automática](docs/SHADER_PREPARATION.md).

[![Source checks](https://github.com/ByBogdy/victory-bogdy/actions/workflows/validate.yml/badge.svg)](https://github.com/ByBogdy/victory-bogdy/actions/workflows/validate.yml)
[![License](https://img.shields.io/badge/license-GPL--3.0--or--later-blue)](LICENSE)
[![Discord](https://img.shields.io/badge/community-Discord-5865F2)](https://discord.gg/Q2qbVBvW9c)

AMD-focused experimental compatibility project for Windows x64, built from source, with reproducible development and measured performance.

[Español](README.es.md) · [Installation](docs/INSTALLATION.md) · [Architecture](docs/ARCHITECTURE.md) · [Verified tests](docs/TEST_RESULTS.md) · [Roadmap](docs/ROADMAP.md) · [Discord](https://discord.gg/Q2qbVBvW9c)

**Current status: experimental runtime alpha.** The application compiles and reaches menus/loading, where about 30 FPS was observed. Loading subsequently stalls severely; sustained gameplay and 30-real-FPS gameplay are not verified. No working FSR/Frame Generation result is claimed. [First startup audit](docs/reports/STARTUP_AUDIT_001.md).

The source includes a GPL-licensed runtime derived from DexNom/VIctory, with documented Bogdy changes, frame-time analysis and publication safeguards. CPU-aware resolution policy remains tested in isolation and is not connected to rendering. Private system-audit evidence and backups stay outside this repository.

## Experimental download

Use [GitHub Releases](https://github.com/ByBogdy/victory-bogdy/releases) for published application builds. Prefer the complete ZIP, which includes the executable, launcher, build manifest and required license notices. The initial Zen 2 build targets Windows x64 and `znver2`; use the source build's `generic` target for a different CPU.

This alpha is for startup diagnostics. External BCPack format tables are not embedded or distributed, and the runtime does not assert an active game entitlement. These limitations can prevent startup or texture decoding. No game files or proprietary DLLs are supplied. [Runtime installation](docs/BUILD_GUIDE.md).

Reference runtimes under review:

- <https://github.com/DexNom/VIctory>
- <https://github.com/trustno1-coder/VIctory-NVIDIA>
- <https://github.com/stellarr-studio/kelvaroq>

Their code is not claimed as original work. Reuse must retain the relevant license, notices and pinned provenance. No game files, converted resources, machine identifiers or credentials belong in this repository.

## Development

Install [Git](https://git-scm.com/downloads/win), [Rust through rustup](https://rust-lang.org/tools/install/) and [Microsoft C++ Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/) with the Windows SDK. The scripts use PowerShell 7.

```powershell
git clone https://github.com/ByBogdy/victory-bogdy.git
Set-Location -LiteralPath ./victory-bogdy
rustup toolchain install 1.98.1 --profile minimal --component rustfmt --component clippy
cargo test --workspace --locked
cargo build --workspace --release --locked
```

The commands above build and test the policy library. To compile the actual Windows application:

```powershell
pwsh -NoProfile -ExecutionPolicy RemoteSigned -File ./scripts/BUILD_AMD.ps1 -CpuTarget znver2
```

Application output and a build manifest are written to a unique folder under `build/artifacts/`. No game files are needed for compilation. A game installation is required only for inspection or launch tests. [Full build and runtime guide](docs/BUILD_GUIDE.md) · [Toolchain setup](docs/INSTALLATION.md).

| Component | Verified state |
| --- | --- |
| Frame-time statistics | Unit tested: real FPS, 1% and 0.1% lows |
| Dynamic-resolution policy | Tested in isolation; renderer integration pending |
| Benchmark promotion policy | Tested: repeated comparable trials and regression limits |
| Source and publication checks | Local validation and independent GitHub Actions |
| Community notifications | Separate Spanish and English messages after successful CI |
| Compatibility runtime / D3D12 backend | DexNom source integrated; build and loader binding passed; actual rendering not verified |
| FSR | Inherited upscaler bridge is unconfigured and unverified; no claimed 1080p integration |
| Frame Generation / playable 1080p at 30 real FPS | Not implemented or verified |

Every pushed change is checked by CI. A development commit is not automatically a stable release. Promotion requires comparable measurements of actual rendered frames and must not count generated frames as real FPS. See `docs/UPDATES.md`.

After every meaningful experiment, update the tested status, test record and changelog, including failed attempts. This rule is preserved in [AGENTS.md](AGENTS.md). [Contributing](CONTRIBUTING.md) · [Change history](CHANGELOG.md).

Source is licensed under [GPL-3.0-or-later](LICENSE). DexNom/VIctory and its upstream authors retain credit for the imported runtime; Bogdy's changes are identified separately. [Pinned provenance and credits](docs/PROVENANCE.md) · [Dependency notices](docs/THIRD_PARTY_NOTICES.md) · [Asset policies](docs/LEGAL_AND_ASSETS.md).

This independent community project is unaffiliated with Rockstar Games, Take-Two, Microsoft, AMD or the reference maintainers.

## Estado en español

Ya compila el runtime experimental y ha pasado la inspección y enlace del ejecutable local. El arranque, la jugabilidad, FSR y los FPS siguen sin verificar. Las builds se publican en Releases con su fuente, pruebas y limitaciones; no se incluyen archivos del juego ni diagnósticos privados.

[Instalación en español](docs/INSTALLATION.es.md) · **Discord: https://discord.gg/Q2qbVBvW9c**.

## Where to set the build and game paths

| Field | What it must point to |
| --- | --- |
| Extracted build folder | The folder containing `victory-amd.exe`, `PLAY_AMD.cmd`, `build-info.json` and `scripts/` from the release ZIP |
| `-Executable` | Our compiled `victory-amd.exe`, not the game's executable |
| `-GameDirectory` | Your authorized game folder containing `game_scarlett_master.exe`, not the path to that file itself |

For a release ZIP, extract everything together and open `PLAY_AMD.cmd`; it asks for the game directory. To supply both paths explicitly, including paths with spaces:

```powershell
$buildFolder = Read-Host 'Folder where you extracted the complete build ZIP'
$gameFolder = Read-Host 'Game folder containing game_scarlett_master.exe'
$runtimeExe = Join-Path $buildFolder 'victory-amd.exe'
pwsh -NoProfile -ExecutionPolicy RemoteSigned -File (Join-Path $buildFolder 'scripts/PLAY_AMD.ps1') -Executable $runtimeExe -GameDirectory $gameFolder
```

For a source build, `BUILD_AMD.ps1` prints `APPLICATION_BUILD=` followed by the real unique artifact folder. Use that folder to locate `victory-amd.exe`, and run the source checkout's `scripts/PLAY_AMD.ps1` with `-Executable` set to it. Do not pass a literal placeholder or the Cargo target directory. Add `-InspectOnly` for inspection without title execution. Caches and raw logs are kept privately, not in GitHub.
