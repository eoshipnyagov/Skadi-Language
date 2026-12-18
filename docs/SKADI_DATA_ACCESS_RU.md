# Изменение данных в Skadi

<div class="skadi-hero">
  <div class="skadi-hero__types">
    <code>constant</code><code>view</code><code>edit</code>
  </div>
  <p class="skadi-hero__lead">Самостоятельная копия, чтение оригинала и изменение оригинала — разные действия.</p>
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
    <tr><th>Доступ</th><th>Чтение</th><th>Изменение</th></tr>
  </thead>
  <tbody>
    <tr><td>Изменяемое обычное значение</td><td>Да</td><td>Да</td></tr>
    <tr><td><code>constant</code></td><td>Да</td><td>Нет</td></tr>
    <tr><td><code>view</code></td><td>Да</td><td>Нет</td></tr>
    <tr><td><code>edit</code></td><td>Да</td><td>Да</td></tr>
  </tbody>
</table>

## Зачем эти формы {#why}

Различие «копия vs чтение vs изменение» защищает от случайного изменения оригинала
и делает намерение видимым на уровне доступа.

<div class="skadi-rationale">
  <div class="skadi-rationale__label">Причины ключевых решений</div>
  <ul>
    <li><strong><code>constant</code> — не заморозка всего.</strong> Прямое <code>constant Int List</code> запрещено; для чтения списка — <code>view</code>.</li>
    <li><strong>Доступ проверяется по всему пути.</strong> <code>view</code>/<code>constant</code>/<code>hide</code> действуют и на вложенные поля.</li>
  </ul>
</div>

## Что запрещает constant {#constant}

```skadi
struct Settings { Int retries }
constant Settings original = {retries = 1}
new Settings copy = original
copy.retries = 9
output(original.retries, "|", copy.retries) // 1|9
```

Через `original` нельзя заменить структуру или изменить поле. Обычная копия —
самостоятельное изменяемое значение. Для Text содержимое неизменяемо и без
`constant`; маркер дополнительно запрещает заменить значение переменной.

## Поля и вложенные списки {#fields}

```skadi
struct Stock { Int List counts }
struct Store { Stock stock Text title }
fn set_first(edit Int List counts, Int value) returns Int {
    counts[0] = value
    return counts[0]
}
new Store store = {stock = {counts = [1, 2]}, title = "old"}
store.stock.counts[0] = 5
new Int updated = set_first(edit store.stock.counts, 8)
output(store.stock.counts[0]) // 8
```

Путь `store.stock.counts` обращается к реальному полю: его можно передать в
`view`/`edit` или изменить элемент. Обычное `new Int List counts = store.stock.counts`
создаёт копию.

## Поле результата вызова {#call-result}

```skadi
if controls.key(Key.Escape).pressed {
    ...
}
```

Невладеющее поле value-результата можно прочитать сразу, без промежуточной
переменной. Это только чтение: `make().x = 1` невозможно. Форма разрешена для
value-типов без владения; если структура содержит `Text`/`List`, сначала свяжите
результат с именем.

## Доступ проверяется по всему пути {#path}

- Через `view Store` нельзя изменить `store.stock.counts[0]` или передать поле как `edit`.
- `constant Store` не обходит запрет через вложенное поле.
- `hide` проверяется на каждом шаге; `my` открывает только собственные скрытые поля.
- Читающий метод допустим для `view`/`constant`, изменяющий — только при изменяемом доступе.

<details class="skadi-spoiler" markdown="1">
<summary>Ошибки и срок жизни</summary>

Checked-присваивание полю (`store.title = read(path) on error { ... }`) сохраняет
прежнее значение при отказе. Индексная запись — другая форма: неверный индекс
завершает программу, а не вызывает `on error`. Очистка Memory делает недоступным
старый региональный объект и его поля. Контракты ресурсов: [владение](ownership.md).
</details>
