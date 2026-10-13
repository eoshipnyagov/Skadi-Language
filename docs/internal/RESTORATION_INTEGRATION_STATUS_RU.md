# Восстановление и интеграция: критерии завершения

Текущая цель: завершить перенос реализованной поверхности на Unicode backend
и интеграцию в CLI, не подменять её несколькими успешно перенесёнными функциями.
Дата сверки: 2026-10-14. Источники: журнал Unicode migration, действующие
контракты, explicit codegen gates и frontend/native/CLI tests.

## Поверхности и необходимое доказательство

| Участок | Текущее evidence | Осталось до общей приёмки |
| --- | --- | --- |
| Text/Symbol | Scalar API, search/split/join/replace, Symbol conversions и UTF-8 bytes; composition/error/cost tests | Общая release integration и отсутствие противоречивых текущих обещаний |
| Контейнеры | Text/Path, scalar/POD, struct/nested/nominal/Input Lists; independent Task/Channel snapshots и qualified field lvalues; [контракт и проверки](UNICODE_AGGREGATE_LISTS_RU.md) | Общий gate maintained programs и container composition |
| Управление потоком и nominal types | If/while/iterate/loop, danger/ErrorCode; общие label/tag и when/is; local fn/struct и explicit foreign resource ownership | Общий integration gate и сверка остальных source ownership forms |
| Memory | Dynamic/child/static source lowering, on error и aligned static buffer; provenance/clear и allocator restoration; [проверки](UNICODE_MEMORY_REGIONS_RU.md) | Общий gate и target-specific compile evidence после восстановления embedded source lowering |
| Canvas | Software drawing/text и Windows presenter; Input/MouseInput/ButtonState/Key/MouseButton, Lists/Task/Channel; headless и реальный Win32 delivery [проверены](UNICODE_CANVAS_INPUT_RU.md) | Общий maintained example gate; POSIX GUI не заявляется этим восстановлением |
| C ABI и пакеты | External scalar/danger/struct/resource/Buffer source, foreign value snapshots; native manifest compile/run и [проверки](UNICODE_C_ABI_RESTORE_RU.md) | Final gate packages/targets/showcases; C code остаётся trusted boundary |
| Embedded/Interrupt | Host periodic/ISR-safe try_send, leases/shutdown; ESP-IDF app_main/GPIO/static Task/Channel source и реальные dynamic/static SDK builds [проверены](UNICODE_EMBEDDED_RESTORE_RU.md) | Final CLI/showcase target gate; hardware execution отдельно, не выдается за SDK compile |
| Debug/tooling | Unicode source maps/probes, TCP locals и scope cleanup; imported breakpoints и five-worker [smoke](UNICODE_DEBUG_MAPS_RU.md) | Полный CLI/TUI gate и docs synchronization; native C stepping не заявляется |
| Архитектура lowering | Shared runtimes и модульные adapters; byte-Text owners/helpers исключены из default source, reference API явно отделён; [очистка и проверки](UNICODE_RUNTIME_CLEANUP_RU.md) | Общий integration gate всех runtime consumers, без fallback |
| Документация/примеры | Rollout/status/контракты, каталог/HTML; все 19 benchmarks проходят default CLI, Windows/WSL smoke и canonical format [проверены](UNICODE_SHOWCASE_GATE_RU.md) | Остальные maintained projects, окончательная RU/EN synchronization и package/install gate |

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
