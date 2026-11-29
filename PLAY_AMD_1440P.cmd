@echo off
title GRAND THEFT AUTO 6 - BY BOGDY
setlocal DisableDelayedExpansion
rem Never run a pwsh that lies in the current folder, only the installed one on PATH.
set "NoDefaultCurrentDirectoryInExePath=1"
where "$PATH:pwsh" >nul 2>nul
if errorlevel 1 (
  echo PowerShell 7 is required.
  pause
  exit /b 1
)
echo Sharper picture: Series X profile, 1920x1080 scene shown at 2560x1440 by the game's own temporal pass.
echo PC FSR is not used in this mode. Choices saved in the F1 menu apply over these.
echo Prepare shaders first if this executable is new to you.
pwsh -NoProfile -ExecutionPolicy RemoteSigned -File "%~dp0scripts\PLAY_AMD.ps1" -Executable "%~dp0victory-amd.exe" -GameDirectory "%~1" -Console series-x -PerformanceProfile portable -Picture 1080p-to-1440p -TextureRoomPercent 80 -TextureTargetReserveMB 3072 -NoConsole
set "victory_exit=%errorlevel%"
echo.
echo VIctory Bogdy exited with code %victory_exit%.
pause
exit /b %victory_exit%
