# skadi

Текущий CLI по умолчанию использует новый Unicode carrier backend без legacy
fallback. Это частичный переход; [доступные формы и ограничения](../../docs/SKADI_UNICODE_ROLLOUT_RU.md).

Основной пользовательский интерфейс Skadi линии `v1.2`.
Версия текущих исходников: `1.2.0-rc.4`. В новой сборке основная команда —
`skadi`: `check/build/run` для CLI, `skadi tui` для интерактивной работы.
`skadi-cli` сохранён как совместимый вход для старых скриптов.
Опубликованный релиз ещё не обновлён под этот набор команд.

- [Установка](../../docs/SKADI_INSTALLATION_RU.md)
- [Повседневные команды](../../docs/SKADI_CLI_QUICK_START_RU.md)
- [Справочник CLI/TUI](../../docs/SKADI_CLI_REFERENCE_RU.md)
- [C ABI и native C](../../docs/SKADI_C_ABI_RU.md)
- [Руководство для новичка](../../docs/SKADI_GETTING_STARTED_RU.md)

## Основной workflow

После сборки текущих исходников и добавления бинарников в PATH:

```bash
skadi doctor
skadi new hello_skadi
cd hello_skadi
skadi check
skadi format --check
skadi build
skadi run
```

Для одиночного `.skd` без manifest и постоянных build-артефактов:

```bash
skadi quick-run hello.skd
skadi quick-run hello.skd -- first second
```

`--` отделяет аргументы `skadi` от аргументов запускаемой программы. Cargo
после установки не нужен; для native-сборки по-прежнему нужен host C compiler.

Интерактивный режим:

```bash
skadi tui
```

Cargo нужен только для работы с checkout репозитория:

```bash
cargo run -p skadi-cli -- --version
cargo run -p skadi-cli -- check
```

## Команды

- `new`, `init` создают проект;
- `check` запускает `lex / parse / semantic`;
- `analyze [--json]` объясняет blocking/lifecycle facts и выдаёт стабильный JSON для tools/CI;
- `format` форматирует проект или проверяет стиль через `--check`;
- `build` выполняет `Skadi -> C -> executable`;
- `run` собирает и запускает программу;
- `debug` запускает opt-in debug build с breakpoints по `.skd`, `continue` и `step`;
- `quick-run` собирает и запускает один `.skd` без `Skadi.toml`;
- `embedded prepare/build/flash/monitor` управляет experimental ESP-IDF flow;
- `[embedded]` в `Skadi.toml` задаёт chip, dynamic/static allocation,
  Task stack/priority/core;
- `doctor` проверяет host и cross toolchains;
- `target list` показывает поддерживаемые target profiles;
- `tui` открывает полноэкранный интерфейс проекта.

`build` также создаёт `<project>.skadi-debug.json` со statement-level mapping
между исходными `.skd` и generated C. Sidecar уже учитывает imports и является
основой Skadi-level debugger. Команда `debug [-b file.skd:line]` уже поддерживает
исходные точки останова, `continue`, `step` и `quit`. Остановка показывает
Skadi call stack и базовые scalar-locals. Тот же машинный debug-канал используется
экраном Debug внутри TUI.

`build` и `run` принимают `--target` и `--cc`. C-компилятор является внешней
зависимостью и не устанавливается вместе со Skadi. Для `esp32-idf` C toolchain
выбирает ESP-IDF 5.4+, `--cc` не применяется, а firmware запускается через
`embedded flash`, а не host-командой `run`.

Project manifest может подключать проверенные C sources и libraries через
`[native]`; Skadi-граница объявляется bodyless `external fn` с fixed scalar
типами, `external struct` для by-value C-layout, call-scoped `Buffer(T)` и
opaque owning `external resource` handles с явным `view`/`edit`/`move`.
Raw pointer ABI по-прежнему намеренно не поддерживается.

Секция `[dependencies]` связывает имя локального Skadi package с относительной
директорией, содержащей свой `Skadi.toml`. Такой пакет импортируется как
`import "name/path/file.skd"`; Git/registry resolution и lock-файл пока
отложены.

## TUI

Внутри разделов есть кликабельные кнопки действий с клавишей и названием на
контрастном фоне. Основное действие выделяется отдельно. Недоступные действия
помечаются `[-]` и не реагируют на клик. При `NO_COLOR` активные кнопки используют
инверсное выделение без цветового акцента. Клавиатурные команды остаются доступны.

TUI поддерживает:

- dashboard проекта;
- диагностику с кодами и stage;
- structured analysis facts для blocking/timed Channel и timed Task wait,
  incomplete `when` и ownership/resource lifecycle chains с explain/next-action detail;
- отдельный Lifecycle workspace с фильтрами Tasks, Channels, Memory и Resources;
- Debug workspace с исходной позицией, thread ID, call stack, scalar-locals и
  выводом программы;
- `check`, `format`, `build`, `run`, `doctor`;
- редактор каноничных полей `Skadi.toml`, сохраняющий `[dependencies]` и
  `[native]` без потерь;
- выбор target и компилятора для текущего сеанса;
- переключение проектов и просмотр build artifacts.

Основные клавиши:

- `c`, `b`, `r`, `f`, `d` запускают соответствующие действия;
- `m` открывает конфигурацию;
- `o` переключает проект;
- `p`, `e`, `l`, `x`, `h` открывают dashboard, диагностику, lifecycle, debug и help;
- `F5`, `F10`, `F8` запускают/продолжают, выполняют шаг и завершают
  debug-сессию;
- `1`-`5` фильтруют субъекты в Lifecycle workspace;
- `q` завершает TUI.

Showcase browser пока отсутствует. Debug в TUI
запускается без интерактивного stdin программы; для `input()` и точных source
breakpoints используйте `skadi debug`. Для автоматизации и CI каноническим
остаётся обычный CLI.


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
