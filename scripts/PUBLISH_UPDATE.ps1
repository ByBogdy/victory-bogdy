[CmdletBinding()]
param([switch]$Diagnostic)
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent
& (Join-Path $PSScriptRoot 'VALIDATE_SOURCE.ps1')
$remote = (& git -C $root remote get-url origin | Out-String).Trim()
if ($LASTEXITCODE -ne 0 -or $remote -notmatch '^https://github\.com/[A-Za-z0-9_.-]+/victory-bogdy(?:\.git)?$') {
    throw 'Origin must be the intended victory-bogdy GitHub repository, without credentials.'
}
$branch = (& git -C $root symbolic-ref --short HEAD | Out-String).Trim()
if ($LASTEXITCODE -ne 0 -or $branch -notmatch '^[A-Za-z0-9_./-]+$') { throw 'Invalid or detached branch.' }
if ($Diagnostic) { Write-Output "Ready to push validated branch: $branch"; return }
& git -C $root push --porcelain origin "HEAD:refs/heads/$branch"
if ($LASTEXITCODE -ne 0) { throw 'Source push failed. The local commit is retained.' }
