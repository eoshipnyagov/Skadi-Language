# Struct, Text и List

## Struct

```skadi
struct Counter {
    Int value
    hide Int limit

    fn current() returns Int { return my.value }

    fn bump(Int step) returns Int {
        my.value = my.value + step
        return my.value
    }
}

new Counter counter = {value = 0, limit = 10}
new Int current = counter.bump(2)
```

`hide` запрещает внешний доступ к полю, но методы того же struct используют его
через `my`. `local struct` не экспортируется из файла.

Через `view Counter` и `constant` можно вызвать читающий `current()`,
но нельзя вызвать изменяющий `bump()`. Compiler определяет изменения `my`
по телу метода и цепочке вызовов других методов `my`; отдельный маркер
для getter не нужен. Изменяющий метод требует изменяемый owning binding или `edit`-доступ.
Это работает и для `danger`-методов: `on error` не отменяет запрет изменения
через `view`. Вызов метода через borrowed receiver не создаёт копию struct.

Обычный struct-параметр по значению остаётся самостоятельным: изменение параметра
не меняет исходную переменную. Compiler может принять свежий owning результат
функции без повторного копирования, если allocator совместим. Присваивание
вложенного struct готовит и заменяет только это поддерево; остальные поля родителя
не копируются. При OOM старое поддерево остаётся действительным.

## Label и tag

`label` является числовым nominal-типом с обязательными явными уникальными
дискриминантами. `tag` является символическим nominal-типом без доступного
пользователю числового контракта.

```skadi
label ExitCode {
    Success = 0
    InvalidInput = 64
}

tag Direction {
    North
    South
}

new Direction direction = Direction.North

when direction {
    is North {
        output("north")
    }
    is South {
        output("south")
    }
}
```

Обе формы работают как типы значений, параметров и результатов функций.
Варианты не смешиваются с `Int` и с другими nominal-типами. Специальный
`label ErrorCode` использует тот же механизм, но дополнительно требует первым
вариантом `Ok = 0` для `danger/on error` flow.

Field punning сокращает literal, когда имя переменной совпадает с полем:

```skadi
new Float x = 2.0
new Float y = 4.0
new Point point = {x, y}
```

## Text и Path

```skadi
new Text full = concat("Skadi", " language")
new Bool found = contains(full, "language")
new Int at = find(full, "language")
new Text part = slice(full, 0, 5)
```

`Path` имеет text representation и помогает выразить назначение значения.
Текущий Text runtime byte-oriented; это важно для `len`, `slice` и индексации
UTF-8 текста.

## List

```skadi
new Int List values = [1, 2, 3]
values[1] = 10
values.push(5)

new Int last = 0
last = values.pop() on error {
    output("list is empty")
}
```

Тип записывается как `ElementType List`, не `List(ElementType)`.

Запись `values[index] = value` заменяет существующий элемент и не меняет
длину списка. Индекс должен быть целым, значение — совместимым с типом
элемента. Индекс и правая часть вычисляются один раз, сначала индекс.
Через `view` изменять список нельзя; для функции, меняющей элементы,
используйте `edit`.

Чтение вне границ сохраняет fail-soft поведение и возвращает значение
по умолчанию. Запись вне границ (также в пустой список или по отрицательному
индексу) завершает программу с `SC-RT-351`; `on error` к ней не применяется.
Чтобы добавить элемент, используйте `push`, а не индекс, равный длине.

`Text List` сохраняет собственный снимок текста при `push` и индексной
записи. Строка из `input` или `concat` может выйти из области видимости:
элемент списка останется действительным. При обмене элементы того же списка
повторно не копируются. Сохранённый текст остаётся действительным после
замены элемента, до освобождения хранилища списка или очистки его региона.
Старые снимки сохраняются до этого момента: многократная запись новых строк
может увеличивать расход памяти даже при неизменной длине списка.

```skadi
iterate values as value {
    output(value)
}
```

Списки mutable и поэтому не являются value-safe payload для `Channel`.
Для межзадачной передачи используйте scalar/specialized values или подходящий
immutable struct.
