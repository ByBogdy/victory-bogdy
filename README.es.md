# VIctory Bogdy

[![Validación](https://github.com/ByBogdy/victory-bogdy/actions/workflows/validate.yml/badge.svg)](https://github.com/ByBogdy/victory-bogdy/actions/workflows/validate.yml) · [English](README.md) · [Comunidad en Discord](https://discord.gg/Q2qbVBvW9c)

**Versión experimental para Windows x64, centrada en AMD, del runtime de consola de código abierto VIctory (GPL-3.0-or-later)**, con el trabajo de upstream acreditado, releases trazables y mediciones publicadas. No incluye archivos del juego: necesitas tu propia instalación autorizada.

> Proyecto comunitario independiente, sin relación con Rockstar Games, Take-Two, Microsoft ni AMD. Todas las releases son prereleases experimentales.

## Descarga

| | |
| --- | --- |
| **Última: [v0.2.0-beta.7](https://github.com/ByBogdy/victory-bogdy/releases/tag/v0.2.0-beta.7)** | [ZIP completo (Windows x64, znver2)](https://github.com/ByBogdy/victory-bogdy/releases/download/v0.2.0-beta.7/victory-bogdy-v0.2.0-beta.7-windows-x64-znver2.zip) · código `4cc8ccb` · SHA-256 del EXE `c85b30b9…1079` · SHA-256 del ZIP `3fdc250d…7842` |
| Anteriores | [beta.6](https://github.com/ByBogdy/victory-bogdy/releases/tag/v0.2.0-beta.6) · [beta.5](https://github.com/ByBogdy/victory-bogdy/releases/tag/v0.2.0-beta.5) · [beta.4](https://github.com/ByBogdy/victory-bogdy/releases/tag/v0.2.0-beta.4) · [todas](https://github.com/ByBogdy/victory-bogdy/releases) |

**Descarga solo desde la página de releases de este repositorio.** No existe ningún instalador oficial que incluya el juego ni ningún "launcher" oficial de terceros. Circulan organizaciones de GitHub con nombres parecidos, vídeos y webs que ofrecen paquetes "completos": considéralos inseguros.

## Novedades de beta.7

- **Texturas:** las texturas pequeñas contiguas ya no se anulan entre sí (paredes negras en edificios lejanos) y las que el juego rellena tras las pantallas de carga se actualizan durante unos tres minutos en vez de 20 segundos, sin cargar el hilo que limita los FPS.
- **Shaders AMD:** los programas wave64 dan a todos los carriles el valor escalar de la ola tras una rama; una prueba nativa que fallaba en una RX 9060 XT ahora pasa, y la batería nativa completa de shaders no da fallos en esa tarjeta.
- **CPU:** una espera menos por envío al registrar escrituras de memoria.
- **Seguridad:** Discord se puede desactivar desde el lanzador, nunca se ejecuta PowerShell desde la carpeta de la release y el upscaler de AMD se verifica por SHA-256.

**Observado (una sesión, Zen 2 de 6 núcleos + RX 9060 XT):** el probador ve texturas claramente mejores y sin bugs; la calidad general todavía no es completa. Cinemáticas 22–26 FPS reales; en el mundo unos 19–20 con carga normal y 14–18 en zonas pesadas. Detalles: [notas de la release](https://github.com/ByBogdy/victory-bogdy/releases/tag/v0.2.0-beta.7) · [auditoría 011](https://github.com/ByBogdy/victory-bogdy/blob/experiment/amd-preload/docs/reports/GAMEPLAY_AUDIT_011.md) · [auditoría 010](https://github.com/ByBogdy/victory-bogdy/blob/experiment/amd-preload/docs/reports/AUDIT_010_BETA7_SOURCE.md).

## Requisitos

- Windows 10/11 x64, una GPU D3D12 con Shader Model 6.6 o superior (desarrollado en AMD Radeon RDNA4) y PowerShell 7.
- Tu propia instalación autorizada del juego, en su propia carpeta.
- Las DLL oficiales del AMD FidelityFX SDK v2.4.0, instaladas y verificadas con `scripts/INSTALL_AMD_FSR.ps1`.
- Tus tablas externas autorizadas de texturas BCPack, indicadas con `VICTORY_BCPACK_TABLES` (no se incluyen ni redistribuyen).

## Inicio rápido

1. Extrae el ZIP completo en una **carpeta nueva y vacía**; mantén juntos el EXE, `build-info.json`, los lanzadores `.cmd` y `scripts`.
2. Ejecuta una vez `scripts/INSTALL_AMD_FSR.ps1` si falta el SDK de AMD.
3. Define `VICTORY_BCPACK_TABLES` con la ruta de tu archivo de tablas.
4. Abre `PLAY_AMD_FSR.cmd` e indica la **carpeta del juego** (no el EXE del juego). El primer arranque prepara shaders y pipelines para este ejecutable; déjalo terminar.
5. Abrir `victory-amd.exe` directamente solo muestra la ayuda y se cierra.

Estructura de carpetas ilustrada y solución de problemas: **[guía de inicio rápido](docs/QUICK_START.es.md)**.

## Historial medido

Resultados de sesiones del mantenedor en un solo PC. Las escenas cambian entre versiones, así que son observaciones, no benchmarks controlados; los FPS reales no cuentan fotogramas generados.

| Versión | Observación | FPS reales (en el mundo) |
| --- | --- | --- |
| beta.1 | Primera jugable; cierre normal | 13–15 |
| beta.2 | Picos cerca de 20; texturas incompletas; cierre inesperado | 15,6–18,8 |
| beta.3 | Mejor imagen hasta entonces; parpadeos; cierre a los ~13 min | 14,5–20,2 |
| beta.4 | Más estable, unos 20; texturas tardías | 15,3–25,5 (mediana 20,9) |
| beta.5 | Sesión corta normal; escenas variables | 12,5–25,8 (mediana 19,45) |
| beta.6 | La más estable hasta entonces; Discord confirmado | 17,7–19,4 |
| **beta.7** | **Texturas mucho mejores y sin bugs** | 19,1–20,1 normal, 14–18 pesado |

## Limitaciones conocidas

Aún no conseguido: 30 FPS reales, texturas HD completas, imagen sin parpadeos en todas las escenas, sesiones largas y guardar/cargar verificado. En una CPU de 6 núcleos el límite es un único hilo de envío (unos 46–59 ms por fotograma) mientras la GPU espera; es el foco actual de optimización. Los pases de ray tracing se omiten (no hay constructor de estructuras). Nada de esto baja la calidad para ganar FPS: se rechazan los presets que recortan LOD, sombras o resolución.

## Discord Rich Presence

Con Discord de escritorio abierto, la partida puede mostrar **JUGANDO EN PC - GTA 6 BY BOGDY** con el logo del proyecto. No necesitas cuenta, token ni configuración, y se respetan tus ajustes de privacidad de Discord. Desactívalo con `-NoDiscordPresence` en la línea de `PLAY_AMD.ps1` o con `VICTORY_DISCORD_PRESENCE=0`. [Detalles](https://github.com/ByBogdy/victory-bogdy/blob/experiment/amd-preload/docs/DISCORD_RICH_PRESENCE.md).

## Compilar desde el código

El desarrollo activo está en [`experiment/amd-preload`](https://github.com/ByBogdy/victory-bogdy/tree/experiment/amd-preload); `main` contiene este README y una copia antigua del runtime.

```powershell
git clone --branch experiment/amd-preload https://github.com/ByBogdy/victory-bogdy.git
Set-Location -LiteralPath ./victory-bogdy
pwsh -NoProfile -File ./scripts/BUILD_AMD.ps1 -CpuTarget znver2   # o -CpuTarget generic
```

Necesitas la toolchain fijada de Rust 1.98.1, Microsoft C++ Build Tools y el Windows SDK. [Guía de compilación](https://github.com/ByBogdy/victory-bogdy/blob/experiment/amd-preload/docs/BUILD_GUIDE.md).

## Documentación

[Estado del proyecto](https://github.com/ByBogdy/victory-bogdy/blob/experiment/amd-preload/docs/PROJECT_STATUS.md) · [Pruebas verificadas](https://github.com/ByBogdy/victory-bogdy/blob/experiment/amd-preload/docs/TEST_RESULTS.md) · [Changelog](https://github.com/ByBogdy/victory-bogdy/blob/experiment/amd-preload/CHANGELOG.md) · [Auditorías](https://github.com/ByBogdy/victory-bogdy/tree/experiment/amd-preload/docs/reports) · [Procedencia](https://github.com/ByBogdy/victory-bogdy/blob/experiment/amd-preload/docs/PROVENANCE.md)

## Créditos, licencia y privacidad

GPL-3.0-or-later. El runtime original y cada aportación reutilizada conservan su autoría y licencia de upstream: [procedencia](https://github.com/ByBogdy/victory-bogdy/blob/experiment/amd-preload/docs/PROVENANCE.md) · [avisos de terceros](https://github.com/ByBogdy/victory-bogdy/blob/experiment/amd-preload/docs/THIRD_PARTY_NOTICES.md). Las releases no contienen archivos del juego, DLL del SDK, tablas de códecs, cachés, partidas, logs privados, identificadores de máquina ni credenciales. El runtime no concede ni afirma ninguna licencia del juego.

Comunidad: **https://discord.gg/Q2qbVBvW9c**
