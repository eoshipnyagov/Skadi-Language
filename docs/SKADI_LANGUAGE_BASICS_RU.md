# Базовые типы, литералы и выражения

## Исходный файл

Skadi использует расширение `.skd`. Перевод строки завершает большинство
statements; обязательные `;` не нужны.

```skadi
// Строчный комментарий
new Text title = "Skadi"

/*
Блочный комментарий
*/
output(title)
```

## Объявления

```skadi
new count = 10
new Int limit = 100
new Text name = "Ada"
new Int List values = [2, 4, 8]
```

Вывод типа предназначен для скалярных значений. Для `List`, struct, vectors,
`Task` и `Channel` указывайте тип явно.

```skadi
count = count + 1
count++
```

`+=`, `-=`, `*=`, `/=` читаются, но formatter переводит их в явное
присваивание. Неизменяемое значение объявляется через `constant`:

```skadi
constant Int max_retries = 3
```

Слова `fixed` и `const` не являются ключевыми и могут использоваться как
обычные идентификаторы. Они не являются альтернативами `constant`.

## Типы

Основные stable-типы:

| Семейство | Типы |
|---|---|
| Целые | `Int`, `i8/i16/i32/i64`, `u8/u16/u32/u64` |
| Вещественные | `Float`, `f32`, `f64` |
| Логические | `Bool` (`bool` — alias) |
| Символ | `Char` (`char` — alias) |
| Текст | `Text`, `Path` |
| Коллекция | `ElementType List` |
| Пользовательские | Имена `struct` |

Experimental specialized types: `Time`, `Duration`, `ByteSize`, `Angle`,
`Vec2/Vec3/Vec4`, `Memory`, `Task(T)` и `Channel(T)`.

`Int -> Float` является поддержанным widening. Между fixed-width integer
переменными implicit casts нет: используйте `as_i8..as_i64` или
`as_u8..as_u64` с `on error`. Эти преобразования принимают и вещественные
значения, но только конечные, целые и помещающиеся в target. Для `f32` есть
проверяемый `as_f32(...) on error`, а `as_f64(...)` выполняет безопасное
расширение. Подходящий целый литерал можно записывать сразу в нужный
fixed-width тип.

Проверяемое преобразование поддерживает обе формы:

```skadi
new f64 source = 42.0
new i64 number = as_i64(source) on error { return 1 }
number = as_i64(source) on error { output("conversion failed") }
```

В fallible-объявлении тип обязателен, а handler должен завершать путь через
return/return error: новый binding существует только после успеха. В assignment
при отказе сохраняется прежнее значение.

`Int` имеет ширину target profile и настраивается в `skadi.toml` через
`[numeric] int = "target|i8|i16|i32|i64"`; desktop default — `i32`. Для ABI,
FFI, протоколов и битовых операций используйте fixed-width типы. `Float` и
`f32` являются 32-битными, `f64` всегда задаётся явно и сохраняет double-точность
литералов и математики. Двоичные, восьмеричные и
шестнадцатеричные литералы записываются как `0b1010`, `0o755`, `0xff`; внутри
числа разрешён `_`.

Поддерживается полный диапазон `i64` и `u64`, включая крайние литералы:

```skadi
new i64 minimum = -9223372036854775808
new u64 maximum = 18446744073709551615
new u64 mask = 0xffff_ffff_ffff_ffff
output(minimum, ": ", maximum)
```

Для хранения и арифметики таких значений указывайте fixed-width тип явно;
обычный `Int` не расширяется автоматически. Выход за диапазон целевого типа
является ошибкой. Внутреннее широкое представление литералов в компиляторе
не добавляет тип `i128` в язык.

Внутренние C-имена функций отделены от native API: функцию Skadi можно назвать
`send`, `index` или `malloc`. Допустимые в Skadi имена, совпадающие с C keywords
или служебными именами runtime, экранируются при генерации C. Это не добавляет
зарезервированных слов в Skadi и не меняет исходный текст. Имена `external fn`
сохраняются для связывания с C-библиотекой; они должны соответствовать её ABI.

Обычная целочисленная арифметика проверяет переполнение и деление на ноль;
runtime-ошибка имеет код `SC-RT-350`. Намеренное переполнение выражается явно
через `wrapping_add/sub/mul/neg` и доступно только fixed-width типам.

## Литералы

```skadi
new Int count = 42
new Float ratio = 0.75
new Bool ready = true
new Char marker = '\n'
new Text message = "ready"
new Int List ids = [3, 5, 8]
new Point point = {x = 1.0, y = 2.0}

new Duration timeout = 250ms
new ByteSize budget = 4kb
new Angle quarter = 90deg
```

`Char` ограничен ASCII. Строковый `Text` использует byte-oriented runtime:
индексация возвращает `Char`, но не Unicode code point.

## Операторы

```skadi
new Int total = (a + b) * 2
new Int page = total div 10
new Int rest = total mod 10
new Bool valid = total > 0 and not disabled
```

Доступны `+ - * / % ^`, `div`, `mod`, сравнения, `and/or/xor/not`.
Symbolic `&&`, `||`, `!` также работают, но word forms лучше соответствуют
стилю Skadi.

## Доступ и индексация

```skadi
new Int second = values[1]
new Char first = message[0]
new Float x = point.x
```

Индекс вне диапазона возвращает fail-soft default: для `Text` это `'\0'`.
Typed error на индексации пока отсутствует.

## Копия и оригинал

`new Int List b = a` и `b = a` создают независимую копию списка, включая
Text/Path payload. Изменение `b` не меняет `a`; копирование требует времени
и памяти. Обычный List-параметр функции также получает копию.

`view` передаёт оригинал для чтения, `edit` — для изменения, без копирования.
`return` передаёт владельца результата. Подробнее:
[управление памятью](memory.md).

Сводная таблица всех форм: [быстрая справка](language-quick-reference.md).
