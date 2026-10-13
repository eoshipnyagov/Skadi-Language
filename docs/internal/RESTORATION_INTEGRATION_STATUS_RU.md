# Восстановление и интеграция: критерии завершения

Текущая цель: завершить перенос реализованной поверхности на Unicode backend
и интеграцию в CLI, не подменять её несколькими успешно перенесёнными функциями.
Дата сверки: 2026-10-14. Источники: журнал Unicode migration, действующие
контракты, explicit codegen gates и frontend/native/CLI tests.

## Поверхности и необходимое доказательство

| Участок | Текущее evidence | Итог локальной приёмки |
| --- | --- | --- |
| Text/Symbol | Scalar API, search/split/join/replace, Symbol conversions и UTF-8 bytes; composition/error/cost tests | Compiler/CLI/native gates и docs synchronization пройдены |
| Контейнеры | Text/Path, scalar/POD, struct/nested/nominal/Input Lists; independent Task/Channel snapshots и qualified field lvalues; [контракт и проверки](UNICODE_AGGREGATE_LISTS_RU.md) | Maintained programs и container composition пройдены |
| Управление потоком и nominal types | If/while/iterate/loop, danger/ErrorCode; общие label/tag и when/is; local fn/struct и explicit foreign resource ownership | Integration/ownership gates пройдены; legacy for остаётся parse/format-only |
| Memory | Dynamic/child/static source lowering, on error и aligned static buffer; provenance/clear и allocator restoration; [проверки](UNICODE_MEMORY_REGIONS_RU.md) | Native/CLI/negative gates и настоящий SDK compile пройдены |
| Canvas | Software drawing/text и Windows presenter; Input/MouseInput/ButtonState/Key/MouseButton, Lists/Task/Channel; headless и реальный Win32 delivery [проверены](UNICODE_CANVAS_INPUT_RU.md) | Maintained projects compile и headless execution пройдены; POSIX GUI не заявляется |
| C ABI и пакеты | External scalar/danger/struct/resource/Buffer source, foreign value snapshots; native manifest compile/run и [проверки](UNICODE_C_ABI_RESTORE_RU.md) | Packages/targets/showcases пройдены; C code остаётся trusted boundary |
| Embedded/Interrupt | Host periodic/ISR-safe try_send, leases/shutdown; ESP-IDF app_main/GPIO/static Task/Channel source и реальные dynamic/static SDK builds [проверены](UNICODE_EMBEDDED_RESTORE_RU.md) | CLI/target gates пройдены; hardware execution отдельно, не выдаётся за SDK compile |
| Debug/tooling | Unicode source maps/probes, TCP locals и scope cleanup; imported breakpoints и five-worker [smoke](UNICODE_DEBUG_MAPS_RU.md) | Полный CLI/TUI gate и docs synchronization пройдены; native C stepping не заявляется |
| Архитектура lowering | Shared runtimes и модульные adapters; byte-Text owners/helpers исключены из default source, reference API явно отделён; [очистка и проверки](UNICODE_RUNTIME_CLEANUP_RU.md) | Integration gate runtime consumers пройден, без fallback |
| Документация/примеры | Каталог/HTML; все 19 benchmarks проходят default CLI/format и Windows/WSL smoke; реальные Windows/Linux package/install [проверены](UNICODE_PACKAGE_GATE_RU.md) | Maintained projects/tutorial/Memory и RU/EN synchronization пройдены |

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

Статус общей цели: **локальное восстановление и интеграция завершены**.
[Финальная сверка](UNICODE_FINAL_INTEGRATION_RU.md) фиксирует полный compiler
pass, повторный CLI pass, проверки изменённых примеров и границы evidence.
Это не публикация релиза, не статус удалённого CI и не испытания на плате.
Calendar/full algebra, streams, async enterprise runtime,
новые graphics domains и прочие согласованные future ideas не добавляются сюда.
