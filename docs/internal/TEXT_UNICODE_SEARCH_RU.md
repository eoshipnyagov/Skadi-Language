# Text: Unicode find и contains

Checkpoint: 2026-10-11. Подключено к Unicode backend CLI/TUI; legacy Rust
reference backend не изменен. Синтаксис прежний, imports не нужны.

## Пользовательский контракт

- `find(Text text, Text needle)` возвращает Int: первую scalar position либо -1.
- `contains(Text text, Text needle)` возвращает Bool по тому же поиску.
- Empty needle: find равен 0, contains равен true, в том числе для empty Text.
- NUL является обычными данными; поиск не останавливается на нулевом байте.
- Нет Unicode-нормализации, case folding или grapheme interpretation.
- Path/Symbol/Char/numbers не приводятся в Text неявно; неверная arity/type
  диагностируется frontend. Сами операции не требуют on error.

```skadi
new Text text = "Я\0中🙂"
new Text needle = "中🙂"
new Int at = find(text, needle) // 2
if at >= 0 { output(slice(text, at, at + len(needle))) }
```

## Runtime и стоимость

`unicode_text_search.c` реализует Two-Way поиск по encoded bytes. Strict UTF-8
needle начинается и заканчивается на scalar boundary, поэтому полное byte
совпадение также соответствует scalar substring. Kernel принимает lengths,
не C strings, и возвращает byte offset/SIZE_MAX. Подготовка needle хранит только
cut/period/remembered suffix; нет prefix table, VLA, heap allocation или Text copy.

Общий поиск имеет O(n+m) работу в bytes и O(1) scratch space. Повторяющиеся
patterns не превращают его в O(n*m). Contains заканчивает на boolean результате.
Find преобразует найденный byte offset в scalar position только один раз:
ASCII offset уже готов, иначе выполняется binary search по stored checkpoints и
просмотр не более 63 scalars от ближайшего checkpoint (до 252 UTF-8 bytes).
Нет full-prefix rescan и повторной validation/decoding. Результат укладывается
в configured Int, поскольку размеры Text ограничены этим профилем при создании.

Read guards сохраняют оба аргумента; guard текста создается до вычисления needle.
Поэтому `find(text, change(edit text))` ищет в первоначальном snapshot. У списка
также удерживается исходный slot. Producer expressions могут отдельно выделять
память/завершиться ошибкой; обещание no-allocation относится к самому поиску,
не к произвольному коду, вычисляющему аргументы.

Алгоритмическая основа: [Two-Way, Crochemore–Perrin](https://igm.univ-mlv.fr/~lecroq/string/node26.html).
Наш kernel без дополнительных heuristic shift tables; для сверки инвариантов
использован [CPython fastsearch](https://github.com/python/cpython/blob/3.12/Objects/stringlib/fastsearch.h).

## Проверки

`tests/unicode_search_sources.rs` проверяет source API, NUL/empty/not found,
first/overlapping/end matches, отсутствие normalization/case folding,
find -> slice/index, short-circuit, borrowed/owned/list arguments, late edits,
Task capture, configured Int8/16/32/64 и coded semantic rejection.

Native byte kernel сравнивается с независимым naive oracle на 396880 парах
коротких строк над тремя byte values и 30000 seeded samples с exact-sized
heap buffers. UTF-8 результаты сравниваются с Rust oracle на 512 mixed-scalar
samples и checkpoint boundaries 63/64/65/127/128/129/4096.

Cost probes на размерах 64/1024/8192 ограничивают число byte comparisons
линейной функцией n+m, запрещают allocator/decode и отдельно проверяют bounded
byte-to-scalar conversion. Это operation counts при O0/O2, не timing benchmark.
CLI smoke использует `find -> slice` и contains через check/run/quick-run.

Проверки checkpoint: 15 search tests Windows O0/O2 и Linux ASan/UBSan с leak
detection, 15 scalar/10 source/18 native Memory tests Windows, 7 CLI integration
tests, Clippy с -D warnings и docs consistency/link checks прошли. Release CLI
пересобран и установлен локально; обновленный unicode-text example запущен через
установленный skadi quick-run. Полный language suite и HTML build не запускались.

Split подключен следующим [checkpoint](TEXT_UNICODE_SPLIT_RU.md), используя
одну подготовку separator и этот же kernel для обоих проходов.
Остались join/replace и явные Symbol conversions; legacy fallback не добавлен.
