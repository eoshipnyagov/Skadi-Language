# Structs and Methods

See [data access](data-access.en.md) for view/edit fields and constant restrictions.

A struct groups named fields. Start by creating a value and reading a field:

```skadi
struct Point {
    Float x
    Float y
}
new Point point = {x = 2.0, y = 4.0}
output(point.x)
```

Literal names correspond to struct fields. Use `value.field` for access.
The following sections cover methods and visibility. See
[ownership](ownership.en.md) for passing the original to a function.

## Methods and visibility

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

## Passing a struct to a function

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

Choose `view` explicitly when reading a large struct without needing an independent
snapshot. A value parameter copies supported owning fields; its cost depends on
the data volume, not just the number of fields visible in the signature.

```skadi
struct Report { Text title Int List samples }
fn sample_count(view Report report) returns Int {
    return len(report.samples)
}
new Report report = {title = "Measurements", samples = [10, 20, 30]}
output(sample_count(view report)) // 3, without copying report or samples
```

Nested literals are constructed directly in the fresh struct, without a separate
owning copy of each intermediate subtree. Existing live values used in fields
still need their required copies; this does not promise zero C ABI carrier copies.

## Field shorthand

When variables have the same names as fields, field punning shortens the literal:

```skadi
new Float x = 2.0
new Float y = 4.0
new Point from_components = {x, y}
```

This fragment uses the Point type declared at the start of the page.
