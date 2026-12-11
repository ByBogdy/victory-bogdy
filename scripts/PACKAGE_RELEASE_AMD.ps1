[CmdletBinding()]
# VIctory Bogdy V2.1: makes the release ZIP from a READY release folder (the folder the user tested, e.g.
# releases\v2.1-final): victory-amd.exe, SDL3.dll, D3D12\, fsr\, scripts\, shader-replace\, LICENSE, NOTICE.md.
# (scripts\PACKAGE_AMD.ps1 does the same from a BUILD_AMD.ps1 artifact; this one packs what was tested.)
#
# It REFUSES (nothing is written) when:
#   - a required file is missing, or SDL3.dll / D3D12Core.dll / fsr\*.dll is not the pinned SHA-256;
#   - any script of the folder holds the A/B test hook VICTORY_TEST_ENV;
#   - scripts\PLAY_AMD.ps1 does not name this version (banner "V<major>.<minor>");
#   - there is no build-info.json (the launcher would refuse the ZIP) or its sha256 is not the exe's;
#   - the folder holds NVIDIA DLSS files (never redistributed: dlss\, nvngx*, sl.*.dll).
# It copies only an allow-list, so logs, caches, controls.ini, state.ini, JUGAR-*.cmd experiments, the
# debug layer (d3d12SDKLayers.dll) and the player's mods\ are never in the ZIP. The Visual C++ runtime DLLs
# (msvcp140, vcruntime140, vcruntime140_1) go in when the folder has them (app-local redistribution).
# Bogdy Menu (mods\) is NOT included by default: the launcher installs it and toggles it; a menu already in
# mods\ without the launcher's marker could not be switched off. -IncludeMenu adds it for a no-launcher ZIP.
# Output: <OutDirectory>\package\, victory-bogdy-v<Version>-windows-x64-<cpu>.zip, SHA256SUMS.txt (ZIP + exe).
# Finally the ZIP is unzipped into a clean folder and every required file is checked again.
param(
    [Parameter(Mandatory)][string]$ReleaseFolder,
    [Parameter(Mandatory)][ValidatePattern('^\d+\.\d+\.\d+(-[0-9A-Za-z.]+)?$')][string]$Version,
    [string]$OutDirectory,
    [string]$CpuTarget = 'x86-64-v3',
    # build-info.json of the BUILD_AMD.ps1 artifact the folder's exe came from (needed when the folder has none).
    [string]$BuildInfo,
    [switch]$IncludeMenu,
    [switch]$Force
)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$repo = Split-Path -Parent $PSScriptRoot
$ReleaseFolder = (Resolve-Path -LiteralPath $ReleaseFolder).Path
if ([string]::IsNullOrWhiteSpace($OutDirectory)) { $OutDirectory = Join-Path $repo "build\package\v$Version" }

$pins = [ordered]@{
    'D3D12\D3D12Core.dll'                         = '70a6d47d335b4a15180544c01a35b84474522a369dc582d85fe057313a3aeaa0'
    'fsr\amd_fidelityfx_loader_dx12.dll'          = 'e2191d3c0828be45eb8affd4e3ec0378f2293adc345b772a7170edcf3b021ecb'
    'fsr\amd_fidelityfx_upscaler_dx12.dll'        = 'aad4fccccb29084a655f9a4f9f613bd22c8c03fb4a0f8840148cc6543b4ccace'
    'fsr\amd_fidelityfx_framegeneration_dx12.dll' = 'e6843252f58b0341a0d80f6a20bc0d840643ee95bc48c22cac08745344577bb6'
    'SDL3.dll'                                    = '6cffcf8abea2d0368ac7685e1e9bdf02a4f8d02bc33f623801f5898de70c9aa1'
}
$required = @('victory-amd.exe', 'LICENSE', 'NOTICE.md', 'scripts\PLAY_AMD.ps1', 'scripts\PREPARE_AMD.ps1', 'scripts\default-settings.ini') + @($pins.Keys)
$vcRuntime = 'msvcp140.dll', 'vcruntime140.dll', 'vcruntime140_1.dll'

function Get-Sha256([string]$Path) { (Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash.ToLowerInvariant() }
function Fail([string]$Message) { throw "PACKAGE REFUSED: $Message" }
function Source([string]$Rel, [switch]$FromRepoScripts) {
    $p = Join-Path $ReleaseFolder $Rel
    if (Test-Path -LiteralPath $p -PathType Leaf) { return $p }
    if ($FromRepoScripts) { $q = Join-Path $PSScriptRoot (Split-Path -Leaf $Rel); if (Test-Path -LiteralPath $q -PathType Leaf) { return $q } }
    return $null
}

# ---- 1) checks (nothing is written yet)
foreach ($rel in $required) {
    $p = Join-Path $ReleaseFolder $rel
    if (!(Test-Path -LiteralPath $p -PathType Leaf) -or (Get-Item -LiteralPath $p).Length -eq 0) { Fail "required file missing or empty: $rel" }
}
foreach ($rel in $pins.Keys) {
    $sha = Get-Sha256 (Join-Path $ReleaseFolder $rel)
    if ($sha -ne $pins[$rel]) { Fail "$rel SHA-256 $sha is not the pinned $($pins[$rel])" }
}
$shaderDir = Join-Path $ReleaseFolder 'shader-replace'
if (!(Test-Path -LiteralPath $shaderDir -PathType Container) -or !(Get-ChildItem -LiteralPath $shaderDir -File | Select-Object -First 1)) { Fail 'shader-replace\ is missing or empty' }
$hook = Get-ChildItem -LiteralPath (Join-Path $ReleaseFolder 'scripts') -File -Include *.ps1, *.cmd -Recurse | Select-String -Pattern 'VICTORY_TEST_ENV' -List
if ($hook) { Fail "the A/B test hook VICTORY_TEST_ENV is in $($hook.Path) (test-only: remove it from the tested folder's scripts first)" }
$parts = $Version.Split('.')
$banner = "V$($parts[0]).$($parts[1])"
if (!(Select-String -LiteralPath (Join-Path $ReleaseFolder 'scripts\PLAY_AMD.ps1') -SimpleMatch $banner -List)) { Fail "scripts\PLAY_AMD.ps1 does not name $banner (old banner text?)" }
$dlss = @(Get-ChildItem -LiteralPath $ReleaseFolder -Recurse -File -ErrorAction SilentlyContinue | Where-Object { $_.FullName -match '\\dlss\\' -or $_.Name -match '^(nvngx.*|sl\..*)\.dll$' })
if ($dlss.Count -gt 0) { Fail "NVIDIA DLSS/Streamline files are never redistributed: $($dlss[0].FullName)" }
$info = if ($BuildInfo) { $BuildInfo } else { Join-Path $ReleaseFolder 'build-info.json' }
# The launcher refuses a release without it (it checks victory-amd.exe against build-info.json's sha256).
if (!(Test-Path -LiteralPath $info -PathType Leaf)) { Fail 'no build-info.json (give -BuildInfo <artifact>\build-info.json, or keep it in the folder): the launcher refuses a ZIP without it' }
if ($true) {
    $build = Get-Content -LiteralPath $info -Raw | ConvertFrom-Json
    if (-not ($build.PSObject.Properties.Name -contains 'sha256') -or $build.sha256 -ne (Get-Sha256 (Join-Path $ReleaseFolder 'victory-amd.exe'))) { Fail 'victory-amd.exe does not match build-info.json' }
    if ($build.PSObject.Properties.Name -contains 'cpuTarget' -and $build.cpuTarget) { $CpuTarget = $build.cpuTarget }
}
$checkDeps = Source 'scripts\CHECK_DEPS_AMD.ps1' -FromRepoScripts
$startCmd = Source 'scripts\START_PACKAGE.cmd' -FromRepoScripts
if (!$checkDeps -or !$startCmd) { Fail 'CHECK_DEPS_AMD.ps1 / START_PACKAGE.cmd not found (release scripts\ or this repo scripts\)' }
$playText = Get-Content -LiteralPath (Join-Path $ReleaseFolder 'scripts\PLAY_AMD.ps1') -Raw
if ($playText -notmatch 'CHECK_DEPS_AMD') { Write-Warning 'scripts\PLAY_AMD.ps1 does not call CHECK_DEPS_AMD.ps1: a missing dependency would not be fetched automatically.' }
$packaging = Join-Path $repo 'packaging'
foreach ($name in 'README.md', 'JUGAR.cmd', 'PLAY.cmd', 'PREPARAR.cmd') { if (!(Test-Path -LiteralPath (Join-Path $packaging $name))) { Fail "packaging\$name not found in $repo" } }
if (!(Test-Path -LiteralPath (Join-Path $packaging 'licenses') -PathType Container)) { Fail 'packaging\licenses not found' }
if ($IncludeMenu) {
    foreach ($rel in 'mods\BogdyMenu.asi', 'mods\ViceHook.dll') { if (!(Test-Path -LiteralPath (Join-Path $ReleaseFolder $rel))) { Fail "-IncludeMenu: $rel missing" } }
}

# ---- 2) build the package folder from the allow-list
$package = Join-Path $OutDirectory 'package'
if (Test-Path -LiteralPath $package) {
    if (!$Force) { Fail "$package exists (use -Force to make it again)" }
    Remove-Item -LiteralPath $package -Recurse -Force
}
New-Item -ItemType Directory -Force $package, (Join-Path $package 'scripts') | Out-Null
function Put([string]$Rel, [string]$From) {
    $to = Join-Path $package $Rel
    New-Item -ItemType Directory -Force (Split-Path -Parent $to) | Out-Null
    Copy-Item -LiteralPath $From -Destination $to
}
foreach ($rel in $required) { Put $rel (Join-Path $ReleaseFolder $rel) }
Put 'scripts\CHECK_DEPS_AMD.ps1' $checkDeps
Put 'scripts\START_PACKAGE.cmd' $startCmd
Put 'build-info.json' $info
foreach ($name in $vcRuntime) { $p = Join-Path $ReleaseFolder $name; if (Test-Path -LiteralPath $p) { Put $name $p } else { Write-Warning "$name not in the folder (the player needs the Visual C++ Redistributable; CHECK_DEPS_AMD.ps1 says so)" } }
Copy-Item -LiteralPath $shaderDir -Destination (Join-Path $package 'shader-replace') -Recurse
foreach ($name in 'README.md', 'JUGAR.cmd', 'PLAY.cmd', 'PREPARAR.cmd') { Put $name (Join-Path $packaging $name) }
Copy-Item -LiteralPath (Join-Path $packaging 'licenses') -Destination (Join-Path $package 'licenses') -Recurse
$sdlLicense = Join-Path $packaging 'licenses\SDL3-LICENSE.txt'
if (!(Test-Path -LiteralPath $sdlLicense)) { $alt = Join-Path $ReleaseFolder 'SDL3-LICENSE.txt'; if (Test-Path -LiteralPath $alt) { Put 'SDL3-LICENSE.txt' $alt } else { Write-Warning 'No SDL3 licence text (zlib) found: add SDL3-LICENSE.txt to packaging\licenses.' } }
if ($IncludeMenu) {
    Put 'mods\BogdyMenu.asi' (Join-Path $ReleaseFolder 'mods\BogdyMenu.asi')
    Put 'mods\ViceHook.dll' (Join-Path $ReleaseFolder 'mods\ViceHook.dll')
    $menuData = Join-Path $ReleaseFolder 'mods\BogdyMenu'
    if (Test-Path -LiteralPath $menuData -PathType Container) {
        Get-ChildItem -LiteralPath $menuData -Recurse -File | Where-Object { $_.Name -notmatch '^state\.ini$|\.log$' } | ForEach-Object {
            Put ('mods\BogdyMenu\' + $_.FullName.Substring($menuData.Length + 1)) $_.FullName
        }
    }
}

# ---- 3) ZIP + checksums
$zipName = "victory-bogdy-v$Version-windows-x64-$CpuTarget.zip"
$zip = Join-Path $OutDirectory $zipName
if (Test-Path -LiteralPath $zip) { Remove-Item -LiteralPath $zip -Force }
Add-Type -AssemblyName System.IO.Compression.FileSystem
[IO.Compression.ZipFile]::CreateFromDirectory($package, $zip, [IO.Compression.CompressionLevel]::Optimal, $false)
$zipSha = Get-Sha256 $zip
$exeSha = Get-Sha256 (Join-Path $package 'victory-amd.exe')
"$zipSha  $zipName`n$exeSha  victory-amd.exe" | Set-Content -LiteralPath (Join-Path $OutDirectory 'SHA256SUMS.txt') -Encoding ascii

# ---- 4) clean-folder check: unzip somewhere new and verify every required file again
$clean = Join-Path ([IO.Path]::GetTempPath()) ("victory-zipcheck-" + [guid]::NewGuid().ToString('N'))
try {
    [IO.Compression.ZipFile]::ExtractToDirectory($zip, $clean)
    $must = @($required) + 'scripts\CHECK_DEPS_AMD.ps1', 'scripts\START_PACKAGE.cmd', 'JUGAR.cmd', 'PLAY.cmd', 'PREPARAR.cmd', 'README.md'
    foreach ($rel in $must) { if (!(Test-Path -LiteralPath (Join-Path $clean $rel) -PathType Leaf)) { Fail "after unzip, $rel is missing" } }
    foreach ($rel in $pins.Keys) { if ((Get-Sha256 (Join-Path $clean $rel)) -ne $pins[$rel]) { Fail "after unzip, $rel hash differs" } }
    if (Get-ChildItem -LiteralPath $clean -Recurse -File | Select-String -Pattern 'VICTORY_TEST_ENV' -List -ErrorAction SilentlyContinue | Where-Object { $_.Path -match '\.(ps1|cmd)$' }) { Fail 'after unzip, the test hook is present' }
    if (!(Get-ChildItem -LiteralPath (Join-Path $clean 'shader-replace') -File | Select-Object -First 1)) { Fail 'after unzip, shader-replace is empty' }
    $names = Get-ChildItem -LiteralPath $clean -Recurse -File | ForEach-Object { $_.FullName.Substring($clean.Length + 1) }
    Write-Output ("ZIP_ENTRIES=" + @($names).Count)
} finally { Remove-Item -LiteralPath $clean -Recurse -Force -ErrorAction SilentlyContinue }
Write-Output "PACKAGE=$package"
Write-Output "ZIP=$zip"
Write-Output "SHA256=$zipSha"
Write-Output 'CLEAN_UNZIP_CHECK=ok'
