$ErrorActionPreference = 'Stop'
Set-Location "$PSScriptRoot/.."
function Invoke-CheckedProgram($file, $arguments) {
    $proc = Start-Process -FilePath $file -ArgumentList $arguments -PassThru
    if (!$proc.WaitForExit(90000)) { throw "$file timed out" }
    if ($proc.ExitCode -ne 0) { throw "$file failed: $($proc.ExitCode)" }
}
$root = Join-Path ([IO.Path]::GetTempPath()) "Тест установки $([guid]::NewGuid())"
$install = Join-Path $root 'Программа'
Expand-Archive dist/MinecraftRustPortable.zip "$root/portable"
Invoke-CheckedProgram "$root/portable/MinecraftRustLauncher.exe" '--self-test'
foreach ($lang in 'english','russian') {
    Invoke-CheckedProgram "$PWD/dist/MinecraftRustSetup.exe" "/VERYSILENT /SUPPRESSMSGBOXES /NORESTART /LANG=$lang /DIR=""$install"""
    $exe = "$install/MinecraftRustLauncher.exe"
    if ((Get-FileHash $exe).Hash -ne (Get-FileHash dist/MinecraftRustLauncher.exe).Hash) { throw 'Installed file mismatch' }
    Invoke-CheckedProgram $exe '--self-test'
}
Invoke-CheckedProgram "$install/unins000.exe" '/VERYSILENT /SUPPRESSMSGBOXES /NORESTART'
if (Test-Path $exe) { throw 'Uninstall failed' }
