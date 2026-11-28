[CmdletBinding()]
param([string]$GameDirectory, [string]$Executable, [switch]$InspectOnly, [string]$LogDirectory,
    [ValidateSet('alpha','amd-preload-v1')][string]$CacheProfile='amd-preload-v1',
    [ValidateSet('series-x','series-s')][string]$Console='series-s',
    [switch]$SkipPreparation)
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent
if ([string]::IsNullOrWhiteSpace($GameDirectory)) { $GameDirectory = $env:VICTORY_GAME_DIR }
if ([string]::IsNullOrWhiteSpace($GameDirectory)) { $GameDirectory = Read-Host 'Folder containing your authorized local game installation' }
$folder = Get-Item -LiteralPath $GameDirectory -ErrorAction Stop
if (!$folder.PSIsContainer) { throw 'GameDirectory must be a directory.' }
$image = Join-Path $folder.FullName 'game_scarlett_master.exe'
if (!(Test-Path -LiteralPath $image -PathType Leaf)) { throw 'The required local title executable is missing.' }
if (!$Executable) { $Executable = Join-Path $root 'victory-amd.exe' }
if (!(Test-Path -LiteralPath $Executable -PathType Leaf)) { throw 'victory-amd.exe is missing; extract the complete release package or pass -Executable.' }
if (!$InspectOnly -and !$SkipPreparation -and $CacheProfile -eq 'amd-preload-v1') {
    & (Join-Path $PSScriptRoot 'PREPARE_AMD.ps1') -Executable $Executable -GameDirectory $folder.FullName
}
$privateRoot = Join-Path ([Environment]::GetFolderPath('LocalApplicationData')) 'VIctoryBogdy'
$runtimeHome = if ($CacheProfile -eq 'alpha') { $privateRoot } else { Join-Path $privateRoot 'amd-preload-v1' }
if (!$LogDirectory) { $LogDirectory = Join-Path $runtimeHome 'logs' }
New-Item -ItemType Directory -Path $LogDirectory -Force | Out-Null
$log = Join-Path $LogDirectory ((Get-Date -Format yyyyMMdd-HHmmss) + '-runtime.log')
$previous = @{}
foreach ($key in [Environment]::GetEnvironmentVariables('Process').Keys) {
    if ($key -like 'VICTORY_*') { $previous[$key] = [Environment]::GetEnvironmentVariable($key,'Process') }
}
try {
    foreach ($key in $previous.Keys) { [Environment]::SetEnvironmentVariable($key,$null,'Process') }
    $env:VICTORY_GAME_DIR = $folder.FullName
    $env:VICTORY_HOME = $runtimeHome
    $env:VICTORY_CACHE_DIR = Join-Path $runtimeHome 'cache'
    $env:VICTORY_DATA_DIR = Join-Path $privateRoot 'data'
    # An explicitly configured external table file is private and optional.
    if ($previous.ContainsKey('VICTORY_BCPACK_TABLES')) { $env:VICTORY_BCPACK_TABLES = $previous['VICTORY_BCPACK_TABLES'] }
    Write-Host 'Experimental runtime. Gameplay, FSR and 30 FPS have not been verified.'
    Write-Host 'Licensing is not granted automatically. Required external codec tables are not included.'
    if ($InspectOnly) { & $Executable inspect $image 2>&1 | Tee-Object -FilePath $log }
    else { & $Executable run $image --execute --console $Console 2>&1 | Tee-Object -FilePath $log }
    $result = $LASTEXITCODE
    Write-Host "Private log: $log"
    Write-Host 'Do not upload this raw log without removing private and proprietary details.'
    if ($result -ne 0) { throw "Runtime exited with code $result. Inspect the private log." }
} finally {
    foreach ($key in @('VICTORY_HOME','VICTORY_GAME_DIR','VICTORY_CACHE_DIR','VICTORY_DATA_DIR','VICTORY_BCPACK_TABLES')) {
        [Environment]::SetEnvironmentVariable($key,$null,'Process')
    }
    foreach ($key in $previous.Keys) { [Environment]::SetEnvironmentVariable($key,$previous[$key],'Process') }
}
