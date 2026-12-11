[CmdletBinding()]
# VIctory Bogdy V2.1: makes the release ZIP that plays without the launcher ("extract and double-click"),
# from a BUILD_AMD.ps1 artifact folder. Adds, checked against pinned SHA-256s, the runtime files the
# V2.0 ZIP lacked (players hit "missing DLLs"): D3D12\D3D12Core.dll (DirectX Agility SDK 1.620.2) and the
# three fsr\ DLLs (AMD FidelityFX SDK 2.4.0 signed binaries), with their licences (packaging\licenses),
# and the double-click starts JUGAR.cmd / PLAY.cmd / PREPARAR.cmd (scripts\START_PACKAGE.cmd).
# Writes <OutDirectory>\package\, the ZIP and SHA256SUMS.txt. It builds nothing and publishes nothing.
param(
    # A BUILD_AMD.ps1 output folder: victory-amd.exe, build-info.json, shader-replace\.
    [Parameter(Mandatory)][string]$Artifact,
    [Parameter(Mandatory)][ValidatePattern('^\d+\.\d+\.\d+(-[0-9A-Za-z.]+)?$')][string]$Version,
    # A folder holding D3D12\D3D12Core.dll and fsr\*.dll (e.g. backups\v2.0.0-runtime-dlls-1809).
    [string]$RuntimeDlls = $env:VICTORY_RUNTIME_DLLS,
    # The verified SDL3.dll (3.4.22) and its licence text.
    [Parameter(Mandatory)][string]$Sdl3Dll,
    [Parameter(Mandatory)][string]$Sdl3License,
    [string]$OutDirectory,
    [switch]$Force
)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$root = Split-Path -Parent $PSScriptRoot

# Pinned: the same bytes as Microsoft's NuGet package and AMD's SDK tag (checked 2026-12-11).
$pinned = [ordered]@{
    'D3D12\D3D12Core.dll' = '70a6d47d335b4a15180544c01a35b84474522a369dc582d85fe057313a3aeaa0'
    'fsr\amd_fidelityfx_loader_dx12.dll' = 'e2191d3c0828be45eb8affd4e3ec0378f2293adc345b772a7170edcf3b021ecb'
    'fsr\amd_fidelityfx_upscaler_dx12.dll' = 'aad4fccccb29084a655f9a4f9f613bd22c8c03fb4a0f8840148cc6543b4ccace'
    'fsr\amd_fidelityfx_framegeneration_dx12.dll' = 'e6843252f58b0341a0d80f6a20bc0d840643ee95bc48c22cac08745344577bb6'
    'SDL3.dll' = '6cffcf8abea2d0368ac7685e1e9bdf02a4f8d02bc33f623801f5898de70c9aa1'
}

function Get-Sha256([string]$Path) { (Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash.ToLowerInvariant() }
function Assert-File([string]$Path) { if (!(Test-Path -LiteralPath $Path -PathType Leaf)) { throw "Missing: $Path" } }

$exe = Join-Path $Artifact 'victory-amd.exe'
$info = Join-Path $Artifact 'build-info.json'
$shaders = Join-Path $Artifact 'shader-replace'
Assert-File $exe; Assert-File $info; Assert-File $Sdl3Dll; Assert-File $Sdl3License
if (!(Test-Path -LiteralPath $shaders -PathType Container)) { throw "Missing: $shaders" }
if ([string]::IsNullOrWhiteSpace($RuntimeDlls)) { throw 'No -RuntimeDlls (or VICTORY_RUNTIME_DLLS) folder.' }
$build = Get-Content -LiteralPath $info -Raw | ConvertFrom-Json
if ($build.sha256 -ne (Get-Sha256 $exe)) { throw 'victory-amd.exe does not match its build-info.json' }
if ($build.dirty) { Write-Warning 'The build was made from a tree with uncommitted changes.' }

if ([string]::IsNullOrWhiteSpace($OutDirectory)) { $OutDirectory = Join-Path $root "build\package\v$Version" }
$package = Join-Path $OutDirectory 'package'
if (Test-Path -LiteralPath $package) {
    if (!$Force) { throw "$package exists (use -Force to make it again)" }
    Remove-Item -LiteralPath $package -Recurse -Force
}
New-Item -ItemType Directory -Force (Join-Path $package 'scripts'), (Join-Path $package 'D3D12'), (Join-Path $package 'fsr') | Out-Null

Copy-Item -LiteralPath $exe, $info -Destination $package
Copy-Item -LiteralPath $shaders -Destination (Join-Path $package 'shader-replace') -Recurse
Copy-Item -LiteralPath $Sdl3Dll -Destination (Join-Path $package 'SDL3.dll')
Copy-Item -LiteralPath $Sdl3License -Destination (Join-Path $package 'SDL3-LICENSE.txt')
foreach ($rel in $pinned.Keys | Where-Object { $_ -ne 'SDL3.dll' }) {
    $from = Join-Path $RuntimeDlls $rel
    Assert-File $from
    Copy-Item -LiteralPath $from -Destination (Join-Path $package $rel)
}
foreach ($rel in $pinned.Keys) {
    $sha = Get-Sha256 (Join-Path $package $rel)
    if ($sha -ne $pinned[$rel]) { throw "$rel SHA-256 $sha is not the pinned $($pinned[$rel])" }
}
foreach ($name in 'PLAY_AMD.ps1', 'PREPARE_AMD.ps1', 'default-settings.ini', 'START_PACKAGE.cmd') {
    Copy-Item -LiteralPath (Join-Path $PSScriptRoot $name) -Destination (Join-Path $package 'scripts')
}
Copy-Item -LiteralPath (Join-Path $root 'LICENSE'), (Join-Path $root 'NOTICE.md') -Destination $package
$packaging = Join-Path $root 'packaging'
foreach ($name in 'README.md', 'JUGAR.cmd', 'PLAY.cmd', 'PREPARAR.cmd') {
    Copy-Item -LiteralPath (Join-Path $packaging $name) -Destination $package
}
Copy-Item -LiteralPath (Join-Path $packaging 'licenses') -Destination (Join-Path $package 'licenses') -Recurse

$zipName = "victory-bogdy-v$Version-windows-x64-$($build.cpuTarget).zip"
$zip = Join-Path $OutDirectory $zipName
if (Test-Path -LiteralPath $zip) { Remove-Item -LiteralPath $zip -Force }
Add-Type -AssemblyName System.IO.Compression.FileSystem
[IO.Compression.ZipFile]::CreateFromDirectory($package, $zip, [IO.Compression.CompressionLevel]::Optimal, $false)
$zipSha = Get-Sha256 $zip
$exeSha = Get-Sha256 (Join-Path $package 'victory-amd.exe')
"$zipSha  $zipName`n$exeSha  victory-amd.exe" | Set-Content -LiteralPath (Join-Path $OutDirectory 'SHA256SUMS.txt') -Encoding ascii
Write-Output "PACKAGE=$package"
Write-Output "ZIP=$zip"
Write-Output "SHA256=$zipSha"
