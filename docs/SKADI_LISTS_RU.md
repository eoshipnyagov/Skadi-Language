# Списки в Skadi

<div class="skadi-hero">
  <div class="skadi-hero__types">
    <code>List</code>
  </div>
  <p class="skadi-hero__lead">Изменяемая последовательность значений одного типа. Тип записывается как <code>ElementType List</code>.</p>
</div>

<div class="skadi-meta">
  <span class="skadi-meta__status">Stable</span>
  <span class="skadi-meta__field"><b>Появилось</b> v1</span>
  <span class="skadi-meta__field"><b>Обновлено</b> <!--@updated--></span>
  <span class="skadi-meta__field"><b>Коммит</b> <!--@commit--></span>
</div>

## Сводка {#summary}

<table class="skadi-summary">
  <thead>
    <tr><th>Возможность</th><th>Кратко</th><th>Статус</th></tr>
  </thead>
  <tbody>
    <tr><td>Литерал</td><td><code>[1, 2, 3]</code>; тип <code>ElementType List</code></td><td><span class="skadi-pill">Stable</span></td></tr>
    <tr><td>Индексация</td><td><code>values[i]</code>; вне границ — <code>SC-RT-351</code></td><td><span class="skadi-pill">Stable</span></td></tr>
    <tr><td><code>push</code> / <code>pop</code></td><td>добавить в конец / забрать последний (<code>on error</code>)</td><td><span class="skadi-pill">Stable</span></td></tr>
    <tr><td><code>iterate</code></td><td>обход по элементам</td><td><span class="skadi-pill">Stable</span></td></tr>
    <tr><td>Копирование</td><td>присваивание создаёт независимое значение</td><td><span class="skadi-pill">Stable</span></td></tr>
    <tr><td>Вложенные списки</td><td><code>List List</code>; прямая запись <code>matrix[0][1] = 99</code></td><td><span class="skadi-pill">Stable</span></td></tr>
    <tr><td>Вывод</td><td><code>output</code> печатает компактно, без копии списка</td><td><span class="skadi-pill">Stable</span></td></tr>
  </tbody>
</table>

## Зачем списки {#why-lists}

Список — базовое упорядоченное хранилище значений одного типа. Он value-safe:
обычное присваивание и параметр функции дают независимую копию, поэтому изменения
не «протекают» в оригинал. Чтение и запись вне границ останавливают программу с
`SC-RT-351`, а не возвращают значение по умолчанию.

<div class="skadi-rationale">
  <div class="skadi-rationale__label">Причины ключевых решений</div>
  <ul>
    <li><strong>Value-семантика.</strong> Копия списка — самостоятельный <abbr class="skadi-term" data-tip="независимая копия значения, без общего изменяемого хранилища">снимок</abbr>, а не разделяемый буфер. Это делает списки безопасными снимками для <code>Task</code>/<code>Channel</code>.</li>
    <li><strong>Границы проверяются.</strong> Неверный индекс останавливает программу с <code>SC-RT-351</code>, а не перехватывается через <code>on error</code> — ошибка проявляется сразу, а не тихо возвращает пустое значение.</li>
  </ul>
</div>

## Создание и изменение {#creation}

```skadi
new Int List values = [1, 2, 3]
values[1] = 10
values.push(5)

new Int last = 0
last = values.pop() on error {
    output("list is empty")
}
```

| Свойство | Значение |
|---|---|
| Тип | `ElementType List`, не `List(ElementType)` |
| Литерал | `[1, 2, 3]`; перенос строки внутри `[...]` — layout |

Запись `values[index] = value` заменяет существующий элемент и не меняет длину.
Индекс должен быть целым, значение — совместимым с типом элемента. Индекс и правая
часть вычисляются один раз, сначала индекс. Через `view` изменять список нельзя;
для функции, меняющей элементы, используйте `edit`.

Чтение и запись вне границ (также в пустой список или по отрицательному индексу)
останавливают программу с `SC-RT-351`; `on error` к ним не применяется. Чтобы
добавить элемент, используйте `push`, а не индекс, равный длине.

`pop()` поддерживает две формы. Присваивание `last = values.pop() on error { ... }`
сохраняет прежнее значение при отказе. Объявление
`new ElementType last = values.pop() on error { ... }` создаёт binding только при
успехе: в обработчике `last` ещё не существует, поэтому обработчик обязан
завершить путь (`return`/`return error`, в цикле — `break`/`continue`). Тип
объявления должен точно совпадать с типом элемента — неявные приведения
(`Int` → `Float`) не выполняются. Список должен быть изменяемым: локальная
переменная или `edit`, а не `view`/`constant`.

```skadi
new Int List queue = [1, 2]
new Int last = queue.pop() on error {
    return 1
}
output(last) // 2
```

## Обход {#iteration}

```skadi
iterate values as value {
    output(value)
}
```

## Копирование {#copying}

```skadi
new Int List original = [1, 2]
new Int List copied = original
copied[0] = 42
output(original[0]) // 1
output(copied[0])   // 42
```

Изменение копии не меняет исходный список. Обычный параметр функции тоже получает
копию; `view` и `edit` дают доступ к оригиналу. Большие копии требуют времени и
памяти: выбирайте форму передачи намеренно.

## Вложенные списки {#nested}

```skadi
new Int List List matrix = [[1, 2], [3, 4]]
matrix[0][1] = 99
output(matrix[0][1])
```

`matrix[0]` даёт копию строки, поэтому без прямой записи оригинал не меняется.
Допустимы несколько уровней и поля-владельцы: `grid.cells[0][1] = 99`. Все индексы
вычисляются один раз слева направо, затем правая часть; границы проверяются по
актуальному контейнеру. Через `view` и `constant` запись запрещена.

При `matrix.push(matrix[i])` или `matrix[j] = matrix[i]` сохраняется одна
самостоятельная копия строки; весь matrix ради этой операции не копируется.
`iterate matrix as row` даёт самостоятельное значение каждой строки — чтобы читать
отдельные числа без снимков строк, обращайтесь через `matrix[i][j]`.

## Вывод {#output}

```skadi
new Text List words = ["cat", "dog", "a\0b"]
output(words) // ["cat", "dog", "a\0b"]
output([[1, 2], [], [3]]) // [[1, 2], [], [3]]
```

`output` поддерживает пустые и вложенные списки чисел, Bool, Char, Symbol, Text,
Path, Angle, Duration, ByteSize и Vec2/3/4. Text и Path заключаются в двойные
кавычки, Char и Symbol — в одинарные; кавычки, обратная косая черта, NUL и
управляющие символы экранируются. Существующий список и вложенные строки не
копируются ради печати, поэтому работа пропорциональна объёму вывода.
Неподдерживаемые типы (Time, struct) отклоняются даже в пустом типизированном
списке. `to_text(List)` пока не поддерживается.

<details class="skadi-spoiler" markdown="1">
<summary>Текстовые элементы и ограничения</summary>

Список сохраняет текстовые значения при добавлении и замене элемента; выход
исходной строки из области видимости не оставляет недействительный элемент.
Правила размещения и очистки региона описаны в [Memory](memory.md). Поддержанные
списки передаются через Task/Channel как самостоятельные снимки, без общего
изменяемого хранилища; региональные значения сначала копируются в самостоятельное
heap-значение. См. [контракт payloads](concurrency-payloads.md).

`skadi analyze` может предложить `view` для читающего List-параметра обычной
функции (SC-AN-401) — это подсказка, не автоматическая правка: обычная копия
остаётся правильной, когда требуется самостоятельный снимок.

Детали хранения, стоимость копирования и allocator-ограничения:
[внутренние заметки](../internal/value-storage.md).
</details>
