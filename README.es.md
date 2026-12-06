# VIctory Bogdy

[![Validación](https://github.com/ByBogdy/victory-bogdy/actions/workflows/validate.yml/badge.svg)](https://github.com/ByBogdy/victory-bogdy/actions/workflows/validate.yml) · [English](README.md) · [Web](https://bybogdy.github.io/victory-bogdy/) · [Inicio rápido](docs/QUICK_START.es.md) · [Discord](https://discord.gg/Q2qbVBvW9c)

VIctory Bogdy adapta el entorno de ejecución de consola VIctory a Windows x64, con especial atención a los procesadores AMD Ryzen y las gráficas Radeon. El proyecto mide cómo afectan la compilación de shaders, la decodificación de texturas y la presentación de fotogramas a la imagen y al rendimiento del título compatible. Necesitas tu propia instalación autorizada del juego y tus tablas de texturas BCPack.

Proyecto comunitario independiente con licencia GPL-3.0-or-later, sin afiliación ni respaldo de ninguna editora de videojuegos. Todas las marcas pertenecen a sus propietarios.

## Qué descargar

| Descarga | Cuándo elegirla |
| --- | --- |
| [BY BOGDY AMD PORT PC EDITION Launcher 0.5.0](https://github.com/ByBogdy/victory-bogdy/releases/tag/launcher-v0.5.0) | Recomendado para la primera instalación. Verifica las descargas, instala cada versión por separado y recuerda tus ajustes. Nuevo en la 0.5: **Bogdy Menu** (F2) es el único menú de mods opcional y se instala desde el zip que trae la versión (la V1.1 lo incluye), sin descargar nada; aviso antes de JUGAR para gráficas que no pueden ejecutar el motor (RDNA 1) y para una tabla gráfica equivocada o un `appdata0.rpf` que falta; la lista de versiones ya pagina más allá de 50. |
| [**Recomendada** · **V1.2** · ZIP · **AMD** Ryzen Zen 2 o posterior](https://github.com/ByBogdy/victory-bogdy/releases/download/v1.2.0/victory-bogdy-v1.2.0-windows-x64-znver2.zip) | Versión de rendimiento sobre la V1.1: una partida de unos 10 minutos dio 25,5 FPS de mediana frente a 21,7 (escena algo más ligera; sin demostrar). SHA-256 `28ca37fefff152e15639408f24c28dd043ae3f547288c73f1ecb700d4ea67d67`. |
| [Anterior · **V1.1** · ZIP · **AMD** Ryzen Zen 2 o posterior](https://github.com/ByBogdy/victory-bogdy/releases/download/v1.1.0/victory-bogdy-v1.1.0-windows-x64-znver2.zip) | Actualización de mejoras sobre la v1.0.1: un poco más de FPS (una partida de 14 minutos: mediana 21,6 frente a 20,0; sin demostrar), arreglos de partículas, prioridad de residencia de la GPU opcional, ajustes por defecto nuevos y Bogdy Menu incluido. Para instalar a mano en AMD Zen 2 o posterior (`znver2`). SHA-256 `43cfe4faa3db54f9840a6f21128dfd0342652f537cb8fff741a2d48d2f11a0b5`. |
| [Anterior · **v1.0.1** · ZIP · **AMD** Ryzen Zen 2 o posterior](https://github.com/ByBogdy/victory-bogdy/releases/download/v1.0.1/victory-bogdy-v1.0.1-windows-x64-znver2.zip) | La actualización de arreglos de la V1. SHA-256 `64d040937742751065d91d8b2f4ba721cbf3e71911e53df2eda4c7dae396aec9`. |
| [Anterior · **V1 (1.0.0)** · ZIP · **AMD** Ryzen Zen 2 o posterior](https://github.com/ByBogdy/victory-bogdy/releases/download/v1.0.0/victory-bogdy-v1.0.0-windows-x64-znver2.zip) | La primera versión estable. Imagen Series X por defecto (Series S se elige en el launcher o en el modo de imagen del menú F1). Para instalar a mano en AMD Zen 2 o posterior (`znver2`). |
| [Beta 22 · ZIP · **AMD** Ryzen Zen 2 o posterior](https://github.com/ByBogdy/victory-bogdy/releases/download/v0.2.0-beta.22/victory-bogdy-v0.2.0-beta.22-windows-x64-znver2.zip) | Para instalar a mano en AMD Zen 2 o posterior. Incluye el ejecutable, los scripts de inicio y el manifiesto. |
| [Beta 22 · ZIP · **Intel** y AMD antiguos](https://github.com/ByBogdy/victory-bogdy/releases/download/v0.2.0-beta.22/victory-bogdy-v0.2.0-beta.22-windows-x64-generic.zip) | El lanzador 0.2.0 elige según el procesador. La V1 aún no tiene compilación genérica. La variante genérica aún no se ha probado jugando. |
| [Beta 21](https://github.com/ByBogdy/victory-bogdy/releases/tag/v0.2.0-beta.21) · [Beta 20](https://github.com/ByBogdy/victory-bogdy/releases/tag/v0.2.0-beta.20) | Versiones anteriores para comparar o volver atrás. |

El lanzador y el entorno de ejecución se versionan por separado. La V1 está en la rama [`engine/v1`](https://github.com/ByBogdy/victory-bogdy/tree/engine/v1); la beta 22 se compiló a partir de [14a8204](https://github.com/ByBogdy/victory-bogdy/commit/14a8204). [Notas de la V1](https://github.com/ByBogdy/victory-bogdy/releases/tag/v1.0.0) · [Todas las versiones](https://github.com/ByBogdy/victory-bogdy/releases)

## Antes de empezar

- Windows 10 u 11 de 64 bits, PowerShell 7 y una tarjeta gráfica DirectX 12 Ultimate con mesh shaders: **AMD Radeon RX 6000 (RDNA 2) o más nueva**. Las RX 5000 (RDNA 1) no son compatibles ([por qué](docs/TROUBLESHOOTING.es.md#tarjetas-gráficas-compatibles)). El lanzador gráfico también utiliza WebView2.
- Conserva el juego completo en su propia carpeta. El lanzador te pedirá esa carpeta y el archivo autorizado de tablas BCPack.
- Los modos AMD FSR utilizan las DLL oficiales del SDK FidelityFX v2.4.0. La descarga incluye un script para instalarlas y verificarlas.

### Primer inicio con el lanzador

1. Abre `VIctory-Bogdy-Launcher.exe`. En **Ajustes**, selecciona la carpeta que contiene `game_scarlett_master.exe` y el archivo de tablas BCPack.
2. En **Versiones → Betas**, instala la V1. El lanzador contrasta el SHA-256 del ZIP con el publicado en GitHub y comprueba el ejecutable extraído con `build-info.json`.
3. Abre **Mi PC** para revisar el modo de imagen, la calidad de FSR y los ajustes de texturas que recomienda para tu equipo. Pulsa **Aplicar** si quieres usarlos.
4. En **Jugar**, selecciona la V1 y deja que termine la preparación inicial de shaders y pipelines. El lanzador registra la preparación de cada versión y modo.
5. Durante la partida, pulsa **F1** para ajustar la imagen o la generación de fotogramas. Guarda la partida antes de elegir **Guardar y reiniciar**. Al salir, abre **Rendimiento** para comparar sesiones o volver a una beta anterior.

### Instalación manual con el ZIP

**V1:** extrae el ZIP completo en una carpeta nueva y, desde PowerShell 7, ejecuta una vez `pwsh -NoProfile -File .\scripts\PREPARE_AMD.ps1` y luego `pwsh -NoProfile -File .\scripts\PLAY_AMD.ps1` para jugar. Los pasos de abajo son para el ZIP de la beta 22.

Extrae el ZIP completo en una carpeta nueva. Mantén juntos el ejecutable, `build-info.json`, los archivos `.cmd` y la carpeta `scripts`. Abre PowerShell 7 en esa carpeta y ejecuta estos comandos, sustituyendo la ruta de ejemplo por la de tus tablas.

```powershell
pwsh -NoProfile -File .\scripts\INSTALL_AMD_FSR.ps1
$env:VICTORY_BCPACK_TABLES = 'D:\BCPack\bcpack-tables.bin'
.\PLAY_AMD_FSR.cmd
```

Cuando se te pida, indica la carpeta del juego. La variable de entorno se aplica a esa sesión de terminal. Para una salida de 2560×1440 con la escena a 1920×1080, puedes iniciar `PLAY_AMD_1440P.cmd`. Si abres `victory-amd.exe` por sí solo, verás la ayuda de la línea de comandos.

Para verificar a mano el ZIP de la V1, ejecuta este comando en la carpeta de descargas y compara el resultado con el SHA-256 publicado.

```powershell
Get-FileHash .\victory-bogdy-v1.0.0-windows-x64-znver2.zip -Algorithm SHA256
```

V1 AMD (`znver2`): `00b7e5b9c731eb86977a2e38f71baa7da3dc0c761e2a38b1de6a401f969bba8d`

Beta 22 AMD (`znver2`): `c8626db31b115a94c9d92a58f53da69f5efe6283d842e5698b9ac4981b35d287`

Beta 22 Intel y AMD antiguos (`generic`): `ee4309f5a5cc4a3788d8ab8ed09d5512a9e92a4b1c9eb7d1610adbd9382cd402`

## Rendimiento en el equipo de pruebas

Componentes y ajustes de Windows y AMD Adrenalin del equipo de pruebas: **[PC de pruebas](docs/TEST_PC.es.md)**.

**Beta 22** (Series S, FSR Calidad y generación 2×, misma zona, unos tres minutos por prueba; medianas de FPS reales según las llamadas de dibujo por fotograma): 23,0 / 18,4 / 15,4 / 13,6 con 1.000–3.000 / 3.000–5.000 / 5.000–8.000 / más de 8.000, frente a 23,8 / 18,7 / 14,1 / 9,3 de la beta 21. Las escenas ligeras van más o menos igual y las más cargadas, claramente más rápido. Cero errores. La mediana global (17,0) depende de la mezcla de escenas, así que no se compara con la de la beta 21. Pruebas cortas en un PC: es una orientación.

**Beta 21** (Series S, FSR Calidad y generación 2×, mismo recorrido, unos tres minutos por prueba): 19,8 FPS reales de mediana frente a 18,4 de la beta 20. Entre 4.000 y 6.000 llamadas de dibujo, 19,2 frente a 16,3. La prueba de confirmación de la compilación publicada registró 20,7 FPS reales de mediana y cero errores. Pruebas cortas en un PC.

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

## Novedades de la V1.2

- **Más FPS.** PC de pruebas (Ryzen 5 3600X + RX 9060 XT): una partida de unos 10 minutos, 25,5 FPS de mediana y p10 20,8 frente a 21,7 y 15,5 de la V1.1. La escena era algo más ligera; una sola sesión, sin demostrar.
- **Más prioridad** para los hilos que preparan el dibujo y para los de carga en segundo plano, y **memoria propia más rápida** (mimalloc).
- **Menos trabajo de CPU** por fotograma.
- El primer inicio vuelve a tardar: los shaders se traducen otra vez. Solo pasa una vez. [Notas](https://github.com/ByBogdy/victory-bogdy/releases/tag/v1.2.0)

## Qué trajo la V1.1

- **Un poco más de FPS.** PC de prueba (Ryzen 5 3600X + RX 9060 XT, 16 GB): una sesión de 14 minutos en el mundo, mediana 21,6 FPS y p10 15,5 frente a 20,0 y 13,8 de la v1.0.1. Una sesión en un PC: sin demostrar.
- **Efectos de partículas** (lluvia, humo) y arreglos de texturas.
- **La prioridad de residencia de la GPU ahora es opcional** (apagada por defecto): impedía arrancar en una RX 9060 XT.
- **Ajustes por defecto nuevos** si no tienes `settings.ini`: 2560x1440, pantalla completa, FSR calidad, nitidez 1 y límite de 60 FPS.
- **Bogdy Menu 0.1.1 incluido** (F2, opcional): el launcher 0.5.0 lo instala desde la versión, sin descargar nada.
- El primer inicio vuelve a tardar: los shaders se traducen otra vez para esta versión. Solo pasa una vez. [Notas](https://github.com/ByBogdy/victory-bogdy/releases/tag/v1.1.0)

## Novedades de la v1.0.1

- **Actualización de arreglos para la V1.** Busca corregir los cierres que se han comunicado en la V1. PC de prueba (Ryzen 5 3600X + RX 9060 XT, 16 GB): una sesión de 23 minutos (unos 18-20 min en el mundo), sin cuelgue de GPU, salida normal, mediana de 22,9 FPS. Aún no está demostrado que el cuelgue en el mundo esté resuelto en sesiones más largas.
- **Bloqueo de la gráfica en el mundo con RDNA 4 y RDNA 2** (`device removed` / `device hung`): varios arreglos de shaders y descriptores van a por él. **Todavía no está confirmado que esté resuelto.**
- **Ventana blanca «No responde»** al entrar en el mundo: la pantalla de carga debería seguir visible mientras se preparan los pipelines.
- **Gráficas de hasta 8 GB:** presupuesto de texturas más pequeño de forma automática al arrancar con `scripts\PLAY_AMD.ps1` o el launcher, y el registro indica la causa real si la gráfica se pierde antes de un cierre `WaterTarget`.
- Conserva la última partida guardada completa si la más reciente está dañada, mantiene las texturas si falla la subida de un mip, y nuevo aspecto oscuro para el menú F1 y el panel F9.
- ¿Se cierra el juego? Consulta **[cierres y códigos de salida](docs/TROUBLESHOOTING.es.md#cierres-y-códigos-de-salida-v1)** y comunica las últimas líneas de `crashes.log`. [Notas](https://github.com/ByBogdy/victory-bogdy/releases/tag/v1.0.1)

## Novedades de la V1 (1.0.0)

- **La V1 es la nueva versión recomendada**, la primera estable (desarrollada como beta 23), en lugar de la beta 22. Nueva base de motor (créditos en `NOTICE.md` de `engine/v1`) con toda la capa de VIctory Bogdy encima.
- **Series X por defecto**; **Series S** se elige en el launcher o en el modo de imagen del menú F1.
- **Ajustes F1 por defecto:** escalador AMD FSR 4, generación de fotogramas FSR y límite de 60 fps. Solo en el primer inicio, nunca sobre tus propios ajustes.
- **Muchos más FPS:** en Series X, mediana de unos 19-21 FPS reales frente a unos 12,7 de la beta 22 (un PC, pruebas cortas; orientativo). 0 errores en las pruebas.
- **Prepara los pipelines antes de jugar** (paso de preparación del launcher o `scripts\PREPARE_AMD.ps1`). El **primer inicio de todos compila dentro del juego**: una pantalla negra con cuenta atrás; déjala terminar. Los siguientes son rápidos.
- Arreglos para AMD RDNA 4, mandos de PlayStation con SDL3, AMD Anti-Lag 2 y saltar vídeos opcionales. Solo hay compilación `znver2`: Intel y AMD antiguos siguen con la beta 22 genérica. [Notas](https://github.com/ByBogdy/victory-bogdy/releases/tag/v1.0.0)

## Novedades de beta.22

- **Versión recomendada** en el lanzador, en lugar de la beta 21.
- **Árboles lejanos más nítidos.** La distancia de detalle ahora sí llega al juego, y en Series S las texturas y los árboles suben al nivel 2.
- **Más FPS en las calles con más tráfico.** Se quitan los objetos pequeños lejanos, los coches lejanos usan modelos más sencillos y la hierba no proyecta sombra.
- **Menú F1:** limitador de FPS, cámara con ratón que se puede desactivar, LUZ EN INTERIORES y versión de AMD FSR (auto, 3.1 o 4).
- **Consejo:** con una gráfica de 12-16 GB, prueba F1 → PICTURE → 1080p + FSR. Los árboles de lejos se ven mucho más nítidos; en el PC de pruebas ese modo dio 12,7 FPS reales de mediana.
- En Series S los árboles lejanos aún se ven algo suaves, y algunas texturas pueden parpadear o cargar tarde. Sin verificar: gráficas de 8 GB con la calidad nueva, sesiones largas, NVIDIA e Intel, y la variante genérica en partida.
- ¿Va peor o te quedas sin memoria? `-Experiment b21m` arranca con los valores de la beta.21. [Notas de la beta.22](https://github.com/ByBogdy/victory-bogdy/releases/tag/v0.2.0-beta.22) · [Auditoría 026](https://github.com/ByBogdy/victory-bogdy/blob/14a8204787cb2758d2dac3db342be4615f5b79a1/docs/reports/AUDIT_026_BETA22_SOURCE.md).

Versiones anteriores y resultados medidos en el [historial](docs/HISTORY.md).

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

Con Discord de escritorio abierto, la partida puede mostrar **BY BOGDY 6 PC EDITION** con el logo del proyecto. No necesitas cuenta, token ni configuración, y se respetan tus ajustes de privacidad de Discord. Desactívalo en el menú F1, con `-NoDiscordPresence` en la línea de `PLAY_AMD.ps1` o con `VICTORY_DISCORD_PRESENCE=0`. [Detalles](https://github.com/ByBogdy/victory-bogdy/blob/experiment/amd-preload/docs/DISCORD_RICH_PRESENCE.md).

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
