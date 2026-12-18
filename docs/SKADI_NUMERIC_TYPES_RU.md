# Числовые типы в Skadi

<div class="skadi-hero">
  <div class="skadi-hero__types">
    <code>Int</code><code>Float</code><code>f64</code>
  </div>
  <p class="skadi-hero__lead">Разрядность, точность и проверяемые преобразования чисел. Fixed-width типы — для ABI, FFI и протоколов.</p>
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
    <tr><td><code>Int</code></td><td>ширина target profile; настраивается в <code>[numeric] int</code></td><td><span class="skadi-pill">Stable</span></td></tr>
    <tr><td>Fixed-width</td><td><code>i8..i64</code>, <code>u8..u64</code> — всегда указанная ширина</td><td><span class="skadi-pill">Stable</span></td></tr>
    <tr><td><code>Float</code> / <code>f32</code></td><td>32 бита</td><td><span class="skadi-pill">Stable</span></td></tr>
    <tr><td><code>f64</code></td><td>явный, 64 бита, double-точность</td><td><span class="skadi-pill">Stable</span></td></tr>
    <tr><td>Преобразования</td><td><code>as_i8..as_i64</code>, <code>as_u8..as_u64</code>, <code>as_int</code>, <code>as_f32</code>, <code>as_f64</code></td><td><span class="skadi-pill">Stable</span></td></tr>
    <tr><td>Переполнение</td><td>checked, <code>SC-RT-350</code>; явное — <code>wrapping_*</code></td><td><span class="skadi-pill">Stable</span></td></tr>
  </tbody>
</table>

## Зачем числовые типы {#why}

Разные задачи требуют разной ширины и точности. `Int` удобен для счётчиков и
индексов, fixed-width типы — для ABI, FFI, протоколов и битовых операций.
Проверяемые преобразования исключают скрытое усечение и переполнение.

<div class="skadi-rationale">
  <div class="skadi-rationale__label">Причины ключевых решений</div>
  <ul>
    <li><strong>Нет неявных преобразований.</strong> Между fixed-width целыми и <code>Int</code> нет implicit casts — только проверяемые <code>as_*</code> с <code>on error</code>.</li>
    <li><strong>Нет скрытого усечения.</strong> <code>as_int</code> не усекает дробную часть, а проверяет целостность.</li>
  </ul>
</div>

## Размеры и точность {#sizes}

`Int` имеет ширину target profile и настраивается в `skadi.toml` через
`[numeric] int = "target|i8|i16|i32|i64"`; desktop default — `i32`. `Float` и
`f32` — 32-битные, `f64` всегда задаётся явно и сохраняет double-точность.
Двоичные, восьмеричные и шестнадцатеричные литералы: `0b1010`, `0o755`, `0xff`;
внутри числа разрешён `_`. Вещественные литералы поддерживают экспоненту:
`1e3`, `1.5e-2`. `1e3` — вещественный литерал; если не помещается в `Float/f32`,
объявите его как `f64`.

## Целые литералы и границы {#literals}

```skadi
new i64 minimum = -9223372036854775808
new u64 maximum = 18446744073709551615
new u64 mask = 0xffff_ffff_ffff_ffff
output(minimum, ": ", maximum)
```

Поддерживается полный диапазон `i64`/`u64`. Для хранения и арифметики таких
значений указывайте fixed-width тип явно; обычный `Int` не расширяется
автоматически, выход за диапазон — ошибка.

## Проверяемые преобразования {#conversions}

```skadi
new Float height = 3.0
new Int cell = as_int(height) on error {
    return 1
}
new Int List tops = [0, 1, 2, 3]
output(tops[cell])
```

| Функция | Назначение |
|---|---|
| `as_i8..as_i64`, `as_u8..as_u64` | проверяемое сужение в fixed-width тип, `on error` |
| `as_int` | проверяемое преобразование в целевой `Int` |
| `as_f32` | проверяемое сужение в `f32`, `on error` |
| `as_f64` | безопасное расширение |

`Int -> Float` — поддержанное widening. `as_int` не усекает и не округляет, а
проверяет целостность. Канонические формы округления:

```skadi
new Int down = as_int(floor(value)) on error { down = 0 }   // вниз, к -∞
new Int cut = as_int(trunc(value)) on error { cut = 0 }     // к нулю
new Int near = as_int(round(value)) on error { near = 0 }   // ближайшее
```

## Переполнение {#overflow}

Обычная целочисленная арифметика проверяет переполнение и деление на ноль;
runtime-ошибка — `SC-RT-350`. Намеренное переполнение — явно через
`wrapping_add/sub/mul/neg`, доступно только fixed-width типам.

## Деление: /, div и mod {#division}

`/` зависит от типа: для `Int` и fixed-width целых это целочисленное деление с
усечением к нулю, для `Float`/`f64` — полное деление. `div` — явное имя для
целочисленного деления: на целых совпадает с `/`, но выражает намерение и
образует пару с `mod`; на `Float` следует `/`. `mod` возвращает остаток; оператора
`%` нет, а `//` — комментарий. `div` — не второе округление и не меняет семантику
`/`.

## Если вы пришли из Python {#python}

| Python | Skadi | Важно |
|---|---|---|
| `a // b` | `a div b` | Python округляет вниз, Skadi усекает к нулю: `-7 // 2 == -4`, `-7 div 2 == -3` |
| `a % b` | `a mod b` | Python remainder имеет знак делителя, Skadi — делимого: `-7 % 2 == 1`, `-7 mod 2 == -1` |
| `a / b` | `a / b` | Для двух целых Skadi тоже делит нацело (к нулю), Python даёт float |
| `a ** b` | `a ^ b` | Целые checked; отрицательный целый показатель — ошибка |

Для Float `div` ведёт себя как `/`, а `mod` — как `fmod`; деление на нулевой
Float следует IEEE (`inf`/`nan`), а не `SC-RT-350`.
