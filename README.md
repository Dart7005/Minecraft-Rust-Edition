# Minecraft Rust Launcher · 0.2.0-alpha

Независимый нативный лаунчер Windows 10/11 x64. Не связан с Mojang или Microsoft. Включён экспериментальный клиент Terraces. Сервер и оригинальные ресурсы отсутствуют.

Запустите MinecraftRustLauncher.exe и нажмите «Запустить клиент». Для отдельного запуска используйте engine/MinecraftRust.exe или `cargo run -p client`. Щёлкните в окне для захвата мыши. WASD — движение, пробел — прыжок. Esc освобождает курсор, повторное нажатие закрывает окно. В заголовке показаны FPS, среднее время кадра, TPS, время генерации и построения девяти секций и графический адаптер.

## Установка

Откройте успешный запуск [Windows x64](https://github.com/Dart7005/Minecraft-Rust-Edition/actions/workflows/windows-build.yml), скачайте MinecraftRust-Windows-x64 и распакуйте архив. Сопоставьте результат `Get-FileHash .\MinecraftRustSetup.exe` со строкой в SHA256SUMS.txt. Контрольная сумма выявляет повреждение, но не подтверждает издателя. Сборка не подписана.

Запустите MinecraftRustSetup.exe и выберите язык и каталог. По умолчанию используется %LOCALAPPDATA%\Programs\MinecraftRust. Для запуска без установки распакуйте MinecraftRustPortable.zip целиком, сохранив файл .sha256 рядом с лаунчером. Обоим вариантам нужен доступный графический адаптер wgpu для интерфейса.

В разделе «Профили» выберите или создайте профиль. В разделе «Производительность» задайте число потоков, сохраните настройки и запустите тест. Результат и сведения о графических адаптерах доступны в диагностике. Данные в %APPDATA%\MinecraftRust остаются после удаления программы через параметры Windows.

## Сборка

На Windows x64 установите Rust stable MSVC, Visual Studio Build Tools с C++ и Windows SDK, PowerShell 7 и Inno Setup 6 с русским языковым файлом. Из корня репозитория в pwsh выполните

```powershell
cargo fmt --all -- --check
cargo check --workspace
cargo clippy --workspace --all-targets
cargo test --workspace
./scripts/build-windows.ps1
./scripts/build-installer.ps1
```

Результат находится в dist. Скрипт verify-release.ps1 устанавливает и удаляет программу, запускайте его только на чистом одноразовом runner без предыдущих установок. Для разработки используйте `cargo run -p launcher`.

Страница «Ресурсы» читает локальный индекс 1.20.1 в стандартной установке и сохраняет ссылки в assets/catalog-1.20.1.json. Сверяются имя и размер, содержимое объектов не проверяется. Архив клиента не распаковывается. В каталоге есть локальные пути, не публикуйте его.
