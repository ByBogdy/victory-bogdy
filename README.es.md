# VIctory Bogdy

[![Validación](https://github.com/ByBogdy/victory-bogdy/actions/workflows/validate.yml/badge.svg)](https://github.com/ByBogdy/victory-bogdy/actions/workflows/validate.yml) · [English](README.md) · [Comunidad en Discord](https://discord.gg/Q2qbVBvW9c)

**Versión experimental para Windows x64, centrada en AMD, del runtime de consola de código abierto VIctory (GPL-3.0-or-later)**, con el trabajo de upstream acreditado, releases trazables y mediciones publicadas. No incluye archivos del juego: necesitas tu propia instalación autorizada.

> Proyecto comunitario independiente, sin relación con Rockstar Games, Take-Two, Microsoft ni AMD. Todas las releases son prereleases experimentales.

## Descargas

| | |
| --- | --- |
| **Última: [v0.2.0-beta.16](https://github.com/ByBogdy/victory-bogdy/releases/tag/v0.2.0-beta.16)** | [ZIP completo (Windows x64, znver2)](https://github.com/ByBogdy/victory-bogdy/releases/download/v0.2.0-beta.16/victory-bogdy-v0.2.0-beta.16-windows-x64-znver2.zip) · código `4e1be9a` · SHA-256 del EXE `35185cf5…9417` · SHA-256 del ZIP `2062763e…bc49` |
| Anteriores | [beta.15](https://github.com/ByBogdy/victory-bogdy/releases/tag/v0.2.0-beta.15) · [beta.14](https://github.com/ByBogdy/victory-bogdy/releases/tag/v0.2.0-beta.14) · [beta.13](https://github.com/ByBogdy/victory-bogdy/releases/tag/v0.2.0-beta.13) · [beta.12](https://github.com/ByBogdy/victory-bogdy/releases/tag/v0.2.0-beta.12) · [beta.11](https://github.com/ByBogdy/victory-bogdy/releases/tag/v0.2.0-beta.11) · [beta.10](https://github.com/ByBogdy/victory-bogdy/releases/tag/v0.2.0-beta.10) · [beta.9](https://github.com/ByBogdy/victory-bogdy/releases/tag/v0.2.0-beta.9) · [beta.8.1](https://github.com/ByBogdy/victory-bogdy/releases/tag/v0.2.0-beta.8.1) · [beta.7](https://github.com/ByBogdy/victory-bogdy/releases/tag/v0.2.0-beta.7) · [beta.6](https://github.com/ByBogdy/victory-bogdy/releases/tag/v0.2.0-beta.6) · [beta.5](https://github.com/ByBogdy/victory-bogdy/releases/tag/v0.2.0-beta.5) · [beta.4](https://github.com/ByBogdy/victory-bogdy/releases/tag/v0.2.0-beta.4) · [todas](https://github.com/ByBogdy/victory-bogdy/releases) |

**Descarga solo desde la página de releases de este repositorio.** No existe ningún instalador oficial que incluya el juego ni ningún "launcher" oficial de terceros. Circulan organizaciones de GitHub con nombres parecidos, vídeos y webs que ofrecen paquetes "completos": considéralos inseguros.

## Launcher (recomendado)

El **[VIctory Bogdy Launcher 0.1.5](https://github.com/ByBogdy/victory-bogdy/releases/tag/launcher-v0.1.5)** (release con etiqueta `launcher-v…`; los launchers anteriores avisan de la actualización al abrirse) instala cualquier release o beta de esta página, comprueba el SHA-256 de cada descarga con el que publica GitHub y el del ejecutable con su manifiesto, guarda los ajustes del menú F1, te pide una vez la carpeta del juego y las tablas, y arranca el juego con un botón. Sus ajustes incluyen la imagen **1440p (escena 1080p) + AMD FSR (+FG)** y la opción **Ray tracing (experimental)**. No incluye archivos del juego. [Guía](https://github.com/ByBogdy/victory-bogdy/blob/experiment/amd-preload/docs/LAUNCHER.md).

**Novedades de 0.1.5:** «Mi PC» lee tu procesador, gráfica (VRAM, driver), RAM, pantalla, Resizable BAR/SAM, programación de GPU por hardware, Modo Juego y espacio libre y te recomienda imagen, calidad FSR, generación de fotogramas, ray tracing y espacio para texturas explicando por qué («Aplicar»); comprobación del sistema con cómo arreglar cada aviso; la primera partida de cada modo prepara los shaders con barra de progreso; resumen de FPS al cerrar el juego, guardado por beta, y pestaña «Rendimiento» para comparar betas y volver a una con un clic; informe de rendimiento anónimo que puedes copiar o abrir como issue de GitHub ya rellenado (no se envía nada solo); perfiles y «Liberar espacio». SHA-256 de `VIctory-Bogdy-Launcher.exe`: `9b180955cdf7b982f16baf8655b6c33834adab138d4236a3f011f074d3937d66`.

## PC de pruebas

Todas las mediciones de esta página salen del PC del mantenedor: **AMD Ryzen 5 3600X** (6 núcleos / 12 hilos, Zen 2), **64 GB DDR4** (4×16 GB a 2666 MHz), **AMD Radeon RX 9060 XT 16 GB** (Adrenalin 26.11.2), SSD SATA, monitor OLED **2560×1440 a 240 Hz**, Windows 11 y PowerShell 7. Otro hardware no está probado; con CPU más rápidas (sobre todo X3D) este tipo de runtime va bastante mejor según otros usuarios.

## Novedades de beta.16

- **Texturas más nítidas:** mientras la escena se escala, las texturas usan un sesgo de mip de FSR de −0,5, nitidez FSR 0,4 y filtrado anisotrópico 16x (launcher y menú F1: 16x o el valor del juego), sin perder FPS en nuestra prueba.
- **Sin imágenes dobles con generación de fotogramas:** la generación de FSR 3 lee la profundidad y el movimiento copiados al escalar, antes de dibujar el minimapa, así que una lancha rápida ya no sale dos veces (VIctory-NVIDIA PR #3690).
- **Escenas más fluidas por defecto:** el conjunto preferido por el probador (eikkapine/victory-amd, foxhound): las llamadas al constructor de estructuras vuelven al momento con el ray tracing apagado, las peticiones de escritura empiezan antes y la protección es más ligera.
- **Arreglos de shaders y copias de los forks** (foxhound, VIctory-NVIDIA, Marvisak, eikkapine, ReVIctory), entre ellos el terreno negro por registros de mallas indirectos; la preparación de RT ya guarda los pipelines solo de RT.
- Si en tu PC va peor, `-Experiment b16-normal` (valores de la build de prueba), `tex-off` (texturas de la beta.15) o `fg-nosnap` vuelven al modo anterior (cuéntanoslo). ¿Líneas que parpadean en las bandas de las escenas? Prueba `-Experiment fg-bars`.

**Observado (PC de pruebas, Series S + AMD FSR calidad + generación x2, FPS reales, EXE de la release):** escenas unos 27,5 con picos de 28–29 (beta.15: unos 26), 19,7–21,6 en el mundo según la zona, 0 errores, 0 pérdidas del dispositivo; `b16-normal` mediana 24,1 (41,5 ms; beta.15 mismo modo 22,8), p95 70,9 ms, escenas unos 27. Detalles: [notas de la release](https://github.com/ByBogdy/victory-bogdy/releases/tag/v0.2.0-beta.16) · [auditoría 020](https://github.com/ByBogdy/victory-bogdy/blob/experiment/amd-preload/docs/reports/AUDIT_020_BETA16_SOURCE.md).

## Beta.15 (anterior)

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

## Requisitos

- Windows 10/11 x64, una GPU D3D12 con Shader Model 6.6 o superior (desarrollado en AMD Radeon RDNA4) y PowerShell 7.
- Tu propia instalación autorizada del juego, en su propia carpeta.
- Las DLL oficiales del AMD FidelityFX SDK v2.4.0, instaladas y verificadas con `scripts/INSTALL_AMD_FSR.ps1`.
- Tus tablas externas autorizadas de texturas BCPack, indicadas con `VICTORY_BCPACK_TABLES` (no se incluyen ni redistribuyen).

## Inicio rápido

1. Extrae el ZIP completo en una **carpeta nueva y vacía**; mantén juntos el EXE, `build-info.json`, los lanzadores `.cmd` y `scripts`.
2. Ejecuta una vez `scripts/INSTALL_AMD_FSR.ps1` si falta el SDK de AMD.
3. Define `VICTORY_BCPACK_TABLES` con la ruta de tu archivo de tablas.
4. Abre `PLAY_AMD_1440P.cmd` (mejor imagen en pantalla 1440p) o `PLAY_AMD_FSR.cmd` (Series S + AMD FSR) e indica la **carpeta del juego** (no el EXE del juego). El primer arranque prepara shaders y pipelines para este ejecutable; déjalo terminar.
5. Dentro del juego, **F1** abre el menú de ajustes AMD; F1 o Esc lo cierra.
6. Abrir `victory-amd.exe` directamente solo muestra la ayuda y se cierra.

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
| beta.7 | Texturas mucho mejores y sin bugs | 19,1–20,1 normal, 14–18 pesado |
| beta.8.1 | Sin parpadeo en el bosque; 1440p; menú F1 | unos 16 con 3.000–5.000 objetos, 11–13 pesado (1080p→1440p) |
| beta.9 | Ajustes de referencia de NVIDIA | 17–18 con 3.000–5.000 objetos (1080p→1440p) |
| beta.10 | Recortes de cinco ports; hilo de envío en 33 ms | 18,6 con 3.000–4.000 objetos, 17,4 con 4.000–5.000 (1080p→1440p) |
| beta.11 | Texturas correctas: sin negro de cerca, arreglos de BC7, BCPack y muestreo | 18,5 con 3.000–4.000 objetos, 16,6 con 4.000–5.000 (1080p→1440p) |
| beta.12 | Cielo, escenas, CPU, generación FSR; ray tracing opcional | escenas 24–26; 17,9 con 3.000–4.000 objetos (Series S + FSR + FG) |
| beta.13 | FPS reales + generados, arreglos, protección del compilador; ray tracing más ligero en memoria | 17,4 con 3.000–4.000, 16,6 con 4.000–5.000; rt-lite 15,8 (Series S + FSR + FG) |
| beta.14 | Envíos en su propio hilo, BCPack más rápido, arreglos de texturas | 19,2 / 19,6 con 2.000–4.000 objetos, envío 34,5 ms; rt-lite 19,0 / 15,9 (Series S + FSR + FG) |
| beta.15 | Presentación FSR más estable, esperas de pipelines más cortas, arreglos de shaders, lecturas más ligeras | escenas unos 26 (25,2–27), 19–23 en el mundo; rt-lite escenas 20–21, mundo 15–17 (Series S + FSR + FG) |
| **beta.16** | **Texturas más nítidas, sin imágenes dobles en la generación, escenas más fluidas, arreglos de shaders de los forks** | escenas unos 27,5 (picos 29), 19,7–21,6 en el mundo; b16-normal mediana 24,1 (Series S + FSR + FG) |

## Limitaciones conocidas

Aún no conseguido: 30 FPS reales, texturas HD completas, imagen sin parpadeos en todas las escenas, sesiones largas y guardar/cargar verificado. En una CPU de 6 núcleos el límite es un único hilo de envío (unos 30–55 ms por fotograma preparando) mientras la GPU espera. La primera escena de cada sesión va a tirones; pueden parpadear líneas finas en las bandas negras de las escenas (arreglo opcional `fg-bars`); el primer arranque con ray tracing puede compilar en directo (pantalla negra hasta minutos) porque la preparación de RT aún no traduce los shaders de RT; siguen quedando fotogramas de más de 100 ms. La beta.17 va a por 30 FPS estables en las escenas, menos CPU y RAM para PCs de gama media, el arreglo de la preparación de RT, los tirones de la primera escena, el parpadeo de las bandas y un arreglo del teclado en el menú F1. Según informes públicos, otras CPU de 6 núcleos sin X3D están en el mismo rango de 8–20 FPS. El ray tracing es experimental y va apagado por defecto, y su modo completo usa más memoria de la tarjeta (las texturas pueden tardar en cargar). Nada de esto baja la calidad para ganar FPS: se rechazan los presets que recortan LOD, sombras o resolución.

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
