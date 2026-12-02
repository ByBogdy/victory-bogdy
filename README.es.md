# VIctory Bogdy

[![Validación](https://github.com/ByBogdy/victory-bogdy/actions/workflows/validate.yml/badge.svg)](https://github.com/ByBogdy/victory-bogdy/actions/workflows/validate.yml) · [English](README.md) · [Inicio rápido](docs/QUICK_START.es.md) · [Discord](https://discord.gg/Q2qbVBvW9c)

VIctory Bogdy adapta el entorno de ejecución de consola VIctory a Windows x64, con especial atención a los procesadores AMD Ryzen y las gráficas Radeon. El proyecto mide cómo afectan la compilación de shaders, la decodificación de texturas y la presentación de fotogramas a la imagen y al rendimiento de GTA 6. Necesitas tu propia instalación autorizada del juego y tus tablas de texturas BCPack.

Proyecto comunitario independiente con licencia GPL-3.0-or-later, sin afiliación con Rockstar Games, Take-Two, Microsoft ni AMD.

## Qué descargar

| Descarga | Cuándo elegirla |
| --- | --- |
| [VIctory Bogdy Launcher 0.1.6](https://github.com/ByBogdy/victory-bogdy/releases/tag/launcher-v0.1.6) | Recomendado para la primera instalación. Verifica las descargas, instala cada beta por separado y recuerda tus ajustes. |
| [Beta 17 · ZIP · **AMD** Ryzen 3000 o superior](https://github.com/ByBogdy/victory-bogdy/releases/download/v0.2.0-beta.17/victory-bogdy-v0.2.0-beta.17-windows-x64-znver2.zip) | Para instalar a mano en un procesador AMD moderno (`znver2`). Incluye el ejecutable, los scripts de inicio y el manifiesto. |
| [Beta 17 · ZIP · **Intel** y AMD antiguos](https://github.com/ByBogdy/victory-bogdy/releases/download/v0.2.0-beta.17/victory-bogdy-v0.2.0-beta.17-windows-x64-generic.zip) | Para instalar a mano en un procesador Intel o un AMD más antiguo (`generic`). Aún no se ha jugado ni probado en un Intel. Cuenta el procesador, no la gráfica; el lanzador 0.1.6 elige solo. |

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

## Beta.16 (anterior)

- **Texturas más nítidas:** mientras la escena se escala, las texturas usan un sesgo de mip de FSR de −0,5, nitidez FSR 0,4 y filtrado anisotrópico 16x (launcher y menú F1: 16x o el valor del juego), sin perder FPS en nuestra prueba.
- **Sin imágenes dobles con generación de fotogramas:** la generación de FSR 3 lee la profundidad y el movimiento copiados al escalar, antes de dibujar el minimapa, así que una lancha rápida ya no sale dos veces (VIctory-NVIDIA PR #3690).
- **Escenas más fluidas por defecto:** el conjunto preferido por el probador (eikkapine/victory-amd, foxhound): las llamadas al constructor de estructuras vuelven al momento con el ray tracing apagado, las peticiones de escritura empiezan antes y la protección es más ligera.
- **Arreglos de shaders y copias de los forks** (foxhound, VIctory-NVIDIA, Marvisak, eikkapine, ReVIctory), entre ellos el terreno negro por registros de mallas indirectos; la preparación de RT ya guarda los pipelines solo de RT.
- Si en tu PC va peor, `-Experiment b16-normal` (valores de la build de prueba), `tex-off` (texturas de la beta.15) o `fg-nosnap` vuelven al modo anterior (cuéntanoslo). ¿Líneas que parpadean en las bandas de las escenas? Prueba `-Experiment fg-bars`.

## Diagnóstico y comunicación de incidencias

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

<details>
<summary>Historial de rendimiento y cambios de betas anteriores</summary>

## Beta.15

- **Escenas más fluidas:** la cadena de presentación de FSR sale del proveedor FidelityFX más nuevo disponible; las presentaciones tardías bajaron de una de cada cuatro a menos de una de cada diez en nuestra prueba de escenas.
- **Esperas más cortas por pipelines nuevos:** un dibujo deja de esperar en cuanto el driver empieza a compilar su pipeline (VIctory-NVIDIA #2580, #2414); los cálculos siguen esperando del todo, así que las sombras no salen negras con la caché de shaders vacía. Los pipelines rechazados por falta de memoria se vuelven a pedir (#2616).
- **Arreglos de shaders de VIctory-NVIDIA** (bucles, alineación, comparaciones, orden de ondas, grupos de mallas, acarreos) y lecturas de texturas más ligeras (foxhound #116, VIctory-NVIDIA #4027).
- **Ray tracing (opcional):** la misma opción del launcher; modos opcionales `rt-lite-b15` y `rt-lite-b14rt` para comparar.
- Si en tu PC va peor, `-Experiment fsr-3` (presentación de la beta.14) o `-Experiment pipe-wait` (esperas de la beta.14) vuelven al modo de la beta.14 (cuéntanoslo).

**Observado (PC de pruebas, Series S + AMD FSR calidad + generación x2, FPS reales, EXE de la release):** escenas unos 26 (25,2–27; beta.14: 24–26), 19–23 en el mundo, como mucho 1–2 fotogramas de más de 100 ms cada 5 s, 0 errores; con `rt-lite` escenas unos 20–21, 15–17 en el mundo, sin negro en el primer arranque (`rt-lite-b14rt` igual, unos 20,2). Detalles: [notas de la release](https://github.com/ByBogdy/victory-bogdy/releases/tag/v0.2.0-beta.15) · [auditoría 019](https://github.com/ByBogdy/victory-bogdy/blob/experiment/amd-preload/docs/reports/AUDIT_019_BETA15_SOURCE.md).

## Beta.14 (más antigua)

- **Más FPS reales:** el hilo que limita los FPS en una CPU de 6 núcleos ahora pasa cada envío preparado a un hilo propio y empieza el siguiente a la vez (foxhound / VIctory-NVIDIA), con los preludios grabados en otro hilo, protección de memoria más ligera y avisos de la cola de texturas sin esperas.
- **Texturas:** descompresión BCPack hasta unas dos veces más rápida con el mismo resultado, segura en Zen 2 (elaboratecl); cambios de textura atados a lo que se subió; la tabla de páginas del terreno a tiempo.
- **Ray tracing (opcional):** también mejor, con texturas a tiempo.
- Si en tu PC va peor, `-Experiment b14-cpu-off` vuelve al modo de CPU de la beta.13 (cuéntanoslo).

**Observado (PC de pruebas, Series S + AMD FSR calidad + generación x2, FPS reales, EXE de la release):** 19,2 con 2.000–3.000 objetos y 19,6 con 3.000–4.000 (beta.13: 17,3 / 17,4), mediana 18,8 (16,5), hilo de envío 34,5 ms (36,9), escenas unos 25–26, 0 errores; con `rt-lite` 19,0 / 15,9, escenas unos 22. Detalles: [notas de la release](https://github.com/ByBogdy/victory-bogdy/releases/tag/v0.2.0-beta.14) · [auditoría 018](https://github.com/ByBogdy/victory-bogdy/blob/experiment/amd-preload/docs/reports/AUDIT_018_BETA14_SOURCE.md).

## Beta.9 (anterior)

- **CPU más rápida de serie:** ahora usamos los ajustes portables del port de referencia de NVIDIA. En el mismo sitio del bosque, el hilo que limita los FPS bajó de 41,2 a 37,1 ms por imagen y las zonas pesadas van mejor.
- **Páginas de solo lectura de la gráfica:** la memoria que el juego marca como de solo lectura ya no se trata como escrita por los shaders (adaptado de VIctory-NVIDIA), y desaparecen casi todos los rellenos extra de la gráfica.
- **Menos atascos entre hilos:** la cola de objetos retirados se reparte por hilo.
- **Pruebas comparativas:** `PLAY_AMD.ps1 -Experiment` arranca la misma versión con un conjunto de ajustes con nombre, para comparar en igualdad.

**Observado (Zen 2 de 6 núcleos + RX 9060 XT, 1080p→1440p, 16x):** unos 17-18 FPS reales con 3.000-5.000 objetos por imagen, 0 errores y sin parpadeo en el bosque. Detalles: [notas de la release](https://github.com/ByBogdy/victory-bogdy/releases/tag/v0.2.0-beta.9) · [auditoría 013](https://github.com/ByBogdy/victory-bogdy/blob/experiment/amd-preload/docs/reports/AUDIT_013_BETA9_SOURCE.md).

## Beta.8.1 (anterior)

- **Adiós al parpadeo del bosque:** las vistas de búfer que el juego coloca fuera de un múltiplo de 16 bytes conservan una copia válida en vez de quedarse en blanco (adaptado de crossducking/RAZDA4A-XEN). Jugando, 0 vistas en blanco en toda la sesión; la beta.7 hacía unas 600 por imagen donde parpadeaba el bosque.
- **1440p oficial:** `PLAY_AMD_1440P.cmd` dibuja la escena a 1920×1080 y la muestra a 2560×1440 con el paso temporal del propio juego; es el modo que mejor se ve en una pantalla 1440p.
- **Menú de ajustes AMD (F1):** modo de imagen, calidad AMD FSR, generación de fotogramas, filtrado de texturas, línea de FPS, panel de estadísticas, pantalla completa, captura del ratón, teclado y Discord. Se guarda lo que eliges; **Guardar y reiniciar** vuelve a abrir el juego con ello (guarda antes en el juego).
- **Filtrado de texturas 16x opcional** donde el juego ya filtra anisotrópico (usa 2x–8x): suelo lejano más nítido, solo gasta gráfica. Apagado por defecto.
- **CPU:** comparaciones de 32 bytes al refrescar la memoria del juego, menos bloqueos y esperas en el hilo de envío y compilación optimizada del programa entero (LTO). La vegetación con transparencia no se ve gris mientras carga su textura.

**Observado (una sesión, Zen 2 de 6 núcleos + RX 9060 XT, 1080p→1440p, 16x):** sin parpadeo en el bosque; guardar y reiniciar del F1 funciona; unos 16 FPS reales con 3.000–5.000 objetos por imagen y 11–13 en lo más cargado. El límite sigue siendo un hilo de la CPU. Detalles: [notas de la release](https://github.com/ByBogdy/victory-bogdy/releases/tag/v0.2.0-beta.8.1) · [auditoría 012](https://github.com/ByBogdy/victory-bogdy/blob/experiment/amd-preload/docs/reports/AUDIT_012_BETA8_SOURCE.md).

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
| beta.7 | Texturas mucho mejores y sin bugs | 19,1–20,1 normal, 14–18 pesado |
| beta.8.1 | Sin parpadeo en el bosque; 1440p; menú F1 | unos 16 con 3.000–5.000 objetos, 11–13 pesado (1080p→1440p) |
| beta.9 | Ajustes de referencia de NVIDIA | 17–18 con 3.000–5.000 objetos (1080p→1440p) |
| beta.10 | Recortes de cinco ports; hilo de envío en 33 ms | 18,6 con 3.000–4.000 objetos, 17,4 con 4.000–5.000 (1080p→1440p) |
| beta.11 | Texturas correctas: sin negro de cerca, arreglos de BC7, BCPack y muestreo | 18,5 con 3.000–4.000 objetos, 16,6 con 4.000–5.000 (1080p→1440p) |
| beta.12 | Cielo, escenas, CPU, generación FSR; ray tracing opcional | escenas 24–26; 17,9 con 3.000–4.000 objetos (Series S + FSR + FG) |
| beta.13 | FPS reales + generados, arreglos, protección del compilador; ray tracing más ligero en memoria | 17,4 con 3.000–4.000, 16,6 con 4.000–5.000; rt-lite 15,8 (Series S + FSR + FG) |
| beta.14 | Envíos en su propio hilo, BCPack más rápido, arreglos de texturas | 19,2 / 19,6 con 2.000–4.000 objetos, envío 34,5 ms; rt-lite 19,0 / 15,9 (Series S + FSR + FG) |
| beta.15 | Presentación FSR más estable, esperas de pipelines más cortas, arreglos de shaders, lecturas más ligeras | escenas unos 26 (25,2–27), 19–23 en el mundo; rt-lite escenas 20–21, mundo 15–17 (Series S + FSR + FG) |
| beta.16 | Texturas más nítidas, sin imágenes dobles en la generación, escenas más fluidas, arreglos de shaders de los forks | escenas unos 27,5 (picos 29), 19,7–21,6 en el mundo; b16-normal mediana 24,1 (Series S + FSR + FG) |
| **beta.17** | **Interiores con luz, texturas más nítidas, sin desenfoque de movimiento** | interior 18,8–19,9 (2.000–2.700 dibujos); sin mejora de FPS demostrada (Series S + FSR + FG) |

</details>
