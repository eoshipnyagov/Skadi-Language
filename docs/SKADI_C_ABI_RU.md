# C ABI и native C в Skadi

<div class="skadi-hero">
  <div class="skadi-hero__types">
    <code>external fn</code>
  </div>
  <p class="skadi-hero__lead">Вызов небольших C API через явные объявления: скаляры, by-value структуры и типизированные буферы.</p>
</div>

<div class="skadi-meta">
  <span class="skadi-meta__status">Experimental</span>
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
    <tr><td><code>external fn</code></td><td>bodyless функция C</td><td><span class="skadi-pill">Experimental</span></td></tr>
    <tr><td><code>external danger fn</code></td><td>status/out ABI + <code>on error</code></td><td><span class="skadi-pill">Experimental</span></td></tr>
    <tr><td><code>external struct</code></td><td>by-value C layout</td><td><span class="skadi-pill">Experimental</span></td></tr>
    <tr><td><code>external resource</code></td><td>opaque owning handle</td><td><span class="skadi-pill">Experimental</span></td></tr>
    <tr><td><code>Buffer(T)</code></td><td>call-scoped pointer + length</td><td><span class="skadi-pill">Experimental</span></td></tr>
  </tbody>
</table>

## Зачем C ABI {#why}

Для подключения проверенных C-функций, драйверных обёрток и постепенной проверки
FFI-дизайна. MVP не открывает raw pointers и не скрывает владение ресурсами.

<div class="skadi-rationale">
  <div class="skadi-rationale__label">Причины ключевых решений</div>
  <ul>
    <li><strong>Только fixed-width типы.</strong> ABI не зависит от target profile <code>Int</code>.</li>
    <li><strong>Владение видимо.</strong> Owning handle требует <code>view</code>/<code>edit</code>/<code>move</code>.</li>
  </ul>
</div>

## Минимальный пример {#example}

`src/main.skd`:

```skadi
external fn c_add(i32 left, i32 right) returns i32

new i32 answer = c_add(20, 22)
output(answer)
```

`native/helper.c`:

```c
#include <stdint.h>

int32_t c_add(int32_t left, int32_t right) {
    return left + right;
}
```

`Skadi.toml`:

```toml
[native]
sources = ["native/helper.c"]
libraries = []
library_paths = []
```

## Синтаксис объявления {#syntax}

```skadi
external fn name(Type argument, Type other) returns ReturnType
external fn notify()
```

У `external fn` нет тела; отсутствие `returns` означает C `void`. Внешняя функция
не может быть запущена через `run` напрямую — нужна Skadi-обёртка.

## Ошибки через external danger fn {#danger}

```skadi
external danger fn sensor_read(i32 channel) returns i32

new i32 reading = 0
reading = sensor_read(2) on error {
    output("sensor read failed")
}
```

C return type — `int`; `0` = успех, ненулевой status запускает `on error`.
Заявленный return type становится последним `T *out` параметром.

## Разрешённые типы {#types}

| Skadi | C |
|---|---|
| `i8..i64` | `int8_t..int64_t` |
| `u8..u64` | `uint8_t..uint64_t` |
| `f32` | `float` |
| `f64` | `double` |
| `Bool` | `bool` |
| `Char` | `char` |
| нет `returns` | `void` |

`Int`, `Float`, `Text`, `Path`, списки и specialized types не входят в ABI.

## C-compatible структуры {#struct}

```skadi
external struct SensorReading {
    i32 value
    f32 confidence
    Bool valid
}

external fn sensor_describe(i32 value) returns SensorReading
```

Первый срез: минимум одно поле, только fixed scalar ABI fields, порядок полей
сохраняется, без `packed`; методы, `hide`, вложенные структуры и owning fields
запрещены.

## Opaque owning resources {#resource}

```skadi
external resource Sensor

external danger fn sensor_open(i32 channel) returns Sensor
external fn sensor_read(view Sensor sensor) returns i32
external danger fn sensor_close(move Sensor sensor)
```

На C-границе `Sensor` — opaque `void *`. Factory создаёт owner; `view`/`edit` —
синхронный доступ, `move` — передача владения. Skadi не угадывает destructor и не
выполняет скрытый `sensor_close`.

## Типизированные буферы {#buffer}

```skadi
external fn checksum(view Buffer(u8) data) returns u32

new u8 List packet = [10, 20, 30]
new u32 sum = checksum(view packet)
```

`view Buffer(T)` — `const T *`, `edit Buffer(T)` — `T *`, длина — `size_t` в
элементах. Borrow заканчивается после синхронного C-вызова.

<details class="skadi-spoiler" markdown="1">
<summary>[native] и текущие границы</summary>

`[native]` — поля `sources` (относительные `.c`), `libraries`, `library_paths`.
Пути от корня проекта, без абсолютных и `..`.

Не реализованы: header import/generation, raw pointers, nullable values, callbacks,
variadic functions, C++ ABI, packed/custom struct layout. Держите C-границу
маленькой и оборачивайте доменное поведение в Skadi-функции.
</details>
