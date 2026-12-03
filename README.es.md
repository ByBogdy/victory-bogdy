# VIctory Bogdy

[![Validación](https://github.com/ByBogdy/victory-bogdy/actions/workflows/validate.yml/badge.svg)](https://github.com/ByBogdy/victory-bogdy/actions/workflows/validate.yml) · [English](README.md) · [Web](https://bybogdy.github.io/victory-bogdy/) · [Inicio rápido](docs/QUICK_START.es.md) · [Discord](https://discord.gg/Q2qbVBvW9c)

VIctory Bogdy adapta el entorno de ejecución de consola VIctory a Windows x64, con especial atención a los procesadores AMD Ryzen y las gráficas Radeon. El proyecto mide cómo afectan la compilación de shaders, la decodificación de texturas y la presentación de fotogramas a la imagen y al rendimiento de GTA 6. Necesitas tu propia instalación autorizada del juego y tus tablas de texturas BCPack.

Proyecto comunitario independiente con licencia GPL-3.0-or-later, sin afiliación con Rockstar Games, Take-Two, Microsoft ni AMD.

## Qué descargar

| Descarga | Cuándo elegirla |
| --- | --- |
| [VIctory Bogdy Launcher 0.2.0](https://github.com/ByBogdy/victory-bogdy/releases/tag/launcher-v0.2.0) | Recomendado para la primera instalación. Verifica las descargas, instala cada beta por separado y recuerda tus ajustes. Nuevo: jugar en el móvil (experimental). |
| [**Recomendada** · Beta 19 · ZIP · **AMD** Ryzen Zen 2 o posterior](https://github.com/ByBogdy/victory-bogdy/releases/download/v0.2.0-beta.19/victory-bogdy-v0.2.0-beta.19-windows-x64-znver2.zip) | La versión más probada y la que mejor va de momento. Para instalar a mano en un procesador AMD moderno. |
| [**Recomendada** · Beta 19 · ZIP · **Intel** y AMD antiguos](https://github.com/ByBogdy/victory-bogdy/releases/download/v0.2.0-beta.19/victory-bogdy-v0.2.0-beta.19-windows-x64-generic.zip) | La versión más probada, para un procesador Intel o AMD antiguo. |
| [Última · Beta 20 · ZIP · **AMD** Ryzen Zen 2 o posterior](https://github.com/ByBogdy/victory-bogdy/releases/download/v0.2.0-beta.20/victory-bogdy-v0.2.0-beta.20-windows-x64-znver2.zip) | Para instalar a mano en un procesador AMD moderno (`znver2`). Incluye el ejecutable, los scripts de inicio y el manifiesto. |
| [Última · Beta 20 · ZIP · **Intel** y AMD antiguos](https://github.com/ByBogdy/victory-bogdy/releases/download/v0.2.0-beta.20/victory-bogdy-v0.2.0-beta.20-windows-x64-generic.zip) | Para instalar a mano en un procesador Intel o un AMD más antiguo (`generic`). Aún no se ha jugado ni probado en un Intel. Cuenta el procesador, no la gráfica; el lanzador 0.2.0 elige solo. |

El lanzador y el entorno de ejecución se versionan por separado. La beta 20 se compiló a partir de [`17e70b5`](https://github.com/ByBogdy/victory-bogdy/commit/17e70b5). Las descargas oficiales se publican en este repositorio. [Notas de la beta](https://github.com/ByBogdy/victory-bogdy/releases/tag/v0.2.0-beta.19) · [Todas las versiones](https://github.com/ByBogdy/victory-bogdy/releases)

## Antes de empezar

- Windows 10 u 11 de 64 bits, PowerShell 7 y una GPU Direct3D 12 con Shader Model 6.6 o posterior. El lanzador gráfico también utiliza WebView2.
- Conserva el juego completo en su propia carpeta. El lanzador te pedirá esa carpeta y el archivo autorizado de tablas BCPack.
- Los modos AMD FSR utilizan las DLL oficiales del SDK FidelityFX v2.4.0. La descarga incluye un script para instalarlas y verificarlas.

### Primer inicio con el lanzador

1. Abre `VIctory-Bogdy-Launcher.exe`. En **Ajustes**, selecciona la carpeta que contiene `game_scarlett_master.exe` y el archivo de tablas BCPack.
2. En **Versiones → Betas**, instala la beta 20. El lanzador contrasta el SHA-256 del ZIP con el publicado en GitHub y comprueba el ejecutable extraído con `build-info.json`.
3. Abre **Mi PC** para revisar el modo de imagen, la calidad de FSR y los ajustes de texturas que recomienda para tu equipo. Pulsa **Aplicar** si quieres usarlos.
4. En **Jugar**, selecciona la beta 20 y deja que termine la preparación inicial de shaders y pipelines. El lanzador registra la preparación de cada versión y modo.
5. Durante la partida, pulsa **F1** para ajustar la imagen o la generación de fotogramas. Guarda la partida antes de elegir **Guardar y reiniciar**. Al salir, abre **Rendimiento** para comparar sesiones o volver a una beta anterior.

### Instalación manual con el ZIP

Extrae el ZIP completo en una carpeta nueva. Mantén juntos el ejecutable, `build-info.json`, los archivos `.cmd` y la carpeta `scripts`. Abre PowerShell 7 en esa carpeta y ejecuta estos comandos, sustituyendo la ruta de ejemplo por la de tus tablas.

```powershell
pwsh -NoProfile -File .\scripts\INSTALL_AMD_FSR.ps1
$env:VICTORY_BCPACK_TABLES = 'D:\BCPack\bcpack-tables.bin'
.\PLAY_AMD_FSR.cmd
```

Cuando se te pida, indica la carpeta del juego. La variable de entorno se aplica a esa sesión de terminal. Para una salida de 2560×1440 con la escena a 1920×1080, puedes iniciar `PLAY_AMD_1440P.cmd`. Si abres `victory-amd.exe` por sí solo, verás la ayuda de la línea de comandos.

Para verificar a mano el ZIP de la beta 20, ejecuta este comando en la carpeta de descargas y compara el resultado con el SHA-256 publicado.

```powershell
Get-FileHash .\victory-bogdy-v0.2.0-beta.20-windows-x64-znver2.zip -Algorithm SHA256
```

AMD (`znver2`): `afbe5767792e6171790ae594db9addb838b0e44c7d137a1db29be446d44d169a`

Intel y AMD antiguos (`generic`): `57547ba606c94866ddd03234d68d16c9e0b0e7129095ab733051ff6b7a7bc032`

## Rendimiento en el equipo de pruebas

Componentes y ajustes de Windows y AMD Adrenalin del equipo de pruebas: **[PC de pruebas](docs/TEST_PC.es.md)**.

**Beta 20** (mismo equipo, sin generación de fotogramas, build de prueba con los mismos ajustes y el mismo ajuste): 23,1 / 17,1 FPS base con 2.500 / 4.000 dibujos por fotograma en una sesión de unos 3,5 minutos que no pasó de 4.700 dibujos (8.000 sin medir). Recorridos distintos y un solo PC: es una orientación.

**Beta 19** (mismo equipo, sin generación de fotogramas, con la build de prueba del mismo código y el mismo ajuste): 22,3 / 18,5 / 12,7 FPS base con 2.500 / 4.000 / 8.000 dibujos por fotograma en una sesión de unos 9 minutos; la beta 18 dio 19,0 / 16,0 / 11,3 esa misma tarde y 19,9 / 16,8 / 11,8 al mediodía. Una sesión corta del mismo conjunto de la beta 19 dio 18,3 / 16,3 / 12,6. Recorridos distintos y un solo PC: una orientación, no una comparación estricta.

**Beta 18** (mismo equipo, sin generación de fotogramas, con la build de prueba del mismo código; ajuste de las líneas de 5 segundos del registro): 18,8 / 16,7 / 12,8 FPS reales con 2.500 / 4.000 / 8.000 dibujos por fotograma. La beta 17 dio 17,3 / 15,7 / 12,5 con menos muestras. Sesiones cortas y recorridos no idénticos: es una orientación, no una comparación estricta. El ejecutable publicado es una compilación nueva de ese código que no se ha jugado.

El mantenedor probó el ejecutable publicado de la beta 16 con un Ryzen 5 3600X, una Radeon RX 9060 XT de 16 GB (Adrenalin 26.11.2), 64 GB de DDR4 a 2666 MHz, un SSD SATA y una pantalla de 2560×1440 en Windows 11. Las mediciones corresponden al modo Series S con AMD FSR en Calidad y generación de fotogramas 2×. **Los FPS reales cuentan los fotogramas renderizados por el juego** y excluyen los generados.

| Prueba | Resultado observado |
| --- | --- |
| Cinemáticas | Unos 27,5 FPS reales, con picos de 28–29 |
| Juego en mundo abierto | Entre 19,7 y 21,6 FPS reales según la zona |
| Sesión comparativa independiente con `b16-normal` | Mediana de 24,1 FPS reales, con 41,5 ms por fotograma de mediana y 70,9 ms en el percentil 95 |

La escena y los ajustes influyen en cada sesión. Queda por verificar la estabilidad en partidas largas, el guardado y la carga de partidas, y alcanzar 30 FPS reales sostenidos.

## Novedades de beta.20

- **Texturas a tiempo (por defecto):** se dedica más tiempo por fotograma a subir texturas. En las pruebas ya no aparecieron las texturas negras que en la beta.19 se generaban delante.
- **Dos piezas de Darner (por defecto):** memoria de gráficos y descompresión de texturas más eficientes ([créditos](https://github.com/ByBogdy/victory-bogdy/blob/experiment/amd-preload/docs/PROVENANCE.md)).
- **Menú F1 con ratón:** clic izquierdo = Enter, clic derecho = bajar (aún sin probar en partida).
- Aún puede parpadear alguna textura. Deja el espacio para texturas en 80-85 %; por encima de 90 % puede llenar una gráfica de 16 GB.
- **La beta 19 pasa a ser la versión recomendada** (marcada como *Release* en el launcher) para quien prefiera la última versión bien probada. Sesiones largas, gráficas de 8 GB, NVIDIA e Intel: sin verificar.
- ¿Va peor en tu PC? `-Experiment b19d` usa los valores de la beta.19. [Notas](https://github.com/ByBogdy/victory-bogdy/releases/tag/v0.2.0-beta.20) · [auditoría 024](https://github.com/ByBogdy/victory-bogdy/blob/experiment/amd-preload/docs/reports/AUDIT_024_BETA20_SOURCE.md)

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
