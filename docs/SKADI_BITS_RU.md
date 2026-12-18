# Целые и биты в Skadi

<div class="skadi-hero">
  <div class="skadi-hero__types">
    <code>Int</code><code>bit_*</code>
  </div>
  <p class="skadi-hero__lead">Целочисленная модель, фиксированная ширина и битовые операции. Для протоколов, регистров и FFI — fixed-width типы.</p>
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
    <tr><td><code>Int</code></td><td>ширина target profile; <code>[numeric] int</code></td><td><span class="skadi-pill">Stable</span></td></tr>
    <tr><td>Fixed-width</td><td><code>i8..i64</code>, <code>u8..u64</code> — для протоколов/FFI</td><td><span class="skadi-pill">Stable</span></td></tr>
    <tr><td>Битовые функции</td><td><code>bit_and</code>…<code>bit_write</code>, только fixed-width</td><td><span class="skadi-pill">Stable</span></td></tr>
    <tr><td>Сдвиги</td><td>логический вправо; индекс/сдвиг в <code>0..width-1</code></td><td><span class="skadi-pill">Stable</span></td></tr>
    <tr><td>Wrapping</td><td><code>wrapping_add/sub/mul/neg</code> — явное переполнение</td><td><span class="skadi-pill">Stable</span></td></tr>
  </tbody>
</table>

## Зачем целые и биты {#why}

`Int` — для счётчиков, индексов и прикладной арифметики. Для протоколов,
регистров, файловых форматов, FFI и persistent data нужны fixed-width типы:
их ширина не меняется при смене target profile.

<div class="skadi-rationale">
  <div class="skadi-rationale__label">Причины ключевых решений</div>
  <ul>
    <li><strong>Fixed-width для битов.</strong> Битовые функции принимают только <code>i8..i64</code>/<code>u8..u64</code>: ширина регистра или маски не должна зависеть от target.</li>
    <li><strong>Правый сдвиг логический.</strong> Даже для signed-типов — перед сдвигом используется беззнаковое представление той же ширины.</li>
  </ul>
</div>

## Int и фиксированная ширина {#width}

`Int` предназначен для обычных счётчиков и индексов; его ширина — свойство
целевой платформы и проекта:

```toml
[numeric]
int = "target"  # или "i8" | "i16" | "i32" | "i64"
```

`target` выбирает ширину профиля цели (desktop — `i32`). Типы `i8..i64` и
`u8..u64` всегда имеют указанную ширину. Литерал, не помещающийся в `Int`,
отклоняется диагностикой `SC-CG-302`, а не усекается C-компилятором.

## Обычная арифметика {#arithmetic}

Операторы `+`, `-`, `*`, `/`, `div`, `mod`, `^`, унарный `-` и `++/--` проверяются.
Переполнение, деление на ноль, отрицательная целая степень и отрицание минимального
signed-значения завершают программу с `SC-RT-350`, а не переходят в undefined
behavior C. Вещественная арифметика сохраняет IEEE-поведение (`NaN`, infinity).

## Литералы {#literals}

```skadi
new u8 mask = 0b1111_0000
new u16 permissions = 0o0755
new u32 color = 0xFF_80_20_10
```

## Битовые функции {#bit-functions}

<div class="skadi-builtins__head">
<span>Функция</span>
<span>Аргументы</span>
<span>Результат</span>
<span>Назначение</span>
</div>

<details class="skadi-builtin" markdown="1">
<summary>
<span class="skadi-builtin__fn">bit_and</span>
<span>fixed-width, fixed-width</span>
<span>тот же тип</span>
<span>побитовое AND</span>
</summary>

Операнды binary-функций должны иметь один fixed-width тип.
</details>

<details class="skadi-builtin" markdown="1">
<summary>
<span class="skadi-builtin__fn">bit_or</span>
<span>fixed-width, fixed-width</span>
<span>тот же тип</span>
<span>побитовое OR</span>
</summary>

Литерал можно использовать вместе с типизированным операндом, если помещается в его тип.
</details>

<details class="skadi-builtin" markdown="1">
<summary>
<span class="skadi-builtin__fn">bit_xor</span>
<span>fixed-width, fixed-width</span>
<span>тот же тип</span>
<span>побитовое XOR</span>
</summary>

Все операции возвращают новое значение и не изменяют аргумент скрыто.
</details>

<details class="skadi-builtin" markdown="1">
<summary>
<span class="skadi-builtin__fn">bit_not</span>
<span>fixed-width</span>
<span>тот же тип</span>
<span>инверсия всех битов</span>
</summary>
</details>

<details class="skadi-builtin" markdown="1">
<summary>
<span class="skadi-builtin__fn">bit_shift_left</span>
<span>fixed-width, count</span>
<span>тот же тип</span>
<span>логический сдвиг влево</span>
</summary>

Величина сдвига должна быть в диапазоне `0..width-1`.
</details>

<details class="skadi-builtin" markdown="1">
<summary>
<span class="skadi-builtin__fn">bit_shift_right</span>
<span>fixed-width, count</span>
<span>тот же тип</span>
<span>логический сдвиг вправо</span>
</summary>

Правый сдвиг всегда логический, включая signed-типы: `bit_shift_right(i8(-1), 1)` даёт `127`.
</details>

<details class="skadi-builtin" markdown="1">
<summary>
<span class="skadi-builtin__fn">bit_is_set</span>
<span>fixed-width, index</span>
<span><code>Bool</code></span>
<span>установлен ли бит</span>
</summary>
</details>

<details class="skadi-builtin" markdown="1">
<summary>
<span class="skadi-builtin__fn">bit_set</span>
<span>fixed-width, index</span>
<span>тот же тип</span>
<span>копия с установленным битом</span>
</summary>
</details>

<details class="skadi-builtin" markdown="1">
<summary>
<span class="skadi-builtin__fn">bit_clear</span>
<span>fixed-width, index</span>
<span>тот же тип</span>
<span>копия со сброшенным битом</span>
</summary>
</details>

<details class="skadi-builtin" markdown="1">
<summary>
<span class="skadi-builtin__fn">bit_toggle</span>
<span>fixed-width, index</span>
<span>тот же тип</span>
<span>копия с переключённым битом</span>
</summary>
</details>

<details class="skadi-builtin" markdown="1">
<summary>
<span class="skadi-builtin__fn">bit_write</span>
<span>fixed-width, index, <code>Bool</code></span>
<span>тот же тип</span>
<span>set или clear по флагу</span>
</summary>
</details>

```skadi
new u8 flags = 0b0000_0001
flags = bit_set(flags, 3)
flags = bit_toggle(flags, 0)

if bit_is_set(flags, 3) {
    output("ready")
}
```

Переменные разных ширин или signedness не смешиваются неявно. Для переменной
используется явное проверяемое преобразование: `as_i8..as_i64`, `as_u8..as_u64`,
`as_int`, `as_f32`, `as_f64`.

## Явная арифметика по модулю {#wrapping}

```skadi
new u8 sequence = 255
sequence = wrapping_add(sequence, 1) // 0

new i8 lowest = -128
lowest = wrapping_neg(lowest) // -128, тот же битовый шаблон
```

`wrapping_add`, `wrapping_sub`, `wrapping_mul` и `wrapping_neg` работают только
с fixed-width типами и возвращают младшие биты той же ширины. Унарный `-` для
unsigned fixed-width значений запрещён.

## Сдвиги и границы {#shifts}

Индекс или величина сдвига должны быть в диапазоне `0..width-1`. Константная
ошибка обнаруживается семантическим анализом; динамическое значение проверяется
runtime и завершается диагностикой `SC-RT-340`, а не вызывает undefined behavior C.
