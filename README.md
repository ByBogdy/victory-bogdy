# VIctory Bogdy

AMD-focused experimental compatibility project, built from source. Repository name: `victory-bogdy`.

**Current status:** early development. There is no validated playable build, 30 FPS result, FSR integration or frame-generation result. Successful compilation does not establish game compatibility.

Implemented here: CPU-aware dynamic-resolution control logic, frame-time statistics, reproducible source validation and publication safeguards. These components are tested in isolation; integration into a renderer remains pending. Local system-audit evidence and backups are kept outside this public source repository.

Reference runtimes under review:

- <https://github.com/DexNom/VIctory>
- <https://github.com/trustno1-coder/VIctory-NVIDIA>
- <https://github.com/stellarr-studio/kelvaroq>

Their code is not claimed as original work. Reuse must retain the relevant license, notices and pinned provenance. No game files, converted resources, machine identifiers or credentials belong in this repository.

## Development

Use the pinned Rust toolchain, then run `cargo test --workspace --locked` and `cargo fmt --all -- --check`. On Windows, `scripts/VALIDATE_SOURCE.ps1` also parses the PowerShell tools and checks publication hygiene. The published command-line arguments will follow implemented behavior only.

Every pushed change is checked by CI. A development commit is not automatically a stable release. Promotion requires comparable measurements of actual rendered frames and must not count generated frames as real FPS. See `docs/UPDATES.md`.

## Estado en español

Proyecto experimental para AMD. Todavía no existe una versión jugable verificada ni resultados de 30 FPS, FSR o generación de fotogramas. Los módulos de rendimiento están probados de forma aislada y pendientes de integrar en el motor. Los cambios se validan antes de publicarse y las mejoras se demostrarán con mediciones comparables.
