# Local fake pipe only: never connects tests to Discord or publishes real activity.
$ErrorActionPreference='Stop'
$root=Split-Path (Split-Path $PSScriptRoot -Parent) -Parent
$worker=Join-Path $root 'runtime/apps/victory/src/discord_presence.ps1'
. $worker -LoadOnly
function Assert-Presence([bool]$Condition,[string]$Reason){if(!$Condition){throw $Reason}}
function Start-HiddenPresenceProcess([string[]]$Arguments){
    $info=[Diagnostics.ProcessStartInfo]::new('pwsh')
    $info.UseShellExecute=$false
    $info.CreateNoWindow=$true
    foreach($argument in $Arguments){$info.ArgumentList.Add($argument)}
    return [Diagnostics.Process]::Start($info)
}
$scratch=Join-Path ([IO.Path]::GetTempPath()) ('victory-presence-test-'+[Guid]::NewGuid().ToString('N'))
$null=[IO.Directory]::CreateDirectory($scratch)
$script:clock=[Diagnostics.Stopwatch]::StartNew()
$script:StopAfterSeconds=0
$script:runtime=[Diagnostics.Process]::GetCurrentProcess()
$children=[Collections.Generic.List[Diagnostics.Process]]::new()
$servers=[Collections.Generic.List[IO.Pipes.NamedPipeServerStream]]::new()
try{
    foreach($fallback in @($false,$true)){
        $prefix='victory-test-'+[Guid]::NewGuid().ToString('N')+'-'
        $server=[IO.Pipes.NamedPipeServerStream]::new($prefix+'0',[IO.Pipes.PipeDirection]::InOut,1,[IO.Pipes.PipeTransmissionMode]::Byte,[IO.Pipes.PipeOptions]::Asynchronous)
        $servers.Add($server)
        $dummy=Start-HiddenPresenceProcess @('-NoProfile','-NonInteractive','-Command','Start-Sleep -Seconds 30')
        $children.Add($dummy)
        $status=Join-Path $scratch ('status-'+$dummy.Id+'.json')
        $waiting=$server.WaitForConnectionAsync()
        if($fallback){
            $child=Start-HiddenPresenceProcess @('-NoProfile','-NonInteractive','-File',$worker,'-RuntimePid',([string]$dummy.Id),'-PipePrefix',$prefix,'-PipeCount','1','-StatusFile',$status,'-StopAfterSeconds','20')
        }else{
            # Exercise the same embedded script-block invocation as the Rust application.
            $body=[IO.File]::ReadAllText($worker)
            $quotedStatus=$status.Replace("'","''")
            $command="& { $body } -RuntimePid $($dummy.Id) -PipePrefix '$prefix' -PipeCount 1 -StatusFile '$quotedStatus' -StopAfterSeconds 20"
            $child=Start-HiddenPresenceProcess @('-NoProfile','-NonInteractive','-Command',$command)
        }
        $children.Add($child)
        Assert-Presence ($waiting.Wait(5000)) 'Worker did not connect to isolated test server'
        $frame=Receive-PresenceFrame $server 3000
        $handshake=Read-PresenceJson $frame
        Assert-Presence ($frame.Opcode -eq 0 -and $handshake.v -eq 1 -and $handshake.client_id -eq '1576336210010312704') 'Handshake differs from configured public application'
        # Fragment the READY header and payload; private user data must never be saved.
        $payload=[Text.Encoding]::UTF8.GetBytes('{"evt":"READY","data":{"user":"PRIVATE_TEST_USER"}}')
        $wire=[byte[]]::new(8+$payload.Length)
        [BitConverter]::GetBytes([uint32]1).CopyTo($wire,0)
        [BitConverter]::GetBytes([uint32]$payload.Length).CopyTo($wire,4)
        $payload.CopyTo($wire,8)
        for($at=0;$at -lt $wire.Length;$at+=3){$server.Write($wire,$at,[math]::Min(3,$wire.Length-$at))}
        $activity=Read-PresenceJson (Receive-PresenceFrame $server 3000)
        Assert-Presence ($activity.cmd -eq 'SET_ACTIVITY' -and $activity.args.pid -eq $dummy.Id) 'Activity not scoped to owned title process'
        Assert-Presence ($activity.args.activity.details -eq 'JUGANDO EN PC - GTA 6 BY BOGDY' -and $activity.args.activity.type -eq 0 -and $activity.args.activity.assets.large_image -eq 'logo') 'Activity identity/artwork differs'
        $buttons=@($activity.args.activity.buttons)
        Assert-Presence ($buttons.Count -eq 2 -and $buttons[0].label -eq 'PLAY' -and $buttons[0].url -eq 'https://github.com/ByBogdy/victory-bogdy/releases' -and $buttons[1].label -eq 'DISCORD' -and $buttons[1].url -eq 'https://discord.gg/Q2qbVBvW9c') 'PLAY and DISCORD buttons differ'
        if($fallback){
            Send-PresenceJson $server 1 @{evt='ERROR';nonce=$activity.nonce;data=@{code=4000}}
            $activity=Read-PresenceJson (Receive-PresenceFrame $server 3000)
            Assert-Presence ($null -eq (Get-PresenceField $activity.args.activity 'assets')) 'Rejected artwork prevented text-only fallback'
            Assert-Presence (@($activity.args.activity.buttons).Count -eq 2) 'The buttons went with the artwork'
            Send-PresenceJson $server 1 @{evt='ERROR';nonce=$activity.nonce;data=@{code=4000}}
            $activity=Read-PresenceJson (Receive-PresenceFrame $server 3000)
            Assert-Presence ($null -eq (Get-PresenceField $activity.args.activity 'buttons')) 'Rejected buttons prevented text-only fallback'
        }
        Send-PresenceJson $server 1 @{cmd='SET_ACTIVITY';nonce=$activity.nonce;data=@{}}
        $ping=[Text.Encoding]::UTF8.GetBytes('ping')
        Send-PresenceFrame $server 3 $ping
        $pong=Receive-PresenceFrame $server 3000
        Assert-Presence ($pong.Opcode -eq 4 -and [Text.Encoding]::UTF8.GetString($pong.Payload) -eq 'ping') 'PING was not answered'
        $record=Get-Content -LiteralPath $status -Raw|ConvertFrom-Json
        Assert-Presence ($record.Phase -eq 'Acknowledged' -and $record.Artwork -eq !$fallback) 'Acknowledgement not recorded accurately'
        Assert-Presence (!(Get-Content $status -Raw).Contains('PRIVATE_TEST_USER')) 'Private READY data leaked into status'
        $dummy.Kill()
        $clear=Read-PresenceJson (Receive-PresenceFrame $server 3000)
        Assert-Presence ($clear.cmd -eq 'SET_ACTIVITY' -and $clear.args.pid -eq $dummy.Id -and $null -eq $clear.args.activity) 'Activity not cleared after title exit'
        Assert-Presence ($child.WaitForExit(5000) -and $child.ExitCode -eq 0) 'Worker did not exit after title'
        $server.Dispose()
    }
    # No Discord: bounded helper exits without touching a real Discord pipe.
    $watch=[Diagnostics.Stopwatch]::StartNew()
    $absent=Start-HiddenPresenceProcess @('-NoProfile','-NonInteractive','-File',$worker,'-RuntimePid',([string]$PID),'-PipePrefix',('victory-absent-'+[Guid]::NewGuid().ToString('N')),'-PipeCount','1','-StatusFile',(Join-Path $scratch 'absent.json'),'-StopAfterSeconds','1')
    $children.Add($absent)
    Assert-Presence ($absent.WaitForExit(5000) -and $absent.ExitCode -eq 0 -and $watch.Elapsed.TotalSeconds -lt 5) 'Unavailable service was not harmless/bounded'
    $prefix='victory-silent-'+[Guid]::NewGuid().ToString('N')+'-'
    $silent=[IO.Pipes.NamedPipeServerStream]::new($prefix+'0',[IO.Pipes.PipeDirection]::InOut,1,[IO.Pipes.PipeTransmissionMode]::Byte,[IO.Pipes.PipeOptions]::Asynchronous)
    $servers.Add($silent)
    $waiting=$silent.WaitForConnectionAsync()
    $child=Start-HiddenPresenceProcess @('-NoProfile','-NonInteractive','-File',$worker,'-RuntimePid',([string]$PID),'-PipePrefix',$prefix,'-PipeCount','1','-StatusFile',(Join-Path $scratch 'silent.json'),'-StopAfterSeconds','2')
    $children.Add($child)
    Assert-Presence ($waiting.Wait(5000)) 'Silent-peer test did not connect'
    Assert-Presence ($child.WaitForExit(5000) -and $child.ExitCode -eq 0) 'Silent peer held the helper past its lifetime'
    # Reject oversized and unknown-opcode packets before allocating their body.
    foreach($header in @(@([uint32]1,[uint32]65537),@([uint32]8,[uint32]0))){
        $memory=[IO.MemoryStream]::new()
        $memory.Write([BitConverter]::GetBytes($header[0]))
        $memory.Write([BitConverter]::GetBytes($header[1]))
        $memory.Position=0
        $failed=$false
        try{$null=Receive-PresenceFrame $memory 100}catch{$failed=$true}finally{$memory.Dispose()}
        Assert-Presence $failed 'Malformed packet accepted'
    }
    Write-Output 'DISCORD_PRESENCE_TESTS: isolated handshake/fragmentation/activity/artwork fallback/ping/clear/unavailable/packet bounds passed; no real Discord activity published.'
}finally{
    foreach($child in $children){try{if(!$child.HasExited){$child.Kill()};$child.Dispose()}catch{}}
    foreach($server in $servers){$server.Dispose()}
    $script:runtime.Dispose()
    $resolved=[IO.Path]::GetFullPath($scratch)
    $temp=[IO.Path]::GetFullPath([IO.Path]::GetTempPath())
    if(!$resolved.StartsWith($temp,[StringComparison]::OrdinalIgnoreCase) -or !(Split-Path $resolved -Leaf).StartsWith('victory-presence-test-')){throw 'Unsafe scratch cleanup target'}
    Remove-Item -LiteralPath $resolved -Recurse -Force
}
