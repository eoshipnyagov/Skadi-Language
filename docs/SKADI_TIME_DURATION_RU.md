# Время и длительности в Skadi

<div class="skadi-hero">
  <div class="skadi-hero__types">
    <code>Time</code><code>Duration</code>
  </div>
  <p class="skadi-hero__lead">Точка на монотонном таймере и разница между точками. Хранятся как <code>i64</code> наносекунд.</p>
</div>

<div class="skadi-meta">
  <span class="skadi-meta__status">Experimental · v1.3</span>
  <span class="skadi-meta__field"><b>Появилось</b> v1.3</span>
  <span class="skadi-meta__field"><b>Обновлено</b> <!--@updated--></span>
  <span class="skadi-meta__field"><b>Коммит</b> <!--@commit--></span>
</div>

## Сводка {#summary}

<table class="skadi-summary">
  <thead>
    <tr><th>Возможность</th><th>Кратко</th><th>Статус</th></tr>
  </thead>
  <tbody>
    <tr><td><code>Time</code></td><td>точка на monotonic clock</td><td><span class="skadi-pill">Experimental</span></td></tr>
    <tr><td><code>Duration</code></td><td>длительность / разница двух Time</td><td><span class="skadi-pill">Experimental</span></td></tr>
    <tr><td>Литералы</td><td><code>25ms</code>, <code>2s</code>, <code>3min</code>, <code>1h</code>…</td><td><span class="skadi-pill">Experimental</span></td></tr>
    <tr><td>Builtins</td><td><code>now</code>, <code>elapsed</code>, <code>duration_from_seconds</code>, <code>sleep</code>, <code>delay</code></td><td><span class="skadi-pill">Experimental</span></td></tr>
    <tr><td>Арифметика</td><td><code>Time ± Duration</code>, <code>Time − Time</code>, <code>Duration / Duration</code></td><td><span class="skadi-pill">Experimental</span></td></tr>
    <tr><td>Передача</td><td>value-safe в struct/List/Task/Channel</td><td><span class="skadi-pill">Experimental</span></td></tr>
  </tbody>
</table>

## Зачем Time и Duration {#why}

Два nominal-типа отделяют «точку времени» от «интервала»: `Time` — точка на
monotonic clock, `Duration` — длительность или разница между двумя `Time`. Они не
алиасы `Int` и не смешиваются с обычными числами неявно.

<div class="skadi-rationale">
  <div class="skadi-rationale__label">Причины ключевых решений</div>
  <ul>
    <li><strong>Monotonic clock.</strong> Значение подходит для интервалов и deadline, но не является Unix timestamp и не даёт календарную дату.</li>
    <li><strong>Унарный минус только у Duration.</strong> Точка времени — не интервал, поэтому <code>-Time</code> запрещён.</li>
  </ul>
</div>

## Быстрый пример {#quick}

```skadi
new Time started_at = now()
sleep(5ms)
new Duration measured = elapsed(started_at)
new Bool completed = measured >= 5ms
output(completed)
```

## Литералы Duration {#literals}

```skadi
new Duration debounce = 25ms
new Duration timeout = 2s
new Duration maintenance = 3min
new Duration sensor_pulse = 10us
new Duration session = 1h
```

Число и единица пишутся слитно (`1.5s` и `1 s` не входят). Единицы: `ns`, `us`,
`ms`, `s`, `min`, `h`. Компилятор проверяет переполнение при переводе литерала.

## Внутреннее представление {#repr}

`Time` и `Duration` понижаются в signed `i64` наносекунд. Наносекунда — точность
представления, не обещание физической точности: `sleep(1ns)` округляется до
разрешения таймера платформы.

## Builtins {#builtins}

<div class="skadi-builtins__head">
<span>Функция</span>
<span>Аргументы</span>
<span>Результат</span>
<span>Назначение</span>
</div>

<details class="skadi-builtin" markdown="1">
<summary>
<span class="skadi-builtin__fn">now</span>
<span>—</span>
<span><code>Time</code></span>
<span>текущая точка monotonic clock</span>
</summary>

```skadi
new Time checkpoint = now()
```
</details>

<details class="skadi-builtin" markdown="1">
<summary>
<span class="skadi-builtin__fn">elapsed</span>
<span><code>Time</code></span>
<span><code>Duration</code></span>
<span>время с момента</span>
</summary>

Эквивалент безопасного `now() - started_at`; при нарушении monotonic contract возвращает ноль, а не отрицательное значение.
</details>

<details class="skadi-builtin" markdown="1">
<summary>
<span class="skadi-builtin__fn">duration_from_seconds</span>
<span>numeric</span>
<span><code>Duration</code> · on error</span>
<span>из дробных секунд</span>
</summary>

Дробные секунды округляются к ближайшей наносекунде; NaN/Infinity и выход за i64 — через `on error`.
</details>

<details class="skadi-builtin" markdown="1">
<summary>
<span class="skadi-builtin__fn">sleep / delay</span>
<span><code>Duration</code></span>
<span><code>Int</code></span>
<span>блокирующее ожидание</span>
</summary>

На desktop host обе блокируют текущий OS thread и при успехе возвращают `0`. Нулевая или отрицательная длительность завершается сразу.
</details>

<details class="skadi-builtin" markdown="1">
<summary>
<span class="skadi-builtin__fn">as_nanoseconds</span>
<span><code>Duration</code></span>
<span><code>i64</code></span>
<span>точное число наносекунд</span>
</summary>

Точное явное преобразование; читаемое представление — компактная единица (1500us → 1.5ms).
</details>

## Допустимая арифметика {#arithmetic}

| Выражение | Результат |
|---|---|
| `Duration + Duration`, `Duration - Duration` | `Duration` |
| `Duration * integer` | `Duration` |
| `Duration / integer` | `Duration` |
| `Duration / Duration` | `Float` |
| `Time + Duration` | `Time` |
| `Time - Duration` | `Time` |
| `Time - Time` | `Duration` |

Сравнения `== != < <= > >=` разрешены между двумя `Time` или двумя `Duration`.
`Time + Time` и сложение `Duration` с обычным числом не поддерживаются.

## Контейнеры {#containers}

`Time` и `Duration` — value-safe: поля структур, списки, аргументы, результаты,
`Task(T)` и `Channel(T)`.

```skadi
fn measure(Duration budget) returns Duration {
    new Time started_at = now()
    sleep(budget)
    return elapsed(started_at)
}

Task(Duration) measurement_task = run measure(5ms)
new Duration measured = wait measurement_task
```

<details class="skadi-spoiler" markdown="1">
<summary>Platform runtime и ограничения</summary>

C backend: Windows — `QueryPerformanceCounter`/`Sleep`; POSIX — `clock_gettime(CLOCK_MONOTONIC)`
и retry вокруг `nanosleep`; ESP-IDF — `esp_timer_get_time` и `vTaskDelay`. Отказ
монотонного таймера или sleep — `SC-RT-320`.

Нет wall-clock/calendar/date/timezone API, нет `Timer`, нет дробных литералов.
`output(Time)` отклоняется; `Duration` выводится компактной единицей. Проверяемый
пример: `benchmarks/bench_13_time_budget.skd`.
</details>
