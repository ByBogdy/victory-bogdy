[CmdletBinding()]
param(
    [ValidateSet('generic','znver2')][string]$CpuTarget = 'znver2',
    [switch]$Diagnostic
)
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent
$runtime = Join-Path $root 'runtime'
foreach ($tool in @('cargo','rustc','git')) {
    if (!(Get-Command $tool -ErrorAction SilentlyContinue)) { throw "Required tool unavailable: $tool" }
}
if (!(Test-Path -LiteralPath (Join-Path $runtime 'Cargo.lock'))) { throw 'Runtime source or lockfile is missing.' }
if ($Diagnostic) {
    Write-Output "Ready: Windows x64 source build, CPU target $CpuTarget. No game data is needed for compilation."
    return
}
$commit = (& git -C $root rev-parse HEAD | Out-String).Trim()
if ($LASTEXITCODE -ne 0) { throw 'Cannot identify source commit.' }
$dirty = ![string]::IsNullOrWhiteSpace((& git -C $root status --porcelain | Out-String))
$stamp = Get-Date -Format 'yyyyMMdd-HHmmss'
$out = Join-Path $root ("build/artifacts/" + $commit.Substring(0,7) + '-' + $stamp)
New-Item -ItemType Directory -Path $out | Out-Null
$previousTarget = $env:CARGO_TARGET_DIR
$previousFlags = $env:CARGO_ENCODED_RUSTFLAGS
$previousRustFlags = $env:RUSTFLAGS
$target = Join-Path $root ("build/cargo-" + $CpuTarget)
$cargoHome = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { Join-Path ([Environment]::GetFolderPath('UserProfile')) '.cargo' }
$rustHome = if ($env:RUSTUP_HOME) { $env:RUSTUP_HOME } else { Join-Path ([Environment]::GetFolderPath('UserProfile')) '.rustup' }
$flags = @('-C',("target-cpu=" + $CpuTarget),
    '-C','link-arg=/PDBALTPATH:VIctoryBogdy.pdb',
    ("--remap-path-prefix=" + $root + '=/source/victory-bogdy'),
    ("--remap-path-prefix=" + $cargoHome + '=/cargo'),
    ("--remap-path-prefix=" + $rustHome + '=/rustup'))
Push-Location $runtime
try {
    $env:CARGO_TARGET_DIR = $target
    $env:CARGO_ENCODED_RUSTFLAGS = $flags -join [char]0x1f
    $env:RUSTFLAGS = $null
    & cargo build --release --locked --package victory --bin victory-amd 2>&1 | Tee-Object -FilePath (Join-Path $out 'build.log')
    if ($LASTEXITCODE -ne 0) { throw 'Application build failed; see the local build log.' }
    $exe = Join-Path $out 'victory-amd.exe'
    Copy-Item -LiteralPath (Join-Path $target 'release/victory-amd.exe') -Destination $exe
    $binaryBytes = [IO.File]::ReadAllBytes($exe)
    $ascii = [Text.Encoding]::ASCII.GetString($binaryBytes)
    $unicode = [Text.Encoding]::Unicode.GetString($binaryBytes)
    foreach ($privatePath in @($root,$cargoHome,$rustHome,[Environment]::GetFolderPath('UserProfile'))) {
        foreach ($form in @($privatePath,$privatePath.Replace('\','/'))) {
            if ($ascii.Contains($form) -or $unicode.Contains($form)) { throw 'Private build path remains embedded; binary will not be published.' }
        }
    }
    $sha = (Get-FileHash -LiteralPath $exe -Algorithm SHA256).Hash.ToLowerInvariant()
    $info = [ordered]@{
        project='VIctory Bogdy';sourceCommit=$commit;sourceDirty=$dirty
        builtAt=(Get-Date).ToUniversalTime().ToString('o');cpuTarget=$CpuTarget
        target='x86_64-pc-windows-msvc';rustc=((& rustc --version | Out-String).Trim())
        executable='victory-amd.exe';sha256=$sha;sourcePathsRemapped=$true
        gameplayVerified=$false;fsrVerified=$false;frameGenerationVerified=$false
        entitlementProvider='Unavailable; no active ownership assertion'
        bcpackTables='External, not embedded or redistributed'
    }
    $info | ConvertTo-Json -Depth 5 | Set-Content -LiteralPath (Join-Path $out 'build-info.json') -Encoding utf8
    Write-Output "APPLICATION_BUILD=$out"
} finally {
    $env:CARGO_TARGET_DIR = $previousTarget
    $env:CARGO_ENCODED_RUSTFLAGS = $previousFlags
    $env:RUSTFLAGS = $previousRustFlags
    Pop-Location
}
