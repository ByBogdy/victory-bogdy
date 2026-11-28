[CmdletBinding()]
param([string]$GameDirectory, [string]$Executable, [switch]$InspectOnly, [string]$LogDirectory,
    [ValidateSet('alpha','amd-preload-v1')][string]$CacheProfile='amd-preload-v1',
    [ValidateSet('series-x','series-s')][string]$Console='series-s',
    [switch]$SkipPreparation, [switch]$TextureNoWait,
    [ValidateSet('baseline','portable')][string]$PerformanceProfile='baseline',
    [switch]$FsrUpscale, [switch]$FsrFrameGeneration,
    [ValidateSet('quality','balanced','performance')][string]$FsrQuality='quality',
    [string]$FidelityFxDirectory,
    [switch]$FrameGenerationStartOff,
    [ValidateRange(50,97)][Nullable[int]]$TextureRoomPercent,
    [ValidateRange(0,8192)][Nullable[int]]$TextureTargetReserveMB,
    [ValidateSet('profile','direct')][string]$RecordingMode='profile',
    [switch]$AllowTearing, [switch]$NoConsole, [switch]$NoDiscordPresence)
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
if ($FrameGenerationStartOff -and !$FsrFrameGeneration) { throw 'FrameGenerationStartOff requires FsrFrameGeneration.' }

function Invoke-DirectRuntime([string]$Program,[string[]]$RuntimeArguments,[string]$StderrLog) {
    $start=[Diagnostics.ProcessStartInfo]::new($Program)
    $start.UseShellExecute=$false
    $start.CreateNoWindow=$true
    $start.RedirectStandardOutput=$true
    $start.RedirectStandardError=$true
    # Preserve script-executable support used by tools and synthetic fixtures.
    if ([IO.Path]::GetExtension($Program) -eq '.ps1') {
        $start.FileName=(Get-Command pwsh -ErrorAction Stop).Source
        foreach($arg in @('-NoProfile','-File',$Program)){$start.ArgumentList.Add($arg)}
    }
    foreach($arg in $RuntimeArguments){$start.ArgumentList.Add($arg)}
    $stdout=$null;$stderr=$null;$process=$null
    try {
        $stdout=[IO.File]::Open($StderrLog+'.stdout.log',[IO.FileMode]::CreateNew,[IO.FileAccess]::Write,[IO.FileShare]::ReadWrite)
        $stderr=[IO.File]::Open($StderrLog,[IO.FileMode]::CreateNew,[IO.FileAccess]::Write,[IO.FileShare]::ReadWrite)
        $process=[Diagnostics.Process]::Start($start)
        $outTask=$process.StandardOutput.BaseStream.CopyToAsync($stdout)
        $errTask=$process.StandardError.BaseStream.CopyToAsync($stderr)
        while(!$process.WaitForExit(1000)) {
            if($outTask.IsFaulted -or $errTask.IsFaulted){throw 'Runtime output capture failed.'}
        }
        $null=$outTask.GetAwaiter().GetResult();$null=$errTask.GetAwaiter().GetResult()
        return $process.ExitCode
    } finally {
        if($process){if(!$process.HasExited){$process.Kill($true);$process.WaitForExit()};$process.Dispose()}
        if($stdout){$stdout.Dispose()};if($stderr){$stderr.Dispose()}
    }
}
$root = Split-Path $PSScriptRoot -Parent
if ([string]::IsNullOrWhiteSpace($GameDirectory)) { $GameDirectory = $env:VICTORY_GAME_DIR }
if ([string]::IsNullOrWhiteSpace($GameDirectory)) { $GameDirectory = Read-Host 'Folder containing your authorized local game installation' }
$folder = Get-Item -LiteralPath $GameDirectory -ErrorAction Stop
if (!$folder.PSIsContainer) { throw 'GameDirectory must be a directory.' }
$image = Join-Path $folder.FullName 'game_scarlett_master.exe'
if (!(Test-Path -LiteralPath $image -PathType Leaf)) { throw 'The required local title executable is missing.' }
if (!$Executable) { $Executable = Join-Path $root 'victory-amd.exe' }
if (!(Test-Path -LiteralPath $Executable -PathType Leaf)) { throw 'victory-amd.exe is missing; extract the complete release package or pass -Executable.' }
# Bind the private capture to the artifact actually selected, rather than the source tree HEAD.
$Executable = (Resolve-Path -LiteralPath $Executable).Path
$runtimeHash = (Get-FileHash -LiteralPath $Executable -Algorithm SHA256).Hash.ToLowerInvariant()
$manifestPath = Join-Path (Split-Path $Executable -Parent) 'build-info.json'
$manifest = $null
if (Test-Path -LiteralPath $manifestPath -PathType Leaf) {
    $manifest = Get-Content -LiteralPath $manifestPath -Raw | ConvertFrom-Json
    if ($manifest.executable -ne [IO.Path]::GetFileName($Executable) -or $manifest.sha256 -ne $runtimeHash) {
        throw 'Selected runtime does not match its build manifest.'
    }
}
if (!$InspectOnly -and !$SkipPreparation -and $CacheProfile -eq 'amd-preload-v1') {
    & (Join-Path $PSScriptRoot 'PREPARE_AMD.ps1') -Executable $Executable -GameDirectory $folder.FullName -PerformanceProfile $PerformanceProfile
}
if ($FsrUpscale -or $FsrFrameGeneration) {
    if (!$FidelityFxDirectory) { $FidelityFxDirectory = Join-Path ([Environment]::GetFolderPath('LocalApplicationData')) 'VIctoryBogdy/providers/fidelityfx-v2.4.0' }
    $required = @('amd_fidelityfx_upscaler_dx12.dll')
    if ($FsrFrameGeneration) { $required += @('amd_fidelityfx_loader_dx12.dll','amd_fidelityfx_framegeneration_dx12.dll') }
    foreach ($name in $required) {
        if (!(Test-Path -LiteralPath (Join-Path $FidelityFxDirectory $name) -PathType Leaf)) { throw 'AMD PC SDK is missing. Run scripts/INSTALL_AMD_FSR.ps1 or pass -FidelityFxDirectory.' }
    }
}
$privateRoot = Join-Path ([Environment]::GetFolderPath('LocalApplicationData')) 'VIctoryBogdy'
$runtimeHome = if ($CacheProfile -eq 'alpha') { $privateRoot } else { Join-Path $privateRoot 'amd-preload-v1' }
if (!$LogDirectory) { $LogDirectory = Join-Path $runtimeHome 'logs' }
New-Item -ItemType Directory -Path $LogDirectory -Force | Out-Null
$log = Join-Path $LogDirectory ((Get-Date -Format yyyyMMdd-HHmmss-fff) + '-' + [guid]::NewGuid().ToString('N').Substring(0,8) + '-runtime.log')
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
    # The player's own Discord opt-out (process variable) is kept; -NoDiscordPresence is the switch.
    $presenceOff = $NoDiscordPresence -or ($previous.ContainsKey('VICTORY_DISCORD_PRESENCE') -and $previous['VICTORY_DISCORD_PRESENCE'] -eq '0')
    if ($presenceOff) { $env:VICTORY_DISCORD_PRESENCE = '0' }
    # One-variable experiment: translation settings, PSOs and frame generation are unchanged.
    if ($TextureNoWait) { $env:VICTORY_TEXTURE_NO_WAIT = '1' }
    $capture = [ordered]@{
        CapturedUtc=[DateTime]::UtcNow.ToString('o')
        Executable=$Executable; ExecutableSha256=$runtimeHash
        SourceCommit=$(if ($manifest) { $manifest.sourceCommit } else { $null })
        SourceDirty=$(if ($manifest) { $manifest.sourceDirty } else { $null })
        BuildManifestVerified=($null -ne $manifest)
        Console=$Console; CacheProfile=$CacheProfile
        InspectOnly=[bool]$InspectOnly; SkipPreparation=[bool]$SkipPreparation
        TextureNoWait=[bool]$TextureNoWait
        PerformanceProfile=$PerformanceProfile
        FsrUpscaleRequested=[bool]($FsrUpscale -or $FsrFrameGeneration)
        FsrFrameGenerationRequested=[bool]$FsrFrameGeneration
        FsrQuality=$FsrQuality
        FrameGenerationStartOff=[bool]$FrameGenerationStartOff
        TextureRoomPercent=$TextureRoomPercent
        TextureTargetReserveMB=$TextureTargetReserveMB
        RecordingMode=$RecordingMode;AllowTearingRequested=[bool]$AllowTearing
        DiscordPresence=$(if ($presenceOff) { 'off (player opt-out)' } else { 'optional; Discord settings apply' })
        OutputMode=$(if($NoConsole){'direct-files'}else{'console-tee'})
        RuntimeStderrLog=$log
        RuntimeStdoutLog=$(if($NoConsole){$log+'.stdout.log'}else{$log})
        LauncherOverrides=$(if ($TextureNoWait) { @{VICTORY_TEXTURE_NO_WAIT='1'} } else { @{} })
        Notes='Private launch metadata. Requests are not proof of feature activation. Correlate runtime provider and presentation counters; no FPS inferred.'
    }
    $capture | ConvertTo-Json -Depth 5 | Set-Content -LiteralPath ($log + '.launch.json') -Encoding utf8
    Write-Host ('Texture refresh: ' + $(if ($TextureNoWait) { 'explicit nonblocking override' } elseif ($PerformanceProfile -eq 'portable') { 'portable profile' } else { 'baseline profile' }))
    Write-Host 'Experimental runtime. Stable gameplay, FSR and 30 real FPS have not been verified.'
    Write-Host 'Licensing is not granted automatically. Required external codec tables are not included.'
    if ($InspectOnly) {
        if($NoConsole){$result=Invoke-DirectRuntime $Executable @('inspect',$image) $log}
        else { & $Executable inspect $image 2>&1 | Tee-Object -FilePath $log; $result=$LASTEXITCODE }
    }
    else {
        $runArgs = @('run',$image,'--execute','--console',$Console)
        if ($PerformanceProfile -eq 'portable') { $runArgs += @('--performance-profile','portable') }
        if ($RecordingMode -ne 'profile') { $runArgs += @('--recording-mode',$RecordingMode) }
        if ($AllowTearing) { $runArgs += '--allow-tearing' }
        if ($null -ne $TextureRoomPercent) { $runArgs += @('--texture-room-percent',[string]$TextureRoomPercent) }
        if ($null -ne $TextureTargetReserveMB) { $runArgs += @('--texture-target-reserve-mb',[string]$TextureTargetReserveMB) }
        if ($FrameGenerationStartOff) { $runArgs += '--framegen-start-off' }
        if ($presenceOff) { $runArgs += '--no-discord-presence' }
        if ($FsrUpscale -or $FsrFrameGeneration) {
            $runArgs += @('--fidelityfx-dir',$FidelityFxDirectory,'--fsr-quality',$FsrQuality)
            if ($FsrFrameGeneration) { $runArgs += '--fsr-framegen' } else { $runArgs += '--fsr-upscale' }
        }
        if($NoConsole){$result=Invoke-DirectRuntime $Executable $runArgs $log}
        else { & $Executable @runArgs 2>&1 | Tee-Object -FilePath $log; $result=$LASTEXITCODE }
    }
    $capture['EndedUtc']=[DateTime]::UtcNow.ToString('o');$capture['ExitCode']=$result
    $capture | ConvertTo-Json -Depth 5 | Set-Content -LiteralPath ($log + '.launch.json') -Encoding utf8
    Write-Host "Private log: $log"
    Write-Host 'Do not upload this raw log without removing private and proprietary details.'
    if ($result -ne 0) {
        $hex=[Convert]::ToString([int]$result,16).PadLeft(8,'0').ToUpperInvariant()
        throw "Runtime exited with code $result (0x$hex). Inspect the private log."
    }
} finally {
    foreach ($key in @([Environment]::GetEnvironmentVariables('Process').Keys | Where-Object { $_ -like 'VICTORY_*' })) {
        [Environment]::SetEnvironmentVariable($key,$null,'Process')
    }
    foreach ($key in $previous.Keys) { [Environment]::SetEnvironmentVariable($key,$previous[$key],'Process') }
}
