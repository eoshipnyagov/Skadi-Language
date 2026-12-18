# Углы в Skadi

<div class="skadi-hero">
  <div class="skadi-hero__types">
    <code>Angle</code>
  </div>
  <p class="skadi-hero__lead">Nominal-тип угла. Хранится как <code>f32</code> радианы, но в коде пишется в градусах: <code>90deg</code>.</p>
</div>

<div class="skadi-meta">
  <span class="skadi-meta__status">Experimental · v1.2</span>
  <span class="skadi-meta__field"><b>Появилось</b> v1.2</span>
  <span class="skadi-meta__field"><b>Обновлено</b> <!--@updated--></span>
  <span class="skadi-meta__field"><b>Коммит</b> <!--@commit--></span>
</div>

## Сводка {#summary}

<table class="skadi-summary">
  <thead>
    <tr><th>Возможность</th><th>Кратко</th><th>Статус</th></tr>
  </thead>
  <tbody>
    <tr><td>Литералы</td><td><code>90deg</code>, <code>0.25rad</code>; слитно</td><td><span class="skadi-pill">Experimental</span></td></tr>
    <tr><td>Арифметика</td><td><code>Angle ± Angle</code>, <code>* / Int/Float</code>, <code>Angle / Angle → Float</code></td><td><span class="skadi-pill">Experimental</span></td></tr>
    <tr><td>Преобразования</td><td><code>deg_to_rad</code>, <code>rad_to_deg</code>, <code>as_degrees</code>, <code>as_radians</code></td><td><span class="skadi-pill">Experimental</span></td></tr>
    <tr><td>Тригонометрия</td><td><code>sin/cos/tan(Angle)</code>, <code>asin/acos/atan → Angle</code></td><td><span class="skadi-pill">Experimental</span></td></tr>
    <tr><td>Кратчайший поворот</td><td><code>angle_delta</code>, <code>lerp_angle</code></td><td><span class="skadi-pill">Experimental</span></td></tr>
    <tr><td>Передача</td><td>value-safe в struct/List/Task/Channel</td><td><span class="skadi-pill">Experimental</span></td></tr>
  </tbody>
</table>

## Зачем Angle {#why}

Единица и назначение значения остаются видимыми в коде и проверяются semantic pass:
`Angle` не алиас `Float`. В пользовательском коде градусы удобнее радиан — знание
радиан для записи и чтения не требуется.

<div class="skadi-rationale">
  <div class="skadi-rationale__label">Причины ключевых решений</div>
  <ul>
    <li><strong>Градусы в коде, радианы внутри.</strong> Хранится как <code>f32</code> radians, но литералы пишутся в <code>deg</code>/<code>rad</code>.</li>
    <li><strong>Нет неявных <code>Float ↔ Angle</code>.</strong> Обычный numeric аргумент не считается неявными радианами.</li>
  </ul>
</div>

## Быстрый пример {#quick}

```skadi
new Angle heading = 45deg
new Float x = cos(heading)
new Float y = sin(heading)
new Angle measured = atan2(y, x)
new Float measured_degrees = as_degrees(measured)
```

## Литералы {#literals}

```skadi
new Angle quarter_turn = 90deg
new Angle phase = 0.25rad
```

Литерал пишется слитно (`90 deg` не входит). Значение должно помещаться в finite
`f32`. Отрицательный угол — обычный унарный минус: `-45deg`.

## Арифметика {#arithmetic}

| Выражение | Результат |
|---|---|
| `Angle + Angle`, `Angle - Angle` | `Angle` |
| `Angle * Int/Float` | `Angle` |
| `Angle / Int/Float` | `Angle` |
| `Angle / Angle` | `Float` |
| сравнения двух `Angle` | `Bool` |

`div`, `mod` и неявные `Float ↔ Angle` conversions запрещены.

## Создание и преобразование {#conversions}

```skadi
new Angle literal = 30deg
new Angle converted = deg_to_rad(30.0)
new Angle measured = atan2(1.0, 1.0)
new Float degrees = rad_to_deg(measured)
```

<div class="skadi-builtins__head">
<span>Функция</span>
<span>Аргументы</span>
<span>Результат</span>
<span>Назначение</span>
</div>

<details class="skadi-builtin" markdown="1">
<summary>
<span class="skadi-builtin__fn">deg_to_rad</span>
<span><code>Int</code>/<code>Float</code></span>
<span><code>Angle</code></span>
<span>градусы в угол</span>
</summary>
</details>

<details class="skadi-builtin" markdown="1">
<summary>
<span class="skadi-builtin__fn">rad_to_deg</span>
<span><code>Angle</code></span>
<span><code>Float</code></span>
<span>угол в градусы</span>
</summary>

То же под именем `as_degrees`.
</details>

<details class="skadi-builtin" markdown="1">
<summary>
<span class="skadi-builtin__fn">as_radians</span>
<span><code>Angle</code></span>
<span><code>Float</code></span>
<span>угол в радианы</span>
</summary>
</details>

<details class="skadi-builtin" markdown="1">
<summary>
<span class="skadi-builtin__fn">normalize_angle</span>
<span><code>Angle</code></span>
<span><code>Angle</code></span>
<span>к диапазону [-PI, PI)</span>
</summary>
</details>

`sin(Angle)`, `cos(Angle)`, `tan(Angle)` возвращают `Float`; `asin`, `acos`, `atan`
принимают numeric и возвращают `Angle`. Доменные ошибки следуют IEEE 754 / `math.h`
(`asin(2.0)` → `NaN`), проверяются через `is_nan`/`is_finite`/`is_infinite`.

## Кратчайший поворот {#delta}

```skadi
new Angle turn = angle_delta(350deg, 10deg)
new Angle middle = lerp_angle(350deg, 10deg, 0.5)
output(as_degrees(turn))   // около 20 градусов
output(as_degrees(middle)) // около 0 градусов
```

`angle_delta(from, to)` — кратчайшая знаковая разница; `lerp_angle` идёт по этому
пути, `t` не ограничен (экстраполяция допустима). Результаты нормализованы в
`[-180deg, 180deg)`; ровно половина оборота — `-180deg`.

## Контейнеры {#containers}

```skadi
fn calculate() returns Angle {
    return 90deg
}

Task(Angle) calculation_task = run calculate()
new Angle result = wait calculation_task
new Angle List headings = [45deg, result]
```

<details class="skadi-spoiler" markdown="1">
<summary>Ограничения MVP</summary>

Нет общей dimensional algebra и angular velocity, нет специального fixed-point
представления. Проверяемый пример: `benchmarks/bench_15_angle_navigation.skd`.
</details>
