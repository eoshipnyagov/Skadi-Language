# Symbol и Char в Skadi

<div class="skadi-hero">
  <div class="skadi-hero__types">
    <code>Symbol</code><code>Char</code>
  </div>
  <p class="skadi-hero__lead">Один Unicode scalar value — <code>Symbol</code>; один ASCII-символ — <code>Char</code>. Последовательность скаляров — <code>Text</code>.</p>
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
    <tr><td><code>Text</code></td><td>последовательность Unicode scalars</td><td><span class="skadi-pill">Stable</span></td></tr>
    <tr><td><code>Symbol</code></td><td>один Unicode scalar value</td><td><span class="skadi-pill">Stable</span></td></tr>
    <tr><td><code>Char</code></td><td>один ASCII-символ</td><td><span class="skadi-pill">Stable</span></td></tr>
    <tr><td>Индексация</td><td><code>text[i]</code> возвращает <code>Symbol</code>; вне границ — <code>SC-RT-355</code></td><td><span class="skadi-pill">Stable</span></td></tr>
    <tr><td>Преобразования</td><td><code>symbol_from_text</code>, <code>symbol_from_code</code>, <code>symbol_code</code>, <code>symbol_text</code></td><td><span class="skadi-pill">Stable</span></td></tr>
  </tbody>
</table>

## Зачем Symbol и Char {#why-symbols}

Три типа различают уровень «значения»: `Text` — последовательность, `Symbol` —
ровно один Unicode scalar value, `Char` — ASCII-символ. Одинаковый вид при выводе
не делает их взаимозаменяемыми: `Symbol` не является строкой длины один.

<div class="skadi-rationale">
  <div class="skadi-rationale__label">Причины ключевых решений</div>
  <ul>
    <li><strong>Symbol ≠ строка длины один.</strong> Один scalar value — это кодовая точка Юникода, а не произвольный видимый знак из нескольких scalars.</li>
    <li><strong>Char — узкий ASCII-тип.</strong> Для гарантированно одного байта без сюрпризов Unicode.</li>
  </ul>
</div>

## Три разных значения {#three-types}

| Тип | Что хранит | Пример |
|---|---|---|
| `Text` | последовательность Unicode scalar values | `new Text name = "Я🙂"` |
| `Symbol` | один Unicode scalar value | `new Symbol mark = "🙂"` |
| `Char` | ASCII-символ | `new Char separator = ','` |

## Индексация и обход {#indexing}

```skadi
new Text text = "Я🙂"
new Symbol first = text[0]
output(len(text), "|", byte_len(text))
output(first, "|", symbol_code(first))
iterate text as item {
    output(item)
}
```

Индекс — номер scalar с нуля; `text[i]` возвращает `Symbol`. Неверный индекс
останавливает программу с `SC-RT-355`, без `on error`. При обходе `item` — `Symbol`.
Замена исходной переменной Text во время обхода не меняет уже начатый снимок.

## Создание и преобразования {#conversions}

```skadi
new Symbol star = "★"
new Symbol from_code = symbol_from_code(9733) on error { return 1 }
new Symbol from_text = symbol_from_text("★") on error { return 2 }
output(star == from_code, "|", star == from_text)
new Text printable = symbol_text(star)
output(printable, "|", symbol_code(star))
```

<div class="skadi-builtins__head">
<span>Функция</span>
<span>Аргументы</span>
<span>Результат</span>
<span>Правило</span>
</div>

<details class="skadi-builtin" markdown="1">
<summary>
<span class="skadi-builtin__fn">symbol_from_text</span>
<span><code>Text</code></span>
<span><code>Symbol</code> · on error</span>
<span>ровно один scalar</span>
</summary>

Литерал в кавычках допустим в контексте Symbol, если содержит ровно один scalar. Обычный Text не превращается в Symbol неявно.
</details>

<details class="skadi-builtin" markdown="1">
<summary>
<span class="skadi-builtin__fn">symbol_from_code</span>
<span><code>Int</code></span>
<span><code>Symbol</code> · on error</span>
<span>код 0..U+10FFFF, кроме суррогатов</span>
</summary>

Отрицательное число, суррогат или код выше U+10FFFF отклоняются, а не усекаются.
</details>

<details class="skadi-builtin" markdown="1">
<summary>
<span class="skadi-builtin__fn">symbol_code</span>
<span><code>Symbol</code></span>
<span><code>u32</code></span>
<span>кодовая точка</span>
</summary>

Обычное преобразование без `on error`.
</details>

<details class="skadi-builtin" markdown="1">
<summary>
<span class="skadi-builtin__fn">symbol_text</span>
<span><code>Symbol</code></span>
<span><code>Text</code></span>
<span>текст из символа</span>
</summary>

Создаёт Text по обычным правилам выделения памяти; не принимает прямой `on error` — отказ обрабатывается на границе Memory/danger.
</details>

В присваивании существующему Symbol отказ сохраняет прежнее значение.

## Scalar и видимый символ {#scalar}

Буква `e` плюс combining acute accent U+0301 — два scalars, хотя на экране могут
выглядеть одним знаком. Семейные emoji и некоторые флаги тоже могут состоять из
нескольких scalars. `len`, индекс и `slice` не считают пользовательские
<abbr class="skadi-term" data-tip="видимый знак; может состоять из нескольких scalar values">grapheme cluster</abbr>. Автоматическая Unicode-нормализация при поиске и
сравнении не выполняется.

<details class="skadi-spoiler" markdown="1">
<summary>NUL и границы путей</summary>

NUL — допустимое содержимое Text/Symbol: его код 0, он не завершает Text. На
границе путей ОС действуют другие ограничения — см. [Path](paths.md). Для
кодировки и декодировки байтов используйте [Text](text-path.md).
</details>
