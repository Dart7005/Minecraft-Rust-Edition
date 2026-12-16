$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
Set-Location "$PSScriptRoot/.."
cargo build --workspace --release --locked
New-Item -ItemType Directory -Force dist | Out-Null
Copy-Item target/release/MinecraftRustLauncher.exe dist
$hash = (Get-FileHash dist/MinecraftRustLauncher.exe).Hash.ToLowerInvariant()
Set-Content dist/MinecraftRustLauncher.sha256 $hash -Encoding ascii
New-Item -ItemType Directory -Force dist/engine | Out-Null
Copy-Item target/release/MinecraftRust.exe dist/engine
$client = (Get-FileHash dist/engine/MinecraftRust.exe).Hash.ToLowerInvariant()
Set-Content dist/engine/MinecraftRust.sha256 $client -Encoding ascii
Compress-Archive -Path dist/MinecraftRustLauncher.exe,dist/MinecraftRustLauncher.sha256,dist/engine -DestinationPath dist/MinecraftRustPortable.zip -Force
