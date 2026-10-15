# Byte Sizes in Skadi

Status: experimental `ByteSize` MVP in the current `v1.2` line.

Checkpoint 2026-10-14: scalar ByteSize, functions/fields/Task values and computed
dynamic Memory capacity with on error are supported by the default Unicode CLI.
ByteSize Lists/Channels and Memory.child/static are also supported. Static
capacity must be a compile-time literal; child storage is reserved from the
active parent. Output(ByteSize) and to_text(ByteSize) choose a compact binary
unit, e.g. 1536b -> 1.5kb; as_bytes(ByteSize) -> i64 exposes exact counts.

`ByteSize` is a nominal byte-count type. It is not an alias for `Int` and does
not mix with ordinary numbers implicitly.

## Quick example

```skadi
new ByteSize payload = 2kb
new ByteSize capacity = payload + 512b
new Bool enough = capacity >= 2kb
Memory scratch_memory = memory(capacity)
```

## Literals and representation

Supported joined integer literals are `b`, `kb`, `mb`, `gb`, and `tb`. Multipliers are
binary: 1, 1024, 1024^2, 1024^3, and 1024^4 bytes. Literal conversion to the internal
signed `i64` byte representation is overflow-checked.

Fractional literals and standalone spaced forms are rejected. The legacy
`memory(8 mb)` spelling is accepted only inside `memory(...)` and formats to
`memory(8mb)`.

## Arithmetic

`ByteSize +/- ByteSize`, `ByteSize * integer`, `integer * ByteSize`, and
`ByteSize / integer` return `ByteSize`; integer includes Int and fixed-width
integers. Scalar division uses integer byte division.
`ByteSize / ByteSize` returns `Float`. Comparisons between two `ByteSize` values
return `Bool`. Addition/subtraction with ordinary numbers, `Float` scaling, and
implicit conversions are rejected. `as_bytes(ByteSize) returns i64` exposes the
exact byte count.

Unary -ByteSize is supported with checked i64 negation. The minimum i64 value
cannot be negated and fails with SC-RT-350 rather than wrapping.

## Memory integration

`memory(...)` accepts a `ByteSize` expression, including variables and function
results. A zero or negative computed capacity enters the Memory allocation
failure path before conversion to the C runtime capacity type.

```skadi
fn with_overhead(ByteSize payload) returns ByteSize {
    return payload + 1kb
}

new ByteSize capacity = with_overhead(4kb)
Memory assets_memory = memory(capacity)
```

`ByteSize` is value-safe in structs, Lists, `Task(ByteSize)`, and
`Channel(ByteSize)`.

## MVP limits

Decimal/IEC unit families, fractional literals, general dimensional algebra, and extended allocator
policies remain out of scope.

Compile-checked showcase: `benchmarks/bench_14_byte_size_budget.skd`.
