# Memory: Placement and Data Lifetime

Memory gives dynamic data an explicit allocation budget. It is useful for
intermediate results that should be released together. Read [data](data-model.en.md)
and [ownership](ownership.en.md) first; budgets use [ByteSize](byte-size.en.md).

Status: experimental `v1.2`. Create a region, place data, then clear it when no
longer needed. Additional policies have a [separate page](memory-advanced.en.md).

## Create, place, and reset

The region operation is `Memory.reset()`. The former `Memory.clear()` is rejected
with a migration hint, not kept as an alias. Reset invalidates regional data but
does not close the region; its budget can be reused. There is no per-object
`free()`. `.clear()` is an ordinary method name, as in `Canvas.clear(Color)` or
a user-defined method; this does not add List.clear().

```skadi
Memory scratch = memory(8kb) on error {
    output("cannot create memory")
}

place in scratch {
    new Text preview = concat("frame-", "preview")
    output(preview)
} on error {
    output("budget exceeded")
}

scratch.reset()
```

`Memory` is a capability, not a regular copyable value. Dynamic payload created
inside `place in` is tied to the active region. Semantic checks reject dangerous
escapes and use after `reset()`.

These rules also apply through functions: if `reset(scratch)` may call
`scratch.reset()`, previous regional values become unavailable. Methods, nested
calls and continuing `on error` handlers are included. A fresh result after
region reuse is valid; old values do not become valid again. An independent
copy made outside the region before clearing it remains usable.

Do not mix a regional reader and a clear of its storage in one expression's
arguments. In a repeating loop, construct regional values inside each iteration,
not before a loop that clears their memory. Conditional clears are checked
conservatively: `SC-SEM-061` rejects unsafe use even when a particular call
might not actually clear the region.


## Reuse the budget

After leaving `place in`, call `reset()` when the old data is no longer needed.
Releasing an individual region-owned value does not reclaim its capacity;
clear the region as a whole to reuse it.

## Loop exits

`break` and `continue` release initialized local owners in the scopes they leave,
in reverse declaration order. Outer owners remain available. This covers owned
local Lists, owned Text/Path, File, Canvas, Window, Interrupt, and Memory; the existing restrictions
on creating owning Channels inside loops still apply.

```skadi
Memory scratch = memory(4kb)
place in scratch {
    new Int i = 0
    while i < 3 {
        i = i + 1
        new Text message = concat("hel", "lo")
        if i < 3 { continue }
        output(message)
        break
    }
    // scratch remains the active region here.
}
scratch.reset()
```

A loop inside `place in` preserves its active region. A loop exit that crosses
nested placements restores the previous regions. Releasing region-owned Text
does not reclaim individual region allocations; clear the region outside its
placement when its budget can be reused.

Local Lists release backing storage and their own Text/Path snapshots on normal
scope exit, return, return error, break, and continue. Individual region
allocations are not returned to the region budget.


## Values and resources

Value independence and allocation placement are distinct rules.
See [data topics](data-model.en.md) for Text, List, and struct copying.
See [ownership](ownership.en.md) for `view`, `edit`, and resource transfer through
`move`. Task/Channel also have [message boundary restrictions](channels.en.md).

## Next topics

- [Advanced Memory](memory-advanced.en.md) — growth, child/static regions, and failure recovery.
- [Internal value storage](../internal/value-storage.en.md) — snapshots, allocators, and costs.

An embedded allocator contract and a general lifetime calculus remain future work.
