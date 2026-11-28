# VIctory Bogdy

[![Validación](https://github.com/ByBogdy/victory-bogdy/actions/workflows/validate.yml/badge.svg)](https://github.com/ByBogdy/victory-bogdy/actions/workflows/validate.yml) · [English](README.md) · [Comunidad](https://discord.gg/Q2qbVBvW9c)

Runtime experimental para Windows x64 orientado a AMD, con créditos de origen, compilaciones trazables y resultados medidos.

## Nueva beta.6 para AMD: texturas, shaders y Discord

**[Descarga experimental beta.6](https://github.com/ByBogdy/victory-bogdy/releases/tag/v0.2.0-beta.6)**. Conserva beta.4 como referencia preferida: beta.6 todavía necesita comparación jugando. La cola de texturas reduce costes CPU en laboratorio (−9,45% en recorrido y −87,84% en actualizaciones); **no son ganancias de FPS medidas en el juego**. Se corrige además un cálculo de LOD de arrays que fallaba la validación DXIL. [Auditoría 008](docs/reports/GAMEPLAY_AUDIT_008.md).

**Rich Presence automático opcional:** al jugar con Discord de escritorio abierto se solicita JUGANDO EN PC - GTA 6 BY BOGDY y la imagen logo. Todos usan la aplicación compartida; no necesitas crear un bot ni introducir tokens. Se respetan tus ajustes de privacidad. Las pruebas de conexión/protocolo pasan; hay que verificar la actividad e imagen durante una partida. [Detalles y desactivación](docs/DISCORD_RICH_PRESENCE.md).

Código de aplicación: **99 pruebas Rust /12 del lanzador**, once omisiones explícitas, suite aislada de Discord y comprobaciones nativas separadas. Nombre/icono y proveedores oficiales AMD conservados. **Prepara shaders con este ejecutable nuevo**; guarda las cachés y betas anteriores. No se prometen 30 FPS, texturas completas ni ausencia total de parpadeos/crashes.

Beta.5 terminó normalmente en una sesión corta, pero su carga cambió entre escenas: 28 intervalos de 12,5–25,8 FPS, mediana 19,45. El usuario considera beta.4 más regular. Con tablas externas configuradas, beta.4 dio 19,1–20,3 FPS en doce intervalos finales; tampoco demuestra estabilidad general o mejora aislada.

## Empieza aquí: ¿el EXE se abre y se cierra?

**[Descarga el ZIP completo de beta.6](https://github.com/ByBogdy/victory-bogdy/releases/download/v0.2.0-beta.6/victory-bogdy-v0.2.0-beta.6-windows-x64-znver2.zip)** y extrae todo en una carpeta nueva. Deja juntos `victory-amd.exe`, `build-info.json`, los lanzadores `.cmd` y `scripts`. Conserva el EXE original del juego con su instalación completa. Arranca desde `PLAY_AMD_FSR.cmd` e indica la **carpeta del juego**, no la ruta hasta su EXE.

El runtime abierto sin argumentos muestra la ayuda y termina con código 2; lo hemos reproducido con el binario exacto de beta.4. La ruta FSR/texturas documentada necesita PowerShell 7, el SDK AMD externo y tus tablas BCPack autorizadas externas. **[Guía fácil con carpetas y cinco pasos](docs/QUICK_START.es.md)** · [English guide](docs/QUICK_START.en.md).

## Referencia beta.4 y partidas anteriores — 28 de noviembre de 2026

**[Descargar v0.2.0-beta.4](https://github.com/ByBogdy/victory-bogdy/releases/tag/v0.2.0-beta.4)**. Extrae el ZIP completo y conserva build-info.json. Todas las versiones siguen publicadas como experimentales.

| Versión | Experiencia reportada | Límites medidos |
| --- | --- | --- |
| beta.1 | 15–16 FPS constantes reportados; cierre normal en aquella sesión | Once intervalos base de 13,0–15,2, mediana 14,4; sin comparación equivalente |
| beta.2 | Picos cercanos a 20 FPS y sensación jugable; texturas a medias | Ocho intervalos seleccionados antes de una transición: 15,6–18,8, mediana 17,95; después hubo caídas y crash |
| beta.3 | Picos de 21–22 FPS y la mejor experiencia visual/estabilidad observada por el usuario | Primera captura recorriendo escenas: once intervalos base de 14,5–20,2, mediana 16,7. La segunda tuvo caídas y transiciones con muy pocos dibujos. La sesión acabó con parpadeos y crash tras unos 12 min 50 s |
| beta.4 | El usuario reporta mucha mejora, alrededor de 20 FPS; cierre normal tras 4m41s, texturas que cargan tarde | Nueve intervalos no vacíos de 15,3–25,5, mediana 20,9, con carga variable; faltaba configurar tablas BCPack y hay cola limitada por tiempo. Sin texturas completas/estabilidad prolongada verificadas |

**Son cargas y sesiones diferentes: no demuestran una mejora aislada, 20 FPS sostenidos ni estabilidad general.** Beta.3 acabó con 0xC0000005; las dos sesiones cortas posteriores de beta.4 terminaron normalmente. No se ha demostrado que desaparezca el fallo de sesiones más largas. Que las texturas parpadearan antes no demuestra la causa del cierre.

El objetivo sigue siendo **30 FPS realmente renderizados y una imagen HD completa y estable**. Todavía no está conseguido. Persisten pipelines ausentes, pases indirectos/ray tracing omitidos, texturas incompletas y costes de CPU, copias y descriptores.

## Qué añade beta.4

Un shader sintético de consulta de tamaño/lectura que cerraba el compilador AMD ya pasa verificando todos sus resultados en AMD y WARP. Se separan los handles de consulta y se conserva su cadena de índices frente a la reutilización, manteniendo las demás optimizaciones. Adaptación con créditos del [PR 2122 de Marvisak](https://github.com/Marvisak/VIctory/pull/2122), que en este traductor necesitó protección adicional de índices. Pasaron los nueve casos nativos de tamaños/imágenes y la validación requerida de **85 casos Rust / 12 del lanzador**, con nueve omisiones explícitas. Son cifras del código de la aplicación, separadas del CI del runtime antiguo de main.

Compilación optimizada, privacidad, SDK, inspección, enlace sin ejecutar e icono incrustado verificados. Fuente exacta: `a245251ca9823c50ac927db208227cd18181e339`; SHA-256 del ejecutable: `5523750540c5f63da826407085163b51e958993eb2d536c060b605a4af885986`. PR firmado #10 integrado como `2228176`. Esto aún no demuestra que desaparezcan los parpadeos/crashes del juego o que suban los FPS. Prepara shaders con este ejecutable antes de comparar la misma escena. [Pasos y límites](https://github.com/ByBogdy/victory-bogdy/blob/experiment/amd-preload/docs/releases/v0.2.0-beta.4.md).

Una comprobación adicional con el ejecutable exacto creó el pipeline de host de **las 70 recetas cuyos procesos habían fallado antes**, cada una en un proceso aislado, sin rechazos, crashes ni tiempos agotados. El archivo de exclusiones anterior conserva el mismo hash. Esto prepara la caché del controlador; no completa toda la biblioteca de host, no atribuye todos los fallos anteriores a una sola corrección ni verifica la imagen del juego. También pasaron los 512 pipelines usados de la tanda limitada; preparación de shaders: 25.782 cacheados y 203 no compatibles.

## Base anterior de beta.3

- Corrección reproducida de un acceso fuera de rango en el traductor de shaders, con créditos y once pruebas locales de IR aprobadas.
- Control explícito de reserva para render targets: `--texture-target-reserve-mb` / `-TextureTargetReserveMB`; omitirlo conserva el valor existente.
- Integración AMD PC FSR y controles de generación de las betas anteriores, registros directos a archivos y contadores separados.
- Validación requerida: **82 pruebas seleccionadas de Rust y 12 del lanzador**, nueve omisiones de formatos explícitas. Compilación, privacidad del binario, SDK, inspección, enlace sin ejecutar y CI firmado aprobados.
- Preparación local: **25.782 shaders cacheados / 203 no compatibles** y una tanda limitada de **512 pipelines usados**, sin rechazos/crashes. No equivale a preparar todos los PSO.

Fuente exacta del ejecutable: `f2b591de777dd4de1ba188c152656eeeaa8ecdda`.
SHA-256: `3d6597c6806384868e6f423afaef8ca10e255b21cb2b70ed8e85cb6fa90d18ba`.
Los commits de documentación no sustituyen el ejecutable publicado.

La generación estuvo **apagada** en las dos capturas de beta.3. En beta.1 se observó actividad del puente FSR/generación; el ritmo real de imágenes generadas mostradas en pantalla sigue sin medición independiente. Los frames generados no cuentan como FPS reales.

## Probar y conservar la partida

Extrae todo el ZIP. Necesitas PowerShell 7, hardware D3D12 compatible, tu instalación autorizada y tablas de códec externas. Instala el SDK oficial firmado mediante `scripts/INSTALL_AMD_FSR.ps1` si falta; inicia con `PLAY_AMD_FSR.cmd`, que arranca con generación apagada. Tras cambios del traductor, prepara con el ejecutable final y excluye la compilación inicial de las mediciones.

Los lanzadores actuales comparten los datos persistentes del juego, separados de la caché. Durante beta.3 se verificó una escritura real de guardado y una copia privada de versiones confirmadas. Sigue pendiente comprobar que «Continuar» recupera ese progreso tras este crash. El juego decide sus puntos de guardado; no se promete guardar en cualquier momento. No borres la carpeta de datos al renovar cachés ni publiques partidas.

Beta.4 incorpora el título exacto **GRAND THEFT AUTO 6 - BY BOGDY** y un icono VI original incrustado. Las pruebas de título principal y etiquetas secundarias pasan; falta observarlo en la partida. Beta.3 se conserva intacta y no contiene ese cambio.

## Rama actual y fuentes

El desarrollo está en [experiment/amd-preload](https://github.com/ByBogdy/victory-bogdy/tree/experiment/amd-preload). main conserva un código anterior: su fecha no identifica la publicación más reciente. Actualizar este README no promociona automáticamente el runtime experimental a main.

```powershell
git clone --branch experiment/amd-preload https://github.com/ByBogdy/victory-bogdy.git
Set-Location -LiteralPath ./victory-bogdy
pwsh -NoProfile -File ./scripts/BUILD_AMD.ps1 -CpuTarget znver2
```

Instala antes Rust 1.98.1, Microsoft C++ Build Tools y Windows SDK. El script imprime la carpeta exacta. `-Executable` recibe nuestro victory-amd.exe y `-GameDirectory` la carpeta del juego; son cosas distintas. Se ofrece destino CPU generic al compilar desde fuentes.

[Estado actual](https://github.com/ByBogdy/victory-bogdy/blob/experiment/amd-preload/docs/PROJECT_STATUS.md) · [Pruebas](https://github.com/ByBogdy/victory-bogdy/blob/experiment/amd-preload/docs/TEST_RESULTS.md) · [Auditoría 005](https://github.com/ByBogdy/victory-bogdy/blob/experiment/amd-preload/docs/reports/GAMEPLAY_AUDIT_005.md) · [Guía](https://github.com/ByBogdy/victory-bogdy/blob/experiment/amd-preload/docs/BUILD_GUIDE.md)

## Novedades y siguiente paso

Investigamos el acceso inválido repetido dentro de un módulo AMD, el parpadeo de texturas y los costes medidos de descriptores/copias. Revisamos los ports al empezar experimentos y periódicamente durante el trabajo activo; cada cambio seleccionado conserva créditos y necesita pruebas. No se afirma que haya un observador continuo desatendido.

Beta.4 está publicada para comprobar el compilador y el nombre/icono. Los picos de 21–22 FPS y la mejora visual reportada pertenecen a beta.3, incluido su crash. Aún faltan una prueba prolongada sin cierres, salida/carga de partida y comparaciones de la misma escena antes de publicar una versión estable.

## Licencia y comunidad

GPL-3.0-or-later, preservando autoría del runtime y contribuciones: [procedencia](https://github.com/ByBogdy/victory-bogdy/blob/experiment/amd-preload/docs/PROVENANCE.md), [avisos](https://github.com/ByBogdy/victory-bogdy/blob/experiment/amd-preload/docs/THIRD_PARTY_NOTICES.md). Sin recursos del juego, DLL del SDK, tablas de códec, cachés, partidas, volcados privados, identificadores del equipo ni credenciales. El runtime no concede una licencia activa.

Proyecto comunitario independiente, sin afiliación con Rockstar Games, Take-Two, Microsoft o AMD. **Comunidad: https://discord.gg/Q2qbVBvW9c**.
