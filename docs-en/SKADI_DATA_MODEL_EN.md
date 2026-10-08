# Struct, Text, and List

```skadi
struct Counter {
    Int value
    hide Int limit

    fn current() returns Int { return my.value }

    fn bump(Int step) returns Int {
        my.value = my.value + step
        return my.value
    }
}

new Counter counter = {value = 0, limit = 10}
```

`hide` restricts field access to methods of the same struct. Struct literals
support field punning: `{x, y}`.

A `view Counter` parameter or `constant` binding can call the read-only
`current()` method, but not the mutating `bump()` method. The compiler derives
receiver mutation from the method body and calls to other `my` methods;
getters need no new marker. Mutating methods require a mutable owning binding or
`edit` access. This also applies to `danger` methods: `on error` does not
override read-only access. Calling a method through a borrowed receiver does
not copy the struct.

An ordinary value parameter remains independent: changing it does not modify
the original binding. The compiler may adopt a fresh owning function result
without another copy when allocators match. Assigning a nested struct prepares
and replaces only that subtree, without copying unrelated parent fields.
If preparation fails due to OOM, the old subtree remains valid.

`label` is a numeric nominal type with explicit unique discriminants. `tag` is
a symbolic nominal type without a user-visible numeric contract.

```skadi
label ExitCode {
    Success = 0
    InvalidInput = 64
}

tag Direction {
    North
    South
}

new Direction direction = Direction.North
when direction {
    is North { output("north") }
    is South { output("south") }
}
```

Both forms work as value, parameter, and return types and do not mix with
`Int` or another nominal type. `ErrorCode` uses the same label machinery with
the additional requirement that its first variant is `Ok = 0`.

Text builtins are `len`, `contains`, `find`, `slice`, and `concat`. The current
Text runtime is byte-oriented.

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

Out-of-bounds reads retain their fail-soft default. Out-of-bounds writes,
including negative indexes and writes to an empty list, terminate execution
with `SC-RT-351`; they do not use `on error`. To append, use `push`
rather than an index equal to the length.

`Text List` stores its own text snapshot on `push` and indexed writes. Text
created by `input` or `concat` may leave scope without invalidating the element.
Swapping snapshots already held by the same list does not copy them again.
Saved text remains valid after replacing a slot, until list storage is released
or its region is cleared. Old snapshots are retained until then: repeated writes
of fresh strings can increase memory use even when list length stays constant.
