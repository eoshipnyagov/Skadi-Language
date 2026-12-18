# Skadi: технический справочник проекта

Desktop-сверка: 2026-11-10, `v1.2.0-rc.4`.

Этот документ описывает фактическую архитектуру репозитория. Детали конкретного
синтаксиса находятся в [справочнике языка](../user/language-quick-reference.md), а
точный уровень поддержки - в [статусе синтаксиса](../user/syntax-status.md).

## 1. Основной pipeline

Официальный пользовательский путь проходит через `skadi`:

```text
Skadi project / skadi.toml
    -> path-import loading and visibility checks
    -> lexer
    -> parser / AST
    -> semantic analysis and style warnings
    -> C codegen plus required runtime slices
    -> selected host C compiler
    -> native binary
```

Команды `check`, `build` и `run` используют один frontend pipeline. TUI вызывает
те же внутренние actions, а не запускает CLI-команды через shell.

CLI по умолчанию вызывает checked Unicode lowering; неподдерживаемые формы
дают диагностику, а не автоматический переход на byte-Text. Корневой
`src/main.rs` остаётся низкоуровневым reference driver для разработки,
не пользовательским интерфейсом.

## 2. Workspace

Основные части репозитория:

- `src/` - compiler core как Rust library и low-level driver;
- `tools/skadi-cli/` - project CLI, TUI, target/toolchain orchestration;
- `tests/` - parser, semantic, codegen, native e2e и systems runtime suites;
- `benchmarks/` - поддерживаемые showcase-программы;
- `examples/` - positive/negative language и systems examples;
- `docs/`, `docs-en/` - исходники RU/EN документации;
- `scripts/` - docs/showcase automation;
- `.github/workflows/` - cross-platform CI, TSan и GitHub Pages.

Generated `.docs-build/`, `site/`, `target/`, `.exe`, `.vsix` и C artifacts не
являются исходниками проекта.

## 3. Compiler core

### `src/common_types.rs`

Хранит `TokenKind` и `Token`. Часть слов уже зарезервирована lexer-ом для future
surface; наличие token kind само по себе не означает parser/runtime support.

### `src/lexer/`

- `core.rs` реализует токенизацию, позиции, comments, literals, keywords и operators;
- `structures.rs` содержит `LexError` и lexical helpers;
- `mod.rs` предоставляет публичный `lex`.

Lexer возвращает структурированную диагностику `SC-LEX-*` и не должен panic на
пользовательском вводе.

### `src/ast_nodes.rs`

Определяет `Program`, `Statement`, `Expression`, block/function/struct nodes и
location metadata. Текущий AST включает core language, Memory, Task/Channel и
Duration literals.

### `src/parser/`

- `mod.rs` выбирает statement parser и формирует `Program`;
- `statements.rs` разбирает declarations, control flow, structs, error flow,
  Memory и Task/Channel surface;
- `expressions.rs` реализует precedence parsing, calls, indexing, list/struct
  literals, `run/wait/stopping`, Duration, ByteSize и Angle unit literals.

Parser diagnostics используют семейство `SC-PARSE-*`. Зарезервированные, но не
реализованные формы должны завершаться явной parse error, а не частичным AST.

### `src/semantic_analysis.rs`

Semantic layer отвечает за:

- lexical scopes, запрет shadowing и use-before-definition;
- типы declarations, assignments, calls и return paths;
- `danger fn`, `ErrorCode` и допустимые формы `on error`;
- structs, hidden fields, methods и `my`;
- List/Text/I/O/math builtin signatures;
- Memory capability, lifetime, escape и use-after-reset rules;
- линейный Task lifecycle и task-safe boundaries;
- Channel value-safe payload и owner restrictions;
- nominal `Time/Duration`, `ByteSize` и `Angle` arithmetic;
- bounded `Vec2/Vec3/Vec4` construction, fields, arithmetic и math builtins;
- style warnings для legacy/canonical forms.

Ошибки относятся к `SC-SEM-*`; warning policy не превращает стиль в hard error.

### `src/builtins.rs`

Единый registry имён, arity и categories для collection/text, filesystem, I/O,
math и time builtins. Parser/semantic/codegen не должны поддерживать разные
несогласованные списки публичных builtins.

### `src/formatter.rs`

Печатает канонический поддерживаемый синтаксис. Formatter работает через AST,
используется CLI-командами `format` и `format --check` и пока считается
переходной поверхностью для новых конструкций.

### `src/codegen/`

`codegen/unicode_lowering.rs` и его подмодули понижают checked AST в C
для default CLI. Общие numeric, Memory, Task/Channel и visual runtime
emitters используются из отдельных модулей. `codegen/c.rs` сохраняет
reference lowering и участвует в общих preflight-проверках; это не
маршрут исполнения default CLI. Реализованы:

- scalar/fixed-width values, functions, control flow и error flow;
- structs, fields, methods и generated cleanup;
- typed List, Unicode Text/Symbol, непрозрачный Path и checked I/O;
- `ErrorInfo`/`ErrorReason` для именованных обработчиков `on error`;
- `math.h` lowering;
- fixed/growing/child/root-static Memory regions и thread-local active region;
- explicit ownership transfer и typed cleanup для current linear resources,
  включая встроенный синхронный `File` с общим lifecycle analysis;
- Win32/pthread Task runtime и typed results;
- bounded Channel с mutex/condition variables, timed operations и cancellation;
- monotonic Time/Duration runtime на Win32/POSIX;
- nominal ByteSize/Angle lowering и bounded Vec2/Vec3/Vec4 helpers;
- software Canvas rasterization и bitmap text, Win32 Window/Input.
  Images и общие transforms остаются отдельным предложением.

Подробная карта representation находится в [границах Skadi -> C](to-c-scope.md).

### `src/diagnostics.rs`

Содержит stage-aware форматирование `Lex`, `Parse`, `Semantic` diagnostics.
Tooling stages добавляют собственные `SC-MOD`, `SC-CG`, `SC-CC` и runtime codes.

## 4. `skadi`

### `actions.rs`

Внутренний action layer возвращает структурированные `CheckResult`,
`BuildResult`, `RunResult`, `DoctorReport`, `FormatResult`, `ProjectSummary` и
классифицированные `ActionError`. Его используют и обычные команды, и TUI.

### `pipeline.rs`

Добавляет project-level возможности поверх compiler core:

- recursive relative path imports;
- cycle/missing-file diagnostics;
- direct-import-only visibility, local path packages через `[dependencies]`;
- public symbol collision detection;
- `local` isolation и `module.symbol` qualification;
- line-origin table для раскрытого multi-file source;
- statement-level `Skadi -> generated C` mapping и sidecar
  `skadi.debug-map.v1`;
- вызов host/cross C toolchain.

### `project.rs`

Работает с `Skadi.toml`, project bootstrap, entry/build directories и config
editor persistence.

### `targets.rs`

Хранит target profiles, compiler candidates, platform hints и output naming.
`esp32-idf` выбирает отдельный C backend и ESP-IDF project flow; hardware
release gate для него пока не закрыт.

### `embedded.rs`

Создаёт воспроизводимый ESP-IDF project в `build/esp32-idf`, переносит declared
native board adapters и запускает `idf.py` для build/flash/monitor. В generated
component CMake фиксируются нужные GPIO, GPTimer и ESP Timer components.

### `tui.rs`

Full-screen `ratatui`/`crossterm` application: dashboard, diagnostics,
lifecycle, debug, build/run, doctor, project bootstrap, config editor и help.
Подготовительные build-actions пока синхронны; запущенная debug-сессия отдаёт
события TUI асинхронно. Shell-out к собственным CLI-командам не используется.

Целевое развитие TUI - не перенос semantic logic в event loop, а представление
общего structured analysis engine. Тот же набор facts уже используют CLI
и TUI для lifecycle и explain-chain, включая ownership, Task/Channel и
Memory. LSP остаётся отдельным будущим потребителем.

Первый debugger строится поверх C pipeline. Lexer сохраняет start location
токена, C-emitter вставляет `SK-STMT` markers и opt-in compiler probes, import
pipeline восстанавливает исходный `.skd`, а `build` пишет portable JSON sidecar.
CLI разрешает breakpoints `file.skd:line` и поддерживает `continue`, `step` и
`quit`. Внутренний loopback TCP-протокол передаёт события STOP/FRAME/LOCAL
отдельно от stdin программы; один и тот же `DebugSession` обслуживает CLI и TUI.
Runtime ведёт thread-local Skadi stack и базовые scalar-locals. Probes между
задачами сериализуются, поэтому остановка кооперативная: это ещё не нативный
stop-the-world debugger. Впереди остаются nested locals, раскрытие структур и
runtime views для Task/Channel/Memory/resources. GDB/LLDB допустимы как нижний
native layer; собственный machine debugger не является целью.

## 5. Реализованные уровни языка

### Stable base `v1.1`

- core declarations, expressions и control flow;
- functions, `danger fn`, `ErrorCode`, `on error`;
- structs/methods, Text/Path/List, I/O/filesystem;
- relative imports, visibility и qualification;
- math core;
- CLI/TUI, formatter, diagnostics и docs/showcase workflow.

### Experimental line `v1.2`

- bounded Memory runtime с fixed/grow/child/static regions;
- call-scoped `view`/`edit` и explicit resource `move`;
- native Task/Channel MVP на Win32/pthread;
- experimental ESP-IDF backend с FreeRTOS Task/Channel и hardware GPTimer;
- nominal Time/Duration и monotonic runtime;
- реализованные bounded milestones: Time/Duration, ByteSize, Angle и Vec2/Vec3/Vec4;
- переходные формы закрыты явными diagnostics и compatibility policy.

Experimental означает незамороженный API, а не frontend-only scaffold: текущие
Memory, ownership, Task/Channel, Time/Duration, ByteSize, Angle и Vector slices
исполняются end-to-end.

## 6. Test architecture

Основные уровни доказательства:

- `lexer_smoke`, `parser_smoke`, `parser_negative`;
- `semantic_smoke`, specialized Memory/Task/Time frontend suites;
- `formatter_smoke`;
- `codegen_smoke` и `codegen_golden`;
- `language_programs`, `conformance_suite`, `edge_matrix`;
- `codegen_e2e` с реальным C compiler и runtime execution;
- `showcase_programs` и `showcase_builds` для всех поддерживаемых showcases;
- `memory_model_examples`, `task_model_runtime`, `task_model_sanitizer`.

Новая языковая фича должна иметь parser positive/negative, semantic
positive/negative, codegen shape и user-visible native e2e, если у неё есть
runtime behavior.

## 7. CI и платформы

CI проверяет:

- rustfmt и clippy workspace;
- Rust test suites на Windows, Linux и macOS;
- native showcase builds;
- GCC/Clang/MinGW/MSVC generated-C matrix;
- обязательный GCC ThreadSanitizer job для concurrency runtime;
- strict RU/EN MkDocs build и GitHub Pages.

Локальный успешный host build не заменяет remote matrix для platform runtime.

## 8. Documentation/tooling

`scripts/sync_docs_site.py` формирует `.docs-build/` из Markdown-источников,
`mkdocs build --strict` строит HTML, а `check_docs_consistency.py` проверяет
переносимые пути, route sources, CLI surface и наличие публичных builtins в
справочнике языка.

Подсветку `.skd` поддерживают VS Code grammar и Pygments lexer для документации.
При добавлении syntax surface оба слоя обновляются вместе с formatter и docs.

## 9. Явные границы

Пока не являются текущей реализованной поверхностью:

- hardware interrupt sources кроме ESP-IDF GPTimer и GPIO;
- Git/registry dependencies, transitive resolution, lock-файл и re-exports;
- Channel `select`, task groups и async/await;
- shared mutable state model;
- release-tested ESP32 matrix и другие embedded runtime backends;
- Canvas ordered events/text input/images, Matrix2D, generic units и operator overloading;
  bitmap text/measure_text входят в текущую реализованную поверхность;
- remote package manager и dependency version resolution;
- static policy для остальных embedded resources и hardware CI/HIL;
- non-Windows и embedded Canvas presentation backends.

Актуальный порядок работ фиксируется в [плане v1.2](v1-2-plan.md), а найденные
расхождения между design-документами и реализацией собраны в
[аудите внутренней документации](internal-docs-audit.md).
