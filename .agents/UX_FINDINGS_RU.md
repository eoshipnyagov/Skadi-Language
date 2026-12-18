# UX-аудит Skadi

Дата: 2026-12-18. Ветка: `docs/tutorial-draft`, baseline `6fe1a69`.
Инструменты: `skadi 1.2.0-rc.4`, Windows, PowerShell, VS Code с установленными
`skadi-local.skadi-syntax@0.3.11` и `scadi-local.scadi-syntax@0.1.0`.

Документацию не правим (её ведёт другой агент); готовые формулировки и ссылки
для docs — в [PENDING_DOCS_RU.md](PENDING_DOCS_RU.md).

## Сценарий новичка

Проверено: `skadi new hello`, `skadi check`, `skadi run`, `skadi format`,
`skadi analyze`, `skadi new --help`, ошибки в `src/main.skd`, BOM-файл,
`skadi tui` без интерактивного терминала.

### Подтверждено хорошим

- `skadi new hello` создаёт проект с `Skadi.toml`, `.gitignore`, `src/main.skd`;
- `skadi check` и `skadi run` работают сразу, вывод понятный;
- `skadi analyze --json` даёт стабильный JSON (`skadi.analysis.v1`);
- `skadi doctor` и `skadi target list` объясняют доступные toolchain'ы;
- `skadi tui` вне интерактивного терминала не зависает, а печатает:
  `TUI requires an interactive terminal. Use skadi help for CLI commands.`

### Находки

**UX-1. `skadi new --help` создаёт проект с именем `--help`.** *(высокий для
новичка; исправлено, 9466c58, [unapproved])*
Команда вернула `Created Skadi project: .../--help` вместо справки.
Проверено также: `check --help` / `build --help` / `format --help` не
показывают справку (`check` запускает проверку, остальные ругаются на
неизвестную опцию), тогда как `analyze --help` и `quick-run --help` работают.
Поведение подкоманд несогласовано; `new` опаснее всего — создаёт каталог.

**UX-2. Сгенерированный проект не проходит `skadi format --check`.** *(средний;
исправлено, 9466c58, [unapproved])*
`skadi new hello` создаёт `src/main.skd`, где перед `iterate` нет пустой
строки; `skadi format --check` на свежем проекте возвращает exit 1.
После `skadi format` добавляется пустая строка и проверка проходит.
Шаблон должен быть уже каноническим.

**UX-3. UTF-8 BOM отвергается лексером.** *(высокий для Windows; исправлено,
9466c58, [unapproved])*
Файл, записанный Windows PowerShell `Set-Content -Encoding utf8` (BOM
U+FEFF), падает на первой строке:
`[SC-LEX-001] unexpected character '\u{feff}'`.
Для языка с Windows-ориентированным toolchain это неожиданно: BOM — метка
кодировки, а не пользовательский символ. Нужно либо пропускать BOM в начале
файла, либо дать явную диагностику/подсказку.

**UX-4. Семантические ошибки не показывают файл/строку/фрагмент.** *(средний)*
`output(total + missing_name)` даёт:
`[SC-SEM-012] use-before-definition: 'missing_name' is not defined in current scope.`
без `at line ...` и без source snippet; есть только hint. Для файла из
нескольких строк новичок не понимает, что исправлять. Parse/lex ошибки
показывают line/col, semantic — не всегда.

**UX-5. Нет интерактивного TUI-прогона в этом окружении.** *(ограничение
проверки)*
`skadi tui` корректно требует TTY; визуальный сценарий не проверен.
CLI-команды и `analyze` проверены.

## TUI

Проверено в `mintty` (Git for Windows, 120x32, скриншот-лог `-l`) на проекте
`dbg`: стартовый экран `Project` отрисован — верхняя строка, Workspace,
Start here, Workflow, Git overview, Doctor/Config/Help и нижняя строка
состояния. Один раз также зафиксирован экран `Help` с Keybindings/Actions.
`skadi tui --smoke-test` проходит (`tui smoke ok (no project)`).
TUI unit-тесты: **28 passed**.

Горячие клавиши через автоматизацию (`WScript.Shell.SendKeys` и
`keybd_event`) в этом non-interactive/headless сеансе не доходили до mintty:
окно существовало, но фокус не переводился. Это ограничение окружения, а не
подтверждённый баг TUI; полный сценарий `c → e → l → d → g → b → r` руками
не проверен. Визуальных обрезаний/падений в стартовом экране не видно.

## Сценарий зрелого программиста

Проверено: CLI-команды, JSON analysis, форматтер, проект `new`, установленные
VS Code расширения, содержимое `tools/vscode-skadi-syntax`.

### Находки

**UX-6. VSIX и версия расширения разъехались.** *(высокий; частично
исправлено)*
`package.json` имеет версию `0.3.18`, README предлагает установить
`skadi-syntax-0.3.18.vsix`, но в `tools/vscode-skadi-syntax` лежали только
VSIX до `0.3.7`; установлено расширение `0.3.11`. Сейчас локально собран
`skadi-syntax-0.3.18.vsix` (vsce 4.1.1), он устанавливается в отдельный
`--extensions-dir` как `skadi-local.skadi-syntax@0.3.18`. Но `*.vsix` в
`.gitignore`, поэтому в репозиторий он не попадает; публичная инструкция
должна либо собирать VSIX, либо ссылаться на release asset. В текущем
профиле VS Code остаётся 0.3.11.
Плюс: `scadi-local.scadi-syntax@0.1.0` и `skadi-local.skadi-syntax@0.3.11`
установлены одновременно (legacy-алиас).

**UX-7. VS Code — только подсветка/сниппеты, без LSP.** *(высокий для
зрелого разработчика)*
В extension нет diagnostics, navigation, completion; README прямо пишет
«Next step: Add diagnostics, navigation, and completion through an LSP
integration». Ошибки видны только после ручного `skadi check`; редактор не
подсвечивает их. Для сравнения: TUI уже показывает diagnostics/analysis/
debug, то есть разрыв между TUI и VS Code большой.

**UX-8. Грамматика расширения всё ещё подсвечивает удалённый `%`.** *(низкий;
исправлено в исходнике grammar 9466c58, [unapproved]; VSIX не пересобран)*
В `skadi.tmLanguage.json` `%` остаётся в operator regex, хотя CLI теперь
отклоняет `%` с подсказкой `use 'mod'`; расширение не синхронизировано с
изменением языка.

**UX-9. Публичные docs/README не объясняют установку VS Code.** *(средний)*
В `README.md`, `SKADI_INSTALLATION_RU.md`, `SKADI_FOR_AI_RU.md` нет
упоминания extension; инструкция существует только в
`tools/vscode-skadi-syntax/README.md` и внутренних docs. Новичок не найдёт
редакторную поддержку.

**UX-10. Нет единой команды тестирования проекта.** *(средний/дизайн)*
В CLI есть check/build/run/analyze/format, но нет `skadi test`; для языка с
checked-семантикой и примерами это не обязательно блокер, но стоит решить
явно: тестирование только через внешние Rust/примеры или планируется
команда.

### Что понравилось

- `skadi doctor` и `target list` хорошо объясняют окружение и ограничения
  target'ов;
- `analyze --json` — хороший automation surface;
- форматтер канонизирует явные формы, что соответствует taste проекта;
- help/version/no-args ведут себя предсказуемо;
- ошибки `%` теперь дают понятную подсказку.

## Приоритет для исправления

1. UX-1 (`new --help` создаёт каталог) и UX-2 (шаблон не отформатирован) —
   быстрые, заметные новичку.
2. UX-3 (BOM) и UX-4 (семантические диагностики без позиции/сниппета).
3. UX-6/UX-7/UX-8/UX-9 (VS Code: версия, LSP, синхронизация грамматики,
   публичная инструкция).
4. UX-10 — отдельное решение, не блокер.

Пока ничего из этого не менял; документационные части складываются в
[PENDING_DOCS_RU.md](PENDING_DOCS_RU.md).
