# Text: checked split

Checkpoint: 2026-10-11. Реализовано в Unicode backend CLI/TUI, без legacy fallback.
Нового синтаксиса нет: split является builtin call без imports.

## API

`split(Text text, Text separator)` возвращает **Text List**.
Typed declaration требует terminating handler, assignment сохраняет прежний
список при failure; результат можно также игнорировать с on error.

```skadi
new Text List fields = split("a,,b,", ",") on error { return 1 }
// ["a", "", "b", ""]
fields = split("Я\0中🙂", "\0") on error { output("failed") }
// ["Я", "中🙂"]
```

Правила:

- Сохраняются leading/trailing/consecutive empty fields.
- Empty Text с nonempty separator дает [""].
- Empty separator — recoverable error, не разбиение на символы и не пустой успех.
- Exact nonoverlapping matches, без normalization, case folding или trim.
- Separator длиннее input или отсутствующий separator дает один полный field.
- Inputs — Text, без неявных Path/Symbol/Char/numeric conversions.
- Allocation failure и превышение configured Int/List length limit также требуют on error.
- Новые fields самостоятельны; source rebind/drop не меняет их. Обычное
  копирование/изменение/индексация/итерация/pop работают по контракту Text List.
- Новый builtin не поддерживается frozen legacy reference frontend; inventory
  tests проверяют его через Unicode route, не подменяют другой ABI.

## Runtime и стоимость

`unicode_text_split.c` использует подготовленный Two-Way matcher. Separator
подготавливается один раз; первый проход считает fields и проверяет List limit,
второй строит результат. Два прохода выбраны сознательно: точный vector allocation
без geometric growth и без накопления discarded buffers в Memory.

Общая работа O(input bytes + separator bytes + field count), включая подготовку,
поиск, metadata и копирование output. Дополнительное scratch space O(1), кроме
самого результата. На heap выделяется один vector и один payload block на каждый
nonempty field; empty field не имеет payload allocation. Fields строятся прямо
в финальных immutable List slots, без temporary Text -> List clone.

Новые UTF-8 metadata и relative checkpoints строятся из validated span boundaries.
Нет повторного measure/decode/strlen или full-source scans для каждого field.
Source read guards создаются до вычисления separator; late rebind input/List
slot не инвалидирует первоначальный snapshot.

Результат использует current allocator. Fresh declaration сохраняет allocator
производителя; assignment в существующий binding сохраняет allocator назначения.
Region-backed failed construction не откатывает bump allocations: это прежний
контракт Memory. On error очищает failed flag; clear/scope cleanup освобождают
backing. Heap partial construction освобождает каждый уже созданный slot/vector.

## Проверки

`tests/unicode_split_sources.rs`: Unicode/NUL, empty/missing/overlapping separator,
empty fields, scalar metadata/checkpoints, value/list copies и pop, borrowed
inputs/late edits, region copy/clear, Task workers, ignored results/handler exits,
typed/arity/context rejection и scoped Unicode policy.

Failure injection проверяет каждую allocation позиции vector/трех payloads,
preservation прежнего target и heap cleanup. Int8 limit проверен на 127 успешных
fields и 128 отклоненных. Oracle сравнивает fields и scalar metadata с Rust split
на 256 seeded mixed-UTF-8 samples и длинных полях; index сверяется с последовательным
codec, чтобы обнаружить неверные relative checkpoints.

Cost checks 1/64/1024/8192 fields запрещают повторную validation/decode,
фиксируют одну подготовку separator и ровно один vector плюс nonempty payloads.
Отдельные near-match checks ограничивают comparisons линейной функцией размера.
Все native случаи проверяются при O0/O2; CLI gate использует split с NUL и recovery.

Итог checkpoint: 17 split tests Windows и Linux ASan/UBSan с leak detection,
15 search tests на обеих платформах после shared matcher refactor, 18 native Memory
и 14 recovery tests Windows, 5 builtin inventory/behavior tests и 7 CLI integration
tests прошли. Clippy с -D warnings, syntax/docs consistency checks чистые.
Полный language suite и HTML build не запускались.

Join и явные Symbol conversions подключены следующим
[checkpoint](TEXT_UNICODE_JOIN_SYMBOLS_RU.md); replace и byte conversions остаются.
