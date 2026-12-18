# Многопоточность: платформы в Skadi

<div class="skadi-hero">
  <div class="skadi-hero__types">
    <code>Task</code><code>Channel</code>
  </div>
  <p class="skadi-hero__lead">Реализация на Windows/POSIX и experimental target ESP32. Один Task — один native thread.</p>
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
    <tr><td>Windows</td><td><code>CreateThread</code> + Win32 primitives</td><td><span class="skadi-pill">Experimental</span></td></tr>
    <tr><td>POSIX</td><td><code>pthread_create</code>/<code>pthread_join</code> + mutex/cond</td><td><span class="skadi-pill">Experimental</span></td></tr>
    <tr><td>ESP32</td><td>FreeRTOS tasks/queues + GPTimer</td><td><span class="skadi-pill">Experimental</span></td></tr>
    <tr><td><code>stop</code></td><td>потокобезопасно, будит Channel ожидание без polling</td><td><span class="skadi-pill">Experimental</span></td></tr>
  </tbody>
</table>

## Зачем эта страница {#why}

Детали реализации и ограничения нужны при выборе target и нагрузке. Это
implementation detail текущего backend, а не вечное обещание языка.

<div class="skadi-rationale">
  <div class="skadi-rationale__label">Причины ключевых решений</div>
  <ul>
    <li><strong>Один Task = один thread.</strong> Thread pool и work-stealing пока отсутствуют — тысячи коротких задач не рекомендуются.</li>
    <li><strong>Нет гарантий affinity/priority/scheduling.</strong> На многоядерном host ОС может выполнять задачи одновременно.</li>
  </ul>
</div>

## Платформенная реализация {#impl}

- Windows: `CreateThread`, Win32 synchronization primitives, thread-local task context;
- POSIX host: `pthread_create`, `pthread_join`, mutex/condition variable;
- `Channel` использует mutex и condition variables;
- `stop` публикуется потокобезопасно и будит ожидание без polling.

## ESP32 и микроконтроллеры {#esp32}

`esp32-idf` — experimental target официального CLI: generated C использует FreeRTOS
tasks/queues и ESP-IDF GPTimer напрямую, а не pthread compatibility. Skadi-код
сохраняет `Task`, `Channel`, `Duration` и `on interrupt`.

Первый slice поддерживает `app_main`, bounded Channel, cooperative stop, timed wait,
GPTimer/GPIO interrupts, ISR-safe `try_send` и manifest-настройки. Hardware smoke
ещё не входит в release gate — backend не обещает hard real-time или production
readiness.

<details class="skadi-spoiler" markdown="1">
<summary>Текущие ограничения</summary>

Пока нет task groups, thread pool/work-stealing, async/await, detached tasks,
`select`/`try_receive`, отмены файлового I/O и гарантий hard real-time. Примеры:
`examples/concurrency/01_five_workers.skd` … `05_timed_task_wait.skd`,
`benchmarks/bench_11_task_channel_pipeline.skd`.
</details>
