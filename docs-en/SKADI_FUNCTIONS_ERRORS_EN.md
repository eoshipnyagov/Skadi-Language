# Functions, Visibility, and Errors

## Entrypoint {#entrypoint}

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

See [error handling: on error](error-handling.en.md) for fallback values,
new declarations, `return error`, and checked I/O.

## Functions

```skadi
fn add(Int left, Int right) returns Int {
    return left + right
}
```

Parameters are typed and `returns Type` is canonical. `local fn` stays inside
the current file.

## Calls and results

A declaration does not execute the function. A call supplies positional arguments;
`returns` specifies the result type:

```skadi
fn add(Int left, Int right) returns Int {
    return left + right
}
new Int total = add(2, 3)
output(total) // 5
```

`return value` exits the current function, not just the nearest if or loop.
Account for every continuing result path. A function without `returns` provides
no useful value: call it as a statement, not inside an expression or assignment.
Such a function (and `main` without `returns`) may use an early `return` without
a value: it exits without producing a result. A function with `returns` needs
`return value`; the two forms do not mix. At program top level, `return 1` sets
a nonzero exit status.

Ordinary parameters, `view`, `edit`, and `move` follow different rules. See
[argument passing](argument-passing.en.md) for copies and updates to the original,
and [data access](data-access.en.md) for `constant` and nested fields.

## Errors at a glance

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
and a danger call requires visible `on error` recovery. `Ok = 0` is success, so
`return error Ok` and any variant with value `0` are rejected; use `return value`
for success.

On error applies to danger calls and explicitly checked operations, including
read, write, input, args, fs.list, split, checked conversions and File methods.
Write returns no value and is used as a checked statement. Ordinary non-danger
calls do not accept this handler. It is not universal
try/catch: invalid List/Text indexes terminate with SC-RT-351/SC-RT-355,
not a default value.
