[CmdletBinding()]
# VIctory Bogdy AMD beta23: makes, without the game, every shader translation and pipeline the game
# made in earlier starts (the list in <cache>\pipelines), so that the next start finds them all in its
# caches: the translations (<cache>\shaders), the pipelines' blobs (<cache>\pipelines\blobs) and the
# AMD driver's own shader cache. Same folders and BOGDY_ switches as PLAY_AMD.ps1 (a different switch
# translates differently and the game would not find the entries).
param([string]$Executable, [string]$CacheDirectory, [string]$LogDirectory, [string]$DataDirectory,
    [ValidateSet('none','wave64','threads-default')][string]$Experiment='none'
)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$root = Split-Path $PSScriptRoot -Parent
if ([string]::IsNullOrWhiteSpace($Executable)) { $Executable = Join-Path $root 'victory-amd.exe' }
if (!(Test-Path -LiteralPath $Executable -PathType Leaf)) { throw "victory-amd.exe not found: $Executable" }
# V2.1: the program's own files (fsr\, D3D12\D3D12Core.dll, SDL3.dll) and the Visual C++ runtime: fetched from their makers
# when missing (pinned SHA-256), or said clearly. VICTORY_NO_AUTO_DEPS=1 only reports.
$depsCheck = Join-Path $PSScriptRoot 'CHECK_DEPS_AMD.ps1'
if (Test-Path -LiteralPath $depsCheck -PathType Leaf) {
    & $depsCheck -Root $root
    if ($LASTEXITCODE -ne 0) { throw 'Missing files / Faltan archivos: see the messages above / mira los mensajes de arriba.' }
}
foreach ($running in 'victory-amd','game_scarlett_master') {
    if (Get-Process $running -ErrorAction SilentlyContinue) { throw 'The game is running: prepare before starting it.' }
}
$home_ = Join-Path ([Environment]::GetFolderPath('LocalApplicationData')) 'VIctoryBogdy'
if ([string]::IsNullOrWhiteSpace($CacheDirectory)) { $CacheDirectory = Join-Path $home_ 'bogdy-cache' }
if ([string]::IsNullOrWhiteSpace($LogDirectory)) { $LogDirectory = Join-Path $home_ 'amd-preload-v1\logs' }
$list = Join-Path $CacheDirectory 'pipelines\created-pipelines.bin'
if (!(Test-Path -LiteralPath $list -PathType Leaf)) {
    Write-Host 'No pipeline list yet: the first start of the game makes its pipelines (wait for the count at the top); this script only remakes them afterwards (e.g. after a driver update).'
    Write-Host 'Aun no hay lista de pipelines: la primera partida los crea (espera al contador de arriba); este script solo los rehace despues (p. ej. tras actualizar el driver).'
    exit 0
}
New-Item -ItemType Directory -Force $LogDirectory | Out-Null

# The same switches as PLAY_AMD.ps1 sets for the engine (they are part of the caches' keys).
Get-ChildItem env:BOGDY_* | ForEach-Object { Remove-Item "env:$($_.Name)" }
# The cache of the engine's earlier name: kept by renaming it (its pipelines are not made again).
$oldCache = Join-Path (Split-Path -Parent $CacheDirectory) ('la' + 'rp-cache')
if ((Test-Path -LiteralPath $oldCache) -and -not (Test-Path -LiteralPath $CacheDirectory)) { Rename-Item -LiteralPath $oldCache -NewName (Split-Path -Leaf $CacheDirectory) }
$env:BOGDY_CACHE_DIR = $CacheDirectory
$env:BOGDY_DATA_DIR = if ([string]::IsNullOrWhiteSpace($DataDirectory)) { Join-Path $home_ 'data' } else { $DataDirectory }
$env:BOGDY_FSR_PATH = Join-Path $root 'fsr'
if (Test-Path -LiteralPath (Join-Path $root 'dlss')) { $env:BOGDY_DLSS_PATH = Join-Path $root 'dlss' }
$env:BOGDY_DS_TRIGGERS = '1'
$env:BOGDY_PROMPTS = 'auto'
$env:BOGDY_PRELOAD_THREADS = 'max'
$env:BOGDY_HOST_MAX_WAVE = '32'
switch ($Experiment) {
    'wave64' { Remove-Item env:BOGDY_HOST_MAX_WAVE }
    'threads-default' { Remove-Item env:BOGDY_PRELOAD_THREADS }
}
$log = Join-Path $LogDirectory ((Get-Date -Format yyyyMMdd-HHmmss) + '-prepare.log')
Write-Host "Preparing shaders and pipelines into $CacheDirectory (log: $log)"
$process = Start-Process -FilePath $Executable -ArgumentList @('prepare') -WorkingDirectory $root -NoNewWindow -PassThru `
    -RedirectStandardOutput ($log + '.stdout.log') -RedirectStandardError $log
$null = $process.Handle
$process.WaitForExit()
Get-Content -LiteralPath ($log + '.stdout.log') -Tail 1
Write-Host "exit $($process.ExitCode)"
exit $process.ExitCode
