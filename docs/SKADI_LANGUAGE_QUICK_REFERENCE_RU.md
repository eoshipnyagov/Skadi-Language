# Skadi: быстрая справка по языку

`operation() on error failure { ... }` связывает неизменяемый ErrorInfo внутри
handler. `failure.reason` — ErrorReason; `failure.matches(ErrorCode.X)` проверяет
собственную ошибку, а `output(failure)` печатает описание без временного Text.
Имя необязательно. Правила: [обработка ошибок](error-handling.md).

Программа либо выполняет верхнеуровневый код без main, либо автоматически
запускает main без соседних исполняемых инструкций и переменных. Явный вызов
main запрещён: [точка входа](functions-errors.md).
`output` также печатает [вложенные List](lists.md) без копии
списка и промежуточного Text. `to_text(List)` не добавлен.

Это полный компактный каталог публичных языковых форм текущего компилятора.
Он предназначен и как памятка, и как карта для сверки дизайна с реализацией.

CLI использует Unicode backend. Перечисленные ниже реализованные core surfaces
подключены к нему; будущие формы и платформенные ограничения отмечены отдельно.
См. [актуальный статус](SKADI_UNICODE_ROLLOUT_RU.md). Для Text включены
scalar len/index/iterate/slice/find/contains, checked split, join и явные Symbol conversions;
replace и UTF-8 byte conversions также подключены. Scalar fixed integers, f32/f64, Angle, math, checked numeric casts,
bit_* и wrapping_* уже перенесены. Векторы Vec2/3/4 и POD Lists для чисел,
Bool, units и VecN также поддержаны. Task/Channel принимают эти value-safe типы,
поддержанные List и structs с ними как независимые snapshots.
Time/Duration/ByteSize и вычисляемая dynamic Memory capacity с on error также
подключены, включая List/Channel forms. Units поддерживают компактный вывод;
для выбора единицы явно используйте преобразования и арифметику размерностей.
Старый Rust reference backend сохраняет байтовую семантику.
[Передача payloads в задачах и каналах](SKADI_CONCURRENCY_PAYLOADS_RU.md).

Статусы:

- **Stable** — рабочая база `v1.1`;
- **Experimental** — исполняемый `v1.2` MVP с незамороженным API;
- **Compatibility** — читается для совместимости, но не рекомендуется;
- **Reserved** — форма удерживается для отдельного контракта, но не является
  компилируемой пользовательской поверхностью;
- **Future** — описано в планах, но отсутствует в языке.

## Файлы и объявления

Обобщённые шаблоны typed declaration: `new Type name = expression` и
`new ElementType List name = [values]`.

| Форма | Пример | Статус | Назначение |
|---|---|---:|---|
| Строчный комментарий | `// note` | Stable | До конца строки |
| Блочный комментарий | `/* note */` | Stable | Многострочный комментарий |
| Вывод типа | `new count = 10` | Stable | Только для скалярных значений |
| Явный тип | `new Int count = 10` | Stable | Обязателен для composite values |
| Список | `new Int List ids = [1, 2]` | Stable | Тип элемента записывается перед `List` |
| Присваивание | `count = count + 1` | Stable | Изменение существующего значения |
| Запись в список | `items[index] = value` | Stable | Целый индекс; вне границ — `SC-RT-351`; список не растёт |
| Compound assignment | `count += 1` | Compatibility | Formatter раскрывает в обычное присваивание |
| Инкремент/декремент | `count++`, `count--` | Stable | Только statement |
| Константа | `constant Int n = 1` | Stable | Binding нельзя переназначить |
| `;` и `:` | Punctuation tokens | Reserved вне legacy C-style `for`; statements разделяются строками |

## Типы и литералы

| Категория | Типы или формы | Статус | Примечание |
|---|---|---:|---|
| Целые | `Int`, `i8/i16/i32/i64`, `u8/u16/u32/u64`; `0b`, `0o`, `0x`, `_` | Stable | `Int` следует `[numeric] int`; fixed-width типы сохраняют ширину |
| Вещественные | `Float`, `f32`, `f64` | Stable | `Float`/`f32` используют 32 бита; `f64` явный и использует double math |
| Логические | `Bool`, alias `bool`; `true`, `false` | Stable | Канонически `Bool` |
| Символ | `Char`, alias `char`; `'a'`, `'\n'` | Stable | Только ASCII и поддержанные escapes |
| Unicode scalar | `Symbol`; типизированный литерал `"🙂"`, явные symbol_* | Unicode CLI | [Symbol и Char](symbols.md) |
| Текст/путь | `Text`, `Path`; `"hello"` | Stable | `Path` использует text representation |
| Список | `Int List`, `[1, 2, 3]` | Stable | `List(T)` не является синтаксисом типа |
| Пользовательские данные | `struct Name`, `{x = 1}` | Stable | Поддерживается field punning `{x, y}` |
| Время | `Time`, `Duration`; `1ns`, `10us`, `5ms`, `2s`, `3min`, `1h` | Experimental | Magnitude должна быть целой |
| Размер памяти | `ByteSize`; `64b`, `4kb`, `8mb`, `1gb`, `1tb` | Experimental | Бинарные множители |
| Угол | `Angle`; `90deg`, `0.25rad` | Experimental | Хранение в radians |
| Векторы | `Vec2`, `Vec3`, `Vec4` | Experimental | Компоненты `f32` |
| Задача | `Task`, `Task(Int)` | Experimental | Линейный owning handle |
| Канал | `Channel(Int)` | Experimental | Value-safe message type |
| Регион | `Memory` | Experimental | Capability, не обычное значение |
| Файл | `File`, `FileMode.Read/Write/Append/ReadWrite` | Experimental | Линейный owning handle; автоочистка scope |

Escapes `Char`: `\n`, `\r`, `\t`, `\0`, `\'`, `\\`.

Списки и struct-литералы могут занимать несколько строк: внутри `[...]` и
`{...}` перевод строки — layout. Formatter оставляет короткие литералы в одну
строку, а длиннее 120 колонок разбивает по элементу на строку.

## Операторы и выражения

| Группа | Формы | Результат/правило |
|---|---|---|
| Арифметика | `+ - * / ^` | Целые операции checked (`SC-RT-350`); вещественные сохраняют IEEE-поведение; specialized types имеют отдельную матрицу |
| Целочисленные слова | `div`, `mod` | Для целых checked; на Float `div` следует `/`, `mod` — `fmod` |
| Сравнение | `== != < > <= >=` | `Bool` |
| Логика | `and or xor not` | Канонические word operators |
| Symbolic logic | `&& \|\| !` | Поддерживается, word forms предпочтительнее |
| Одинарные `&` и `\|` | Lexer tokens без рабочей bitwise/logical semantics |
| Группировка | `(expression)` | Явный приоритет |
| Вызов | `name(a, b)` | Обычная функция или builtin |
| Qualified places | `data.items[i] = value`, `view data.field`, `edit data.field`, `data.text = read(path) on error { ... }` | Unicode CLI; nested fields, readonly/hidden/Memory checks |
| Метод | `value.method(a)` | Метод struct или специальная runtime operation |
| Поле | `value.field`, `my.field` | Чтение поля |
| Индекс | `items[i]`, `text[i]` | List element или `Symbol`; вне диапазона SC-RT-351/355 |

## Функции, labels и ошибки

| Форма | Канонический шаблон | Статус |
|---|---|---:|
| Функция без возврата | `fn log(Text value) { ... }` | Stable |
| Функция с возвратом | `fn add(Int a, Int b) returns Int { ... }` | Stable |
| Danger-функция | `danger fn load(Path path) returns Text { ... }` | Stable |
| Локальная функция | `local fn helper() { ... }` | Stable |
| Внешняя C-функция | `external fn c_add(i32 a, i32 b) returns i32` | Experimental; scalar/buffer ABI, без тела |
| Внешняя danger C-функция | `external danger fn c_read(i32 port) returns i32` | Experimental; C `int` status + `out`, обязательный `on error` |
| C-compatible value struct | `external struct Reading { i32 value }` | Experimental; fixed scalar fields, обычный C layout, by-value |
| Opaque C resource | `external resource Sensor` | Experimental; один owner, `view`/`edit`, освобождение через `move` |
| Read-only C buffer | `external fn sum(view Buffer(u8) data) returns u32` | Experimental; `const T *` + `size_t` |
| Mutable C buffer | `external danger fn fill(edit Buffer(u8) data)` | Experimental; `T *` + `size_t` |
| Legacy return type | `fn add(...) Int { ... }` | Compatibility |
| Возврат | `return value`, `return` | Stable |
| Код ошибки | `return error MissingFile` | Stable, только в `danger fn`; вариант со значением `0` (`Ok`) запрещён |
| Числовая метка | `label ErrorCode { Ok = 0 MissingFile = 1 }` | Stable; дискриминанты обязательны |
| Символический набор | `tag Status { Ready Busy }` | Stable; числовой контракт отсутствует |
| Danger recovery | `value = load(path) on error { ... }` | Stable |
| Fallible declaration | `new Type value = create() on error { return ... }` | Experimental; handler обязан завершить путь (`return`/`return error`, а в цикле — `break`/`continue`), binding существует только при success |
| Danger call без результата | `save() on error { ... }` | Stable |
| Read-only borrow | `fn inspect(view Canvas frame)`, `inspect(view frame)` | Experimental |
| Mutable borrow | `fn paint(edit Canvas frame)`, `paint(edit frame)` | Experimental |
| Передача ownership | `fn consume(move Canvas frame)`, `consume(move frame)` | Experimental |
| Возврат ownership | `return move frame` | Experimental |

`ErrorCode` обязан существовать, а его первым вариантом должен быть `Ok`.

`view` передаёт ссылку без права изменять объект через этот параметр. `edit`
даёт исключительный изменяемый доступ. Оба borrow завершаются вместе с
синхронным вызовом и не могут пересекать границу `run`.

## Ветвления и циклы

| Форма | Пример | Статус |
|---|---|---:|
| Условие | `if ready { ... } else { ... }` | Stable |
| Цепочка | `else if condition { ... }` | Stable |
| Сопоставление | `when value { is 1 { ... } else { ... } }` | Stable; для `label/tag` допустим `is Ready` |
| Условный цикл | `while condition { ... }` | Stable |
| Бесконечный цикл | `loop { ... }` | Stable |
| Канонический обход | `iterate items as item { ... }` | Stable |
| Числовой диапазон (`range`) | `iterate range(stop) as i { ... }`; также range(start, stop[, step]) | Без List; конец исключён, шаг не 0 |
| Альтернативный обход | `for item in items { ... }` | Stable |
| Управление циклом | `break`, `continue` | Stable |
| Пустой statement | `pass` | Stable |
| C-style loop | `for (i = 0; i < n; i++)` | Compatibility, semantic rejection |

## Struct и видимость

| Форма | Пример | Статус |
|---|---|---:|
| Struct | `struct Point { Float x Float y }` | Stable |
| Общий `label` | `label ExitCode { Success = 0 Failed = 1 }` | Stable numeric nominal type |
| Общий `tag` | `tag Status { Ready Busy }` | Stable symbolic nominal type |
| Скрытое поле | `hide Int secret` | Stable |
| Метод | `fn length() returns Float { ... }` внутри struct | Stable |
| Self access | `my.x` | Stable |
| Literal | `new Point p = {x = 1.0, y = 2.0}` | Stable |
| Field punning | `new Point p = {x, y}` | Stable |
| Поле результата вызова | `controls.key(Key.Escape).pressed`, `make().x` | Experimental; только чтение value-полей, owning-поля требуют именованной переменной |
| Локальный symbol | `local fn/struct` | Stable |
| Локальные nominal-типы | `local label Code { Ok = 0 }`, `local tag Status { Ready }` | Stable |

## Модули

| Форма | Статус | Примечание |
|---|---:|---|
| `import "./math.skd"` | Stable | Обрабатывается project pipeline |
| `math.add(1, 2)` | Stable | Квалификация по имени файла |
| `math.Point` | Stable | Квалифицированный тип |
| `math.SomeError` | Stable | Квалифицированный `ErrorCode` variant |
| `import "./x.skd" as x` | Stable | Alias локален импортирующему файлу |
| `import "package/path/x.skd"` | Experimental | `package` объявлен локальным путём в `[dependencies]` |
| Re-export | Future | Отсутствует |

## Text, List и I/O builtins

| Функция | Сигнатура | Возвращает | Статус |
|---|---|---|---:|
| `len` | `len(Text\|List)` | `Int` | Stable |
| `byte_len` | `byte_len(Text\|Path)` | `Int`, число bytes | Unicode rollout; O(1) |
| `split` | `split(Text, Text)` | `Text List` | Unicode rollout; `on error`, пустые поля сохраняются |
| `join` | `join(Text List, Text)` | `Text` | Unicode rollout; разделитель между элементами, пустой допустим |
| `replace` | `replace(Text, Text, Text)` | `Text` | Unicode rollout; все неперекрывающиеся matches, включая empty needle |
| `text_bytes` | `text_bytes(Text)` | `u8 List` | Самостоятельный array без C-терминатора |
| `text_from_utf8` | `text_from_utf8(u8 List)` | `Text` | Строгая UTF-8 validation, `on error` |
| `symbol_text` | `symbol_text(Symbol)` | `Text` | Unicode rollout; один scalar value в UTF-8 |
| `symbol_code` | `symbol_code(Symbol)` | `u32` | Unicode rollout; без аллокации |
| `symbol_from_text` | `symbol_from_text(Text)` | `Symbol` | Unicode rollout; ровно один scalar, `on error` |
| `symbol_from_code` | `symbol_from_code(integer)` | `Symbol` | Unicode rollout; проверка диапазона и суррогатов, `on error` |
| `contains` | `contains(Text, Text)` | `Bool` | Stable |
| `find` | `find(Text, Text)` | `Int` | Stable |
| `slice` | `slice(Text, Int, Int)` | `Text` | Stable |
| `concat` | `concat(Text, Text)` | `Text` | Stable |
| `args` | `args()` | `Text List` | Unicode CLI требует `on error` |
| `output` | `output(printable, ...)` | `Int` | Stable; 1+ аргументов без неявных разделителей, один перевод строки |
| `input` | `input(Text)` | `Text` | Unicode CLI требует `on error` |
| `read` | `read(Text\|Path)` | `Text` | Unicode CLI требует `on error` |
| `write` | `write(Text\|Path, Text) on error { ... }` | без результата | Stable; обязательный handler |
| `fs.open` | `fs.open(Text\|Path, FileMode)` | `File` | Experimental; только typed declaration + `on error` |
| `fs.list` | `fs.list(Text\|Path)` | `Path List` | Unicode CLI требует `on error` |
| `fs.working_directory` | `fs.working_directory()` | `Path` | Unicode CLI; требует `on error` |
| `fs.executable_directory` | `fs.executable_directory()` | `Path` | Unicode CLI; требует `on error` |
| `fs.join` | `fs.join(Text\|Path, Text\|Path)` | `Path` | Unicode CLI; лексическое соединение путей |
| `fs.is_dir` | `fs.is_dir(Text\|Path)` | `Bool` | Stable |
| `file.read_all` | `file.read_all()` | `Text` | Experimental; `on error`, owner/edit |
| `file.write` | `file.write(Text)` | без результата | Experimental; `on error`, owner/edit |
| `file.close` | `file.close()` | без результата | Experimental; `on error`, только owner |

List operations:

```skadi
items.push(value)
value = items.pop() on error {
    output("empty list")
}
```

## Math constants и builtins

`to_text(value)` возвращает owning Text для numeric/Bool/Symbol/Text, Angle,
Duration, ByteSize и Vec2/3/4. Output поддерживает эти же прикладные типы без
временного Text. Компактные единицы и округление: [Математика](math.md).

Constants без imports: `PI`, `TAU`, `E`, `EPSILON` (`Float`).

| Функция | Аргументы | Возвращает |
|---|---|---|
| `abs` | numeric | Сохраняет `Int`, иначе `Float` |
| `min`, `max` | numeric, numeric | Общий numeric type |
| `clamp` | numeric, numeric, numeric | Общий numeric type |
| `floor`, `ceil`, `round` | numeric | `Float` |
| `sign` | numeric | Сохраняет `Int`, иначе `Float` |
| `trunc`, `fract` | numeric | `Float` |
| `lerp` | numeric endpoints и t; либо два одинаковых VecN и numeric t | Float/f64 либо тот же VecN; без clamp |
| `inverse_lerp`, `smoothstep` | numeric, numeric, numeric | `Float` |
| `remap` | пять numeric | `Float` |
| `sqrt`, `root` | numeric; numeric, numeric | `Float` |
| `sin`, `cos`, `tan` | `Angle` | `Float` |
| `asin`, `acos`, `atan` | numeric | `Angle` |
| `atan2` | numeric, numeric | `Angle` |
| `normalize_angle` | `Angle` | `Angle` в `[-PI, PI)` |
| `angle_delta` | Angle from, Angle to | Кратчайшая разница в [-180deg, 180deg); tie -180deg |
| `lerp_angle` | Angle from, Angle to, numeric t | Кратчайший поворот, normalized [-180deg, 180deg); без clamp |
| `as_degrees` | Angle | Float в градусах; без необходимости работать в радианах |
| `rotate` | Vec2, Angle | Vec2 |
| `duration_from_seconds` | numeric seconds | Duration; checked declaration/assignment с on error |
| `is_nan`, `is_finite`, `is_infinite` | numeric или `Angle` | `Bool` |
| `deg_to_rad` | numeric degrees | `Angle` |
| `rad_to_deg`, `as_radians` | `Angle` | `Float` |
| `dot` | два одинаковых vector type | `Float` |
| `length`, `length_sq` | vector | `Float` |
| `normalize` | vector | Тот же vector type |
| `distance`, `distance_sq` | два одинаковых vector type | `Float` |
| `cross` | `Vec3`, `Vec3` | `Vec3` |

## Битовые операции

`bit_and`, `bit_or`, `bit_xor`, `bit_not`, `bit_shift_left`,
`bit_shift_right`, `bit_is_set`, `bit_set`, `bit_clear`, `bit_toggle` и
`bit_write` работают только с `i8..i64` и `u8..u64`. Binary operands должны
иметь один тип; подходящий литерал получает тип второго операнда. `Int` не
принимается, правый сдвиг всегда логический, индекс проверяется. Подробнее:
[целочисленная модель и биты](bits.md).

`wrapping_add`, `wrapping_sub`, `wrapping_mul` и `wrapping_neg` предоставляют
явную modulo-арифметику только для fixed-width integer типов. Обычные
`+ - * / div mod ^` и signed unary `-` проверяют ошибки; unsigned unary `-`
запрещён.

| Преобразование | Контракт | Статус |
|---|---|---:|
| `as_i8`, `as_i16`, `as_i32`, `as_i64` | Проверяемое numeric-преобразование в signed fixed-width target через объявление/assignment с `on error`; float должен быть конечным и целым | Experimental |
| `as_u8`, `as_u16`, `as_u32`, `as_u64` | Проверяемое numeric-преобразование в unsigned fixed-width target через объявление/assignment с `on error`; без усечения и modulo | Experimental |
| `as_int` | Проверяемое преобразование в целевой `Int` через объявление/assignment с `on error`; float должен быть конечным и целым, целые fixed-width проверяются по диапазону `Int` | Experimental |
| `as_f32` | Проверяемое сужение конечного numeric-значения через объявление/assignment с `on error` | Experimental |
| `as_f64` | Безопасное расширение numeric-значения в `f64` | Experimental |

Дробное значение в `Int` — только явно: `as_int(floor(...))`, `as_int(trunc(...))`
или `as_int(round(...))`; отдельной усекающей конверсии нет.

## Time, Memory, Task и Channel

| Форма | Смысл | Статус |
|---|---|---:|
| `now()` | Monotonic timestamp `Time` | Experimental |
| `elapsed(start)` | Прошедший `Duration` | Experimental |
| `sleep(duration)` | Blocking sleep | Experimental |
| `delay(duration)` | Alias-подобная blocking delay | Experimental |
| `as_nanoseconds(duration)` | Точное число наносекунд как `i64` | Experimental |
| `as_bytes(size)` | Точное число байтов как `i64` | Experimental |
| `Memory arena = memory(4kb)` | Fixed-capacity region | Experimental |
| `memory(4kb, allow grow)` | Segmented growing region | Experimental |
| `memory.child(1kb)` | Fixed child активного parent-region | Experimental |
| `memory.static(4kb)` | Root-only static buffer | Experimental |
| `place in arena { ... } on error { ... }` | Region placement/recovery | Experimental |
| `arena.reset()` | Очистка region | Experimental |
| `Task work = run worker()` | Запуск void task | Experimental |
| `Task(Int) work = run compute()` | Запуск task с результатом | Experimental |
| `result = wait work` | Join и получение результата | Experimental |
| `result = wait work for 250ms on error { ... }` | Timed wait; success поглощает handle, timeout сохраняет его в handler | Experimental |
| `stop work` | Cooperative stop request; будит blocking Channel operation | Experimental |
| `stopping` | Флаг внутри task function | Experimental |
| `Channel(Int) jobs = channel(8)` | Bounded channel owner | Experimental |
| `jobs.send(value)` | Blocking send | Experimental |
| `value = jobs.receive()` | Blocking receive | Experimental |
| `jobs.send(value) on error { ... }` | Обработка `close` или cancellation | Experimental |
| `value = jobs.receive() on error { ... }` | Обработка drain/cancellation; `stopping` различает stop | Experimental |
| `jobs.try_send(value)` | Неблокирующая попытка отправки, результат `Bool` | Experimental |
| `jobs.close()` | Owner закрывает поток; буфер дочитывается | Experimental |
| `jobs.send_for(value, 250ms) on error { ... }` | Blocking send с deadline | Experimental |
| `value = jobs.receive_for(250ms) on error { ... }` | Blocking receive с deadline | Experimental |
| `timed_out` | Причина timed Channel/Task handler; контекстный identifier | Experimental |
| `Interrupt tick = interrupts.periodic(10ms)` | Типизированный periodic source на host и ESP-IDF | Experimental |
| `Interrupt pin = interrupts.gpio(4, InterruptEdge.Falling, GpioPull.Up)` | GPIO IRQ source на ESP-IDF | Experimental |
| `on interrupt tick { jobs.try_send(1) }` | Строгий interrupt-safe handler | Experimental |

## Specialized arithmetic

| Тип | Разрешено |
|---|---|
| `Time` | `Time - Time -> Duration`, `Time +/- Duration -> Time`, comparisons |
| `Duration` | `+/- Duration`, integer `*`/`/` (Int/fixed), ratio двух `Duration`, comparisons |
| `ByteSize` | `+/- ByteSize`, integer `*`/`/` (Int/fixed), ratio двух `ByteSize`, comparisons |
| `Angle` | `+/- Angle`, scalar `*`/`/`, `Angle / Angle -> Float`, comparisons |
| Vector | Same-dimension `+/-`, unary `-`, scalar `*`/`/`, component access |

Смешивание specialized type с голым `Int/Float` запрещено, кроме явно
перечисленных scalar operations.

## Canvas v0 (`v1.2`, experimental)

| Форма | Назначение |
|---|---|
| `color(r, g, b, a)` | Создать `Color` из RGBA `0..255` |
| `color_hex("#rrggbb", a)` | Создать `Color` из hex и alpha |
| `Color.terminal_blue` | Мягкая 16-цветная терминальная палитра |
| `Color.r`, `Color.g`, `Color.b`, `Color.a` | Каналы `0..255` как `Int`; запись проверяет диапазон (`SC-RT-330`) |
| `rect(x, y, width, height)` | Создать `Rect` |
| `canvas(width, height)` | Создать software `Canvas` |
| `canvas.clear(color)` | Очистить кадр |
| `canvas.pixel(position, color)` | Пиксель |
| `canvas.line(from, to, color)` | Линия |
| `canvas.rect(area, color)` | Рамка прямоугольника |
| `canvas.fill_rect(area, color)` | Заполненный прямоугольник |
| `canvas.circle(center, radius, color)` | Окружность |
| `canvas.fill_circle(center, radius, color)` | Заполненный круг |
| `canvas.text(position, text, color[, scale])` | Bitmap-текст: ASCII/русская кириллица, Unicode scalars с fallback |
| `canvas.measure_text(text[, scale])` | Размер текстового блока как `Vec2`; не рисует |
| `canvas.checksum()` | Детерминированная проверка кадра как `Int`; зависит от настроенной ширины `Int` |
| `windows.open(title, width, height)` | Создать Win32 `Window` |
| `window.present(edit canvas)` | Показать Canvas с явным borrow |
| `window.is_open()` / `window.close()` | Lifecycle окна |
| `new Input controls = window.input` | Копируемый снимок ввода за кадр |
| `controls.key(Key.W)` | `ButtonState` клавиши: `down`, `pressed`, `released` |
| `controls.mouse` | `MouseInput` с `position`, `delta`, `wheel` |
| `mouse.button(MouseButton.Left)` | `ButtonState` кнопки мыши |

`Color` и `Rect` — value types. `Canvas` и `Window` — линейные ресурсы: они не
копируются, временно передаются через `view`/`edit`, а ownership передаётся
через `move`. Полный текущий контракт:
[Canvas и Visual Core](canvas.md).

## Не является рабочим синтаксисом

| Идея | Статус |
|---|---:|
| Отдельный `on error { ... }` | Reserved: recovery должен быть связан с danger-вызовом |
| Одинарные `&`, `\|` и общий `:` | Lexer-only tokens без текущей semantic формы |
| `allow grow` вне `memory(...)` | Не является общей языковой формой |
| Channel `select` и `try_receive` | Future |
| async/await, futures, task groups | Future |
| `Image`, `images.load_rgba8`, `Canvas.draw_image` | Desktop Unicode backend; готовый RGBA8, масштаб, поворот, Nearest/Linear |
| `Matrix2D`, Canvas ordered events/text input и non-Windows Window | Future |
| Generics, decorators, operator overloading | Conscious non-goals текущего языка |

Подробности: [полная справка](language-reference.md) и
[точный статус синтаксиса](syntax-status.md).

Подробные правила: [передача аргументов](argument-passing.md),
[изменение полей](data-access.md), [Symbol](symbols.md), [UTF-8-байты](text-bytes.md),
[Path](paths.md), [значения Task/Channel](concurrency-payloads.md).
