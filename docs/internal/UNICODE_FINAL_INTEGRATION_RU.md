# Unicode: финальная интеграционная сверка

Существующие API восстановлены на default Unicode backend; автоматического
перехода на byte-Text нет. Ниже раздельно приведены локальные проверки
интеграции. Они не являются результатами опубликованного GitHub-релиза.

## Desktop checkpoint 2026-11-10

Базовый снимок `b1875a0` (`1.2.0-rc.4`) включает аудит типов вплоть до
Unicode log analyzer. Compiler suite проверялся на локальной файловой
системе WSL Ubuntu с GCC 11, CLI и maintained-примеры на Windows с MinGW
GCC 15. Снимок не включает параллельные незакоммиченные правки CLI, Canvas,
учебника, упаковки и ESP-IDF.

Команда проверки компилятора в WSL:

```sh
RUST_MIN_STACK=16777216 CC=gcc SKADI_REQUIRE_NATIVE_TESTS=1 \
  cargo test --locked -p skadi-compiler --no-fail-fast
```

`RUST_MIN_STACK` увеличивает стек Rust при компиляции крупного тестового
crate `type_cost_extended_report`: без настройки используемый в WSL `rustc`
исчерпывал стек до запуска suite. Это не настройка Skadi runtime.

На Windows выполнялся `cargo test --locked -p skadi-cli --no-fail-fast`.
В чистом снимке `behavior_audit` требовал `CARGO_BIN_EXE_skadi`, хотя manifest
объявлял только `skadi-cli`. Тест теперь использует тот же выбор объявленного
бинарника, что maintained-example gate. Весь CLI suite после этой правки
прошёл: 160 тестов, включая 5 maintained-example checks и whole-set showcase.
Ещё 19 native Windows tests покрыли filesystem/argv, границы path scratch и
обновление повреждённых областей Canvas `present` в скрытом тестовом окне.
Опциональные замеры времени не запускались.

Полный прогон снимка: 1444 passed, 4 failed, 2 ignored (опциональный
List cost report и ESP-IDF SDK gate). Все четыре падения относились к
test fixtures и исправлены без изменения компилятора или runtime:

- Unicode-only `to_text`, `rotate`, `angle_delta`, `lerp_angle`, `as_degrees` и
  `duration_from_seconds` больше не проверяются через несовместимый reference
  backend. Оба builtin suites используют один выбор backend. Остаются
  проверки на верхнем уровне и внутри функции, с C `-O2` и без него.
- Reference-тест `fs.list` → `fs.join` → `output(read(...))` теперь читает
  единственный файл из выделенного каталога и проверяет точный результат.
  Раньше выбор первой записи из checkout мог приводить к чтению каталога
  вместо файла.
- Struct capture gate закрепляет два выделения на стороне запускающей задачи
  (контекст и Text payload), а не прежние три с удалённым `SkTaskLaunch`.
  Нулевые allocation/copy на стороне worker и точный объём копии сохранены.
- Инъекция OOM в `join` подменяет только точку выделения результата и требует
  ровно одного совпадения. Старая многострочная подмена пропускала CRLF-шаблон
  C и вообще не имитировала отказ.

Повторно прошли `audit_contracts`, `codegen_e2e`, `struct_cost_contracts` и
`unicode_join_symbols` (64 теста на каждой платформе). После вынесения общего
выбора backend в WSL ещё раз прошли `builtin_contracts` и изолированный
builtin gate. Полный compiler suite после этих тестовых правок не дублировался.

Отдельно, с обязательным включением санитайзеров на GCC 12 в WSL, прошли
`runtime_sanitizer_contracts` (ASan/UBSan: scope и перестановка в `Text List`)
и `task_model_sanitizer` (TSan: параллельная отправка и получение в `Channel`).
Это два целевых gate, не полная sanitizer matrix.

Strict HTML build и проверки согласованности документации, ссылок,
подсветки и расширения VS Code выполнены отдельно. Логи локальных прогонов
сохраняются под `target/integration-2026-11-10/`.

Этот проход не проверяет новые embedded-ветки на SDK или устройстве,
macOS/ARM, интерактивный GUI, упаковку или GitHub CI. Он не расширяет Canvas:
Image, масштаб и поворот остаются отложенным API-предложением.

## Checkpoint 2026-10-14

Следующие разделы фиксируют исторические результаты восстановления Unicode,
а не повторение всех этих gates в ноябрьском прогоне.

### Поддерживаемые программы

`tools/skadi-cli/tests/maintained_examples.rs` запускает реальные процессы CLI
в отдельных временных каталогах. Проверяются:

- Девять проектов: C ABI, local packages, Canvas Input/text и пять Unicode
  проектов. Каждый проходит format/check/build; неоконные проекты также run.
  Зависимость math-kit копируется вместе с приложением, а не берётся из
  случайного рабочего каталога.
- Все 15 учебных файлов T04-T14: quick-run, канонический format и stdin.
  Сортировка проверяет `cat, dog, a, ox` и Unicode-слова, сохраняя порядок
  одинаковых длин и независимость snapshots при обмене элементов.
- Standalone concurrency, ownership, small features и Unicode-примеры.
- Шесть positive Memory-примеров; загрузчики получают реальные вызовы,
  UTF-8-файл и отсутствующий файл. Проверяются прежний результат после
  неудачного присваивания, отказ allocation и nested placement.
- Большой Memory log analyzer с копией входного файла и все восемь negative
  Memory-примеров с проверкой stage/code.
- Canvas text в headless-режиме: размер текста и числовой checksum.

Оконные программы здесь только собираются: это не симуляция ручного
тестирования GUI. Win32 input delivery проверяется отдельными native tests.
Tests используют текущий canonical binary, если он объявлен в Cargo manifest;
совместимый CLI entry остаётся пригоден для промежуточных checkout-ов.
Это выбор имени executable, а не backend fallback.

Пять integration tests прошли на Windows и в WSL с обязательным C-компилятором.
Старые tests/memory_model_examples.rs для поддерживаемых файлов также переведены
на checked Unicode lowering; все восемь тестов прошли на обеих платформах.
Внутренние reference fixtures остаются явно отдельными.

### Общие gates

- Полный compiler pass в WSL: 1302 passed, 0 failed, 5 explicit ignored.
  Изменённые после него Memory-примеры перепроверены целевым восьмитестовым pass.
  Отдельный реальный ESP-IDF SDK gate и закрытые safety repros выполнены явно,
  а не зачтены из ignored/skip.
- Полный Windows CLI pass после добавления maintained-example gate: 164 passed,
  0 failed, 0 ignored (107 unit, 9 behavior audit, 5 maintained-example,
  1 whole-set showcase, 20 smoke, 22 Unicode integration).
- Все 19 benchmarks ранее прошли canonical format, project/single-file CLI
  flows и Windows/WSL smoke; новый project gate их не заменяет.
- Реальные Windows MSVC и Linux static-musl archives прошли install/update/
  checksum rejection/uninstall и пользовательские CLI flows. Cargo для
  установленного CLI не нужен; host C compiler остаётся отдельным toolchain.
- Strict RU/EN HTML build, docs consistency, Unicode links и syntax highlighting
  прошли после синхронизации текущих пользовательских контрактов.

Полный долгий compiler suite не повторяется после каждой правки prose или
fixture: перечислены полный базовый pass и точные проверки изменённых файлов.

### Исправленные расхождения примеров и документации

Учебный input и Memory read теперь имеют обязательную `on error` boundary.
EOF не выдаётся за успешный пустой ответ. Read failure, включая allocation
его результата, обрабатывается самим read handler; другие placement failures
остаются отдельной boundary. Style warnings не превращены в ошибки.

Из текущих справок удалены старые ограничения на Memory.child/static,
контейнеры, Canvas/Input и debug. Backlog различает исторические промежуточные
gates и нынешние ограничения; GPIO contract использует реализованный API.

### Что этот checkpoint не обещает

Это локальная интеграция, не публикация архивов и не новый статус GitHub CI.
MacOS/ARM install runners и физическая ESP32 не проверялись этим прогоном.
ESP-IDF compile/link не доказывает latency или delivery на плате.
POSIX Canvas остаётся headless: оконный presenter реализован на Windows.
Legacy C-style for остаётся parse/format-only; canonical формы — while/iterate.
Grapheme shaping, новые hardware targets, async/streams, расширенный C ABI
и прочие новые domains остаются отдельным backlog, не незавершённым Text.

Сводный scope и итог приёмки:
[реестр восстановления](RESTORATION_INTEGRATION_STATUS_RU.md).
