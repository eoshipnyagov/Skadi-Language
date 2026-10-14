# Functions, Visibility, and Errors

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
