# Векторы в Skadi

<div class="skadi-hero">
  <div class="skadi-hero__types">
    <code>Vec2</code><code>Vec3</code><code>Vec4</code>
  </div>
  <p class="skadi-hero__lead">Встроенные <abbr class="skadi-term" data-tip="тип, значение которого копируется целиком при присваивании и передаче, а не ссылка на объект">value-типы</abbr> с компонентами <code>f32</code>. Размерность — часть типа: значения разных размерностей не смешиваются неявно.</p>
</div>

<div class="skadi-meta">
  <span class="skadi-meta__status skadi-meta__status--exp">Experimental · v1.2</span>
  <span class="skadi-meta__field"><b>Появилось</b> v1.2</span>
  <span class="skadi-meta__field"><b>Обновлено</b> <!--@updated--></span>
  <span class="skadi-meta__field"><b>Коммит</b> <!--@commit--></span>
</div>

## Сводка {#summary}

<table class="skadi-summary">
  <thead>
    <tr>
      <th>Возможность</th>
      <th>Кратко</th>
      <th>Статус</th>
    </tr>
  </thead>
  <tbody>
    <tr><td><code>Vec2</code>/<code>Vec3</code>/<code>Vec4</code></td><td>value-тип из <code>f32</code>; размерность — часть типа</td><td><span class="skadi-pill skadi-pill--exp">Experimental</span></td></tr>
    <tr><td>Литерал</td><td><code>{x = 10.0, y = 20.0}</code>; поля обязаны быть точными</td><td><span class="skadi-pill skadi-pill--exp">Experimental</span></td></tr>
    <tr><td>Компоненты</td><td>чтение/запись <code>x</code>/<code>y</code>/<code>z</code>/<code>w</code>; принимают <code>Int</code> или <code>Float</code></td><td><span class="skadi-pill skadi-pill--exp">Experimental</span></td></tr>
    <tr><td>Операторы</td><td><code>+ - * /</code> со скаляром; без покомпонентных <code>* /</code> и сравнений</td><td><span class="skadi-pill skadi-pill--exp">Experimental</span></td></tr>
    <tr><td><code>dot</code> / <code>length</code> / <code>length_sq</code></td><td>метрики вектора</td><td><span class="skadi-pill skadi-pill--exp">Experimental</span></td></tr>
    <tr><td><code>normalize</code></td><td>единичный вектор; нулевой вход даёт нулевой вектор</td><td><span class="skadi-pill skadi-pill--exp">Experimental</span></td></tr>
    <tr><td><code>distance</code> / <code>distance_sq</code></td><td>расстояние между двумя векторами</td><td><span class="skadi-pill skadi-pill--exp">Experimental</span></td></tr>
    <tr><td><code>cross</code></td><td>векторное произведение, только <code>Vec3</code></td><td><span class="skadi-pill skadi-pill--exp">Experimental</span></td></tr>
    <tr><td><code>lerp</code></td><td>линейная интерполяция, допускает экстраполяцию</td><td><span class="skadi-pill skadi-pill--exp">Experimental</span></td></tr>
    <tr><td><code>rotate</code></td><td>поворот <code>Vec2</code> на <code>Angle</code></td><td><span class="skadi-pill skadi-pill--exp">Experimental</span></td></tr>
    <tr><td>Вывод</td><td><code>output</code>/<code>to_text</code> компактно: <code>(1, 2.5)</code></td><td><span class="skadi-pill skadi-pill--exp">Experimental</span></td></tr>
    <tr><td>Передача</td><td>value-safe в struct/List/аргументах/<code>Task</code>/<code>Channel</code></td><td><span class="skadi-pill skadi-pill--exp">Experimental</span></td></tr>
  </tbody>
</table>

## Зачем векторы в языке {#why-vectors}

Векторы — первый специализированный value-тип для графики, игр и навигации.
До них та же логика писалась парами или тройками `Float`: отдельные переменные,
ручные арифметические операции и нечитаемые сигнатуры. Тип фиксирует размерность
и набор полей, поэтому несовпадение размерностей компилятор ловит на месте, а не
в рантайме.

<div class="skadi-rationale">
  <div class="skadi-rationale__label">Причины ключевых решений</div>
  <ul>
    <li><strong>Value-семантика.</strong> Вектор — <abbr class="skadi-term" data-tip="Plain Old Data — простые данные без ресурсов и скрытых инвариантов; их безопасно копировать по значению">POD-данные</abbr> без ресурсов, поэтому копируется по значению. Это делает его безопасным снимком для <code>Task</code>/<code>Channel</code> без общего изменяемого хранилища.</li>
    <li><strong>Компоненты <code>f32</code>.</strong> Баланс производительности и точности для графики и игр; двойной точности там обычно не нужно.</li>
    <li><strong><code>normalize</code> возвращает ноль вместо <code>NaN</code>.</strong> Чтобы не плодить непредсказуемый <code>NaN</code> в обычном безопасном сценарии.</li>
  </ul>
</div>

## Тип и создание {#creation}

```skadi
new Vec2 position = {x = 10.0, y = 20.0}
new Vec3 direction = {x = 1.0, y = 0.0, z = 0.0}
new Vec4 weights = {x = 1.0, y = 2.0, z = 3.0, w = 4.0}
```

| Свойство | Значение |
|---|---|
| Формы | `Vec2`, `Vec3`, `Vec4` |
| Компоненты | `f32` |
| Литерал | структурный, набор полей обязателен: `x/y`, `x/y/z`, `x/y/z/w` |

<abbr class="skadi-term" data-tip="создание значения вызовом типа как функции, например Vec3(1.0, 2.0, 3.0)">Конструкторная форма</abbr> `Vec3(...)` и <abbr class="skadi-term" data-tip="выбор или перестановка компонент вектора через суффикс, например value.xy">swizzling</abbr> (`value.xy`) в <abbr class="skadi-term" data-tip="Minimum Viable Product — минимально жизнеспособный объём фичи">MVP</abbr> не входят.

<div class="skadi-impl"><span class="skadi-impl__label">Реализация</span><a href="https://github.com/eoshipnyagov/Skadi-Language/blob/master/src/codegen/runtime_vectors.rs">runtime_vectors.rs</a> · <a href="https://github.com/eoshipnyagov/Skadi-Language/blob/master/src/semantic_analysis.rs">semantic_analysis.rs</a></div>

## Компоненты {#components}

```skadi
new Float horizontal = position.x  // читаем компоненту
position.y = 24.0                 // записываем компоненту
```

Компоненты принимают `Int` или `Float` и читаются как `Float`.

<div class="skadi-impl"><span class="skadi-impl__label">Реализация</span><a href="https://github.com/eoshipnyagov/Skadi-Language/blob/master/src/semantic_analysis.rs">semantic_analysis.rs</a> · <a href="https://github.com/eoshipnyagov/Skadi-Language/blob/master/src/codegen/unicode_lowering/vectors.rs">unicode_lowering/vectors.rs</a></div>

## Операторы {#operators}

| Операция | Форма | Результат |
|---|---|---|
| Сложение | `VecN + VecN` | та же размерность |
| Вычитание | `VecN - VecN` | та же размерность |
| Унарный минус | `-VecN` | та же размерность |
| Умножение на скаляр | `VecN * s`, `s * VecN` | та же размерность |
| Деление на скаляр | `VecN / s` | та же размерность |

```skadi
new Vec2 position = {x = 10.0, y = 20.0}
new Vec2 target = {x = 30.0, y = 50.0}
new Vec2 delta = target - position
new Vec2 halfway = position + (delta * 0.5)
```

Покомпонентные `VecN * VecN`, `VecN / VecN`, операторы порядка и равенства не
поддерживаются. Деление на нулевой скаляр следует обычному поведению C `float`.

<div class="skadi-impl"><span class="skadi-impl__label">Реализация</span><a href="https://github.com/eoshipnyagov/Skadi-Language/blob/master/src/codegen/unicode_lowering/vectors.rs">unicode_lowering/vectors.rs</a> · <a href="https://github.com/eoshipnyagov/Skadi-Language/blob/master/src/semantic_analysis.rs">semantic_analysis.rs</a></div>

## Встроенные функции {#builtins}

<div class="skadi-builtins__head">
<span>Функция</span>
<span>Аргументы</span>
<span>Результат</span>
<span>Назначение</span>
</div>

<details class="skadi-builtin" markdown="1">
<summary>
<span class="skadi-builtin__fn">dot</span>
<span>два <code>VecN</code> одной размерности</span>
<span><code>Float</code></span>
<span>проекция и угол между векторами</span>
</summary>

Произведение длин на косинус угла между векторами. Равно `0` для
перпендикулярных векторов. Нужно для проекций, угла между векторами и
проверки сонаправленности.
</details>

<details class="skadi-builtin" markdown="1">
<summary>
<span class="skadi-builtin__fn">length, length_sq</span>
<span><code>VecN</code></span>
<span><code>Float</code></span>
<span>длина и её квадрат</span>
</summary>

`length` — евклидова длина; считается через `hypotf`, поэтому устойчива к
переполнению на больших и малых масштабах. `length_sq` возвращает квадрат
длины без извлечения корня — быстрее, когда нужно только сравнивать длины.
Оба результата — `f32`, поэтому непредставимые квадраты могут давать IEEE
overflow/underflow. SIMD и матрицы этот этап не добавляет.
</details>

<details class="skadi-builtin" markdown="1">
<summary>
<span class="skadi-builtin__fn">normalize</span>
<span><code>VecN</code></span>
<span>тот же <code>VecN</code></span>
<span>единичный вектор направления</span>
</summary>

`normalize` масштабирует по максимальному модулю компоненты перед
вычислением нормы. Это сохраняет направление конечных ненулевых векторов и
на очень больших и малых масштабах. Для нулевого входа возвращается нулевой
вектор.

```skadi
new Vec2 zero = {x = 0.0, y = 0.0}
new Vec2 n = normalize(zero)  // (0, 0), а не NaN
```

<div class="skadi-rationale">
<div class="skadi-rationale__label">Почему не <code>NaN</code></div>
<p>Нулевой вектор не имеет направления, поэтому норма математически не определена. Возврат <code>(0, 0, 0)</code> вместо <code>NaN</code> исключает непредсказуемый <code>NaN</code> в обычном безопасном сценарии — ошибка проявляется как «нулевой результат», а не как заражение дальнейших вычислений.</p>
</div>
</details>

<details class="skadi-builtin" markdown="1">
<summary>
<span class="skadi-builtin__fn">distance, distance_sq</span>
<span>два <code>VecN</code> одной размерности</span>
<span><code>Float</code></span>
<span>расстояние и его квадрат</span>
</summary>

`distance` — евклидово расстояние между двумя векторами. `distance_sq` — его
квадрат без корня, для быстрого сравнения дистанций (что ближе, что дальше).
</details>

<details class="skadi-builtin" markdown="1">
<summary>
<span class="skadi-builtin__fn">cross</span>
<span>два <code>Vec3</code></span>
<span><code>Vec3</code></span>
<span>перпендикуляр к паре векторов</span>
</summary>

Только для `Vec3`. Возвращает вектор, перпендикулярный обоим аргументам: для
`east` и `north` это `up`. Порядок аргументов задаёт направление результата.
</details>

<details class="skadi-builtin" markdown="1">
<summary>
<span class="skadi-builtin__fn">lerp</span>
<span>два <code>VecN</code> и число t</span>
<span>тот же <code>VecN</code></span>
<span>интерполяция и экстраполяция</span>
</summary>

`lerp` смешивает компоненты и допускает экстраполяцию (`t` за пределами
`[0, 1]`). Промежуточные вычисления в double предотвращают лишнее
переполнение разности конечных `f32` точек; результат по-прежнему `VecN`
из `f32`.

```skadi
new Vec2 start = {x = 0.0, y = 0.0}
new Vec2 finish = {x = 10.0, y = 20.0}
new Vec2 middle = lerp(start, finish, 0.5)  // (5, 10) — середина
new Vec2 beyond = lerp(start, finish, 2.0)  // (20, 40) — экстраполяция
```
</details>

<details class="skadi-builtin" markdown="1">
<summary>
<span class="skadi-builtin__fn">rotate</span>
<span><code>Vec2</code> и <code>Angle</code></span>
<span><code>Vec2</code></span>
<span>поворот направления на угол</span>
</summary>

`rotate` использует обычную математическую ориентацию: `(1, 0)` при `+90deg`
становится примерно `(0, 1)`. На Canvas ось `y` направлена вниз, поэтому
положительный поворот выглядит по часовой стрелке.

```skadi
new Vec2 east = {x = 1.0, y = 0.0}
new Vec2 turned = rotate(east, 90deg)
output(turned.y)  // ≈ 1.0
```

Аргументы вычисляются один раз слева направо; операции не создают `List`/`Text`
и не выделяют память.
</details>

## Семантика значения и границы {#value-semantics}

Векторы копируются по значению и являются value-safe. Их можно использовать в
структурах, `List`, аргументах и результатах функций, `Task(VecN)` и
`Channel(VecN)`.

```skadi
fn axis() returns Vec3 {
    return {x = 1.0, y = 0.0, z = 0.0}
}

Task(Vec3) axis_task = run axis()
new Vec3 result = wait axis_task
new Vec3 List axes = [result]
```

`output(VecN)` выводит компоненты компактно: `(1, 2.5)`. `to_text(VecN)` создаёт
`Text` с тем же форматом для Canvas/файла; до шести значащих цифр, не сериализация.

<details class="skadi-spoiler" markdown="1">
  <summary>Понижение в C и границы MVP</summary>

  Каждый тип понижается в небольшой C `struct` из `float`, а операции — во
  вспомогательные функции. `length`, `normalize` и `distance` используют `math.h`.

  В MVP не входят матрицы, обобщённые векторы, SIMD-специфичное понижение,
  swizzling, перегрузка операторов и отдельные `f32`-векторы.

  Проверяемый пример: `benchmarks/bench_16_vector_navigation.skd`.
</details>
