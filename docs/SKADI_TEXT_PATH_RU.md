# Text в Skadi

<div class="skadi-hero">
  <div class="skadi-hero__types">
    <code>Text</code>
  </div>
  <p class="skadi-hero__lead">Проверенный UTF-8 текст. Символ — <abbr class="skadi-term" data-tip="Unicode scalar value: кодовая точка Юникода, не байт и не grapheme">scalar value</abbr>; пути ОС — отдельный тип <code>Path</code>.</p>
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
    <tr><td>Создание</td><td><code>"текст"</code> или <code>concat(a, b)</code></td><td><span class="skadi-pill">Stable</span></td></tr>
    <tr><td>Длина / поиск / часть</td><td><code>len</code>, <code>byte_len</code>, <code>contains</code>, <code>find</code>, <code>slice</code>, <code>text[i]</code></td><td><span class="skadi-pill">Stable</span></td></tr>
    <tr><td>Разбить / соединить / заменить</td><td><code>split</code>, <code>join</code>, <code>replace</code></td><td><span class="skadi-pill">Stable</span></td></tr>
    <tr><td>Байты</td><td><code>text_bytes</code>, <code>text_from_utf8</code></td><td><span class="skadi-pill">Stable</span></td></tr>
    <tr><td>Symbol</td><td><code>symbol_from_code</code>, <code>symbol_from_text</code></td><td><span class="skadi-pill">Stable</span></td></tr>
  </tbody>
</table>

## Зачем Text {#why-text}

Text — неизменяемое строковое значение в проверенной кодировке UTF-8. Оно
value-safe: присваивание даёт самостоятельное значение. Символьные операции
работают со scalar values и не разрезают кодировку символа.

<div class="skadi-rationale">
  <div class="skadi-rationale__label">Причины ключевых решений</div>
  <ul>
    <li><strong>Проверенный UTF-8.</strong> Некорректные байты не проходят неявно: <code>text_from_utf8</code> проверяет строго и требует <code>on error</code>.</li>
    <li><strong>Scalar, а не grapheme.</strong> <code>len("Пр") == 2</code>; буква и combining mark считаются двумя символами.</li>
  </ul>
</div>

## Создание и вывод {#creation}

```skadi
new Text name = "Ada"
new Text greeting = concat("Hello, ", name)
output(greeting)
```

## Операции {#operations}

<div class="skadi-builtins__head">
<span>Операция</span>
<span>Аргументы</span>
<span>Результат</span>
<span>Назначение</span>
</div>

<details class="skadi-builtin" markdown="1">
<summary>
<span class="skadi-builtin__fn">len</span>
<span><code>Text</code></span>
<span><code>Int</code></span>
<span>число Unicode scalars</span>
</summary>

`len("Пр")` равно 2. Байты считает `byte_len`.
</details>

<details class="skadi-builtin" markdown="1">
<summary>
<span class="skadi-builtin__fn">byte_len</span>
<span><code>Text</code></span>
<span><code>Int</code></span>
<span>число UTF-8-байтов</span>
</summary>

`byte_len("Пр")` равно 4; NUL внутри текста считается обычным байтом.
</details>

<details class="skadi-builtin" markdown="1">
<summary>
<span class="skadi-builtin__fn">contains</span>
<span><code>Text</code>, <code>Text</code></span>
<span><code>Bool</code></span>
<span>есть ли подстрока</span>
</summary>

Поиск точный, без изменения регистра и нормализации.
</details>

<details class="skadi-builtin" markdown="1">
<summary>
<span class="skadi-builtin__fn">find</span>
<span><code>Text</code>, <code>Text</code></span>
<span><code>Int</code></span>
<span>позиция первого совпадения</span>
</summary>

Символьная позиция либо `-1`; пустой needle совпадает в позиции 0.
</details>

<details class="skadi-builtin" markdown="1">
<summary>
<span class="skadi-builtin__fn">slice</span>
<span><code>Text</code>, <code>Int</code>, <code>Int</code></span>
<span><code>Text</code></span>
<span>часть текста</span>
</summary>

Границы нормализуются в `[0, len]`; обратный интервал даёт пустой Text. Не разрезает кодировку символа.
</details>

<details class="skadi-builtin" markdown="1">
<summary>
<span class="skadi-builtin__fn">text[i]</span>
<span><code>Text</code>, <code>Int</code></span>
<span><code>Symbol</code></span>
<span>один scalar по индексу</span>
</summary>

Вне границ — диагностируемая ошибка, а не `on error`.
</details>

<details class="skadi-builtin" markdown="1">
<summary>
<span class="skadi-builtin__fn">split</span>
<span><code>Text</code>, <code>Text</code></span>
<span><code>Text List</code> · on error</span>
<span>разбить по разделителю</span>
</summary>

Сохраняет пустые поля; пустой разделитель — ошибка.
</details>

<details class="skadi-builtin" markdown="1">
<summary>
<span class="skadi-builtin__fn">join</span>
<span><code>Text List</code>, <code>Text</code></span>
<span><code>Text</code></span>
<span>соединить с разделителем</span>
</summary>

Разделитель вставляется только между элементами; пустой разделитель разрешён.
</details>

<details class="skadi-builtin" markdown="1">
<summary>
<span class="skadi-builtin__fn">replace</span>
<span><code>Text</code>, <code>Text</code>, <code>Text</code></span>
<span><code>Text</code></span>
<span>заменить все совпадения</span>
</summary>

Заменяет все неперекрывающиеся совпадения; исходный текст не меняется. Пустой needle — вставка между scalars и по краям.
</details>

<details class="skadi-builtin" markdown="1">
<summary>
<span class="skadi-builtin__fn">text_bytes</span>
<span><code>Text</code></span>
<span><code>u8 List</code></span>
<span>байты UTF-8</span>
</summary>

Самостоятельный список байтов; C-терминатор не добавляется. Изменение массива не меняет исходный текст.
</details>

<details class="skadi-builtin" markdown="1">
<summary>
<span class="skadi-builtin__fn">text_from_utf8</span>
<span><code>u8 List</code></span>
<span><code>Text</code> · on error</span>
<span>проверить байты и создать Text</span>
</summary>

Проверяет строго: некорректные байты не заменяются на U+FFFD и не дают успешный пустой Text. Требует `on error`.
</details>

## Symbol-преобразования {#symbols}

```skadi
new Symbol mark = symbol_from_code(9733) on error { return 1 }
output(symbol_text(mark), " code=", symbol_code(mark))
mark = symbol_from_text("ab") on error { output("expected one scalar") }
```

`symbol_from_text` требует ровно один scalar, `symbol_from_code` — допустимый код без
суррогатов. Ошибка присваивания сохраняет прежний Symbol. `symbol_code` возвращает
`u32`, `symbol_text` создаёт Text. Подробнее: [Symbol и Char](symbols.md).

## Значение и оригинал {#value}

Обычное текстовое значение самостоятельно: замена исходной переменной не меняет
уже сохранённое значение. Содержимое Text неизменяемо; присваивание заменяет
значение переменной. `view` даёт чтение оригинала, `edit` — изменение исходной
переменной на время вызова: см. [владение](ownership.md).

<details class="skadi-spoiler" markdown="1">
<summary>Кодировка и пути ОС</summary>

Символ — Unicode scalar value, не <abbr class="skadi-term" data-tip="видимый знак; может состоять из нескольких scalar values, например буква + combining mark">grapheme cluster</abbr>. NUL — обычное содержимое, не конец Text. Path сохраняет
байтовое представление ОС; scalar Text-операции к нему неприменимы. Для передачи
байтов в C используйте объявленный [Buffer ABI](c-abi.md), а не предположение о
внутреннем представлении Text. Размещение в регионе добавляет правила времени
жизни из [Memory](memory.md).
</details>
