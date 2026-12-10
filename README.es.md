# VIctory Bogdy

<p align="center"><img src="site/logo.svg" alt="Logo de BY BOGDY" width="180" height="180"></p>

[![Validación](https://github.com/ByBogdy/victory-bogdy/actions/workflows/validate.yml/badge.svg)](https://github.com/ByBogdy/victory-bogdy/actions/workflows/validate.yml) · [English](README.md) · [Web](https://bybogdy.github.io/victory-bogdy/) · [Inicio rápido](docs/QUICK_START.es.md) · [Discord](https://discord.gg/Q2qbVBvW9c)

VIctory Bogdy adapta el entorno de ejecución de consola VIctory a Windows x64. V2.0 ofrece rutas para **AMD Radeon** y **NVIDIA GeForce**. Las pruebas en partida se hicieron en AMD Radeon y la ruta NVIDIA sigue siendo experimental. Usa tu propia instalación autorizada del juego.

Proyecto comunitario independiente con licencia GPL-3.0-or-later, sin afiliación ni respaldo de ninguna editora de videojuegos. Todas las marcas pertenecen a sus propietarios.

## Qué descargar

| Descarga | Cuándo elegirla |
| --- | --- |
| [**Launcher 1.4.1**](https://github.com/ByBogdy/victory-bogdy/releases/download/launcher-v1.4.1/VIctory-Bogdy-Launcher.exe) | Detecta la GPU, verifica las descargas y ofrece selección AMD/NVIDIA para V2.0. Corrige el error «Missing DLLs» de V2.0 descargando las DLL de AMD FSR y `D3D12Core` de Microsoft. |
| [**Recomendada · V2.0** · ZIP](https://github.com/ByBogdy/victory-bogdy/releases/download/v2.0.0/victory-bogdy-v2.0.0-windows-x64-x86-64-v3.zip) | AMD Radeon (probada en partida) y NVIDIA GeForce (experimental). Perfil Nitidez en AMD, avisos de controles en vivo y centrado de cámara configurable. Cualquier Ryzen o Intel desde Haswell. SHA-256 `696a6f67a5d24da2002428942edd67e64bd2ec24304056d35117df370997f2cd`. |
| [**Anterior · V1.8** · ZIP](https://github.com/ByBogdy/victory-bogdy/releases/download/v1.8.0/victory-bogdy-v1.8.0-windows-x64-x86-64-v3.zip) | Para instalar a mano, en cualquier Ryzen o en Intel desde Haswell. SHA-256 `dfe8c86997089c29970cb3d2aca2d944eda4f57784aa2d4b79b6126d548613c8`. |

¿Algún problema? [Reporta un fallo](https://github.com/ByBogdy/victory-bogdy/issues/new?template=bug_report.yml) o [envía un informe de rendimiento](https://github.com/ByBogdy/victory-bogdy/issues/new?template=performance-report.yml).

Las versiones antiguas y las betas no se recomiendan; siguen en la página de versiones: [todas las versiones](https://github.com/ByBogdy/victory-bogdy/releases).

## Antes de empezar

- Windows 10 u 11 de 64 bits, PowerShell 7 y una gráfica DirectX 12 Ultimate con mesh shaders. La ruta AMD requiere **Radeon RX 6000 (RDNA 2) o posterior**. La ruta NVIDIA requiere hardware compatible y sigue siendo experimental. El Launcher utiliza WebView2.
- Conserva el juego completo en su propia carpeta. El lanzador te pedirá esa carpeta y el archivo autorizado de tablas BCPack.
- V2.0 necesita las DLL oficiales del SDK AMD FidelityFX y `D3D12Core.dll` de Microsoft (DirectX Agility SDK) junto a `victory-amd.exe`; el ZIP no las incluye. El Launcher 1.4.1 las descarga de AMD y Microsoft y las verifica automáticamente. Para instalar a mano, consulta el [inicio rápido](docs/QUICK_START.es.md).

### Primer inicio con el lanzador

1. Abre `VIctory-Bogdy-Launcher.exe`. En **Ajustes**, selecciona la carpeta que contiene `game_scarlett_master.exe` y el archivo de tablas BCPack.
2. En **Versiones**, elige V2.0 o V1.8. El Launcher comprueba el ZIP con el SHA-256 publicado por GitHub y el ejecutable extraído con `build-info.json`.
3. Abre **Mi PC** para revisar el modo de imagen, la calidad de FSR y los ajustes de texturas que recomienda para tu equipo. Pulsa **Aplicar** si quieres usarlos.
4. Abre **Jugar**, elige la versión instalada y deja que termine la primera preparación de shaders y pipelines. En V2.0, elige AMD o NVIDIA. En AMD, selecciona **Nitidez** para usar el perfil de texturas probado.
5. Pulsa **F1** en el juego para ajustar la imagen o la generación de fotogramas. Guarda la partida antes de elegir **Guardar y reiniciar**. Al salir, abre **Rendimiento** para comparar partidas.

### Instalación manual con el ZIP

Extrae el ZIP completo en una carpeta nueva y coloca las DLL de AMD FSR y `D3D12Core.dll` como explica el [inicio rápido](docs/QUICK_START.es.md). Desde esa carpeta, en PowerShell 7, prepara una vez y después juega:

```powershell
pwsh -NoProfile -File .\scripts\PREPARE_AMD.ps1
pwsh -NoProfile -File .\scripts\PLAY_AMD.ps1
```

Para verificar el ZIP de V2.0, ejecuta esto en la carpeta de descargas y compara el resultado con `696a6f67a5d24da2002428942edd67e64bd2ec24304056d35117df370997f2cd`.

```powershell
Get-FileHash .\victory-bogdy-v2.0.0-windows-x64-x86-64-v3.zip -Algorithm SHA256
```

## Rendimiento en el equipo de pruebas

Componentes, Windows y ajustes de AMD Adrenalin: **[equipo de pruebas](docs/TEST_PC.md)**. Siguen pendientes unos 30 FPS base estables, las sesiones largas y la fiabilidad al guardar y cargar.

## Novedades de V2.0

- Rutas AMD y NVIDIA experimental, con detección y selección manual de fabricante en Launcher 1.4 (usa la 1.4.1 o posterior).
- Avisos de teclado y mando en vivo, centrado de cámara del vehículo configurable y perfil AMD **Nitidez** opcional.
- En una comparación en Radeon, V2.0 dio 23,05 frente a 20,88 FPS reales con 6.000–7.999 llamadas de dibujo por fotograma. Con 8.000 o más ambas dieron 19,56. Sigue pendiente mejorar los árboles lejanos. Consulta las [notas de V2.0](docs/releases/v2.0.0.md).
- [Envía un informe de rendimiento](https://github.com/ByBogdy/victory-bogdy/issues/new?template=performance-report.yml) con tus componentes, ajustes y un log depurado.

## Novedades de la V1.8

- **HDR automático**: HDR10 si Windows tiene la pantalla en HDR, si no SDR; se apaga en F1 o en el launcher. Arreglada la pantalla negra.
- **Modo de imagen Calidad** (nativa, opción `native` en F1): mucho más nítida, cuesta unos 6 FPS en zonas medias. Por defecto, Rendimiento (AMD FSR).
- **Ahorro de VRAM automático en tarjetas de 8 GB o menos** (pico unos 3 GB más bajo).
- **Modo FPS** en F1 (apagado por defecto), más estabilidad (ports de larp) y las opciones de Jugar del launcher ya llegan al juego.
- Los FPS son iguales que en la V1.7: en ciudad muy densa limita el hilo principal del juego en la CPU.

## Novedades de la V1.7

- Generación de fotogramas con Intel XeSS, opcional (la de AMD FSR sigue por defecto); se elige en el F1 o en el launcher y se aplica al reiniciar.
- Menú F1 solo para AMD: sin opciones de NVIDIA.
- Menos CPU al preparar shaders (port de larp #4434).

## Novedades de la V1.6

- **Muchos menos tirones.** Los hilos del juego tienen un tope de prioridad (activado por defecto): en una prueba de 4 minutos solo el 2 % de los fotogramas pasó de 50 ms, frente al 13-28 % de las demás variantes probadas.
- **Más distancia de detalle.** La distancia de detalle de objetos sube de 0,75 a 1,5: árboles, objetos y personajes aparecen más lejos. Cuesta algo de FPS en calles vacías; se cambia en el menú F1 («Object detail distance»).
- **Más FPS con tráfico denso.** Unos 20 FPS con 6.000-8.000 objetos por fotograma frente a 15 en la V1.5. Medido en una sesión de 10 minutos (RX 9060 XT + Ryzen 5 3600X, calidad máxima, ray tracing, FSR 4 calidad y generación de fotogramas): 26,4 / 23,2 / 20,5 / 19,0 FPS con 2.500-4.500 / 4.500-6.000 / 6.000-8.000 / más de 8.000 objetos (V1.5: 25,1 / 22,3 / 15,0 de otras sesiones, así que la comparación es aproximada).
- Menos CPU (esperas más baratas, reverberación de audio mucho más rápida), arreglos de larp (#687, #1256, #3986, #1434, shader de agua) y de larp-amd (guarda del compilador, reserva de memoria, orden de tiles, copias de fotos del móvil). En el launcher la V1.6 y la V1.5 salen en Versiones. [Notas](https://github.com/ByBogdy/victory-bogdy/releases/tag/v1.6.0)

## Novedades que trajo la V1.5

- **Generación de fotogramas más fluida.** Las RX 9000 usan por defecto la cadena de presentación de AMD FSR 4: los fotogramas mostrados tarde pasan de 5-6 por segundo a 0.
- **Menos tirones.** Los fotogramas de más de 100 ms pasan del 0,9 % a más o menos el 0,2 %.
- **Menos memoria de la gráfica.** Ya no se guardan unas 16.500 variantes de pipeline sin usar (entre 1,2 y 1,5 GB menos) y las texturas se liberan poco a poco en vez de todas de golpe.
- **Medido** a calidad máxima con ray tracing, FSR 4 calidad y generación de fotogramas FSR a 1440p (RX 9060 XT + Ryzen 5 3600X): 24-25 FPS en escenas ligeras (V1.4: 22,2) y 22-23 en medias (V1.4: 18,8); con tráfico muy denso, parecido a la V1.4.
- Arreglos de memoria y ray tracing de larp (#3700, #3571, #3568, #3569, #3629, #2282, #3033, #3043) y Bogdy Menu 0.3.0 (F2) con el logo nuevo. [Notas](https://github.com/ByBogdy/victory-bogdy/releases/tag/v1.5.0)

## Novedades de la V1.4

- **Más FPS con tráfico.** La distancia de detalle ya se mantiene (el juego la reiniciaba a los 40 segundos) y por defecto es 0.75: unos 2000 objetos menos por fotograma. En F1 puedes elegir 0.85, 0.9, 1 o más para ver más lejos.
- **Menos trabajo de CPU** al mandar el trabajo a la gráfica (envíos juntados, esperas quitadas).
- **Generación de fotogramas arreglada:** ya no parpadea con FSR y el ritmo es mucho más regular.
- **Medido** en la misma zona con tráfico: 19,0 FPS de media y p10 14,6, frente a 16,5 y 12,9 de la V1.3; de 1 a 4 FPS más con los mismos objetos en pantalla.
- El primer inicio puede tardar mientras se preparan los shaders. Solo pasa una vez. [Notas](https://github.com/ByBogdy/victory-bogdy/releases/tag/v1.4.0)

## Novedades de la V1.3

- **Texturas.** Se descomprimen más rápido (AVX2; unas 1,6 veces en una prueba aislada) y se corrigen lecturas de texturas que podían salir mal.
- **Árboles y objetos pequeños** ya no se van generando delante de ti: hemos dejado de forzar los ajustes que lo causaban.
- **Arreglos de imagen y cuelgues** de larp y larp-amd. Sombras y reflejos empiezan en medio (súbelos en F1). F1 añade límites de 120 FPS y sin límite.
- **FPS: más o menos igual que la V1.2.** Una partida de unos 7 minutos: 24,1 FPS de mediana y p10 19,5, en una escena más cargada que la de la V1.2 (25,5 y 20,8).
- El primer inicio vuelve a tardar: los shaders se traducen otra vez. Solo pasa una vez. [Notas](https://github.com/ByBogdy/victory-bogdy/releases/tag/v1.3.0)

## Diagnóstico y comunicación de incidencias

**[Todos los errores comunes y sus soluciones](docs/TROUBLESHOOTING.es.md)** · [Seguridad](SECURITY.md)

| Síntoma | Qué comprobar |
| --- | --- |
| El ejecutable muestra la ayuda y se cierra | Inicia el juego desde el lanzador o con `scripts\PLAY_AMD.ps1` del ZIP completo. |
| «Missing DLLs» al iniciar V2.0 | Actualiza al Launcher 1.4.1, o coloca las DLL de AMD FSR y `D3D12Core.dll` como explica el [inicio rápido](docs/QUICK_START.es.md). |
| Faltan texturas o aparece un error de tablas externas | Comprueba que el archivo BCPack sea legible y que la ruta de Ajustes o `VICTORY_BCPACK_TABLES` apunte al archivo. |
| El ejecutable no coincide con el manifiesto | Extrae la misma versión del ZIP en una carpeta vacía. Conserva juntos el ejecutable y su manifiesto. |
| Pantalla negra al activar el trazado de rayos | El primer arranque puede tardar varios minutos en compilar shaders. El trazado de rayos es experimental y consume más VRAM. |
| Aparecen líneas en las bandas negras de las cinemáticas | Prueba el ajuste experimental `fg-bars` y compara la misma secuencia. |

Para comunicar una regresión, indica la versión, la zona o cinemática, el modo de imagen, la calidad de FSR y si usabas generación de fotogramas o trazado de rayos. Añade CPU, GPU, versión del controlador y el mensaje de error exacto, si lo hubo. En **Rendimiento** puedes revisar y copiar el informe antes de enviarlo. Omite las rutas personales y los archivos del juego. [Abrir una incidencia](https://github.com/ByBogdy/victory-bogdy/issues) · [Guía de inicio rápido](docs/QUICK_START.es.md)

La primera cinemática puede dar tirones. En el equipo de pruebas, el hilo de CPU que prepara los envíos a la GPU sigue limitando el rendimiento y algunos fotogramas superan los 100 ms.

## Discord Rich Presence

Con Discord de escritorio abierto, la partida puede mostrar **BY BOGDY 6 PC EDITION** con el logo del proyecto. No necesitas cuenta, token ni configuración, y se respetan tus ajustes de privacidad de Discord. Desactívalo en el menú F1, con `-NoDiscordPresence` en la línea de `PLAY_AMD.ps1` o con `VICTORY_DISCORD_PRESENCE=0`. [Detalles](https://github.com/ByBogdy/victory-bogdy/blob/experiment/amd-preload/docs/DISCORD_RICH_PRESENCE.md).

## Compilar desde el código

El motor actual está en la rama [`engine/v1`](https://github.com/ByBogdy/victory-bogdy/tree/engine/v1); `main` contiene este README y una copia antigua del motor.

```powershell
git clone --branch engine/v1 https://github.com/ByBogdy/victory-bogdy.git
Set-Location -LiteralPath ./victory-bogdy
pwsh -NoProfile -File ./scripts/BUILD_AMD.ps1 -CpuTarget znver2   # o -CpuTarget generic
```

Necesitas la toolchain fijada de Rust 1.98.1, Microsoft C++ Build Tools y el Windows SDK. [Guía de compilación](https://github.com/ByBogdy/victory-bogdy/blob/experiment/amd-preload/docs/BUILD_GUIDE.md).

## Documentación

[Estado del proyecto](https://github.com/ByBogdy/victory-bogdy/blob/experiment/amd-preload/docs/PROJECT_STATUS.md) · [Pruebas verificadas](https://github.com/ByBogdy/victory-bogdy/blob/experiment/amd-preload/docs/TEST_RESULTS.md) · [Changelog](https://github.com/ByBogdy/victory-bogdy/blob/experiment/amd-preload/CHANGELOG.md) · [Auditorías](https://github.com/ByBogdy/victory-bogdy/tree/experiment/amd-preload/docs/reports) · [Procedencia](https://github.com/ByBogdy/victory-bogdy/blob/experiment/amd-preload/docs/PROVENANCE.md)

## Créditos, licencia y privacidad

GPL-3.0-or-later. El runtime original y cada aportación reutilizada conservan su autoría y licencia de upstream: [procedencia](https://github.com/ByBogdy/victory-bogdy/blob/experiment/amd-preload/docs/PROVENANCE.md) · [avisos de terceros](https://github.com/ByBogdy/victory-bogdy/blob/experiment/amd-preload/docs/THIRD_PARTY_NOTICES.md). Las releases no contienen archivos del juego, DLL del SDK, tablas de códecs, cachés, partidas, logs privados, identificadores de máquina ni credenciales. El runtime no concede ni afirma ninguna licencia del juego.

Comunidad: **https://discord.gg/Q2qbVBvW9c**
