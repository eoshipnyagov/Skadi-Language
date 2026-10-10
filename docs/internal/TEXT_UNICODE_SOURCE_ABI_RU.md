# Unicode Text: первый source/ABI slice

Дата: 2026-10-10. Внутренний checkpoint; CLI/default compiler не переключены.

## Назначение

Предыдущие checkpoints проверяли новые carriers непосредственными вызовами C.
Теперь `transpile_unicode_carrier_slice` принимает обычный Skadi AST, выполняет
тот же semantic/codegen preflight и генерирует реальные функции, expressions и
cleanup на новом представлении. Точка входа скрыта из справки Rust API и нужна
разработке; нового CLI флага или второго пользовательского типа Text нет.

`src/codegen/unicode_lowering.rs` является временным source-level участком
миграции, не отдельной обещанной реализацией языка. Он переиспользует текущие
name lowering, numeric runtime, Memory, Unicode codec/carriers и guards.
До переноса всех surfaces основная эмиссия остается прежней. Нельзя считать
неподдержанную форму готовой только потому, что соответствующий C helper есть.

## Поддержанный участок

- Text declarations, assignment, literals, value copies и свежие результаты.
- Обычные функции, Text value/view/edit параметры, Text/Int/Bool результаты.
- Int/Bool arguments и default Int параметры; main с Int или без returns.
- Последовательные nested calls, concat, len, output, сравнения Text.
- Базовая checked Int арифметика, if, while, lexical blocks и ранние return.
- Dynamic Memory с literal capacity, placement без on error, clear.

Unsupported forms явно дают `SC-CG-301`; неподдержанные target/debug варианты
дают `SC-CG-303`. В данный slice не входят Path, контейнеры, struct/methods,
Task/Channel, файловые producers/input, danger/on error, move, индексатор,
slice/find и остальная builtin surface. Нет silent fallback на legacy carrier.
Debug source map этот development entrypoint пока не формирует.

### Важная семантическая граница

Это перенос физического carrier и ABI, **не включение финального Unicode API**.
`len` намеренно возвращает byte length: `len("Я") == 2`. Такой выбор соответствует
текущему frontend и не создает неявного смешения byte/scalar позиций.
Scalar index/iteration/len и будущий byte_len переключаются отдельным общим rollout.
Новый source-путь проверяет UTF-8 литералы и сохраняет NUL/explicit lengths;
эти возможности пока не объявляются работающими через установленный skadi-cli.

## ABI и владение

| Surface | C carrier | Правило |
| --- | --- | --- |
| Mutable/local Text binding | SkUnicodeTextBinding | Value owner, allocator/region и borrowed flag |
| Text value parameter | SkUnicodeTextArgument | Captured immutable snapshot + scoped guard |
| Text view parameter | const SkUnicodeTextBinding pointer | Читает binding, не владеет им |
| Text edit parameter | SkUnicodeTextBinding pointer | Rebinding сохраняет allocator назначения |
| Text result | SkUnicodeTextBinding out pointer | Передает owner и allocator, не bare char pointer |
| Internal function status | bool | Ошибка allocation проходит вверх; out коммитится только при успехе |

Status/out — внутренняя техника error unwind, не добавление `danger` к обычной
функции и не новый публичный C ABI. Source-level external fn/Text ABI этим slice
не расширяется. При nested OOM сначала очищается callee, затем caller; diagnostic
печатается после восстановления placement и освобождения owned allocations.
User-defined danger/ErrorCode integration впереди. Numeric fatal diagnostics
по-прежнему идут через существующий numeric runtime, не через новый status channel.

Левый operand/ранний value argument захватывается до последующего вызова,
который может изменить original через edit. Return локального owner переносит
его; borrowed parameter/view/edit result получает самостоятельную копию.
Ephemeral results, lexical locals и reader frames очищаются отдельно в LIFO
порядке. Уникальные C identifiers исключают cleanup не той переменной.

Новая declaration свежего результата сохраняет его allocator identity;
обычная assignment переносит/копирует в allocator уже существующего binding.
В semantic analysis остаются действующие region/provenance правила, даже если
development runtime мог бы технически выполнить более свободную копию.

## Литералы и стоимость

UTF-8 decoding, byte/scalar lengths, ASCII flag и sparse offsets считаются
в Rust при codegen. Emitted static block содержит metadata, native size_t index
и bytes с явной длиной. Литерал не сканируется и не аллоцируется при каждом вызове.
Неверный UTF-8 и длина, не представимая выбранным Int профилем, отклоняются
до C-компиляции. Symbol literal использует тот же escape decoder с отдельной
проверкой ровно одного scalar value; существующая Symbol семантика сохранена.

Literal binding/readonly parameter не владеют static storage; rebinding создает
новое owned значение. Возврат borrowed значения либо самостоятельная copy могут
выделять память: нулевой allocation обещается чтению, не всем операциям с Text.

## Проверки

`tests/unicode_source_lowering.rs` — source-level compile/run coverage Windows
GCC O0/O2 и Linux GCC с ASan/UBSan и leak detection:

- value snapshot + edit original, readonly view, owned returns и последующее rebinding;
- static UTF-8 литералы, включая native sparse offsets, и Int profile bounds;
- повторные read-only вызовы при полностью запрещенном carrier allocator;
- точные stdout bytes с embedded NUL после функции, не только строки до NUL;
- early return из placement, восстановление active region и последующий clear;
- left-to-right captures при nested edit, вложенные lexical scopes;
- injected OOM во вложенном вызове с очисткой caller allocations;
- явные unsupported gates и неизменность основного char-pointer lowering.

Пример test seam:

```skadi
fn keep(Text snapshot, edit Text original) returns Text {
    original = concat("new", " value")
    return snapshot
}
new Text original = concat("old", " value")
new Text saved = keep(original, edit original)
output(saved, "|", original)
```

Expected output: `old value|new value`. Это исходный язык, не вручную написанный
C harness. Для включения в обычный workflow еще нужны container/struct/payload
lowering, Path boundaries, producers, fallible calls, единый scalar API rollout,
полный e2e gate и синхронизация пользовательских docs/tooling.
