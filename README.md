# VIctory Bogdy

[![Source checks](https://github.com/ByBogdy/victory-bogdy/actions/workflows/validate.yml/badge.svg)](https://github.com/ByBogdy/victory-bogdy/actions/workflows/validate.yml)
[![License](https://img.shields.io/badge/license-GPL--3.0--or--later-blue)](LICENSE)
[![Discord](https://img.shields.io/badge/community-Discord-5865F2)](https://discord.gg/Q2qbVBvW9c)

AMD-focused experimental compatibility project for Windows x64, built from source, with reproducible development and measured performance.

[Español](README.es.md) · [Installation](docs/INSTALLATION.md) · [Architecture](docs/ARCHITECTURE.md) · [Verified tests](docs/TEST_RESULTS.md) · [Roadmap](docs/ROADMAP.md) · [Discord](https://discord.gg/Q2qbVBvW9c)

**Current status:** early development. There is no validated playable build, 30 FPS result, FSR integration or frame-generation result. Successful compilation does not establish game compatibility.

Implemented here: CPU-aware dynamic-resolution control logic, frame-time statistics, reproducible source validation and publication safeguards. These components are tested in isolation; integration into a renderer remains pending. Local system-audit evidence and backups are kept outside this public source repository.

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

This currently builds the `bogdy-performance` Rust library. No game installer or playable `victory-amd.exe` release is available yet. No game files are needed for these tests. [Complete installation, updating and troubleshooting](docs/INSTALLATION.md).

| Component | Verified state |
| --- | --- |
| Frame-time statistics | Unit tested: real FPS, 1% and 0.1% lows |
| Dynamic-resolution policy | Tested in isolation; renderer integration pending |
| Benchmark promotion policy | Tested: repeated comparable trials and regression limits |
| Source and publication checks | Local validation and independent GitHub Actions |
| Community notifications | Separate Spanish and English messages after successful CI |
| Compatibility runtime and graphics backend | Reference review and integration pending |
| FSR, Frame Generation and playable 1080p/30 FPS | Not implemented or verified in this project |

Every pushed change is checked by CI. A development commit is not automatically a stable release. Promotion requires comparable measurements of actual rendered frames and must not count generated frames as real FPS. See `docs/UPDATES.md`.

After every meaningful experiment, update the tested status, test record and changelog, including failed attempts. This rule is preserved in [AGENTS.md](AGENTS.md). [Contributing](CONTRIBUTING.md) · [Change history](CHANGELOG.md).

Source is licensed under [GPL-3.0-or-later](LICENSE). The reference runtimes have not been imported into this initial foundation. [Pinned provenance and credits](docs/PROVENANCE.md) · [Legal and asset policies](docs/LEGAL_AND_ASSETS.md).

This independent community project is unaffiliated with Rockstar Games, Take-Two, Microsoft, AMD or the reference maintainers.

## Estado en español

Proyecto experimental para AMD. Todavía no existe una versión jugable verificada ni resultados de 30 FPS, FSR o generación de fotogramas. Los módulos de rendimiento están probados de forma aislada y pendientes de integrar en el motor. Los cambios se validan antes de publicarse y las mejoras se demostrarán con mediciones comparables.

[Instalación en español](docs/INSTALLATION.es.md) · **Discord: https://discord.gg/Q2qbVBvW9c**.
