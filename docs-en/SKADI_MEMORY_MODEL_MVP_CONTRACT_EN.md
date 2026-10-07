# Skadi Memory Model: Bounded Runtime Contract

Date: 2026-07-30  
Status: **implemented experimental runtime slice**

This contract describes executable behavior in the current parser, semantic
analyzer, C backend, and native runtime. The broader Memory Draft remains a
design reference rather than a syntax promise.

## Region forms

```skadi
Memory fixed_memory = memory(8kb)
Memory growing_memory = memory(8kb, allow grow, allow drop)

place in growing_memory {
    Memory child_memory = memory.child(1kb)
}

Memory static_memory = memory.static(4kb)
```

- `memory(size)` has fixed capacity by default.
- `allow grow` appends chunks and never reallocates existing region storage.
- `allow drop` records owner permission but never deletes live values
  automatically in the current runtime.
- `memory.child(size)` reserves fixed storage from the active parent region.
- `memory.static(size)` requires a positive compile-time `ByteSize` literal,
  cannot grow, and is allowed only at program root.

Creation may use trailing `on error`. Allocation overflow inside `place in`
activates that block's trailing `on error`.

## Lifetime

Values created in `place in` are associated with the active region. Semantic
checks reject:

- returning dynamic payload from a local region;
- storing shorter-lived payload in a longer-lived owner;
- use after `clear`;
- clearing a currently active region;
- nested placement in the same region;
- use of a child after its parent is cleared.

A child region cannot outlive its parent. Clearing a parent invalidates its
children. Dynamic and growth storage is released automatically when the owning
scope ends.

Implementation update, 2026-10-06: a returned local List transfers backing
storage and owned Text/Path snapshots to the caller. Local Text/Path owners
transfer their allocation; literals and borrowed results are snapshotted.
New Text/Path bindings initialized from existing values own snapshots rather
than a second freeing owner of the same pointer. Text/Path assignment snapshots
or adopts into the destination allocator before releasing its old heap payload.
Literals never become managed pointers; OOM preserves the old value. Value
parameters own only local replacements; edit shares the caller's owner metadata.
Pop snapshots before removing the element; OOM preserves both List and target.
Fallible/file/task results commit only on success.
Update 2026-10-07: copyable structs own independent Text/Path snapshots,
including finite nested structs. Value parameters copy; return transfers the
owner; borrowed results snapshot. Field/whole assignment preserves the
destination allocator and old value on OOM. Pop/iteration create independent owners.

Owned expression temporaries have statement/condition cleanup with stack
bookkeeping, including returns, loop exits and region failures. This is not GC.
Channel owns a heap snapshot before enqueue; receive transfers ownership,
failed send and destruction release payloads. Task snapshots value arguments
before starting the worker and frees discarded wait results.

KR-042 is fixed with scoped read guards: a Text value survives source owner
replacement through edit. This remains a bounded model, not a full
safety proof. Nested List fields, arbitrary interprocedural Memory.clear effects,
and allocating interrupt/static ESP-IDF payloads are outside this contract.
Conservative region boundary guards remain in force.

## Text Value Contract Clarification, 2026-10-07

Ordinary Text/Path parameters must retain independent values even when their
source owner is replaced during a call. Value semantics need not require separate
heap allocations: safe immutable storage reuse is allowed within allocator and
lifetime rules. View reads the original, edit replaces the original binding,
constant prevents rebinding, and Text contents are always immutable.
The raw parameter lowering described above is implementation history, not
permission for dangling aliases. The [Text contract](text-contract-v1.en.md) is
accepted. KR-042 uses existing temporary frames and scoped deferred heap release
without eager payload-copy. No new keywords, tracing GC or threshold collection
is introduced. COST-04 heap slot ownership removes snapshot history.
Region snapshot layout and bump-region allocation remain unchanged.

## List value-copy contract

Accepted 2026-10-06: ordinary List declarations, assignments, and value parameters
create independent copies, not aliases. Backing storage and Text/Path payload,
including text fields of copyable structs, belong to the receiver. View/edit
access the original for one call; return transfers the owner, and fresh rvalues
may be adopted without an unnecessary copy.

New bindings/parameters use the active region. Assignment preserves the existing
List allocator and prepares the new payload before releasing the old one; OOM
does not change the old value. Region rollback is not promised. Owning resources
cannot be copied into containers; nested List fields currently use SC-CG-301.
KR-040 is fixed: result origins are inferred from function/method implementations
and propagated through calls, including every possible result region. Clear
invalidates values; later region reuse does not restore old bindings.

## Capability restrictions

`Memory` is a region capability rather than a regular value:

- it cannot be copied or reassigned;
- it cannot be returned, stored in a struct/List, or sent through a Channel;
- it is not transferred through `move`;
- it may be passed as an external capability to a synchronous function.

`Memory.clear()` resets the whole region at once. No per-object `free` or user
drop hook is part of this bounded slice.

## Not promised

- a general lifetime calculus or first-class references;
- automatic `allow drop` reclamation;
- an embedded allocator backend;
- arbitrary OS-resource management through Memory;
- transparent handling of every possible reference graph.
