# RFC: loop control в обработчиках fallible-объявлений

Статус: **accepted and implemented** (2026-11-30).
Дата: 2026-11-30.
Связано: [LG-ERG-013](LANGUAGE_BACKLOG_RU.md), находка Робоколонии
`LG-ERG-013`/микромайнкрафт.
Затрагивает: semantic analysis, Unicode/legacy codegen, диагностику и
документацию по обработке ошибок.

## 1. Кратко

Предлагается разрешить `break` и `continue` в `on error` обработчике
fallible-**объявления**, если этот обработчик находится в теле цикла.
Они считаются завершением пути наравне с `return` и `return error`:

```skadi
while i < count {
    new Int value = read_value() on error {
        continue
    }
    total = total + value
    i = i + 1
}
```

Ключевое условие: `break`/`continue` должны выходить из цикла, который
**содержит объявление**, а не из цикла, созданного внутри самого обработчика.
После `continue`/`break` имя `value` не существует, но код после объявления
в этой итерации не выполняется.

## 2. Текущее поведение

### 2.1. Обработчик fallible-объявления

Для `new Type name = danger_call(...) on error { ... }` требуется, чтобы
обработчик завершал путь. Проверка `block_guarantees_termination`
(`semantic_analysis.rs`) принимает только:

- `return`;
- `return error`;
- `if`/`when`/вложенный блок, все ветви которого завершаются так же.

`break` и `continue` не считаются завершением, поэтому текущий код даёт:

```text
[SC-SEM-040] fallible declaration 'value' requires its 'on error' handler
to terminate with return or return error; the binding does not exist on
failure.
```

Это сообщение точное по смыслу, но не учитывает loop-control.

### 2.2. Обработчик fallible-присваивания

Для `value = danger_call(...) on error { ... }` такого требования нет:
обработчик может завершиться обычным падением в поток после `on error`.
`continue`/`break` внутри него уже принимаются semantic-проверкой циклов и
работают в codegen. Проверено на текущем компиляторе:

```skadi
danger fn read_value() returns Int { return 1 }

fn total() returns Int {
    new Int sum = 0
    new Int i = 0
    while i < 3 {
        new Int value = 0
        value = read_value() on error { continue }
        sum = sum + value
        i = i + 1
    }
    return sum
}
```

Программа собирается и печатает `3`, то есть цикл продолжается после
успешных вызовов; обработчик с `continue` не ломает очистку и состояние
ошибки.

### 2.3. Почему ограничение вообще существует

`new Type name = ...` создаёт binding только при успехе. Если обработчик
завершается обычным `pass`/падением в поток, следующий код увидел бы
несуществующее имя. Поэтому handler обязан завершить путь. `return` — один
способ; `break`/`continue` — другой, если цикл снаружи.

## 3. Предложение

### 3.1. Семантика

`break` и `continue` в обработчике fallible-объявления:

- допустимы только тогда, когда обработчик лексически находится в теле
  цикла (`while`, `for`, `iterate`);
- относятся к ближайшему **внешнему** циклу, как обычные `break`/`continue`;
- завершают текущий путь: код после объявления в этой итерации не
  выполняется;
- не создают binding и не делают его доступным после;
- выполняют обычную очистку: временные значения неудавшегося вызова,
  локальные ресурсы итерации и восстановление состояния ошибки;
- не откатывают уже выполненные побочные эффекты (как и `return`).

Если обработчик содержит собственный цикл, `break`/`continue` внутри
этого внутреннего цикла относятся к нему и **не** считаются завершением
пути обработчика. Завершением считается только loop-control на уровне
самого обработчика (включая его `if`/`when`/вложенные блоки, но не тела
вложенных циклов).

### 3.2. Примеры

Допустимо:

```skadi
while i < count {
    new Int value = read_value() on error {
        continue
    }
    total = total + value
    i = i + 1
}
```

```skadi
while true {
    new Text command = read_line() on error {
        break
    }
    if command == "quit" {
        break
    }
    output(command)
}
```

```skadi
new Int value = read_value() on error {
    if retry {
        continue
    } else {
        return 1
    }
}
```

Недопустимо:

```skadi
new Int value = read_value() on error {
    continue // нет внешнего цикла: обычная ошибка loop-control
}
```

```skadi
new Int value = read_value() on error {
    pass // путь не завершён: binding отсутствует
}
```

```skadi
while outer {
    new Int value = read_value() on error {
        while inner {
            continue // это внутренний цикл; путь обработчика не завершён
        }
    }
    output(value) // ошибка: value может не существовать
}
```

## 4. Статический анализ (реализовано)

Нельзя просто добавить `break`/`continue` в глобальный
`statement_guarantees_termination`: этот предикат также используется для тел
циклов, чтобы решить, нужна ли проверка сохранения владения
(`ensure_loop_preserves_ownership`). Если тело цикла заканчивается
`continue`, такая проверка всё равно нужна, поэтому loop-control не должен
считаться «выходом из функции».

Реализация:

- `block_guarantees_exit(block, allow_loop_control)` — общий обход;
- `block_guarantees_termination(block)` — `allow_loop_control = false`
  (danger fn, тела циклов, прежняя семантика);
- `block_guarantees_handler_exit(block)` — `allow_loop_control = true`;
- fallible-объявления используют только `block_guarantees_handler_exit`.

Свойства сохраняются:

- проверка loop-control отдельно отклоняет `break`/`continue` вне цикла;
- обход не рекурсирует в тела `while`/`for`/`iterate`, поэтому loop-control
  внутри вложенного цикла не делает обработчик завершённым;
- `if`/`when`/обычный блок рекурсируются, поэтому ветви
  `continue`/`break`/`return` анализируются одинаково.

Глубину цикла не передаём: отсутствие рекурсии в тела циклов уже даёт
консервативный и достаточный результат. Отдельная диагностика «continue
относится к вложенному циклу» остаётся открытым вопросом.

## 5. Диагностика

Сообщение SC-SEM-040 обновить:

```text
fallible declaration '<name>' requires its 'on error' handler to terminate
with return, return error, break, or continue; the binding does not exist
on failure.
```

Для `continue`/`break` без внешнего цикла оставить существующую ошибку
loop-control, но добавить подсказку: «loop control in a fallible handler
targets the loop that contains the declaration».

## 6. Codegen

Реализовано и проверено на обоих backend’ах. Новых конструкций C не
требуется. Fallible-объявление уже использует `recovery_attempt`:

- при ошибке `propagate_failure` переходит в handler-блок;
- `cleanup_since(depth)` для `continue`/`break` выполняет очистку до уровня
  цикла;
- cleanup-действие recovery восстанавливает предыдущее
  `sk_unicode_failure`/`sk_unicode_timed_out`;
- после handler-блока `done:` восстанавливает состояние, но при
  `continue`/`break` этот код пропускается — состояние уже восстановлено
  очисткой.

Проверка на fallible-присваивании (см. §2.2) подтверждает, что этот путь
работает. Для объявления нужно добавить e2e-тесты на:

- `continue` при отказе danger-вызова;
- `break` при отказе;
- владеющий target (`Text`, `List`) — очистка при `continue`/`break`;
- `if`/`when` с разными исходами;
- успешный вызов — binding используется, цикл идёт дальше;
- оба backend’а (Unicode и legacy), если legacy поддерживает fallible
  declaration в этой форме.

## 7. Совместимость и влияние

- Новые программы принимаются; существующие valid-программы не меняются.
- Меняется только текст диагностики для отклоняемых обработчиков.
- Производительность не меняется: loop-control уже lowered в C.
- `pass` и падение в поток по-прежнему запрещены.
- `danger fn` с обработчиком `continue` вне цикла по-прежнему отклоняется
  проверкой loop-control.

## 8. Альтернативы

1. **Оставить как есть**: объявлять переменную заранее и использовать
   assignment-форму. Работает, но добавляет `new Int value = 0` и шум;
   именно это раздражало в микромайнкрафте.
2. **Разрешить `pass`**: binding может не существовать, поэтому нужен
   default-значение; это скрывает ошибку и противоречит модели.
3. **Default-значение при отказе**: скрывает отказ, отклонено.
4. **Labeled break/continue**: новая синтаксическая форма, вне scope RFC.
5. **Разрешить loop-control только для невладеющих типов**: очистка уже
   работает для владеющих; специальное ограничение не нужно.

## 9. Acceptance criteria

- `new Type x = danger_call() on error { continue }` внутри цикла
  компилируется и выполняется;
- то же с `break`;
- `continue` в обработчике без внешнего цикла — ошибка loop-control;
- `continue` во вложенном цикле обработчика не удовлетворяет требованию
  завершения;
- `pass`/пустой handler по-прежнему дают SC-SEM-040;
- владеющий target не течёт при отказе и loop-control;
- обновлены `SKADI_FUNCTIONS_ERRORS_RU/EN`, `SKADI_CONTROL_FLOW_RU/EN`,
  quick reference и LG-ERG-013.

## 10. Открытые вопросы

- Нужно ли разрешать `break`/`continue` в handler’ах **fallible-присваивания**
  формально (сейчас работает, но не описано в доках)?
- Нужна ли отдельная диагностика для «continue относится к вложенному циклу,
  а не к циклу объявления»?
- Есть ли смысл в labeled loop-control в будущем, если появятся вложенные
  циклы с несколькими fallible-объявлениями?
