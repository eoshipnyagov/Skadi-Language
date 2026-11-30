# Обработка ошибок: on error

`on error { ... }` задаёт действие при отказе конкретной операции.
Если операция успешна, обработчик пропускается и выполнение продолжается.
Если она завершилась ошибкой, выполняется блок обработчика.

Начните с [функций](functions-errors.md). Здесь описана новая сборка из текущих
исходников; опубликованный релиз может иметь другие правила.

## Получить причину отказа

Добавьте произвольное имя после `on error`, если нужно разобрать ошибку:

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

`failure` имеет тип `ErrorInfo`. Имя и его поля неизменяемы и доступны только
в обработчике. Имя выбирает автор программы; слово `failure` не зарезервировано.
Имя не может совпадать с уже видимым именем: shadowing запрещён.
Без имени прежняя запись `on error { ... }` работает как раньше.
Вложенному обработчику дайте другое имя: его ошибка не меняет внешний снимок.

`failure.reason` — значение стандартного nominal-типа `ErrorReason`. Сравнивайте
его в if или when; не разбирайте текст, напечатанный `output(failure)`.
`ErrorInfo` не имеет поля `.code`, его нельзя сравнивать через `==`;
`matches` принимает только `ErrorCode`. `ErrorReason` — закрытый стандартный
тип: его нельзя переобъявить своим `tag` или сравнивать с `Int`.

| Причина | Значение |
|---|---|
| `EndOfInput` | EOF до получения данных; пустая строка с переводом строки не является ошибкой |
| `NotFound`, `PermissionDenied` | Путь не найден или ОС отказала в доступе |
| `InvalidUtf8`, `InvalidPath` | Неверный UTF-8 или недопустимый путь, например с NUL |
| `InvalidValue` | Неуспешное checked-преобразование или недопустимый аргумент checked-операции |
| `EmptyList` | Попытка pop из пустого списка |
| `OutOfMemory` | Не удалось разместить данные в доступном бюджете |
| `TimedOut`, `Closed`, `Stopped` | Таймаут, закрытый канал или остановленная операция |
| `UserError` | Собственный `return error` из danger-функции |
| `IoError` | Другой внешний I/O-отказ, включая непрозрачный статус C-адаптера |

Собственные ошибки проверяйте типизированным `matches`:

```skadi
label ErrorCode {
    Ok = 0
    InvalidInput = 1
}
danger fn positive(Int raw) returns Int {
    if raw <= 0 { return error InvalidInput }
    return raw
}
new Int value = 10
value = positive(-1) on error failure {
    if failure.matches(ErrorCode.InvalidInput) {
        output("Введите положительное число")
    } else {
        output(failure)
    }
}
```

Числовое совпадение системного статуса с ErrorCode не считается совпадением.
Capture, reason, matches и прямой вывод не выделяют память через allocator Skadi
и не создают Text. Вывод сохраняет обычный Int-статус ошибки записи.
ErrorInfo можно передать обычной функции или скопировать как небольшое значение;
передача через List/Task/Channel этим срезом не поддерживается.

Эта форма доступна в desktop Unicode backend. Embedded и исторический reference
backend пока не поддерживают именованные handler. Новая форма не расширяет
множество перехватываемых операций: bounds, overflow и lifecycle violations
остаются ошибками программы. `timed_out`, `stopping`, прежнее значение при failed
assignment и отсутствие отката записи файла сохраняют свои контракты.

## Первый пример: выбрать запасное значение

Сохраните полную программу в `errors.skd` и запустите `skadi quick-run errors.skd`:

```skadi
label ErrorCode {
    Ok = 0
    InvalidInput = 1
}

danger fn require_positive(Int value) returns Int {
    if value <= 0 {
        return error InvalidInput
    }
    return value
}

new Int result = 42
result = require_positive(-1) on error {
    output("using fallback")
}
output(result)
```

Ожидаемый вывод программы:

```text
using fallback
42
```

`danger fn` объявляет возможность отказа. `return value` возвращает успешный
результат, `return error InvalidInput` — ошибку. Для собственных danger-функций
объявляется `label ErrorCode`, начинающийся с `Ok = 0`.

В примере присваивание не состоялось: `result` сохранил прежнее значение `42`.
Обработчик напечатал сообщение, затем выполнение дошло до `output(result)`.
Замените `-1` на `7`: обработчик не выполнится, программа напечатает `7`.

## Три формы использования

| Форма | Когда выбирать | Что происходит при отказе |
|---|---|---|
| `value = operation() on error { ... }` | Переменная уже существует | Сохраняется прежнее значение; handler может продолжить работу или завершить текущую функцию |
| `new Type value = operation() on error { return ... }` | Новая переменная нужна только после успеха | В handler она ещё не существует; обработчик обязан завершить путь: `return`/`return error` или, внутри цикла, `break`/`continue` |
| `operation() on error { ... }` | Операция без результата, например `write` | Выполняется handler; дальнейший путь зависит от его операторов |

### Присваивание существующей переменной

Обработчик может сам задать запасной результат. Этот фрагмент использует
`require_positive` из первого примера:

```skadi
new Int selected = 0
selected = require_positive(-1) on error {
    selected = 10
}
output(selected) // 10
```

Если обработчик заканчивается без `return`, выполнение продолжается после него.

### Объявление новой переменной

```skadi
new Text content = read("notes.txt") on error {
    output("cannot read notes.txt")
    return 1
}
output(content)
```

Укажите тип явно. `content` доступен только после успешного чтения. Внутри
обработчика его использовать нельзя: создание значения не состоялось.
`return 1` на верхнем уровне завершает программу с ненулевым кодом. Внутри
функции `return` завершает эту функцию и должен соответствовать её типу результата.
Пустой handler или одно присваивание запасного значения не заменяют завершение
пути в этой форме объявления.

Если объявление находится в цикле, обработчик может завершить путь через
`continue` (следующая итерация) или `break` (выход из цикла):

```skadi
while i < count {
    new Int value = read_value(i) on error {
        continue
    }
    total = total + value
    i = i + 1
}
```

Loop-control должен относиться к циклу, содержащему объявление. `continue`
внутри вложенного цикла самого обработчика не считается завершением пути;
`break`/`continue` вне цикла по-прежнему отклоняются.

Fallible declaration принимает только непосредственный вызов `danger fn`:
`new Int value = make() + 1 on error` отклоняется. `constant` нельзя
инициализировать такой формой — он требует обычного значения; для результата,
который существует только после успеха, используйте `new`. Fallible-присваивание
полю (`obj.field = ... on error`) поддержано и сохраняет старое значение;
индексная запись (`items[i] = ... on error`) не поддержана — сначала сохраните
результат в переменную.

### Операция без результата

```skadi
write("report.txt", "ready") on error {
    output("cannot write report.txt")
    return 1
}
output("written")
```

`write` не возвращает числовой статус. Обработчик нужен у самой операции;
запись `new Int status = write(...)` для неё не используется.
Уже выполненные внешние действия не откатываются: например, файл может быть
частично записан к моменту отказа.

## Передать ошибку вызывающей стороне

Внутри `danger fn` обработчик может завершить функцию через `return error`.
Добавьте к первому примеру:

```skadi
danger fn checked_setting(Int raw) returns Int {
    new Int value = require_positive(raw) on error {
        return error InvalidInput
    }
    return value
}

new Int setting = 10
setting = checked_setting(-1) on error {
    output("setting rejected")
}
```

Здесь внутренняя ошибка явно преобразуется в `InvalidInput`; вызов внешней
функции тоже требует `on error`. Автоматического проброса без обработчика нет.
`return error` допустим только внутри `danger fn`.

`Ok = 0` — статус успеха. `return error Ok` и любой вариант `ErrorCode` со
значением `0` запрещены: ошибка не должна кодировать успех. Используйте
`return value`.

## Какие операции поддерживают on error

| Операции | Где посмотреть правила |
|---|---|
| Собственные `danger fn` | [Функции](functions-errors.md) и пример выше |
| `read`, `write`, `input`, `args`, `fs.list`, методы File | [Ввод, вывод и файлы](io-files.md) |
| `List.pop()` | [Списки](lists.md) |
| `split` | [Text и Path](text-path.md) |
| Проверяемые преобразования `as_i*`, `as_u*`, `as_f32` | [Числовые типы](numeric-types.md) |
| Channel и ожидание Task с ограничением времени | [Каналы](channels.md), [остановка и таймауты](task-control.md) |
| `memory(...)` и `place in ...` | [Memory](memory.md), [расширенная Memory](memory-advanced.md) |

У каждой операции свой контракт отказа. Например, `timed_out` и `stopping`
имеют смысл только в соответствующем контексте Task/Channel; это не общие
переменные ошибки для любого обработчика.

Именованный handler работает и в специализированных формах:

```skadi
Memory region = memory(64b) on error failure {
    output("memory: ", failure)
    return 1
}
place in region {
    new Int value = 1
} on error failure {
    output("placement: ", failure)
}
```

Для `wait ... for ...` используется та же запись; `timed_out` доступен только
в обработчике timed-операции.

## Что on error не перехватывает

Это обработчик конкретной поддержанной операции, а не общий `try/catch`.
Обычные non-danger вызовы, `output`, `fs.join` и `fs.is_dir` не принимают его.
Неверный индекс List/Text завершает программу с `SC-RT-351`/`SC-RT-355`;
переполнение обычной целочисленной арифметики — с `SC-RT-350`.
Эти ошибки нельзя превратить в восстанавливаемые одним добавлением `on error`.

## Если отказ намеренно неважен

Для операции без результата можно явно написать `on error { pass }`:

```skadi
write("optional.log", "message") on error { pass }
```

Такой выбор скрывает отказ от последующего кода. Используйте его, только когда
результат операции действительно не влияет на дальнейшие действия. Для
объявления новой переменной это не подходит: неуспешный путь должен завершаться.
