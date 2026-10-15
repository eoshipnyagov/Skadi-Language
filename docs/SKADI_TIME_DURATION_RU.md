# Время и длительности в Skadi

Статус: experimental runtime MVP текущей линии `v1.2`.

Checkpoint 2026-10-12: scalar Time/Duration, функции, поля и Task values доступны
в default Unicode CLI, включая Time/Duration List и Channel.
[Актуальная поверхность](SKADI_UNICODE_ROLLOUT_RU.md).

Этот слой добавляет два nominal-типа:

- `Time` - точка на monotonic clock;
- `Duration` - длительность или разница между двумя `Time`.

Output(Duration) и to_text(Duration) выбирают компактную единицу ns/us/ms/s/min/h:
1500us печатается как 1.5ms. Это читаемое округлённое представление; точное число
наносекунд возвращает as_nanoseconds. [Правила вывода](math.md).
Унарный -Duration разрешён с checked i64 negation (SC-RT-350 при переполнении).
Унарный минус для Time запрещён: точка времени не является интервалом.

Они не являются aliases для `Int` и не смешиваются с обычными числами неявно.

## Быстрый пример

```skadi
new Time started_at = now()
sleep(5ms)
new Duration measured = elapsed(started_at)
new Bool completed = measured >= 5ms
output(completed)
```

## Литералы `Duration`

Первый MVP поддерживает целочисленные literals:

```skadi
new Duration debounce = 25ms
new Duration timeout = 2s
new Duration maintenance = 3min
new Duration hardware_tick = 1ns
new Duration sensor_pulse = 10us
new Duration session = 1h
```

Число и единица пишутся слитно. `1.5s` и `1 s` не входят в текущий контракт.

Поддерживаемые единицы:

- `ns` - наносекунды;
- `us` - микросекунды (`us` используется как переносимая ASCII-запись);
- `ms` - миллисекунды;
- `s` - секунды;
- `min` - минуты;
- `h` - часы.

Compiler проверяет переполнение при переводе literal во внутреннее представление.

## Внутреннее представление

`Time` и `Duration` понижаются в signed `i64` nanoseconds. Это implementation
contract текущего runtime, но не разрешение использовать обычный `Int` вместо
этих типов.

`Time` использует monotonic clock:

- значение подходит для интервалов, deadline и измерений;
- значение не является Unix timestamp;
- из него нельзя получить календарную дату;
- origin clock намеренно не определён публичным API.

Наносекунда является точностью представления, а не обещанием физической
точности ожидания. `sleep(1ns)` округляется backend до разрешения системного или
аппаратного таймера конкретной платформы.

## Builtins

### `now() returns Time`

```skadi
new Time checkpoint = now()
```

Возвращает текущую точку monotonic clock.

### `elapsed(Time) returns Duration`

```skadi
new Time started_at = now()
new Duration spent = elapsed(started_at)
```

Эквивалентен безопасному измерению `now() - started_at`. Если platform clock
нарушит monotonic contract, runtime возвращает нулевую длительность, а не
отрицательное значение.

Если разница с искусственно сдвинутой точкой времени не помещается в i64,
runtime сообщает SC-RT-320 до вычитания, без signed overflow.

### `duration_from_seconds(number) returns Duration`

```skadi
new Float seconds = 0.25
new Duration interval = duration_from_seconds(seconds) on error { return 1 }
output(as_nanoseconds(interval)) // 250000000
```

Checked declaration/assignment принимает обычное numeric значение (Float/f64
или integer), не Duration/Angle/Bool. Требуется on error; отказ присваивания
сохраняет прежний destination. Дробные секунды округляются к ближайшей
наносекунде, ровно половина — от нуля. Отрицательные интервалы допустимы;
NaN, Infinity и выход за i64 nanoseconds вызывают handler до integer cast.
Integer seconds масштабируются точно с предварительной проверкой диапазона.
Операция не выделяет память и не обращается к clock/OS. Точность, уже потерянная
во входном Float, не восстанавливается; для точных counts используйте integer * 1ns.

### `sleep(Duration) returns Int` и `delay(Duration) returns Int`

```skadi
sleep(10ms)
delay(1s)
```

На desktop host обе функции блокируют текущий OS thread, сейчас имеют одинаковую
семантику и при успешном завершении возвращают `0`. Разные embedded-политики для
cooperative `delay` могут появиться только после отдельного target contract.

Нулевая или отрицательная вычисленная длительность завершается сразу.

## Допустимая арифметика

```skadi
new Duration frame = 16ms + 500ms
new Duration remaining = frame - 5ms
new Duration doubled = remaining * 2
new Duration half = doubled / 2
new Float ratio = doubled / frame
new i64 exact_ns = as_nanoseconds(half)

new Time started_at = now()
new Time deadline = started_at + remaining
new Duration window = deadline - started_at
new Time earlier = deadline - 1ms
```

Текущий контракт:

| Выражение | Результат |
|---|---|
| `Duration + Duration` | `Duration` |
| `Duration - Duration` | `Duration` |
| `Duration * integer`, `integer * Duration` | `Duration`; Int или fixed-width integer |
| `Duration / integer` | `Duration`, целочисленное деление наносекунд |
| `Duration / Duration` | `Float` |
| `Time + Duration` | `Time` |
| `Duration + Time` | `Time` |
| `Time - Duration` | `Time` |
| `Time - Time` | `Duration` |

Сравнения `==`, `!=`, `<`, `<=`, `>`, `>=` разрешены между двумя `Time` или
между двумя `Duration`.

Не поддерживаются:

- `Time + Time`;
- сложение/вычитание `Duration` и обычного числа;
- scalar-операции с `Float`;
- возведение длительности в степень;
- неявное присваивание `Int -> Duration` или `Duration -> Time`.

## Функции, списки и concurrency

`Time` и `Duration` являются value-safe types. Их можно использовать в полях
структур, списках, аргументах, return values, `Task(T)` и `Channel(T)`:

```skadi
fn measure(Duration budget) returns Duration {
    new Time started_at = now()
    sleep(budget)
    return elapsed(started_at)
}

Task(Duration) measurement_task = run measure(5ms)
new Duration measured = wait measurement_task

Channel(Duration) samples = channel(1)
samples.send(measured)
new Duration received = samples.receive()
```

## Platform runtime

Текущий C backend использует:

- Windows: `QueryPerformanceCounter` и `Sleep`;
- POSIX: `clock_gettime(CLOCK_MONOTONIC)` и interrupt-safe retry вокруг `nanosleep`.
- ESP-IDF: `esp_timer_get_time` и `vTaskDelay` с округлением до RTOS tick.

Runtime failure monotonic clock или sleep завершается диагностикой `SC-RT-320`.
ESP-IDF timing является experimental и пока не обещает hard-real-time latency.

## Текущие ограничения

- нет wall-clock, calendar/date/timezone API;
- нет `Timer`;
- нет fractional duration literals;
- нет general units algebra;
- прямой output(Time) отклоняется: Time используется в сравнениях и разностях;
- Duration выводится с компактной единицей; точные counts доступны через as_nanoseconds;
- `as_nanoseconds(Duration) returns i64` является точным явным преобразованием;
- `send_for`, `receive_for` и `wait task for Duration` используют один nominal
  тип длительности и обязательную явную timeout-границу.

Проверяемый пример: `benchmarks/bench_13_time_budget.skd`.
