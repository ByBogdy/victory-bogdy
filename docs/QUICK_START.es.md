# Cómo arrancar V2.0, paso a paso

**V2.0** ([notas](https://github.com/ByBogdy/victory-bogdy/releases/tag/v2.0.0)) es la versión recomendada. La ruta AMD Radeon está probada en partida; la ruta NVIDIA GeForce es experimental. V1.8 sigue disponible como versión anterior.

Necesitas Windows 10 u 11 de 64 bits, PowerShell 7, el Visual C++ Redistributable x64, un procesador con AVX2/BMI2/FMA (cualquier Ryzen o Intel desde Haswell), una gráfica DirectX 12 compatible, tu instalación local autorizada del juego y sus datos externos requeridos. La descarga no incluye el juego, las tablas BCPack, las DLL de AMD FSR ni `D3D12Core.dll` de Microsoft. Funcionar en el PC del autor no garantiza compatibilidad con todos los equipos.

## Lo más fácil: el Launcher

1. Descarga el [Launcher 1.4.1](https://github.com/ByBogdy/victory-bogdy/releases/download/launcher-v1.4.1/VIctory-Bogdy-Launcher.exe) ([notas](https://github.com/ByBogdy/victory-bogdy/releases/tag/launcher-v1.4.1)). Un Launcher anterior se actualiza solo; si no lo hace, descárgalo otra vez desde ese enlace.
2. Abre `VIctory-Bogdy-Launcher.exe`. En **Ajustes**, selecciona la carpeta que contiene `game_scarlett_master.exe` y tu archivo de tablas BCPack.
3. En **Versiones**, instala **V2.0**. El Launcher comprueba el SHA-256 del ZIP y el ejecutable extraído con `build-info.json`. Después descarga las DLL de AMD FSR desde AMD y `D3D12Core.dll` desde Microsoft, y las verifica con valores SHA-256 fijados.
4. Abre **Mi PC** para revisar los ajustes que recomienda para tu equipo y pulsa **Aplicar** si quieres usarlos.
5. Abre **Jugar**, elige V2.0 y selecciona **AMD** o **NVIDIA** (el Launcher detecta tu gráfica). En AMD, selecciona **Nitidez** para usar el perfil de texturas probado. Deja que termine la primera preparación de shaders y pipelines; solo pasa una vez.

Dentro del juego, **F1** abre el menú de ajustes. Guarda la partida antes de elegir **Guardar y reiniciar**.

## Instalación manual con el ZIP

### 1. Descarga y extrae el ZIP completo

[Descargar el ZIP de V2.0](https://github.com/ByBogdy/victory-bogdy/releases/download/v2.0.0/victory-bogdy-v2.0.0-windows-x64-x86-64-v3.zip). Para verificarlo, ejecuta `Get-FileHash .\victory-bogdy-v2.0.0-windows-x64-x86-64-v3.zip -Algorithm SHA256` y compara con `696a6f67a5d24da2002428942edd67e64bd2ec24304056d35117df370997f2cd`.

En el ZIP, botón derecho → **Extraer todo** en una carpeta nueva, por ejemplo `C:\VIctory-Bogdy`. Estos archivos deben quedarse juntos:

```text
C:\VIctory-Bogdy\
    victory-amd.exe
    build-info.json
    SDL3.dll
    LICENSE, NOTICE.md, README.md, SDL3-LICENSE.txt
    scripts\
        default-settings.ini
        PLAY_AMD.ps1
        PREPARE_AMD.ps1
```

`victory-amd.exe` es el runtime de línea de comandos. Abierto solo, sin argumentos, muestra la ayuda y termina con código 2; al hacer doble clic la consola puede cerrarse enseguida. Arráncalo con el Launcher o con `PLAY_AMD.ps1`.

### 2. Añade las DLL de AMD FSR y de Microsoft

El ZIP no las incluye. Colócalas junto a `victory-amd.exe`:

```text
C:\VIctory-Bogdy\
    victory-amd.exe
    fsr\
        amd_fidelityfx_loader_dx12.dll
        amd_fidelityfx_upscaler_dx12.dll
        amd_fidelityfx_framegeneration_dx12.dll
    D3D12\
        D3D12Core.dll
```

- **AMD FSR:** las tres DLL firmadas del SDK oficial AMD FidelityFX, de [`Kits/FidelityFX/signedbin`](https://github.com/GPUOpen-LibrariesAndSDKs/FidelityFX-SDK/tree/7539ae8b6568ad29ed78a753404351daf3b5cca7/Kits/FidelityFX/signedbin).
- **D3D12Core de Microsoft:** DirectX Agility SDK 1.620.2, paquete NuGet [Microsoft.Direct3D.D3D12 1.620.2](https://www.nuget.org/packages/Microsoft.Direct3D.D3D12/1.620.2). Descarga el paquete, cambia la extensión `.nupkg` por `.zip`, extráelo y copia `build/native/bin/x64/D3D12Core.dll`.

### 3. Instala el Visual C++ Redistributable y PowerShell 7

Instala el [Visual C++ Redistributable x64](https://learn.microsoft.com/cpp/windows/latest-supported-vc-redist) y [PowerShell 7 desde Microsoft](https://learn.microsoft.com/powershell/scripting/install/install-powershell-on-windows). La consola clásica Windows PowerShell 5.1 es otra versión.

### 4. Deja el juego completo en su propia carpeta

No reemplaces ni renombres el ejecutable original. El juego puede quedarse donde ya lo tienes, por ejemplo:

```text
D:\Juegos\Titulo\
    game_scarlett_master.exe
    ... todos los demás archivos y carpetas originales del juego ...
```

Copiar únicamente el EXE del juego a la carpeta del runtime no constituye una instalación completa.

### 5. Indica tu archivo de tablas BCPack y juega

Necesitas un archivo de tablas autorizado y compatible que ya tengas. El proyecto no lo incluye ni proporciona un enlace de descarga. Las texturas que necesitan BCPack no pueden decodificarse si falta.

Dentro de `C:\VIctory-Bogdy`, haz clic derecho en un hueco → **Abrir en Terminal** (o escribe `Set-Location -LiteralPath 'C:\VIctory-Bogdy'`). Cambia el ejemplo por la ruta real de tu archivo:

```powershell
$env:VICTORY_BCPACK_TABLES = 'D:\Mis datos\bcpack-tables.bin'
pwsh -NoProfile -File .\scripts\PLAY_AMD.ps1
```

La variable solo vale para esa terminal; repite los dos comandos al abrir otra. La pregunta `Folder containing your authorized local game installation` significa **«Carpeta donde está el juego»**: escribe la carpeta que contiene `game_scarlett_master.exe` (por ejemplo `D:\Juegos\Titulo`), no la ruta hasta el EXE ni `C:\VIctory-Bogdy`.

El primer inicio prepara los shaders y puede tardar. No compares FPS durante la preparación o la carga inicial.

## Si todavía falla

- **PLAY_AMD.ps1 … is not digitally signed / no está firmado digitalmente:** casi siempre es que bajaste el código con **Code → Download ZIP** (la carpeta se llama `victory-bogdy-main` y no lleva `victory-amd.exe`, así que no puede arrancar el juego). Descarga el ZIP de la versión o usa el Launcher. Si sale con el ZIP de la versión: botón derecho en el ZIP → **Propiedades** → **Desbloquear** → Aceptar, y extráelo otra vez en una carpeta nueva. No hace falta cambiar la directiva de ejecución de Windows.
- **PowerShell 7 is required:** instala PowerShell 7 y vuelve a abrir la terminal.
- **Missing DLLs:** faltan las DLL de AMD FSR o `D3D12Core.dll` junto a `victory-amd.exe`. Actualiza al Launcher 1.4.1 y pulsa **Jugar** otra vez, o coloca las DLL como en el paso 2 de la instalación manual. Si el juego no llega a abrirse, instala también el Visual C++ Redistributable x64.
- **The required local title executable is missing:** revisa la carpeta del paso 5 y conserva el nombre original del archivo.
- **external format tables are not configured / cannot read configured external format tables:** revisa el archivo BCPack en **Ajustes** del Launcher o la variable `VICTORY_BCPACK_TABLES` del paso 5.
- **Selected runtime does not match its build manifest:** extrae otra vez el ZIP completo en una carpeta nueva; conserva juntos el EXE y `build-info.json`.
- Si sigue fallando, [reporta un fallo](https://github.com/ByBogdy/victory-bogdy/issues/new?template=bug_report.yml) con el **mensaje/código exacto**, CPU, GPU, driver y versión de Windows. Para resultados de FPS, [envía un informe de rendimiento](https://github.com/ByBogdy/victory-bogdy/issues/new?template=performance-report.yml). Evita publicar logs completos, partidas o rutas personales.

Descarga solo desde la página oficial de releases: no existe ningún instalador oficial con el juego incluido.

## Discord opcional

Con Discord de escritorio abierto, la partida solicita automáticamente el texto BY BOGDY 6 PC EDITION y la imagen logo. No crees bots ni introduzcas tokens: todos usan la aplicación compartida. Discord respeta tus ajustes de actividad y privacidad. [Detalles](DISCORD_RICH_PRESENCE.md).
