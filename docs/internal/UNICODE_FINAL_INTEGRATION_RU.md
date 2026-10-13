# Unicode: финальная интеграционная сверка

Checkpoint 2026-10-14. Проверяется текущая рабочая сборка, не опубликованный
GitHub-релиз. Существующие API восстановлены на default Unicode backend;
автоматического перехода на byte-Text нет.

## Поддерживаемые программы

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

## Общие gates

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

## Исправленные расхождения примеров и документации

Учебный input и Memory read теперь имеют обязательную `on error` boundary.
EOF не выдаётся за успешный пустой ответ. Read failure, включая allocation
его результата, обрабатывается самим read handler; другие placement failures
остаются отдельной boundary. Style warnings не превращены в ошибки.

Из текущих справок удалены старые ограничения на Memory.child/static,
контейнеры, Canvas/Input и debug. Backlog различает исторические промежуточные
gates и нынешние ограничения; GPIO contract использует реализованный API.

## Что этот checkpoint не обещает

Это локальная интеграция, не публикация архивов и не новый статус GitHub CI.
MacOS/ARM install runners и физическая ESP32 не проверялись этим прогоном.
ESP-IDF compile/link не доказывает latency или delivery на плате.
POSIX Canvas остаётся headless: оконный presenter реализован на Windows.
Legacy C-style for остаётся parse/format-only; canonical формы — while/iterate.
Grapheme shaping, новые hardware targets, async/streams, расширенный C ABI
и прочие новые domains остаются отдельным backlog, не незавершённым Text.

Сводный scope и итог приёмки:
[реестр восстановления](RESTORATION_INTEGRATION_STATUS_RU.md).
