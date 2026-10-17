# Управление памятью

Memory model `v1.2` — исполняемый experimental region runtime с fixed,
growing, child и static областями. Это bounded-модель, а не полная
lifetime/borrow theory из design draft.

## Регион

```skadi
label ErrorCode {
    Ok = 0
    OutOfMemory = 1
}

Memory scratch = memory(8kb) on error {
    output("cannot create memory")
}
```

`memory` принимает `ByteSize`. `Memory` является capability: его нельзя
копировать, класть в `List/struct`, передавать через `Channel` или возвращать как
обычное значение.

## Размещение

```skadi
place in scratch {
    new Text preview = concat("frame-", "preview")
    output(preview)
} on error {
    output("memory budget exceeded")
}
```

Внутри `place in` динамический payload (`Text`, `List` и содержащие их struct)
связан с активным регионом. Semantic запрещает опасный escape в более долгоживущий
owner.

## Очистка

Метод сброса региона называется `Memory.reset()`. Прежняя запись
`Memory.clear()` отклоняется с подсказкой перейти на `reset()`, без alias.
Сброс не закрывает регион: его бюджет можно использовать повторно. Пообъектного
`free()` нет. Имя `.clear()` теперь свободно для обычных методов: например,
`Canvas.clear(Color)` и пользовательского `reset()`. Это не добавляет List.clear().

```skadi
scratch.reset()
```

После `reset()` старые region-owned значения использовать нельзя. Очистка
активного региона внутри его `place in` также запрещена.

Эти правила действуют и через функции: если `reset(scratch)` может вызвать
`scratch.reset()`, прежние значения региона становятся недоступны. Анализ
учитывает также методы, вложенные вызовы и продолжающиеся `on error`.
Новый результат после повторного размещения разрешён; старый не оживает.
Самостоятельная копия, сделанная вне региона до очистки, остаётся доступной.

Не смешивайте чтение регионального значения и очистку его памяти в аргументах
одного выражения. В повторяющемся цикле создавайте региональные значения
внутри каждой итерации, а не до цикла, который очищает их память.
Условная очистка проверяется консервативно: `SC-SEM-061` отклоняет опасное
использование, даже если конкретный вызов мог бы не выполнить очистку.

## Выход из цикла

При `break` и `continue` инициализированные локальные ресурсы покидаемых
блоков освобождаются в обратном порядке объявления. Внешние ресурсы остаются
доступными. Это относится к локальным List, owning Text/Path, File, Canvas, Window, Interrupt
и Memory; правила создания owning Channel внутри цикла остаются ограниченными.

```skadi
Memory scratch = memory(4kb)
place in scratch {
    new Int i = 0
    while i < 3 {
        i = i + 1
        new Text message = concat("hel", "lo")
        if i < 3 { continue }
        output(message)
        break
    }
    // scratch remains the active region here.
}
scratch.reset()
```

Цикл внутри `place in` не сбрасывает его активный регион. Если выход из цикла
покидает один или несколько вложенных `place in`, прежние регионы восстанавливаются.
Освобождение region-owned Text не возвращает место в регионе по отдельности:
для повторного использования его бюджета нужен `reset()` после выхода из placement.

Локальный List освобождает backing storage и собственные Text/Path snapshots
при обычном выходе из scope, `return`, `return error`, `break` и `continue`.
Region storage при этом не возвращается в бюджет поэлементно.

## Возврат значения

`return` локального List передаёт его хранилище вызывающей стороне:

```skadi
fn make_words() returns Text List {
    new Text List words = ["hello", "world"]
    return words
}

new Text List words = make_words()
output(words[0])
```

Новый Text/Path binding, созданный из другого binding или элемента контейнера,
получает собственный snapshot. При возврате Text/Path локальный owner передаётся
наружу; literal и borrowed value получают snapshot до освобождения локальных
контейнеров. Эти правила также действуют для результата `Task(Text)`.
Snapshots используют активный регион; правило запрета возврата из локального
Memory не меняется.

## Присваивание Text и Path

Длина Text/Path binding сохраняется в owner metadata и обновляется при замене.
Чтение `text[index]` и `len(text)` для binding/поля не сканирует строку повторно:
обычный проход по байтам не зависит от оптимизации C-компилятора. Value/view
параметр вычисляет длину при входе, edit использует актуальную metadata owner.
Для unbound temporaries и элементов контейнеров возможен fallback со сканированием.

`slice(text, start, end)` для binding/поля также использует сохранённую длину.
Он создаёт собственный Text и копирует выбранные байты за O(k), не пересканируя
весь source длиной n. Нормализация отрицательных/перевёрнутых/внешних границ
сохраняется; у unbound source fallback может стоить O(n + k).

Присваивание существующему binding сохраняет независимое значение:

```skadi
new Text saved = ""
if true {
    new Text source = concat("hel", "lo")
    saved = source
}
output(saved) // hello: source уже вышел из scope
saved = concat(saved, "!")
saved = "done"
```

Сначала сохраняется новое значение, затем освобождается прежняя heap allocation.
Литерал не требует собственного allocation. При OOM старое значение остаётся
действительным; recovery использует placement/danger boundary. Самоссылка справа
допустима: `saved = concat(saved, "!")` читает прежний текст до его освобождения.

Новый binding получает snapshot в активном Memory; существующий сохраняет
allocator, выбранный при объявлении (для свежего результата — allocator этого
результата). Поэтому присваивание из scratch-region в heap binding не связывает
назначение с scratch-region. Allocations региона не освобождаются по одной:
повторные присваивания расходуют его бюджет до `clear` или выхода из scope.

Обычный Text/Path параметр по принятому контракту получает самостоятельное
значение: его текст не должен зависеть от последующей замены caller binding.
`edit` изменяет оригинальный binding и metadata, не байты других Text-значений;
`view` только читает оригинал на время вызова. Самостоятельность не требует
отдельной heap allocation, если backend безопасно разделяет immutable storage.
KR-042 исправлен: scoped read records защищают исходный heap payload, если
owner заменён во время чтения. Это не добавляет payload-copy при каждом вызове.
Полный [контракт Text](../internal/text-contract-v1.md)
отделяет гарантии значения от внутреннего хранения. Constant запрещает замену
binding; само содержимое Text неизменяемо и без этого маркера.
Возврат borrowed/literal значения создаёт snapshot, возврат owned binding
передаёт owner. `pop()` сохраняет независимый snapshot; при OOM элемент остаётся
в списке. File.read_all и Task
results заменяют binding только после успешного получения результата.

## Копирование списка

Обычное объявление или присваивание списка создаёт независимое значение:

```skadi
new Int List original = [1, 2]
new Int List copied = original
copied[0] = 42
output(original[0]) // 1
output(copied[0])   // 42
```

- У каждой копии своё backing storage; изменение или рост одной не меняет другую.
- Text/Path и текстовые поля copyable-структур, включая вложенные структуры,
  сохраняются как независимые snapshots.
- Обычный параметр `Int List values` получает копию; `view/edit` работают
  с оригиналом без копирования. Методы и builtin queries обращаются к receiver:
  `values.push(...)` меняет сам `values`, `len(values)` не копирует список.
- `return` и свежие результаты фабрик передают sole owner: лишняя копия не нужна.
- Новое значение/параметр размещается в активном Memory. При присваивании уже
  существующему списку сохраняется его allocator, как при push/set.
- Сначала готовится новый payload, затем освобождается прежний. При OOM старое
  значение сохраняется; для recovery используйте placement/danger boundary.
- Неявное копирование owning-ресурсов в List/struct запрещено. Nested List fields
  пока отклоняются с SC-CG-301: их recursive backend ещё не реализован.

Большие списки копируются за время и память, пропорциональные payload.
Для простого чтения или изменения оригинала выбирайте `view/edit`.

Для `List(Text)` и `List(Path)` прямые `words[i] = words[j]` и
`words.push(words[j])` переиспользуют immutable snapshot того же списка без
поиска истории, копирования строки и выделения нового snapshot. Рост backing
storage при push всё ещё может выделять память. Значение из другого списка,
binding или функции сохраняется независимой копией. Build/value-copy стоят
O(n + b), где n — число элементов, b — суммарный размер текста.
В heap snapshot освобождается после последнего использующего элемента; активное
чтение функции/итерации защищает его до своей cleanup boundary. История замен
больше не удерживается самим списком. В Memory прежний bump lifetime сохраняется:
частая запись новых строк расходует capacity до clear/destroy, без individual free.

Результат factory сохраняет зависимости от Memory, в которых может находиться
его payload, включая forwarding через функции и методы. После clear исходное
region-owned значение недоступно; view/edit не обходят этот запрет. Новая
аллокация в том же регионе не делает прежнее значение снова доступным.
Если результат может прийти из нескольких регионов, check учитывает все варианты.
Независимая копия в другом живом allocator не зависит от исходного региона.
Неиспользуемый Memory-аргумент сам по себе не связывает результат с регионом.

KR-042 закрыт: Text-аргумент сохраняет прежний текст при замене source owner
через другой edit-аргумент. Предварительный самостоятельный binding больше
не требуется как workaround. Heap-история snapshots устранена в COST-04;
регионное повторное использование памяти остаётся отдельным вопросом.
См. [реестр](../internal/behavior-audit.md). Это не доказательство полной memory safety:
проверки регионов остаются bounded, а nested List fields пока не поддерживаются.

## Структуры и временные результаты

Обычные значения copyable-структур владеют независимыми Text/Path snapshots,
включая конечные вложенные структуры:

```skadi
struct Item { Text name }
new Item first = {name = concat("hel", "lo")}
new Item second = first
first.name = "changed"
output(second.name) // hello
```

Поле копируется до освобождения прежнего payload. Присваивание структуре или
полю сохраняет allocator назначения; OOM не повреждает старое значение.
Value parameter получает копию; view/edit работают с оригиналом. Возвращаемый
owner передаётся caller, а borrowed struct/field получает snapshot в активном
allocator. Pop и iteration также создают независимые значения.

Owned результаты выражений живут до конца оператора, а временные значения
условия while освобождаются после каждого вычисления. Nested calls и
short-circuit сохраняют обычное вычисление: невыполненная ветка не вызывается.
`return`, break/continue и allocation recovery освобождают созданные temporaries.
Служебные записи находятся на стеке; GC и reference counting не используются.

## Передача сообщений

Channel сохраняет собственный heap snapshot Text/Path и текстовых полей struct
до enqueue. Изменение или выход из scope отправителя не меняет сообщение.
Failed/closed/full/timeout send освобождает подготовленную копию; receive
передаёт owner получателю, destroy освобождает непрочитанные сообщения.
Большие сообщения копируются за время и память, пропорциональные payload.

Task захватывает value arguments до запуска worker; Text/struct snapshots
не зависят от последующих изменений caller. Неиспользованный результат wait
освобождается. Региональные ограничения Task/Channel остаются консервативными:
при необходимости сначала создайте независимую heap-копию вне placement.
Allocating payload запрещён в interrupt и static ESP-IDF channel; для таких
границ используйте fixed-size scalar/struct сообщения без Text/Path.

## Ошибка индексного присваивания

`words[index] = value` для Text/Path создаёт snapshot значения. Если для него
не хватает памяти, список сохраняет старый элемент, а отказ можно обработать
через `place in ... on error`. После выхода из placement можно очистить регион
и повторить работу. Проверка индекса выполняется отдельно: выход за границы
по-прежнему завершает выполнение с SC-RT-351, а не считается OOM.

Отказ внутри обычной `edit`-функции передаётся активному placement; следующие
операторы этой функции не выполняются. Для локальной обработки используйте
`danger fn` и `on error` у вызова. Это не rollback: текущая boundary проверяет
ошибку между операторами и не отменяет уже произошедшие внешние эффекты.

Recovery не может неявно покинуть функцию с незавершённым Task: SC-RT-303
защищает окружение worker от преждевременного освобождения. Выполните `wait`
до потенциально аварийной операции либо обработайте её внутри того же scope,
не покидая его. Автоматическая отмена/ожидание workers не подразумевается.

## Рост, дочерняя и статическая память

```skadi
Memory cache_memory = memory(64kb, allow grow, allow drop)

place in cache_memory {
    Memory scratch_memory = memory.child(8kb)
    place in scratch_memory {
        new Text preview = "temporary"
        output(preview)
    }
}

Memory device_memory = memory.static(4kb)
```

- `allow grow` создаёт дополнительные chunks. Ранее размещённые значения не
  перемещаются и не получают висячие адреса.
- `allow drop` является явным разрешением владельца для будущих bounded
  стратегий. Текущий runtime хранит флаг, но никогда самопроизвольно не удаляет
  живые значения.
- `memory.child(size)` доступна только внутри `place in parent_memory`. Она
  резервирует fixed-capacity участок в parent и не поддерживает `allow grow`.
- `memory.static(size)` требует положительный literal вроде `4kb`, не использует
  heap для своего буфера и разрешена только на корневом уровне программы.
- `reset()` parent-region также делает его child-regions недоступными.

Полный рабочий пример:
`examples/memory/positive/06_extended_regions.skd`.

## Владение ресурсами

`Canvas`, `Window`, `Interrupt` и owning `Channel` имеют одного владельца.
Оригинал можно временно передать через `view`/`edit` либо окончательно отдать:

```skadi
fn consume(move Canvas frame) {
    output(frame.checksum())
}

Canvas frame = canvas(32, 24)
consume(move frame)
```

После `move frame` старое имя недоступно. Factory возвращает ресурс явно:

```skadi
fn make_frame() returns Canvas {
    Canvas frame = canvas(32, 24)
    return move frame
}
```

Передача в одной ветке создаёт `maybe moved` на объединённом пути. Передача
owner из повторяющегося loop запрещена. Обычные значения копируются без
`move`; `Memory` и `Task` используют собственные capability/lifecycle правила.

Полный пользовательский контракт: [Владение и передача ресурсов](ownership.md).

## Что пока отсутствует

- embedded allocator contract;
- полный lifetime/borrow calculus и first-class references;
- автоматическая reclamation-стратегия для `allow drop`;
- автоматическое управление произвольными OS resources.

Подробные positive/negative сценарии находятся в
[Memory examples](../internal/memory-model-examples.md), а исходный замысел — во
[внутреннем Memory Draft](../internal/memory-model-draft.md).
