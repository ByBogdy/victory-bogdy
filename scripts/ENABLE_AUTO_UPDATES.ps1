[CmdletBinding(SupportsShouldProcess)]
param([switch]$Disable)
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent
if ($PSCmdlet.ShouldProcess('This repository only', 'Configure the post-commit publication hook')) {
    $existing = (& git -C $root config --local --get core.hooksPath | Out-String).Trim()
    if ($existing -and $existing -ne '.githooks') { throw 'Existing foreign hooks are preserved; review configuration before changing it.' }
    if ($Disable) {
        & git -C $root config --local --unset core.hooksPath
        if ($LASTEXITCODE -notin @(0,5)) { throw 'Unable to remove hook configuration.' }
    } else {
        & git -C $root config --local core.hooksPath .githooks
        if ($LASTEXITCODE -ne 0) { throw 'Unable to configure hook.' }
    }
}
