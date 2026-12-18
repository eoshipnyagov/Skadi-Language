# Функции в Skadi

<div class="skadi-hero">
  <div class="skadi-hero__types">
    <code>fn</code><code>danger fn</code>
  </div>
  <p class="skadi-hero__lead">Объявление и вызов функций, точка входа <code>main</code> и явные ошибки.</p>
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
    <tr><td>Точка входа</td><td><code>fn main() returns Int</code> — авто-вызов один раз</td><td><span class="skadi-pill">Stable</span></td></tr>
    <tr><td>Функция</td><td><code>fn name(params) returns T { … }</code></td><td><span class="skadi-pill">Stable</span></td></tr>
    <tr><td><code>local fn</code></td><td>видна только в текущем файле</td><td><span class="skadi-pill">Stable</span></td></tr>
    <tr><td><code>danger fn</code></td><td>объявляет возможность отказа</td><td><span class="skadi-pill">Stable</span></td></tr>
    <tr><td><code>return error</code></td><td>только внутри <code>danger fn</code></td><td><span class="skadi-pill">Stable</span></td></tr>
  </tbody>
</table>

## Зачем функции {#why}

Функции описывают работу, выполняемую при вызове. Два режима программы —
верхнеуровневый скрипт или единственный `main` — взаимоисключающие.

<div class="skadi-rationale">
  <div class="skadi-rationale__label">Причины ключевых решений</div>
  <ul>
    <li><strong>Канонический <code>returns</code>.</strong> Legacy-форма <code>fn name(...) Type</code> принимается только для совместимости.</li>
    <li><strong>Ошибки явные.</strong> Отказ объявляется через <code>danger fn</code>, а не скрытый exception flow.</li>
  </ul>
</div>

## Точка входа {#entrypoint}

```skadi
fn main() returns Int {
    new Int List values = [3, 1, 2]
    output(values)
    return 0
}
```

`main` вызывается автоматически ровно один раз. Это обычная функция без параметров,
не `danger` и не `external`; возвращает `Int` (код завершения) или ничего. Явный
вызов `main()`, рекурсия через main и `run main()` запрещены.

## Функции {#functions}

```skadi
fn add(Int left, Int right) returns Int {
    return left + right
}

local fn normalize_name(Text raw) returns Text {
    return raw
}
```

Параметры типизированы. Канонический возврат — через `returns`; legacy-форма
`fn name(...) Type` принимается для совместимости и переписывается formatter.
`local fn` видна только в текущем файле.

## Вызов и результат {#call}

```skadi
fn add(Int left, Int right) returns Int {
    return left + right
}
new Int total = add(2, 3)
output(total) // 5
```

`return value` завершает текущую функцию. Для результата предусмотрите все
продолжающиеся пути. Функция без `returns` вызывается отдельным оператором;
в такой функции допустим ранний `return` без значения.

## Кратко об ошибках {#errors}

```skadi
label ErrorCode {
    Ok = 0
    InvalidInput = 1
}

danger fn parse_positive(Int value) returns Int {
    if value <= 0 {
        return error InvalidInput
    }
    return value
}
```

Первый вариант `ErrorCode` обязан называться `Ok`. `return error` — только внутри
`danger fn`; вариант со значением `0` запрещён. Вызывающая сторона задаёт
recovery block:

```skadi
parsed = parse_positive(source) on error {
    output("invalid input")
}
```

Полный контракт обработки: [on error](error-handling.md).

<div class="skadi-rationale">
  <div class="skadi-rationale__label">Практический принцип</div>
  <ul>
    <li>Используйте <code>danger fn</code>, когда caller обязан выбрать recovery path. Не превращайте <code>ErrorCode</code> в скрытый exception mechanism.</li>
  </ul>
</div>
