# Codegen: механический перенос общего runtime

Checkpoint: 2026-10-11. Архитектурный шаг без изменения языка, ABI или emitted C.
Новые Text APIs временно отложены: приоритет переиспользования готового кода
и восстановления уже реализованной поверхности через единый будущий lowering.

## Что перенесено

Из `src/codegen/c.rs` вынесены около 2400 строк готовых emitter functions:

| Модуль | Содержимое |
| --- | --- |
| `runtime_numbers.rs` | Checked numeric, math, wrapping и bit helpers |
| `runtime_vectors.rs` | Vec2/3/4 declarations и операции |
| `runtime_time.rs` | Monotonic time, delay/sleep, desktop и ESP-IDF |
| `runtime_memory.rs` | Allocation, placement, thread-local support и reader helpers |
| `runtime_tasks.rs` | Desktop и ESP-IDF Task runtime |
| `runtime_channels.rs` | Channel runtime, включая Unicode desktop leases |
| `runtime_interrupts.rs` | Desktop и ESP-IDF interrupt runtime |
| `runtime_visual.rs` | Software Canvas, Input structures и Window presenter |

Функции перенесены, а не заново реализованы. Из старого файла удалены исходные
блоки; оба lowering вызывают общие модули. Третьего backend, fallback или новой
публичной library API не появилось. Порядок включения C helpers сохранен.

## Что этим не восстановлено

Наличие общего runtime не означает поддержку всех его операций в Unicode AST
lowering. Например, math helper уже существует, но соответствующий вызов нужно
соединить с type inference, argument evaluation и результатом нового lowering.
Unsupported gates остаются явными; перенос файлов не объявляет их закрытыми.

`CodegenState` старого маршрута и `Lowerer/Value/Type` нового пока различаются.
Вызовы/returns, cleanup и Text ABI нельзя подменять слепой вставкой старых AST
веток. Это требует адаптации к текущему контексту, но не переписывания алгоритмов.

Memory runtime пока включает `texts::RUNTIME`: там остаются общие allocation/
reader helpers и legacy Text compatibility. Этот шаг не удаляет их преждевременно.
Следующий отдельный шаг должен отделить действительно общие primitives от
старого Text API перед окончательным удалением legacy маршрута.

## Контроль переноса и следующие шаги

Перед перемещением сняты 23 пары length/FNV-1a fingerprint emitted C: Int8/16/32/64,
math/bits/wrapping, vector variants, Memory/TLS, Task/Channel, time, interrupts,
Canvas/Window, desktop/ESP-IDF и Unicode channel leases. Они закреплены в
`runtime_baseline_tests.rs`; после перемещения все fingerprints совпадают.
Это контроль emitted source, не performance benchmark и не hardware acceptance.

Дальше:

1. Вынести модели и ветки нового lowering по ответственности, не создавая второй
   набор реализаций runtime.
2. Переносить готовые AST operations блоками, начиная с чисел/math, с адаптацией
   к текущему typed value/argument/cleanup контексту.
3. Переводить прежние feature tests на новый маршрут и сохранять явные gates там,
   где соединение еще не выполнено.
4. После восстановления покрытия удалить старые Text-specific части и второй
   маршрут. Не поддерживать два полноценных compiler backend бессрочно.

Полный language suite на каждый механический шаг не требуется; используются
fingerprints, focused frontend/codegen/e2e checks, CLI gates и native sanitizers.
ESP-IDF checks здесь проверяют generated source, не реальную плату.

Итог проверок: 9 lib tests на Windows/Linux, включая 23 fingerprint variants;
63 focused Windows tests (builtin inventory, runtime dependencies, embedded
codegen, Unicode Task/Memory/Canvas), 50 native Task/Memory/Canvas tests Linux
под ASan/UBSan с leak detection и 7 CLI integration tests прошли. Clippy с
-D warnings и docs consistency/link checks чистые. Полный integration suite
и HTML build не запускались; установленный CLI не менялся, поскольку emitted C
и публичная поверхность этого checkpoint прежние.

Следующий checkpoint 2026-10-12 уже подключает scalar integers/f64/Angle,
математику, checked casts, bits и wrapping к этим модулям. Pure literal/bounds
helpers вынесены в `numeric_support.rs`, Unicode AST adapter — в отдельный
`unicode_lowering/numbers.rs`. [Scope и проверки](CODEGEN_NUMERIC_RESTORE_RU.md).
