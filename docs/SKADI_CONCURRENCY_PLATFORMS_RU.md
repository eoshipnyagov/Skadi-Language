# Многопоточность: платформы и ограничения

Дополнение к [задачам](concurrency.md), [каналам](channels.md) и
[прерываниям](interrupts.md). Эти детали нужны при выборе target и нагрузке.

## Платформенная реализация

Текущий C backend:

- Windows: `CreateThread`, Win32 synchronization primitives и thread-local task
  context;
- Linux и другие поддерживаемые POSIX host: `pthread_create`, `pthread_join`,
  mutex/condition variable и thread-local context;
- один `Task` отображается на один native thread;
- `Channel` использует mutex и condition variables;
- `stop` публикуется потокобезопасно и будит зарегистрированное Channel
  ожидание без polling.

Это implementation detail текущего backend, а не вечное обещание языка. На
одноядерной системе задачи конкурентны, но не исполняются физически параллельно.
На многоядерном host ОС может выполнять их одновременно. Skadi пока не даёт
гарантий affinity, priority, stack size или real-time scheduling.

## ESP32 и микроконтроллеры

`esp32-idf` теперь является экспериментальным target официального CLI. Это не
перекомпиляция POSIX backend через pthread compatibility: generated C напрямую
использует FreeRTOS tasks, queues и ESP-IDF GPTimer. Обычный Skadi-код при этом
сохраняет `Task`, `Channel`, `Duration` и `on interrupt`.

Первый vertical slice поддерживает:

- `app_main`, FreeRTOS Task и bounded Channel;
- cooperative stop, обычный и timed wait;
- закрытие Channel с drain ранее отправленных значений и проверкой не реже
  одного RTOS tick;
- hardware periodic interrupt через GPTimer и GPIO edge/level interrupts;
- ISR-safe `try_send` как bridge в normal task context;
- manifest-настройки chip, allocation, Task stack/priority/core;
- статическое размещение пользовательских Task и Channel;
- `embedded prepare/build/flash/monitor` и примеры
  `examples/embedded-esp32-blink`, `examples/embedded-esp32-gpio`.

ESP-IDF build входит в CI, но hardware smoke ещё не входит в release gate.
Static policy ограничивает heap для пользовательских Task/Channel, но пока не
покрывает все ESP-IDF services и Interrupt context. Поэтому backend не обещает
hard real-time или production readiness. На одноядерном ESP32 задачи
конкурентны без физического parallel execution; на многоядерном фактический
параллелизм определяется scheduler.

Следующий platform slice должен добавить реальную плату в release gate,
emulator/HIL smoke и последовательно расширить bounded/static policy на прочие
platform resources. Bare-metal и другие MCU family остаются future work.

## Текущие ограничения

Пока отсутствуют:

- task groups и structured-concurrency sugar;
- thread pool, work stealing и async/await;
- detached tasks;
- hard kill;
- `select`, `try_receive`;
- отмена файлового и произвольного платформенного I/O;
- general-purpose scheduler beyond typed `interrupts.periodic` и ESP32 GPIO;
- release-tested ESP32 hardware matrix и bare-metal backend;
- гарантии hard real-time.

## Куда смотреть дальше

- [Справочник языка](language-reference.md)
- [Showcase-программы](showcases.md)
- `benchmarks/bench_11_task_channel_pipeline.skd`
- `benchmarks/bench_12_systems_pipeline.skd`
- `examples/concurrency/01_five_workers.skd`
- `examples/concurrency/02_restart_task.skd`
- `examples/concurrency/03_cancel_blocked_channel.skd`
- `examples/concurrency/04_timed_channel.skd`
- `examples/concurrency/05_timed_task_wait.skd`
- `examples/embedded-esp32-blink`
