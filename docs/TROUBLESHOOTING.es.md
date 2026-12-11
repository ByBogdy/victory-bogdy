# Errores comunes y soluciones

[English](TROUBLESHOOTING.md)

Fallos conocidos de V2.1, V2.0, V1 y las betas y qué hacer con cada uno. «Conocido» no significa arreglado.

## Tarjetas gráficas compatibles

V2.1 tiene una ruta AMD Radeon, probada en partida, y una ruta NVIDIA GeForce experimental (sin probar en hardware NVIDIA); las notas de abajo son sobre tarjetas AMD. La ruta AMD necesita una tarjeta **AMD Radeon RX 6000 (RDNA 2) o más nueva**. También son compatibles las RX 7000 (RDNA 3) y las RX 9000 (RDNA 4). En las RX 6000 el juego detecta RDNA 2 solo y les aplica arreglos propios. Aún no están probadas en nuestro PC y tienen el mismo cierre en el mundo que se explica más abajo.

**Las RX 5000 (RDNA 1: RX 5500, 5600, 5700) no son compatibles.** Les faltan dos cosas que necesita el juego: los mesh shaders, que dibujan parte del mundo, y las barreras mejoradas de D3D12. En estas tarjetas el juego se para al arrancar con `the host device has no D3D12 enhanced barriers`, o faltan partes del mundo. No se puede arreglar cambiando ajustes. Las tarjetas más antiguas (RX 500, Vega) tampoco son compatibles.

## Al abrir el juego

| Qué ves | Por qué | Qué hacer |
| --- | --- | --- |
| `PLAY_AMD.ps1` no está firmado digitalmente | Tienes el código fuente (**Code → Download ZIP**, carpeta `victory-bogdy-main`), que no trae `victory-amd.exe`. | Usa el launcher o el ZIP de Releases. Si te sale con el ZIP de la release: clic derecho en el ZIP → Propiedades → Desbloquear, y extráelo otra vez. No cambies la política de ejecución de Windows. |
| El programa muestra la ayuda y se cierra | Se abrió `victory-amd.exe` directamente. | Arranca desde el launcher o con `scripts\PLAY_AMD.ps1` del ZIP completo. |
| PowerShell 7 is required | Falta PowerShell 7. | Instálalo y abre una terminal nueva. |
| Selected runtime does not match its build manifest | Hay archivos de dos versiones mezclados. | Extrae el ZIP de la release en una carpeta vacía y deja juntos `victory-amd.exe` y `build-info.json`. |
| The required local title executable is missing | La carpeta del juego no es la correcta o el archivo cambió de nombre. | Elige la carpeta correcta y conserva el nombre original. |
| Missing DLLs | Falta una DLL de AMD FSR (`fsr\`), `D3D12Core.dll` (`D3D12\`) o `SDL3.dll` junto a `victory-amd.exe` (el ZIP de la V2.1 las incluye; un antivirus o una extracción incompleta pueden quitarlas). | Ejecuta `scripts\PLAY_AMD.ps1` otra vez: descarga el archivo que falta de su fabricante y comprueba un SHA-256 fijado (`VICTORY_NO_AUTO_DEPS=1` lo desactiva). O extrae de nuevo el ZIP completo. En la V2.0, actualiza al Launcher 1.4.1. |
| AMD PC SDK is missing (betas antiguas) | Se saltó el paso del SDK. | Usa la V2.1, o repite el paso del SDK de esa beta. |
| El registro nombra funciones de `libHttpClient.GDK.dll` que faltan (`HCInitialize`, `HCHttpCallRequestSetUrl`…) y el juego se cierra con `0x80000003` | Esa biblioteca es un archivo del propio juego y no está en la carpeta elegida. El Microsoft GDK público no la trae y no existe ningún paquete de dependencias aparte. | Comprueba que la carpeta es la que tiene `game_scarlett_master.exe`, que `libHttpClient.GDK.dll` está en ella y que el antivirus no la ha puesto en cuarentena. Recupérala de tu propia copia; no la descargues de otros sitios. |
| External format tables are not configured / cannot read | Falta el archivo BCPack o su ruta está mal. | Revisa la ruta en los Ajustes del launcher o en `VICTORY_BCPACK_TABLES`. Este proyecto no proporciona ese archivo. |

## Imagen y rendimiento

| Qué ves | Por qué | Qué hacer |
| --- | --- | --- |
| El primer arranque tarda muchísimo (unos 40 minutos en el equipo de pruebas) o las primeras escenas dan tirones | Se están preparando shaders y pipelines. Pasa una vez; los siguientes arranques son rápidos. | Deja que termine. No compares FPS mientras tanto. |
| **Problema conocido:** la visión lejana se ve borrosa, sobre todo los árboles; los árboles aparecen tarde y las carreteras a velocidad pueden verse borrosas a trozos | No arreglado en la V2.1. Hemos investigado el streaming, el sesgo de samplers, la resolución de render y las distancias de detalle sin arreglo todavía. | Ningún ajuste lo arregla (el render nativo cuesta unos 6 FPS y no lo quita). Seguimos trabajando en ello. [Hilo del problema conocido](https://github.com/ByBogdy/victory-bogdy/issues/160). |
| Pantalla negra la primera vez con trazado de rayos | Se están compilando sus shaders. | Puede tardar varios minutos. Es experimental y usa más VRAM. |
| Los objetos en movimiento se ven dobles | Generación de fotogramas con pocos FPS reales. | Apaga la generación de fotogramas en el menú F1. |
| Líneas finas que parpadean en las franjas de las cinemáticas | Fallo de imagen conocido. | Prueba el experimento `fg-bars` y compara la misma escena. |
| Texturas borrosas o que faltan | Límite conocido de las betas actuales. | Espera unos segundos. Si sigue, informa de la zona, el modo de imagen y la beta. |

## Teclado y mando

| Qué ves | Por qué | Qué hacer |
| --- | --- | --- |
| El mando funciona y el teclado no | En investigación; la causa no está confirmada. | Pulsa F1 para comprobar que el menú de ajustes está cerrado: el juego no recibe teclas mientras está abierto. Haz clic en la ventana del juego. Después informa de la beta y de lo que cambiaste. |
| ¿Qué teclas hacen de mando? | El teclado también funciona como mando. | WASD stick izquierdo, IJKL stick derecho, Enter A, Retroceso B, X e Y, flechas cruceta, Q y E botones superiores, Z y C gatillos, Esc menú, Tab vista. |

## Cierres y códigos de salida (V1)

Cuando V1 se cierra sola, el motivo está en las últimas líneas de `%LOCALAPPDATA%\VIctoryBogdy\data\7952987A\crashes.log`. Los registros completos de cada arranque están en `%LOCALAPPDATA%\VIctoryBogdy\amd-preload-v1\logs`. Pega la ruta en la barra de direcciones del Explorador de archivos para abrirla.

| Qué ves | Por qué | Qué hacer |
| --- | --- | --- |
| Código de salida `78`, mensaje «gráfica no compatible» | La gráfica no tiene mesh shaders ni barreras mejoradas (RDNA 1, por ejemplo RX 5000). El motor los necesita; bajar las texturas no ayuda. | Usa una RX 6000 (RDNA 2) o posterior. `BOGDY_ALLOW_UNSUPPORTED_GPU=1` salta la comprobación, pero lo normal es que se cierre. |
| `device removed` / `device hung` (`0x887A0005` o `0x887A0006`, salida `-2005270523`) | La tarjeta gráfica dejó de responder. Pasa en tarjetas RDNA 4 (RX 9060 XT, RX 9070) y RDNA 2 (RX 6750 XT) tras 8 a 20 minutos en el mundo. Otros ports de AMD también lo tienen, y ninguno lo ha arreglado del todo todavía. | Usa la versión más nueva: la v1.0.1 trae varios arreglos para este caso y aún está en pruebas. Actualiza el driver AMD Adrenalin y quita el overclock o undervolt de la GPU mientras pruebas. Si vuelve a pasar, avísanos con las últimas líneas de `crashes.log`. |
| Fallo de acceso en `amdxc64.dll` (`0xC0000005`, salida `-1073741819`) mientras se preparan los shaders | El compilador de shaders de AMD falla con algunos shaders en RX 9060 XT, 9070 y 9070 XT. | **Arreglado en V1:** la traducción de shaders está corregida y en AMD se salta el shader de cristales rotos `cad3ecfdcdcf2a7d`. Si vuelve a fallar con un driver nuevo, borra `%LOCALAPPDATA%\VIctoryBogdy\bogdy-cache` y mándanos el nombre del shader que sale en el registro. `BOGDY_LEAVE_OUT=<hash de 16 caracteres>` salta un solo shader. |
| `WaterTarget: no host copy of the texture; stopping` (`0xC0000409`, salida `-1073740791`) | El juego usa la tarjeta gráfica equivocada (la integrada de un portátil) o se ha quedado sin memoria de vídeo. | En **Configuración de Windows → Sistema → Pantalla → Gráficos**, pon `victory-amd.exe` en **Alto rendimiento**. En tarjetas de 6 a 8 GB, elige el modo de imagen Series S. Desde la v1.0.1 el registro avisa si antes se perdió la tarjeta, y las de 6 a 8 GB usan solas un presupuesto de texturas menor. |
| Se cierra al arrancar con `0x80000003` (salida `-2147483645`) | Falló una comprobación del motor. La dirección que sale tras `.dll+` en `crashes.log` dice cuál. | Mira la tabla de abajo. |
| La ventana se pone en blanco y dice **No responde** al entrar al mundo | La primera vez que entras al mundo se preparan muchos pipelines. | Espera: no está colgado. La v1.0.1 mantiene visible la pantalla de carga. El launcher prepara los pipelines en segundo plano después de cada descarga. |

### Dirección del cierre en `crashes.log` (`0x80000003`)

La línea es como `unhandled exception 0x80000003 at ...dll+0x3e42541`. Busca la parte `+0x...`:

| Dirección | Cuándo | Causa | Qué hacer |
| --- | --- | --- | --- |
| `+0x3e42541` | Segundos después de la pantalla de título | Falta en la carpeta del juego `data\ttdb\graphics\ttdb_graphics.ttpf` (34.411.776 bytes). | Recupera ese archivo de tu copia completa del juego. |
| `+0x2237178` / `+0x2237320` | En el primer segundo | `appdata0.rpf` falta, tiene otro nombre o está dañado, o `game_scarlett_master.exe` no está en la misma carpeta que los `.rpf`. | Deja el ejecutable junto a `appdata0.rpf` y los demás `.rpf`, y vuelve a elegir esa carpeta en el launcher. |
| `+0x1ce6e13` / `+0x29defb1` | Al arrancar o entre 1 y 4 minutos de carga | Archivos `.rpf` incompletos o dañados, aunque su tamaño parezca correcto. | Comprueba o recupera los archivos del juego. |
| `+0x247af2d` | En el primer fotograma, tras cambiar la resolución de salida | La memoria de la interfaz del juego se quedaba corta para esa resolución. | **Arreglado en V1** con el ejecutable retail del juego. Con otro ejecutable, vuelve a la resolución por defecto. Desde la v1.0.1 el registro lo avisa. |
| `+0x2219650` | Pantallas de arranque, modo de imagen Series S | El modo Series S no admite la resolución nativa sin reescalado. | Elige en F1 una calidad FSR por debajo de *Nativa*, o usa el modo de imagen Series X. |
| `+0x2215c35` / `+0x23cf683` | Tras unos 30 segundos congelado | Saltó la comprobación de cuelgues del propio juego mientras los shaders o el disco estaban ocupados. | Vuelve a arrancar: los pipelines ya preparados se guardan, así que el siguiente arranque llega más lejos. |
| `+0x19f4f58` | Al arrancar, sobre todo con RX 9060 XT | La caché de shaders de AMD ocupa la memoria baja que necesita el juego. | Borra `%LOCALAPPDATA%\AMD\DxcCache` y vuelve a arrancar. |

## ¿Sigue fallando?

[Abre un informe](https://github.com/ByBogdy/victory-bogdy/issues) con la versión, CPU, GPU, versión del driver, modo de imagen y el texto exacto del error. Añade las últimas 10 a 20 líneas de `crashes.log`, quitando tu nombre de usuario de las rutas. No publiques partidas, archivos del juego ni rutas personales completas.
