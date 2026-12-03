# VIctory Bogdy

[![Validación](https://github.com/ByBogdy/victory-bogdy/actions/workflows/validate.yml/badge.svg)](https://github.com/ByBogdy/victory-bogdy/actions/workflows/validate.yml) · [English](README.md) · [Inicio rápido](docs/QUICK_START.es.md) · [Discord](https://discord.gg/Q2qbVBvW9c)

VIctory Bogdy adapta el entorno de ejecución de consola VIctory a Windows x64, con especial atención a los procesadores AMD Ryzen y las gráficas Radeon. El proyecto mide cómo afectan la compilación de shaders, la decodificación de texturas y la presentación de fotogramas a la imagen y al rendimiento de GTA 6. Necesitas tu propia instalación autorizada del juego y tus tablas de texturas BCPack.

Proyecto comunitario independiente con licencia GPL-3.0-or-later, sin afiliación con Rockstar Games, Take-Two, Microsoft ni AMD.

## Qué descargar

| Descarga | Cuándo elegirla |
| --- | --- |
| [VIctory Bogdy Launcher 0.1.7](https://github.com/ByBogdy/victory-bogdy/releases/tag/launcher-v0.1.7) | Recomendado para la primera instalación. Verifica las descargas, instala cada beta por separado y recuerda tus ajustes. |
| [Beta 17 · ZIP · **AMD** Ryzen 3000 o superior](https://github.com/ByBogdy/victory-bogdy/releases/download/v0.2.0-beta.17/victory-bogdy-v0.2.0-beta.17-windows-x64-znver2.zip) | Para instalar a mano en un procesador AMD moderno (`znver2`). Incluye el ejecutable, los scripts de inicio y el manifiesto. |
| [Beta 17 · ZIP · **Intel** y AMD antiguos](https://github.com/ByBogdy/victory-bogdy/releases/download/v0.2.0-beta.17/victory-bogdy-v0.2.0-beta.17-windows-x64-generic.zip) | Para instalar a mano en un procesador Intel o un AMD más antiguo (`generic`). Aún no se ha jugado ni probado en un Intel. Cuenta el procesador, no la gráfica; el lanzador 0.1.7 elige solo. |

El lanzador y el entorno de ejecución se versionan por separado. La beta 17 se compiló a partir de [`d5dbc8c`](https://github.com/ByBogdy/victory-bogdy/commit/d5dbc8c). Las descargas oficiales se publican en este repositorio. [Notas de la beta](https://github.com/ByBogdy/victory-bogdy/releases/tag/v0.2.0-beta.17) · [Todas las versiones](https://github.com/ByBogdy/victory-bogdy/releases)

## Antes de empezar

- Windows 10 u 11 de 64 bits, PowerShell 7 y una GPU Direct3D 12 con Shader Model 6.6 o posterior. El lanzador gráfico también utiliza WebView2.
- Conserva el juego completo en su propia carpeta. El lanzador te pedirá esa carpeta y el archivo autorizado de tablas BCPack.
- Los modos AMD FSR utilizan las DLL oficiales del SDK FidelityFX v2.4.0. La descarga incluye un script para instalarlas y verificarlas.

### Primer inicio con el lanzador

1. Abre `VIctory-Bogdy-Launcher.exe`. En **Ajustes**, selecciona la carpeta que contiene `game_scarlett_master.exe` y el archivo de tablas BCPack.
2. En **Versiones → Betas**, instala la beta 17. El lanzador contrasta el SHA-256 del ZIP con el publicado en GitHub y comprueba el ejecutable extraído con `build-info.json`.
3. Abre **Mi PC** para revisar el modo de imagen, la calidad de FSR y los ajustes de texturas que recomienda para tu equipo. Pulsa **Aplicar** si quieres usarlos.
4. En **Jugar**, selecciona la beta 17 y deja que termine la preparación inicial de shaders y pipelines. El lanzador registra la preparación de cada versión y modo.
5. Durante la partida, pulsa **F1** para ajustar la imagen o la generación de fotogramas. Guarda la partida antes de elegir **Guardar y reiniciar**. Al salir, abre **Rendimiento** para comparar sesiones o volver a una beta anterior.

### Instalación manual con el ZIP

Extrae el ZIP completo en una carpeta nueva. Mantén juntos el ejecutable, `build-info.json`, los archivos `.cmd` y la carpeta `scripts`. Abre PowerShell 7 en esa carpeta y ejecuta estos comandos, sustituyendo la ruta de ejemplo por la de tus tablas.

```powershell
pwsh -NoProfile -File .\scripts\INSTALL_AMD_FSR.ps1
$env:VICTORY_BCPACK_TABLES = 'D:\BCPack\bcpack-tables.bin'
.\PLAY_AMD_FSR.cmd
```

Cuando se te pida, indica la carpeta del juego. La variable de entorno se aplica a esa sesión de terminal. Para una salida de 2560×1440 con la escena a 1920×1080, puedes iniciar `PLAY_AMD_1440P.cmd`. Si abres `victory-amd.exe` por sí solo, verás la ayuda de la línea de comandos.

Para verificar a mano el ZIP de la beta 17, ejecuta este comando en la carpeta de descargas y compara el resultado con el SHA-256 publicado.

```powershell
Get-FileHash .\victory-bogdy-v0.2.0-beta.17-windows-x64-znver2.zip -Algorithm SHA256
```

AMD (`znver2`): `9b23d30ac6c5f25907b6502403b49e0379189e7726c71fdbf64c0739dbda5a4e`

Intel y AMD antiguos (`generic`): `d9b95678db7375394f807ad4e88530c1d90de300c108e766ea68610614e0ed0f`

## Rendimiento en el equipo de pruebas

**Beta 17** (mismo equipo y modo, sesiones de dos a tres minutos en un interior iluminado, con la build de prueba del mismo código): 18,8–19,9 FPS reales con unos 2.000–2.700 dibujos por fotograma y 16,0–16,7 con 3.300–4.500; 0 errores. **No se ha demostrado una mejora de FPS sobre la beta 16**, y el ejecutable publicado es una compilación nueva de ese código que no se ha jugado.

El mantenedor probó el ejecutable publicado de la beta 16 con un Ryzen 5 3600X, una Radeon RX 9060 XT de 16 GB (Adrenalin 26.11.2), 64 GB de DDR4 a 2666 MHz, un SSD SATA y una pantalla de 2560×1440 en Windows 11. Las mediciones corresponden al modo Series S con AMD FSR en Calidad y generación de fotogramas 2×. **Los FPS reales cuentan los fotogramas renderizados por el juego** y excluyen los generados.

| Prueba | Resultado observado |
| --- | --- |
| Cinemáticas | Unos 27,5 FPS reales, con picos de 28–29 |
| Juego en mundo abierto | Entre 19,7 y 21,6 FPS reales según la zona |
| Sesión comparativa independiente con `b16-normal` | Mediana de 24,1 FPS reales, con 41,5 ms por fotograma de mediana y 70,9 ms en el percentil 95 |

La escena y los ajustes influyen en cada sesión. Queda por verificar la estabilidad en partidas largas, el guardado y la carga de partidas, y alcanzar 30 FPS reales sostenidos.

## Novedades de beta.17

- **Interiores con luz (por defecto):** un sustituto de la luz indirecta y los reflejos que el juego calcula con ray tracing (ReTerryDavis/ReVIctory). El probador vio el interior «muchísimo mejor».
- **Texturas más nítidas (por defecto):** el juego ya no cree que casi no le queda memoria y Series S recibe más presupuesto. El probador: «se ven mucho mejor».
- **Sin desenfoque de movimiento**, que por debajo de 30 FPS dejaba estelas. Arreglos de texturas BC7 y cambios de CPU.
- La primera entrada tras instalar puede ir muy lenta (unos 3 FPS durante medio minuto en una sesión; en la siguiente no se repitió). Exteriores, sesiones largas y gráficas de 8 GB, sin verificar.
- ¿Va peor en tu PC? `-Experiment b17-off` quita estas novedades. [Notas](https://github.com/ByBogdy/victory-bogdy/releases/tag/v0.2.0-beta.17) · [auditoría 021](https://github.com/ByBogdy/victory-bogdy/blob/experiment/amd-preload/docs/reports/AUDIT_021_BETA17_SOURCE.md)

Betas anteriores y resultados medidos: **[historial](docs/HISTORY.es.md)**.

## Diagnóstico y comunicación de incidencias

**[Todos los errores comunes y sus soluciones](docs/TROUBLESHOOTING.es.md)** · [Seguridad](SECURITY.md)

| Síntoma | Qué comprobar |
| --- | --- |
| El ejecutable muestra la ayuda y se cierra | Inicia el juego desde el lanzador o el archivo `.cmd` del ZIP completo. |
| Faltan texturas o aparece un error de tablas externas | Comprueba que el archivo BCPack sea legible y que la ruta de Ajustes o `VICTORY_BCPACK_TABLES` apunte al archivo. |
| El ejecutable no coincide con el manifiesto | Extrae la misma versión del ZIP en una carpeta vacía. Conserva juntos el ejecutable y su manifiesto. |
| Pantalla negra al activar el trazado de rayos | El primer arranque puede tardar varios minutos en compilar shaders. El trazado de rayos es experimental y consume más VRAM. |
| Aparecen líneas en las bandas negras de las cinemáticas | Prueba el ajuste experimental `fg-bars` y compara la misma secuencia. |

Para comunicar una regresión, indica la beta, la zona o cinemática, el modo de imagen, la calidad de FSR y si usabas generación de fotogramas o trazado de rayos. Añade CPU, GPU, versión del controlador y el mensaje de error exacto, si lo hubo. En **Rendimiento** puedes revisar y copiar el informe antes de enviarlo. Omite las rutas personales y los archivos del juego. [Abrir una incidencia](https://github.com/ByBogdy/victory-bogdy/issues) · [Guía de inicio rápido](docs/QUICK_START.es.md)

La primera cinemática puede dar tirones. En el equipo de pruebas, el hilo de CPU que prepara los envíos a la GPU sigue limitando el rendimiento y algunos fotogramas superan los 100 ms.

## Discord Rich Presence

Con Discord de escritorio abierto, la partida puede mostrar **JUGANDO EN PC - GTA 6 BY BOGDY** con el logo del proyecto. No necesitas cuenta, token ni configuración, y se respetan tus ajustes de privacidad de Discord. Desactívalo en el menú F1, con `-NoDiscordPresence` en la línea de `PLAY_AMD.ps1` o con `VICTORY_DISCORD_PRESENCE=0`. [Detalles](https://github.com/ByBogdy/victory-bogdy/blob/experiment/amd-preload/docs/DISCORD_RICH_PRESENCE.md).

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
