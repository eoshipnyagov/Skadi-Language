# Channels and Message Passing

Read [Task and mandatory wait](concurrency.en.md) first. This page explains
communication through messages. The Reading and five-worker examples are
complete programs.

## Channels

`Channel(T)` transfers value-safe messages between tasks:

```skadi
struct Reading {
    Int sensor_id
    Float value
}

Channel(Reading) readings = channel(8)
new Reading reading = {sensor_id = 1, value = 2.0}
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

### Consumer completion

A channel does not close automatically. A consumer must know the message count or
receive an explicit protocol value that means completion. Waiting for a message
that no task will send causes a deadlock.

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

## Closing a channel

Only the owning binding may close a channel. New messages are rejected afterward;
queued messages can still be received until the queue is drained:

```skadi
Channel(Int) values = channel(4)
values.send(7)
values.close()
new Int value = 0
value = values.receive() on error {
    output("channel drained")
}
```

`send ... on error` reports a closed channel. `try_send` does not block and returns
`Bool`; `false` means the channel is closed, full, or its synchronization is busy.
## Values crossing a task boundary

Arguments to `run`, `Task(T)` results, and `Channel(T)` payloads are checked
recursively.

Allowed values include numeric scalars, `Bool`, `Char`, non-region-owned `Text`
and `Path`, and value-like structs whose fields are also safe. `Channel(T)` is a
special shared capability accepted as a task argument.
The Unicode CLI also accepts supported Lists and structs containing them through
independent heap backing copies; see [payload contract](SKADI_CONCURRENCY_PAYLOADS_EN.md).

Forbidden values include `Memory`, `Task`, nested channels as messages, mutable
List backing shared mutably (the legacy reference ABI still forbids List boundaries),
region-owned values from `place in`, and structs recursively containing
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
skadi check
skadi build
skadi run
```

Frontend failures use `SC-SEM-*`, runtime failures use `SC-RT-*`, and the CLI
classifies C compiler failures separately as toolchain failures.

If the runtime cannot create a native thread or synchronization object, the MVP
emits a coded runtime diagnostic and terminates the process. Recoverable
`run ... on error` is not available yet.


## Transfer costs

`run` creates a native thread; repeatedly starting short tasks does not create a
worker pool. For ongoing message processing, consider starting a worker once
and feeding it through a Channel.

Scalar messages do not allocate per message. Text and supported List payloads
use independent snapshots, so payload size matters. Heap receive can adopt
prepared storage; receiving into another Memory region requires a lifetime-safe
copy.

`try_send` with an existing managed value can reject a full, closed, or busy
channel before allocating its snapshot. The argument expression is still
evaluated: `try_send(concat(...))` does not promise allocation-free rejection.
Blocking/timed sends prepare a snapshot before publication, even if they later
time out or encounter closure. `0ns` skips waiting for space/messages; it does
not make the operation lock-free.

Both `receive` and `receive_for` support a checked declaration:

```skadi
Channel(Int) messages = channel(1)
messages.send(42)
new Int value = messages.receive_for(0ns) on error failure {
    output(failure)
    return 1
}
output(value)
messages.close()
```

A checked declaration requires an explicit type. Its handler must terminate
with `return` or `return error`: the new binding does not exist on failure and
is unavailable inside the handler. A `receive_for` handler can use `timed_out`.
Use a separate declaration and checked assignment when recovery should continue
with the previous value.

See [stop and timeouts](task-control.en.md) for bounded waits.
