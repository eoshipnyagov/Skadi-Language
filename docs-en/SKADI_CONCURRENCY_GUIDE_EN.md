# Concurrency in Skadi

Status: experimental `v1.2` systems surface available in the current compiler and
C backend.

Skadi uses tasks and message passing. Programs work with `Task` and `Channel(T)`,
not platform thread handles. On Windows and POSIX hosts, every running task is
currently mapped to a separate native thread.

## Quick example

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

Both tasks start before the first `wait`, so they may execute in parallel. `wait`
joins the task, takes its result, and releases its runtime resources.

## `Task` and `Task(T)`

A task without a result has type `Task`:

```skadi
fn save_report(Text report) {
    write("report.txt", report) on error { output("report write failed") }
}

Task save_task = run save_report("ready")
wait save_task
```

A result-bearing task has type `Task(T)`:

```skadi
fn load_status() returns Text {
    return "ready"
}

Task(Text) status_task = run load_status()
new Text status = wait status_task
```

The function result and the `Task(T)` parameter must match. A `Task(T)` result is
received with a `wait` expression; plain `wait task` is used for a task without a
result.

A `danger fn` cannot be a task entry yet because transferring `ErrorCode` across
the task boundary has no dedicated contract.

## Running several tasks in parallel

There is no special `run 5` construct. Create five independent handles, start the
whole group, and only then wait for it:

```skadi
fn square_and_send(Int value, Channel(Int) results) {
    results.send(value * value)
}

Channel(Int) results = channel(2)
Task first_task = run square_and_send(1, results)
Task second_task = run square_and_send(2, results)
Task third_task = run square_and_send(3, results)
Task fourth_task = run square_and_send(4, results)
Task fifth_task = run square_and_send(5, results)

new Int total = 0
new Int received = 0
while received < 5 {
    new Int value = results.receive()
    total = total + value
    received++
}

wait first_task
wait second_task
wait third_task
wait fourth_task
wait fifth_task
output(total)
```

The desktop runtime imposes no artificial task-count limit, but each task consumes
an OS thread and stack. The practical limit depends on the operating system,
memory, and C toolchain. There is no thread pool or work-stealing scheduler yet,
so thousands of short tasks are not a recommended workload.

The start, completion, and ordinary `output` order across tasks is unspecified.
Programs should make their message protocol and final post-`wait` result
deterministic rather than depend on thread scheduling order.

Calling `run` and immediately `wait` before the next `run` makes the work
sequential.

## Channels

`Channel(T)` transfers value-safe messages between tasks:

```skadi
struct Reading {
    Int sensor_id
    Float value
}

Channel(Reading) readings = channel(8)
readings.send(reading)
new Reading next_reading = readings.receive()
```

`channel(N)` creates a bounded FIFO with explicit capacity:

- `N` must be greater than zero;
- `send` blocks while the buffer is full;
- `receive` blocks while the buffer is empty;
- messages from one channel are delivered in FIFO order;
- multiple producers and consumers may safely share one channel.

With multiple producers, FIFO reflects the actual order of successful `send`
operations, not source-code `run` order. Fairness between waiting threads is not
currently guaranteed.

The positive-capacity contract is checked at runtime. A violation terminates with
diagnostic `SC-RT-312`.

### Backpressure

A small buffer deliberately slows a producer when its consumer cannot keep up:

```skadi
Channel(Int) values = channel(1)
```

This is built-in backpressure. `try_send` avoids waiting for free capacity,
`close` ends the message stream, and timed operations bound the wait. There is
no `try_receive` or `select` yet.

### Bounded waits

`send_for` and `receive_for` accept a `Duration` and require `on error`:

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

The error reasons have an intentional order:

- `stopping` means cooperative cancellation of the current task;
- `timed_out` means that the supplied `Duration` expired;
- the remaining path means that the channel is closed.

If the operation can complete immediately, it succeeds even with `0ms`.
A non-positive timeout does not wait for a state change. A timeout neither
closes the channel nor adds or removes a message. Spurious wakeups do not extend
the original deadline.

### Consumer completion

A channel does not close automatically. A consumer must know the message count or
receive an explicit protocol value that means completion. Waiting for a message
that no task will send causes a deadlock.

## Handle lifecycle

`Task` is a linear owning handle:

- every `run` result must be stored;
- every handle must be waited exactly once on every control-flow path;
- at most one `stop` is allowed before `wait`;
- a handle cannot be copied, reassigned, stored in a `List`/`struct`, or returned;
- leaving a scope with a live handle is semantic error `SC-SEM-070`;
- fire-and-forget and detached tasks are unsupported.

The compiler rejects an ignored `run worker()` because it could not guarantee
join and cleanup.

### Timed task wait

`wait task for Duration on error { ... }` bounds completion waiting:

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

The lifecycle is intentionally path-sensitive:

- success joins the task, retrieves its result, and consumes the handle;
- timeout enters `on error` with the handle still live;
- the timeout handler must finish that live path with `wait` or `stop` plus
  `wait`;
- code after the handler cannot use the handle unconditionally because the
  success path has already consumed it;
- `0ms` performs an immediate check: an already completed task succeeds,
  otherwise the operation times out.

`timed_out` in this handler means deadline expiry. The runtime neither kills the
task nor loses its result. Windows uses a bounded thread wait; POSIX uses a task
completion condition variable followed by ordinary `pthread_join` on success.

## Cooperative stop

`stop` publishes a stop request and `stopping` reads it inside the task entry:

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

`stop` does not forcibly kill a thread. A compute-bound task must reach another
`stopping` check and exit by itself. If a task is blocked in Channel
`send/receive`, the runtime wakes that wait and transfers control to `on error`.
`wait` remains mandatory after `stop`.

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

Cancellation does not close the channel or clear its buffer. A cancelled send
does not add a value, and a cancelled receive does not remove one. If the
operation changed the queue atomically before `stop`, it remains successful and
is not rolled back. File I/O is not a cancellation point yet.

`stopping` is accepted only inside a function that the current program launches
with `run`. Repeating `stop` on one handle is a semantic error.

## Restarting and periodic work

A completed handle cannot be restarted. Start the same function again with a new
handle:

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

A complete `run -> wait` lifecycle inside one iteration is supported. A handle
cannot be created outside a loop while its `wait` or `stop` depends on the number
of iterations, because the compiler could not prove unique cleanup.

This repeats work but does not define a time interval by itself. Ordinary delay
uses `sleep(Duration)`, for example `sleep(250ms)`. The host runtime also has a
typed periodic event source through `interrupts.periodic`; a general scheduler
and hard real-time guarantees are not promised yet.

## Values crossing a task boundary

Arguments to `run`, `Task(T)` results, and `Channel(T)` payloads are checked
recursively.

Allowed values include numeric scalars, `Bool`, `Char`, non-region-owned `Text`
and `Path`, and value-like structs whose fields are also safe. `Channel(T)` is a
special shared capability accepted as a task argument.

Forbidden values include `Memory`, `Task`, nested channels as messages, mutable
`List`, region-owned values from `place in`, and structs recursively containing
such capabilities or payloads.

Shared mutable memory is not the default model. A channel owns a shared queue,
while each transferred message is copied as a value-safe representation.

An owning `Channel(T) name = channel(N)` declaration must be outside loops and
`place in`. A borrowed Channel parameter may be used inside workers and loops.
The channel owner must outlive every task that receives it, and all such tasks
must be waited before the owner scope ends.

## Errors and deadlocks

The compiler prevents lost handles and unsafe data transfer, but it cannot prove
the absence of protocol deadlocks. Review these cases:

- a consumer expects more messages than producers send;
- a producer blocks on a full channel while the caller waits for that producer
  before receiving;
- two tasks wait for messages from each other;
- blocking `send/receive` in a stoppable task has no `on error`, so an actual
  cancellation terminates with `SC-RT-315`;
- a channel owner ends before a task using it.

Use the normal project workflow for diagnostics:

```text
skadi-cli check
skadi-cli build
skadi-cli run
```

Frontend failures use `SC-SEM-*`, runtime failures use `SC-RT-*`, and the CLI
classifies C compiler failures separately as toolchain failures.

If the runtime cannot create a native thread or synchronization object, the MVP
emits a coded runtime diagnostic and terminates the process. Recoverable
`run ... on error` is not available yet.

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
at least once per RTOS tick, hardware periodic interrupts, ISR-safe `try_send`,
and CLI prepare/build/flash/monitor commands. The checked example is
`examples/embedded-esp32-blink`.

Task contexts and queues still use dynamic ESP-IDF allocation. Stack size,
priority, core affinity, and static allocation are not configurable through the
manifest, and hardware smoke is not in CI. The backend therefore makes no hard
real-time, bounded-allocation, or production-readiness guarantee. A single-core
ESP32 provides concurrency without physical parallel execution; a multi-core
chip is scheduled by FreeRTOS.

The next platform slice should add a real board to the release gate,
emulator/HIL smoke, manifest stack/priority/core policy, and static or
region-backed storage. Bare-metal and other MCU families remain future work.

## Current limitations

The following features are not available yet:

- task groups and structured-concurrency syntax;
- thread pool, work stealing, and async/await;
- detached tasks and hard kill;
- `select` and `try_receive`;
- cancellation of file or arbitrary platform I/O;
- general-purpose scheduling beyond typed host `interrupts.periodic`;
- affinity, priority, and stack-size configuration;
- a release-tested ESP32 hardware matrix and bare-metal backends;
- hard real-time guarantees.

## Further reading

- [Language Reference](language-reference.md)
- [Showcase Programs](showcases.md)
- `benchmarks/bench_11_task_channel_pipeline.skd`
- `benchmarks/bench_12_systems_pipeline.skd`
- `examples/concurrency/01_five_workers.skd`
- `examples/concurrency/02_restart_task.skd`
- `examples/concurrency/03_cancel_blocked_channel.skd`
- `examples/concurrency/04_timed_channel.skd`
- `examples/concurrency/05_timed_task_wait.skd`
