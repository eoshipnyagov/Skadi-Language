# Установка Skadi CLI

Версия исходников: `v1.2.0-rc.4`. Skadi пока не готов к production-использованию.

**Основная команда новой сборки — `skadi`:**

- `skadi check`, `skadi build`, `skadi run` — обычный CLI.
- `skadi tui` — основной интерактивный интерфейс.
- `skadi-cli` — совместимый вход для старых скриптов.

Это относится к новой сборке из текущих исходников. Опубликованный релиз ещё
не обновлён; его команды и состав архива могут отличаться от этого руководства.

Для нового интерфейса используйте сборку из исходников ниже. Установщики для
Windows, Linux и macOS скачивают опубликованный архив; наличие новой команды
в нём пока не гарантируется. Rust и Cargo нужны для сборки из исходников.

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

Ниже приведены способы получить опубликованный RC. Он ещё не обновлён под
новую сборку; проверяйте фактические имена бинарников в установленном архиве.

## Windows

Откройте PowerShell:

```powershell
$installer = Join-Path $env:TEMP "skadi-install.ps1"
Invoke-WebRequest `
  https://raw.githubusercontent.com/eoshipnyagov/Skadi-Language/v1.2.0-rc.4/install/install.ps1 `
  -OutFile $installer
& $installer -Version 1.2.0-rc.4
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
  https://raw.githubusercontent.com/eoshipnyagov/Skadi-Language/v1.2.0-rc.4/install/install.sh \
  | sh -s -- --version 1.2.0-rc.4
```

По умолчанию устанавливается статически собранный musl-бинарник:

```text
~/.local/bin/skadi
```

Поддерживаемые архитектуры: `x86_64` и `aarch64`. Для системной установки:

```bash
sh install.sh --version 1.2.0-rc.4 --system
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
  https://raw.githubusercontent.com/eoshipnyagov/Skadi-Language/v1.2.0-rc.4/install/install.sh \
  | sh -s -- --version 1.2.0-rc.4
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

Без `--version` установщик запрашивает последний опубликованный GitHub Release.
Для prerelease/RC всегда указывайте версию явно.

## Офлайн-установка

Скачайте подходящий архив и `SHA256SUMS` со страницы GitHub Releases, затем
передайте их установщику.

Windows:

```powershell
.\install.ps1 `
  -Version 1.2.0-rc.4 `
  -ArchivePath .\skadi-v1.2.0-rc.4-x86_64-pc-windows-msvc.zip `
  -ChecksumPath .\SHA256SUMS
```

Linux/macOS:

```bash
sh install.sh \
  --version 1.2.0-rc.4 \
  --archive ./skadi-v1.2.0-rc.4-x86_64-unknown-linux-musl.tar.gz \
  --checksum-file ./SHA256SUMS
```

Имя локального архива должно соответствовать версии и текущей платформе.

## Удаление

Windows:

```powershell
$uninstaller = Join-Path $env:TEMP "skadi-uninstall.ps1"
Invoke-WebRequest `
  https://raw.githubusercontent.com/eoshipnyagov/Skadi-Language/v1.2.0-rc.4/install/uninstall.ps1 `
  -OutFile $uninstaller
& $uninstaller
```

Linux/macOS:

```bash
curl -fsSL \
  https://raw.githubusercontent.com/eoshipnyagov/Skadi-Language/v1.2.0-rc.4/install/uninstall.sh \
  | sh
```

Удаление опирается на манифест и удаляет только бинарник и PATH-блок, созданные
установщиком. Проекты, исходные файлы и пользовательская конфигурация
сохраняются.
