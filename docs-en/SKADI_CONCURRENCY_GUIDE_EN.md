# Concurrency in Skadi

See [cross-task values](concurrency-payloads.en.md) for List/struct copying,
permitted types, and costs.

Status: experimental `v1.3` systems surface available in the current compiler and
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


## Next steps

- [Channels](channels.en.md) — messages, capacity, cooperating tasks, and closing.
- [Stop and timeouts](task-control.en.md) — `stop`, `stopping`, and bounded waits.
- [Interrupts](interrupts.en.md) — bridge events to ordinary tasks.
- [Platforms and limits](concurrency-platforms.en.md) — host and ESP32.

Save a complete program to a file and use `skadi quick-run file.skd`.
Fragments using `calculate` extend the first example.
