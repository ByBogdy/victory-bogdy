[CmdletBinding()]
param()
Set-StrictMode -Version Latest
$ErrorActionPreference='Stop'
$launcher=Join-Path (Split-Path $PSScriptRoot -Parent) 'PLAY_AMD.ps1'
$scratch=Join-Path ([IO.Path]::GetTempPath()) ('victory-launch-test-'+[guid]::NewGuid().ToString('N'))
$old=@{}
foreach($key in @('VICTORY_TEXTURE_NO_WAIT','VICTORY_TEST_SENTINEL','VICTORY_LAST_START_DIR','VICTORY_PAUSE_ON_FAILURE')) {
    $old[$key]=[Environment]::GetEnvironmentVariable($key,'Process')
}
function Assert([bool]$Condition,[string]$Message) { if(!$Condition){throw $Message} }
try {
    New-Item -ItemType Directory -Path $scratch | Out-Null
    # Failed starts leave their summary in the fixture folder, never in the player's, and do not wait for a key.
    $env:VICTORY_LAST_START_DIR=$scratch; $env:VICTORY_PAUSE_ON_FAILURE=$null
    $image=Join-Path $scratch 'game_scarlett_master.exe'
    [IO.File]::WriteAllText($image,'Synthetic fixture; never loaded.')
    $runtime=Join-Path $scratch 'mock-runtime.ps1'
    @'
param([string]$Verb,[string]$Image)
if(Test-Path -LiteralPath (Join-Path $PSScriptRoot 'fail.marker')) { exit 7 }
# The preparation (PREPARE_AMD.ps1 'preload'): what it was asked and with which switches, apart from the run.
if($Verb -eq 'preload') {
    [ordered]@{
        Verb=$Verb
        SeamLoads=[Environment]::GetEnvironmentVariable('VICTORY_SEAM_LOADS','Process')
        EarlyDepth=[Environment]::GetEnvironmentVariable('VICTORY_EARLY_DEPTH','Process')
        RtNative=[Environment]::GetEnvironmentVariable('VICTORY_RT_NATIVE','Process')
        BvhHeld=[Environment]::GetEnvironmentVariable('VICTORY_BVH_HELD_MB','Process')
        B16=(@('VICTORY_BVH_SKIP','VICTORY_ASK_FIRST','VICTORY_BATCH_TRUST','VICTORY_BATCH_EXACT','VICTORY_GUARD_REST','VICTORY_LOOP_GUARD') | ForEach-Object { [string][Environment]::GetEnvironmentVariable($_,'Process') }) -join ','
        Sentinel=[Environment]::GetEnvironmentVariable('VICTORY_TEST_SENTINEL','Process')
        Arguments=@($args)
    } | ConvertTo-Json | Set-Content -LiteralPath (Join-Path $PSScriptRoot 'prepared.json')
    exit 0
}
if(Test-Path -LiteralPath (Join-Path $PSScriptRoot 'flood.marker')) {
    [Console]::Out.Write(('o'*131072))
    [Console]::Error.Write(('e'*131072))
}
[ordered]@{
    Verb=$Verb
    Image=$Image
    NoWait=[Environment]::GetEnvironmentVariable('VICTORY_TEXTURE_NO_WAIT','Process')
    Sentinel=[Environment]::GetEnvironmentVariable('VICTORY_TEST_SENTINEL','Process')
    Presence=[Environment]::GetEnvironmentVariable('VICTORY_DISCORD_PRESENCE','Process')
    Render1080p=[Environment]::GetEnvironmentVariable('VICTORY_RENDER_1080P','Process')
    Native1440p=[Environment]::GetEnvironmentVariable('VICTORY_NATIVE_1440P','Process')
    Panel=[Environment]::GetEnvironmentVariable('VICTORY_PANEL','Process')
    FpsLine=[Environment]::GetEnvironmentVariable('VICTORY_FPS_LINE','Process')
    Evil=[Environment]::GetEnvironmentVariable('VICTORY_EVIL','Process')
    MenuFile=[Environment]::GetEnvironmentVariable('VICTORY_MENU_FILE','Process')
    MenuArgs=[Environment]::GetEnvironmentVariable('VICTORY_MENU_ARGS','Process')
    MenuPlay=[Environment]::GetEnvironmentVariable('VICTORY_MENU_PLAY','Process')
    MenuPicture=[Environment]::GetEnvironmentVariable('VICTORY_MENU_PICTURE','Process')
    MenuFramegen=[Environment]::GetEnvironmentVariable('VICTORY_MENU_FRAMEGEN','Process')
    MenuShell=[Environment]::GetEnvironmentVariable('VICTORY_MENU_SHELL','Process')
    GameDir=[Environment]::GetEnvironmentVariable('VICTORY_GAME_DIR','Process')
    Aniso=[Environment]::GetEnvironmentVariable('VICTORY_ANISOTROPY','Process')
    RoSkip=[Environment]::GetEnvironmentVariable('VICTORY_GPU_RO_SKIP','Process')
    CardAwake=[Environment]::GetEnvironmentVariable('VICTORY_CARD_AWAKE','Process')
    PlacedOrder=[Environment]::GetEnvironmentVariable('VICTORY_PLACED_ORDER','Process')
    ThinThreads=[Environment]::GetEnvironmentVariable('VICTORY_THIN_THREADS','Process')
    B16=(@('VICTORY_BVH_SKIP','VICTORY_ASK_FIRST','VICTORY_BATCH_TRUST','VICTORY_BATCH_EXACT','VICTORY_GUARD_REST','VICTORY_LOOP_GUARD') | ForEach-Object { [string][Environment]::GetEnvironmentVariable($_,'Process') }) -join ','
    Arguments=@($args)
} | ConvertTo-Json | Set-Content -LiteralPath (Join-Path $PSScriptRoot 'observed.json')
exit 0
'@ | Set-Content -LiteralPath $runtime -Encoding utf8
    # Never the player's own saved F1 settings: every case below starts without a settings file.
    $launcherScript=$launcher
    $noSettings=Join-Path $scratch 'no-settings.txt'
    $launcher={ & $launcherScript -SettingsFile $noSettings @args }
    $manifestPath=Join-Path $scratch 'build-info.json'
    $manifest=@{executable='mock-runtime.ps1';sha256=(Get-FileHash -LiteralPath $runtime -Algorithm SHA256).Hash.ToLowerInvariant();sourceCommit=('1'*40);sourceDirty=$false}
    $manifest | ConvertTo-Json | Set-Content -LiteralPath $manifestPath
    $env:VICTORY_TEXTURE_NO_WAIT='inherited'
    $env:VICTORY_TEST_SENTINEL='keep'
    $baseLog=Join-Path $scratch 'baseline'
    & $launcher -Executable $runtime -GameDirectory $scratch -LogDirectory $baseLog -InspectOnly -SkipPreparation -Console series-s
    $observed=Get-Content -LiteralPath (Join-Path $scratch 'observed.json') -Raw | ConvertFrom-Json
    Assert ($observed.Verb -eq 'inspect' -and !$observed.NoWait -and !$observed.Sentinel) 'Baseline inherited an experiment switch.'
    Assert ($env:VICTORY_TEXTURE_NO_WAIT -eq 'inherited' -and $env:VICTORY_TEST_SENTINEL -eq 'keep') 'Baseline did not restore inherited variables.'
    $meta=Get-ChildItem -LiteralPath $baseLog -Filter '*.launch.json' | Get-Content -Raw | ConvertFrom-Json
    Assert ($meta.BuildManifestVerified -and $meta.SourceCommit -eq $manifest.sourceCommit -and !$meta.TextureNoWait -and $null -eq $meta.TextureTargetReserveMB) 'Baseline artifact metadata is incorrect.'
    $trialLog=Join-Path $scratch 'trial'
    & $launcher -Executable $runtime -GameDirectory $scratch -LogDirectory $trialLog -InspectOnly -SkipPreparation -Console series-s -TextureNoWait
    $observed=Get-Content -LiteralPath (Join-Path $scratch 'observed.json') -Raw | ConvertFrom-Json
    $trial=Get-ChildItem -LiteralPath $trialLog -Filter '*.launch.json' | Get-Content -Raw | ConvertFrom-Json
    Assert ($observed.NoWait -eq '1' -and !$observed.Sentinel) 'Nonblocking switch was not isolated.'
    Assert ($trial.TextureNoWait -and $trial.LauncherOverrides.VICTORY_TEXTURE_NO_WAIT -eq '1' -and $trial.Console -eq $meta.Console -and $trial.ExecutableSha256 -eq $meta.ExecutableSha256) 'Trial changed its artifact or console.'
    Assert ($env:VICTORY_TEXTURE_NO_WAIT -eq 'inherited') 'Trial leaked its environment.'
    $manifest.sha256='0'*64
    $manifest | ConvertTo-Json | Set-Content -LiteralPath $manifestPath
    $rejected=$false
    try { & $launcher -Executable $runtime -GameDirectory $scratch -LogDirectory $trialLog -InspectOnly } catch { $rejected=$_.Exception.Message -like '*does not match*' }
    Assert $rejected 'Mismatched artifact manifest was accepted.'
    $manifest.sha256=(Get-FileHash -LiteralPath $runtime -Algorithm SHA256).Hash.ToLowerInvariant()
    $manifest | ConvertTo-Json | Set-Content -LiteralPath $manifestPath
    [IO.File]::WriteAllText((Join-Path $scratch 'fail.marker'),'fail')
    $rejected=$false
    try { & $launcher -Executable $runtime -GameDirectory $scratch -LogDirectory $trialLog -InspectOnly -TextureNoWait } catch { $rejected=$_.Exception.Message -like '*code 7*' }
    Assert ($rejected -and $env:VICTORY_TEXTURE_NO_WAIT -eq 'inherited' -and $env:VICTORY_TEST_SENTINEL -eq 'keep') 'Failure did not restore the process environment.'
    # A failed start leaves its reason beside the logs, without paths: the exit code and the log's name alone.
    $lastStart=Get-Content -LiteralPath (Join-Path $trialLog 'last-start.json') -Raw | ConvertFrom-Json
    Assert (!$lastStart.Ok -and $lastStart.ExitCode -eq 7 -and $lastStart.ExitCodeHex -eq '0x00000007' -and $lastStart.Stage -eq 'the runtime ran') 'The failed start did not leave its exit code in last-start.json.'
    Assert ($lastStart.LogFile -like '*-runtime.log' -and $lastStart.LogFile -notmatch '[\\/]' -and $lastStart.Reason -notmatch '[A-Za-z]:\\') 'last-start.json holds a path.'
    # One before the runtime ran says so, with the script's own words and no folder.
    $rejected=$false
    try { & $launcher -Executable $runtime -GameDirectory (Join-Path $scratch 'no-such-folder') -LogDirectory $trialLog -InspectOnly } catch { $rejected=$true }
    $lastStart=Get-Content -LiteralPath (Join-Path $trialLog 'last-start.json') -Raw | ConvertFrom-Json
    Assert ($rejected -and !$lastStart.Ok -and $null -eq $lastStart.ExitCode -and $lastStart.Stage -eq 'before the runtime started' -and $lastStart.Reason -notmatch [regex]::Escape($scratch)) 'A start that failed before the runtime did not say so in last-start.json.'
    Remove-Item -LiteralPath (Join-Path $scratch 'fail.marker'),$manifestPath
    $unknownLog=Join-Path $scratch 'unknown'
    & $launcher -Executable $runtime -GameDirectory $scratch -LogDirectory $unknownLog -InspectOnly
    $unknown=Get-ChildItem -LiteralPath $unknownLog -Filter '*.launch.json' | Get-Content -Raw | ConvertFrom-Json
    Assert (!$unknown.BuildManifestVerified -and $null -eq $unknown.SourceCommit) 'Missing manifest was labeled as a known source.'
    $sdk=Join-Path $scratch 'sdk'
    New-Item -ItemType Directory -Path $sdk | Out-Null
    foreach($name in @('amd_fidelityfx_loader_dx12.dll','amd_fidelityfx_upscaler_dx12.dll','amd_fidelityfx_framegeneration_dx12.dll')) {
        [IO.File]::WriteAllText((Join-Path $sdk $name),'Synthetic fixture; never loaded.')
    }
    $fgLog=Join-Path $scratch 'fg'
    & $launcher -Executable $runtime -GameDirectory $scratch -LogDirectory $fgLog -SkipPreparation -PerformanceProfile portable -FsrFrameGeneration -FsrQuality balanced -FidelityFxDirectory $sdk
    $fg=Get-ChildItem -LiteralPath $fgLog -Filter '*.launch.json' | Get-Content -Raw | ConvertFrom-Json
    $observed=Get-Content -LiteralPath (Join-Path $scratch 'observed.json') -Raw | ConvertFrom-Json
    Assert ($observed.Verb -eq 'run' -and '--fsr-framegen' -in $observed.Arguments -and '--performance-profile' -in $observed.Arguments -and $sdk -in $observed.Arguments) 'AMD profile/SDK/FG arguments did not reach the mock runtime.'
    Assert ($fg.FsrFrameGenerationRequested -and $fg.FsrUpscaleRequested -and $fg.PerformanceProfile -eq 'portable' -and $fg.FsrQuality -eq 'balanced') 'FG request metadata is incorrect.'
    $rejected=$false
    try { & $launcher -Executable $runtime -GameDirectory $scratch -LogDirectory $fgLog -SkipPreparation -FsrFrameGeneration -FidelityFxDirectory (Join-Path $scratch 'absent-sdk') } catch { $rejected=$_.Exception.Message -like '*SDK is missing*' }
    Assert ($rejected -and $env:VICTORY_TEST_SENTINEL -eq 'keep') 'Missing SDK was not rejected before runtime execution.'
    [IO.File]::WriteAllText((Join-Path $scratch 'flood.marker'),'exercise both pipes beyond their buffers')
    $directLog=Join-Path $scratch 'direct'
    & $launcher -Executable $runtime -GameDirectory $scratch -LogDirectory $directLog -SkipPreparation -FsrFrameGeneration -FidelityFxDirectory $sdk -NoConsole -FrameGenerationStartOff -TextureRoomPercent 80 -TextureTargetReserveMB 2048 -RecordingMode direct -AllowTearing
    $direct=Get-ChildItem -LiteralPath $directLog -Filter '*.launch.json'|Get-Content -Raw|ConvertFrom-Json
    $observed=Get-Content -LiteralPath (Join-Path $scratch 'observed.json') -Raw|ConvertFrom-Json
    Assert ($direct.OutputMode -eq 'direct-files' -and $direct.ExitCode -eq 0 -and $direct.FrameGenerationStartOff -and $direct.TextureRoomPercent -eq 80 -and $direct.TextureTargetReserveMB -eq 2048 -and $direct.RecordingMode -eq 'direct' -and $direct.AllowTearingRequested) 'Direct-file launch metadata lost comparison settings.'
    foreach($flag in @('--framegen-start-off','--texture-room-percent','--texture-target-reserve-mb','--recording-mode','--allow-tearing')){Assert ($flag -in $observed.Arguments) 'Comparison argument did not reach the child.'}
    $reserveAt=[Array]::IndexOf(@($observed.Arguments),'--texture-target-reserve-mb')
    Assert ($observed.Arguments[$reserveAt+1] -eq '2048') 'Target reserve argument value changed.'
    Assert ((Get-Item -LiteralPath $direct.RuntimeStderrLog).Length -ge 131072 -and (Get-Item -LiteralPath $direct.RuntimeStdoutLog).Length -ge 131072) 'Direct capture did not drain both full pipes.'
    Assert ($env:VICTORY_TEST_SENTINEL -eq 'keep' -and !$observed.Sentinel) 'Direct launch leaked inherited environment.'
    $zeroLog=Join-Path $scratch 'zero-reserve'
    & $launcher -Executable $runtime -GameDirectory $scratch -LogDirectory $zeroLog -SkipPreparation -NoConsole -TextureTargetReserveMB 0
    $zero=Get-ChildItem -LiteralPath $zeroLog -Filter '*.launch.json'|Get-Content -Raw|ConvertFrom-Json
    $observed=Get-Content -LiteralPath (Join-Path $scratch 'observed.json') -Raw|ConvertFrom-Json
    $reserveAt=[Array]::IndexOf(@($observed.Arguments),'--texture-target-reserve-mb')
    Assert ($zero.TextureTargetReserveMB -eq 0 -and $reserveAt -ge 0 -and $observed.Arguments[$reserveAt+1] -eq '0') 'Explicit zero reserve was treated as omitted.'
    foreach($invalid in @(-1,8193)) {
        $rejected=$false
        try{& $launcher -Executable $runtime -GameDirectory $scratch -SkipPreparation -TextureTargetReserveMB $invalid}catch{$rejected=$_.Exception -is [Management.Automation.ParameterBindingException]}
        Assert $rejected 'Out-of-range texture target reserve was accepted.'
    }
    [IO.File]::WriteAllText((Join-Path $scratch 'fail.marker'),'fail')
    $rejected=$false
    try{& $launcher -Executable $runtime -GameDirectory $scratch -LogDirectory (Join-Path $scratch 'direct-fail') -InspectOnly -NoConsole -TextureNoWait}catch{$rejected=$_.Exception.Message -like '*code 7*'}
    Assert ($rejected -and $env:VICTORY_TEXTURE_NO_WAIT -eq 'inherited' -and $env:VICTORY_TEST_SENTINEL -eq 'keep') 'Direct child failure lost exit code or environment restoration.'
    $rejected=$false
    try{& $launcher -Executable $runtime -GameDirectory $scratch -SkipPreparation -FrameGenerationStartOff}catch{$rejected=$_.Exception.Message -like '*requires FsrFrameGeneration*'}
    Assert $rejected 'Start-off without generation-ready was accepted.'
    foreach($marker in 'fail.marker','flood.marker'){Remove-Item -LiteralPath (Join-Path $scratch $marker) -Force -ErrorAction SilentlyContinue}
    # Discord presence: on unless the player opts out, by switch or by their own process variable.
    & $launcher -Executable $runtime -GameDirectory $scratch -LogDirectory (Join-Path $scratch 'presence-on') -SkipPreparation
    $observed=Get-Content -LiteralPath (Join-Path $scratch 'observed.json') -Raw | ConvertFrom-Json
    Assert ($observed.Verb -eq 'run' -and '--no-discord-presence' -notin $observed.Arguments -and !$observed.Presence) 'Default launch disabled or altered Discord presence.'
    & $launcher -Executable $runtime -GameDirectory $scratch -LogDirectory (Join-Path $scratch 'presence-off') -SkipPreparation -NoDiscordPresence
    $observed=Get-Content -LiteralPath (Join-Path $scratch 'observed.json') -Raw | ConvertFrom-Json
    $off=Get-ChildItem -LiteralPath (Join-Path $scratch 'presence-off') -Filter '*.launch.json' | Get-Content -Raw | ConvertFrom-Json
    Assert ('--no-discord-presence' -in $observed.Arguments -and $observed.Presence -eq '0' -and $off.DiscordPresence -like 'off*') 'NoDiscordPresence did not reach the runtime or its metadata.'
    Assert (!$env:VICTORY_DISCORD_PRESENCE) 'NoDiscordPresence leaked into the caller environment.'
    $env:VICTORY_DISCORD_PRESENCE='0'
    & $launcher -Executable $runtime -GameDirectory $scratch -LogDirectory (Join-Path $scratch 'presence-inherited') -SkipPreparation
    $observed=Get-Content -LiteralPath (Join-Path $scratch 'observed.json') -Raw | ConvertFrom-Json
    Assert ('--no-discord-presence' -in $observed.Arguments -and $observed.Presence -eq '0') 'The player''s own presence opt-out was dropped by the launcher.'
    Assert ($env:VICTORY_DISCORD_PRESENCE -eq '0') 'Inherited presence opt-out was not restored.'
    [Environment]::SetEnvironmentVariable('VICTORY_DISCORD_PRESENCE',$null,'Process')
    # Series X 1440p picture: the title's own output; the switch reaches the runtime, and only alone.
    & $launcher -Executable $runtime -GameDirectory $scratch -LogDirectory (Join-Path $scratch 'picture') -SkipPreparation -Console series-x -Picture 1080p-to-1440p
    $observed=Get-Content -LiteralPath (Join-Path $scratch 'observed.json') -Raw | ConvertFrom-Json
    $pic=Get-ChildItem -LiteralPath (Join-Path $scratch 'picture') -Filter '*.launch.json' | Get-Content -Raw | ConvertFrom-Json
    Assert ($observed.Render1080p -eq '1' -and !$observed.Native1440p -and $pic.Picture -eq '1080p-to-1440p' -and $pic.LauncherOverrides.VICTORY_RENDER_1080P -eq '1' -and '--console' -in $observed.Arguments -and 'series-x' -in $observed.Arguments) '1080p-to-1440p did not reach the runtime or its metadata.'
    Assert (!$env:VICTORY_RENDER_1080P) 'The picture switch leaked into the caller environment.'
    & $launcher -Executable $runtime -GameDirectory $scratch -LogDirectory (Join-Path $scratch 'picture-native') -SkipPreparation -Console series-x -Picture native-1440p
    $observed=Get-Content -LiteralPath (Join-Path $scratch 'observed.json') -Raw | ConvertFrom-Json
    Assert ($observed.Native1440p -eq '1' -and !$observed.Render1080p) 'native-1440p did not reach the runtime alone.'
    $rejected=$false
    try{& $launcher -Executable $runtime -GameDirectory $scratch -SkipPreparation -Console series-s -Picture 1080p-to-1440p}catch{$rejected=$_.Exception.Message -like '*needs -Console series-x*'}
    Assert $rejected 'A 1440p picture was accepted with the Series S profile.'
    $rejected=$false
    try{& $launcher -Executable $runtime -GameDirectory $scratch -SkipPreparation -Console series-x -Picture 1080p-to-1440p -FsrUpscale -FidelityFxDirectory $sdk}catch{$rejected=$_.Exception.Message -like '*PC FSR switches off*'}
    Assert $rejected 'A 1440p picture was accepted together with PC FSR.'
    # 1080p-fsr: the 1080p scene upscaled to the 1440p output by PC FSR at its own 1.33x scale.
    & $launcher -Executable $runtime -GameDirectory $scratch -LogDirectory (Join-Path $scratch 'picture-fsr') -SkipPreparation -Console series-x -Picture 1080p-fsr -FidelityFxDirectory $sdk
    $observed=Get-Content -LiteralPath (Join-Path $scratch 'observed.json') -Raw | ConvertFrom-Json
    $qualityAt=[Array]::IndexOf(@($observed.Arguments),'--fsr-quality')
    Assert ('series-x' -in $observed.Arguments -and '--fsr-upscale' -in $observed.Arguments -and '--fsr-framegen' -notin $observed.Arguments -and $qualityAt -ge 0 -and $observed.Arguments[$qualityAt+1] -eq 'ultra-quality' -and $observed.Render1080p -eq '1' -and !$observed.Native1440p -and $observed.MenuPicture -eq '1080p-fsr') '1080p-fsr did not start Series X with PC FSR at ultra-quality and the 1440p output.'
    Assert (!$env:VICTORY_RENDER_1080P) 'The 1080p-fsr picture switch leaked into the caller environment.'
    $rejected=$false
    try{& $launcher -Executable $runtime -GameDirectory $scratch -SkipPreparation -Console series-s -Picture 1080p-fsr -FidelityFxDirectory $sdk}catch{$rejected=$_.Exception.Message -like '*needs -Console series-x*'}
    Assert $rejected '1080p-fsr was accepted with the Series S profile.'
    # F1 menu: its saved file applies over this launcher's choices, allowed keys and values only.
    $menuFile=Join-Path $scratch 'amd-settings.txt'
    [IO.File]::WriteAllLines($menuFile,@('# saved by the menu','VICTORY_MENU_PICTURE=1080p-to-1440p','VICTORY_PANEL=1','VICTORY_FPS_LINE=maybe','VICTORY_EVIL=1','VICTORY_DISCORD_PRESENCE='))
    [Environment]::SetEnvironmentVariable('VICTORY_DISCORD_PRESENCE','0','Process')
    & $launcherScript -Executable $runtime -GameDirectory $scratch -LogDirectory (Join-Path $scratch 'menu') -SkipPreparation -SettingsFile $menuFile
    [Environment]::SetEnvironmentVariable('VICTORY_DISCORD_PRESENCE',$null,'Process')
    $observed=Get-Content -LiteralPath (Join-Path $scratch 'observed.json') -Raw | ConvertFrom-Json
    Assert ($observed.Render1080p -eq '1' -and 'series-x' -in $observed.Arguments -and $observed.Panel -eq '1' -and $observed.FpsLine -eq '1' -and !$observed.Evil -and !$observed.Presence -and '--no-discord-presence' -notin $observed.Arguments -and $observed.MenuFile -eq $menuFile -and $observed.MenuPicture -eq '1080p-to-1440p') 'The saved menu settings were not applied as allowed.'
    Assert ($observed.MenuArgs -like "*-File '$launcherScript'*" -and $observed.MenuArgs -like '*-SkipPreparation*' -and $observed.MenuArgs -like "*-SettingsFile '$menuFile'*" -and (Test-Path -LiteralPath $observed.MenuPlay -PathType Leaf)) 'The menu cannot start this launcher again.'
    & $launcherScript -Executable $runtime -GameDirectory $scratch -LogDirectory (Join-Path $scratch 'menu-ignored') -SkipPreparation -SettingsFile $menuFile -IgnoreSavedSettings
    $observed=Get-Content -LiteralPath (Join-Path $scratch 'observed.json') -Raw | ConvertFrom-Json
    Assert (!$observed.Render1080p -and 'series-s' -in $observed.Arguments -and $observed.Panel -eq '0') '-IgnoreSavedSettings still applied the saved menu settings.'
    [IO.File]::WriteAllLines($menuFile,@('VICTORY_MENU_PICTURE=series-s-fsr','VICTORY_MENU_FRAMEGEN=2'))
    & $launcherScript -Executable $runtime -GameDirectory $scratch -LogDirectory (Join-Path $scratch 'menu-sdk') -SkipPreparation -SettingsFile $menuFile -FidelityFxDirectory $sdk
    $observed=Get-Content -LiteralPath (Join-Path $scratch 'observed.json') -Raw | ConvertFrom-Json
    Assert ('series-s' -in $observed.Arguments -and '--fsr-framegen' -in $observed.Arguments -and '--framegen-start-off' -notin $observed.Arguments -and $observed.MenuFramegen -eq '2') 'Series S + AMD FSR with 2X frame generation was not started from the menu file.'
    & $launcherScript -Executable $runtime -GameDirectory $scratch -LogDirectory (Join-Path $scratch 'menu-nosdk') -SkipPreparation -SettingsFile $menuFile -FidelityFxDirectory (Join-Path $scratch 'no-sdk') 3>$null
    $observed=Get-Content -LiteralPath (Join-Path $scratch 'observed.json') -Raw | ConvertFrom-Json
    Assert ('series-s' -in $observed.Arguments -and '--fsr-framegen' -notin $observed.Arguments -and '--fsr-upscale' -notin $observed.Arguments) 'A menu-only FSR choice without the AMD PC SDK did not fall back to Series S without PC FSR.'
    # The menu's 1080p-fsr with 2X frame generation saved: FG starts on, whatever FSR quality was saved.
    [IO.File]::WriteAllLines($menuFile,@('VICTORY_MENU_PICTURE=1080p-fsr','VICTORY_MENU_FRAMEGEN=2','VICTORY_MENU_FSR_QUALITY=performance'))
    & $launcherScript -Executable $runtime -GameDirectory $scratch -LogDirectory (Join-Path $scratch 'menu-1080fsr') -SkipPreparation -SettingsFile $menuFile -FidelityFxDirectory $sdk
    $observed=Get-Content -LiteralPath (Join-Path $scratch 'observed.json') -Raw | ConvertFrom-Json
    Assert ('series-x' -in $observed.Arguments -and '--fsr-framegen' -in $observed.Arguments -and '--framegen-start-off' -notin $observed.Arguments -and 'ultra-quality' -in $observed.Arguments -and 'performance' -notin $observed.Arguments -and $observed.Render1080p -eq '1' -and $observed.MenuPicture -eq '1080p-fsr' -and $observed.MenuFramegen -eq '2') 'The menu''s 1080p-fsr with 2X frame generation was not started as saved.'
    # Without the AMD PC SDK the menu's 1080p-fsr falls back to the title's own 1080p-to-1440p.
    & $launcherScript -Executable $runtime -GameDirectory $scratch -LogDirectory (Join-Path $scratch 'menu-1080fsr-nosdk') -SkipPreparation -SettingsFile $menuFile -FidelityFxDirectory (Join-Path $scratch 'no-sdk') 3>$null
    $observed=Get-Content -LiteralPath (Join-Path $scratch 'observed.json') -Raw | ConvertFrom-Json
    Assert ('series-x' -in $observed.Arguments -and '--fsr-framegen' -notin $observed.Arguments -and '--fsr-upscale' -notin $observed.Arguments -and $observed.Render1080p -eq '1' -and $observed.MenuPicture -eq '1080p-to-1440p') 'A menu-only 1080p-fsr without the AMD PC SDK did not fall back to the title''s 1080p-to-1440p.'
    # A plain start shows its own picture (Series S without PC FSR), the FPS line on and the panel off.
    & $launcherScript -Executable $runtime -GameDirectory $scratch -LogDirectory (Join-Path $scratch 'menu-plain') -SkipPreparation -SettingsFile $noSettings
    $observed=Get-Content -LiteralPath (Join-Path $scratch 'observed.json') -Raw | ConvertFrom-Json
    Assert ($observed.MenuPicture -eq 'series-s' -and $observed.FpsLine -eq '1' -and $observed.Panel -eq '0' -and $observed.MenuFramegen -eq '0') 'A plain start does not show what it runs.'
    # Frame generation saved alone applies where it can run; a hand-edited upper-case value is ignored.
    [IO.File]::WriteAllLines($menuFile,@('VICTORY_MENU_FRAMEGEN=2','VICTORY_MENU_FSR_QUALITY=BALANCED'))
    & $launcherScript -Executable $runtime -GameDirectory $scratch -LogDirectory (Join-Path $scratch 'menu-fg') -SkipPreparation -SettingsFile $menuFile -FsrFrameGeneration -FrameGenerationStartOff -FidelityFxDirectory $sdk
    $observed=Get-Content -LiteralPath (Join-Path $scratch 'observed.json') -Raw | ConvertFrom-Json
    Assert ('--fsr-framegen' -in $observed.Arguments -and '--framegen-start-off' -notin $observed.Arguments -and 'BALANCED' -notin $observed.Arguments -and 'quality' -in $observed.Arguments) 'Saved frame generation alone was not applied, or an upper-case value was taken.'
    # The menu's restart, run as the menu runs it: its PowerShell 7 shell with "& 'play' args".
    # A double-clicked .cmd binds -GameDirectory to '' (Windows PowerShell 5.1 dropped it), and a
    # log folder with a space and a final '\' was split; the restart must not ignore what it saved.
    [IO.File]::WriteAllLines($menuFile,@('VICTORY_PANEL=1'))
    $spaced=(Join-Path $scratch 'log dir') + '\'
    $env:VICTORY_GAME_DIR=$scratch
    try {
        & $launcherScript -Executable $runtime -GameDirectory '' -LogDirectory $spaced -SkipPreparation -SettingsFile $menuFile -IgnoreSavedSettings
        $first=Get-Content -LiteralPath (Join-Path $scratch 'observed.json') -Raw | ConvertFrom-Json
        Assert ($first.Panel -eq '0' -and $first.MenuArgs -notlike '*-IgnoreSavedSettings*' -and $first.MenuArgs -like "*-GameDirectory '$scratch'*" -and $first.MenuShell -and (Test-Path -LiteralPath $first.MenuShell -PathType Leaf)) 'The restart arguments are not those of this start.'
        Remove-Item -LiteralPath (Join-Path $scratch 'observed.json')
        $line="& '" + $first.MenuPlay.Replace("'","''") + "' " + $first.MenuArgs
        & $first.MenuShell -NoProfile -ExecutionPolicy Bypass -Command $line | Out-Null
        Assert ($LASTEXITCODE -eq 0 -and (Test-Path -LiteralPath (Join-Path $scratch 'observed.json'))) 'The menu''s restart line did not start the launcher again.'
        $again=Get-Content -LiteralPath (Join-Path $scratch 'observed.json') -Raw | ConvertFrom-Json
        Assert ($again.Panel -eq '1' -and $again.GameDir -eq $first.GameDir -and @(Get-ChildItem -LiteralPath $spaced -Filter '*.launch.json').Count -eq 2) 'The restarted launcher lost its folders or the saved settings.'
    } finally { $env:VICTORY_GAME_DIR=$null }
    # Texture filtering: 16x by default (beta16B), -Anisotropy title reaches the runtime; the menu's saved choice decides over it.
    & $launcherScript -Executable $runtime -GameDirectory $scratch -LogDirectory (Join-Path $scratch 'aniso') -SkipPreparation -SettingsFile $noSettings
    $observed=Get-Content -LiteralPath (Join-Path $scratch 'observed.json') -Raw | ConvertFrom-Json
    Assert ($observed.Aniso -eq '16') 'The default 16x filtering did not reach the runtime.'
    & $launcherScript -Executable $runtime -GameDirectory $scratch -LogDirectory (Join-Path $scratch 'aniso-title') -SkipPreparation -SettingsFile $noSettings -Anisotropy title
    $observed=Get-Content -LiteralPath (Join-Path $scratch 'observed.json') -Raw | ConvertFrom-Json
    Assert ($observed.Aniso -eq 'title') '-Anisotropy title did not reach the runtime.'
    [IO.File]::WriteAllLines($menuFile,@('VICTORY_ANISOTROPY=title'))
    & $launcherScript -Executable $runtime -GameDirectory $scratch -LogDirectory (Join-Path $scratch 'aniso-menu') -SkipPreparation -SettingsFile $menuFile -Anisotropy 16
    $observed=Get-Content -LiteralPath (Join-Path $scratch 'observed.json') -Raw | ConvertFrom-Json
    Assert ($observed.Aniso -eq 'title' -and !$env:VICTORY_ANISOTROPY) 'The menu''s saved game-default filtering was not applied, or it leaked.'
    [IO.File]::WriteAllLines($menuFile,@('VICTORY_ANISOTROPY='))
    & $launcherScript -Executable $runtime -GameDirectory $scratch -LogDirectory (Join-Path $scratch 'aniso-menu-old') -SkipPreparation -SettingsFile $menuFile -Anisotropy title
    $observed=Get-Content -LiteralPath (Join-Path $scratch 'observed.json') -Raw | ConvertFrom-Json
    Assert ($observed.Aniso -eq '16') 'An older empty menu save did not mean the 16x default.'
    # Comparison sets: only the named switches reach the runtime, and a caller's own never does.
    $env:VICTORY_PLACED_ORDER='1'
    try {
        & $launcherScript -Executable $runtime -GameDirectory $scratch -LogDirectory (Join-Path $scratch 'exp-none') -SkipPreparation -SettingsFile $noSettings
        $observed=Get-Content -LiteralPath (Join-Path $scratch 'observed.json') -Raw | ConvertFrom-Json
        Assert (!$observed.RoSkip -and !$observed.CardAwake -and !$observed.PlacedOrder) 'Without -Experiment a comparison switch reached the runtime.'
        & $launcherScript -Executable $runtime -GameDirectory $scratch -LogDirectory (Join-Path $scratch 'exp-nv') -SkipPreparation -SettingsFile $noSettings -Experiment beta8-defaults
        $observed=Get-Content -LiteralPath (Join-Path $scratch 'observed.json') -Raw | ConvertFrom-Json
        Assert ($observed.CardAwake -eq '1' -and $observed.PlacedOrder -eq '0' -and !$observed.RoSkip) '-Experiment beta8-defaults did not reach the runtime as named.'
        & $launcherScript -Executable $runtime -GameDirectory $scratch -LogDirectory (Join-Path $scratch 'exp-ro') -SkipPreparation -SettingsFile $noSettings -Experiment ro-off
        $observed=Get-Content -LiteralPath (Join-Path $scratch 'observed.json') -Raw | ConvertFrom-Json
        Assert ($observed.RoSkip -eq '0' -and !$observed.CardAwake -and !$observed.PlacedOrder) '-Experiment ro-off did not reach the runtime alone.'
        $meta=Get-ChildItem -LiteralPath (Join-Path $scratch 'exp-ro') -Filter '*.launch.json' | Get-Content -Raw | ConvertFrom-Json
        Assert ($meta.Experiment -eq 'ro-off' -and $meta.LauncherOverrides.VICTORY_GPU_RO_SKIP -eq '0') 'The comparison set is not recorded in the launch metadata.'
        & $launcherScript -Executable $runtime -GameDirectory $scratch -LogDirectory (Join-Path $scratch 'exp-threads') -SkipPreparation -SettingsFile $noSettings -Experiment fewer-threads
        $observed=Get-Content -LiteralPath (Join-Path $scratch 'observed.json') -Raw | ConvertFrom-Json
        Assert ($observed.ThinThreads -eq '6' -and !$observed.RoSkip -and !$observed.CardAwake) '-Experiment fewer-threads did not reach the runtime alone.'
        $failed=$false; try { & $launcherScript -Executable $runtime -GameDirectory $scratch -SkipPreparation -SettingsFile $noSettings -Experiment 'VICTORY_EVIL' } catch { $failed=$true }
        Assert $failed 'An unknown comparison set was accepted.'
        & $launcherScript -Executable $runtime -GameDirectory $scratch -LogDirectory (Join-Path $scratch 'exp-thin4') -SkipPreparation -SettingsFile $noSettings -Experiment pool-thin4
        $observed=Get-Content -LiteralPath (Join-Path $scratch 'observed.json') -Raw | ConvertFrom-Json
        Assert ($observed.ThinThreads -eq '4' -and !$observed.RoSkip -and !$observed.CardAwake) '-Experiment pool-thin4 did not reach the runtime alone.'
        # Every named set (but none) has its own switches: a name without them would compare nothing.
        $ast=[Management.Automation.Language.Parser]::ParseFile($launcherScript,[ref]$null,[ref]$null)
        $names=@($ast.ParamBlock.Parameters | Where-Object { $_.Name.VariablePath.UserPath -eq 'Experiment' } | ForEach-Object { $_.Attributes } | Where-Object { $_.TypeName.Name -eq 'ValidateSet' } | ForEach-Object { $_.PositionalArguments.Value })
        $definition=$ast.Find({ param($n) $n -is [Management.Automation.Language.FunctionDefinitionAst] -and $n.Name -eq 'Get-ExperimentSwitches' },$true)
        . ([scriptblock]::Create($definition.Extent.Text))
        $empty=@($names | Where-Object { $_ -ne 'none' -and (Get-ExperimentSwitches $_).Count -eq 0 })
        Assert ($names.Count -gt 30 -and (Get-ExperimentSwitches 'none').Count -eq 0 -and $empty.Count -eq 0) ('A comparison set has no switches: ' + ($empty -join ', '))
    } finally { $env:VICTORY_PLACED_ORDER=$null }
    # Preparation before the run takes the start's comparison set: 'rt' changes the shader cache key and
    # the ray tracing sets record pipelines a run without them never makes (the black first RT start).
    [IO.File]::WriteAllText((Join-Path $scratch 'shaders.rpf'),'Synthetic fixture; never read.')
    $prepared=Join-Path $scratch 'prepared.json'
    $env:VICTORY_SEAM_LOADS='inherited'
    try {
        & $launcherScript -Executable $runtime -GameDirectory $scratch -LogDirectory (Join-Path $scratch 'prep-rt') -SettingsFile $noSettings -Experiment rt | Out-Null
        $prep=Get-Content -LiteralPath $prepared -Raw | ConvertFrom-Json
        $observed=Get-Content -LiteralPath (Join-Path $scratch 'observed.json') -Raw | ConvertFrom-Json
        Assert ($prep.Verb -eq 'preload' -and $prep.SeamLoads -eq '1' -and $prep.EarlyDepth -eq '0' -and $prep.RtNative -eq '1' -and !$prep.Sentinel -and '--shader-jobs' -in $prep.Arguments -and $observed.Verb -eq 'run') '-Experiment rt was not prepared with its own switches before the run.'
        Assert ($env:VICTORY_SEAM_LOADS -eq 'inherited' -and !$env:VICTORY_RT_NATIVE -and !$env:VICTORY_EARLY_DEPTH -and $env:VICTORY_TEST_SENTINEL -eq 'keep') 'The preparation switches leaked into, or lost, the caller environment.'
        Assert (@(Get-ChildItem -LiteralPath (Join-Path $scratch 'prep-rt') -Filter '*-inputs.json').Count -eq 1) 'The preparation record did not go to the start''s own log folder.'
        Remove-Item -LiteralPath $prepared
        & $launcherScript -Executable $runtime -GameDirectory $scratch -LogDirectory (Join-Path $scratch 'prep-rtlite') -SettingsFile $noSettings -Experiment rt-lite | Out-Null
        $prep=Get-Content -LiteralPath $prepared -Raw | ConvertFrom-Json
        Assert ($prep.RtNative -eq '1' -and $prep.BvhHeld -eq '1536' -and !$prep.SeamLoads -and !$prep.EarlyDepth) '-Experiment rt-lite was not prepared with its own switches alone.'
        # Beta.16 defaults: ray tracing sets keep the structure builder's calls (no VICTORY_BVH_SKIP), the rest apply.
        $observed=Get-Content -LiteralPath (Join-Path $scratch 'observed.json') -Raw | ConvertFrom-Json
        Assert ($prep.B16 -eq ',1,1,1,500,0' -and $observed.B16 -eq ',1,1,1,500,0') 'A ray tracing set got VICTORY_BVH_SKIP, or lost the other beta.16 defaults.'
        Remove-Item -LiteralPath $prepared
        & $launcherScript -Executable $runtime -GameDirectory $scratch -LogDirectory (Join-Path $scratch 'prep-none') -SettingsFile $noSettings | Out-Null
        $prep=Get-Content -LiteralPath $prepared -Raw | ConvertFrom-Json
        Assert ($prep.Verb -eq 'preload' -and !$prep.SeamLoads -and !$prep.RtNative -and !$prep.EarlyDepth) 'A start without -Experiment prepared with a switch (or the caller''s own).'
        $observed=Get-Content -LiteralPath (Join-Path $scratch 'observed.json') -Raw | ConvertFrom-Json
        Assert ($observed.B16 -eq '1,1,1,1,500,0') 'A start without -Experiment did not run with the beta.16 defaults.'
        Assert ($prep.B16 -eq $observed.B16) 'The preparation did not use the run''s VICTORY_LOOP_GUARD (shader cache key) and other defaults.'
        $meta=Get-ChildItem -LiteralPath (Join-Path $scratch 'prep-none') -Filter '*.launch.json' | Get-Content -Raw | ConvertFrom-Json
        Assert ($meta.LauncherOverrides.VICTORY_LOOP_GUARD -eq '0' -and $meta.LauncherOverrides.VICTORY_GUARD_REST -eq '500') 'The beta.16 defaults are not recorded in the launch metadata.'
        Assert ($meta.LauncherOverrides.VICTORY_TITLE_USED_MB -eq '2048' -and $meta.LauncherOverrides.VICTORY_AMBIENT_RV -eq '1' -and $meta.LauncherOverrides.VICTORY_AMBIENT_SETTLE -eq '250,3') 'The beta.17 defaults are not recorded in the launch metadata.'
        Assert ($meta.LauncherOverrides.VICTORY_MIMALLOC -eq '1' -and $meta.LauncherOverrides.VICTORY_TEXTURE_LOOK_MS -eq '350' -and $meta.LauncherOverrides.VICTORY_GONE_NEUTRAL -eq '1' -and !$meta.LauncherOverrides.PSObject.Properties['VICTORY_SUBMIT_FRAMES']) 'The beta.18 defaults are not recorded in the launch metadata.'
        Assert ($meta.LauncherOverrides.VICTORY_HEAP_TWIN -eq '1' -and $meta.LauncherOverrides.VICTORY_TEXTURE_LOOK_BACKOFF -eq '1' -and $meta.LauncherOverrides.VICTORY_LIST_POOL_MOST -eq '192' -and !$meta.LauncherOverrides.PSObject.Properties['VICTORY_CBV_ALIGN']) 'The beta.19 defaults are not recorded in the launch metadata, or the flickering constant-buffer piece is on.'
        foreach($set in 'b17-off','b18-off','b16-best'){
            $dir=Join-Path $scratch ('b17-'+$set)
            & $launcherScript -Executable $runtime -GameDirectory $scratch -LogDirectory $dir -SkipPreparation -SettingsFile $noSettings -Experiment $set | Out-Null
            $over=(Get-ChildItem -LiteralPath $dir -Filter '*.launch.json' | Get-Content -Raw | ConvertFrom-Json).LauncherOverrides
            Assert ((!$over.PSObject.Properties['VICTORY_TITLE_USED_MB'] -or $over.VICTORY_TITLE_USED_MB -eq '0') -and !$over.PSObject.Properties['VICTORY_AMBIENT_RV']) "-Experiment $set got the beta.17 defaults."
            Assert (!$over.PSObject.Properties['VICTORY_MIMALLOC']) "-Experiment $set got the beta.18 defaults."
            Assert (!$over.PSObject.Properties['VICTORY_HEAP_TWIN']) "-Experiment $set got the beta.19 defaults."
        }
        # The comparison sets stay what they were: beta.18 whole, and beta.19 without the heap twin.
        foreach($set in 'b18m','b19c'){
            $dir=Join-Path $scratch ('b19-'+$set)
            & $launcherScript -Executable $runtime -GameDirectory $scratch -LogDirectory $dir -SkipPreparation -SettingsFile $noSettings -Experiment $set | Out-Null
            $over=(Get-ChildItem -LiteralPath $dir -Filter '*.launch.json' | Get-Content -Raw | ConvertFrom-Json).LauncherOverrides
            Assert ($over.VICTORY_MIMALLOC -eq '1' -and !$over.PSObject.Properties['VICTORY_HEAP_TWIN']) "-Experiment $set is not the comparison set it was."
        }
        # The beta.21 defaults ('b21m', over b20i and beta.19) come with no set named and equal -Experiment b21m.
        $dir=Join-Path $scratch 'b21-default'
        & $launcherScript -Executable $runtime -GameDirectory $scratch -LogDirectory $dir -SkipPreparation -SettingsFile $noSettings | Out-Null
        $over=(Get-ChildItem -LiteralPath $dir -Filter '*.launch.json' | Get-Content -Raw | ConvertFrom-Json).LauncherOverrides
        Assert ($over.VICTORY_TEXSPK_PASS_MS -eq '24' -and $over.VICTORY_TWIN_JOIN -eq '1' -and $over.VICTORY_BC_HISTORY_REUSE -eq '1' -and $over.VICTORY_HEAP_TWIN -eq '1' -and !$over.PSObject.Properties['VICTORY_QUIET_WAITS']) 'The beta.21 defaults lost the b20i/beta.19 base or the 24 ms texture cap.'
        Assert ($over.VICTORY_READBACK_DIRECT -eq '1' -and $over.VICTORY_DSTORAGE_ORDER -eq 'oldest' -and $over.VICTORY_ASK_HOLD_RUNS -eq '1' -and $over.VICTORY_TWIN_AHEAD_MS -eq '6' -and $over.VICTORY_SAFE_DIFF_SEND -eq '1' -and $over.VICTORY_NOTE_PARTS -eq '1' -and $over.VICTORY_MOUSE_CAPTURE -eq '1' -and !$over.PSObject.Properties['VICTORY_GUARD_PAGES']) 'The beta.21 defaults are not b21m.'
        # The beta.22 defaults ('b22h', over b21m): the detail distance really set, culling and title quality levels.
        Assert ($over.VICTORY_LOD_SCALE -eq '1' -and $over.VICTORY_SMALL_CULL -eq '1.35' -and $over.VICTORY_VEHICLE_LOD_BIAS -eq '0.5' -and $over.VICTORY_GRASS_SHADOWS -eq '0' -and $over.VICTORY_TITLE_QUALITY -eq 'textureQuality=2,treeQuality=2,imposterQuality=2') 'The beta.22 defaults are not b22h.'
        $dirM=Join-Path $scratch 'b22-h'
        & $launcherScript -Executable $runtime -GameDirectory $scratch -LogDirectory $dirM -SkipPreparation -SettingsFile $noSettings -Experiment b22h | Out-Null
        $overM=(Get-ChildItem -LiteralPath $dirM -Filter '*.launch.json' | Get-Content -Raw | ConvertFrom-Json).LauncherOverrides
        $pairs={ param($o) (@($o.PSObject.Properties | Sort-Object Name | ForEach-Object { "$($_.Name)=$($_.Value)" }) -join ';') }
        Assert ((& $pairs $over) -eq (& $pairs $overM)) 'The beta.22 defaults differ from -Experiment b22h.'
        # The beta.22 test sets: the beta.21 defaults with only their own change.
        foreach($set in 'b22a','b22b','b22c','b22d') {
            $dir=Join-Path $scratch ('beta22-'+$set)
            & $launcherScript -Executable $runtime -GameDirectory $scratch -LogDirectory $dir -SkipPreparation -SettingsFile $noSettings -Experiment $set | Out-Null
            $o22=(Get-ChildItem -LiteralPath $dir -Filter '*.launch.json' | Get-Content -Raw | ConvertFrom-Json).LauncherOverrides
            Assert ($o22.VICTORY_READBACK_DIRECT -eq '1' -and $o22.VICTORY_SAFE_DIFF_SEND -eq '1' -and $o22.VICTORY_MOUSE_CAPTURE -eq '1') "The beta.22 $set lacks the beta.21 defaults."
            $used = $(if ($set -in 'b22a','b22d') { '1024' } else { '2048' })
            $pass = $(if ($set -in 'b22b','b22d') { '32' } else { '24' })
            Assert ($o22.VICTORY_TITLE_USED_MB -eq $used -and $o22.VICTORY_TEXSPK_PASS_MS -eq $pass) "The beta.22 $set texture switches differ."
            Assert ((($set -in 'b22b','b22d') -and $o22.VICTORY_TEXSPK_BACKLOG -eq '1') -or (($set -notin 'b22b','b22d') -and !$o22.PSObject.Properties['VICTORY_TEXSPK_BACKLOG'])) "The beta.22 $set backlog switch differs."
            Assert ((($set -eq 'b22c') -and $o22.VICTORY_TITLE_PRIORITY_MOST -eq 'above-normal') -or (($set -ne 'b22c') -and !$o22.PSObject.Properties['VICTORY_TITLE_PRIORITY_MOST'])) "The beta.22 $set priority switch differs."
        }
        # The beta.20 comparison set stays beta.20 I, without the beta.21 defaults.
        $dir=Join-Path $scratch 'b20-b20i'
        & $launcherScript -Executable $runtime -GameDirectory $scratch -LogDirectory $dir -SkipPreparation -SettingsFile $noSettings -Experiment b20i | Out-Null
        $over=(Get-ChildItem -LiteralPath $dir -Filter '*.launch.json' | Get-Content -Raw | ConvertFrom-Json).LauncherOverrides
        Assert ($over.VICTORY_TEXSPK_PASS_MS -eq '16' -and $over.VICTORY_TWIN_JOIN -eq '1' -and !$over.PSObject.Properties['VICTORY_READBACK_DIRECT'] -and !$over.PSObject.Properties['VICTORY_MOUSE_CAPTURE']) '-Experiment b20i got the beta.21 defaults.'
        foreach($set in 'b21a','b21b','b21c','b21d') {
            $dir=Join-Path $scratch ('beta21-'+$set)
            & $launcherScript -Executable $runtime -GameDirectory $scratch -LogDirectory $dir -SkipPreparation -SettingsFile $noSettings -Experiment $set | Out-Null
            $over=(Get-ChildItem -LiteralPath $dir -Filter '*.launch.json' | Get-Content -Raw | ConvertFrom-Json).LauncherOverrides
            $expectedCap = $(if ($set -in 'b21c','b21d') { '24' } else { '16' })
            Assert ($over.VICTORY_TEXSPK_PASS_MS -eq $expectedCap -and $over.VICTORY_TWIN_JOIN -eq '1' -and $over.VICTORY_MOUSE_CAPTURE -eq '1' -and $over.VICTORY_MOUSE_WARP -eq '1') "The beta.21 $set baseline, texture cap or mouse camera switches are missing."
            Assert ((($set -ne 'b21a') -and $over.VICTORY_PARTLY_CLAMP -eq '1') -or (($set -eq 'b21a') -and !$over.PSObject.Properties['VICTORY_PARTLY_CLAMP'])) "The beta.21 $set texture A/B switch differs."
            Assert ((($set -eq 'b21d') -and $over.VICTORY_FSR_MIP_BIAS -eq '-1') -or (($set -ne 'b21d') -and !$over.PSObject.Properties['VICTORY_FSR_MIP_BIAS'])) "The beta.21 $set FSR mip bias differs."
            Assert (!$over.PSObject.Properties['VICTORY_READBACK_DIRECT']) "The beta.21 comparison set $set got the beta.21 defaults."
        }
        # Beta.22: the F1 menu's saved choices decide over the defaults (the mouse camera off stays off), and the
        # frame cap, mouse speed, inverted Y and key and pad assignments it saved reach the runtime.
        $dir=Join-Path $scratch 'b22-saved'
        $saved=Join-Path $scratch 'b22-saved-settings.txt'
        Set-Content -LiteralPath $saved -Encoding utf8 -Value @('VICTORY_MOUSE_CAPTURE=0','VICTORY_FPS_CAP=30','VICTORY_MOUSE_SENSITIVITY=1.5','VICTORY_MOUSE_INVERT_Y=1','VICTORY_KEY_A=32','VICTORY_PAD_B=A','VICTORY_FPS_CAP_X=9','VICTORY_KEY_X=999','VICTORY_AMBIENT_FLOOR=medium','VICTORY_FSR_VERSION=3.1')
        & $launcherScript -Executable $runtime -GameDirectory $scratch -LogDirectory $dir -SkipPreparation -SettingsFile $saved | Out-Null
        $over=(Get-ChildItem -LiteralPath $dir -Filter '*.launch.json' | Get-Content -Raw | ConvertFrom-Json).LauncherOverrides
        Assert ($over.VICTORY_MOUSE_CAPTURE -eq '0' -and $over.VICTORY_FPS_CAP -eq '30' -and $over.VICTORY_MOUSE_SENSITIVITY -eq '1.5' -and $over.VICTORY_MOUSE_INVERT_Y -eq '1' -and $over.VICTORY_KEY_A -eq '32' -and $over.VICTORY_PAD_B -eq 'A') 'The F1 menu''s saved mouse, frame cap or button choices did not reach the runtime.'
        # INTERIOR LIGHT acts only with the ambient estimate, which the default set must keep.
        Assert ($over.VICTORY_AMBIENT_FLOOR -eq 'medium' -and $over.VICTORY_AMBIENT -and $over.VICTORY_AMBIENT_RV -eq '1') 'The F1 menu''s INTERIOR LIGHT did not reach the runtime, or the default set has no ambient estimate.'
        Assert ($over.VICTORY_FSR_VERSION -eq '3.1') 'The F1 menu''s AMD FSR VERSION did not reach the runtime.'
        Assert (!$over.PSObject.Properties['VICTORY_FPS_CAP_X'] -and !$over.PSObject.Properties['VICTORY_KEY_X']) 'A key or value the menu does not write was taken from its file.'
        # An older save's empty mouse capture is this start's own (on); no frame cap unless one was saved.
        Set-Content -LiteralPath $saved -Encoding utf8 -Value @('VICTORY_MOUSE_CAPTURE=','VICTORY_FPS_CAP=')
        $dir=Join-Path $scratch 'b22-saved-empty'
        & $launcherScript -Executable $runtime -GameDirectory $scratch -LogDirectory $dir -SkipPreparation -SettingsFile $saved | Out-Null
        $over=(Get-ChildItem -LiteralPath $dir -Filter '*.launch.json' | Get-Content -Raw | ConvertFrom-Json).LauncherOverrides
        Assert ($over.VICTORY_MOUSE_CAPTURE -eq '1' -and !$over.PSObject.Properties['VICTORY_FPS_CAP']) 'An empty saved value did not leave the start''s own.'
        $dir=Join-Path $scratch 'b20-b19c'
        & $launcherScript -Executable $runtime -GameDirectory $scratch -LogDirectory $dir -SkipPreparation -SettingsFile $noSettings -Experiment b19c | Out-Null
        $over=(Get-ChildItem -LiteralPath $dir -Filter '*.launch.json' | Get-Content -Raw | ConvertFrom-Json).LauncherOverrides
        Assert (!$over.PSObject.Properties['VICTORY_TWIN_JOIN']) '-Experiment b19c got the beta.20 defaults.'
        # The beta.20 sets add their pieces over the beta.19 defaults.
        $dir=Join-Path $scratch 'b20-b20b'
        & $launcherScript -Executable $runtime -GameDirectory $scratch -LogDirectory $dir -SkipPreparation -SettingsFile $noSettings -Experiment b20b | Out-Null
        $over=(Get-ChildItem -LiteralPath $dir -Filter '*.launch.json' | Get-Content -Raw | ConvertFrom-Json).LauncherOverrides
        Assert ($over.VICTORY_QUIET_WAITS -eq '1' -and $over.VICTORY_TWIN_JOIN -eq '1' -and $over.VICTORY_BC_HISTORY_REUSE -eq '1' -and $over.VICTORY_HEAP_TWIN -eq '1' -and $over.VICTORY_MIMALLOC -eq '1') '-Experiment b20b is not the beta.19 defaults with the beta.20 pieces.'
        # Ray tracing was played with the beta.18 defaults: it gets them, without VICTORY_BVH_SKIP.
        $dir=Join-Path $scratch 'b18-rt-lite'
        & $launcherScript -Executable $runtime -GameDirectory $scratch -LogDirectory $dir -SkipPreparation -SettingsFile $noSettings -Experiment rt-lite | Out-Null
        $over=(Get-ChildItem -LiteralPath $dir -Filter '*.launch.json' | Get-Content -Raw | ConvertFrom-Json).LauncherOverrides
        Assert ($over.VICTORY_RT_NATIVE -eq '1' -and $over.VICTORY_MIMALLOC -eq '1' -and !$over.PSObject.Properties['VICTORY_HEAP_TWIN'] -and $over.VICTORY_TITLE_USED_MB -eq '2048' -and !$over.PSObject.Properties['VICTORY_BVH_SKIP']) '-Experiment rt-lite is not the beta.18 defaults, or got the heap twin that flickered with ray tracing.'
        $dir=Join-Path $scratch 'b18-lod-full'
        & $launcherScript -Executable $runtime -GameDirectory $scratch -LogDirectory $dir -SkipPreparation -SettingsFile $noSettings -Experiment lod-full | Out-Null
        $over=(Get-ChildItem -LiteralPath $dir -Filter '*.launch.json' | Get-Content -Raw | ConvertFrom-Json).LauncherOverrides
        Assert ($over.VICTORY_LOD_SCALE -eq '1' -and $over.VICTORY_MIMALLOC -eq '1') '-Experiment lod-full is not the beta.18 defaults with the full world detail.'
        Remove-Item -LiteralPath $prepared
        & $launcherScript -Executable $runtime -GameDirectory $scratch -LogDirectory (Join-Path $scratch 'prep-normal') -SettingsFile $noSettings -Experiment b16-normal | Out-Null
        $prep=Get-Content -LiteralPath $prepared -Raw | ConvertFrom-Json
        $observed=Get-Content -LiteralPath (Join-Path $scratch 'observed.json') -Raw | ConvertFrom-Json
        Assert ($prep.B16 -eq '0,0,0,0,3000,1' -and $observed.B16 -eq '0,0,0,0,3000,1') '-Experiment b16-normal did not restore the earlier defaults in preparation and run.'
        Remove-Item -LiteralPath $prepared
        & $launcherScript -Executable $runtime -GameDirectory $scratch -LogDirectory (Join-Path $scratch 'prep-best') -SkipPreparation -SettingsFile $noSettings -Experiment b16-best | Out-Null
        $observed=Get-Content -LiteralPath (Join-Path $scratch 'observed.json') -Raw | ConvertFrom-Json
        Assert ($observed.B16 -eq '1,1,1,1,500,0') '-Experiment b16-best is not the same as the defaults.'
        & $launcherScript -Executable $runtime -GameDirectory $scratch -LogDirectory (Join-Path $scratch 'prep-loop') -SkipPreparation -SettingsFile $noSettings -Experiment loopguard-off | Out-Null
        $observed=Get-Content -LiteralPath (Join-Path $scratch 'observed.json') -Raw | ConvertFrom-Json
        Assert ($observed.B16 -eq '1,1,1,1,500,0') 'A set naming one default switch lost the others.'
        & $launcherScript -Executable $runtime -GameDirectory $scratch -LogDirectory (Join-Path $scratch 'prep-skip') -SkipPreparation -SettingsFile $noSettings -Experiment rt | Out-Null
        Assert (!(Test-Path -LiteralPath $prepared)) '-SkipPreparation still prepared.'
    } finally { $env:VICTORY_SEAM_LOADS=$null }
    $prepareScript=Join-Path (Split-Path $launcherScript -Parent) 'PREPARE_AMD.ps1'
    foreach($bad in @(@{VICTORY_HOME='x'},@{PATH='x'},@{VICTORY_RT_NATIVE="1`nVICTORY_EVIL=1"})) {
        $rejected=$false
        try { & $prepareScript -Executable $runtime -GameDirectory $scratch -RuntimeSwitches $bad -Diagnostic | Out-Null } catch { $rejected=$_.Exception.Message -like '*not accepted*' }
        Assert $rejected 'PREPARE_AMD accepted a runtime switch outside the VICTORY_ one-line set.'
    }
    # PREPARE_AMD.ps1 started alone (no run switches) prepares with the beta.16 defaults; a named switch wins.
    & $prepareScript -Executable $runtime -GameDirectory $scratch -LogDirectory (Join-Path $scratch 'prep-alone') | Out-Null
    $prep=Get-Content -LiteralPath $prepared -Raw | ConvertFrom-Json
    Assert ($prep.B16 -eq '1,1,1,1,500,0') 'PREPARE_AMD alone did not prepare with the beta.16 defaults.'
    Remove-Item -LiteralPath $prepared
    & $prepareScript -Executable $runtime -GameDirectory $scratch -LogDirectory (Join-Path $scratch 'prep-alone-rt') -RuntimeSwitches ([ordered]@{VICTORY_RT_NATIVE='1';VICTORY_LOOP_GUARD='1'}) | Out-Null
    $prep=Get-Content -LiteralPath $prepared -Raw | ConvertFrom-Json
    Assert ($prep.B16 -eq ',1,1,1,500,1' -and $prep.RtNative -eq '1') 'PREPARE_AMD overrode a named switch or skipped VICTORY_BVH_SKIP wrongly.'
    Remove-Item -LiteralPath $prepared
    Write-Output 'LAUNCHER_TESTS: 55 cases passed; synthetic runtime only, no title or DLL execution.'
} finally {
    foreach($key in $old.Keys){[Environment]::SetEnvironmentVariable($key,$old[$key],'Process')}
    $resolved=[IO.Path]::GetFullPath($scratch)
    $tempRoot=[IO.Path]::GetFullPath([IO.Path]::GetTempPath()).TrimEnd([IO.Path]::DirectorySeparatorChar)+[IO.Path]::DirectorySeparatorChar
    if(!$resolved.StartsWith($tempRoot,[StringComparison]::OrdinalIgnoreCase) -or [IO.Path]::GetFileName($resolved) -notlike 'victory-launch-test-*'){throw 'Unexpected fixture cleanup path.'}
    if(Test-Path -LiteralPath $resolved){Remove-Item -LiteralPath $resolved -Recurse -Force}
}
