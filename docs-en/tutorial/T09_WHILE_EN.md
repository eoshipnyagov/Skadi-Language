# T09. Repetition with while

**Review draft.**
[Previous: T08](T08_CONDITIONS_EN.md) · [Next: T10](T10_LISTS_EN.md)

**Task:** print numbers from one to a configured limit.
[Running on Windows, macOS, and Ubuntu](RUNNING_EN.md).

<details markdown="1">
<summary>Concepts and Tags</summary>

**Introduced:** loop, counter, termination condition; `while`.
**Deepened:** conditions, blocks, updating a variable.
**Tags:** `#loops #termination`.

</details>

## Repeat While the Condition Holds

Save as `t09-while.skd`:

```skadi
new Int number = 1

new Int limit = 3

while number <= limit {
    output(number)
    number = number + 1
}
```

Run `skadi quick-run t09-while.skd`:

```text
1
2
3
```

`while` checks before every repetition. When `true`, it executes
the body and checks again. When `false`, it stops.

| Before checking | `number <= 3` | Action |
|---|---|---|
| `number = 1` | `true` | Print 1, assign 2 |
| `number = 2` | `true` | Print 2, assign 3 |
| `number = 3` | `true` | Print 3, assign 4 |
| `number = 4` | `false` | Finish |

`number = number + 1` calculates the right side first,
then replaces the previous variable value with the result.

## Counterexample: An Unchanging Condition

Removing `number = number + 1` leaves the value at 1.
The condition stays true, so printing repeats forever.
Before running a loop, identify what lets it terminate.

<details markdown="1">
<summary>Stopping a Stuck Program</summary>

Press Ctrl+C in PowerShell, macOS Terminal, or Ubuntu's terminal.
Restore the counter update and run again.
You need not run an infinite print loop to understand the counterexample.

</details>

## Try It Yourself

1. Set the limit to 5.
2. Set it to 0 and explain the lack of output.
3. Use `number < limit` and predict the final printed value.

Continue when you can name the initial value, repetition condition,
and update that leads to termination.
[Complete example](../../examples/tutorial/t09-while.skd).
