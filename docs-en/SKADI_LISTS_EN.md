# Lists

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

`values[index] = value` replaces an existing element without changing list
length. The index must be an integer and the value must match the element
type. The index and right-hand side are evaluated once, index first.
A `view` borrow cannot modify elements; use `edit` for a function that
changes a list.

Out-of-bounds reads and writes, including negative indexes and access to an
empty list, terminate execution with `SC-RT-351`; they do not use `on error`.
To append, use `push`
rather than an index equal to the length.


## Iteration

```skadi
iterate values as value {
    output(value)
}
```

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

Row is a copy: without the last line, matrix stays unchanged. Direct
`matrix[0][1] = 99` is not supported yet. This is an indexed-lvalue limitation,
not a ban on nested Lists; extending writes is a separate proposal.

See [internal storage notes](../internal/value-storage.en.md) for allocator
restrictions, storage details, and copying costs.
