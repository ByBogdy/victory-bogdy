// What the maintainer measured on one PC, as docs/HISTORY.md tells it: real FPS in the world, frame
// generation never counted. Add a version here when its numbers are in that file.
'use strict';
const MODES = [
  { es: 'Primeras betas', en: 'First betas' },
  { es: '1080p a 1440p', en: '1080p to 1440p' },
  { es: 'Series S + AMD FSR', en: 'Series S + AMD FSR' },
  { es: 'Series X', en: 'Series X' },
];
const FPS = [
  { v: '1', m: 0, lo: 13, hi: 15, es: 'Primera jugable.', en: 'First playable one.' },
  { v: '2', m: 0, lo: 15.6, hi: 18.8, es: 'Texturas incompletas; cierre inesperado.', en: 'Textures incomplete; unexpected close.' },
  { v: '3', m: 0, lo: 14.5, hi: 20.2, es: 'Mejor imagen hasta entonces; parpadeos y un cierre.', en: 'Best picture until then; flicker and one crash.' },
  { v: '4', m: 0, lo: 15.3, hi: 25.5, es: 'Mediana 20,9; escenas variables.', en: 'Median 20.9; varied scenes.' },
  { v: '5', m: 0, lo: 12.5, hi: 25.8, es: 'Mediana 19,45; escenas variables.', en: 'Median 19.45; varied scenes.' },
  { v: '6', m: 0, lo: 17.7, hi: 19.4, es: 'La más estable hasta entonces.', en: 'The most stable until then.' },
  { v: '7', m: 0, lo: 14, hi: 20.1, es: '19,1–20,1 normal; 14–18 en zonas pesadas.', en: '19.1–20.1 normal; 14–18 in heavy areas.' },
  { v: '8.1', m: 1, lo: 11, hi: 16, es: 'Unos 16 con 3.000–5.000 objetos; 11–13 en lo más cargado.', en: 'About 16 at 3,000–5,000 draws; 11–13 in the heaviest areas.' },
  { v: '9', m: 1, lo: 17, hi: 18, es: 'Con 3.000–5.000 objetos.', en: 'At 3,000–5,000 draws.' },
  { v: '10', m: 1, lo: 17.4, hi: 18.6, es: 'Con 3.000–5.000 objetos.', en: 'At 3,000–5,000 draws.' },
  { v: '11', m: 1, lo: 16.6, hi: 18.5, es: 'Con 3.000–5.000 objetos.', en: 'At 3,000–5,000 draws.' },
  { v: '12', m: 2, lo: 17.9, hi: 17.9, es: 'Con 3.000–4.000 objetos; escenas 24–26.', en: 'At 3,000–4,000 draws; cutscenes 24–26.' },
  { v: '13', m: 2, lo: 16.6, hi: 17.4, es: 'Con 3.000–5.000 objetos.', en: 'At 3,000–5,000 draws.' },
  { v: '14', m: 2, lo: 19.2, hi: 19.6, es: 'Con 2.000–4.000 objetos.', en: 'At 2,000–4,000 draws.' },
  { v: '15', m: 2, lo: 19, hi: 23, es: 'En el mundo; escenas unos 26.', en: 'In the world; cutscenes about 26.' },
  { v: '16', m: 2, lo: 19.7, hi: 21.6, es: 'Según la zona; escenas unos 27,5.', en: 'By area; cutscenes about 27.5.' },
  { v: '17', m: 2, lo: 16, hi: 19.9, es: 'Con 2.000–4.500 objetos, con la build de prueba; sin mejora de FPS demostrada.', en: 'At 2,000–4,500 draws, with the test build; no FPS gain shown.' },
  { v: '18', m: 2, lo: 12.8, hi: 18.8, es: '18,8 / 16,7 / 12,8 con 2.500 / 4.000 / 8.000 objetos, con la build de prueba; orientativo.', en: '18.8 / 16.7 / 12.8 at 2,500 / 4,000 / 8,000 draws, with the test build; an indication.' },
  { v: '19', m: 2, lo: 12.7, hi: 22.3, es: '22,3 / 18,5 / 12,7 con 2.500 / 4.000 / 8.000 objetos en una partida de unos 9 minutos, con la build de prueba; otra corta dio 18,3 / 16,3 / 12,6. Orientativo.', en: '22.3 / 18.5 / 12.7 at 2,500 / 4,000 / 8,000 draws in a session of about 9 minutes, with the test build; a short one gave 18.3 / 16.3 / 12.6. An indication.' },
  { v: '20', m: 2, lo: 17.1, hi: 23.1, es: 'Sin generación de fotogramas. Estimación de 23,1 y 17,1 FPS a 2.500 y 4.000 llamadas de dibujo por fotograma en una sesión de 3,5 minutos.', en: 'Frame generation off. Estimated 23.1 and 17.1 FPS at 2,500 and 4,000 draw calls per frame in a 3.5-minute session.' },
  { v: '21', m: 2, lo: 19.2, hi: 20.4, es: 'FSR Calidad y generación 2×. Medianas de FPS reales por carga: 20,4 con 2.000–4.000 llamadas de dibujo y 19,2 con 4.000–6.000. En el recorrido completo: 19,8 frente a 18,4 en la beta 20.', en: 'FSR Quality and 2× frame generation. Median real FPS by load: 20.4 at 2,000–4,000 draw calls and 19.2 at 4,000–6,000. Full-route median: 19.8 versus 18.4 on beta 20.' },
  { v: '22', m: 2, lo: 13.6, hi: 23, es: 'FSR Calidad y generación 2×. Medianas de FPS reales por carga: 23,0 / 18,4 / 15,4 / 13,6 con 1.000–3.000 / 3.000–5.000 / 5.000–8.000 / más de 8.000 llamadas de dibujo, frente a 23,8 / 18,7 / 14,1 / 9,3 en la beta 21. Unos 3 minutos por prueba; orientativo.', en: 'FSR Quality and 2× frame generation. Median real FPS by load: 23.0 / 18.4 / 15.4 / 13.6 at 1,000–3,000 / 3,000–5,000 / 5,000–8,000 / 8,000+ draw calls, versus 23.8 / 18.7 / 14.1 / 9.3 on beta 21. About 3 minutes per run; an indication.' },
  { v: 'V1', m: 3, lo: 19, hi: 21, es: 'Series X por defecto. Mediana de unos 19–21 FPS reales frente a unos 12,7 de la beta 22 en su imagen más nítida. Pruebas cortas, 0 errores; orientativo.', en: 'Series X by default. Median of about 19–21 real FPS against about 12.7 on beta 22 in its sharpest picture. Short runs, 0 errors; an indication.' },
  { v: '1.0.1', m: 3, lo: 13.8, hi: 20, es: 'Una sesión de 23 minutos (unos 18-20 en el mundo), con el mismo filtro que la V1.1: mediana 20,0 y p10 13,8, sin cuelgue. Una sola sesión; orientativo.', en: 'One 23-minute session (about 18-20 in the world), same filter as V1.1: median 20.0 and p10 13.8, no hang. One session only; indicative.' },
  { v: 'V1.1', m: 3, lo: 15.5, hi: 21.6, es: 'Una sesión de 14 minutos en el mundo: mediana 21,6 y p10 15,5 frente a 20,0 y 13,8 de la v1.0.1, con 4.500 llamadas de dibujo aproximadas. Una sola sesión; orientativo.', en: 'One 14-minute session in the world: median 21.6 and p10 15.5 against 20.0 and 13.8 on v1.0.1, at about 4,500 draws. One session only; indicative.' },
];
const TIMELINE = [
  { d: '2026-11-28', es: ['Primera alpha y betas 1 a 7', 'En un solo día: de la primera versión jugable, a 13–15 FPS y con texturas incompletas, a la beta 7, con unos 19–20 FPS en zonas normales y texturas mucho mejores.'], en: ['First alpha and betas 1 to 7', 'In one day: from the first playable version, at 13–15 FPS with incomplete textures, to beta 7, at about 19–20 FPS in normal areas with much better textures.'] },
  { d: '2026-11-29', es: ['Betas 8.1 a 12 y primer launcher', 'Desaparece el parpadeo del bosque, llegan el modo 1440p y el menú F1, se corrigen las texturas negras de cerca y el ray tracing pasa a ser opcional.'], en: ['Betas 8.1 to 12 and the first launcher', 'The forest flicker goes, the 1440p mode and the F1 menu arrive, black close-up textures are fixed and ray tracing becomes an option.'] },
  { d: '2026-11-30', es: ['Betas 13 y 14', 'El trabajo de enviar cada fotograma pasa a un hilo propio: de unos 17 a unos 19 FPS en el mundo.'], en: ['Betas 13 and 14', 'Sending each frame moves to a thread of its own: from about 17 to about 19 FPS in the world.'] },
  { d: '2026-12-01', es: ['Betas 15 y 16, launcher 0.1.5', 'Escenas más fluidas, unos 27,5 FPS reales en la beta 16, texturas más nítidas y una generación de fotogramas sin imágenes dobles.'], en: ['Betas 15 and 16, launcher 0.1.5', 'Smoother cutscenes, about 27.5 real FPS in beta 16, sharper textures and frame generation without double images.'] },
  { d: '2026-12-02', es: ['Beta 17, launchers 0.1.6 y 0.1.7', 'Interiores con luz, gestor de partidas en el launcher y primera compilación genérica para Intel y AMD anteriores.'], en: ['Beta 17, launchers 0.1.6 and 0.1.7', 'Lit interiors, a save manager in the launcher and the first generic build for Intel and older AMD.'] },
  { d: '2026-12-03', es: ['Beta 20', 'Texturas a tiempo: sin las texturas negras que se generaban delante, dos piezas de Darner y menú F1 con ratón. La beta 19 pasa a ser la versión recomendada.'], en: ['Beta 20', 'Textures in time: no more black textures generating in front, two Darner pieces and an F1 menu that answers the mouse. Beta 19 becomes the recommended release.'] },
  { d: '2026-12-03', es: ['Betas 18 y 19, launchers 0.1.8 y 0.2.0', 'Beta 18: mejores texturas y menús F1 y F3 nuevos. Beta 19: copia gemela del montón de gráficos, menos trabajo de CPU por fotograma. El launcher se actualiza con un clic y, en la 0.2.0, se puede jugar en el móvil (experimental).'], en: ['Betas 18 and 19, launchers 0.1.8 and 0.2.0', 'Beta 18: better textures and new F1 and F3 menus. Beta 19: a graphics heap twin, less CPU work per frame. The launcher updates itself in one click and, in 0.2.0, you can play on your phone (experimental).'] },
  { d: '2026-12-04', es: ['Beta 21, versión recomendada', 'Menos CPU por fotograma: 19,8 FPS reales de mediana frente a 18,4 de la beta 20 (19,2 frente a 16,3 en escenas cargadas; 20,7 en la prueba de confirmación), audio y DirectStorage fuera de los hilos del juego y cámara con ratón. Un PC y pruebas cortas.'], en: ['Beta 21, recommended release', 'Less CPU per frame: 19.8 real FPS median against 18.4 in beta 20 (19.2 against 16.3 in busy scenes; 20.7 in the confirmation run), audio and DirectStorage off the game threads and a mouse camera. One PC and short runs.'] },
  { d: '2026-12-05', es: ['Launcher 0.3.0', 'Importa partidas desde una carpeta o un .zip y juega con ellas en un clic (antes guarda copia de las tuyas), comprobaciones antes de jugar y los FPS de tu última sesión.'], en: ['Launcher 0.3.0', 'Import saved games from a folder or a .zip and play them in one click (your own are backed up first), checks before you play and your last session’s FPS.'] },
  { d: '2026-12-05', es: ['Beta 22, versión recomendada', 'Árboles lejanos más nítidos y más FPS en las escenas más cargadas: 13,6 FPS reales frente a 9,3 de la beta 21 con más de 8.000 llamadas de dibujo; en las ligeras, más o menos igual. Limitador de FPS y luz en interiores en el menú F1. Un PC y pruebas cortas.'], en: ['Beta 22, recommended release', 'Sharper far trees and more FPS in the busiest scenes: 13.6 real FPS against 9.3 in beta 21 above 8,000 draw calls; about the same in light ones. An FPS limit and interior light in the F1 menu. One PC and short runs.'] },
  { d: '2026-12-06', es: ['V1 (1.0.0), primera versión estable', 'Nueva base de motor, Series X por defecto (Series S a elegir) y unos 19–21 FPS reales frente a unos 12,7. Ajustes F1 por defecto en el primer inicio: FSR 4, generación de fotogramas FSR y límite de 60 fps. Prepara los pipelines antes de jugar; el primer inicio de todos compila en el juego.'], en: ['V1 (1.0.0), first stable version', 'A new engine base, Series X by default (Series S selectable) and about 19–21 real FPS against about 12.7. Default F1 settings on the first start: FSR 4, FSR frame generation and a 60 fps cap. Prepare the pipelines before play; the first-ever start compiles in the game.'] },
  { d: '2026-12-06', es: ['Launcher 0.4.0', 'Arregla el «código 2» al arrancar la V1, prepara la versión nueva en segundo plano tras descargarla y añade una página Mods opcional con el menú Kerosene (F2).'], en: ['Launcher 0.4.0', 'Fixes the “code 2” start of V1, prepares a new version in the background after the download and adds an optional Mods page with the Kerosene menu (F2).'] },
  { d: '2026-12-06', es: ['Launcher 0.4.1', 'Arregla el error «not allowed by ACL»: las preguntas del launcher (quitar una versión, restablecer, liberar espacio, comprobaciones antes de jugar) vuelven a funcionar y esperan tu respuesta.'], en: ['Launcher 0.4.1', 'Fixes the “not allowed by ACL” error: the launcher’s questions (remove a version, reset, free space, checks before playing) work again and wait for your answer.'] },
  { d: '2026-12-06', es: ['V1.0.1, versión recomendada', 'Varios arreglos que buscan acabar con el cierre «device hung» en el mundo en RX 9000 y RX 6000, la ventana ya no debería poner «No responde» al preparar los pipelines, presupuesto de texturas menor en tarjetas de 8 GB o menos y nuevo aspecto oscuro del menú F1 y del panel F9. Una partida de prueba de 23 minutos sin cuelgue (22,9 FPS de mediana); aún sin demostrar en partidas largas.'], en: ['V1.0.1, recommended version', 'Several fixes that target the in-world “device hung” crash on RX 9000 and RX 6000, the window should no longer show “Not responding” while pipelines are prepared, a smaller texture budget on cards with 8 GB or less and a new dark look for the F1 menu and the F9 overlay. One 23-minute test session without a hang (median 22.9 FPS); not yet proven in longer sessions.'] },
  { d: '2026-12-06', es: ['Launcher 0.5.0', 'Bogdy Menu (F2) pasa a ser el único menú de mods opcional y se instala desde el zip de la versión, sin descargar nada; aviso antes de jugar en gráficas RDNA 1 y con una tabla gráfica equivocada; la lista de versiones pagina más allá de 50.'], en: ['Launcher 0.5.0', 'Bogdy Menu (F2) becomes the only optional mod menu and installs from the version’s zip, with no download; a warning before play on RDNA 1 cards and with a wrong graphics table; the release list pages past 50 entries.'] },
  { d: '2026-12-06', es: ['V1.1, versión recomendada', 'Un poco más de FPS (mediana 21,6 frente a 20,0 en una sesión de 14 minutos), arreglos de partículas, ajustes por defecto nuevos y Bogdy Menu incluido. Va con el launcher 0.5.0.'], en: ['V1.1, recommended version', 'A little more FPS (median 21.6 against 20.0 in one 14-minute session), particle fixes, new default settings and Bogdy Menu included. Comes with launcher 0.5.0.'] },
];
const FEATURES = [
  [['Pensado para AMD', 'Traducción de shaders y compilación znver2 para Ryzen (Zen 2 o posterior) y Radeon; hay otra compilación genérica.'], ['Made for AMD', 'Shader translation and a znver2 build for Ryzen (Zen 2 or newer) and Radeon; there is a generic build too.']],
  [['AMD FSR 4 y FSR 3', 'Escalado con el SDK oficial de AMD y generación de fotogramas 2X opcional.'], ['AMD FSR 4 and FSR 3', 'Upscaling with AMD’s official SDK and optional 2X frame generation.']],
  [['Modos de imagen', 'Series X por defecto; Series S con FSR a elegir.'], ['Picture modes', 'Series X by default; Series S with FSR selectable.']],
  [['Menú F1 en el juego', 'Imagen, FSR, filtrado de texturas, FPS y pantalla completa, con guardar y reiniciar.'], ['In-game F1 menu', 'Picture, FSR, texture filtering, FPS and full screen, with save and restart.']],
  [['Launcher propio', 'Instala varias versiones, comprueba su SHA-256, analiza tu PC y compara tus partidas.'], ['Its own launcher', 'Installs several versions, checks their SHA-256, analyses your PC and compares your sessions.']],
  [['Jugar en el móvil (experimental)', 'Con Sunshine en el PC y Moonlight en Android o iPhone; el launcher lo explica en seis pasos.'], ['Play on your phone (experimental)', 'With Sunshine on the PC and Moonlight on Android or iPhone; the launcher explains it in six steps.']],
  [['Gestor de partidas', 'Copias de seguridad, cambio de partida, importar partidas de otro PC (carpeta o .zip) y empezar de cero desde el launcher.'], ['Save manager', 'Back up, switch, import saves from another PC (folder or .zip) or start over from the launcher.']],
  [['Preparación de shaders', 'Se preparan antes de jugar para reducir los tirones.'], ['Shader preparation', 'Prepared before you play, to cut stutter.']],
  [['Ray tracing opcional', 'Experimental y apagado por defecto: más calidad de luz a cambio de FPS.'], ['Optional ray tracing', 'Experimental and off by default: better light at the cost of FPS.']],
];
const STEPS = [
  ['Descarga VIctory-Bogdy-Launcher.exe de nuestras versiones y ábrelo.', 'Download VIctory-Bogdy-Launcher.exe from our releases and open it.'],
  ['En Ajustes, elige la carpeta del juego y tu archivo de tablas BCPack.', 'In Settings, choose the game folder and your BCPack tables file.'],
  ['En Versiones, instala la V1.1, la versión recomendada. El launcher comprueba la descarga.', 'In Versions, install V1.1, the recommended version. The launcher checks the download.'],
  ['En Mi PC, revisa los ajustes recomendados y aplícalos.', 'In My PC, review the recommended settings and apply them.'],
  ['Pulsa Jugar y deja terminar la primera preparación de shaders.', 'Press Play and let the first shader preparation finish.'],
];
const NEEDS = [
  ['Windows 10 u 11 de 64 bits y PowerShell 7.', 'Windows 10 or 11 (64-bit) and PowerShell 7.'],
  ['Una AMD Radeon RX 6000 (RDNA 2) o posterior; las RX 5000 (RDNA 1) no funcionan.', 'An AMD Radeon RX 6000 (RDNA 2) or newer; RX 5000 (RDNA 1) cards do not work.'],
  ['Tu propia copia autorizada del juego, completa y en su carpeta.', 'Your own authorized copy of the game, complete and in its folder.'],
  ['Tus tablas BCPack autorizadas.', 'Your authorized BCPack tables.'],
];
const STATES = [
  ['ok', 'Publicada', 'Released', 'V1.1: versión recomendada (la v1.0.1 y la V1 quedan como anteriores), sobre la base larp con nuestra capa AMD. Launcher 0.5.0 con Bogdy Menu.', 'V1.1: the recommended version (v1.0.1 and V1 stay as previous ones), on the larp base with our AMD layer. Launcher 0.5.0 with Bogdy Menu.'],
  ['ok', 'Hecho', 'Done', 'Arranque, menús, escenas y mundo jugables en AMD; Series X por defecto y Series S a elegir.', 'Start, menus, cutscenes and in-world play on AMD; Series X by default, Series S selectable.'],
  ['ok', 'Funciona', 'Working', 'Escalado AMD FSR 4, generación de fotogramas FSR, menú F1 y launcher con descargas verificadas.', 'AMD FSR 4 upscaling, FSR frame generation, the F1 menu and a launcher with verified downloads.'],
  ['wip', 'En pruebas', 'In testing', 'La V1.1 sigue con los arreglos del cuelgue de GPU 0x887A0006 en RDNA 4 y RDNA 2: una sesión de 14 minutos sin cuelgue, aún sin demostrar en partidas más largas. El menú Bogdy (F2) y el launcher 0.5.0 aún no se han probado dentro del juego.', 'V1.1 keeps the fixes for the 0x887A0006 GPU hang on RDNA 4 and RDNA 2: one 14-minute session without a hang, not yet proven in longer sessions. The Bogdy Menu (F2) and launcher 0.5.0 have not been tested inside the game yet.'],
  ['no', 'Problema conocido', 'Known issue', 'En algunas RDNA 4 y RDNA 2 la GPU se cuelga en el mundo tras 8–20 minutos. La V1.1 mantiene los arreglos; mira Solución de problemas.', 'On some RDNA 4 and RDNA 2 cards the GPU hangs in the world after 8–20 minutes. V1.1 keeps the fixes; see Troubleshooting.'],
  ['no', 'Sin soporte', 'Not supported', 'Radeon RX 5000 (RDNA 1): no tiene mesh shaders ni enhanced barriers. Hace falta una RX 6000 (RDNA 2) o posterior.', 'Radeon RX 5000 (RDNA 1): no mesh shaders or enhanced barriers. An RX 6000 (RDNA 2) or newer is needed.'],
  ['wip', 'Mejorando', 'Improving', 'Coste de CPU y texturas que a veces llegan tarde.', 'CPU cost, and textures that sometimes arrive late.'],
  ['wip', 'Experimental', 'Experimental', 'Ray tracing: opcional y apagado por defecto.', 'Ray tracing: optional, off by default.'],
  ['no', 'Sin conseguir', 'Not reached', '30 FPS reales y estables.', 'A stable 30 real FPS.'],
  ['no', 'Sin probar', 'Not tested', 'Compilación genérica en un PC con Intel.', 'The generic build on an Intel PC.'],
];
// The maintainer's PC, as docs/TEST_PC.md tells it (read from Windows and the AMD driver on 2026-12-03).
const PC_PARTS = [
  [['Procesador', 'Processor'], ['AMD Ryzen 5 3600X (6 núcleos, 12 hilos)', 'AMD Ryzen 5 3600X (6 cores, 12 threads)']],
  [['Placa base', 'Motherboard'], ['Gigabyte B450 AORUS PRO', 'Gigabyte B450 AORUS PRO']],
  [['Memoria', 'Memory'], ['64 GB DDR4 (4 × 16 GB) a 2666 MT/s', '64 GB DDR4 (4 × 16 GB) at 2666 MT/s']],
  [['Gráfica', 'Graphics card'], ['AMD Radeon RX 9060 XT 16 GB', 'AMD Radeon RX 9060 XT 16 GB']],
  [['Almacenamiento', 'Storage'], ['SSD SATA de 1 TB y disco duro de 1 TB', '1 TB SATA SSD and 1 TB hard disk']],
  [['Pantalla', 'Display'], ['2560×1440', '2560×1440']],
];
const PC_SETUP = [
  [['Windows', 'Windows'], ['Windows 11 (26220), plan Alto rendimiento, programación de GPU acelerada por hardware activada', 'Windows 11 (26220), High performance plan, hardware-accelerated GPU scheduling on']],
  [['AMD Adrenalin', 'AMD Adrenalin'], ['26.11.2, perfil personalizado', '26.11.2, custom profile']],
  [['Desactivado en Adrenalin', 'Off in Adrenalin'], ['Radeon Chill, Radeon Boost, Frame Rate Target Control, Instant Replay y superposición de métricas', 'Radeon Chill, Radeon Boost, Frame Rate Target Control, Instant Replay and metrics overlay']],
  [['Sin comprobar', 'Not checked'], ['Anti-Lag, Image Sharpening, FreeSync, AFMF, HYPR-RX, V-Sync y Smart Access Memory', 'Anti-Lag, Image Sharpening, FreeSync, AFMF, HYPR-RX, V-Sync and Smart Access Memory']],
  [['En el port', 'In the port'], ['Series S + AMD FSR Calidad, generación 2X, texturas al 80 %', 'Series S + AMD FSR Quality, 2X frame generation, texture room 80 %']],
];
// The recommended version on the downloads list: the one that runs best, until a newer one runs better.
const RECOMMENDED = 'v1.1.0';
const FAQ = [
  [['¿Incluye el juego?', 'No. El proyecto no incluye ni enlaza archivos del juego, tablas BCPack ni SDK de consola. Tienes que aportar tu copia autorizada.'], ['Does it include the game?', 'No. The project neither includes nor links game files, BCPack tables or console SDKs. You supply your authorized copy.']],
  [['¿Qué ZIP elijo: znver2 o generic?', 'znver2 es para AMD Zen 2 o posterior. generic es para Intel y AMD anteriores, incluidos el Ryzen 3 3200G y el Ryzen 5 3400G, que son Zen+. El genérico aún no se ha probado jugando.'], ['Which ZIP: znver2 or generic?', 'znver2 is for AMD Zen 2 or newer. generic is for Intel and older AMD, including the Ryzen 3 3200G and Ryzen 5 3400G, which are Zen+. The generic one has not been played yet.']],
  [['¿Qué gráfica necesito?', 'Una AMD Radeon RX 6000 (RDNA 2) o posterior. Las RX 5000 (RDNA 1) no tienen mesh shaders ni enhanced barriers y no están soportadas.'], ['Which graphics card do I need?', 'An AMD Radeon RX 6000 (RDNA 2) or newer. RX 5000 (RDNA 1) cards lack mesh shaders and enhanced barriers and are not supported.']],
  [['El juego se cuelga tras unos minutos (0x887A0006)', 'Es un problema conocido en algunas RDNA 4 y RDNA 2, tras 8–20 minutos en el mundo. Actualiza a la V1.1, que mantiene los arreglos; si sigue pasando mira Solución de problemas (docs/TROUBLESHOOTING.md).'], ['The game hangs after a few minutes (0x887A0006)', 'It is a known issue on some RDNA 4 and RDNA 2 cards, after 8–20 minutes in the world. Update to V1.1, which keeps the fixes; if it still happens see Troubleshooting (docs/TROUBLESHOOTING.md).']],
  [['¿Dónde está crashes.log?', 'En %LOCALAPPDATA%\\VIctoryBogdy\\data\\7952987A\\crashes.log. Pega la ruta en la barra de direcciones del Explorador de archivos. Si el juego se cierra, mándanos sus últimas 10 a 20 líneas, sin tu nombre de usuario en las rutas.'], ['Where is crashes.log?', 'In %LOCALAPPDATA%\\VIctoryBogdy\\data\\7952987A\\crashes.log. Paste the path into the File Explorer address bar. If the game closes, send us its last 10 to 20 lines, with your user name removed from any path.']],
  [['¿Por qué no llega a 30 FPS?', 'El límite está en el procesador: hay que traducir miles de dibujos por fotograma. Es lo que más trabajamos en cada versión.'], ['Why not 30 FPS?', 'The limit is the processor: thousands of draws are translated every frame. It is what we work on most in each version.']],
  [['¿Los fotogramas generados cuentan en los FPS de esta página?', 'No. Todos los FPS de esta página son reales, sin generación de fotogramas.'], ['Do generated frames count in this page’s FPS?', 'No. All FPS on this page are real, without frame generation.']],
  [['¿Cómo aviso de un problema?', 'Juega unos minutos, abre Rendimiento en el launcher y crea la incidencia desde allí. No subas partidas, registros completos ni datos personales.'], ['How do I report a problem?', 'Play a few minutes, open Performance in the launcher and create the issue from there. Do not upload saves, full logs or personal data.']],
];
