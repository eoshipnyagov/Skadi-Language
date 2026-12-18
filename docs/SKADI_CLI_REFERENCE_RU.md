# Справочник Skadi CLI и TUI

Текущая сборка использует Unicode backend по умолчанию, включая desktop debug
и ESP-IDF codegen. [Статус backend](SKADI_UNICODE_ROLLOUT_RU.md) описывает
платформенные ограничения; автоматического fallback к byte-Text нет.

**Основная команда новой сборки — `skadi`:**

- `skadi check`, `skadi build`, `skadi run` — обычный CLI.
- `skadi tui` — основной интерактивный интерфейс.
- `skadi-cli` — совместимый вход для старых скриптов.

Это относится к новой сборке из текущих исходников. Опубликованный релиз ещё
не обновлён; его команды и состав архива могут отличаться от этого руководства.

## Самое важное

Новый проект:

```powershell
skadi new hello_skadi
cd hello_skadi
skadi check
skadi run
```

Одиночный файл без manifest:

```powershell
skadi quick-run hello.skd
skadi quick-run hello.skd -- first second
```

Обычный цикл:

```powershell
skadi check
skadi format
skadi build
skadi run
```

Проверка среды и интерактивный режим:

```powershell
skadi doctor
skadi tui
```

## Команды

| Команда | Назначение | Нужен C compiler |
|---|---|---:|
| `new <name>` | Создать папку проекта, manifest и entry | Нет |
| `init` | Инициализировать проект в текущей папке | Нет |
| `check` | Imports, lexer, parser, semantic и warnings | Нет |
| `analyze [--json]` | Объяснить blocking и lifecycle behavior | Нет |
| `format [--check] [path ...]` | Форматировать или проверить `.skd` | Нет |
| `build [--target name] [--cc compiler]` | Собрать native binary | Да |
| `run [--target name] [--cc compiler] [-- <args ...>]` | Собрать и запустить | Да |
| `debug [-b file.skd:line] [-- <args ...>]` | Отладочная сборка, breakpoints и step | Да |
| `quick-run <file.skd> [--cc compiler] [-- <args ...>]` | Собрать и запустить один файл без manifest | Да |
| `embedded <command>` | Подготовить, собрать, прошить или наблюдать ESP-IDF project | ESP-IDF |
| `doctor` | Проверить host/cross toolchains | Нет |
| `target list` | Показать target profiles | Нет |
| `tui` | Открыть full-screen project workflow | Зависит от action |
| `--version` | Показать точную версию | Нет |
| `--help` | Краткая встроенная справка | Нет |

`--help` у подкоманд (`new`, `check`, `build`, `format`, `doctor`, `target`,
`embedded`) печатает общую справку и не выполняет действие команды: например,
`skadi new --help` не создаёт проект. Интерактивный `skadi tui --help` выводит
собственную справку TUI, а не общий fallback.

## Проект и manifest

```text
project/
  Skadi.toml
  src/
    main.skd
  build/
```

```toml
[package]
name = "project"
version = "0.1.0"
edition = "v1"

[build]
entry = "src/main.skd"

[numeric]
int = "target"

[dependencies]
physics = "../physics"

[native]
sources = []
libraries = []
library_paths = []
```

Поддерживаются `name`, `version`, `edition`, `entry`, `[numeric] int`, локальные
пути `[dependencies]` и массивы `[native]`. Config editor внутри TUI редактирует
основные project/numeric поля и сохраняет dependencies/native-настройки без
изменений; отдельный визуальный редактор зависимостей пока не реализован.

Dependency path задаётся относительно текущего manifest и должен вести в
директорию с собственным `Skadi.toml`. После объявления доступен import вида
`import "physics/src/vector.skd"`; Git/registry dependencies и lock-файл пока
отсутствуют.

`[native]` подключает ограниченный [C ABI](c-abi.md): `sources` содержит
относительные `.c`-файлы, `libraries` — имена библиотек, `library_paths` —
относительные каталоги поиска. Произвольные compiler flags не принимаются.

Для desktop-сборок `optimization = 2` в секции `[native]` передаёт
`-O2` в GCC и Clang или `/O2` в MSVC. Флаг применяется к сгенерированному
C и подключённым C-файлам. Значение `0` или отсутствие поля оставляет
настройки компилятора по умолчанию. `skadi debug` собирает без этого флага.
Для `esp32-idf` уровень оптимизации задаётся средствами ESP-IDF.

## `new` и `init`

```powershell
skadi new telemetry
skadi init
```

`new` создаёт отдельную директорию. `init` работает в текущей и не требует
пустой папки, но не должен затирать существующий проект.

## `check`

```powershell
skadi check
```

Команда не запускает C compiler. Ошибки сохраняют стадии и коды:
`Lex`, `Parse`, `Semantic`, `SC-MOD-*`.

## `format`

```powershell
skadi format
skadi format src/main.skd
skadi format --check
```

Без путей форматируется entry текущего проекта. `--check` ничего не меняет и
возвращает ненулевой exit code, если файл неканоничен.

## `analyze`

```powershell
skadi analyze
skadi analyze --json
```

Команда запускает тот же frontend, что `check`, и выводит explainable facts по
Task, Channel, Memory, ownership/resources и неполному `when`, а также advisory
SC-AN-401 для читающих List-параметров: рассмотреть view вместо value-copy.
Подсказка не меняет код и не запрещает намеренные snapshots. Обычный режим
предназначен для чтения человеком. `--json` использует схему
`skadi.analysis.v1`: каждый факт содержит стабильный ID в рамках исходника,
statement-anchor span, код, уровень, контекст, typed subject, объяснение и
рекомендуемое действие. При frontend-ошибке JSON остаётся валидным, а exit code
остаётся ненулевым. Это automation surface для CI, будущего LSP и других tools.

## `build` и `run`

```powershell
skadi build
skadi build --target host --cc clang
skadi run --target host --cc gcc
skadi run --cc gcc -- --headless "two words"
```

Параметры сборки указываются до `--`. Всё после первого `--` передаётся
программе как отдельные аргументы и доступно через `args()`.

Ошибки классифицируются по источнику:

- Skadi frontend;
- project/configuration;
- generated C / toolchain;
- runtime execution;
- I/O.

Артефакты находятся в `build/`: executable, generated `.c` и
`<project>.skadi-debug.json`. Debug map использует схему `skadi.debug-map.v1` и
связывает statement ID, исходный `.skd`/line/col и диапазон строк generated C.
Для imports сохраняется реальный файл происхождения, а не только entry. Эту же
карту использует команда `debug`. `run` передаёт stdout/stderr программы и
сохраняет её exit status.

При наличии `[native]` команда одновременно компилирует указанные C sources и
линкует библиотеки. Ошибки отсутствующих путей относятся к project/configuration,
а ошибки C compiler или linker — к toolchain.

## `debug`

```powershell
skadi debug
skadi debug --break src/main.skd:12
skadi debug -b src/main.skd:12 -b src/worker.skd:8 -- input.txt
```

Команда создаёт отдельную opt-in debug-сборку с compiler probes. Без точек
останова выполнение приостанавливается на первом исполняемом statement.
`--break`/`-b` можно повторять; путь задаётся относительно корня проекта, а
строка должна содержать исполняемый statement. Аргументы после `--` передаются
программе.

Внутри сессии доступны `continue` (`c`), `step` (`s`) и `quit` (`q`). Остановка
показывает исходный `.skd`, line/col, statement ID, thread ID, Skadi call stack и
базовые scalar-locals текущих кадров. Runtime соединяется с CLI по внутреннему
loopback TCP-каналу, поэтому команды отладчика не занимают stdin программы.

Для многопоточного кода остановки сериализуются на compiler probes: это
кооперативная, а не нативная stop-the-world отладка. Значения сложных ресурсов,
полей структур и вложенных block-locals пока не раскрываются. Поддерживается
только host target.

## `quick-run`

Короткий путь для примеров и небольших независимых программ:

```powershell
skadi quick-run examples/hello.skd
skadi quick-run tools/inspect.skd -- input.txt --verbose
```

Команда не ищет `Skadi.toml`. Imports по-прежнему разрешаются относительно
исходного файла. Сгенерированные C и executable размещаются во временной папке
и удаляются после завершения. Используется host target, C compiler можно выбрать
через `--cc`, а аргументы программы передаются только после `--`. Установленному
`skadi` Cargo для этого не нужен.

## `embedded`

Экспериментальный ESP32 workflow использует ESP-IDF 5.4+:

```powershell
skadi embedded prepare
skadi embedded build
skadi embedded flash --port COM7
skadi embedded flash --port COM7 --monitor
skadi embedded monitor --port COM7
```

`prepare` выполняет frontend-проверку и создаёт ESP-IDF-проект в
`build/esp32-idf`, поэтому полезен даже без установленного SDK. Остальные
команды требуют активированной ESP-IDF environment с `idf.py` и `IDF_PATH`.
Переменная `SKADI_IDF_PY` переопределяет launcher.

Обычный `skadi build --target esp32-idf` использует тот же backend.
`run` для firmware-target запрещён, а `--cc` неприменим: toolchain выбирает
ESP-IDF. Полный статус и ограничения описаны на странице
[Embedded](embedded.md).

## Targets и doctor

Ширина обычного `Int` задаётся в `skadi.toml` и применяется одинаково в CLI и
TUI:

```toml
[numeric]
int = "target" # target, i8, i16, i32 или i64
```

Текущие desktop targets разрешают `target` в `i32`. Для ABI, FFI, регистров и
форматов данных используйте явные fixed-width типы, а не проектный `Int`.

```powershell
skadi target list
skadi doctor
```

`doctor` отдельно показывает readiness host compiler, ESP-IDF и cross-target
candidates, а также actionable hints. `esp32-idf` является experimental target:
compiler/runtime/CLI slice реализован, но hardware smoke и release gate ещё не
закрыты.

## TUI

```powershell
skadi tui
```

Экраны:

- project dashboard;
- diagnostics / analysis list и detail с кодом, source location, контекстом и
  рекомендуемым действием;
- отдельный lifecycle workspace для Tasks, Channels, Memory и Resources;
- debug workspace с текущей исходной позицией, thread ID, call stack,
  scalar-locals и stdout/stderr;
- build/run output;
- путь к generated debug map после build/run;
- doctor/environment;
- project bootstrap;
- `Skadi.toml` config editor;
- help.

Клавиши:

| Клавиша | Действие |
|---|---|
| `c`, `b`, `r`, `f`, `d` | check, build, run, format, doctor |
| `p`, `e`, `l`, `x`, `m`, `h` | project, errors, lifecycle, debug, manifest config, help |
| `F5`, `Enter` | Запустить debug-сессию или продолжить остановленную программу |
| `F10` | Выполнить один Skadi statement |
| `F8` | Завершить debug-сессию |
| `1`-`5` | Фильтр All/Tasks/Channels/Memory/Resources в Lifecycle |
| `o` | Открыть другой проект |
| `g` | Создать отсутствующий entry из Config |
| `Tab`, `Shift+Tab` | Выбрать следующую/предыдущую кнопку |
| `j/k`, стрелки | Навигация |
| `Enter` | Активировать |
| `q` | Выход |

TUI восстанавливает terminal state при выходе и показывает отдельный fallback
для слишком узкого terminal. Подготовка debug-сессии выполняется в фоне;
showcase browser и source editor отсутствуют. Debugged-программа в TUI получает
EOF на `input()`: интерактивный stdin и source breakpoints пока доступны через
обычный `skadi debug`.

После успешного `check/build` тот же compiler core передаёт TUI structured
analysis facts. Diagnostics оставляет ошибки и предупреждения в общем action
context, а Lifecycle группирует source-order events по стабильному subject ID,
показывает тип субъекта, source span, explain-chain и next action. Текущий slice
покрывает blocking/timed Channel operations, path-sensitive timed Task wait,
task-entry context, `on error`, неполный `when` и
ownership/resources/Task/Memory chains. Это информационный workbench, а не
новый класс hard errors.

## Запуск из исходников

Этот путь нужен только разработчикам toolchain:

```powershell
cargo run -p skadi-cli -- check
```

Установленному пользователю следует писать `skadi check`.

## Что запланировано

- background task execution внутри TUI;
- более подробные per-command help pages;
- package/dependency commands после появления module/package model;
- ESP32 flash/monitor HIL на эталонной плате и дальнейший device API; SDK build,
  GPIO interrupts и manifest-настройки уже реализованы.

Имена текущих команд являются стабильной automation surface; планируемые
возможности не следует закладывать в scripts заранее.


### Новый интерактивный workspace

TUI — дополнительный визуальный режим; CLI остаётся самостоятельным интерфейсом
для терминала, скриптов и CI. Главная предлагает следующий шаг, палитра объясняет
действия и показывает CLI-эквиваленты. Исходник открывается для просмотра;
редактирование выполняется во внешнем редакторе.

| Клавиша | Действие |
| --- | --- |
| `:` / `Ctrl+P` | Палитра действий: поиск, пояснение, Enter для запуска |
| `Enter` на главной | Предложенный следующий шаг |
| `u`, `a`, `v`, `z` | Исходник, короткий учебный маршрут, Git, manifest/артефакты |
| `?`, `Esc` | Справка; закрыть диалог или вернуться на главную |
| `F6` | Обновить проект, исходник и Git-данные |
| `Up/Down`, `PgUp/PgDn`, `Home` | Прокрутка исходника, Git и справки |

Git показывает текущую ветку, локальные ветки, пять последних коммитов,
изменённые и новые пути, staged/unstaged и конфликты. Для upstream показываются
ahead/behind по последней локально известной информации; fetch не выполняется.
Статус охватывает весь репозиторий, включая файлы вне выбранного Skadi-проекта.
Git-операции изменения репозитория не выполняются; Git не обязателен для Skadi.
Данные загружаются в фоне и обновляются каждые десять секунд или через F6.

Check/build/run/format/doctor и подготовка отладки выполняются в фоне. Вывод
внешних процессов поступает в Build/Run; Esc отменяет операцию, Ctrl+C отменяет
её, повторное Ctrl+C завершает TUI. Отмена не откатывает уже записанные файлы.
Живой журнал хранит до 1000 строк; захваченный вывод каждого потока ограничен
8 МиБ. Обычный CLI сохраняет прежнюю обработку вывода.

Ввод имени, пути и настроек не запускает глобальные горячие клавиши.
Для несохранённого manifest предлагаются Save, Discard и Cancel.
Главная, исходник, Git, учебный маршрут, вывод, окружение, справка и bootstrap
доступны в компактном терминале от 60×20; существующие сложные
workspace требуют 96×28. Боковая навигация и палитра поддерживают мышь,
но все действия доступны с клавиатуры. Цветовой акцент отключается через NO_COLOR.

Программы в TUI получают EOF на stdin. Для интерактивного ввода используйте
`skadi quick-run` или `skadi debug`. Встроенный редактор и полноценный showcase
browser пока не реализованы; совместимость всех терминалов требует отдельной проверки.

### Навигация «как меню телевизора»

В обычном интерфейсе действует единый виртуальный курсор:

- `Up/Down` сразу открывают предыдущую/следующую вкладку, с переходом по кругу.
- `Left/Right` выбирают доступную кнопку текущей вкладки, пропуская недоступные.
- `Enter` нажимает выбранную кнопку. Выбор отмечен `>` и подчёркиванием,
  а в цветном режиме — жёлтым фоном.
- `Tab` / `Shift+Tab` — дополнительный способ выбрать следующую/предыдущую кнопку.

PageUp/PageDown прокручивают содержимое; в списках также работают j/k.
В диагностике и lifecycle `[` / `]` переключают панели. Шаги урока меняются
кнопками Previous step / Next step после Enter; сами стрелки перемещают курсор.
В узком окне вверх/вниз также сразу меняют вкладку, без отдельного меню или фокуса.

Палитра и диалоги имеют собственную навигацию: стрелки выбирают их элементы,
не переключая вкладки основного экрана. Во время ввода текста стрелки не уходят
в другие вкладки; Tab переводит курсор на Confirm/Cancel, Enter выполняет выбор.
