# Многопоточность в Skadi

Правила копирования List/struct, разрешённые типы и стоимость:
[передача данных между задачами](concurrency-payloads.md).

Статус: experimental systems surface `v1.2`, доступный в текущем компиляторе и
C backend.

Текущий Unicode CLI также принимает List/struct-with-List payloads с независимым
heap backing. [Передача значений, snapshots и стоимость](SKADI_CONCURRENCY_PAYLOADS_RU.md)
уточняет actual rollout scope; shared mutable aliases не появляются.

Skadi использует модель задач и обмена сообщениями. Пользователь работает с
`Task` и `Channel(T)`, а не с платформенными дескрипторами потоков. На Windows и
POSIX host каждая запущенная задача сейчас выполняется в отдельном native thread.

## Быстрый пример

```skadi
fn calculate(Int value) returns Int {
    return value * value
}

Task(Int) first_task = run calculate(3)
Task(Int) second_task = run calculate(4)
new Int first = wait first_task
new Int second = wait second_task
output(first + second)
```

Обе задачи запускаются до первого `wait`, поэтому могут выполняться параллельно.
`wait` дожидается завершения, забирает результат и освобождает runtime-ресурсы
задачи.

## `Task` и `Task(T)`

Задача без результата имеет тип `Task`:

```skadi
fn save_report(Text report) {
    write("report.txt", report) on error { output("report write failed") }
}

Task save_task = run save_report("ready")
wait save_task
```

Задача с результатом имеет тип `Task(T)`:

```skadi
fn load_status() returns Text {
    return "ready"
}

Task(Text) status_task = run load_status()
new Text status = wait status_task
```

Тип результата функции и параметр `Task(T)` должны совпадать. Для `Task(T)`
результат нужно получить выражением `wait`; обычный `wait task` используется для
задачи без результата.

`danger fn` пока нельзя использовать как task entry: перенос `ErrorCode` через
task boundary ещё не имеет отдельного контракта.

## Жизненный цикл handle

`Task` является линейным owning handle:

- результат каждого `run` нужно сохранить;
- каждый handle нужно `wait` ровно один раз на всех путях выполнения;
- перед `wait` разрешён не более чем один `stop`;
- handle нельзя копировать, переприсваивать, помещать в `List`/`struct` или
  возвращать из функции;
- выход из scope с активным handle является semantic error `SC-SEM-070`;
- fire-and-forget и detached tasks не поддерживаются.

Корректный шаблон:

```skadi
Task worker_task = run worker()
wait worker_task
```

Некорректный шаблон:

```skadi
run worker()
```

Компилятор отклоняет проигнорированный handle, потому что иначе невозможно
гарантировать join и cleanup.

## Повторный и периодический запуск

Завершённый handle нельзя запустить повторно. Для нового запуска той же функции
создаётся новый handle:

```skadi
new Int index = 0
new Int total = 0
while index < 5 {
    Task(Int) iteration_task = run calculate(index)
    new Int result = wait iteration_task
    total = total + result
    index++
}
```

Полный lifecycle `run -> wait` внутри одной итерации поддерживается. Нельзя
создать handle вне цикла, а `wait` или `stop` выполнять в зависимости от
количества итераций: compiler не сможет доказать единственный cleanup.

Этот шаблон повторяет работу, но сам по себе не задаёт временной период. Для
обычной задержки доступен `sleep(Duration)`, например `sleep(250ms)`. Для
периодического event-source на host доступен `interrupts.periodic`; полноценный
общий scheduler и hard real-time guarantees пока не обещаются.


## Следующий шаг

- [Каналы](channels.md) — сообщения, буфер, совместная работа задач и закрытие.
- [Остановка и таймауты](task-control.md) — `stop`, `stopping`, ограниченное ожидание.
- [Прерывания](interrupts.md) — перенос события в обычную задачу.
- [Платформы и ограничения](concurrency-platforms.md) — host и ESP32.

Примеры этой страницы запускаются через `skadi quick-run file.skd` после сохранения
полной программы в файл. Фрагменты с `calculate` дополняют первый пример.
