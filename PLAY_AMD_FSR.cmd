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
echo Experimental AMD FSR. Generation starts OFF; F1 can enable it in the same scene.
pwsh -NoProfile -ExecutionPolicy RemoteSigned -File "%~dp0scripts\PLAY_AMD.ps1" -Executable "%~dp0victory-amd.exe" -Console series-s -PerformanceProfile portable -FsrFrameGeneration -FrameGenerationStartOff -TextureRoomPercent 80 -NoConsole
set "victory_exit=%errorlevel%"
pause
exit /b %victory_exit%
