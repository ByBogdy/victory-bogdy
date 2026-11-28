# VIctory Bogdy

[![Validación](https://github.com/ByBogdy/victory-bogdy/actions/workflows/validate.yml/badge.svg)](https://github.com/ByBogdy/victory-bogdy/actions/workflows/validate.yml)
[![Discord](https://img.shields.io/badge/comunidad-Discord-5865F2)](https://discord.gg/Q2qbVBvW9c)

Proyecto experimental para Windows x64 orientado a hardware AMD, corrección gráfica, rendimiento medido y compilación desde fuentes.

**Alpha experimental del runtime.** Compila y llega a menús/cargas, donde se observaron unos 30 FPS. Después aparecen parones graves y no se ha verificado gameplay sostenido. FSR y generación de fotogramas siguen sin validar. [Primer informe real](docs/reports/STARTUP_AUDIT_001.md).

## Descargar la build

Las builds publicadas están en [GitHub Releases](https://github.com/ByBogdy/victory-bogdy/releases). Descarga el ZIP completo, con ejecutable, lanzador, manifiesto y avisos de licencia. La primera build se compila para Windows x64 y Zen 2 (`znver2`). Consulta la [guía del runtime](docs/BUILD_GUIDE.md) antes de probarla.

Las tablas BCPack no se incluyen y el runtime no concede una licencia activa del juego automáticamente. Estas limitaciones pueden impedir el arranque o la decodificación de texturas. No se distribuyen archivos del juego.

## Instalación actual

Instala [Git](https://git-scm.com/downloads/win), [Rust mediante rustup](https://rust-lang.org/tools/install/) y [Microsoft C++ Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/) con componentes C++ x64 y Windows SDK. Los scripts requieren PowerShell 7.

```powershell
git clone https://github.com/ByBogdy/victory-bogdy.git
Set-Location -LiteralPath ./victory-bogdy
rustup toolchain install 1.98.1 --profile minimal --component rustfmt --component clippy
cargo test --workspace --locked
cargo build --workspace --release --locked
```

Esos comandos compilan la biblioteca de rendimiento. Para crear la aplicación:

```powershell
pwsh -NoProfile -ExecutionPolicy RemoteSigned -File ./scripts/BUILD_AMD.ps1 -CpuTarget znver2
```

El ejecutable y su manifiesto se guardan en una carpeta única bajo `build/artifacts/`. La compilación no requiere archivos del juego. [Guía del runtime](docs/BUILD_GUIDE.md) · [Instalación del entorno](docs/INSTALLATION.es.md).

## Estado comprobado

- Estadísticas de frametime, FPS reales y mínimos del 1% y 0,1%.
- Control de resolución con suavizado, histéresis y protección cuando limita la CPU, probado de forma aislada.
- Evaluación de mejoras con al menos tres pruebas comparables.
- Cinco pruebas unitarias, formato, lint y control de archivos publicables.
- Subida de commits tras validación, comprobaciones independientes en Actions y avisos en español e inglés.

Se ha integrado el runtime y backend D3D12 de DexNom con cambios documentados. La renderización real, FSR, shaders y texturas siguen pendientes de probar. Los diagnósticos del PC permanecen privados y no son benchmarks del juego.

[Estado](docs/PROJECT_STATUS.md) · [Pruebas](docs/TEST_RESULTS.md) · [Arquitectura](docs/ARCHITECTURE.md) · [Hoja de ruta](docs/ROADMAP.md) · [Cambios](CHANGELOG.md) · [Contribuir](CONTRIBUTING.md).

La regla de actualizar la documentación y GitHub después de las pruebas, registrando también fallos y limitaciones, queda guardada en [AGENTS.md](AGENTS.md).

## Licencia y comunidad

[GPL-3.0-or-later](LICENSE). Se conservan créditos y avisos del runtime de DexNom y sus autores originales; los cambios de Bogdy se identifican por separado. No se distribuyen archivos del juego, cachés, volcados ni credenciales. [Procedencia](docs/PROVENANCE.md) · [Avisos de dependencias](docs/THIRD_PARTY_NOTICES.md) · [Políticas](docs/LEGAL_AND_ASSETS.md).

**Discord del proyecto: https://discord.gg/Q2qbVBvW9c**.

## Dónde indicar la ruta de la build y del juego

| Ruta | Contenido correcto |
| --- | --- |
| Carpeta de la build | El ZIP completo extraído: `victory-amd.exe`, `PLAY_AMD.cmd`, `build-info.json` y carpeta `scripts/` |
| Parámetro `-Executable` | Nuestro `victory-amd.exe` compilado |
| Parámetro `-GameDirectory` | La carpeta del juego que contiene `game_scarlett_master.exe` |

No confundas los dos ejecutables: el lanzador recibe la carpeta del juego y localiza su ejecutable dentro. Para un ZIP de Releases, extrae todo junto y abre `PLAY_AMD.cmd`; te pedirá esa carpeta.

Para indicar ambas rutas manualmente, admitiendo espacios:

```powershell
$carpetaBuild = Read-Host 'Carpeta donde has extraído el ZIP completo de la build'
$carpetaJuego = Read-Host 'Carpeta que contiene game_scarlett_master.exe'
$ejecutableRuntime = Join-Path $carpetaBuild 'victory-amd.exe'
pwsh -NoProfile -ExecutionPolicy RemoteSigned -File (Join-Path $carpetaBuild 'scripts/PLAY_AMD.ps1') -Executable $ejecutableRuntime -GameDirectory $carpetaJuego
```

Si compilas desde fuentes, `BUILD_AMD.ps1` imprime `APPLICATION_BUILD=` con la carpeta exacta bajo `build/artifacts/`. Usa el `.exe` de esa carpeta en `-Executable` y el script `scripts/PLAY_AMD.ps1` de tu copia del código. Añade `-InspectOnly` si primero quieres inspeccionar sin ejecutar el juego. No uses literalmente un nombre de ejemplo. Los logs completos y las cachés permanecen privados.
