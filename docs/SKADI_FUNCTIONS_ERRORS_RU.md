# Функции, видимость и обработка ошибок

## Точка входа {#entrypoint}

Есть два взаимоисключающих режима программы:

- Без `main` верхнеуровневые инструкции выполняются по порядку: это скрипт.
- При наличии `main` весь исполняемый код находится внутри функций. Рядом
  разрешены объявления функций, struct, label и tag, но не переменные, даже
  constant с литеральным инициализатором. Импорты не обходят это ограничение.

```skadi
fn main() returns Int {
    new Int List values = [3, 1, 2]
    output(values)
    return 0
}
```

`main` вызывается автоматически ровно один раз. Это обычная функция без
параметров, не `danger` и не `external`; она возвращает Int (код завершения)
или ничего. Явный вызов `main()`, рекурсия через main и `run main()` запрещены.
Повторно используемый код вынесите в другую функцию. Одноимённый метод struct
не является точкой входа и остаётся обычным методом.

Смешанная программа не выполняется: компилятор просит перенести инструкцию или
инициализатор в main либо убрать main для режима скрипта. Выбор входного файла
через `build.entry` и `quick-run` не меняется. Регистрация `on interrupt` пока
допускается только на верхнем уровне, поэтому для неё используйте режим скрипта.

Для `on error` есть отдельное [руководство по обработке ошибок](error-handling.md):
запасное значение, объявление новой переменной, `return error` и checked I/O.

## Функции

```skadi
fn add(Int left, Int right) returns Int {
    return left + right
}

fn announce(Text message) returns Int {
    output(message)
    return 0
}
```

Параметры типизированы. Канонический возвращаемый тип записывается через
`returns`. Legacy-форма `fn name(...) Type` принимается только для
совместимости и переписывается formatter.

`local fn` видна только в текущем файле:

```skadi
local fn normalize_name(Text raw) returns Text {
    return raw
}
```

## Вызов и результат

Объявление функции само по себе не запускает её. Вызов передаёт аргументы
по позициям, а `returns` задаёт тип результата:

```skadi
fn add(Int left, Int right) returns Int {
    return left + right
}
new Int total = add(2, 3)
output(total) // 5
```

`return value` завершает текущую функцию, а не только ближайший if или цикл.
Для результата предусмотрите все продолжающиеся пути. Функция без `returns`
не предоставляет полезного значения; её вызывают отдельным оператором, а вызов
нельзя использовать в выражении или присваивании. В такой функции (и в `main`
без `returns`) допустим ранний выход `return` без значения: он завершает
функцию, не создавая результата. В функции с `returns` нужен `return value`;
смешивать формы нельзя.
На верхнем уровне программы `return 1` задаёт ненулевой код завершения.

Обычный параметр, `view`, `edit` и `move` имеют разные правила. Полный пример
с копией и изменением оригинала: [передача аргументов](argument-passing.md).
Ограничения `constant` и вложенных полей: [доступ к данным](data-access.md).

## Кратко об ошибках

Ошибки функции объявляются явно:

```skadi
label ErrorCode {
    Ok = 0
    InvalidInput = 1
}

danger fn parse_positive(Int value) returns Int {
    if value <= 0 {
        return error InvalidInput
    }
    return value
}
```

Первый вариант `ErrorCode` обязан называться `Ok`. `return error` допустим
только внутри `danger fn`. `Ok = 0` — успех, поэтому `return error Ok` (и
любой вариант со значением `0`) запрещён: для успеха используйте `return value`.

Вызывающая сторона задаёт recovery block:

```skadi
new Int source = 10
new Int parsed = 0
parsed = parse_positive(source) on error {
    output("invalid input")
}
```

Для danger-функции без полезного результата:

```skadi
save_state() on error {
    output("save failed")
}
```

`on error` применяется к danger-вызовам и явно checked operations, включая
`read`, `write`, `input`, `args`, `fs.list`, `split`, checked conversions и File methods.
`write` не возвращает значение и используется как checked statement. Обычный
non-danger вызов не принимает этот обработчик. Это не универсальный
try/catch: неверный индекс List/Text завершает выполнение с диагностикой
`SC-RT-351`/`SC-RT-355`, а не возвращает значение по умолчанию.

## Практический принцип

Используйте `danger fn`, когда caller действительно обязан выбрать recovery
path. Не превращайте `ErrorCode` в скрытый exception mechanism: control flow
должен оставаться видимым в месте вызова.
