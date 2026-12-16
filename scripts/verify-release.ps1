$ErrorActionPreference = 'Stop'
Set-Location "$PSScriptRoot/.."
if ($env:RUNNER_ENVIRONMENT -ne 'github-hosted') {
    throw 'Use an isolated GitHub-hosted Windows runner for install tests.'
}
function Invoke-CheckedProgram($file, $arguments) {
    $proc = Start-Process -FilePath $file -ArgumentList $arguments -PassThru
    if (!$proc.WaitForExit(90000)) { throw "$file timed out" }
    if ($proc.ExitCode -ne 0) { throw "$file failed: $($proc.ExitCode)" }
}
$root = Join-Path ([IO.Path]::GetTempPath()) "Тест установки $([guid]::NewGuid())"
$install = Join-Path $root 'Программа'
Expand-Archive dist/MinecraftRustPortable.zip "$root/portable"
Invoke-CheckedProgram "$root/portable/MinecraftRustLauncher.exe" '--self-test'
$userData = Join-Path $env:APPDATA 'MinecraftRust/saves'
New-Item -ItemType Directory -Force $userData | Out-Null
$marker = Join-Path $userData 'retention-test.txt'
Set-Content $marker 'keep'
foreach ($lang in 'english','russian') {
    Invoke-CheckedProgram "$PWD/dist/MinecraftRustSetup.exe" "/VERYSILENT /SUPPRESSMSGBOXES /NORESTART /LANG=$lang /DIR=""$install"""
    $exe = "$install/MinecraftRustLauncher.exe"
    if ((Get-FileHash $exe).Hash -ne (Get-FileHash dist/MinecraftRustLauncher.exe).Hash) { throw 'Installed file mismatch' }
    Invoke-CheckedProgram $exe '--self-test'
}
Invoke-CheckedProgram "$install/unins000.exe" '/VERYSILENT /SUPPRESSMSGBOXES /NORESTART'
if (Test-Path $exe) { throw 'Uninstall failed' }
if ((Get-Content $marker) -ne 'keep') { throw 'User data lost' }
