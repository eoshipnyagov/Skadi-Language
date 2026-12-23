# Установка Skadi CLI

Версия исходников доступна через `skadi --version`. Skadi пока не готов к
production-использованию.

**Основная команда новой сборки — `skadi`:**

- `skadi check`, `skadi build`, `skadi run` — обычный CLI.
- `skadi tui` — основной интерактивный интерфейс.
- `skadi-cli` — совместимый вход для старых скриптов.

Это относится к опубликованной preview-сборке и к сборке из текущих исходников.
Rust и Cargo нужны только для сборки из исходников.

!!! note "Перед первой сборкой"
    Skadi генерирует C-код, поэтому для `build` и `run` нужен внешний C-компилятор.
    Установщик намеренно не изменяет системный toolchain. Команда
    `skadi doctor` покажет, что найдено и чего не хватает.

## Новая сборка из исходников

В корне исходного репозитория, с установленными Rust и Cargo:

```text
cargo build --release -p skadi-cli --bins
cargo run -p skadi-cli --bin skadi -- --version
```

В `target/release/` появятся `skadi` и совместимый `skadi-cli` (на Windows —
с расширением `.exe`). Добавьте эту папку в PATH или запускайте бинарник по пути.
Имя Rust-пакета `skadi-cli` не меняет основную пользовательскую команду `skadi`.

Ниже приведены способы установить опубликованную preview-сборку.

## Windows

Рекомендуемый способ — скачать и запустить
`SkadiSetup-v<version>-x64.exe` со страницы релиза. Установщик кладёт `skadi.exe`
и совместимый `skadi-cli.exe` в `%LOCALAPPDATA%\Programs\Skadi\bin`, добавляет
эту директорию в пользовательский `PATH` и регистрирует деинсталлятор.
При обновлении со старой установки 1.2 setup удаляет устаревшую запись
`%LOCALAPPDATA%\Skadi\bin` из пользовательского `PATH`. Если старый путь
записан в системном `PATH`, удалите его вручную.

Windows-zip — это portable-дистрибутив: в нём нет установщика. Для установки из
скриптов скачайте `install.bat` и `install.ps1` в один каталог и запустите:

```bat
install.bat
```

`.bat` запускает PowerShell с `-ExecutionPolicy Bypass` только для этого
процесса. Прямой запуск PowerShell тоже поддерживается:

```powershell
$installer = Join-Path $env:TEMP "skadi-install.ps1"
Invoke-WebRequest `
  https://raw.githubusercontent.com/eoshipnyagov/Skadi-Language/master/install/install.ps1 `
  -OutFile $installer
& $installer
```

По умолчанию бинарник устанавливается в:

```text
%LOCALAPPDATA%\Programs\Skadi\bin\skadi.exe
```

Установщик добавляет эту директорию в пользовательский `PATH`, не меняя
системный `PATH`. Перезапустите терминал и проверьте окружение:

```powershell
skadi --version
skadi doctor
```

Для `build` и `run` подойдёт один из вариантов:

- MSVC Build Tools с `cl`;
- MSYS2/MinGW-w64 с `gcc`.

## Linux

```bash
curl -fsSL \
  https://raw.githubusercontent.com/eoshipnyagov/Skadi-Language/master/install/install.sh \
  | sh
```

По умолчанию устанавливается статически собранный musl-бинарник:

```text
~/.local/bin/skadi
```

Поддерживаемые архитектуры: `x86_64` и `aarch64`. Для системной установки:

```bash
sh install.sh --version <version> --system
```

Установщик использует `sudo` только при явном `--system`. Для пользовательской
установки права администратора не нужны.

Установите C toolchain средствами своего дистрибутива:

```bash
# Debian / Ubuntu
sudo apt install build-essential

# Fedora
sudo dnf group install "Development Tools"

# Arch Linux
sudo pacman -S base-devel

# Alpine
sudo apk add build-base
```

## macOS

Команда установки такая же, как в Linux:

```bash
curl -fsSL \
  https://raw.githubusercontent.com/eoshipnyagov/Skadi-Language/master/install/install.sh \
  | sh
```

Доступны отдельные архивы для Intel (`x86_64`) и Apple Silicon (`aarch64`).
Для C toolchain установите Command Line Tools:

```bash
xcode-select --install
```

RC-бинарники пока не подписаны Apple Developer ID и не notarized. Установщик
не отключает Gatekeeper и не удаляет quarantine-атрибуты. Если корпоративная
политика запрещает неподписанные CLI-инструменты, соберите `skadi` из
исходников или дождитесь подписанного релиза.

## После установки

Пройдите [первый запуск](getting-started.md): создайте файл, проверьте вывод
и создайте проект. Для ежедневной работы есть [памятка команд](cli-quick-start.md).

## Редактор VS Code

Для подсветки синтаксиса доступно расширение `skadi-syntax` (текущая версия
`0.3.18`). Оно даёт подсветку и сниппеты, но не диагностику, навигацию и
автодополнение — LSP-интеграция пока не реализована.

VSIX не хранится в git (`*.vsix` в `.gitignore`), поэтому пакет собирают локально
из исходников:

```powershell
cd tools/vscode-skadi-syntax
npx @vscode/vsce package --allow-missing-repository
code --install-extension skadi-syntax-0.3.18.vsix
```

Либо откройте `tools/vscode-skadi-syntax` в VS Code и запустите через `F5`
(extension dev host). Диагностика, переходы и автодополнение планируются через
LSP и в текущую установку не входят.

## Явная версия и обновление

Повторный запуск установщика с новой `--version` атомарно заменяет управляемый
бинарник и обновляет манифест. Пользовательские проекты и `Skadi.toml` не
затрагиваются.

Без `--version` установщик запрашивает последний опубликованный GitHub Release,
а если стабильных релизов ещё нет — самый свежий опубликованный prerelease.

## Офлайн-установка

Скачайте подходящий архив и `SHA256SUMS` со страницы GitHub Releases, затем
передайте их установщику.

Windows:

```powershell
.\install.ps1 `
  -Version <version> `
  -ArchivePath .\skadi-v<version>-x86_64-pc-windows-msvc.zip `
  -ChecksumPath .\SHA256SUMS
```

Linux/macOS:

```bash
sh install.sh \
  --version <version> \
  --archive ./skadi-v<version>-x86_64-unknown-linux-musl.tar.gz \
  --checksum-file ./SHA256SUMS
```

Имя локального архива должно соответствовать версии и текущей платформе.

## Удаление

Windows:

Если использовался `SkadiSetup-v<version>-x64.exe`, удалите Skadi через «Параметры →
Приложения» (или запустите `unins000.exe` в каталоге установки). Скриптовый
вариант удаления:

```bat
uninstall.bat
```

Прямой запуск PowerShell:

```powershell
$uninstaller = Join-Path $env:TEMP "skadi-uninstall.ps1"
Invoke-WebRequest `
  https://raw.githubusercontent.com/eoshipnyagov/Skadi-Language/master/install/uninstall.ps1 `
  -OutFile $uninstaller
& $uninstaller
```

Linux/macOS:

```bash
curl -fsSL \
  https://raw.githubusercontent.com/eoshipnyagov/Skadi-Language/master/install/uninstall.sh \
  | sh
```

Удаление удаляет бинарники, созданные установщиком, и запись в пользовательском
`PATH`. Проекты, исходные файлы и пользовательская конфигурация сохраняются.
