# Label и tag в Skadi

<div class="skadi-hero">
  <div class="skadi-hero__types">
    <code>label</code><code>tag</code>
  </div>
  <p class="skadi-hero__lead">Собственные типы с именованными вариантами: <code>label</code> — числовые коды, <code>tag</code> — символические варианты.</p>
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
    <tr><td><code>label</code></td><td>числовой номинальный тип с явными дискриминантами</td><td><span class="skadi-pill">Stable</span></td></tr>
    <tr><td><code>tag</code></td><td>символический номинальный тип без числового контракта</td><td><span class="skadi-pill">Stable</span></td></tr>
    <tr><td><code>when</code></td><td>выбор варианта по <code>is</code></td><td><span class="skadi-pill">Stable</span></td></tr>
    <tr><td><code>ErrorCode</code></td><td>специальный <code>label</code> для <code>danger</code>/<code>on error</code></td><td><span class="skadi-pill">Stable</span></td></tr>
  </tbody>
</table>

## Зачем label и tag {#why}

Обе формы — <abbr class="skadi-term" data-tip="тип, различаемый по имени, а не по внутренней структуре">номинальные типы</abbr> с именованными вариантами. Разница в контракте: `label`
несёт явные числовые коды, `tag` — только символические варианты.

<div class="skadi-rationale">
  <div class="skadi-rationale__label">Причины ключевых решений</div>
  <ul>
    <li><strong><code>label</code> — числовой.</strong> Дискриминанты явные и уникальные, чтобы код был стабильным (например, код завершения).</li>
    <li><strong><code>tag</code> — символический.</strong> Нет доступного пользователю числового контракта — вариант существует только по имени.</li>
  </ul>
</div>

## Label {#label}

```skadi
label ExitCode {
    Success = 0
    InvalidInput = 64
}
```

Числовой номинальный тип с обязательными явными уникальными дискриминантами.

## Tag {#tag}

```skadi
tag Direction {
    North
    South
}
```

Символический номинальный тип без числового контракта.

## when — выбор варианта {#when}

```skadi
new Direction direction = Direction.North

when direction {
    is North {
        output("north")
    }
    is South {
        output("south")
    }
}
```

## ErrorCode {#errorcode}

Специальный `label ErrorCode` использует тот же механизм, но дополнительно требует
первым вариантом `Ok = 0` — это код успеха для `danger`/`on error` flow. Подробнее:
[обработка ошибок](functions-errors.md).

Обе формы работают как типы значений, параметров и результатов функций. Варианты
не смешиваются с `Int` и с другими номинальными типами.
