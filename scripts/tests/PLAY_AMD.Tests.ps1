[CmdletBinding()]
param()
Set-StrictMode -Version Latest
$ErrorActionPreference='Stop'
$launcher=Join-Path (Split-Path $PSScriptRoot -Parent) 'PLAY_AMD.ps1'
$scratch=Join-Path ([IO.Path]::GetTempPath()) ('victory-launch-test-'+[guid]::NewGuid().ToString('N'))
$old=@{}
foreach($key in @('VICTORY_TEXTURE_NO_WAIT','VICTORY_TEST_SENTINEL')) {
    $old[$key]=[Environment]::GetEnvironmentVariable($key,'Process')
}
function Assert([bool]$Condition,[string]$Message) { if(!$Condition){throw $Message} }
try {
    New-Item -ItemType Directory -Path $scratch | Out-Null
    $image=Join-Path $scratch 'game_scarlett_master.exe'
    [IO.File]::WriteAllText($image,'Synthetic fixture; never loaded.')
    $runtime=Join-Path $scratch 'mock-runtime.ps1'
    @'
param([string]$Verb,[string]$Image)
if(Test-Path -LiteralPath (Join-Path $PSScriptRoot 'fail.marker')) { exit 7 }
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
    Arguments=@($args)
} | ConvertTo-Json | Set-Content -LiteralPath (Join-Path $PSScriptRoot 'observed.json')
exit 0
'@ | Set-Content -LiteralPath $runtime -Encoding utf8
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
    Write-Output 'LAUNCHER_TESTS: 14 cases passed; synthetic runtime only, no title or DLL execution.'
} finally {
    foreach($key in $old.Keys){[Environment]::SetEnvironmentVariable($key,$old[$key],'Process')}
    $resolved=[IO.Path]::GetFullPath($scratch)
    $tempRoot=[IO.Path]::GetFullPath([IO.Path]::GetTempPath()).TrimEnd([IO.Path]::DirectorySeparatorChar)+[IO.Path]::DirectorySeparatorChar
    if(!$resolved.StartsWith($tempRoot,[StringComparison]::OrdinalIgnoreCase) -or [IO.Path]::GetFileName($resolved) -notlike 'victory-launch-test-*'){throw 'Unexpected fixture cleanup path.'}
    if(Test-Path -LiteralPath $resolved){Remove-Item -LiteralPath $resolved -Recurse -Force}
}
