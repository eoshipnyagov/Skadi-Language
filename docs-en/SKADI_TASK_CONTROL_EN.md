# Stop and Timeouts

Read [tasks](concurrency.en.md) and [channels](channels.en.md) first.
Use [Duration](time-duration.en.md) for time budgets. These fragments use workers
and channels from your application; every live Task must eventually be waited.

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

## Bounded waits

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

## Timed task wait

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
