# VIctory Bogdy V2.1

## Español

**Descomprime y doble clic.** Este ZIP trae todo lo necesario para jugar sin el launcher: el programa,
`SDL3.dll`, `D3D12\D3D12Core.dll` (DirectX Agility SDK 1.620.2), `fsr\` (AMD FSR SDK 2.4.0), los
shaders de sustitución y los scripts.

1. Descomprime el ZIP completo (con sus carpetas) en una carpeta tuya, por ejemplo `C:\VIctoryBogdy`.
2. Doble clic en **`JUGAR.cmd`**. La primera vez te pide la carpeta del juego (la que contiene
   `game_scarlett_master.exe`; puedes arrastrarla a la ventana) y la guarda en `game-folder.txt`.
   Para cambiarla, borra ese archivo.
3. La primera partida crea todos los pipelines antes de aceptar controles: espera a que termine el
   contador de arriba. Después, **`PREPARAR.cmd`** rehace sin abrir el juego lo que ya se creó (útil
   tras actualizar el driver).

Necesitas Windows x64, un procesador con AVX2/BMI2/FMA, tu propia instalación autorizada del juego,
[PowerShell 7](https://aka.ms/powershell-release?tag=stable) (`winget install --id Microsoft.PowerShell`)
y el [Visual C++ Redistributable x64](https://aka.ms/vs/17/release/vc_redist.x64.exe). `JUGAR.cmd`
comprueba ambos y te dice qué falta. AMD Radeon está probado en partida; NVIDIA es experimental
(DLSS no viene en el ZIP: lo descarga el launcher desde NVIDIA).

Si falta `SDL3.dll`, `D3D12\D3D12Core.dll` o `fsr\*.dll` (por ejemplo, un antivirus los borró), el script los vuelve a bajar del sitio oficial (AMD, Microsoft, SDL) y comprueba su SHA-256 antes de usarlos; sin internet te dice qué falta. Si falta PowerShell 7 o el Visual C++ Redistributable, `JUGAR.cmd` ofrece instalarlos con `winget`. El menú del juego (F2, Bogdy Menu) es opcional y no viene en este ZIP: se instala desde el launcher o desde su página de versiones.

`JUGAR.cmd` arranca con el perfil probado de V2.1 (Nitidez: reverb directa, ahorro de VRAM, hilos
ajustados a tu CPU). Los ajustes de imagen están en el menú **F1** del juego. Los registros quedan en
`%LOCALAPPDATA%\VIctoryBogdy\amd-preload-v1\logs`.

## English

**Extract and double-click.** This ZIP holds everything needed to play without the launcher: the
program, `SDL3.dll`, `D3D12\D3D12Core.dll` (DirectX Agility SDK 1.620.2), `fsr\` (AMD FSR SDK 2.4.0),
the replacement shaders and the scripts.

1. Extract the whole ZIP (with its folders) to a folder of your own, for example `C:\VIctoryBogdy`.
2. Double-click **`PLAY.cmd`**. The first time it asks for the game folder (the one holding
   `game_scarlett_master.exe`; you can drag it into the window) and keeps it in `game-folder.txt`.
   Delete that file to choose another folder.
3. The first start makes every pipeline before the game takes input: wait for the count at the top
   to finish. Afterwards **`PREPARAR.cmd`** remakes what was already made without the game (useful
   after a driver update).

You need Windows x64, a processor with AVX2/BMI2/FMA, your own authorized game installation,
[PowerShell 7](https://aka.ms/powershell-release?tag=stable) (`winget install --id Microsoft.PowerShell`)
and the [x64 Visual C++ Redistributable](https://aka.ms/vs/17/release/vc_redist.x64.exe). `PLAY.cmd`
checks both and tells you what is missing. AMD Radeon was tested in gameplay; NVIDIA is experimental
(DLSS is not in the ZIP: the launcher downloads it from NVIDIA).

If `SDL3.dll`, `D3D12\D3D12Core.dll` or `fsr\*.dll` is missing (for example an antivirus removed it), the script downloads it again from its maker (AMD, Microsoft, SDL) and checks its SHA-256 before using it; offline, it tells you what is missing. If PowerShell 7 or the Visual C++ Redistributable is missing, `PLAY.cmd` offers to install them with `winget`. The in-game menu (F2, Bogdy Menu) is optional and is not in this ZIP: install it from the launcher or from its releases page.

`PLAY.cmd` starts with the tested V2.1 profile (Nitidez: reverb bypass, VRAM saving, worker threads
sized to your CPU). Picture settings are in the game's **F1** menu. Logs are written to
`%LOCALAPPDATA%\VIctoryBogdy\amd-preload-v1\logs`.

## Third-party files / Archivos de terceros

`D3D12\D3D12Core.dll` is Microsoft DirectX Agility SDK distributable code; its use is subject to the
Microsoft terms in `licenses\DirectX-Agility-SDK-LICENSE.txt`. The `fsr\` DLLs are AMD's signed
FidelityFX SDK 2.4.0 binaries (MIT, `licenses\AMD-FidelityFX-SDK-2.4.0-license.md`). See `NOTICE.md`.
