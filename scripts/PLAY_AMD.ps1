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
    [switch]$KeepUploadArenas,
    [switch]$PrecreateMipTextures,
    [switch]$DeduplicateMipUploads,
    [switch]$BatchMipBarriers,
    [switch]$IndexMipUploads,
    [switch]$YieldReadyThreads,
    [switch]$FlushDenormals,
    [switch]$TextureLevelsLog,
    [switch]$MemoryLog,
    [ValidateSet('default','detail','detail-and-streaming','max-distance','model-distance','model-distance-max','far-levels','far-levels-max','far-textures-only','model-distance-only')][string]$TextureProfile='default',
    # Comparison runs only. (No comments inside this ValidateSet: the AMD launcher reads its names from the text.)
    [ValidateSet('none','wave64','threads-default','feed-unlocked','pager-backoff','detile-bands','arena-keep','cpu-pack','reverb-bypass','mip-bias-auto','tree-lod','skyline-lod')][string]$Experiment='none'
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
if ([string]::IsNullOrWhiteSpace($GameDirectory)) { $GameDirectory = $env:VICTORY_GAME_DIR }
if ([string]::IsNullOrWhiteSpace($GameDirectory)) {
    # The folder the launcher already knows (its wizard saved it), so a direct start does not ask again.
    $launcherConfig = Join-Path $env:LOCALAPPDATA 'VIctoryBogdy\launcher\config.json'
    if (Test-Path -LiteralPath $launcherConfig -PathType Leaf) {
        try { $saved = (Get-Content -LiteralPath $launcherConfig -Raw | ConvertFrom-Json).game_dir } catch { $saved = $null }
        if ($saved -and (Test-Path -LiteralPath (Join-Path $saved 'game_scarlett_master.exe') -PathType Leaf)) { $GameDirectory = $saved }
    }
}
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
        if ($k -in @('XESS_FG', 'FRAME_GENERATION', 'FRAME_GENERATOR', 'HDR', 'UPSCALER_SCALE') -and $v -match '^[A-Za-z0-9.]{1,8}$') { Set-Item "env:BOGDY_$k" $v }
        # V2.0: the vendor whose card a hybrid laptop runs on, and NVIDIA's opt-in MFG unlocker.
        elseif ($k -eq 'GPU_VENDOR' -and $v -match '^(AMD|NVIDIA)$') { Set-Item "env:BOGDY_$k" $v }
        elseif ($k -eq 'MFG_UNLOCKER' -and $v -match '^[01]$') { Set-Item "env:BOGDY_$k" $v }
        # V2.0: the vehicle camera's auto-center (on|off|auto); unset leaves it to F1 / controls.ini.
        elseif ($k -eq 'VEHICLE_AUTO_CENTER' -and $v -match '^(on|off|auto)$') { Set-Item "env:BOGDY_$k" $v.ToLowerInvariant() }
        elseif ($k -eq 'REVERB_BYPASS' -and $v -eq '1') { $env:BOGDY_REVERB_BYPASS = '1' }
        # V2.1: the title's stream budget (lower only; 0 = the title's own) and the card budget the
        # layer goes by (--card-budget), both in MB, as VICTORY_STREAM_BUDGET_MB / VICTORY_CARD_BUDGET_MB.
        elseif ($k -eq 'STREAM_BUDGET_MB' -and $v -match '^\d{1,5}$') { $env:VICTORY_STREAM_BUDGET_MB = $v }
        elseif ($k -eq 'CARD_BUDGET_MB' -and $v -match '^\d{1,6}$') { $env:VICTORY_CARD_BUDGET_MB = $v }
    }
}
if ($TextureProfile -ne 'default') {
    $env:BOGDY_GPU_VENDOR = 'AMD'
    # V2.1: the launcher's Nitidez ('detail', 'detail-and-streaming') has no mip bias any more: the
    # player saw no difference and it cost 1-3.6 FPS (COMBO runs). The test profiles keep -0.5.
    if ($TextureProfile -notin 'detail','detail-and-streaming') {
        $env:BOGDY_MIP_BIAS = '-0.5'
        Write-Host 'Texture test: mip bias -0.5'
    }
    else { Write-Host 'Texture profile: detail (no mip bias since V2.1)' }
    if ($TextureProfile -eq 'model-distance-only') {
        $env:BOGDY_LOD_SCALE = '2'
        Write-Host 'Texture test: model LOD scale 2, original texture distances'
    }
    if ($TextureProfile -in 'max-distance','model-distance','model-distance-max','far-levels','far-levels-max') {
        $env:BOGDY_TEX_LOD_DISTANT = '8'
        Write-Host 'Texture test: distant models scale 8'
        if ($TextureProfile -in 'model-distance','far-levels','far-levels-max') {
            $env:BOGDY_LOD_SCALE = '2'
            Write-Host 'Texture test: model LOD scale 2'
        }
        elseif ($TextureProfile -eq 'model-distance-max') {
            $env:BOGDY_LOD_SCALE = '4'
            Write-Host 'Texture test: model LOD scale 4'
        }
    }
    if ($TextureProfile -in 'far-levels','far-textures-only') {
        # The four far-model texture scales (0x54c-0x558) the earlier trials never touched,
        # raised to at least 16/32/64/128 on top of VIctory Bogdy's usual seeds.
        $env:VICTORY_TITLE_DEFAULTS = 'vehicle_lod_bias=0.5,shadow_grass_shadows=0,texture_quality>=2,directional_shadow_quality=1,local_shadow_quality=1,reflection_quality=1,shadow_long_shadows=0,lod_scale=1.5,tex_lod_scale_slod1>=16,tex_lod_scale_slod2>=32,tex_lod_scale_slod3>=64,tex_lod_scale_slod4>=128'
        Write-Host 'Texture test: far model texture levels 1-4 raised'
    }
    elseif ($TextureProfile -eq 'far-levels-max') {
        # far-levels gave a partial gain (the title's 4/8/16/32 made 16/32/64/128): twice that, with
        # trees and imposters at ultra, which that run left at the title's medium.
        $env:VICTORY_TITLE_DEFAULTS = 'vehicle_lod_bias=0.5,shadow_grass_shadows=0,texture_quality>=2,directional_shadow_quality=1,local_shadow_quality=1,reflection_quality=1,shadow_long_shadows=0,lod_scale=1.5,tex_lod_scale_slod1>=32,tex_lod_scale_slod2>=64,tex_lod_scale_slod3>=128,tex_lod_scale_slod4>=256,tree_quality>=3,imposter_quality>=3'
        Write-Host 'Texture test: far model texture levels 1-4 at 8x, trees and imposters ultra'
    }
}

if ($BatchMipBarriers) {
    $env:BOGDY_MIP_BATCH_BARRIERS = '1'
    Write-Host 'Texture test: batch mip upload barriers'
}

if ($IndexMipUploads) {
    $env:BOGDY_MIP_SEEN_INDEX = '1'
    Write-Host 'Texture test: index large mip upload batches'
}

if ($DeduplicateMipUploads -or $TextureProfile -eq 'detail-and-streaming') {
    $env:BOGDY_MIPS_DEDUP = '1'
    Write-Host 'Texture test: deduplicate mip upload retirement'
}

# Diagnostics build only: log, every report, the bound texture views drawn coarser than the title asks.
if ($TextureLevelsLog) {
    $env:BOGDY_LOG = 'info,bogdy_gpu::texlevels=debug'
    Write-Host 'Texture diagnostics: texture levels lines in the log'
}

# V2.1 measuring run: the layer's memory line every 30 s and who owns the D3D12 memory (BOGDY_MEM_OWNERS,
# port of vigilante's LARP_MEM_OWNERS): heap types and creation stacks of the live blocks.
if ($MemoryLog) {
    $env:BOGDY_LOG = if ($env:BOGDY_LOG) { "$env:BOGDY_LOG,bogdy_gpu::hostmem=debug" } else { 'info,bogdy_gpu::hostmem=debug' }
    $env:BOGDY_MEM_OWNERS = '1'
    Write-Host 'Memory diagnostics: memory line and D3D12 memory owners in the log'
}

# AMD comparison with V1.5: retain spare upload arenas for this run.
if ($KeepUploadArenas) {
    $env:BOGDY_GPU_VENDOR = 'AMD'
    $env:BOGDY_UPLOAD_TRIM = '0'
    Write-Host 'Texture comparison: retaining upload arenas (V1.5 policy)'
}

# AMD comparison: prepare GPU textures for requested mip changes off the submit thread.
if ($PrecreateMipTextures) {
    $env:BOGDY_GPU_VENDOR = 'AMD'
    $env:BOGDY_MIP_PRECREATE = '1'
    Write-Host 'Texture comparison: prepare requested mip textures ahead of submission'
}

# The cache of the engine's earlier name: kept by renaming it (its pipelines are not made again).
$oldCache = Join-Path (Split-Path -Parent $cache) ('la' + 'rp-cache')
if ((Test-Path -LiteralPath $oldCache) -and -not (Test-Path -LiteralPath $cache)) { Rename-Item -LiteralPath $oldCache -NewName (Split-Path -Leaf $cache) }
$env:BOGDY_CACHE_DIR = $cache
$env:BOGDY_DATA_DIR = $data
$env:BOGDY_FSR_PATH = Join-Path $root 'fsr'
if (Test-Path -LiteralPath (Join-Path $root 'dlss')) { $env:BOGDY_DLSS_PATH = Join-Path $root 'dlss' }
# V2.1 (GPU hangs #127/#138/#123: no report named the command, DRED was off): after a start that ended in
# a GPU hang, the next start turns on device-removed data (DRED) once, so the log names the command.
$dredMarker = Join-Path $LogDirectory 'gpu-hang-dred-next.txt'
if (Test-Path -LiteralPath $dredMarker -PathType Leaf) {
    $env:BOGDY_D3D12_DRED = '1'
    Write-Host "The last start ended in a GPU hang ($((Get-Content -LiteralPath $dredMarker -TotalCount 1))): DRED on for this start"
    Remove-Item -LiteralPath $dredMarker -Force -ErrorAction SilentlyContinue
}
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
# V2.1 (user-tested COMBO on a 6c/12t Ryzen): fewer of our own threads compete with the title's main
# thread on CPUs with 12 logical processors or fewer: 6 sub-render workers (engine: 8) and 2 world
# workers (engine: half the cores). Larger CPUs keep the engine's own counts.
$logicalProcessors = [Environment]::ProcessorCount
if ($logicalProcessors -le 12) {
    $env:BOGDY_SUBRENDER_WORKERS = '6'; $env:BOGDY_WORLD_WORKERS = '2'
    Write-Host "CPU: $logicalProcessors logical processors; sub-render workers 6, world workers 2"
}
else { Write-Host "CPU: $logicalProcessors logical processors; the engine's own worker counts" }
# V2.1 test3 (user-tested COLAS + NUCLEO, approved): the fed heap's queue per announcing thread
# (BOGDY_FEED_QUEUES=1, port-gellhorn 0.8.0) and a core of its own for the title's main thread
# (BOGDY_CORE_THREADS=main; the engine skips it by itself with BOGDY_CORES=lane). A value already set
# (e.g. 0 to compare) is kept. BOGDY_CORE_WAITS stays off.
if ([string]::IsNullOrWhiteSpace($env:BOGDY_FEED_QUEUES)) { $env:BOGDY_FEED_QUEUES = '1' }
if ([string]::IsNullOrWhiteSpace($env:BOGDY_CORE_THREADS)) { $env:BOGDY_CORE_THREADS = 'main' }
Write-Host "CPU: fed-heap queues $env:BOGDY_FEED_QUEUES, main-thread core $env:BOGDY_CORE_THREADS"
# V2.1 (T3 MAX run, 20 min: 8000+ draws 24.4 FPS vs V2.0 19.6-20.0, road sharp): the rest of what was tested together.
# Each is still overridable by setting the variable (0 turns it off) before this script.
foreach ($pair in @(@('TITLE_PRIORITIES','normal'), @('VODKA_CPU','1'), @('COLD_SKIP','1'), @('SUBMIT153','1'), @('FILL_BATCH','1'), @('HEAP_RETRY','1'))) {
    if ([string]::IsNullOrWhiteSpace([Environment]::GetEnvironmentVariable("BOGDY_$($pair[0])"))) { Set-Item "env:BOGDY_$($pair[0])" $pair[1] }
}
# AMD-only title seeds (this script only): the two seeds the T3 MAX run really had (its other seeds were lost to a cmd '>' and that run had the best roads); the heavier seeds (texture_quality>=2, texture upgrades) cost VRAM and blurred roads.
if ([string]::IsNullOrWhiteSpace($env:VICTORY_TITLE_DEFAULTS)) {
    $env:VICTORY_TITLE_DEFAULTS = 'vehicle_lod_bias=0.5,shadow_grass_shadows=0'
}
Write-Host 'CPU/streaming: title priorities normal, vodka CPU set, submission set, title seeds: vehicle_lod_bias, grass shadows only'
# V2.1 test3: framepace's PR #153 turns BOGDY_MIP_BATCH_BARRIERS on in the engine, but it was measured
# worse on Radeon (V2.0 cpu tests): kept off here unless set (1 to A/B it).
if ([string]::IsNullOrWhiteSpace($env:BOGDY_MIP_BATCH_BARRIERS)) { $env:BOGDY_MIP_BATCH_BARRIERS = '0' }
if ($FlushDenormals) {
    $env:BOGDY_DENORMALS = 'flush'
}

if ($YieldReadyThreads) {
    $env:BOGDY_SLEEP0 = 'switch'
}

switch ($Experiment) {
    'reverb-bypass' { $env:BOGDY_REVERB_BYPASS = '1' }
    'wave64' { Remove-Item env:BOGDY_HOST_MAX_WAVE }
    'threads-default' { Remove-Item env:BOGDY_PRELOAD_THREADS }
    # V2.0 CPU/texture candidates (each off by default in the engine; one opt-in per run for A/B).
    'feed-unlocked' { $env:BOGDY_FEED_UNLOCKED = '1' }
    'pager-backoff' { $env:BOGDY_PAGER_BACKOFF = '1' }
    'detile-bands' { $env:BOGDY_DETILE_BANDS = '1' }
    'arena-keep' { $env:BOGDY_ARENA_KEEP = '256' }
    'cpu-pack' { foreach ($name in 'FEED_UNLOCKED', 'PAGER_BACKOFF', 'DETILE_BANDS') { Set-Item "env:BOGDY_$name" '1' }; $env:BOGDY_ARENA_KEEP = '256' }
    'mip-bias-auto' { $env:BOGDY_SAMPLER_MIP_BIAS = 'auto' }
    'tree-lod' { $env:BOGDY_TREE_LOD_MULT = '1.5' }
    'skyline-lod' { $env:BOGDY_SKYLINE_LOD_MULT = '2' }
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
# V2.1: MVFG chosen in the F1 menu (frame_generator = mvfg): its pictures are shown by the layer's own
# pacer, so AMD's frame generation swap chain (made at the start on RX 9000, BOGDY_FSR_FG_PROXY) is not
# made. Under it MVFG's frames went through AMD's paused swap chain and FSR showed ~3 pictures a second
# after switching back (12-08 logs). BOGDY_FRAME_GENERATOR / BOGDY_FSR_FG_PROXY set by hand win.
$generatorIni = Get-ChildItem -LiteralPath $data -Directory -ErrorAction SilentlyContinue |
    ForEach-Object { Join-Path $_.FullName 'settings.ini' } | Where-Object { Test-Path -LiteralPath $_ -PathType Leaf } |
    Sort-Object { (Get-Item -LiteralPath $_).LastWriteTime } -Descending | Select-Object -First 1
$frameGenerator = $env:BOGDY_FRAME_GENERATOR
if ([string]::IsNullOrWhiteSpace($frameGenerator) -and $generatorIni) {
    $line = Select-String -LiteralPath $generatorIni -Pattern '^\s*frame_generator\s*=\s*([^;#\s]+)' | Select-Object -Last 1
    if ($line) { $frameGenerator = $line.Matches[0].Groups[1].Value }
}
if ("$frameGenerator" -match '^(mvfg|3)$' -and [string]::IsNullOrWhiteSpace($env:BOGDY_FSR_FG_PROXY)) {
    $env:BOGDY_FSR_FG_PROXY = '0'
    Write-Host 'Frame generator: MVFG (F1 menu); the layer paces the frames, not AMD''s swap chain'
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
# VRAM saving (V1.8: 8 GB cards or less, measured peak ~3 GB lower; V2.1: every card, user-tested
# COMBO): kept mip levels capped at 1024 MB, card memory target 88%, texture heaps best fit
# (larp #5006). VICTORY_VRAM_SAVING=0 turns it off.
$vramSaving = "$env:VICTORY_VRAM_SAVING" -notmatch '^\s*0\s*$'
if (-not $vramSaving) { Write-Host 'VRAM saving: off (VICTORY_VRAM_SAVING=0)' }
if ($vramSaving) {
    $env:BOGDY_KEPT_MIPS_MB = '1024'; $env:BOGDY_VRAM_TARGET_PCT = '88'; $env:BOGDY_TEXHEAP_FIT = '1'
    Write-Host 'VRAM saving: on (kept mips 1024 MB, target 88%, texture heap best fit)'
}
# V2.1: the launcher's "texture room %" (-TextureRoomPercent, 50-97; dead before V2.1) is the card
# memory target as a share of the budget (BOGDY_VRAM_TARGET_PCT, the engine takes 50-95). 80 is the
# untouched default of launchers up to 1.4.0, which always send it: it keeps the target above.
if ($null -ne $TextureRoomPercent -and $TextureRoomPercent -ne 80) {
    $env:BOGDY_VRAM_TARGET_PCT = "$([Math]::Min([int]$TextureRoomPercent, 95))"
    Write-Host "Texture room: card memory target $env:BOGDY_VRAM_TARGET_PCT% of the budget"
}
elseif ($null -ne $TextureRoomPercent) { Write-Host 'Texture room: 80 (launcher default), target unchanged' }
# The card memory budget the layer goes by (VICTORY_CARD_BUDGET_MB, MB; lower than the system's only).
$cardBudget = $null
if ("$env:VICTORY_CARD_BUDGET_MB" -match '^\s*\d+\s*$' -and [int]$env:VICTORY_CARD_BUDGET_MB -ge 1024) {
    $cardBudget = [int]$env:VICTORY_CARD_BUDGET_MB
    Write-Host "Card budget: $cardBudget MB"
}
$arguments = @('run', "`"$title`"", '--execute', '--console', $Console)
if ($streamBudget) { $arguments += @('--stream-budget', "$streamBudget") }
if ($cardBudget) { $arguments += @('--card-budget', "$cardBudget") }
$arguments += '--'
if (!$Intro) { $arguments += '-skipToIIS' }
Write-Host "BY BOGDY 6 PC EDITION (V2.1): Xbox Series $(if ($Console -eq 'series-x') { 'X' } else { 'S' })"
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
# A GPU hang (device removed / DEVICE_HUNG, or the title's watchdog after no frame for 20 s): mark the next
# start for DRED (above). Not after a clean exit or a console close.
if ($code -ne 0 -and ($code -band 0xFFFFFFFFL) -ne 0xC000013AL -and (Test-Path -LiteralPath $log -PathType Leaf)) {
    try {
        $hang = Get-Content -LiteralPath $log -Tail 3000 | Select-String -Pattern 'host GPU device removed|DXGI_ERROR_DEVICE_HUNG|stall: no frame begun' | Select-Object -Last 1
        if ($hang) {
            "$(Split-Path -Leaf $log): $($hang.Line.Trim())" | Set-Content -LiteralPath $dredMarker -Encoding utf8
            Write-Host 'GPU hang found in the log: the next start turns on DRED to name the command.'
        }
    } catch { Write-Host "GPU hang check skipped: $_" }
}
exit $process.ExitCode
