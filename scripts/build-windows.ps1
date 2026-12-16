$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
Set-Location "$PSScriptRoot/.."
cargo build --workspace --release --locked
New-Item -ItemType Directory -Force dist | Out-Null
Copy-Item target/release/MinecraftRustLauncher.exe dist
$hash = (Get-FileHash dist/MinecraftRustLauncher.exe).Hash.ToLowerInvariant()
Set-Content dist/MinecraftRustLauncher.sha256 $hash -Encoding ascii
Compress-Archive -Path dist/MinecraftRustLauncher.* -DestinationPath dist/MinecraftRustPortable.zip -Force
