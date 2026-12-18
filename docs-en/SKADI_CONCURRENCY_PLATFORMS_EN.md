# Concurrency: Platforms and Limits

A companion to [tasks](concurrency.en.md), [channels](channels.en.md), and
[interrupts](interrupts.en.md). Read it when choosing a target or planning load.

## Platform implementation

The current C backend uses:

- Windows: `CreateThread`, Win32 synchronization primitives, and thread-local task
  context;
- Linux and other supported POSIX hosts: `pthread_create`, `pthread_join`,
  mutex/condition variable, and thread-local context;
- one native thread per `Task`;
- mutexes and condition variables for `Channel`;
- thread-safe publication of `stop`.

This is a backend implementation detail, not a permanent language promise. Tasks
are concurrent but cannot physically run in parallel on a single-core system. On
a multi-core host the OS may execute them simultaneously. Skadi currently gives
no affinity, priority, stack-size, or real-time scheduling guarantees.

## ESP32 and microcontrollers

`esp32-idf` is now an experimental official CLI target. It is not the POSIX
backend rebuilt through pthread compatibility: generated C directly uses
FreeRTOS tasks and queues plus ESP-IDF GPTimer. Skadi source keeps the same
`Task`, `Channel`, `Duration`, and `on interrupt` surface.

The first vertical slice provides `app_main`, FreeRTOS Task and bounded Channel,
cooperative stop, ordinary and timed wait, drain-after-close with a close check
at least once per RTOS tick, GPTimer and GPIO interrupts, ISR-safe `try_send`,
static control storage, and CLI prepare/build/flash/monitor commands. Examples:
`examples/embedded-esp32-blink` and `examples/embedded-esp32-gpio`.

Chip, Task stack size, priority, core affinity, and static/dynamic allocation
are configurable through `[embedded]`. See [embedded settings](embedded.en.md).
SDK builds are in CI, but hardware smoke is not a release gate. Static control
storage does not cover all payload snapshots, interrupt contexts, or SDK
services. The backend makes no hard real-time or production-readiness guarantee. A single-core
ESP32 provides concurrency without physical parallel execution; a multi-core
chip is scheduled by FreeRTOS.

The next platform slice should add a real board to the release gate,
emulator/HIL smoke, and extend bounded/static policies to other platform
resources. Bare-metal and other MCU families remain future work.

## Current limitations

The following features are not available yet:

- task groups and structured-concurrency syntax;
- thread pool, work stealing, and async/await;
- detached tasks and hard kill;
- `select` and `try_receive`;
- cancellation of file or arbitrary platform I/O;
- general-purpose scheduling beyond typed periodic and ESP32 GPIO interrupts;
- host affinity, priority, and stack-size configuration;
- a release-tested ESP32 hardware matrix and bare-metal backends;
- hard real-time guarantees.

## Further reading

- [Language Reference](language-quick-reference.md)
- [Showcase Programs](showcases.md)
- `benchmarks/bench_11_task_channel_pipeline.skd`
- `benchmarks/bench_12_systems_pipeline.skd`
- `examples/concurrency/01_five_workers.skd`
- `examples/concurrency/02_restart_task.skd`
- `examples/concurrency/03_cancel_blocked_channel.skd`
- `examples/concurrency/04_timed_channel.skd`
- `examples/concurrency/05_timed_task_wait.skd`
