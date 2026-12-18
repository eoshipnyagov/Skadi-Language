# Lists

See [argument passing](argument-passing.en.md) and [data access](data-access.en.md)
for value parameters, view/edit, and constant.

See [error handling](error-handling.en.md) for `on error` syntax and recovery choices.

A list is a mutable sequence of values of one type. Read
[basics](language-basics.en.md) first; `pop` uses
[error handling](functions-errors.en.md).

## Creation and updates

```skadi
new Int List values = [1, 2, 3]
values[1] = 10
values.push(5)

new Int last = 0
last = values.pop() on error {
    output("empty")
}
```

List type syntax is `ElementType List`, never `List(ElementType)`.

A literal may span several lines: a line break inside `[...]` is layout, not a
statement terminator. The formatter keeps short literals on one line and splits
literals longer than 120 columns into one item per line.

`values[index] = value` replaces an existing element without changing list
length. The index must be an integer and the value must match the element
type. The index and right-hand side are evaluated once, index first.
A `view` borrow cannot modify elements; use `edit` for a function that
changes a list.

Out-of-bounds reads and writes, including negative indexes and access to an
empty list, terminate execution with `SC-RT-351`; they do not use `on error`.
To append, use `push`
rather than an index equal to the length.

`pop()` supports two forms. Assignment `last = values.pop() on error { ... }`
keeps the previous value on failure. Declaration
`new ElementType last = values.pop() on error { ... }` creates the binding only
on success: inside the handler `last` does not exist, so the handler must
terminate the path (`return`/`return error`, or `break`/`continue` in a loop).
The declared type must exactly match the element type — implicit conversions
(`Int` → `Float`) are not performed. The list must be mutable: a local variable
or `edit`, not `view`/`constant`.

```skadi
new Int List queue = [1, 2]
new Int last = queue.pop() on error {
    return 1
}
output(last) // 2
```


## Iteration

```skadi
iterate values as value {
    output(value)
}
```

## Readable Output

```skadi
new Text List words = ["cat", "dog", "a\0b"]
output(words) // ["cat", "dog", "a\0b"]
output([[1, 2], [], [3]]) // [[1, 2], [], [3]]
```

`output` supports empty and nested Lists of numbers, Bool, Char, Symbol,
Text, Path, Angle, Duration, ByteSize, and Vec2/3/4. Text and Path use double
quotes; Char and Symbol use single quotes. Quotes, backslashes, NUL, and
control characters are escaped. Text preserves UTF-8; Path displays raw path
bytes without an implicit Text conversion. Top-level `output(Text)` remains unquoted.

Printing an existing List or indexed row does not copy it or create an owning
Text. Work is proportional to output size; scratch storage depends on nesting
depth, not List length. Evaluating the argument keeps its ordinary cost: a
literal or function may create a List. Output is not truncated. Unsupported
element types, such as Time and structs, are rejected even in typed empty Lists.

Argument order, one final newline, and the Int write-failure status are preserved.
ESP-IDF prepares arguments before locking output: a borrowed List cannot precede
a later mutating argument in the same call. Use separate `output` calls rather
than an implicit List snapshot. `to_text(List)` remains unsupported; it would be
a separate allocating operation.

## Copying a list

An ordinary declaration or assignment creates an independent value:

```skadi
new Int List original = [1, 2]
new Int List copied = original
copied[0] = 42
output(original[0]) // 1
output(copied[0])   // 42
```

Changing a copy does not change its source. An ordinary function parameter
also receives a copy; `view` and `edit` access the original. Large copies cost
time and memory, so choose the passing form intentionally.

## Text elements and limits

A list retains text values on append or replacement; the source string leaving
scope must not invalidate the element. See [Memory](memory.en.md) for placement
and region clearing. Supported Lists cross Task/Channel boundaries as independent
snapshots, never shared mutable backing; see [payloads](concurrency-payloads.md).
Regional values must first be copied into an independent heap value.

Skadi analyze may suggest view for read-only List parameters (SC-AN-401).
It is advice, not an automatic edit; value passing remains correct when an
independent snapshot is intentional.

## Nested Lists

```skadi
new Int List List matrix = [[1, 2], [3, 4]]
new Int List row = matrix[0]
row[1] = 99
matrix[0] = row
```

Row is a copy: without the last line, matrix stays unchanged. To modify the
original without copying an entire row, use direct assignment:

```skadi
new Int List List matrix = [[1, 2], [3, 4]]
matrix[0][1] = 99
output(matrix[0][1])
```

Multiple levels and owning field paths are supported: `grid.cells[0][1] = 99`.
Indices are evaluated once, left to right, followed by the right-hand side.
Before committing the write, bounds are checked against the current container:
the right-hand side may replace or grow the List. Invalid indices stop execution
with SC-RT-351; `on error` does not catch them. Writes through view/constant are
forbidden. Numeric writes neither copy rows nor allocate; composite replacements
follow the ordinary value-copy rules and preserve the destination allocator.

`matrix.push(matrix[i])` and `matrix[j] = matrix[i]` retain one independent row
snapshot, not a copy of the whole matrix. A fresh function result can be adopted
without another copy when allocators match. This does not move a live named value:
`matrix.push(row)` keeps `row` independent. Different allocators still require a
copy. Releasing the previous element and growing outer backing still have costs.

`iterate matrix as row` provides an independent value for each row and can copy
its contents. To read individual numbers without row snapshots, use `matrix[i][j]`;
a read-only List parameter can use `view`. Copies have independent mutable
containers, although the runtime may safely share immutable UTF-8 blocks inside
heap Text Lists.

See [internal storage notes](../internal/value-storage.en.md) for allocator
restrictions, storage details, and copying costs.
