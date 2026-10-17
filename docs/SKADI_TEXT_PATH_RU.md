# Text: поиск, части строки и замена

`Text` хранит проверенный UTF-8. Для путей ОС есть отдельная страница [Path](paths.md).
Начните с [основ языка](language-basics.md).

## Создание и вывод

```skadi
new Text name = "Ada"
new Text greeting = concat("Hello, ", name)
output(greeting)
```

`concat` создаёт текстовое значение. Для вывода нескольких значений их можно
передать напрямую в `output`, задавая пробелы явно.

## Длина, поиск и часть текста

```skadi
new Text full = "Skadi language"
new Int size = len(full)
new Bool found = contains(full, "language")
new Int at = find(full, "language")
new Text part = slice(full, 0, 5)
output(part) // Skadi
```

| Операция | Результат |
|---|---|
| `len(text)` | Число Unicode scalar values |
| `byte_len(text)` | Число байтов UTF-8, включая NUL внутри текста |
| `contains(text, needle)` | Есть ли подстрока |
| `find(text, needle)` | Символьная позиция первого совпадения, либо `-1` |
| `slice(text, start, end)` | Часть текста от start до end, не включая end |
| `text[index]` | Один `Symbol`; за границей диагностируемая ошибка |

## UTF-8 и байты

Текущий CLI использует проверенный UTF-8 Text. `len("Пр")` равно 2,
`byte_len("Пр")` равно 4; индекс и slice не разрезают кодировку символа.
Символ здесь — Unicode scalar value, не grapheme cluster: `e` и combining mark
считаются двумя символами. NUL является обычным содержимым, не концом Text.
Path сохраняет байтовое представление ОС; scalar Text-операции к нему неприменимы.
Legacy reference compiler сохраняет байтовую модель только для внутренних tests.

## Разбиение, объединение и Symbol

```skadi
new Text List parts = split("Я||中🙂", "|") on error { return 1 }
output(join(parts, " / "))
new Symbol mark = symbol_from_code(9733) on error { return 2 }
output(symbol_text(mark), " code=", symbol_code(mark))
mark = symbol_from_text("ab") on error { output("expected one scalar") }
```

Split сохраняет пустые поля; пустой разделитель является ошибкой. Join вставляет
разделитель только между элементами и разрешает пустой разделитель.
`symbol_from_text` требует ровно один scalar, `symbol_from_code` — допустимый
код без суррогатов. Ошибка assignment сохраняет прежний Symbol. `symbol_code`
возвращает `u32`, `symbol_text` создаёт Text. Неявной конверсии переменных нет.
Join/SymbolText используют обычные allocation/Memory boundaries, не прямой `on error`.

## Заменить совпадения

```skadi
output(replace("aaaaa", "aa", "X")) // XXa
output(replace("Я🙂", "", "|")) // |Я|🙂|
```

`replace(text, needle, replacement)` заменяет все неперекрывающиеся совпадения
и возвращает самостоятельный Text. Исходный текст не меняется. Пустой needle
означает вставку между scalars и по краям. Поиск точный, без неявного изменения
регистра и Unicode-нормализации; пустой needle для find совпадает в позиции 0.
Slice нормализует границы в [0, len], а обратный интервал даёт пустой Text.

Подробности отдельных границ:

- [Symbol и Char](symbols.md) — индекс, обход и явные преобразования.
- [Text и UTF-8-байты](text-bytes.md) — text_bytes и проверяемый text_from_utf8.
- [Path](paths.md) — байты ОС и файловые пути.

## Значение и оригинал

Обычное текстовое значение самостоятельно: замена исходной переменной не должна
изменять уже сохранённое значение. Содержимое Text неизменяемо; присваивание
заменяет значение переменной. `constant` запрещает такую замену.
`view` даёт чтение оригинала, `edit` — изменение исходной переменной на время вызова.
Эти формы разобраны в [владении](ownership.md). Размещение в регионе добавляет
правила времени жизни из [Memory](memory.md).

## Следующие темы

- [Списки](lists.md) — коллекции текста и других значений.
- [I/O и файлы](io-files.md) — чтение, запись и операции с путями.
- [Внутренние заметки хранения](../internal/value-storage.md) — стоимость операций и устройство snapshots.
