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
    [switch]$AllowTearing, [switch]$NoConsole, [switch]$NoDiscordPresence,
    # Series X picture: the title's own 2560x1440 output, its scene drawn at 1920x1080 or at 1440p.
    [ValidateSet('default','1080p-to-1440p','native-1440p')][string]$Picture='default',
    # The F1 menu's saved choices (applied over this launcher's own unless -IgnoreSavedSettings).
    [string]$SettingsFile, [switch]$IgnoreSavedSettings,
    # Texture filtering: the title's own, or 16x where the title already filters anisotropically.
    [ValidateSet('title','16')][string]$Anisotropy='title',
    # Comparison runs only: a fixed, named set of runtime switches (see docs/PERFORMANCE_EXPERIMENTS.md).
    [ValidateSet('none','ro-off','beta8-defaults','fewer-threads','listed-batch','beta10-extra','fault-ask-old','sky-log','force-linear','stale-off','stale-old','textures-extra','sky-sharp')][string]$Experiment='none')
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
# Named comparison sets; nothing else from the caller's environment reaches the runtime.
# The portable profile keeps a value set here instead of its own.
function Get-ExperimentSwitches([string]$Name) {
    switch ($Name) {
        'ro-off' { return [ordered]@{ VICTORY_GPU_RO_SKIP = '0' } }
        'beta10-extra' { return [ordered]@{ VICTORY_MERGE_STRIPES = '1'; VICTORY_BURY_THREAD = '1'; VICTORY_TITLE_AFFINITY = 'ignore' } }
        'fault-ask-old' { return [ordered]@{ VICTORY_FAULT_ASK = '1' } }
        'stale-old' { return [ordered]@{ VICTORY_STALE_TEXTURES = 'start' } }
        'textures-extra' { return [ordered]@{ VICTORY_SMALL_WHEN_FULL = '1'; VICTORY_TEXTURE_PRIORITY = '1'; VICTORY_RECHECK_LAST = '1'; VICTORY_KEPT_SWEEP = '120' } }
        'sky-sharp' { return [ordered]@{ VICTORY_EARLY_NOT = 'all'; VICTORY_UPSCALE_LOD_BIAS = '-0.4' } }
        'stale-off' { return [ordered]@{ VICTORY_STALE_TEXTURES = '0' } }
        'sky-log' { return [ordered]@{ VICTORY_SKY_SAMPLERS = '1' } }
        'force-linear' { return [ordered]@{ VICTORY_FORCE_LINEAR = '1' } }
        'listed-batch' { return [ordered]@{ VICTORY_LISTED_BATCH = '1' } }
        'fewer-threads' { return [ordered]@{ VICTORY_THIN_THREADS = '6'; VICTORY_PIPELINE_WORKERS = '4'; VICTORY_DSTORAGE_WORKERS = '6' } }
        'beta8-defaults' { return [ordered]@{ VICTORY_CARD_AWAKE = '1'; VICTORY_PLACED_ORDER = '0'; VICTORY_FAULT_UNLOCKED = '0'; VICTORY_PASSES_HOT = '0'; VICTORY_TEXSPK_PASS_MS = '0' } }
        default { return [ordered]@{} }
    }
}
$launchParameters = @{} + $PSBoundParameters
if (!$SettingsFile) { $SettingsFile = Join-Path ([Environment]::GetFolderPath('LocalApplicationData')) 'VIctoryBogdy/amd-settings.txt' }
# Only these keys and values are taken from the menu's file; anything else in it is ignored.
$menuAllowed = [ordered]@{
    VICTORY_MENU_PICTURE = @('series-s-fsr','series-s','1080p-to-1440p','native-1440p','series-x')
    VICTORY_MENU_FSR_QUALITY = @('quality','balanced','performance')
    VICTORY_MENU_FRAMEGEN = @('0','2')
    VICTORY_FPS_LINE = @('0','1'); VICTORY_PANEL = @('0','1')
    VICTORY_FULLSCREEN = @('','1'); VICTORY_MOUSE_CAPTURE = @('','1'); VICTORY_IME_ENGLISH = @('','1')
    VICTORY_DISCORD_PRESENCE = @('','0')
    VICTORY_ANISOTROPY = @('','16')
}
$menuSaved = [ordered]@{}
if (!$IgnoreSavedSettings -and (Test-Path -LiteralPath $SettingsFile -PathType Leaf)) {
    foreach ($line in Get-Content -LiteralPath $SettingsFile -TotalCount 200) {
        # Case-sensitive: the menu writes these exactly; the runtime takes its values in lower case.
        if ($line -cmatch '^\s*(VICTORY_[A-Z0-9_]+)\s*=\s*(.*?)\s*$' -and $menuAllowed.Contains($matches[1]) -and $matches[2] -cin $menuAllowed[$matches[1]]) {
            $menuSaved[$matches[1]] = $matches[2]
        }
    }
}
switch ($menuSaved['VICTORY_MENU_PICTURE']) {
    'series-s-fsr' { $Console = 'series-s'; $Picture = 'default'; $FsrUpscale = $false; $FsrFrameGeneration = $true; $FrameGenerationStartOff = ($menuSaved['VICTORY_MENU_FRAMEGEN'] -ne '2') }
    'series-s' { $Console = 'series-s'; $Picture = 'default'; $FsrUpscale = $false; $FsrFrameGeneration = $false; $FrameGenerationStartOff = $false }
    { $_ -in '1080p-to-1440p','native-1440p' } { $Console = 'series-x'; $Picture = $_; $FsrUpscale = $false; $FsrFrameGeneration = $false; $FrameGenerationStartOff = $false }
    'series-x' { $Console = 'series-x'; $Picture = 'default'; $FsrUpscale = $false; $FsrFrameGeneration = $false; $FrameGenerationStartOff = $false }
}
# Frame generation alone (the picture unchanged): on or off at the start where it can run.
if ($menuSaved.Contains('VICTORY_MENU_FRAMEGEN') -and $FsrFrameGeneration) { $FrameGenerationStartOff = $menuSaved['VICTORY_MENU_FRAMEGEN'] -ne '2' }
if ($menuSaved.Contains('VICTORY_ANISOTROPY')) { $Anisotropy = $(if ($menuSaved['VICTORY_ANISOTROPY'] -eq '16') { '16' } else { 'title' }) }
if ($menuSaved.Contains('VICTORY_MENU_FSR_QUALITY')) { $FsrQuality = $menuSaved['VICTORY_MENU_FSR_QUALITY'] }
if ($menuSaved.Count) { Write-Host ('F1 menu settings applied: ' + (@($menuSaved.Keys | ForEach-Object { $_ + '=' + $menuSaved[$_] }) -join ', ') + '. Use -IgnoreSavedSettings to start without them.') }
if ($FrameGenerationStartOff -and !$FsrFrameGeneration) { throw 'FrameGenerationStartOff requires FsrFrameGeneration.' }
if ($Picture -ne 'default') {
    if ($Console -ne 'series-x') { throw 'A 1440p picture needs -Console series-x.' }
    if ($FsrUpscale -or $FsrFrameGeneration) { throw 'A 1440p picture uses the title''s own temporal upscaling; leave the PC FSR switches off.' }
}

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
        if (!(Test-Path -LiteralPath (Join-Path $FidelityFxDirectory $name) -PathType Leaf)) {
            # Asked by the F1 menu alone (not by this start's own switches): start without PC FSR.
            if ($menuSaved['VICTORY_MENU_PICTURE'] -eq 'series-s-fsr' -and !$launchParameters.ContainsKey('FsrUpscale') -and !$launchParameters.ContainsKey('FsrFrameGeneration')) {
                Write-Warning 'The F1 menu asked for AMD FSR, but the AMD PC SDK is missing (scripts/INSTALL_AMD_FSR.ps1). Starting Series S without PC FSR.'
                $FsrUpscale = $false; $FsrFrameGeneration = $false; $FrameGenerationStartOff = $false
                break
            }
            throw 'AMD PC SDK is missing. Run scripts/INSTALL_AMD_FSR.ps1 or pass -FidelityFxDirectory.'
        }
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
    # The menu's saved choice decides over both (a restart from the menu inherits the old run's variables).
    if ($menuSaved.Contains('VICTORY_DISCORD_PRESENCE')) { $presenceOff = $menuSaved['VICTORY_DISCORD_PRESENCE'] -eq '0' }
    if ($presenceOff) { $env:VICTORY_DISCORD_PRESENCE = '0' }
    switch ($Picture) {
        '1080p-to-1440p' { $env:VICTORY_RENDER_1080P = '1' }
        'native-1440p' { $env:VICTORY_NATIVE_1440P = '1' }
    }
    # The F1 menu: where it saves, what it shows as this start's choices, the saved display
    # switches, and how it starts this launcher again with the same arguments.
    $env:VICTORY_MENU_FILE = $SettingsFile
    $env:VICTORY_MENU_PICTURE = $(if ($Picture -ne 'default') { $Picture } elseif ($Console -eq 'series-x') { 'series-x' } elseif ($FsrUpscale -or $FsrFrameGeneration) { 'series-s-fsr' } else { 'series-s' })
    $env:VICTORY_MENU_FSR_QUALITY = $FsrQuality
    $env:VICTORY_MENU_FRAMEGEN = $(if ($FsrFrameGeneration -and !$FrameGenerationStartOff) { '2' } else { '0' })
    # Shown as they are: the FPS line is on and the stats panel off unless saved otherwise.
    $env:VICTORY_FPS_LINE = $(if ($menuSaved.Contains('VICTORY_FPS_LINE')) { $menuSaved['VICTORY_FPS_LINE'] } else { '1' })
    $env:VICTORY_PANEL = $(if ($menuSaved.Contains('VICTORY_PANEL')) { $menuSaved['VICTORY_PANEL'] } else { '0' })
    foreach ($key in 'VICTORY_FULLSCREEN','VICTORY_MOUSE_CAPTURE','VICTORY_IME_ENGLISH') {
        if ($menuSaved.Contains($key) -and $menuSaved[$key] -ne '') { [Environment]::SetEnvironmentVariable($key,$menuSaved[$key],'Process') }
    }
    # PowerShell 7 both waits in the menu's new console (VICTORY_MENU_SHELL) and runs this launcher:
    # Windows PowerShell 5.1 drops empty arguments and splits a quoted folder ending in '\'.
    $shell = @(Get-Command pwsh -CommandType Application -ErrorAction SilentlyContinue | Select-Object -First 1 -ExpandProperty Source)
    $env:VICTORY_MENU_PLAY = $(if ($shell.Count) { $shell[0] } else { (Get-Process -Id $PID).Path })
    $env:VICTORY_MENU_SHELL = $env:VICTORY_MENU_PLAY
    # Every character PowerShell reads as a single quote is doubled inside one.
    $quote = { param($v) "'" + (([string]$v) -replace "(['\u2018\u2019\u201A\u201B])",'$1$1') + "'" }
    $relaunch = @('-NoProfile','-ExecutionPolicy','RemoteSigned','-File',(& $quote $PSCommandPath))
    # The same start again, with the folder and runtime this one found; not the one-start-only switches.
    $launchParameters['GameDirectory'] = $folder.FullName
    $launchParameters['Executable'] = $Executable
    foreach ($name in $launchParameters.Keys) {
        if ($name -in 'IgnoreSavedSettings','InspectOnly') { continue }
        $value = $launchParameters[$name]
        if ($value -is [System.Management.Automation.SwitchParameter]) { if ($value.IsPresent) { $relaunch += "-$name" } }
        elseif ($null -ne $value -and [string]$value -ne '') { $relaunch += @("-$name",(& $quote $value)) }
    }
    $env:VICTORY_MENU_ARGS = $relaunch -join ' '
    if ($Anisotropy -eq '16') { $env:VICTORY_ANISOTROPY = '16' }
    foreach ($pair in (Get-ExperimentSwitches $Experiment).GetEnumerator()) { [Environment]::SetEnvironmentVariable($pair.Key,$pair.Value,'Process') }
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
        Picture=$Picture
        Anisotropy=$Anisotropy
        Experiment=$Experiment
        MenuSettingsApplied=@($menuSaved.Keys)
        OutputMode=$(if($NoConsole){'direct-files'}else{'console-tee'})
        RuntimeStderrLog=$log
        RuntimeStdoutLog=$(if($NoConsole){$log+'.stdout.log'}else{$log})
        LauncherOverrides=$(
            $o = @{}
            if ($TextureNoWait) { $o['VICTORY_TEXTURE_NO_WAIT'] = '1' }
            if ($Picture -eq '1080p-to-1440p') { $o['VICTORY_RENDER_1080P'] = '1' }
            if ($Picture -eq 'native-1440p') { $o['VICTORY_NATIVE_1440P'] = '1' }
            if ($Anisotropy -eq '16') { $o['VICTORY_ANISOTROPY'] = '16' }
            foreach ($pair in (Get-ExperimentSwitches $Experiment).GetEnumerator()) { $o[$pair.Key] = $pair.Value }
            $o
        )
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
