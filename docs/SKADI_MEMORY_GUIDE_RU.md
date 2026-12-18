# Memory в Skadi

<div class="skadi-hero">
  <div class="skadi-hero__types">
    <code>Memory</code>
  </div>
  <p class="skadi-hero__lead">Область для динамических данных с явным бюджетом. Для временных результатов, которые освобождаются вместе.</p>
</div>

<div class="skadi-meta">
  <span class="skadi-meta__status">Experimental · v1.3</span>
  <span class="skadi-meta__field"><b>Появилось</b> v1.3</span>
  <span class="skadi-meta__field"><b>Обновлено</b> <!--@updated--></span>
  <span class="skadi-meta__field"><b>Коммит</b> <!--@commit--></span>
</div>

## Сводка {#summary}

<table class="skadi-summary">
  <thead>
    <tr><th>Возможность</th><th>Кратко</th><th>Статус</th></tr>
  </thead>
  <tbody>
    <tr><td><code>memory(ByteSize)</code></td><td>создать регион с бюджетом</td><td><span class="skadi-pill">Experimental</span></td></tr>
    <tr><td><code>place in</code></td><td>разместить payload в регионе</td><td><span class="skadi-pill">Experimental</span></td></tr>
    <tr><td><code>Memory.reset()</code></td><td>очистить регион, сохранив бюджет</td><td><span class="skadi-pill">Experimental</span></td></tr>
    <tr><td>Освобождение</td><td>при break/continue — в обратном порядке</td><td><span class="skadi-pill">Experimental</span></td></tr>
  </tbody>
</table>

## Зачем Memory {#why}

Memory задаёт область с явным бюджетом. Это capability: его нельзя копировать,
класть в `List`/struct, передавать через `Channel` или возвращать как обычное
значение.

<div class="skadi-rationale">
  <div class="skadi-rationale__label">Причины ключевых решений</div>
  <ul>
    <li><strong>Пообъектного <code>free()</code> нет.</strong> Повторное использование бюджета — через <code>reset()</code> всего региона.</li>
    <li><strong><code>Memory.reset()</code>, а не <code>clear()</code>.</strong> <code>clear</code> освобождено для обычных методов (например, <code>Canvas.clear(Color)</code>).</li>
  </ul>
</div>

## Регион {#region}

```skadi
label ErrorCode {
    Ok = 0
    OutOfMemory = 1
}

Memory scratch = memory(8kb) on error {
    output("cannot create memory")
}
```

## Размещение {#place}

```skadi
place in scratch {
    new Text preview = concat("frame-", "preview")
    output(preview)
} on error {
    output("memory budget exceeded")
}
```

Внутри `place in` динамический payload (`Text`, `List` и содержащие их struct)
связан с активным регионом; semantic запрещает опасный escape в долгоживущий owner.

## Очистка {#reset}

```skadi
scratch.reset()
```

После `reset()` старые region-owned значения использовать нельзя. Очистка активного
региона внутри его `place in` запрещена. Правила действуют и через функции.

## Выход из цикла {#loop}

При `break`/`continue` локальные ресурсы покидаемых блоков освобождаются в обратном
порядке объявления; внешние остаются доступными. Локальный List освобождает backing
и собственные Text/Path-снимки при выходе из scope, `return`, `break` и `continue`.

<details class="skadi-spoiler" markdown="1">
<summary>Что пока отсутствует</summary>

embedded allocator contract; полный lifetime/borrow calculus и first-class
references; автоматическое управление произвольными OS resources. Подробности —
[Memory examples](../internal/memory-model-examples.md) и [Memory Draft](../internal/memory-model-draft.md).
</details>
