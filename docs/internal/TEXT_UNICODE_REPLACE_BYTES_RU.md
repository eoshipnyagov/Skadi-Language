# Unicode Text: replace и UTF-8 bytes

Checkpoint 2026-10-12. Builtins без imports и новых syntax forms; default Unicode
backend, не legacy reference.

| Форма | Результат | Контракт |
| --- | --- | --- |
| `replace(Text, Text, Text)` | Owned Text | Все точные неперекрывающиеся совпадения; обычная allocation/Memory boundary |
| `text_bytes(Text)` | u8 List | Самостоятельный mutable array UTF-8 bytes, без терминатора |
| `text_from_utf8(u8 List)` | Text, danger | Строгая проверка UTF-8, независимый результат; требует on error |

Пустой needle вставляет replacement на каждой scalar границе, включая начало
и конец: `replace("ab", "", "-") == "-a-b-"`. Grapheme clusters не вводятся.
Вставленный текст повторно не ищется; пустой replacement удаляет matches.
NUL сохраняется как содержимое. Отсутствие matches даёт независимый результат.
Аргументы захватываются слева направо до последующих edits/rebinds.

Byte-конверсии не принимают Path, Char/numeric значения или переменные Int List
неявно. Literal List получает expected u8 context, с проверкой диапазона элементов.
Это не reinterpret cast и не shared mutable view Text. Invalid/overlong/truncated
UTF-8, surrogates и значения вне Unicode отклоняются. Assignment сохраняет старый
Text при failure; typed declaration требует завершающего handler.

```skadi
new Text cleaned = replace("Я||中🙂", "|", " / ")
new u8 List bytes = text_bytes(cleaned)
new Text saved = text_from_utf8(bytes) on error { return 1 }
bytes[0] = 65
output(saved) // unchanged
saved = text_from_utf8([255]) on error { output("invalid UTF-8") }
```

## Стоимость и гарантии

Replace использует подготовленный Two-Way matcher: один проход планирует точную
длину, второй строит один финальный block. Нет цепочки concat, substring owners
или повторной полной UTF-8 validation. Sparse checkpoints переносятся из исходных
views; unmatched spans считают scalar boundaries линейно, не сканируют prefix
для каждого match. Empty needle идёт последовательно по уже валидным scalars.
Стоимость O(input bytes + needle bytes + output bytes), scratch O(1).

TextBytes копирует известную байтовую длину в один точный array, без decode.
TextFromUtf8 делает одну полную validation, одно выделение carrier и строит
checkpoints из уже проверенных leading bytes, без второго decode/measure pass.
Пустые результаты не выделяют payload. Cross-region assignment сохраняет
allocator назначения и может дополнительно копировать результат.

OOM/profile/size failure не совершает commit. Region bump allocations не
откатываются; законное clear/reuse и scope cleanup сохраняют прежнюю модель.
Новый parser regression унифицирует nested List/struct arguments для checked
assignment/call с основным expression parser вместо разделения по внутренним commas.

## Приёмка

`unicode_replace_bytes`: Rust replace oracle на 128 seeded samples плюс boundaries,
UTF-8 oracle на валидных strings, всех одно-byte inputs и 256 random byte sequences;
сверяется каждый scalar index. Native O0/O2, NUL/combining marks, OOM preservation,
Int8..Int64, growth limits, recovery exits, fields/borrow/Memory/Task/Channel.
Cost checks 0/1/64/1024/8192 запрещают повторные scans/validation и лишние allocations.
Builtin inventory требует ordinary/boundary/negative observations для всех имён.

Существующие test mutation helpers переименованы из `replace` в `replace_value`,
чтобы не перекрывать новый builtin. Member methods `.replace(...)` не переименованы;
проверяемые memory/lifetime сценарии не отключены и не ослаблены.

Это завершает согласованный набор базовых Text операций, но не всю миграцию.
[Полные критерии восстановления](RESTORATION_INTEGRATION_STATUS_RU.md).

При проверке fields дополнительно обнаружены неполные qualified-lvalue формы:
`record.bytes[i] = ...`, `view record.bytes` и checked assignment прямо в field.
Они восстановлены следующим [qualified places checkpoint](QUALIFIED_PLACES_RU.md),
без silent fallback. Byte-field regression теперь использует прямую indexed
запись, borrow поля и checked field assignment, а не промежуточные bindings.

Итог checkpoint: 14 новых native tests Windows O0/O2; те же cases и 15
join/Symbol tests прошли WSL GCC12 ASan/UBSan с leak detection. Byte Task/Channel
case также прошёл TSan. Parser positive/negative baseline (45 tests), 5 builtin
inventory/e2e checks и 13 default CLI gates зелёные. Selected соседние
container/POD/search/split/ownership/cost suites проверены без отключения cases.
Устаревший legacy shape assertion уточнён по актуальному SkTextArgument ABI;
call guard и запрет eager duplicate остаются проверяемыми.

Clippy -D warnings, VS Code/Pygments parity, docs consistency/link checks и
strict HTML build прошли. Установленный CLI пересобран; расширенный
unicode-text-composition проходит format --check/check/run. Общий compiler/CLI
release gate ещё не запускался и цель восстановления остаётся active.
