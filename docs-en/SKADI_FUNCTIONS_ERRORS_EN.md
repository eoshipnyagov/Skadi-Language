# Functions, Visibility, and Errors

## Entrypoint

Programs have two mutually exclusive modes:

- Without `main`, top-level statements execute in source order: script mode.
- With `main`, executable code belongs inside functions. Function, struct,
  label, and tag declarations may accompany main; top-level variables may not,
  even constant variables with literal initializers. Imports cannot bypass this rule.

```skadi
fn main() returns Int {
    new Int List values = [3, 1, 2]
    output(values)
    return 0
}
```

`main` runs automatically exactly once. It takes no parameters, is neither
`danger` nor `external`, and returns Int (the exit status) or no value.
Explicit calls, recursion through main, and `run main()` are rejected. Put
reusable logic in another function. A struct method named main remains an
ordinary method, not an entrypoint.

Mixed programs are rejected with guidance to move the statement or initializer
into main, or remove main for script mode. `build.entry` and `quick-run` still
select the input file. `on interrupt` registration currently requires top-level
placement, so use script mode for that workflow.

## Functions

```skadi
fn add(Int left, Int right) returns Int {
    return left + right
}
```

Parameters are typed and `returns Type` is canonical. `local fn` stays inside
the current file.

```skadi
label ErrorCode {
    Ok = 0
    InvalidInput = 1
}

danger fn require_positive(Int value) returns Int {
    if value <= 0 {
        return error InvalidInput
    }
    return value
}

new Int checked = 0
checked = require_positive(10) on error {
    output("invalid input")
}
```

`ErrorCode` must start with `Ok`. `return error` is valid only in `danger fn`,
and a danger call requires visible `on error` recovery.

On error applies to danger calls and explicitly checked operations, including
read, write, input, args, fs.list, split, checked conversions and File methods.
Write returns no value and is used as a checked statement. Ordinary non-danger
calls do not accept this handler. It is not universal
try/catch: invalid List/Text indexes terminate with SC-RT-351/SC-RT-355,
not a default value.
