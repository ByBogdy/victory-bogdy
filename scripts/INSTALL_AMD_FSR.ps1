[CmdletBinding()]
param([string]$Destination)
Set-StrictMode -Version Latest
$ErrorActionPreference='Stop'
$ProgressPreference='SilentlyContinue'
if(!$Destination){$Destination=Join-Path ([Environment]::GetFolderPath('LocalApplicationData')) 'VIctoryBogdy/providers/fidelityfx-v2.4.0'}
$Destination=[IO.Path]::GetFullPath($Destination)
$commit='7539ae8b6568ad29ed78a753404351daf3b5cca7'
$base="https://raw.githubusercontent.com/GPUOpen-LibrariesAndSDKs/FidelityFX-SDK/$commit/Kits/FidelityFX"
# Official v2.4.0 assets, not a mod or a redistributed game dependency.
$files=@(
    @{Name='amd_fidelityfx_loader_dx12.dll';Hash='E2191D3C0828BE45EB8AFFD4E3EC0378F2293ADC345B772A7170EDCF3B021ECB'},
    @{Name='amd_fidelityfx_framegeneration_dx12.dll';Hash='E6843252F58B0341A0D80F6A20BC0D840643EE95BC48C22CAC08745344577BB6'},
    @{Name='amd_fidelityfx_upscaler_dx12.dll';GitBlob='6d01d9f52c412fc336350f04e948eb1bee196a38'}
)
New-Item -ItemType Directory -Path $Destination -Force | Out-Null
$inventory=@(foreach($entry in $files){
    $path=Join-Path $Destination $entry.Name
    $part=$path+'.download'
    if(!(Test-Path -LiteralPath $path)){
        & curl.exe --fail --location --silent --show-error --output $part "$base/signedbin/$($entry.Name)"
        if($LASTEXITCODE -ne 0){throw 'Official AMD SDK download failed; no library was loaded.'}
    }else{$part=$path}
    $bytes=[IO.File]::ReadAllBytes($part)
    $hash=(Get-FileHash -LiteralPath $part -Algorithm SHA256).Hash
    if($entry.ContainsKey('Hash') -and $hash -ne $entry.Hash){throw 'AMD SDK SHA-256 mismatch; no library was loaded.'}
    if($entry.ContainsKey('GitBlob')){
        $header=[Text.Encoding]::ASCII.GetBytes('blob '+$bytes.Length+[char]0)
        $sha=[Security.Cryptography.SHA1]::Create()
        try{
            $null=$sha.TransformBlock($header,0,$header.Length,$null,0)
            $null=$sha.TransformFinalBlock($bytes,0,$bytes.Length)
            $blob=[Convert]::ToHexString($sha.Hash).ToLowerInvariant()
        }finally{$sha.Dispose()}
        if($blob -ne $entry.GitBlob){throw 'AMD upscaler differs from the pinned official Git blob; no library was loaded.'}
    }
    $signature=Get-AuthenticodeSignature -LiteralPath $part
    if($signature.Status -ne 'Valid' -or $signature.SignerCertificate.Subject -notmatch 'Advanced Micro Devices'){throw 'SDK library does not have a valid AMD signature.'}
    if($part -ne $path){Move-Item -LiteralPath $part -Destination $path}
    [ordered]@{file=$entry.Name;sha256=$hash.ToLowerInvariant();amdSignatureValid=$true}
})
$license=Join-Path $Destination 'AMD-FidelityFX-license.md'
Invoke-WebRequest -Uri "$base/docs/license.md" -OutFile $license
[ordered]@{provider='AMD FidelityFX SDK';version='v2.4.0';officialCommit=$commit;files=$inventory;license='AMD-FidelityFX-license.md'} | ConvertTo-Json -Depth 6 | Set-Content -LiteralPath (Join-Path $Destination 'provider-info.json') -Encoding utf8
Write-Output ('AMD_SDK_READY='+$Destination)
Write-Output 'Three official DLL identities and AMD signatures verified. No global settings changed; no gameplay or frame generation tested.'
