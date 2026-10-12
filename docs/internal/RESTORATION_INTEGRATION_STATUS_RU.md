# Восстановление и интеграция: критерии завершения

Текущая цель: завершить перенос реализованной поверхности на Unicode backend
и интеграцию в CLI, не подменять её несколькими успешно перенесёнными функциями.
Дата сверки: 2026-10-12. Источники: журнал Unicode migration, действующие
контракты, explicit codegen gates и frontend/native/CLI tests.

## Поверхности и необходимое доказательство

| Участок | Текущее evidence | Осталось до общей приёмки |
| --- | --- | --- |
| Text/Symbol | Scalar API, search/split/join, явные Symbol conversions | Replace и UTF-8 byte conversions завершаются текущим checkpoint; проверить полную composition/error/cost интеграцию |
| Контейнеры | Text/Path и numeric/units/vector POD List, independent Task/Channel snapshots | Symbol/Char/Color/Rect, struct и nested Lists; literal/index/set/push/pop/iterate/copy/return/field/boundary coverage; сверить qualified field lvalues для index/edit/view/checked assignment |
| Управление потоком и nominal types | If/while/iterate/loop, danger/ErrorCode | Общие label/tag и when/is; local/resource forms, не только ErrorCode |
| Memory | Dynamic capacity/on error, provenance/clear effects | Child/static на новом source backend, сохранение placement/cleanup/error contracts |
| Canvas | Software drawing, text, Windows presenter | Input/MouseInput/ButtonState/Key/MouseButton source forms и их ABI/loop behavior |
| C ABI и пакеты | Старый contract/CLI package/native options существуют | Unicode-compatible external functions/records/resources/Buffer boundary, реальные native compile/run tests |
| Embedded/Interrupt | Shared platform runtimes и прежние examples существуют | Новый source lowering для принятых target/interrupt forms, cross compile gates; hardware testing отделить от compile evidence |
| Debug/tooling | Unicode CLI/TUI default, coded unsupported gates | Source maps/debug probes вместо SC-CG-303; стабильная diagnostics/output интеграция |
| Архитектура lowering | Shared runtime вынесен, новые adapters модульны | Удалить временные byte-Text bridges из пользовательского пути после восстановления, не возвращать fallback |
| Документация/примеры | Rollout/status/контракты, пользовательский каталог, HTML | Убрать противоречивые текущие обещания, синхронизировать RU/EN, подсветку и maintained examples |

Отдельные исторические paragraphs и legacy tests не являются доказательством
состояния default CLI. Для каждой формы нужны parser/semantic positive/negative,
codegen shape там, где существенен ABI, и observable native execution.
Cost-sensitive managed types дополнительно требуют operation counts/allocator
injection и ASan/UBSan; concurrency boundaries — целевые TSan checks.

## Финальный gate

- Полный compiler и CLI test pass, с исполнением native cases, а не silent skip.
- Maintained showcase/project/single-file flow через default CLI, без legacy fallback.
- Документированный target/toolchain matrix: cross compile не выдаётся за hardware run.
- Strict HTML build, syntax highlighting parity и docs consistency.
- Установленная/упаковываемая сборка соответствует проверенным исходникам.
- Удалены migration-only ограничения восстановленных форм; намеренно отложенные
  **новые** features явно отличаются от ещё не перенесённых существующих.

Статус общей цели: **не завершена**. Это реестр evidence и оставшейся работы,
а не новое сужение scope. Calendar/full algebra, streams, async enterprise runtime,
новые graphics domains и прочие согласованные future ideas не добавляются сюда.
