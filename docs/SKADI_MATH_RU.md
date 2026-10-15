# Математика

Math core доступен без imports.

## Реализованное ядро

Default Unicode CLI поддерживает scalar math, Angle, Vec2/3/4, Time/Duration
и ByteSize, включая обычные функции, struct/List и value-safe Task/Channel.
Experimental означает незамороженный API, а не отсутствие реализации.
Angle/VecN используют f32; Duration/Time и ByteSize — signed i64. Самостоятельные
значения этих типов не требуют heap allocation; Lists и новые Text-результаты
имеют отдельную стоимость хранения. Canvas/Window, напротив, являются ресурсами.

## Движение и длительность кадра

```skadi
new Vec2 velocity = {x = 120.0, y = 0.0}
new Duration step = 16ms
new Float seconds = step / 1s
new Vec2 displacement = velocity * seconds
new Angle heading = atan2(displacement.y, displacement.x)
new ByteSize budget = 2kb
output("dx: ", displacement.x, ", heading: ", rad_to_deg(heading), "deg")
output("step: ", step / 1ms, "ms, budget: ", as_bytes(budget), "b")
```

`Duration / Duration` уже даёт числовое отношение: `step / 1s` выражает секунды
без новой функции и без неявного смешивания единиц. Output принимает VecN,
Angle, Duration и ByteSize; Time напрямую не выводится.
Vector lerp, rotate(Vec2, Angle), angle_delta и lerp_angle реализованы.
Для углов используйте deg-литералы и as_degrees; радианы не обязательны.
Duration из дробных секунд создаётся через duration_from_seconds с on error.
Явный to_text(value) создаёт Text для файла, Canvas или дальнейшей обработки.
Готовый проект без окна: [applied-algebra](../examples/applied-algebra/README.md).
Из его директории доступны skadi check/build/run; из корня репозитория —
`skadi quick-run examples/applied-algebra/main.skd`.
Отношение длительностей является Float, не точным целым числом: для точного
количества наносекунд используйте as_nanoseconds. То же различие действует между
ByteSize ratio и точным as_bytes; красивое представление не меняет тип хранения.

## Читаемый вывод и Text

```skadi
new Vec2 point = {x = 1.0, y = 2.5}
output(point, " | ", 90deg, " | ", 16ms, " | ", 1536b)
// (1, 2.5) | 90deg | 16ms | 1.5kb
new Text caption = concat("Положение: ", to_text(point))
output(caption)
```

`output` печатает эти значения без временного Text; `to_text` создаёт owning
Text в текущем allocator. OOM следует обычным Memory/place/danger boundaries,
не требует отдельного on error для каждого вызова. Результат можно передать в
Canvas.text, write, List, Task или Channel. Output сохраняет прежний Int-статус
ошибки записи; конкатенация его аргументов не превращается в новую строку.

| Значение | Представление |
| --- | --- |
| Angle | Градусы с deg: 90deg; без автоматической нормализации |
| Vec2/3/4 | Компоненты в скобках: (1, 2.5), (1, 2, 3) |
| Duration | Крупнейшая подходящая единица ns/us/ms/s/min/h: 1500us -> 1.5ms |
| ByteSize | Крупнейшая подходящая бинарная единица b/kb/mb/gb/tb: 1536b -> 1.5kb |

Angle и компоненты векторов имеют до шести значащих цифр; очень большие/малые
значения могут использовать scientific notation. Duration/ByteSize имеют до
шести дробных знаков, без хвостовых нулей; округление ближайшее, половина от нуля.
Единица выбирается по модулю, округление на границе может повысить единицу.
Ноль: 0deg, 0ns, 0b; отрицательный floating zero показывается как 0.
NaN/Infinity: nan, inf, -inf. Десятичный разделитель — точка, независимо от locale.
У Angle суффикс сохраняется и для nonfinite значений: nandeg, infdeg, -infdeg.

`to_text` также принимает Int/fixed-width integers, Float/f64, Bool, Symbol и
Text. Целые сохраняют все цифры; вещественные используют тот же компактный
шестизначный формат. Bool: true/false; Symbol: соответствующий Unicode scalar,
включая NUL; Text копируется с сохранением содержимого и метаданных. Path, Char,
Time, Lists, структуры и ресурсы не преобразуются автоматически. Для байтов
есть text_from_utf8, для произвольного форматирования составьте строку явно.
Обычный output(Float/f64) пока сохраняет прежние шесть знаков после точки.

Это читаемое представление, не точная сериализация и не обещание обратного
парсинга. Оно не меняет хранимое значение: для точного числа наносекунд/байтов
используйте as_nanoseconds/as_bytes, для выбранной единицы — явное отношение.
Показанные 1.5ms/1.5kb являются строками вывода, а не новыми дробными literals.

## Математические константы

`PI`, `TAU`, `E`, `EPSILON` имеют тип `Float`.

```skadi
new Float circle = TAU
new Float tolerance = EPSILON
```

## Scalar math

```skadi
new Int magnitude = abs(-4)
new Float bounded = clamp(sensor, 0.0, 1.0)
new Float diagonal = sqrt(2.0)
new Float cube = root(27.0, 3.0)
new Int direction = sign(-12)
new Float fraction = fract(-1.25)
new Float mixed = lerp(10.0, 20.0, 0.25)
new Float voltage = remap(sensor, 0.0, 4095.0, 0.0, 3.3)
new Float fade = smoothstep(0.2, 0.8, signal)
```

`abs`, `min`, `max`, `clamp` сохраняют целый результат, если все аргументы
целые. `abs` сохраняет тип и ширину аргумента, включая unsigned типы.
Для минимального значения signed-типа положительный модуль непредставим:
программа завершается с numeric runtime error `SC-RT-350`, без wraparound.
`floor`, `ceil`, `round`, `trunc`, `fract`, `sqrt` и `root` возвращают
`Float`. `fract(x)` определён как `x - floor(x)`, поэтому `fract(-1.25) == 0.75`.

`lerp(a, b, t)` не ограничивает `t`; `inverse_lerp(a, b, value)` возвращает
позицию значения внутри диапазона; `remap(value, in_a, in_b, out_a, out_b)`
переносит её в другой диапазон. `smoothstep(edge_a, edge_b, value)` ограничивает
нормализованное значение диапазоном `0..1` и применяет плавную cubic-кривую.

## Углы

```skadi
new Angle heading = 90deg
new Float vertical = sin(heading)
new Float slope = tan(heading)
new Angle direction = atan2(y, x)
new Angle measured = asin(0.5)
new Angle wrapped = normalize_angle(direction)
new Float degrees = rad_to_deg(direction)
new Float radians = as_radians(direction)
```

`deg_to_rad(number)` и `atan2(y, x)` возвращают `Angle`. `rad_to_deg` принимает
`Angle`. `sin`, `cos` и `tan` требуют `Angle`; `asin`, `acos`, `atan` и `atan2`
возвращают `Angle`.

Ошибочные вещественные области следуют IEEE 754 и `math.h`, а не `on error`.
Используйте `is_nan`, `is_finite` и `is_infinite`, когда результат необходимо
проверить явно.

## Векторы

```skadi
new Vec2 velocity = {x = 3.0, y = 4.0}
new Float speed = length(velocity)
new Vec2 direction = normalize(velocity)
```

Vector builtins: `dot`, `length`, `length_sq`, `normalize`, `distance`,
`distance_sq`; `cross` принимает только два `Vec3`.

Полные bounded-контракты: [углы](angle.md) и [векторы](vectors.md).
`Matrix2D`, SIMD contract и generic vectors пока не реализованы.
