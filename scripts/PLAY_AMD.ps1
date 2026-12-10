[CmdletBinding()]
# VIctory Bogdy AMD beta23: starts victory-amd.exe (bogdy's engine with VIctory Bogdy's layer) for the
# AMD launcher and by hand. It takes the launcher's arguments of the earlier betas; those that belonged
# to the old engine are accepted and have no effect here (the F1 menu in the game holds the picture
# options now, in its own settings file beside the saves).
param([string]$GameDirectory, [string]$Executable, [string]$LogDirectory,
    # Test runs: other data (saves, settings) and cache folders than the player's own.
    [string]$DataDirectory, [string]$CacheDirectory,
    [ValidateSet('series-x','series-s')][string]$Console='series-x',
    [switch]$SkipPreparation,
    [ValidateSet('baseline','portable')][string]$PerformanceProfile='portable',
    [switch]$FsrUpscale, [switch]$FsrFrameGeneration, [switch]$FrameGenerationStartOff, [switch]$FsrFallback,
    [ValidateRange(50,97)][Nullable[int]]$TextureRoomPercent,
    [ValidateRange(0,8192)][Nullable[int]]$TextureTargetReserveMB,
    [ValidateSet('default','1080p-to-1440p','native-1440p','1080p-fsr')][string]$Picture='default',
    [switch]$NoConsole, [switch]$Intro,
    # Comparison runs only. (No comments inside this ValidateSet: the AMD launcher reads its names from the text.)
    [ValidateSet('none','wave64','threads-default')][string]$Experiment='none'
)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$root = Split-Path $PSScriptRoot -Parent
if ([string]::IsNullOrWhiteSpace($Executable)) { $Executable = Join-Path $root 'victory-amd.exe' }
if (!(Test-Path -LiteralPath $Executable -PathType Leaf)) { throw "victory-amd.exe not found: $Executable" }
if ([string]::IsNullOrWhiteSpace($GameDirectory)) { $GameDirectory = $env:VICTORY_GAME_DIR }
if ([string]::IsNullOrWhiteSpace($GameDirectory)) { $GameDirectory = Read-Host 'Folder containing your authorized local game installation' }
$title = Join-Path (Get-Item -LiteralPath $GameDirectory -ErrorAction Stop).FullName 'game_scarlett_master.exe'
if (!(Test-Path -LiteralPath $title -PathType Leaf)) { throw "game_scarlett_master.exe is not in $GameDirectory" }
foreach ($running in 'victory-amd','game_scarlett_master') {
    if (Get-Process $running -ErrorAction SilentlyContinue) { throw 'The game is already running.' }
}

$home_ = Join-Path ([Environment]::GetFolderPath('LocalApplicationData')) 'VIctoryBogdy'
if ([string]::IsNullOrWhiteSpace($LogDirectory)) { $LogDirectory = Join-Path $home_ 'amd-preload-v1\logs' }
$cache = if ([string]::IsNullOrWhiteSpace($CacheDirectory)) { Join-Path $home_ 'bogdy-cache' } else { $CacheDirectory }
# The saves and the F1 menu's settings file: the same data folder as the earlier betas (the launcher's
# save manager works on it).
$data = if ([string]::IsNullOrWhiteSpace($DataDirectory)) { Join-Path $home_ 'data' } else { $DataDirectory }
New-Item -ItemType Directory -Force $LogDirectory, $cache, $data | Out-Null

# First start: the F1 menu's settings tested and chosen for this release (FSR 4, FSR frame generation,
# 60 fps cap). Never written over a player's own settings file.
$defaultSettings = Join-Path $PSScriptRoot 'default-settings.ini'
$titleData = Join-Path $data '7952987A'
if ((Test-Path -LiteralPath $defaultSettings -PathType Leaf) -and -not (Test-Path -LiteralPath (Join-Path $titleData 'settings.ini'))) {
    New-Item -ItemType Directory -Force $titleData | Out-Null
    Copy-Item -LiteralPath $defaultSettings -Destination (Join-Path $titleData 'settings.ini')
}

# Only this start's own switches reach the engine.
Get-ChildItem env:BOGDY_* | ForEach-Object { Remove-Item "env:$($_.Name)" }
# The launcher's Play page choices (V1.8, launcher 1.3.0): VICTORY_LAUNCHER_SWITCHES="KEY=value;...", only
# these keys (frame generator, HDR, render size). Before V1.8 the launcher's BOGDY_* were cleared above.
if ($env:VICTORY_LAUNCHER_SWITCHES) {
    foreach ($kv in $env:VICTORY_LAUNCHER_SWITCHES.Split(';')) {
        $k, $v = $kv.Split('=', 2)
        if ($k -in @('XESS_FG', 'FRAME_GENERATION', 'HDR', 'UPSCALER_SCALE') -and $v -match '^[A-Za-z0-9.]{1,8}$') { Set-Item "env:BOGDY_$k" $v }
    }
}
# The cache of the engine's earlier name: kept by renaming it (its pipelines are not made again).
$oldCache = Join-Path (Split-Path -Parent $cache) ('la' + 'rp-cache')
if ((Test-Path -LiteralPath $oldCache) -and -not (Test-Path -LiteralPath $cache)) { Rename-Item -LiteralPath $oldCache -NewName (Split-Path -Leaf $cache) }
$env:BOGDY_CACHE_DIR = $cache
$env:BOGDY_DATA_DIR = $data
$env:BOGDY_FSR_PATH = Join-Path $root 'fsr'
if (Test-Path -LiteralPath (Join-Path $root 'dlss')) { $env:BOGDY_DLSS_PATH = Join-Path $root 'dlss' }
$env:BOGDY_DS_TRIGGERS = '1'
$env:BOGDY_PROMPTS = 'auto'
# Pipelines: every logical processor makes them; on AMD, 32-lane waves (half the driver's compile
# time of the long compute pipelines measured on an RX 9060 XT).
$env:BOGDY_PRELOAD_THREADS = 'max'
$env:BOGDY_HOST_MAX_WAVE = '32'
# V1.3: CPU savings that are off in the engine by default, as tested together.
foreach ($name in 'SKIP_EMPTY_LISTS', 'TEX_PRERESERVE', 'TEX_SIZE_ONCE', 'HEAP_PASS_FAST', 'TEXTURE_AT_CACHE',
    'OPT_VIEW_MIRROR', 'OPT_COPY_BATCH', 'OPT_RELEASE_HELD') { Set-Item "env:BOGDY_$name" '1' }
$env:BOGDY_WAIT_SPIN_US = '50'
switch ($Experiment) {
    'wave64' { Remove-Item env:BOGDY_HOST_MAX_WAVE }
    'threads-default' { Remove-Item env:BOGDY_PRELOAD_THREADS }
}

# The F1 menu's picture mode (picture_mode in the settings file beside the saves, or VICTORY_PICTURE_MODE)
# decides the console, as beta22's saved picture did; 'default' (custom) leaves -Console as given.
$pictureMode = $env:VICTORY_PICTURE_MODE
if ([string]::IsNullOrWhiteSpace($pictureMode)) {
    $settingsIni = Get-ChildItem -LiteralPath $data -Directory -ErrorAction SilentlyContinue |
        ForEach-Object { Join-Path $_.FullName 'settings.ini' } | Where-Object { Test-Path -LiteralPath $_ -PathType Leaf } |
        Sort-Object { (Get-Item -LiteralPath $_).LastWriteTime } -Descending | Select-Object -First 1
    if ($settingsIni) {
        $line = Select-String -LiteralPath $settingsIni -Pattern '^\s*picture_mode\s*=\s*([^;#\s]+)' | Select-Object -Last 1
        if ($line) { $pictureMode = $line.Matches[0].Groups[1].Value }
    }
}
$pictureConsole = switch -Regex ($pictureMode) {
    '^(series-s-fsr|series-s)$' { 'series-s' }
    '^(1080p-to-1440p|1080p-fsr|native-1440p|series-x)$' { 'series-x' }
    default { $null }
}
if ($pictureConsole -and $pictureConsole -ne $Console) {
    Write-Host "Picture mode $pictureMode (F1 menu): Xbox $(if ($pictureConsole -eq 'series-x') { 'Series X' } else { 'Series S' }) instead of -Console $Console."
    $Console = $pictureConsole
}

$log = Join-Path $LogDirectory ((Get-Date -Format yyyyMMdd-HHmmss-fff) + '-' + [guid]::NewGuid().ToString('N').Substring(0,8) + '-runtime.log')
$pictureNote = $(if ($Console -eq 'series-x') { 'series-x' } else { 'series-s' })
[ordered]@{ Engine = 'bogdy'; Console = $Console; Picture = $pictureNote; Experiment = $Experiment
    Notes = 'Private launch metadata. No FPS inferred.' } |
    ConvertTo-Json | Set-Content -LiteralPath ($log + '.launch.json') -Encoding utf8

# Streamed-memory budget sized to the card (v1.0.1: 6-8 GB cards ran out of card memory in the world,
# then the water readback stopped the game, 0xC0000409 WaterTarget). 8 GB or less: 2500 MB, 6 GB or
# less: 2000 MB; larger cards keep the title's own. VICTORY_STREAM_BUDGET_MB=<MB> sets it, =0 keeps
# the title's own on any card.
function Get-CardMemoryMB {
    $largest = 0L
    $class = 'HKLM:\SYSTEM\CurrentControlSet\Control\Class\{4d36e968-e325-11ce-bfc1-08002be10318}'
    foreach ($key in (Get-ChildItem -LiteralPath $class -ErrorAction SilentlyContinue)) {
        $value = $null
        try { $value = Get-ItemPropertyValue -LiteralPath $key.PSPath -Name 'HardwareInformation.qwMemorySize' -ErrorAction Stop } catch { continue }
        if ($value -is [byte[]]) { $value = [BitConverter]::ToInt64($value, 0) }
        if ($value -and [int64]$value -gt $largest) { $largest = [int64]$value }
    }
    [int64]($largest / 1MB)
}
$streamBudget = $null
if ($env:VICTORY_STREAM_BUDGET_MB -match '^\s*\d+\s*$') {
    if ([int]$env:VICTORY_STREAM_BUDGET_MB -gt 0) { $streamBudget = [int]$env:VICTORY_STREAM_BUDGET_MB }
} else {
    $cardMB = Get-CardMemoryMB
    if ($cardMB -gt 0 -and $cardMB -le 6656) { $streamBudget = 2000 }
    elseif ($cardMB -gt 6656 -and $cardMB -le 8704) { $streamBudget = 2500 }
    if ($cardMB -gt 0) { Write-Host "Card memory: $cardMB MB; stream budget: $(if ($streamBudget) { "$streamBudget MB" } else { "the title's own" })" }
}
# V1.8 VRAM saving on 8 GB cards or less (measured: peak ~3 GB lower): kept mip levels capped at
# 1024 MB, card memory target 88%, texture heaps best fit (larp #5006). VICTORY_VRAM_SAVING=0 turns it
# off, =1 turns it on on any card.
if (-not (Get-Variable cardMB -ErrorAction SilentlyContinue)) { $cardMB = Get-CardMemoryMB }
$vramSaving = switch -Regex ("$env:VICTORY_VRAM_SAVING") { '^\s*0\s*$' { $false } '^\s*1\s*$' { $true } default { $cardMB -gt 0 -and $cardMB -le 8704 } }
if ($vramSaving) {
    $env:BOGDY_KEPT_MIPS_MB = '1024'; $env:BOGDY_VRAM_TARGET_PCT = '88'; $env:BOGDY_TEXHEAP_FIT = '1'
    Write-Host 'VRAM saving: on (kept mips 1024 MB, target 88%, texture heap best fit)'
}
$arguments = @('run', "`"$title`"", '--execute', '--console', $Console)
if ($streamBudget) { $arguments += @('--stream-budget', "$streamBudget") }
$arguments += '--'
if (!$Intro) { $arguments += '-skipToIIS' }
Write-Host "BY BOGDY 6 PC EDITION (V1.7): Xbox Series $(if ($Console -eq 'series-x') { 'X' } else { 'S' })"
Write-Host 'The first start makes every pipeline before the game takes input: wait for the count at the top to finish.'
Write-Host "Log: $log"
$process = Start-Process -FilePath $Executable -ArgumentList $arguments -WorkingDirectory $root -NoNewWindow -PassThru `
    -RedirectStandardOutput ($log + '.stdout.log') -RedirectStandardError $log
$null = $process.Handle
$process.WaitForExit()
Write-Host "exit $($process.ExitCode)"
# The exit code beside the log (v1.0.1: a run ended with nothing logged). No file at all means
# this window was closed too (the console's close ends both). 1 with no crash: Task Manager or
# another TerminateProcess; 0xC000013A: Ctrl+C / console close; 0xC0000409: fail-fast.
$code = $process.ExitCode
try {
    [ordered]@{
        ExitCode = $code
        ExitCodeHex = ('0x{0:X8}' -f ($code -band 0xFFFFFFFFL))
        Ended = (Get-Date).ToUniversalTime().ToString('o')
    } | ConvertTo-Json | Set-Content -LiteralPath ($log + '.exit.json') -Encoding utf8
} catch { Write-Host "exit code not written: $_" }
exit $process.ExitCode
