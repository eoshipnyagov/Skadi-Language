# Error Handling: on error

`on error { ... }` defines what to do if a particular operation fails.
Success skips the handler and continues execution. Failure runs the handler.

Read [functions](functions-errors.en.md) first. This page describes the new build
from current sources; the published release may have different rules.

## Inspect a Failure

Add a name immediately after `on error` to inspect the failure:

```skadi
new Text content = "previous"
content = read("notes.txt") on error failure {
    if failure.reason == ErrorReason.NotFound {
        output("File not found")
    } else {
        output("Cannot read the file: ", failure)
    }
}
```

`failure` has type `ErrorInfo`. The binding and its fields are immutable and
the name is visible only inside its handler. The name is chosen by the author;
`failure` is not reserved, but it cannot shadow an existing visible name.
The unnamed `on error { ... }` form is unchanged.
Use a different name for a nested handler; it cannot overwrite the outer snapshot.

`failure.reason` has the standard nominal type `ErrorReason`. Compare it with
if/when rather than parsing the text produced by `output(failure)`.
`ErrorInfo` has no `.code` field and cannot be compared with `==`; `matches`
accepts only `ErrorCode`. `ErrorReason` is a closed standard type: it cannot be
redeclared as a user `tag` or compared with `Int`.

| Reason | Meaning |
|---|---|
| `EndOfInput` | EOF before any data; an empty newline-terminated line is successful |
| `NotFound`, `PermissionDenied` | A missing path or access denied by the OS |
| `InvalidUtf8`, `InvalidPath` | Invalid UTF-8 or an invalid path, such as one containing NUL |
| `InvalidValue` | A failed checked conversion or invalid checked-operation argument |
| `EmptyList` | Pop from an empty List |
| `OutOfMemory` | The available allocation budget cannot satisfy the operation |
| `TimedOut`, `Closed`, `Stopped` | A timeout, closed channel, or stopped operation |
| `UserError` | An explicit user-defined return error from a danger function |
| `IoError` | Another external I/O failure, including an opaque C adapter status |

Use typed `matches` for user errors:

```skadi
label ErrorCode {
    Ok = 0
    InvalidInput = 1
}
danger fn positive(Int raw) returns Int {
    if raw <= 0 { return error InvalidInput }
    return raw
}
new Int value = 10
value = positive(-1) on error failure {
    if failure.matches(ErrorCode.InvalidInput) {
        output("Enter a positive number")
    } else {
        output(failure)
    }
}
```

A numerically equal OS/conversion/foreign status does not match a user ErrorCode.
Capture, reason access, matches, and direct output use no Skadi allocator storage
or temporary Text. Output retains its ordinary Int write-failure status.
ErrorInfo can be copied or passed to an ordinary function as a small value;
List/Task/Channel transport is outside this slice.

Named handlers currently require the desktop Unicode backend; embedded and the
historical reference backend are not supported. This form does not make bounds,
overflow, or resource lifecycle violations recoverable. Existing timed_out,
stopping, failed-assignment preservation, and non-transactional writes are unchanged.

## First example: retain a fallback

Save this complete program as `errors.skd` and run `skadi quick-run errors.skd`:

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

new Int result = 42
result = require_positive(-1) on error {
    output("using fallback")
}
output(result)
```

Expected program output:

```text
using fallback
42
```

`danger fn` declares that a function can fail. `return value` produces success;
`return error InvalidInput` produces failure. Custom danger functions use a
`label ErrorCode` whose first variant is `Ok = 0`.

The failed assignment leaves `result` at `42`. The handler prints a message,
then execution reaches `output(result)`. Change `-1` to `7`: the handler is
skipped and the program prints `7`.

## Three forms

| Form | Use | On failure |
|---|---|---|
| `value = operation() on error { ... }` | Update an existing variable | Its previous value is preserved; the handler may continue or return |
| `new Type value = operation() on error { return ... }` | Create a variable after success | The new binding does not exist inside the handler; that path must terminate with `return`/`return error` or, inside a loop, `break`/`continue` |
| `operation() on error { ... }` | An operation without a result, such as `write` | Run the handler; its statements determine the next action |

### Assign an existing variable

The handler can choose a new fallback. This fragment uses `require_positive`
from the first example:

```skadi
new Int selected = 0
selected = require_positive(-1) on error {
    selected = 10
}
output(selected) // 10
```

If the handler ends without returning, execution continues after it.

### Declare a new variable

```skadi
new Text content = read("notes.txt") on error {
    output("cannot read notes.txt")
    return 1
}
output(content)
```

The type must be explicit. `content` exists only after success, so it cannot be
used in the handler. At the program's top level, `return 1` exits with a nonzero
status. Inside a function, `return` exits that function and must match its result
type. An empty handler or a fallback assignment does not replace terminating
this declaration's failure path.

When the declaration is inside a loop, the handler may terminate the path with
`continue` (next iteration) or `break` (exit the loop):

```skadi
while i < count {
    new Int value = read_value(i) on error {
        continue
    }
    total = total + value
    i = i + 1
}
```

Loop control must target the loop that contains the declaration. A `continue`
inside a nested loop of the handler does not terminate its path; `break` and
`continue` outside a loop are still rejected.

A fallible declaration accepts only a direct `danger fn` call:
`new Int value = make() + 1 on error` is rejected. A `constant` cannot be
initialized by this form; it needs a plain value. A fallible assignment to a
field (`obj.field = ... on error`) is supported and preserves the old value;
indexed assignment (`items[i] = ... on error`) is not supported — store the
result in a variable first.

### An operation without a result

```skadi
write("report.txt", "ready") on error {
    output("cannot write report.txt")
    return 1
}
output("written")
```

`write` returns no numeric status; attach the handler to the operation itself.
Do not use `new Int status = write(...)`. External effects are not rolled back;
a file may already contain a partial write when failure occurs.

## Return an error to the caller

Inside a `danger fn`, a handler can terminate the function with `return error`.
Add this fragment to the first example:

```skadi
danger fn checked_setting(Int raw) returns Int {
    new Int value = require_positive(raw) on error {
        return error InvalidInput
    }
    return value
}

new Int setting = 10
setting = checked_setting(-1) on error {
    output("setting rejected")
}
```

This explicitly maps the inner failure to `InvalidInput`. The outer function's
caller also needs `on error`; failure is not automatically propagated without
a handler. `return error` is valid only inside a `danger fn`. `Ok = 0` is the
success status; `return error Ok`, and any `ErrorCode` variant with value `0`,
is rejected. Use `return value` for success.

## Supported operations

| Operations | Reference |
|---|---|
| Custom `danger fn` | [Functions](functions-errors.en.md) and the example above |
| `read`, `write`, `input`, `args`, `fs.list`, File methods | [I/O and files](io-files.en.md) |
| `List.pop()` (declaration and assignment) | [Lists](lists.en.md) |
| `split` | [Text and Path](text-path.en.md) |
| Checked conversions `as_i*`, `as_u*`, `as_f32` | [Numeric types](numeric-types.en.md) |
| Channel operations and bounded Task waits | [Channels](channels.en.md), [stop and timeouts](task-control.en.md) |
| `memory(...)` and `place in ...` | [Memory](memory.en.md), [advanced Memory](memory-advanced.en.md) |

Each operation has its own failure contract. `timed_out` and `stopping`, for
example, only make sense in the corresponding Task/Channel contexts; they are
not universal error variables available in every handler.

Named handlers work in specialized forms too:

```skadi
Memory region = memory(64b) on error failure {
    output("memory: ", failure)
    return 1
}
place in region {
    new Int value = 1
} on error failure {
    output("placement: ", failure)
}
```

`wait ... for ...` uses the same form; `timed_out` is available only in a timed
operation handler.

## What on error does not catch

This handles a specific supported operation; it is not general `try/catch`.
Ordinary non-danger calls, `output`, `fs.join`, and `fs.is_dir` do not accept it.
Invalid List/Text indexes terminate with `SC-RT-351`/`SC-RT-355`; ordinary integer
overflow terminates with `SC-RT-350`. Adding `on error` cannot make those failures
recoverable.

## Intentionally ignore a failure

An operation without a result can use `on error { pass }`:

```skadi
write("optional.log", "message") on error { pass }
```

This hides failure from subsequent code. Use it only if the outcome does not
change what the program should do next. It is not suitable for a declaration
whose failure path must terminate.
