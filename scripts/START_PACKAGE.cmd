@echo off
rem VIctory Bogdy V2.1: double-click start of the ZIP without the launcher (JUGAR.cmd / PLAY.cmd /
rem PREPARAR.cmd call this). %1 = es | en, %2 = play | prepare.
rem Play: checks PowerShell 7 and the x64 Visual C++ runtime, asks the game folder once and keeps it
rem in game-folder.txt beside victory-amd.exe, then starts scripts\PLAY_AMD.ps1 with the V2.1
rem defaults (Nitidez profile: reverb bypass, no mip bias). Prepare: scripts\PREPARE_AMD.ps1.
rem No delayed expansion and no parenthesised blocks around paths: folder names may hold ! ( ) &.
setlocal EnableExtensions DisableDelayedExpansion
set "LANG_=%~1"
set "MODE_=%~2"
if /i not "%LANG_%"=="en" set "LANG_=es"
if "%MODE_%"=="" set "MODE_=play"
set "ROOT=%~dp0.."
for %%I in ("%ROOT%") do set "ROOT=%%~fI"
set "FOLDER_FILE=%ROOT%\game-folder.txt"

if not exist "%ROOT%\victory-amd.exe" goto no_exe
rem D3D12\D3D12Core.dll, fsr\*.dll and SDL3.dll: PLAY_AMD.ps1 / PREPARE_AMD.ps1 run CHECK_DEPS_AMD.ps1, which
rem fetches a missing one from its maker (pinned SHA-256) or says what to do. Not checked here any more.

where pwsh.exe >nul 2>nul
if not errorlevel 1 goto pwsh_ok
rem No PowerShell 7: offer winget (Microsoft's package manager, official source, hash-checked by winget).
where winget.exe >nul 2>nul
if errorlevel 1 goto no_pwsh
if "%LANG_%"=="es" echo Hace falta PowerShell 7 y no esta instalado. Instalarlo ahora con winget? [S/N]
if "%LANG_%"=="en" echo PowerShell 7 is required and not installed. Install it now with winget? [Y/N]
choice /c SYN /n >nul
if errorlevel 3 goto no_pwsh
winget install --id Microsoft.PowerShell -e --accept-package-agreements --accept-source-agreements
rem winget updates PATH only for new windows: look in the usual place too.
if exist "%ProgramFiles%\PowerShell\7\pwsh.exe" set "PATH=%ProgramFiles%\PowerShell\7;%PATH%"
where pwsh.exe >nul 2>nul
if errorlevel 1 goto no_pwsh
:pwsh_ok

rem The three runtime DLLs beside the program (app-local, as the package ships them) are enough.
if exist "%ROOT%\msvcp140.dll" if exist "%ROOT%\vcruntime140.dll" if exist "%ROOT%\vcruntime140_1.dll" goto vc_ok
reg query "HKLM\SOFTWARE\Microsoft\VisualStudio\14.0\VC\Runtimes\X64" /v Installed >nul 2>nul
if not errorlevel 1 goto vc_ok
reg query "HKLM\SOFTWARE\WOW6432Node\Microsoft\VisualStudio\14.0\VC\Runtimes\X64" /v Installed >nul 2>nul
if errorlevel 1 goto vc_offer
goto vc_ok
:vc_offer
where winget.exe >nul 2>nul
if errorlevel 1 goto no_vc
if "%LANG_%"=="es" echo Falta el Visual C++ Redistributable x64. Instalarlo ahora con winget (pide permiso de administrador)? [S/N]
if "%LANG_%"=="en" echo The x64 Visual C++ Redistributable is missing. Install it now with winget (asks for administrator rights)? [Y/N]
choice /c SYN /n >nul
if errorlevel 3 goto no_vc
winget install --id Microsoft.VCRedist.2015+.x64 -e --accept-package-agreements --accept-source-agreements
reg query "HKLM\SOFTWARE\Microsoft\VisualStudio\14.0\VC\Runtimes\X64" /v Installed >nul 2>nul
if errorlevel 1 goto no_vc
:vc_ok

if /i "%MODE_%"=="prepare" goto prepare

set "GAMEDIR="
set "ASKED=0"
if exist "%FOLDER_FILE%" set /p GAMEDIR=<"%FOLDER_FILE%"
if defined GAMEDIR if exist "%GAMEDIR%\game_scarlett_master.exe" goto play

:ask
echo.
if "%LANG_%"=="es" echo Carpeta del juego: escribe o arrastra aqui la carpeta que contiene game_scarlett_master.exe y pulsa Enter.
if "%LANG_%"=="en" echo Game folder: type or drag here the folder that contains game_scarlett_master.exe and press Enter.
set "GAMEDIR="
set /p GAMEDIR=^>
set /a ASKED+=1
rem Three empty answers (input closed): give up instead of asking for ever.
if not defined GAMEDIR if %ASKED% GEQ 3 goto no_folder
if not defined GAMEDIR goto ask
set "GAMEDIR=%GAMEDIR:"=%"
if "%GAMEDIR:~-1%"=="\" set "GAMEDIR=%GAMEDIR:~0,-1%"
if exist "%GAMEDIR%\game_scarlett_master.exe" goto save
if "%LANG_%"=="es" echo No se encuentra game_scarlett_master.exe en "%GAMEDIR%".
if "%LANG_%"=="en" echo game_scarlett_master.exe is not in "%GAMEDIR%".
goto ask
:save
rem Quoted, so a folder name with & or ( ) is written as it is (no newline; set /p reads it back).
<nul set /p "=%GAMEDIR%" > "%FOLDER_FILE%"
if "%LANG_%"=="es" echo Guardado en game-folder.txt (borralo para elegir otra carpeta).
if "%LANG_%"=="en" echo Saved in game-folder.txt (delete it to choose another folder).

:play
rem The tested V2.1 profile, as the launcher's AMD "Nitidez": reverb bypass; the script's own defaults
rem (VRAM saving, worker counts by CPU) apply as they are.
set "VICTORY_LAUNCHER_SWITCHES=REVERB_BYPASS=1"
pwsh.exe -NoProfile -ExecutionPolicy Bypass -File "%ROOT%\scripts\PLAY_AMD.ps1" -GameDirectory "%GAMEDIR%" -TextureProfile detail
set "CODE=%ERRORLEVEL%"
if "%CODE%"=="0" goto end
echo.
if "%LANG_%"=="es" echo El juego termino con el codigo %CODE%. Los registros estan en %LOCALAPPDATA%\VIctoryBogdy\amd-preload-v1\logs
if "%LANG_%"=="en" echo The game ended with code %CODE%. The logs are in %LOCALAPPDATA%\VIctoryBogdy\amd-preload-v1\logs
pause
goto end

:prepare
pwsh.exe -NoProfile -ExecutionPolicy Bypass -File "%ROOT%\scripts\PREPARE_AMD.ps1"
set "CODE=%ERRORLEVEL%"
pause
goto end

:no_folder
if "%LANG_%"=="es" echo No se indico la carpeta del juego.
if "%LANG_%"=="en" echo No game folder was given.
set "CODE=1"
pause
goto end

:no_exe
if "%LANG_%"=="es" echo No se encuentra victory-amd.exe junto a esta carpeta. Descomprime el ZIP completo.
if "%LANG_%"=="en" echo victory-amd.exe was not found. Extract the whole ZIP.
set "CODE=1"
pause
goto end

:no_dlls
if "%LANG_%"=="es" echo Faltan D3D12\D3D12Core.dll o fsr\*.dll. Descomprime el ZIP completo, con sus carpetas.
if "%LANG_%"=="en" echo D3D12\D3D12Core.dll or fsr\*.dll is missing. Extract the whole ZIP with its folders.
set "CODE=1"
pause
goto end

:no_pwsh
if "%LANG_%"=="es" echo Hace falta PowerShell 7 (pwsh). Instalalo con: winget install --id Microsoft.PowerShell
if "%LANG_%"=="es" echo o desde https://aka.ms/powershell-release?tag=stable y vuelve a abrir este archivo.
if "%LANG_%"=="en" echo PowerShell 7 (pwsh) is required. Install it with: winget install --id Microsoft.PowerShell
if "%LANG_%"=="en" echo or from https://aka.ms/powershell-release?tag=stable and open this file again.
set "CODE=1"
pause
goto end

:no_vc
if "%LANG_%"=="es" echo Hace falta Microsoft Visual C++ Redistributable x64. Instalalo con: winget install --id Microsoft.VCRedist.2015+.x64
if "%LANG_%"=="es" echo o desde https://aka.ms/vs/17/release/vc_redist.x64.exe y vuelve a abrir este archivo.
if "%LANG_%"=="en" echo Microsoft Visual C++ Redistributable x64 is required. Install it with: winget install --id Microsoft.VCRedist.2015+.x64
if "%LANG_%"=="en" echo or from https://aka.ms/vs/17/release/vc_redist.x64.exe and open this file again.
set "CODE=1"
pause
goto end

:end
endlocal & exit /b %CODE%
