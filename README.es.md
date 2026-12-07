# VIctory Bogdy

[![Validación](https://github.com/ByBogdy/victory-bogdy/actions/workflows/validate.yml/badge.svg)](https://github.com/ByBogdy/victory-bogdy/actions/workflows/validate.yml) · [English](README.md) · [Web](https://bybogdy.github.io/victory-bogdy/) · [Inicio rápido](docs/QUICK_START.es.md) · [Discord](https://discord.gg/Q2qbVBvW9c)

VIctory Bogdy adapta el entorno de ejecución de consola VIctory a Windows x64, con especial atención a los procesadores AMD Ryzen y las gráficas Radeon. El proyecto mide cómo afectan la compilación de shaders, la decodificación de texturas y la presentación de fotogramas a la imagen y al rendimiento del título compatible. Necesitas tu propia instalación autorizada del juego y tus tablas de texturas BCPack.

Proyecto comunitario independiente con licencia GPL-3.0-or-later, sin afiliación ni respaldo de ninguna editora de videojuegos. Todas las marcas pertenecen a sus propietarios.

## Qué descargar

| Descarga | Cuándo elegirla |
| --- | --- |
| [**Lanzador 1.0.0**](https://github.com/ByBogdy/victory-bogdy/releases/download/launcher-v1.0.0/VIctory-Bogdy-Launcher.exe) | Recomendado para la primera instalación. Verifica las descargas, recuerda tus ajustes e instala la versión del juego por ti. |
| [**Recomendada · V1.3** · ZIP](https://github.com/ByBogdy/victory-bogdy/releases/download/v1.3.0/victory-bogdy-v1.3.0-windows-x64-znver2.zip) | Para instalar a mano, en procesadores AMD Ryzen Zen 2 o posteriores. SHA-256 `97df3ef65e18c080161a25b0e81aa84a33f69d8b558078d3e914d254187bd81f`. |

Las versiones antiguas y las betas no se recomiendan; siguen en la página de versiones: [todas las versiones](https://github.com/ByBogdy/victory-bogdy/releases).

## Antes de empezar

- Windows 10 u 11 de 64 bits, PowerShell 7 y una tarjeta gráfica DirectX 12 Ultimate con mesh shaders: **AMD Radeon RX 6000 (RDNA 2) o más nueva**. Las RX 5000 (RDNA 1) no son compatibles ([por qué](docs/TROUBLESHOOTING.es.md#tarjetas-gráficas-compatibles)). El lanzador gráfico también utiliza WebView2.
- Conserva el juego completo en su propia carpeta. El lanzador te pedirá esa carpeta y el archivo autorizado de tablas BCPack.
- Los modos AMD FSR utilizan las DLL oficiales del SDK FidelityFX v2.4.0. La descarga incluye un script para instalarlas y verificarlas.

### Primer inicio con el lanzador

1. Abre `VIctory-Bogdy-Launcher.exe`. En **Ajustes**, selecciona la carpeta que contiene `game_scarlett_master.exe` y el archivo de tablas BCPack.
2. En **Versiones**, instala la V1.3. El lanzador comprueba el ZIP con el SHA-256 publicado por GitHub y el ejecutable extraído con `build-info.json`.
3. Abre **Mi PC** para revisar el modo de imagen, la calidad de FSR y los ajustes de texturas que recomienda para tu equipo. Pulsa **Aplicar** si quieres usarlos.
4. Abre **Jugar**, elige la V1.3 y deja que termine la primera preparación de shaders y pipelines. El lanzador recuerda la preparación de cada versión y modo.
5. Pulsa **F1** en el juego para ajustar la imagen o la generación de fotogramas. Guarda la partida antes de elegir **Guardar y reiniciar**. Al salir, abre **Rendimiento** para comparar partidas.

### Instalación manual con el ZIP

Extrae el ZIP completo en una carpeta nueva. Desde esa carpeta, en PowerShell 7, prepara una vez y después juega:

```powershell
pwsh -NoProfile -File .\scripts\PREPARE_AMD.ps1
pwsh -NoProfile -File .\scripts\PLAY_AMD.ps1
```

Para verificar el archivo, ejecuta esto en la carpeta de descargas y compara el resultado con `97df3ef65e18c080161a25b0e81aa84a33f69d8b558078d3e914d254187bd81f`.

```powershell
Get-FileHash .\victory-bogdy-v1.3.0-windows-x64-znver2.zip -Algorithm SHA256
```

## Rendimiento en el equipo de pruebas

Componentes, Windows y ajustes de AMD Adrenalin: **[equipo de pruebas](docs/TEST_PC.md)**. Siguen pendientes unos 30 FPS base estables, las sesiones largas y la fiabilidad al guardar y cargar.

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
| El ejecutable muestra la ayuda y se cierra | Inicia el juego desde el lanzador o el archivo `.cmd` del ZIP completo. |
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
