# VIctory Bogdy

[![Validación](https://github.com/ByBogdy/victory-bogdy/actions/workflows/validate.yml/badge.svg)](https://github.com/ByBogdy/victory-bogdy/actions/workflows/validate.yml) · [English](README.md) · [Comunidad](https://discord.gg/Q2qbVBvW9c)

Runtime experimental para Windows x64 orientado a AMD, con créditos de origen, compilaciones trazables y resultados medidos.

## Última aplicación y partida real — 28 de noviembre de 2026

**[Descargar v0.2.0-beta.3](https://github.com/ByBogdy/victory-bogdy/releases/tag/v0.2.0-beta.3)**. Extrae el ZIP completo y conserva build-info.json. Todas las versiones siguen publicadas como experimentales.

| Versión | Experiencia reportada | Límites medidos |
| --- | --- | --- |
| beta.1 | 15–16 FPS constantes reportados; cierre normal en aquella sesión | Once intervalos base de 13,0–15,2, mediana 14,4; sin comparación equivalente |
| beta.2 | Picos cercanos a 20 FPS y sensación jugable; texturas a medias | Ocho intervalos seleccionados antes de una transición: 15,6–18,8, mediana 17,95; después hubo caídas y crash |
| beta.3 | Picos de 21–22 FPS y la mejor experiencia visual/estabilidad observada por el usuario | Primera captura recorriendo escenas: once intervalos base de 14,5–20,2, mediana 16,7. La segunda tuvo caídas y transiciones con muy pocos dibujos. La sesión acabó con parpadeos y crash tras unos 12 min 50 s |

**Son cargas y sesiones diferentes: no demuestran una mejora aislada, 20 FPS sostenidos ni estabilidad general.** El último cierre devuelve 0xC0000005. Se investiga la causa; que las texturas parpadearan antes no demuestra que lo provocaran. La siguiente build se probará como candidata a 15–20 FPS estables.

El objetivo sigue siendo **30 FPS realmente renderizados y una imagen HD completa y estable**. Todavía no está conseguido. Persisten pipelines ausentes, pases indirectos/ray tracing omitidos, texturas incompletas y costes de CPU, copias y descriptores.

## Qué incorpora beta.3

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

También se prepara para la siguiente compilación el título exacto **GRAND THEFT AUTO 6 - BY BOGDY** y un icono propio VI/Bogdy. La beta.3 ya publicada todavía no contiene ese cambio.

## Rama actual y fuentes

El desarrollo está en [experiment/amd-preload](https://github.com/ByBogdy/victory-bogdy/tree/experiment/amd-preload). main conserva un código anterior: su fecha no identifica la publicación más reciente. Actualizar este README no promociona automáticamente el runtime experimental a main.

```powershell
git clone --branch experiment/amd-preload https://github.com/ByBogdy/victory-bogdy.git
Set-Location -LiteralPath ./victory-bogdy
pwsh -NoProfile -File ./scripts/BUILD_AMD.ps1 -CpuTarget znver2
```

Instala antes Rust 1.98.1, Microsoft C++ Build Tools y Windows SDK. El script imprime la carpeta exacta. `-Executable` recibe nuestro victory-amd.exe y `-GameDirectory` la carpeta del juego; son cosas distintas. Se ofrece destino CPU generic al compilar desde fuentes.

[Estado actual](https://github.com/ByBogdy/victory-bogdy/blob/experiment/amd-preload/docs/PROJECT_STATUS.md) · [Pruebas](https://github.com/ByBogdy/victory-bogdy/blob/experiment/amd-preload/docs/TEST_RESULTS.md) · [Auditoría 003](https://github.com/ByBogdy/victory-bogdy/blob/experiment/amd-preload/docs/reports/GAMEPLAY_AUDIT_003.md) · [Auditoría 004](https://github.com/ByBogdy/victory-bogdy/blob/experiment/amd-preload/docs/reports/GAMEPLAY_AUDIT_004.md) · [Guía](https://github.com/ByBogdy/victory-bogdy/blob/experiment/amd-preload/docs/BUILD_GUIDE.md)

## Novedades y siguiente paso

Investigamos el acceso inválido repetido dentro de un módulo AMD, el parpadeo de texturas y los costes medidos de descriptores/copias. Revisamos los ports al empezar experimentos y periódicamente durante el trabajo activo; cada cambio seleccionado conserva créditos y necesita pruebas. No se afirma que haya un observador continuo desatendido.

La beta.3 conserva el avance visual reportado y sus resultados, incluido el crash. Aún faltan una prueba prolongada sin cierres, salida/carga de partida y comparaciones de la misma escena antes de publicar una candidata estable.

## Licencia y comunidad

GPL-3.0-or-later, preservando autoría del runtime y contribuciones: [procedencia](https://github.com/ByBogdy/victory-bogdy/blob/experiment/amd-preload/docs/PROVENANCE.md), [avisos](https://github.com/ByBogdy/victory-bogdy/blob/experiment/amd-preload/docs/THIRD_PARTY_NOTICES.md). Sin recursos del juego, DLL del SDK, tablas de códec, cachés, partidas, volcados privados, identificadores del equipo ni credenciales. El runtime no concede una licencia activa.

Proyecto comunitario independiente, sin afiliación con Rockstar Games, Take-Two, Microsoft o AMD. **Comunidad: https://discord.gg/Q2qbVBvW9c**.
