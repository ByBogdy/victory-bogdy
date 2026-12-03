# Betas anteriores e historial medido

[English](HISTORY.md) · [Volver al README](../README.es.md)

Qué trajo cada beta anterior y qué se observó en el equipo de pruebas. No son pruebas controladas.

## Beta.16 (anterior)

- **Texturas más nítidas:** mientras la escena se escala, las texturas usan un sesgo de mip de FSR de −0,5, nitidez FSR 0,4 y filtrado anisotrópico 16x (launcher y menú F1: 16x o el valor del juego), sin perder FPS en nuestra prueba.
- **Sin imágenes dobles con generación de fotogramas:** la generación de FSR 3 lee la profundidad y el movimiento copiados al escalar, antes de dibujar el minimapa, así que una lancha rápida ya no sale dos veces (VIctory-NVIDIA PR #3690).
- **Escenas más fluidas por defecto:** el conjunto preferido por el probador (eikkapine/victory-amd, foxhound): las llamadas al constructor de estructuras vuelven al momento con el ray tracing apagado, las peticiones de escritura empiezan antes y la protección es más ligera.
- **Arreglos de shaders y copias de los forks** (foxhound, VIctory-NVIDIA, Marvisak, eikkapine, ReVIctory), entre ellos el terreno negro por registros de mallas indirectos; la preparación de RT ya guarda los pipelines solo de RT.
- Si en tu PC va peor, `-Experiment b16-normal` (valores de la build de prueba), `tex-off` (texturas de la beta.15) o `fg-nosnap` vuelven al modo anterior (cuéntanoslo). ¿Líneas que parpadean en las bandas de las escenas? Prueba `-Experiment fg-bars`.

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
| beta.17 | Interiores con luz, texturas más nítidas, sin desenfoque de movimiento | interior 18,8–19,9 (2.000–2.700 dibujos); sin mejora de FPS demostrada (Series S + FSR + FG) |
| beta.18 | Mejores texturas, F1 y F3 nuevos, sin los cambios de la beta.17 venidos de proyectos cerrados | 18,8 / 16,7 / 12,8 con 2.500 / 4.000 / 8.000 dibujos, sin generación; orientativo (Series S + FSR) |
| **beta.19** | **Copia gemela del montón de gráficos (Darner), partes de longroad; el ray tracing sigue con los valores de la beta.18** | 22,3 / 18,5 / 12,7 con 2.500 / 4.000 / 8.000 dibujos, unos 9 minutos, sin generación; una sesión corta dio 18,3 / 16,3 / 12,6; orientativo (Series S + FSR) |
