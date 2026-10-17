# Advanced Memory

Read [region basics](memory.en.md) and [error handling](functions-errors.en.md)
before continuing.

## Region policies

```skadi
Memory cache_memory = memory(64kb, allow grow)

place in cache_memory {
    Memory scratch_memory = memory.child(8kb)
}

Memory device_memory = memory.static(4kb)
```

- `allow grow` appends stable-address chunks and never reallocates existing
  region storage.
- `memory.child` reserves fixed storage from the active parent region.
- `memory.static` requires a positive `ByteSize` literal, does not grow, and is
  allowed only at program root.
- resetting a parent also invalidates its child regions.

## Indexed assignment failures

Text/Path indexed assignment snapshots the value. If allocation fails, the old
element remains unchanged and `place in ... on error` can handle the failure.
Clear the region outside its placement before reusing its budget. An invalid
index is still a fatal SC-RT-351 bounds error, not an allocation failure.

An infallible edit helper propagates failure to the active placement and stops
its subsequent statements. Use a danger function with a call-site on-error
handler for local recovery. This is not rollback: failure is checked between
statements and already-performed external effects are not undone.

Implicit recovery cannot leave a function with an unjoined Task: SC-RT-303
protects the worker's storage from premature cleanup. Wait before the
allocation-sensitive operation, or handle it without leaving that scope.
Workers are not implicitly cancelled or joined.
