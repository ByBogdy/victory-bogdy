@echo off
title GRAND THEFT AUTO 6 - BY BOGDY
setlocal DisableDelayedExpansion
rem Never run a pwsh that lies in the current folder, only the installed one on PATH.
set "NoDefaultCurrentDirectoryInExePath=1"
where "$PATH:pwsh" >nul 2>nul
if errorlevel 1 (
  echo PowerShell 7 is required. See the installation guide.
  pause
  exit /b 1
)
pwsh -NoProfile -ExecutionPolicy RemoteSigned -File "%~dp0scripts\PREPARE_AMD.ps1" -GameDirectory "%~1"
set "victory_exit=%errorlevel%"
echo.
echo Shader preparation exited with code %victory_exit%.
pause
exit /b %victory_exit%
