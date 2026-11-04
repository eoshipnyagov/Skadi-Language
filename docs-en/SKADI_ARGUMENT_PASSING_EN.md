# Passing Arguments and Results

A call may pass an independent value, temporarily access the original, or transfer
a resource. The choice is visible in both signature and call site.
Read [functions](functions-errors.en.md) and [data](data-model.en.md) first.

## Choose a passing form

| Goal | Parameter | Call | What the function receives |
|---|---|---|---|
| Process an independent value | `Int List values` | `f(values)` | Changing the parameter does not change the caller |
| Read the original | `view Int List values` | `f(view values)` | Read access for the call |
| Modify the original | `edit Int List values` | `f(edit values)` | Mutable access for the call |
| Transfer a resource | `move Canvas frame` | `f(move frame)` | Ownership; the old name becomes unavailable |

Numbers, Text/Path, lists, and ordinary copyable structs use value rules.
Resources such as Canvas and File cannot be copied by value. Memory and Task
have distinct rules; see [ownership](ownership.en.md).

## Value, view, and edit together

Save this program to a `.skd` file and run it with `skadi quick-run`:

```skadi
fn changed(Int List values) returns Int {
    values[0] = 9
    return values[0]
}
fn first(view Int List values) returns Int {
    return values[0]
}
fn set_first(edit Int List values, Int value) returns Int {
    values[0] = value
    return values[0]
}
new Int List numbers = [1, 2]
output(changed(numbers), "|", numbers[0])
output(first(view numbers))
new Int updated = set_first(edit numbers, 7)
output(updated, "|", numbers[0])
```

Output:

```text
9|1
1
7|7
```

The first call changes its copy, the second reads the original, and the third
changes the original. Mark `view`/`edit` in both the parameter and argument.
An ordinary value parameter is useful when independence is intended.

## Text and structs

Replacing an ordinary Text/Path parameter does not replace the caller's binding.
An ordinary struct is independent too, including supported nested fields.
The runtime may safely share immutable Text bytes: independent values do not
promise a separate allocation on every call. Ordinary List copies still do not
share mutable contents.

`view` forbids mutation through that access; `edit` allows it. Avoid accessing
the same original through `view` and `edit` in one call;
create an independent value first if you need its previous contents.
Current compiler checks are bounded, not complete alias analysis; passing check
does not establish the absence of such overlap. A copy and its original are
different values. See [data access](data-access.en.md) for
fields, `constant`, and access restrictions.

## Returning a value

`return value` exits the current function and gives its result to the caller:

```skadi
fn make_numbers() returns Int List {
    new Int List result = [3, 4]
    return result
}
new Int List numbers = make_numbers()
output(numbers[0]) // 3
```

The returned list outlives the function. Transferring a fresh result internally
may avoid an extra copy; assigning an existing live List preserves independent
value semantics. Results cannot escape a cleared or shorter-lived Memory region.
`view`/`edit` do not create references that can be stored or returned.

## Transfer a resource with move

```skadi
fn consume(move Canvas frame) returns Int {
    return frame.checksum()
}
Canvas frame = canvas(2, 2)
new Int checksum = consume(move frame)
```

`frame` is unavailable afterward. A resource factory uses `return move resource`;
see [ownership](ownership.en.md) for complete examples and branching rules.
`move` is not a general optimization marker for List copies or arbitrary types.

## Costs and boundaries

Large lists and composite values may cost time and memory to copy. Use `view`
to read an original and `edit` to change it.
When passing a live struct by value, its snapshot is prepared before evaluating
later arguments; subsequent mutation of the original does not change that snapshot.
This is necessary work when an independent value is intended. A read-only function
can avoid the owning copy with `view`; the compiler does not silently replace
ordinary value parameters with borrows. A fresh owning result may be adopted
without another payload copy, but incompatible allocators still require independent
storage. Internal C struct/ABI copies are not ruled out by these optimizations.
The compiler can pass an already prepared independent snapshot through a private
owning slot, avoiding another full C carrier copy at the call boundary. This is
not `view`: the callee does not receive the user's original, and necessary value
preparation remains. Private calling details do not change native `external fn`
or `external struct` contracts.
For a new empty value, the compiler can prepare the result directly in its slot
without another full temporary record. Replacing a live value may still require
a transactional snapshot for OOM and alias safety. These optimizations do not
remove data copies needed for independent values.
`len(values)` and receiver methods
are not ordinary value-parameter calls: `values.push(...)` changes its receiver.

A synchronous borrow ends with its call. `run` and Channel follow separate
[cross-task value rules](concurrency-payloads.en.md); a borrow is not transferred
to another thread.
