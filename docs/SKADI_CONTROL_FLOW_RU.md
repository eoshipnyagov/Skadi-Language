# Ветвления и циклы в Skadi

<div class="skadi-hero">
  <div class="skadi-hero__types">
    <code>if</code><code>when</code><code>iterate</code>
  </div>
  <p class="skadi-hero__lead">Условия, выбор ветки по значению и обход коллекций. C-style <code>for</code> не используется.</p>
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
    <tr><td><code>if / else</code></td><td>условие типа <code>Bool</code></td><td><span class="skadi-pill">Stable</span></td></tr>
    <tr><td><code>when / is</code></td><td>выбор ветки по равенству значению</td><td><span class="skadi-pill">Stable</span></td></tr>
    <tr><td><code>iterate</code> / <code>for … in</code></td><td>обход коллекции</td><td><span class="skadi-pill">Stable</span></td></tr>
    <tr><td><code>range</code></td><td>числовой диапазон без списка</td><td><span class="skadi-pill">Stable</span></td></tr>
    <tr><td><code>while</code> / <code>loop</code></td><td>условный и бесконечный циклы</td><td><span class="skadi-pill">Stable</span></td></tr>
    <tr><td><code>break</code> / <code>continue</code> / <code>pass</code></td><td>управление циклом и пустой statement</td><td><span class="skadi-pill">Stable</span></td></tr>
  </tbody>
</table>

## Зачем эти формы {#why}

`when` выбирает ветку по равенству значению, а не разбирает структуру по шаблону —
это явное и последовательное ветвление. `iterate`/`range` — канонический обход без
материализации списка.

<div class="skadi-rationale">
  <div class="skadi-rationale__label">Причины ключевых решений</div>
  <ul>
    <li><strong><code>range</code> не создаёт List.</strong> Служебное хранение O(1); нужные элементы добавляют в список явно.</li>
    <li><strong>Нет проваливания в <code>when</code>.</strong> После совпадения выполняется одна ветка, <code>break</code> не нужен.</li>
  </ul>
</div>

## if / else {#if}

```skadi
if temperature > 30 {
    output("hot")
} else if temperature < 0 {
    output("cold")
} else {
    output("normal")
}
```

Условие должно иметь тип `Bool`.

## when / is {#when}

```skadi
new Int status = 2
when status {
    is 0 { output("idle") }
    is 1, 2 { output("working") }
    else { output("unknown") }
}
```

Значение после `when` вычисляется один раз; варианты проверяются последовательно.
`else` — действие при отсутствии совпадения; без него выполнение продолжается после
`when`. Для label/tag можно писать краткие варианты в контексте их типа.

## Циклы {#loops}

```skadi
iterate values as value {
    output(value)
}

for value in values {
    output(value)
}
```

### Числовой диапазон {#range}

```skadi
iterate range(5) as i {
    output(i) // 0, 1, 2, 3, 4
}
iterate range(2, 5) as i {
    output(i) // 2, 3, 4
}
iterate range(10, 0, -2) as i {
    output(i) // 10, 8, 6, 4, 2
}
```

| Форма | Начало | Конец (не включён) | Шаг |
|---|---|---|---|
| `range(stop)` | 0 | stop | 1 |
| `range(start, stop)` | start | stop | 1 |
| `range(start, stop, step)` | start | stop | step |

Аргументы вычисляются один раз до входа в цикл. Нулевой literal-шаг — semantic
error; вычисленный нулевой шаг останавливает программу с `SC-RT-350`.

### while и loop {#while}

```skadi
while cursor < len(values) {
    cursor++
}

loop {
    if finished {
        break
    }
}
```

<details class="skadi-spoiler" markdown="1">
<summary>Что не использовать</summary>

C-style форма читается для совместимости, но semantic отклоняет её через
`SC-SEM-040`. Новый код — `iterate`, `for … in` или `while`.

```skadi
for (i = 0; i < 10; i++) {
    output(i)
}
```
</details>
