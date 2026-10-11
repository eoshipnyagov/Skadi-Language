# Codegen: восстановление времени и размеров

Checkpoint: 2026-10-12. Продолжение восстановления уже реализованного языка
в default Unicode backend. Новые единицы, календарь или runtime-модель не добавлены.

## Подключённая поверхность

| Участок | Контракт |
| --- | --- |
| Представление | Time/Duration/ByteSize — nominal types поверх signed i64 |
| Duration literals | ns/us/ms/s/min/h, целая magnitude, parser проверяет диапазон |
| ByteSize literals | b/kb/mb/gb/tb, бинарные множители, проверяемый i64 диапазон |
| Time | now, elapsed, сравнения; Time +/- Duration, Duration + Time, Time - Time |
| Duration/ByteSize | +/- своих типов; integer scale/division; ratio двух величин -> Float |
| Sleep | sleep/delay(Duration) -> Int; nonpositive duration возвращает 0 сразу |
| Extraction | as_nanoseconds(Duration), as_bytes(ByteSize) -> i64, не configured Int |
| ABI | Values, value/view/edit parameters, results, fields/methods, Task captures/results |
| Memory | Dynamic capacity expression ByteSize; on error при невалидной capacity/OOM |
| Composition | Duration expressions для Task/Channel timeouts; Text и Memory placement |

Никакого implicit Int -> unit, смешивания units, float-масштабирования или
скрытого output formatting. Для вывода Duration/ByteSize нужно явное extraction;
Time предназначен для deadline, сравнения и измерения разностей.

## Переиспользование и границы

AST adapter расположен в `unicode_lowering/units.rs`. Arithmetic вызывает
shared checked i64 helpers, clocks/sleep — существующий `runtime_time.rs`.
Нет дублирования системных clock implementations или нового Text ABI.
Time helpers подключаются только при actual clock/sleep calls; extraction и
обычная unit arithmetic не требуют их, heap allocation или Text scans.

Для unsigned factor/divisor небольшой shared adapter работает с безопасной
модульной величиной signed operand, затем вызывает прежние checked u64 helpers
и проверяет signed result. Он не сужает большой u64 до отрицательного int64_t:
0ns * UINT64_MAX допустимо, 1ns * UINT64_MAX даёт SC-RT-350, а деление малого
signed значения на огромный unsigned divisor даёт 0. INT64_MIN обрабатывается
без опасного abs/neg. Signed division округляет к нулю.

Переполнение unit arithmetic и integer division by zero — fatal SC-RT-350,
не on error. Ratio использует Float/IEEE: zero denominator может дать NaN/Inf.
Negative ByteSize допустим как промежуточная разность, но не capacity Memory.
Elapsed проверяет overflow перед subtraction: SC-RT-320; future start/clocks
moving backwards по-прежнему дают 0. Это safety-правка shared desktop/ESP-IDF
runtime, поэтому изменены только два соответствующих baseline fingerprints.

Dynamic Memory сначала вычисляет size один раз и проверяет >0 и size_t range,
потом вызывает тот же allocator. Handler получает обычный memory failure flow;
прежние Text owners и context восстанавливаются. Region storage изначально
нулевой, scope cleanup безопасен и после failed initialization. Это не делает
такой регион успешно выделенным: после failure следует выбрать recovery path,
а не считать capacity пригодной для placement.

## Проверки и оставшиеся участки

`tests/unicode_unit_sources.rs`: 14 targeted tests на Windows GCC O0/O2 и
Linux GCC 12 ASan/UBSan/leak detection. Проверяются existing builtin inventory,
все единицы и i64 limits, ratios, signed/unsigned scale, nominal rejection,
record/borrow/Task ABI, computed timeouts, configured Int profiles, metadata
cost и Memory init recovery/OOM. Heap/frames/readers/placement counters проверяют
успешные пути. Elapsed overflow test задаёт крайний finished_at детерминированно,
не ждёт многолетнего clock uptime.

[CLI-пример](../../examples/unicode-units/README.md) выполняет check/build/run
и quick-run. Полный language suite и HTML build — отдельный release gate.

Не закрыты: numeric/unit Lists и Channels, memory.child/static source adapters,
остальная vector algebra, Symbol conversions, C ABI, interrupts, embedded
targets и debugger. Следующий блок — scalar/vector operations и container
adapters с прежними ownership guarantees; join/replace остаются в текстовой очереди.

Итог проверок: 9 lib tests, 14 новых unit tests, 79 соседних parser/semantic/
numeric/container/recovery/Task tests и 9 CLI gates прошли. В WSL прошли 28
unit/recovery tests под ASan/UBSan с leak detection. Clippy -D warnings,
docs consistency и 3 Unicode doc-link checks чистые. Пример приведён formatter
к каноническому виду; установленный CLI пересобран. Full suite и HTML build
не запускались.
