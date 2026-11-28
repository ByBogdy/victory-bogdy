# VIctory Bogdy

[![Validación](https://github.com/ByBogdy/victory-bogdy/actions/workflows/validate.yml/badge.svg)](https://github.com/ByBogdy/victory-bogdy/actions/workflows/validate.yml)
[![Discord](https://img.shields.io/badge/comunidad-Discord-5865F2)](https://discord.gg/Q2qbVBvW9c)

Proyecto experimental para Windows x64 orientado a hardware AMD, corrección gráfica, rendimiento medido y compilación desde fuentes.

**Todavía no hay una versión jugable.** Actualmente se pueden compilar y probar una biblioteca de rendimiento y las herramientas de desarrollo. No hay gameplay, FSR, generación de fotogramas ni FPS del juego verificados en este proyecto.

## Instalación actual

Instala [Git](https://git-scm.com/downloads/win), [Rust mediante rustup](https://rust-lang.org/tools/install/) y [Microsoft C++ Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/) con componentes C++ x64 y Windows SDK. Los scripts requieren PowerShell 7.

```powershell
git clone https://github.com/ByBogdy/victory-bogdy.git
Set-Location -LiteralPath ./victory-bogdy
rustup toolchain install 1.98.1 --profile minimal --component rustfmt --component clippy
cargo test --workspace --locked
cargo build --workspace --release --locked
```

El resultado actual es una biblioteca Rust, no un ejecutable jugable. No se necesitan archivos del juego para estas pruebas. [Instalación detallada, actualización y errores](docs/INSTALLATION.es.md).

## Estado comprobado

- Estadísticas de frametime, FPS reales y mínimos del 1% y 0,1%.
- Control de resolución con suavizado, histéresis y protección cuando limita la CPU, probado de forma aislada.
- Evaluación de mejoras con al menos tres pruebas comparables.
- Cinco pruebas unitarias, formato, lint y control de archivos publicables.
- Subida de commits tras validación, comprobaciones independientes en Actions y avisos en español e inglés.

La integración del runtime, backend gráfico, FSR, shaders y texturas sigue pendiente. Los diagnósticos y mediciones del PC permanecen privados y no son benchmarks del juego.

[Estado](docs/PROJECT_STATUS.md) · [Pruebas](docs/TEST_RESULTS.md) · [Arquitectura](docs/ARCHITECTURE.md) · [Hoja de ruta](docs/ROADMAP.md) · [Cambios](CHANGELOG.md) · [Contribuir](CONTRIBUTING.md).

La regla de actualizar la documentación y GitHub después de las pruebas, registrando también fallos y limitaciones, queda guardada en [AGENTS.md](AGENTS.md).

## Licencia y comunidad

[GPL-3.0-or-later](LICENSE). No se distribuyen archivos del juego, cachés, volcados ni credenciales. El código de las referencias conservará sus licencias y atribución cuando se integre; esta base inicial todavía no importa sus runtimes. [Procedencia](docs/PROVENANCE.md) · [Políticas](docs/LEGAL_AND_ASSETS.md).

**Discord del proyecto: https://discord.gg/Q2qbVBvW9c**.
