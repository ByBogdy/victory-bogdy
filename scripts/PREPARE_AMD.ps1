[CmdletBinding()]
param(
    [string]$Executable,
    [string]$GameDirectory,
    [string[]]$AdditionalPaths=@(),
    [ValidateRange(1,64)][int]$ShaderJobs=4,
    [ValidateRange(1,8)][int]$PipelineJobs=2,
    [ValidateSet('baseline','portable')][string]$PerformanceProfile='baseline',
    # The runtime switches of the run this preparation is for (PLAY_AMD.ps1 passes its -Experiment set):
    # some change the shader cache key (VICTORY_SEAM_LOADS, VICTORY_EARLY_DEPTH) or the pipelines a run
    # records (ray tracing), so they are prepared with the same switches the run starts with.
    [System.Collections.IDictionary]$RuntimeSwitches=@{},
    # Where the private preparation logs go (default: the runtime's own logs folder).
    [string]$LogDirectory,
    [switch]$Diagnostic
)
Set-StrictMode -Version Latest
$ErrorActionPreference='Stop'
# Only VICTORY_ switches with short one-line values; never the folders this script sets itself.
$reserved=@('VICTORY_HOME','VICTORY_GAME_DIR','VICTORY_CACHE_DIR','VICTORY_DATA_DIR')
foreach($key in $RuntimeSwitches.Keys){
    $value=[string]$RuntimeSwitches[$key]
    if([string]$key -cnotmatch '^VICTORY_[A-Z0-9_]{1,60}$' -or [string]$key -in $reserved -or $value -notmatch '^[A-Za-z0-9._+,=-]{0,64}$'){throw "Runtime switch not accepted: $key"}
}
# Beta.16 defaults, as PLAY_AMD.ps1 (Get-DefaultSwitches) starts the run: unless the run's switches name them.
# VICTORY_LOOP_GUARD is in the shader cache key, so a preparation started alone matches a default run.
$switches=[ordered]@{}
foreach($pair in ([ordered]@{VICTORY_BVH_SKIP='1';VICTORY_ASK_FIRST='1';VICTORY_BATCH_TRUST='1';VICTORY_BATCH_EXACT='1';VICTORY_GUARD_REST='500';VICTORY_LOOP_GUARD='0'}).GetEnumerator()){
    if($RuntimeSwitches.Contains($pair.Key)){continue}
    if($pair.Key -eq 'VICTORY_BVH_SKIP' -and ($RuntimeSwitches.Contains('VICTORY_BVH_BUILDER') -or $RuntimeSwitches.Contains('VICTORY_RT_NATIVE'))){continue}
    $switches[$pair.Key]=$pair.Value
}
foreach($key in $RuntimeSwitches.Keys){$switches[[string]$key]=[string]$RuntimeSwitches[$key]}
$RuntimeSwitches=$switches
if(!$Executable){$Executable=Join-Path (Split-Path $PSScriptRoot -Parent) 'victory-amd.exe'}
if(!(Test-Path -LiteralPath $Executable -PathType Leaf)){throw 'Compiled runtime executable is missing.'}
if(!$GameDirectory){$GameDirectory=$env:VICTORY_GAME_DIR}
if(!$GameDirectory){$GameDirectory=Read-Host 'Authorized local game folder'}
$game=Get-Item -LiteralPath $GameDirectory
if(!$game.PSIsContainer){throw 'GameDirectory must be a folder.'}
$archive=Join-Path $game.FullName 'shaders.rpf'
$image=Join-Path $game.FullName 'game_scarlett_master.exe'
foreach($path in @($archive,$image)){if(!(Test-Path -LiteralPath $path -PathType Leaf)){throw 'Required local shader archive or executable is missing.'}}
# A restart from the F1 menu starts this while the previous game may still be saving and closing: wait for it (up to 90 s) instead of failing at once.
$waitUntil=(Get-Date).AddSeconds(90);$told=$false
while(@(Get-Process -Name victory-amd -ErrorAction SilentlyContinue).Count -and (Get-Date) -lt $waitUntil){if(!$told){Write-Host 'Waiting for the previous game to close (up to 90 s)...';$told=$true};Start-Sleep -Milliseconds 500}
if(@(Get-Process -Name victory-amd -ErrorAction SilentlyContinue).Count){throw 'Close the game or other preparation process before preparing the cache.'}
# Scan all supported carriers automatically, without following links. Very large
# archives require a streaming decoder; never read them whole into RAM silently.
$inputs=@{}
$skipped=0
$extensions=@('.rpf','.exe','.dll','.sgd5','.dxbc','.cso','.bin')
foreach($scanRoot in (@($game.FullName)+$AdditionalPaths)){
    foreach($file in Get-ChildItem -LiteralPath $scanRoot -File -Recurse -ErrorAction Stop){
        if(($file.Attributes -band [IO.FileAttributes]::ReparsePoint) -ne 0){continue}
        if($file.Extension.ToLowerInvariant() -notin $extensions){continue}
        if($file.Length -gt 2GB){$skipped++;continue}
        $inputs[$file.FullName]=$file
    }
}
$paths=@($inputs.Keys | Sort-Object)
if(!$paths.Count){throw 'No supported local shader carriers were found.'}
Write-Host "Automatic scan: $($paths.Count) supported files; $skipped files above 2 GiB excluded. Originals remain read only."
if($Diagnostic){Write-Output "Ready: shader workers=$ShaderJobs, pipeline workers=$PipelineJobs. No cache changes in diagnostic mode.";return}
$privateRoot=Join-Path ([Environment]::GetFolderPath('LocalApplicationData')) 'VIctoryBogdy'
$runtimeCacheHome=Join-Path $privateRoot 'amd-preload-v1'
$logs=if($LogDirectory){$LogDirectory}else{Join-Path $runtimeCacheHome 'logs'}
New-Item -ItemType Directory -Path $logs -Force | Out-Null
$log=Join-Path $logs ((Get-Date -Format yyyyMMdd-HHmmss)+'-prepare.log')
$old=@{}
foreach($key in [Environment]::GetEnvironmentVariables('Process').Keys){
    if($key -like 'VICTORY_*'){$old[$key]=[Environment]::GetEnvironmentVariable($key,'Process')}
}
try{
    foreach($key in $old.Keys){[Environment]::SetEnvironmentVariable($key,$null,'Process')}
    $env:VICTORY_HOME=$runtimeCacheHome
    $env:VICTORY_GAME_DIR=$game.FullName
    $env:VICTORY_CACHE_DIR=Join-Path $runtimeCacheHome 'cache'
    $env:VICTORY_DATA_DIR=Join-Path $privateRoot 'data'
    foreach($key in $RuntimeSwitches.Keys){[Environment]::SetEnvironmentVariable([string]$key,[string]$RuntimeSwitches[$key],'Process')}
    if($RuntimeSwitches.Count){Write-Host ('Preparing with the run''s switches: '+(@($RuntimeSwitches.Keys | ForEach-Object { "$_=$($RuntimeSwitches[$_])" }) -join ', '))}
    Write-Host 'Preparing real shaders and previously recorded full PSOs. First preparation may have no PSO catalog yet.'
    Write-Host 'Some pipelines can only be recorded during a title run; a later preparation resumes them.'
    $inventory=@($paths | ForEach-Object { $file=$inputs[$_]; [ordered]@{path=$file.FullName;bytes=$file.Length;modifiedUtc=$file.LastWriteTimeUtc.ToString('o')} })
    [ordered]@{files=$inventory;largeFilesExcluded=$skipped;startedUtc=[DateTime]::UtcNow.ToString('o')} | ConvertTo-Json -Depth 6 | Set-Content -LiteralPath (Join-Path $logs ((Get-Date -Format yyyyMMdd-HHmmss)+'-inputs.json')) -Encoding utf8
    $prepareArgs = @('preload') + $paths + @('--shader-jobs',$ShaderJobs,'--pipeline-jobs',$PipelineJobs)
    if ($PerformanceProfile -eq 'portable') { $prepareArgs += @('--performance-profile','portable') }
    & $Executable @prepareArgs 2>&1 | Tee-Object -FilePath $log
    if($LASTEXITCODE -ne 0){throw 'Preparation failed; completed cache entries and private logs were preserved.'}
    Write-Output "PRIVATE_PREPARATION_LOG=$log"
}finally{
    foreach($key in @($reserved + @($RuntimeSwitches.Keys))){[Environment]::SetEnvironmentVariable([string]$key,$null,'Process')}
    foreach($key in $old.Keys){[Environment]::SetEnvironmentVariable($key,$old[$key],'Process')}
}
