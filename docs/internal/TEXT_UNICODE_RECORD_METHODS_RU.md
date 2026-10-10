# Unicode Text: методы обычных структур

Дата: 2026-10-11. Development checkpoint, не включение нового Text в CLI.
Проверки используют `transpile_unicode_carrier_slice`; default lowering прежний.

## Поддержанная поверхность

Обычные структуры с Text, Path, Text List, Path List, Int, Bool и вложенными
поддержанными структурами теперь могут иметь методы на новом carrier:

- `my.field`: чтение и замена поля, включая hidden поля внутри собственного метода.
- Вызовы `object.method(...)` и `my.method(...)`, в том числе рекурсивные.
- Value/view/edit параметры поддержанных типов; File borrow/move остается линейным.
- Text, Path, List, struct и scalar результаты с существующим status/out ABI.
- Danger методы, return error, typed declaration/assignment/call с on error.
- Receiver через local, view/edit parameter или constant binding согласно effects.

```skadi
struct Row {
    Text name
    fn get() returns Text { return my.name }
    fn rename(Text value) { my.name = value }
}
fn show(view Row row) { output(row.get()) }
new Row row = {name = "Я中"}
new Text saved = row.get()
row.rename("updated")
output(saved)
show(view row)
```

Результат: `Я中`, затем `updated`. Saved Text не зависит от последующей замены
поля. Методы не создают отдельную модель владения или неявный shared mutable object.

## Lowering и владение

Actual source AST сначала проходит прежний semantic analysis с закрытой Unicode
policy. После проверки layout и name escaping обычные методы разворачиваются во
внутренние функции с дополнительным borrowed receiver `my`. Это не новый source
синтаксис и не перенос semantic проверки на преобразованный AST.

Readonly receiver выбирается существующим `receiver_effects` анализом, включая
транзитивные self calls и рекурсию. C signature использует const pointer для
читающего метода и mutable pointer для изменяющего. Prototypes эмитятся перед
вызовами. Receiver не копируется целиком и callee не владеет original.
Mutating method через view/constant отклоняется frontend, без снятия const в C.

Call разрешается по типу receiver и имени метода, не только по короткому имени:
методы разных структур не конфликтуют. Та же resolver logic используется при
выводе элемента List expression из Path result метода.

Остальные arguments вычисляются последовательно. Text argument захватывается
scoped reader guard до следующего argument evaluation; поздний edit не заменяет
уже захваченные данные. List/record value arguments получают отдельные snapshots,
результаты передают owner только после успеха. Скопированный receiver/result
не зависит от дальнейшего rebinding original.

Field assignment сохраняет allocator назначения. При cross-region copy failure
старое поле остается валидным. Return поля borrowed receiver создает owned value;
его allocator соответствует существующему return contract. Копия в наружный
binding сохраняет его allocator и переживает clear исходного региона.

Danger method использует ту же failure metadata и cleanup, что обычная функция:
ошибка не коммитит destination, но не откатывает уже выполненные receiver edits.
Handler и parent placement восстанавливаются; временные owners/readers очищаются
при ошибках argument evaluation, body и последующей adoption результата.

## Стоимость

Вызов метода сам по себе не добавляет snapshot всего receiver, UTF-8 validation
или обход Text. `len(my.name)` читает stored metadata; повторные вызовы такого
метода проверены с полностью запрещенным carrier allocator и без strlen.

Readonly не означает zero-copy результата: `return my.name` возвращает Text
по значению и может копировать payload; `return my` копирует поля структуры.
List/record value arguments также сохраняют обычную стоимость snapshots.
Внутренний borrowed receiver не меняет пользовательскую value semantics.
Это structural cost checks, не whole-program timing benchmark.

## Проверки и границы

`tests/unicode_record_methods.rs`: 17 tests Windows GCC O0/O2 и Linux GCC
O0/O2 с ASan/UBSan/leak detection:

- UTF-8/NUL fields, rebinding и сохранность ранее возвращенного Text.
- Readonly/view/constant receivers и транзитивные mutable effects.
- Self calls, recursion, prototypes, одинаковые имена методов разных типов.
- Text snapshot до later receiver mutation; nested records и edit forwarding.
- List/Path/record results, целый receiver value copy и Path List expression inference.
- Danger assignment/declaration/ignored results и nested error propagation.
- Injection каждой allocation позиции nested calls и failure замены regional field.
- Cross-region results/copies после clear; metadata read без allocation/strlen.
- Hidden access restrictions, File borrow forwarding, formatter roundtrip и C names.
- Explicit unsupported gates и неизменность default backend.

C сборка запрещает implicit declarations, incompatible pointers и discarded
qualifiers. Exit guards проверяют managed allocations, reader/temp frames,
active placement и failure state. Прежние 92 Windows source checks, 169 existing
parser/semantic/codegen/borrowed-method checks и Clippy также green.
Полный language/CLI suite здесь не запускался.

Не добавлены external/resource/local structs, другие element types List и
методы неподдержанных типов. Source `edit my`, chained field syntax или иные
новые формы parser этим checkpoint не расширяются. Task/Channel source payloads,
прочие builtins и единый scalar Text API остаются впереди.
