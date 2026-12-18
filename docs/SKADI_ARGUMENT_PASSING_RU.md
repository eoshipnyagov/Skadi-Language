# Передача аргументов в Skadi

<div class="skadi-hero">
  <div class="skadi-hero__types">
    <code>view</code><code>edit</code><code>move</code>
  </div>
  <p class="skadi-hero__lead">Вызов функции может передать самостоятельное значение, дать доступ к оригиналу или отдать ресурс.</p>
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
    <tr><td>Обычный параметр</td><td>независимое значение (копия)</td><td><span class="skadi-pill">Stable</span></td></tr>
    <tr><td><code>view</code></td><td>чтение оригинала на время вызова</td><td><span class="skadi-pill">Stable</span></td></tr>
    <tr><td><code>edit</code></td><td>изменение оригинала на время вызова</td><td><span class="skadi-pill">Stable</span></td></tr>
    <tr><td><code>move</code></td><td>передача владения ресурсом</td><td><span class="skadi-pill">Stable</span></td></tr>
    <tr><td>Возврат</td><td><code>return value</code>, <code>return move resource</code></td><td><span class="skadi-pill">Stable</span></td></tr>
  </tbody>
</table>

## Зачем эти формы {#why}

Выбор формы передачи виден в сигнатуре и месте вызова: читателю ясно, получит ли
функция копию, доступ к оригиналу или владение ресурсом.

<div class="skadi-rationale">
  <div class="skadi-rationale__label">Причины ключевых решений</div>
  <ul>
    <li><strong>Явные маркеры.</strong> <code>view</code>/<code>edit</code> нужны и у параметра, и у аргумента.</li>
    <li><strong>Ресурсы не копируются.</strong> Для Canvas/File копирования по значению нет — владение передаётся через <code>move</code>.</li>
  </ul>
</div>

## Какую форму выбрать {#choose}

| Задача | Параметр | Вызов | Что получает функция |
|---|---|---|---|
| Самостоятельный результат | `Int List values` | `f(values)` | Независимое значение |
| Прочитать оригинал | `view Int List values` | `f(view values)` | Доступ для чтения |
| Изменить оригинал | `edit Int List values` | `f(edit values)` | Изменяемый доступ |
| Отдать ресурс | `move Canvas frame` | `f(move frame)` | Владение; старое имя недоступно |

## Значение, view и edit {#example}

```skadi
fn changed(Int List values) returns Int {
    values[0] = 9
    return values[0]
}
fn first(view Int List values) returns Int {
    return values[0]
}
fn set_first(edit Int List values, Int value) returns Int {
    values[0] = value
    return values[0]
}
new Int List numbers = [1, 2]
output(changed(numbers), "|", numbers[0]) // 9|1
output(first(view numbers))               // 1
new Int updated = set_first(edit numbers, 7)
output(updated, "|", numbers[0])          // 7|7
```

`view` запрещает изменять оригинал через этот доступ, `edit` разрешает. Не
смешивайте `view` и `edit` к одному оригиналу в одном вызове.

## Возвращаемое значение {#return}

```skadi
fn make_numbers() returns Int List {
    new Int List result = [3, 4]
    return result
}
new Int List numbers = make_numbers()
output(numbers[0]) // 3
```

Возвращённый список живёт после завершения функции. `view`/`edit` не создают
сохраняемую или возвращаемую ссылку; вернуть данные из очищенного Memory-региона
нельзя.

## Передача ресурса через move {#move}

```skadi
fn consume(move Canvas frame) returns Int {
    return frame.checksum()
}
Canvas frame = canvas(2, 2)
new Int checksum = consume(move frame)
```

После `move` имя `frame` недоступно. Для фабрики ресурса возвращайте
`return move resource`. `move` не ускоряет обычное копирование списков.

<details class="skadi-spoiler" markdown="1">
<summary>Стоимость и границы</summary>

Большие списки требуют времени и памяти для копии: для чтения выбирайте `view`,
для изменения — `edit`. При передаче структуры по значению снимок готовится до
вычисления следующих аргументов. Свежий владеющий результат может быть принят без
повторной payload-copy. Синхронный borrow заканчивается вместе с вызовом; передача
в `run`/Channel следует [правилам межзадачных значений](concurrency-payloads.md).
</details>
