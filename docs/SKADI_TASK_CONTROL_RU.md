# Остановка и таймауты

После [задач](concurrency.md) и [каналов](channels.md) прочитайте эту страницу
для ограниченного ожидания и корректного завершения. Время задаётся
[Duration](time-duration.md). Фрагменты используют worker и channels вашего
приложения; каждый живой Task должен завершаться через wait.

## Кооперативная остановка

`stop` публикует запрос на остановку, а `stopping` читает его внутри task entry:

```skadi
fn worker() {
    while not stopping {
        do_work()
    }
    cleanup()
}

Task worker_task = run worker()
stop worker_task
wait worker_task
```

`stop` не является принудительным убийством потока. Вычислительная задача должна
сама снова дойти до проверки `stopping`. Если task заблокирована в Channel
`send/receive`, runtime будит ожидание и переводит операцию в `on error`. После
`stop` всё равно обязателен `wait`.

```skadi
fn consume(Channel(Int) jobs) returns Int {
    new Int job = 0
    job = jobs.receive() on error {
        if stopping {
            return 0
        }
        return 1
    }

    return job
}
```

Cancellation не закрывает Channel и не очищает его буфер. Отменённый `send` не
добавляет значение, отменённый `receive` не забирает значение. Если операция
успела изменить очередь до `stop`, результат считается успешным и не
откатывается. Файловый I/O пока не является cancellation point.

`stopping` разрешён только внутри функции, которую текущая программа запускает
через `run`. Повторный `stop` одного handle является semantic error.

## Ограниченное ожидание

`send_for` и `receive_for` принимают `Duration` и требуют `on error`:

```skadi
new Int value = 0
value = jobs.receive_for(250ms) on error {
    if stopping {
        return
    }
    if timed_out {
        output("deadline reached")
        return
    }
    output("channel closed")
    return
}
```

Порядок причин намеренно прост:

- `stopping` означает cooperative cancellation текущей task;
- `timed_out` означает истечение переданного `Duration`;
- оставшийся путь означает закрытый Channel.

Если операция возможна сразу, она выполняется даже при `0ms`. Неположительный
timeout не ждёт изменения состояния. Timeout не закрывает канал, не добавляет и
не извлекает сообщения. Ложные пробуждения не продлевают deadline.

## Timed wait задачи

`wait task for Duration on error { ... }` ограничивает ожидание завершения:

```skadi
Task(Int) worker_task = run calculate()
new Int result = 0
result = wait worker_task for 250ms on error {
    if timed_out {
        output("task exceeded its budget")
    }
    stop worker_task
    result = wait worker_task
}
```

Здесь lifecycle намеренно path-sensitive:

- при успехе timed wait выполняет join, получает результат и поглощает handle;
- при timeout управление входит в `on error`, а handle остаётся живым;
- timeout-handler обязан завершить живой путь через `wait` либо `stop` + `wait`;
- после handler нельзя безусловно использовать handle: на success-пути он уже
  поглощён;
- `0ms` выполняет немедленную проверку: уже завершённая task считается успехом,
  иначе возникает timeout.

`timed_out` внутри такого handler всегда означает именно истечение deadline.
Runtime не убивает task и не теряет её результат. Windows использует bounded
thread wait, POSIX — condition variable завершения и обычный `pthread_join`
после успеха.
