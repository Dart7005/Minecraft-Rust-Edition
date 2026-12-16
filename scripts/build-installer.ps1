$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
Set-Location "$PSScriptRoot/.."
$iscc = 'C:\Program Files (x86)\Inno Setup 6\ISCC.exe'
if (!(Test-Path $iscc)) {
    choco install innosetup -y --no-progress
}
& $iscc installer/setup.iss
Copy-Item CHANGELOG.md dist
$entries = Get-ChildItem dist -File | Where-Object Name -Match '\.(exe|zip|sha256|md)$' | ForEach-Object {
    [ordered]@{ name = $_.Name; sha256 = (Get-FileHash $_.FullName).Hash; size = $_.Length }
}
@{ version = '0.1.0-alpha'; signed = $false; arch = 'x64'; files = $entries; commit = $env:GITHUB_SHA } | ConvertTo-Json -Depth 4 | Set-Content dist/release-manifest.json
Get-ChildItem dist -File | Where-Object Name -ne 'SHA256SUMS.txt' | ForEach-Object {
    "$((Get-FileHash $_.FullName).Hash)  $($_.Name)"
} | Set-Content dist/SHA256SUMS.txt
