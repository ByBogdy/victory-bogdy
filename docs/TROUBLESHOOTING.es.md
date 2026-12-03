# Errores comunes y soluciones

[English](TROUBLESHOOTING.md)

Fallos conocidos de las betas y qué hacer con cada uno. «Conocido» no significa arreglado.

## Al abrir el juego

| Qué ves | Por qué | Qué hacer |
| --- | --- | --- |
| `PLAY_AMD.ps1` no está firmado digitalmente | Tienes el código fuente (**Code → Download ZIP**, carpeta `victory-bogdy-main`), que no trae `victory-amd.exe`. | Usa el launcher o el ZIP de Releases. Si te sale con el ZIP de la release: clic derecho en el ZIP → Propiedades → Desbloquear, y extráelo otra vez. No cambies la política de ejecución de Windows. |
| El programa muestra la ayuda y se cierra | Se abrió `victory-amd.exe` directamente. | Arranca desde el launcher o desde un `.cmd` del ZIP completo. |
| PowerShell 7 is required | Falta PowerShell 7. | Instálalo y abre una terminal nueva. |
| Selected runtime does not match its build manifest | Hay archivos de dos versiones mezclados. | Extrae el ZIP de la release en una carpeta vacía y deja juntos `victory-amd.exe` y `build-info.json`. |
| The required local title executable is missing | La carpeta del juego no es la correcta o el archivo cambió de nombre. | Elige la carpeta correcta y conserva el nombre original. |
| AMD PC SDK is missing | Se saltó el paso del SDK. | Repite el paso 3 de la guía rápida. |
| External format tables are not configured / cannot read | Falta el archivo BCPack o su ruta está mal. | Revisa la ruta en los Ajustes del launcher o en `VICTORY_BCPACK_TABLES`. Este proyecto no proporciona ese archivo. |

## Imagen y rendimiento

| Qué ves | Por qué | Qué hacer |
| --- | --- | --- |
| El primer arranque tarda o las primeras escenas dan tirones | Se están preparando shaders y pipelines. | Deja que termine. No compares FPS mientras tanto. |
| Pantalla negra la primera vez con trazado de rayos | Se están compilando sus shaders. | Puede tardar varios minutos. Es experimental y usa más VRAM. |
| Los objetos en movimiento se ven dobles | Generación de fotogramas con pocos FPS reales. | Apaga la generación de fotogramas en el menú F1. |
| Líneas finas que parpadean en las franjas de las cinemáticas | Fallo de imagen conocido. | Prueba el experimento `fg-bars` y compara la misma escena. |
| Texturas borrosas o que faltan | Límite conocido de las betas actuales. | Espera unos segundos. Si sigue, informa de la zona, el modo de imagen y la beta. |

## Teclado y mando

| Qué ves | Por qué | Qué hacer |
| --- | --- | --- |
| El mando funciona y el teclado no | En investigación; la causa no está confirmada. | Pulsa F1 para comprobar que el menú de ajustes está cerrado: el juego no recibe teclas mientras está abierto. Haz clic en la ventana del juego. Después informa de la beta y de lo que cambiaste. |
| ¿Qué teclas hacen de mando? | El teclado también funciona como mando. | WASD stick izquierdo, IJKL stick derecho, Enter A, Retroceso B, X e Y, flechas cruceta, Q y E botones superiores, Z y C gatillos, Esc menú, Tab vista. |

## ¿Sigue fallando?

[Abre un informe](https://github.com/ByBogdy/victory-bogdy/issues) con la beta, CPU, GPU, driver y el texto exacto del error. No publiques registros completos, partidas, archivos del juego ni rutas personales.
