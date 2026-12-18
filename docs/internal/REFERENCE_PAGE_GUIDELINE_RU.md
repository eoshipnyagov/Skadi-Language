# Гайдлайн справочной страницы Skadi

Этот документ фиксирует единый формат «справочной страницы» документации:
страниц, которые описывают конструкции, типы и функции языка. Канонический
эталон — страница «Векторы» (`docs/SKADI_VECTORS_RU.md`).

Оформление — высококонтрастная ч/б тема в `docs/assets/skadi-theme.css`
(единый источник правды, читается sync-скриптом). Все классы ниже уже готовы
к использованию; новые классы добавлять туда же.

## Анатомия страницы (сверху вниз)

1. `# Заголовок` — вида «Тема в Skadi».
2. `skadi-hero` — крупное интро: чипы типов/фич + одно предложение «что это».
3. `skadi-meta` — статус, «Появилось», авто «Обновлено» и «Коммит».
4. `## Сводка {#summary}` — таблица-карта «Возможность | Кратко | Статус».
5. `## Зачем … {#why-…}` — 2–3 предложения мотивации + `skadi-rationale`.
6. Карточки фич (`## … {#anchor}`) — сигнатура / таблица / пример / «почему» / «реализация».
7. `skadi-builtins` — функции/операторы в виде раскрывающихся строк-таблицы.
8. `skadi-spoiler` — второстепенные детали (lowering, границы MVP).
9. `skadi-term` — термины с тултипом.

## Жёсткие правила .md

### 1. Якоря на каждом заголовке
Каждый `h2`/`h3` обязан иметь явный якорь `{#…}`. Без него кириллический
заголовок получает в оглавлении `_1`, `_2`, … (slugify выкидывает не-ASCII).

### 2. Провенанс
В `skadi-meta` обязательно: `<!--@updated-->` и `<!--@commit-->`. Их заполняет
`scripts/add_doc_provenance.py` из git (дата/коммит последней правки исходника).
Руками не писать.

### 3. `<details markdown="1">` — строго с нулевого отступа
Любой блок `<details markdown="1">` (спойлеры и строки `skadi-builtin`) пишется
с нулевого отступа. С отступом или внутри `<div>`-обёртки md_in_html экранирует
содержимое и Markdown перестаёт обрабатываться (бэктики остаются буквальными).

### 4. Код
Блоки кода — ` ```skadi `. В skadi-блоках запрещены (проверяет
`check_docs_consistency.py`):
- `List(T)` — legacy-синтаксис типа;
- `fn … -> …` — символьная стрелка возврата;
- `output(…) on error` — non-danger I/O с обработчиком.

### 5. Тултипы
`<abbr class="skadi-term" data-tip="краткое описание">термин</abbr>` — пунктирное
подчёркивание + CSS-тултип по наведению. Без `title`, без JS.

### 6. Англицизмы
Слова с русским аналогом — по-русски («понижается», а не «lower’ится»;
«вспомогательные функции», а не «helper-функции»). Оставляем только устоявшиеся
термины: value-*, POD, SIMD, swizzling, MVP, checked, IEEE.

## Справочник компонентов

### `skadi-hero` — интро
```html
<div class="skadi-hero">
  <div class="skadi-hero__types">
    <code>Vec2</code><code>Vec3</code><code>Vec4</code>
  </div>
  <p class="skadi-hero__lead">Встроенные value-типы с компонентами <code>f32</code>.</p>
</div>
```

### `skadi-meta` — метаданные
```html
<div class="skadi-meta">
  <span class="skadi-meta__status">Experimental · v1.3</span>
  <span class="skadi-meta__field"><b>Появилось</b> v1.3</span>
  <span class="skadi-meta__field"><b>Обновлено</b> <!--@updated--></span>
  <span class="skadi-meta__field"><b>Коммит</b> <!--@commit--></span>
</div>
```
Статус-пилюля по умолчанию чёрная; `--compat` даёт серую (compatibility).

### `skadi-summary` — таблица-карта
Только raw-HTML (attr_list к таблицам в этой версии Python-Markdown не работает):
```html
<table class="skadi-summary">
  <thead>
    <tr><th>Возможность</th><th>Кратко</th><th>Статус</th></tr>
  </thead>
  <tbody>
    <tr><td><code>Vec2</code>/<code>Vec3</code>/<code>Vec4</code></td><td>value-тип из <code>f32</code></td><td><span class="skadi-pill">Experimental</span></td></tr>
  </tbody>
</table>
```

### `skadi-rationale` — «почему так решено»
```html
<div class="skadi-rationale">
  <div class="skadi-rationale__label">Причины ключевых решений</div>
  <ul>
    <li><strong>…</strong> …</li>
  </ul>
</div>
```

### `skadi-impl` — место реализации
```html
<div class="skadi-impl"><span class="skadi-impl__label">Реализация</span><a href="https://github.com/eoshipnyagov/Skadi-Language/blob/master/src/…">file.rs</a></div>
```

### `skadi-spoiler` — второстепенная деталь
```html
<details class="skadi-spoiler" markdown="1">
<summary>Понижение в C и границы MVP</summary>

Содержимое (Markdown, без отступа).
</details>
```

### `skadi-builtins` — список функций/операторов
Шапка + строки `<details markdown="1">`; свёрнутая строка выглядит как строка
таблицы, по клику раскрывается. Всё — с нулевого отступа:
```html
<div class="skadi-builtins__head">
<span>Функция</span>
<span>Аргументы</span>
<span>Результат</span>
<span>Назначение</span>
</div>

<details class="skadi-builtin" markdown="1">
<summary>
<span class="skadi-builtin__fn">dot</span>
<span>два <code>VecN</code> одной размерности</span>
<span><code>Float</code></span>
<span>проекция и угол между векторами</span>
</summary>

Описание (Markdown, без отступа).
</details>
```
Имена типов в шапке оборачиваются в `<code>` (фирменная подложка типов).

### `skadi-term` — тултип
```html
<abbr class="skadi-term" data-tip="описание">термин</abbr>
```

## Gotchas

- `<details markdown="1">` не работает с отступом и внутри `<div>`-обёртки.
- Material добавляет иконку в `summary::before`/`::after` — она уже заглушена
  в сбросе темы (`skadi-theme.css`); не переопределять точечно.
- Таблицу `skadi-summary` пишем raw-HTML: `{: .class}` после таблицы не
  применяется.
- Пилюли/статусы: базовый чёрный — обычное состояние, `--compat` — серый.
- Файл темы: `docs/assets/skadi-theme.css`; sync-скрипт читает его как источник.
- Проверка перед мерджем:
  `python scripts/check_docs_consistency.py` →
  `python scripts/sync_docs_site.py` →
  `python scripts/add_doc_provenance.py` →
  `python -m mkdocs build --strict`.
