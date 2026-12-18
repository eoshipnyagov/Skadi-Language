# Остановка и таймауты в Skadi

<div class="skadi-hero">
  <div class="skadi-hero__types">
    <code>stop</code><code>timed_out</code>
  </div>
  <p class="skadi-hero__lead">Кооперативная остановка задач и ограниченное ожидание с <code>Duration</code>.</p>
</div>

<div class="skadi-meta">
  <span class="skadi-meta__status">Experimental · v1.2</span>
  <span class="skadi-meta__field"><b>Появилось</b> v1.2</span>
  <span class="skadi-meta__field"><b>Обновлено</b> <!--@updated--></span>
  <span class="skadi-meta__field"><b>Коммит</b> <!--@commit--></span>
</div>

## Сводка {#summary}

<table class="skadi-summary">
  <thead>
    <tr><th>Возможность</th><th>Кратко</th><th>Статус</th></tr>
  </thead>
  <tbody>
    <tr><td><code>stop</code> / <code>stopping</code></td><td>кооперативный запрос остановки</td><td><span class="skadi-pill">Experimental</span></td></tr>
    <tr><td><code>send_for</code> / <code>receive_for</code></td><td>канал с таймаутом, <code>on error</code></td><td><span class="skadi-pill">Experimental</span></td></tr>
    <tr><td><code>wait task for Duration</code></td><td>ограниченное ожидание задачи</td><td><span class="skadi-pill">Experimental</span></td></tr>
  </tbody>
</table>

## Зачем остановка {#why}

Остановка — кооперативная, а не принудительное убийство потока: задача сама доходит
до проверки `stopping`. После `stop` всё равно обязателен `wait`.

<div class="skadi-rationale">
  <div class="skadi-rationale__label">Причины ключевых решений</div>
  <ul>
    <li><strong><code>stop</code> не принудительный.</strong> Заблокированная в канале задача будится, и операция переходит в <code>on error</code>.</li>
    <li><strong>Порядок причин прост.</strong> <code>stopping</code> → <code>timed_out</code> → закрытый канал.</li>
  </ul>
</div>

## Кооперативная остановка {#stop}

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

`stopping` разрешён только внутри функции, запущенной через `run`. Повторный `stop`
одного handle — semantic error. Cancellation не закрывает Channel и не очищает буфер.

## Ограниченное ожидание {#timeout}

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

Если операция возможна сразу, она выполняется даже при `0ms`. Timeout не закрывает
канал и не меняет очередь.

## Timed wait задачи {#wait-for}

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

Lifecycle path-sensitive: при timeout handle остаётся живым, и handler обязан
завершить путь через `wait` либо `stop` + `wait`. `0ms` — немедленная проверка.
