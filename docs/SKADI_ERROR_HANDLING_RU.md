# Обработка ошибок: on error

<div class="skadi-hero">
  <div class="skadi-hero__types">
    <code>on error</code>
  </div>
  <p class="skadi-hero__lead">Действие при отказе конкретной операции. Не универсальный <code>try/catch</code>.</p>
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
    <tr><td>Причина отказа</td><td><code>on error name { … }</code> даёт <code>ErrorInfo</code></td><td><span class="skadi-pill">Stable</span></td></tr>
    <tr><td>Присваивание</td><td><code>value = op() on error { … }</code> — сохраняет прежнее значение</td><td><span class="skadi-pill">Stable</span></td></tr>
    <tr><td>Объявление</td><td><code>new T value = op() on error { return … }</code> — нужен завершающий путь</td><td><span class="skadi-pill">Stable</span></td></tr>
    <tr><td>Без результата</td><td><code>write(…) on error { … }</code></td><td><span class="skadi-pill">Stable</span></td></tr>
    <tr><td>Свои ошибки</td><td><code>danger fn</code> + <code>return error Code</code></td><td><span class="skadi-pill">Stable</span></td></tr>
  </tbody>
</table>

## Зачем on error {#why}

Обработчик задаёт действие при отказе конкретной поддержанной операции. Это не
общий `try/catch`: bounds, overflow и lifecycle violations остаются ошибками
программы и не перехватываются.

<div class="skadi-rationale">
  <div class="skadi-rationale__label">Причины ключевых решений</div>
  <ul>
    <li><strong>Явный отказ.</strong> Ошибки функции объявляются через <code>danger fn</code>, а не скрытым exception flow.</li>
    <li><strong>Ошибка не кодирует успех.</strong> <code>Ok = 0</code> — статус успеха, поэтому <code>return error Ok</code> запрещён.</li>
  </ul>
</div>

## Получить причину отказа {#reason}

```skadi
new Text content = "previous"
content = read("notes.txt") on error failure {
    if failure.reason == ErrorReason.NotFound {
        output("Файл не найден")
    } else {
        output("Не удалось прочитать файл: ", failure)
    }
}
```

`failure` — <abbr class="skadi-term" data-tip="неизменяемая запись с причиной отказа; доступна только внутри обработчика">ErrorInfo</abbr>. Имя выбирает автор; поля неизменяемы.
`failure.reason` — закрытый nominal-тип `ErrorReason`; `failure.matches(ErrorCode.X)`
проверяет собственную ошибку.

| Причина | Значение |
|---|---|
| `EndOfInput` | EOF до получения данных |
| `NotFound`, `PermissionDenied` | путь не найден / ОС отказала |
| `InvalidUtf8`, `InvalidPath` | неверный UTF-8 или путь (NUL) |
| `InvalidValue` | неуспешное checked-преобразование |
| `EmptyList` | pop из пустого списка |
| `OutOfMemory` | не хватило бюджета |
| `TimedOut`, `Closed`, `Stopped` | таймаут / закрытый канал / остановка |
| `UserError` | собственный `return error` |
| `IoError` | другой внешний I/O-отказ |

## Три формы использования {#forms}

| Форма | Когда | При отказе |
|---|---|---|
| `value = op() on error { … }` | переменная существует | сохраняется прежнее значение |
| `new T value = op() on error { return … }` | переменная нужна после успеха | handler обязан завершить путь |
| `op() on error { … }` | операция без результата | выполняется handler |

```skadi
new Int result = 42
result = require_positive(-1) on error {
    output("using fallback")
}
output(result) // 42 — прежнее значение
```

Для объявления новой переменной тип указывается явно; обработчик должен завершить
путь через `return`/`return error` или, внутри цикла, `break`/`continue`.

## Передать ошибку вызывающей стороне {#propagate}

```skadi
danger fn checked_setting(Int raw) returns Int {
    new Int value = require_positive(raw) on error {
        return error InvalidInput
    }
    return value
}
```

`return error` допустим только внутри `danger fn`. Автоматического проброса без
обработчика нет.

## Что on error не перехватывает {#not-caught}

Неверный индекс List/Text — `SC-RT-351`/`SC-RT-355`; переполнение — `SC-RT-350`.
Обычные non-danger вызовы, `output`, `fs.join` и `fs.is_dir` не принимают обработчик.

<details class="skadi-spoiler" markdown="1">
<summary>Какие операции поддерживают on error</summary>

Собственные `danger fn`; `read`/`write`/`input`/`args`/`fs.list`/методы File;
`List.pop()` (объявление и присваивание); `split`; проверяемые `as_i*`/`as_u*`/`as_f32`;
Channel и ожидание Task с таймаутом; `memory(...)` и `place in …`. У каждой операции
свой контракт отказа.

Для операции без результата можно явно написать `on error { pass }` — скрывает
отказ от последующего кода; используйте, только когда результат не влияет на
дальнейшие действия.
</details>
