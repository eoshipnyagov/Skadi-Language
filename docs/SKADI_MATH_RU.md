# Математика в Skadi

<div class="skadi-hero">
  <div class="skadi-hero__types">
    <code>math</code>
  </div>
  <p class="skadi-hero__lead">Math core доступен без imports: скалярные функции, константы, углы и векторы.</p>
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
    <tr><td>Константы</td><td><code>PI</code>, <code>TAU</code>, <code>E</code>, <code>EPSILON</code> — <code>Float</code></td><td><span class="skadi-pill">Stable</span></td></tr>
    <tr><td>Scalar math</td><td><code>abs</code>, <code>clamp</code>, <code>sqrt</code>, <code>lerp</code>, <code>smoothstep</code>…</td><td><span class="skadi-pill">Stable</span></td></tr>
    <tr><td>Углы</td><td><code>sin/cos/tan(Angle)</code>, <code>atan2 → Angle</code></td><td><span class="skadi-pill">Stable</span></td></tr>
    <tr><td>Векторы</td><td><code>dot</code>, <code>length</code>, <code>cross</code>…</td><td><span class="skadi-pill">Experimental</span></td></tr>
    <tr><td>Вывод</td><td><code>output</code>/<code>to_text</code> — компактное представление единиц</td><td><span class="skadi-pill">Stable</span></td></tr>
  </tbody>
</table>

## Зачем math core {#why}

Единый набор функций без imports: обычная арифметика, скалярные helper-функции,
тригонометрия для `Angle` и операции над `VecN`. Experimental означает
незамороженный API, а не отсутствие реализации.

<div class="skadi-rationale">
  <div class="skadi-rationale__label">Причины ключевых решений</div>
  <ul>
    <li><strong>Типы сохраняют единицу.</strong> <code>Angle</code>/<code>VecN</code> — не алиасы <code>Float</code>; вывод и преобразования делают единицу явной.</li>
    <li><strong>Ошибки следуют IEEE.</strong> Вещественные доменные ошибки идут через <code>math.h</code>, а не через <code>on error</code>.</li>
  </ul>
</div>

## Движение и длительность кадра {#frame}

```skadi
new Vec2 velocity = {x = 120.0, y = 0.0}
new Duration step = 16ms
new Float seconds = step / 1s
new Vec2 displacement = velocity * seconds
new Angle heading = atan2(displacement.y, displacement.x)
new ByteSize budget = 2kb
output("dx: ", displacement.x, ", heading: ", rad_to_deg(heading), "deg")
```

`Duration / Duration` даёт числовое отношение: `step / 1s` выражает секунды без
новой функции и без неявного смешивания единиц.

## Математические константы {#constants}

```skadi
new Float circle = TAU
new Float tolerance = EPSILON
```

`PI`, `TAU`, `E`, `EPSILON` имеют тип `Float`.

## Scalar math {#scalar}

<div class="skadi-builtins__head">
<span>Функция</span>
<span>Аргументы</span>
<span>Результат</span>
<span>Назначение</span>
</div>

<details class="skadi-builtin" markdown="1">
<summary>
<span class="skadi-builtin__fn">abs</span>
<span>число</span>
<span>тот же тип</span>
<span>модуль</span>
</summary>

Сохраняет тип и ширину, включая unsigned. Для минимального signed-значения модуль непредставим — `SC-RT-350`.
</details>

<details class="skadi-builtin" markdown="1">
<summary>
<span class="skadi-builtin__fn">min / max / clamp</span>
<span>числа</span>
<span>тот же тип</span>
<span>минимум / максимум / ограничение</span>
</summary>

Сохраняют целый результат, если все аргументы целые.
</details>

<details class="skadi-builtin" markdown="1">
<summary>
<span class="skadi-builtin__fn">floor / ceil / round / trunc</span>
<span><code>Float</code></span>
<span><code>Float</code></span>
<span>округление</span>
</summary>
</details>

<details class="skadi-builtin" markdown="1">
<summary>
<span class="skadi-builtin__fn">fract</span>
<span><code>Float</code></span>
<span><code>Float</code></span>
<span>дробная часть</span>
</summary>

`fract(x) = x - floor(x)`, поэтому `fract(-1.25) == 0.75`.
</details>

<details class="skadi-builtin" markdown="1">
<summary>
<span class="skadi-builtin__fn">sqrt / root</span>
<span><code>Float</code></span>
<span><code>Float</code></span>
<span>квадратный / n-й корень</span>
</summary>
</details>

<details class="skadi-builtin" markdown="1">
<summary>
<span class="skadi-builtin__fn">sign</span>
<span>число</span>
<span>тот же тип</span>
<span>знак числа</span>
</summary>
</details>

<details class="skadi-builtin" markdown="1">
<summary>
<span class="skadi-builtin__fn">lerp / inverse_lerp</span>
<span>числа</span>
<span>число</span>
<span>интерполяция / позиция в диапазоне</span>
</summary>

`lerp(a, b, t)` не ограничивает `t`; `inverse_lerp(a, b, value)` возвращает позицию значения.
</details>

<details class="skadi-builtin" markdown="1">
<summary>
<span class="skadi-builtin__fn">remap</span>
<span>числа</span>
<span>число</span>
<span>перенос в другой диапазон</span>
</summary>

`remap(value, in_a, in_b, out_a, out_b)`.
</details>

<details class="skadi-builtin" markdown="1">
<summary>
<span class="skadi-builtin__fn">smoothstep</span>
<span>числа</span>
<span><code>Float</code></span>
<span>плавная cubic-кривая</span>
</summary>

Ограничивает нормализованное значение диапазоном `0..1` и применяет cubic-кривую.
</details>

## Углы {#angles}

```skadi
new Angle heading = 90deg
new Float vertical = sin(heading)
new Angle direction = atan2(y, x)
new Angle wrapped = normalize_angle(direction)
new Float degrees = rad_to_deg(direction)
```

`sin`, `cos`, `tan` требуют `Angle`; `asin`, `acos`, `atan`, `atan2` возвращают
`Angle`. Ошибочные вещественные области следуют IEEE 754 / `math.h`. Подробнее:
[углы](angle.md).

## Векторы {#vectors}

```skadi
new Vec2 velocity = {x = 3.0, y = 4.0}
new Float speed = length(velocity)
new Vec2 direction = normalize(velocity)
```

Vector builtins: `dot`, `length`, `length_sq`, `normalize`, `distance`,
`distance_sq`; `cross` — только два `Vec3`. Подробнее: [векторы](vectors.md).

<details class="skadi-spoiler" markdown="1">
<summary>Читаемый вывод и Text</summary>

`output` печатает Angle/VecN/Duration/ByteSize без временного Text; `to_text`
создаёт owning Text в текущем allocator. Представление читаемое, а не сериализация:
точное число наносекунд/байтов — через `as_nanoseconds`/`as_bytes`.

Angle и компоненты векторов — до шести значащих цифр; Duration/ByteSize — до шести
дробных знаков. `Matrix2D`, SIMD contract и generic vectors пока не реализованы.
</details>
