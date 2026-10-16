# Control Flow

```skadi
if temperature > 30 {
    output("hot")
} else {
    output("normal")
}

when status {
    is 0 {
        output("ok")
    }
    else {
        output("unknown")
    }
}
```

Canonical collection iteration:

```skadi
iterate values as value {
    output(value)
}
```

`for value in values`, `while condition`, and `loop` also work. Use `break`,
`continue`, and `pass` where appropriate.

C-style `for (init; condition; update)` is compatibility syntax and is rejected
by semantic analysis.

## Numeric ranges without a List

```skadi
iterate range(5) as i {
    output(i) // 0, 1, 2, 3, 4
}
iterate range(2, 5) as i {
    output(i) // 2, 3, 4
}
iterate range(10, 0, -2) as i {
    output(i) // 10, 8, 6, 4, 2
}
```

Range(stop) starts at 0 with step 1. Range(start, stop) uses step 1;
range(start, stop, step) supplies it explicitly. Start is included, stop excluded.
Wrong-direction/equal-bound ranges are empty; range(-3) is empty as well.

Range is a direct iterate/for-in loop source, not a first-class value or List.
Its stack cursor uses O(1) storage without allocating all elements. To collect
values, explicitly push them into a List inside the loop.

Arguments evaluate once in source order before the loop variable exists.
Rebinding a bound or the per-iteration variable does not change progression.
The loop variable is local; break, continue and return preserve ordinary cleanup.

Arguments must be Int or the same signed fixed-width type (i8/i16/i32/i64).
Fitting integer literals adopt that type; the loop variable keeps it. All-literal
ranges use the configured platform Int. Float, Bool, unsigned values and implicit
width mixing are rejected; convert a suitable unsigned count with checked as_i64.

A literal zero step is a semantic error. A computed zero step stops with
SC-RT-350 even for empty ranges; on error does not catch this programming error.
The terminal step never overflows: a value beyond the stop boundary is not
computed, including at signed i64 limits.
