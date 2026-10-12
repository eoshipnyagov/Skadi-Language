# Text: подключение базового символьного API

Checkpoint: 2026-10-11. Применяется к Unicode backend, используемому CLI/TUI.
Legacy Rust reference backend сохраняет прежний byte-oriented len/index/iterate;
новый byte_len там использует существующий байтовый length lowering.

## Подключенная поверхность

| Форма | Семантика | Стоимость |
| --- | --- | --- |
| `len(text)` | Int, количество Unicode scalar values | O(1), сохраненные metadata |
| `byte_len(text)` | Int, UTF-8 bytes, включая NUL | O(1), сохраненные metadata |
| `text[i]` | Symbol; negative/out-of-range — SC-RT-355 | ASCII O(1); остальные не более 64 decode |
| `iterate text as item` | Symbol, неизменяемый snapshot на входе | O(n), один decode на scalar |
| `slice(text,a,b)` | Owned Text; границы clamp в [0,len], b<a — empty | До 63 пропусков + линейная работа по результату |

Byte_len(Path) и len(Path) читают известную байтовую длину. Path не принимается
в scalar slice/concat/find/contains. Byte_len(List) отклоняется семантически.
Обычный len(List) по-прежнему считает элементы.

Symbol хранится как uint32_t с гарантией допустимого scalar. Подключены
contextual one-scalar literals, value/view/edit ABI, результаты функций,
record fields, сравнения и UTF-8 output через stack buffer из четырех байтов.
Переменный Text/Char/Int не преобразуется в Symbol неявно.
Task/Channel(Symbol) подключены следующим concurrency checkpoint;
Symbol List остаётся gated. Явные code/text conversions подключены
[checkpoint join/Symbol](TEXT_UNICODE_JOIN_SYMBOLS_RU.md).

## Владение и ошибки

Индекс и slice захватывают read guard до вычисления границ, поэтому вызов,
меняющий исходный Text внутри index/bounds, не инвалидирует начальный snapshot.
Iterate сохраняет producer и guard до выхода из всего цикла, включая break,
continue, return и failure unwind. Замена Text или List slot не меняет обход.
Это отдельный контракт Text: List iteration сохраняет прежнюю live-length модель.

Slice создает owned результат, не substring view. Fresh declaration сохраняет
allocator производителя; присваивание в существующий Text сохраняет allocator
назначения. Поэтому сохранение результата из региона для использования после
clear требует копирования в heap binding, а не только нового имени переменной.

Bounds failure — ошибка программирования, не danger/user error и не timeout;
обычный on error не перехватывает ее. Перед завершением освобождаются owners,
guards и temp frames. NUL не используется как признак неудачного индекса.

## Проверки

`tests/unicode_scalar_sources.rs` проверяет mixed UTF-8/NUL/combining marks,
индексацию locals/parameters/fields/list values, Symbol ABI, нормализацию slice,
изменение исходника при вычислении границ и в обходе, nested loops/exit cleanup,
region copy/clear, negative/out-of-range/empty index и semantic rejection.

Размерные cost checks при O0/O2 инструментируют generated C: последовательный
обход декодирует ровно n scalars без payload allocation; 100 index reads
декодируют не более 6400 scalars независимо от длины исходника; срез двух
символов из строк до 8192 scalars делает не более 66 decode, одну payload
allocation и не вызывает measure/strlen. Это deterministic operation counts,
не wall-clock benchmark и не гарантия времени OS/allocator.

CLI integration проверяет check/run/quick-run с тем же scalar контрактом.
Соседние Unicode suites сохраняют I/O/Task/Channel/Canvas/ownership coverage;
старые byte-length assertions обновлены, а сообщения, обещающие bytes, используют
byte_len. Полный language suite на каждый такой участок не запускается.

Итог checkpoint: 171 targeted Unicode/Canvas cases и 5 builtin inventory/e2e
checks на Windows; 48 Scalar/Task/Channel cases с Linux ASan/UBSan и leak
detection; 7 CLI integration cases и 6 syntax/docs-link checks прошли.
Core Clippy с -D warnings чистый. Release CLI пересобран и установлен локально;
unicode-text и five-worker pipeline проверены через установленный skadi quick-run.

Find/contains подключены следующим [search checkpoint](TEXT_UNICODE_SEARCH_RU.md).
Split подключен следующим [checkpoint](TEXT_UNICODE_SPLIT_RU.md).
Join и явные Symbol conversions подключены следующим [checkpoint](TEXT_UNICODE_JOIN_SYMBOLS_RU.md).
Остались replace, byte conversions и другие type/builtin
surfaces. Они не подменяются legacy lowering.
