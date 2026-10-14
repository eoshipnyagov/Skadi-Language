# Unicode: списки структур и вложенные списки

Checkpoint 2026-10-13. Это восстановление контейнеров на default source backend,
не смена модели владения и не разрешение общего изменяемого backing.

## Формы и семантика

```skadi
struct Row { Text name Int List scores }
new Row List rows = [{name = "Я", scores = [10, 20]}]
new Row first = rows[0]
first.scores[0] = 11
rows[0] = first

new Int List List matrix = [[1, 2], [3]]
output(matrix[0][1], "|", len(matrix[0]))
new Int List row = matrix[0]
row[0] = 7
matrix[0] = row
```

Поддержаны literal/index/set/push/pop/iterate, поля структур, value/view/edit
параметры, результаты функций, самостоятельные Task captures/results и Channel
snapshots. Тип составного объявления остаётся явным. Повторение суффикса List
одинаково разбирается в объявлениях, параметрах, returns и struct fields.

Извлечение структуры или внутреннего списка как значения создаёт независимое
значение. Элемент iterate также самостоятельный: изменение iterator binding
не меняет коллекцию. Для записи во внутренний список допустимы локальная копия
с обратным присваиванием и прямая цепочка `matrix[0][1] = 7`. Последняя меняет
оригинал без whole-row copy. AST хранит root path, prefix indices и конечный
index отдельно; visitor-проходы учитывают эффекты каждого индексного выражения.
Индексы фиксируются слева направо до RHS. После RHS путь разрешается заново
в актуальном контейнере, с bounds на каждом уровне: старые pointers через
вызовы, замену строки или grow не сохраняются. Поля после индексирования,
например `rows[0].cells[1] = 7`, этой формой не добавлены.

Рекурсивная структура через List допустима для конечных деревьев:
`struct Node { Text name Node List children }`. Прямая рекурсия by-value без
контейнера отвергается. Resource/Memory/Task capabilities не становятся
разрешёнными элементами или сообщениями благодаря вложению в struct/List.
Проверки boundary types обходят граф типов с visited path, без бесконечной
рекурсии на Node. Общие cyclic mutable object graphs не вводятся.

## Стоимость и безопасность

| Операция | Работа |
| --- | --- |
| len(list), len(matrix[i]) | O(1), без копирования внутреннего массива |
| matrix[i][j] с обычными индексами | O(глубина индексации), без heap allocation |
| matrix[i][j] = numeric value | O(глубина индексации), без row copy и heap allocation |
| new row = matrix[i], value parameter, самостоятельный copy | Копирование выбранного значения и его mutable backing |
| iterate aggregate List | Самостоятельная копия каждого посещённого элемента |
| Push/set | Копирование добавляемого значения; push может расширить массив |
| Copy всего aggregate List | O(суммарный размер элементов), independent mutable arrays |
| Fresh literal elements, pop/take в том же регионе | Передача owning storage без второй глубокой копии |
| Перенос между регионами | Копирование до освобождения источника |

Если последующий индекс вычисляется вызовом, способным изменить исходный список,
предыдущий aggregate operand предварительно сохраняется. Поэтому
`matrix[0][change(edit matrix)]` читает безопасное значение до изменения, а не
освобождённый старый массив. Индексы и RHS вычисляются один раз.

Copy/set сначала строят новое значение, затем заменяют старое. Partial OOM
освобождает созданные heap-поля и сохраняет target; failed pop сохраняет длину
источника и destination. Pop сначала отделяет элемент, затем заменяет владельца:
`tree = tree.children.pop() on error { ... }` не освобождает вход до чтения.

Все owned regional children копируются в allocator списка. Regional destructor
не обходит array после Memory.clear/destroy; heap destructor рекурсивно освобождает
живые элементы. Не вводятся GC, эпохи или deferred history списков.

Приватный registry element types принадлежит одному compilation unit, без global
state и фиксированного искусственного лимита глубины. Typed declarations и helper
prototypes отделены от definitions, чтобы C мог представить indirect trees.

## Проверки

`tests/unicode_aggregate_lists.rs`: source и formatted source, native O0/O2,
типизация и readonly/resource/clear negatives, snapshots, несколько глубин,
последующие side effects, self assignment, региональные копии и allocator failure
injection. Operation test запрещает аллокацию в reader на размерах 1/64/1024.
Отдельно проверяются cleared/destroyed regional backing и pop в ancestor owner.

Пример для official CLI:

```sh
skadi quick-run examples/unicode-aggregate-lists/main.skd
```

Compiler-native coverage дополняется default CLI format/check/build/run/quick-run,
ASan/UBSan и целевыми TSan проверками. Полный release gate всего языка остаётся
отдельным требованием, не объявляется завершённым этим checkpoint.
