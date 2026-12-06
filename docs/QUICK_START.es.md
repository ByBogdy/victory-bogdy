# Cómo arrancar beta.22, paso a paso

> **La V1 (1.0.0) es ahora la versión recomendada:** mira el [README](../README.es.md) y las [notas de la V1](https://github.com/ByBogdy/victory-bogdy/releases/tag/v1.0.0). Esta guía es para la beta.22.

Necesitas Windows x64, PowerShell 7, hardware compatible, tu instalación local autorizada del juego y sus datos externos requeridos. Esta descarga contiene el runtime experimental; no incluye el juego, tablas BCPack ni el SDK de AMD. Funcionar en el PC del autor no garantiza compatibilidad con todos los equipos.

> **Lo más fácil:** el [VIctory Bogdy Launcher](https://github.com/ByBogdy/victory-bogdy/blob/experiment/amd-preload/docs/LAUNCHER.md) ([0.4.0](https://github.com/ByBogdy/victory-bogdy/releases/tag/launcher-v0.4.0)) hace por ti los pasos 1, 4 y 5, comprueba el SHA-256 de cada descarga, prepara los shaders en la primera partida de cada modo y te recomienda ajustes para tu PC («Mi PC»). Lo de abajo es la forma manual.

## 1. Descarga el ZIP completo

[Descargar el ZIP de beta.22](https://github.com/ByBogdy/victory-bogdy/releases/download/v0.2.0-beta.22/victory-bogdy-v0.2.0-beta.22-windows-x64-znver2.zip).

En el ZIP, botón derecho → **Extraer todo**. Usa una carpeta nueva, por ejemplo `C:\VIctory-Bogdy`. Abre la carpeta extraída: debes ver estos archivos juntos:

```text
C:\VIctory-Bogdy\
    victory-amd.exe
    PLAY_AMD_1440P.cmd
    PLAY_AMD_FSR.cmd
    PLAY_AMD.cmd
    PREPARE_AMD.cmd
    build-info.json
    scripts\
        PLAY_AMD.ps1
        PREPARE_AMD.ps1
        INSTALL_AMD_FSR.ps1
```

El archivo `victory-amd.exe` de GitHub es el runtime de línea de comandos. Abrirlo solo, sin argumentos, muestra la ayuda y termina con código 2; al hacer doble clic la consola puede cerrarse enseguida. **Para empezar usa el ZIP completo y el lanzador `.cmd`.**

## 2. Deja el juego completo en su propia carpeta

No reemplaces ni renombres el ejecutable original. El juego puede quedarse donde ya lo tienes, por ejemplo:

```text
D:\Juegos\GTA6\
    game_scarlett_master.exe
    ... todos los demás archivos y carpetas originales del juego ...
```

`victory-amd.exe` permanece en `C:\VIctory-Bogdy`. `game_scarlett_master.exe` permanece con el resto del juego. Copiar únicamente el EXE del juego a la carpeta del runtime no constituye una instalación completa.

## 3. Instala PowerShell 7 y el proveedor AMD

Instala [PowerShell 7 desde Microsoft](https://learn.microsoft.com/powershell/scripting/install/install-powershell-on-windows). La consola clásica Windows PowerShell 5.1 es otra versión.

Dentro de `C:\VIctory-Bogdy`, haz clic derecho en un hueco → **Abrir en Terminal**. En Windows que no muestre esa opción, abre PowerShell y escribe `Set-Location -LiteralPath 'C:\VIctory-Bogdy'`. Después copia y ejecuta:

```powershell
pwsh -NoProfile -File .\scripts\INSTALL_AMD_FSR.ps1
```

Este instalador descarga el SDK oficial fijado y verifica las identidades y firmas AMD. Lo guarda en los datos locales de VIctory Bogdy; no necesitas copiar sus DLL dentro de la carpeta del juego.

## 4. Configura tu archivo externo de tablas BCPack

Necesitas un archivo de tablas autorizado y compatible que ya tengas. El proyecto no lo incluye ni proporciona un enlace de descarga. Las texturas que necesitan BCPack no pueden decodificarse si falta; tener el EXE del juego y el SDK AMD no sustituye esas tablas.

En la misma terminal, indica la ruta real de tu archivo. Cambia el ejemplo por tu ruta:

```powershell
$env:VICTORY_BCPACK_TABLES = 'D:\Mis datos\bcpack-tables.bin'
.\PLAY_AMD_FSR.cmd
```

Ese ajuste se aplica a esa terminal y a su proceso hijo. Cuando abras una terminal nueva, repite esos dos comandos. Si ya tienes la variable configurada en tu entorno, puedes abrir directamente `PLAY_AMD_FSR.cmd`.

## 5. Cuando pida la carpeta, pega la del juego

La pregunta `Folder containing your authorized local game installation` significa **«Carpeta donde está el juego»**. Con el ejemplo anterior, escribe:

```text
D:\Juegos\GTA6
```

Pulsa Enter. Debe ser la carpeta que contiene `game_scarlett_master.exe`, no la ruta hasta el archivo y no `C:\VIctory-Bogdy`.

La primera preparación puede tardar. El lanzador prepara shaders y luego intenta iniciar el juego. Generación de frames empieza apagada. No compares FPS durante la preparación o carga inicial.

## Si todavía falla

- **PLAY_AMD.ps1 … is not digitally signed / no está firmado digitalmente:** casi siempre es que bajaste el código con **Code → Download ZIP** (la carpeta se llama `victory-bogdy-main` y no lleva `victory-amd.exe`, así que no puede arrancar el juego). Descarga el ZIP de la versión o usa el launcher. Si sale con el ZIP de la versión: botón derecho en el ZIP → **Propiedades** → **Desbloquear** → Aceptar, y extráelo otra vez en una carpeta nueva. No hace falta cambiar la directiva de ejecución de Windows.
- **PowerShell 7 is required:** instala PowerShell 7 y vuelve a abrir la terminal.
- **The required local title executable is missing:** revisa la carpeta del paso 5 y conserva su nombre original.
- **AMD PC SDK is missing:** repite el instalador del paso 3 dentro de la carpeta extraída.
- **external format tables are not configured / cannot read configured external format tables:** revisa la variable y el archivo del paso 4.
- **Selected runtime does not match its build manifest:** extrae otra vez el ZIP completo en una carpeta nueva; conserva el EXE y `build-info.json` de la misma versión.
- Si sigue cerrándose, comparte el **mensaje/código exacto**, CPU, GPU y versión de Windows. Evita publicar logs completos, partidas o rutas personales.

Beta.19 es experimental y está compilada para `znver2`. No se garantiza que arranque o rinda igual en todos los procesadores y gráficas. `PLAY_AMD_1440P.cmd` da la mejor imagen en una pantalla 1440p; `PLAY_AMD_FSR.cmd` es el modo Series S + AMD FSR, y los dos preparan igual. Dentro del juego, **F1** abre el menú de ajustes AMD: guarda en el juego antes de usar «SAVE AND RESTART NOW». Los unos 18 FPS en el mundo a 1440p sin parpadeo en el bosque corresponden a una prueba del autor; siguen pendientes pruebas prolongadas, la calidad de imagen completa y guardar/cargar. Descarga solo desde la página oficial de releases: no existe ningún instalador oficial con el juego incluido.

## Discord opcional

Con Discord de escritorio abierto, la partida solicita automáticamente el texto JUGANDO EN PC - GTA 6 BY BOGDY y la imagen logo. No crees bots ni introduzcas tokens: todos usan la aplicación compartida. Discord respeta tus ajustes de actividad y privacidad. [Detalles](DISCORD_RICH_PRESENCE.md).
