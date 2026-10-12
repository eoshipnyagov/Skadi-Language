# Unicode Text: join и явные преобразования Symbol

Checkpoint 2026-10-12. Подключено к Unicode backend CLI/TUI, без legacy fallback.
Нового синтаксиса нет: обычные builtin calls без imports.

## API

| Форма | Результат | Ошибки и стоимость |
| --- | --- | --- |
| `join(Text List parts, Text separator)` | Owned Text | Обычная операция, как concat; O(n + output bytes) |
| `symbol_text(Symbol value)` | Text из одного scalar | До четырёх UTF-8 байтов; одно выделение payload |
| `symbol_code(Symbol value)` | u32 | O(1), без выделения |
| `symbol_from_text(Text value)` | Symbol, danger | Ровно один scalar; O(1), без выделения |
| `symbol_from_code(integer value)` | Symbol, danger | Int/i8..i64/u8..u64; O(1), без выделения |

`join([], separator)` и `join([""], separator)` возвращают пустой Text.
Разделитель вставляется только между элементами; пустой разделитель разрешён.
Пустые поля и NUL сохраняются. Результат самостоятельный; изменение исходного
списка или разделителя его не меняет. Path List и неявная конверсия других
типов в Text не поддерживаются.

Join не превращается в danger только из-за allocation/profile failure:
используется существующая Memory/placement/danger error boundary, как concat.
Прямой `join(...) on error` запрещён. Для локального recovery оберните его
в danger-функцию или используйте placement handler. При ошибке helper сохраняет
прежний target; внешние эффекты вычисления аргументов не откатываются.

Symbol — Unicode scalar value, не байт, не grapheme cluster. U+0000 допустим;
пустой Text и `e` + combining mark не являются одним Symbol. Surrogates,
отрицательные коды и значения выше U+10FFFF отклоняются; допустимые noncharacters
не фильтруются. Проверка u64 идёт до сужения в uint32_t, без modulo conversion.

Typed declaration checked conversions требует завершающий handler; assignment
сохраняет прежний Symbol при failure. Возможен ignored checked call с `on error`.
Обычная переменная Text/Path/Char/число не становится Symbol неявно. Литерал
в expected Symbol context должен содержать ровно один scalar. Числовые литералы
явной checked conversion проверяются без platform Int narrowing, как в numeric
casts. Для переменных с большими кодами используйте `u32`/`u64`.

```skadi
new Text List parts = split("Я||中🙂", "|") on error { return 1 }
new Text message = join(parts, " / ")
new Symbol mark = symbol_from_code(9733) on error { return 2 }
output(symbol_text(mark), ": ", message)
mark = symbol_from_text("ab") on error { output("expected one scalar") }
output(symbol_code(mark)) // 9733, previous value is preserved
```

## Runtime и снижение скрытой стоимости

`unicode_text_join.c` сначала суммирует сохранённые длины и проверяет сложение,
умножение separator count, configured profile и размер carrier. Второй проход
копирует spans в одно финальное выделение. Списка промежуточных views нет;
payload не перевалидируется и не складывается цепочкой concat.

Sparse checkpoints строятся переносом границ из исходных metadata/indexes.
ASCII spans не декодируются; для каждой non-ASCII границы пропускается не более
63 scalars. Общая работа линейная относительно числа элементов и результата.
Пустой результат не выделяет память. Cross-region assignment может дополнительно
копировать результат, сохраняя allocator существующего назначения.

`unicode_lowering/text.rs` захватывает аргументы слева направо. Обычное чтение
List не создаёт snapshot. Если separator expression содержит editable borrow
или изменяемый receiver, borrowed List сначала получает самостоятельный vector
snapshot O(n). Проверка консервативная: разные formal names могут скрывать alias.
Heap slots удерживаются reference count, региональные payload переиспользуются
в том же регионе; строки не копируются заново. Owned временный List уже имеет
свой array и дополнительного snapshot не требует. Hidden region clear остаётся
запрещённым по контракту [Memory effects](MEMORY_CLEAR_EFFECTS_RU.md).

`unicode_symbols.c` использует существующий scalar codec. SymbolFromText читает
metadata, затем не более одного decode; SymbolCode и Code->Symbol не сканируют
текст. SymbolText кодирует до четырёх байтов и строит обычный carrier.

## Проверки и оставшиеся участки

Активная suite `tests/unicode_join_symbols.rs`: Unicode/NUL/empty fields,
split->join, поздние edits/rebinds через alias и методы, record/borrow/Memory,
OOM/target preservation, Int8..Int64 profiles и overflow, scalar boundaries,
invalid text/code recovery, handler exits и Symbol Task/Channel.

Oracle сверяет bytes, scalar metadata, ASCII flag и каждый индекс на 128 seeded
mixed-UTF-8 samples и длинном boundary case. Cost checks 0/1/64/1024/8192 parts
фиксируют ровно одно result allocation, нулевую повторную validation, один copy
каждого output byte и bounded checkpoint decode. Symbol read conversions не
выделяют память. Новые builtin inventory cases исполняются на Unicode route;
frozen legacy reference отклоняет новые функции явно, а не генерирует старый ABI.

Replace, text_bytes/text_from_utf8, Symbol/Char/record/nested Lists и другие
type surfaces остаются следующими этапами. Полный language release gate
не заменяется этим ограниченным проходом.

Итог: 15 targeted tests Windows O0/O2, 47 selected Scalar/Split/Join/Symbol
tests WSL ASan/UBSan с leak detection, Symbol Task/Channel case под TSan,
13 default CLI gates и 5 builtin inventory/e2e checks зелёные. Соседние
Memory clear/recovery/search suites сохранены. Int8..Int64 cases также проверяют
числовые литералы до narrowing; u64 `2^32 + 65` не превращается в Symbol `A`.

Clippy `-D warnings`, VS Code/Pygments parity и docs-link checks прошли.
HTML strict build исправлен без отключения предупреждений: repo examples имеют
source links, недостающие migration pages зарегистрированы, PowerShell build
останавливается при отказе любого этапа. Пользовательские RU/EN страницы Text/Path
сверены с scalar моделью, а не старой byte reference.

[Запускаемый пример](../../examples/unicode-text-composition/README.md) проверен
через установленный CLI: format --check/check/run/quick-run. Full language suite
не запускался; оставшийся Unicode debug-probe gate не менялся этим проходом.
