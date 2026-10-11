# Codegen: восстановление числовой поверхности

Checkpoint: 2026-10-12. Это подключение уже существующего языка к default Unicode
lowering, не новая математическая модель и не fallback в старый Text ABI.

## Восстановленный scope

| Участок | Поддержка |
| --- | --- |
| Типы | Int, i8/i16/i32/i64, u8/u16/u32/u64, Float/f32/f64, Angle |
| Выражения | Literals, signed negation, checked integer arithmetic, Float/f64 arithmetic, comparisons и integer truthiness |
| ABI | Variables, value/view/edit parameters, returns, record fields/methods, scalar Task captures/results |
| Константы | PI, TAU, E, EPSILON: Float, как в существующем контракте |
| Math | abs/min/max/clamp, floor/ceil/round/sign/trunc/fract, lerp/inverse_lerp/remap/smoothstep, sqrt/root |
| Angle | deg/rad literals, angle algebra, sin/cos/tan, asin/acos/atan/atan2, normalize_angle, deg_to_rad/rad_to_deg/as_radians |
| Classification | is_nan/is_finite/is_infinite |
| Checked conversion | as_i8..as_i64/as_u8..as_u64/as_f32 с on error; as_f64 — widening |
| Fixed operations | bit_* и wrapping_* через существующие helpers |
| Text/List boundaries | Fixed integer indices; signed/unsigned scalar slice bounds |
| Channel capacity | Fixed integer capacity, oversized unsigned отклоняется до signed ABI conversion |

Семантические ограничения не ослаблены: разные fixed integer типы нельзя
неявно смешивать в арифметике/битовых операциях; для этого нужны checked casts.
Константные integer literals получают допустимый контекст fixed operand.
При сравнениях значения разных разрядностей не сужаются; signed отрицательное
значение не превращается в огромное unsigned.

## Переиспользование вместо копий

`runtime_numbers.rs` содержит прежние native algorithms. Оба маршрута используют
один emitter. `numeric_support.rs` содержит механически вынесенные pure literal
rendering и checked conversion bounds; исходные helper bodies удалены из c.rs.
`unicode_lowering/numbers.rs` адаптирует AST к текущим Value/Type/cleanup, а не
реализует ещё один runtime. Старые числовые ветки нового lowering удалены.

Math/bit/wrapping helpers подключаются по фактическому использованию. Numeric
scalar expressions не требуют heap allocation или Text metadata scans.

## Границы и ошибки

F64 literals в double-контексте не округляются промежуточно в Float, включая
отрицательные литералы и соседство с f64 operand. Ordinary Float/f32 остаётся
32-битным. Sin/cos/tan принимают Angle и возвращают Float; расширение результата
через as_f64 не повышает точность самого тригонометрического вычисления.

Checked casts вычисляют аргумент один раз. NaN/Inf, дробная часть и выход за
диапазон дают существующую on error ветку; прежний destination не меняется.
Для f64->i64/u64 верхняя граница исключающая: cast C выполняется только после
проверки, без UB на 2^63/2^64. Integer literals в checked casts не сужаются
сначала к configured Int. Handler cleanup использует общий Unicode failure flow.

Существующая integer arithmetic ошибка остаётся fatal SC-RT-350, неверный
bit index — SC-RT-340. Это не checked failure и не catchable on error; прежний
numeric panic завершает процесс и не обещает Unicode scope unwind.
Math domain errors сохраняют IEEE NaN/Inf contract.

Mixed-integer min/max/clamp возвращают Int, как требует semantic contract:
сначала выбирается значение без signed/unsigned wrap, затем проверяется диапазон
configured Int. Если выбранный результат не помещается, SC-RT-350 вместо
молчаливого сужения. Одинаковые u64 operands сохраняют весь диапазон.

## Проверки и следующие участки

`tests/unicode_numeric_sources.rs` проверяет existing builtin inventory,
fixed limits/overflow, f64 precision, Angle algebra, checked casts и handlers,
record/borrow/Task ABI, indices, evaluation order и Int8/16/32/64 profiles.
Native сценарии запускаются на O0/O2; allocation/frame/readers counters проверяют
успешные пути. Linux ASan/UBSan используется с leak detection. Shared-runtime
fingerprints остаются прежними. CLI gate проверяет project check/build/run и quick-run.

[Запускаемый пример](../../examples/unicode-numeric/README.md).

Не закрыты этим этапом: numeric List/Channel, Symbol containers/conversions,
Time/ByteSize operations, остальная vector algebra, external C ABI, embedded
targets и debugger. Следующий разумный блок — Time/ByteSize, затем контейнерные
и векторные операции, не новый независимый backend. Полный language suite и
HTML build на каждый slice не требуются; release gate остаётся отдельным.

Итог checkpoint: 19 numeric tests Windows GCC O0/O2 и Linux GCC 12
ASan/UBSan с leak detection прошли, как и 18 соседних Task sanitizer tests.
9 lib tests (включая 23 runtime fingerprints), 111 соседних builtin/Canvas/
container/record/control/recovery/scalar/Task tests и 8 CLI integration tests
зелёные. Clippy -D warnings, docs consistency и 3 Unicode doc-link checks прошли.
Полный language suite и HTML build не запускались. CLI пересобран из текущих
исходников; numeric-пример проверяется также установленными командами.
