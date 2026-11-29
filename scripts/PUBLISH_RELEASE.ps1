[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$BuildDirectory,
    [Parameter(Mandatory)][ValidatePattern('^v[0-9]+\.[0-9]+\.[0-9]+-[A-Za-z0-9.-]+$')][string]$Tag,
    [Parameter(Mandatory)][string]$NotesFile,
    [string]$GitHubCli = 'gh'
)
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent
$info = Get-Content -LiteralPath (Join-Path $BuildDirectory 'build-info.json') -Raw | ConvertFrom-Json
$exe = Join-Path $BuildDirectory 'victory-amd.exe'
$head = (& git -C $root rev-parse HEAD | Out-String).Trim()
if ($info.sourceDirty -or $info.sourceCommit -ne $head) { throw 'Build must match the clean current source commit.' }
& (Join-Path $PSScriptRoot 'VALIDATE_SOURCE.ps1')
if ((Get-FileHash -LiteralPath $exe -Algorithm SHA256).Hash.ToLowerInvariant() -ne $info.sha256) {
    throw 'Executable checksum differs from its build manifest.'
}
if (!(Test-Path -LiteralPath $NotesFile -PathType Leaf)) { throw 'Reviewed release notes are required.' }
$notesPath = (Resolve-Path -LiteralPath $NotesFile).ProviderPath
$notesRoot = [IO.Path]::GetFullPath((Join-Path $root 'docs/releases')) + [IO.Path]::DirectorySeparatorChar
if (!$notesPath.StartsWith($notesRoot,[StringComparison]::OrdinalIgnoreCase)) { throw 'Release notes must be reviewed source under docs/releases.' }
$runs = & $GitHubCli run list --repo ByBogdy/victory-bogdy --commit $head --workflow validate.yml --limit 1 --json conclusion,status
if ($LASTEXITCODE -ne 0) { throw 'Cannot verify independent CI.' }
$runs = @($runs | ConvertFrom-Json)
if (!$runs.Count -or $runs[0].status -ne 'completed' -or $runs[0].conclusion -ne 'success') {
    throw 'Independent CI must pass for this exact source commit before a release is published.'
}
$manifest = Join-Path $BuildDirectory 'build-info.json'
$package = Join-Path $BuildDirectory 'package'
if (Test-Path -LiteralPath $package) { throw 'Package directory already exists; inspect before replacing.' }
New-Item -ItemType Directory -Path (Join-Path $package 'scripts') -Force | Out-Null
foreach ($path in @($exe,$manifest,(Join-Path $root 'LICENSE'),(Join-Path $root 'PLAY_AMD.cmd'),(Join-Path $root 'PLAY_AMD_FSR.cmd'),(Join-Path $root 'PLAY_AMD_1440P.cmd'),(Join-Path $root 'PREPARE_AMD.cmd'))) {
    Copy-Item -LiteralPath $path -Destination $package
}
Copy-Item -LiteralPath (Join-Path $root 'scripts/PLAY_AMD.ps1') -Destination (Join-Path $package 'scripts')
Copy-Item -LiteralPath (Join-Path $root 'scripts/PREPARE_AMD.ps1') -Destination (Join-Path $package 'scripts')
Copy-Item -LiteralPath (Join-Path $root 'scripts/INSTALL_AMD_FSR.ps1') -Destination (Join-Path $package 'scripts')
Copy-Item -LiteralPath (Join-Path $root 'docs/THIRD_PARTY_NOTICES.md') -Destination (Join-Path $package 'THIRD_PARTY_NOTICES.md')
Copy-Item -LiteralPath $notesPath -Destination (Join-Path $package 'README.md')
$archive = Join-Path $BuildDirectory ("victory-bogdy-" + $Tag + '-windows-x64-' + $info.cpuTarget + '.zip')
Compress-Archive -LiteralPath (Get-ChildItem -LiteralPath $package | ForEach-Object FullName) -DestinationPath $archive
& $GitHubCli release create $Tag $archive $exe $manifest (Join-Path $root 'LICENSE') (Join-Path $root 'docs/THIRD_PARTY_NOTICES.md') --repo ByBogdy/victory-bogdy --target $head --prerelease --title ("VIctory Bogdy " + $Tag + ' — experimental runtime') --notes-file $NotesFile
if ($LASTEXITCODE -ne 0) { throw 'Release upload failed; local source and build are retained.' }
