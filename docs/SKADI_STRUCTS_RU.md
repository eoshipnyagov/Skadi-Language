# Структуры в Skadi

<div class="skadi-hero">
  <div class="skadi-hero__types">
    <code>struct</code>
  </div>
  <p class="skadi-hero__lead">Именованные поля в одном значении, с методами и контролем видимости.</p>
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
    <tr><td>Объявление</td><td><code>struct Name { … }</code> с полями</td><td><span class="skadi-pill">Stable</span></td></tr>
    <tr><td>Литерал</td><td><code>{x = 2.0, y = 4.0}</code>; краткая запись <code>{x, y}</code></td><td><span class="skadi-pill">Stable</span></td></tr>
    <tr><td>Поля</td><td>чтение/запись через <code>value.field</code></td><td><span class="skadi-pill">Stable</span></td></tr>
    <tr><td>Методы</td><td><code>fn</code> внутри struct, доступ к полям через <code>my</code></td><td><span class="skadi-pill">Stable</span></td></tr>
    <tr><td><code>hide</code></td><td>поле скрыто от внешнего доступа</td><td><span class="skadi-pill">Stable</span></td></tr>
    <tr><td><code>local struct</code></td><td>не экспортируется из файла</td><td><span class="skadi-pill">Stable</span></td></tr>
    <tr><td>Передача</td><td><code>view</code>/<code>edit</code>/<code>constant</code>; по значению — копия</td><td><span class="skadi-pill">Stable</span></td></tr>
  </tbody>
</table>

## Зачем структуры {#why-structs}

Структура объединяет именованные поля в одно значение — способ собрать связанные
данные (точку, отчёт, счётчик) и прикрепить к ним методы. Передача по значению даёт
самостоятельную копию; для доступа к оригиналу без копии есть `view` и `edit`.

<div class="skadi-rationale">
  <div class="skadi-rationale__label">Причины ключевых решений</div>
  <ul>
    <li><strong>Значение по умолчанию.</strong> Struct-параметр по значению — самостоятельная копия; изменение параметра не трогает исходную переменную.</li>
    <li><strong>Видимость через <code>hide</code>.</strong> Поле скрыто снаружи, но методы того же struct видят его через <code>my</code>.</li>
  </ul>
</div>

## Создание и поля {#creation}

```skadi
struct Point {
    Float x
    Float y
}
new Point point = {x = 2.0, y = 4.0}
output(point.x)
```

Имена в литерале соответствуют полям. Поля читаются и меняются через `value.field`.

## Методы и видимость {#methods}

```skadi
struct Counter {
    Int value
    hide Int limit

    fn current() returns Int { return my.value }

    fn bump(Int step) returns Int {
        my.value = my.value + step
        return my.value
    }
}

new Counter counter = {value = 0, limit = 10}
new Int current = counter.bump(2)
```

`hide` запрещает внешний доступ к полю; методы того же struct используют его через
`my`. `local struct` не экспортируется из файла.

## Передача структуры {#passing}

```skadi
struct Report { Text title Int List samples }
fn sample_count(view Report report) returns Int {
    return len(report.samples)
}
new Report report = {title = "Measurements", samples = [10, 20, 30]}
output(sample_count(view report)) // 3, без копии report и samples
```

Через `view` и `constant` можно вызывать читающие методы, но не изменяющие.
Компилятор определяет изменения `my` по телу метода и цепочке вызовов. Обычный
struct-параметр по значению — самостоятельная копия: изменение параметра не меняет
исходную переменную. Для чтения большой структуры без снимка выбирайте `view`.

<details class="skadi-spoiler" markdown="1">
<summary>Стоимость копирования и вложенные литералы</summary>

Компилятор может принять свежий владеющий результат функции без повторного
копирования, если аллокатор совместим. Присваивание вложенного struct готовит и
заменяет только это поддерево; остальные поля родителя не копируются. При нехватке
памяти старое поддерево остаётся действительным. Вложенный literal создаётся сразу
в свежей структуре, без отдельной владеющей копии промежуточных поддеревьев. Стоимость
параметра по значению зависит от объёма данных, а не только числа полей.
</details>

## Краткая запись полей {#punning}

```skadi
new Float x = 2.0
new Float y = 4.0
new Point from_components = {x, y}
```

<abbr class="skadi-term" data-tip="сокращение литерала, когда имя переменной совпадает с именем поля">Краткая запись</abbr> позволяет писать <code>{x, y}</code> вместо <code>{x = x, y = y}</code>.
