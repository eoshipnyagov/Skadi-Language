# Задачи в Skadi

<div class="skadi-hero">
  <div class="skadi-hero__types">
    <code>Task</code><code>run</code><code>wait</code>
  </div>
  <p class="skadi-hero__lead">Модель задач и обмена сообщениями. На host каждая задача — отдельный native thread.</p>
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
    <tr><td><code>run</code></td><td>запустить задачу</td><td><span class="skadi-pill">Experimental</span></td></tr>
    <tr><td><code>wait</code></td><td>дождаться завершения, забрать результат</td><td><span class="skadi-pill">Experimental</span></td></tr>
    <tr><td><code>Task</code> / <code>Task(T)</code></td><td>задача без результата / с результатом</td><td><span class="skadi-pill">Experimental</span></td></tr>
    <tr><td>Lifecycle</td><td>каждый handle — ровно один <code>wait</code> на всех путях</td><td><span class="skadi-pill">Experimental</span></td></tr>
  </tbody>
</table>

## Зачем задачи {#why}

Пользователь работает с `Task` и `Channel(T)`, а не с дескрипторами потоков. Каждая
запущенная задача на host выполняется в отдельном native thread.

<div class="skadi-rationale">
  <div class="skadi-rationale__label">Причины ключевых решений</div>
  <ul>
    <li><strong>Линейный owning handle.</strong> Результат <code>run</code> нельзя игнорировать — иначе невозможен join и cleanup.</li>
    <li><strong>Fire-and-forget нет.</strong> Выход из scope с активным handle — semantic error <code>SC-SEM-070</code>.</li>
  </ul>
</div>

## Быстрый пример {#quick}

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

## Task и Task(T) {#task}

```skadi
fn save_report(Text report) {
    write("report.txt", report) on error { output("report write failed") }
}

Task save_task = run save_report("ready")
wait save_task
```

```skadi
fn load_status() returns Text {
    return "ready"
}

Task(Text) status_task = run load_status()
new Text status = wait status_task
```

Тип результата функции и параметр `Task(T)` должны совпадать. `danger fn` пока
нельзя использовать как task entry.

## Жизненный цикл handle {#lifecycle}

- результат каждого `run` нужно сохранить;
- каждый handle нужно `wait` ровно один раз на всех путях;
- handle нельзя копировать, переприсваивать, класть в `List`/`struct` или возвращать;
- выход из scope с активным handle — `SC-SEM-070`.

```skadi
Task worker_task = run worker()
wait worker_task
```

## Повторный запуск {#reuse}

Завершённый handle нельзя запустить повторно — создаётся новый handle:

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

Полный lifecycle `run -> wait` внутри одной итерации поддерживается.
