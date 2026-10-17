# Memory

## Region Reset

The region operation is `Memory.reset()`. The former `Memory.clear()` is rejected
with a migration hint, not kept as an alias. Reset invalidates regional data but
does not close the region; its budget can be reused. There is no per-object
`free()`. `.clear()` is an ordinary method name, as in `Canvas.clear(Color)` or
a user-defined method; this does not add List.clear().

The `v1.2` memory model is an experimental region runtime with fixed, growing,
child, and static regions.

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

## Returning a value

Returning a local List transfers its storage to the caller:

```skadi
fn make_words() returns Text List {
    new Text List words = ["hello", "world"]
    return words
}

new Text List words = make_words()
output(words[0])
```

A new Text/Path binding initialized from another binding or a container element
owns a snapshot. Returning a local Text/Path owner transfers it out; a literal
or borrowed value is snapshotted before local containers are released. The same
result convention applies to Task(Text). Snapshots use the active region; the
prohibition on returning values from local Memory is unchanged.

## Copying a list

An ordinary declaration or assignment creates an independent value:

```skadi
new Int List original = [1, 2]
new Int List copied = original
copied[0] = 42
output(original[0]) // 1
output(copied[0])   // 42
```

- Each copy owns its backing storage; mutation and growth do not change the source.
- Text/Path and text fields of copyable structs, including nested structs,
  are stored as independent snapshots.
- Ordinary List parameters receive a copy; view/edit access the original.
  Receiver methods and builtin queries do not copy: push changes its receiver,
  and len only reads it.
- Return and fresh factory results transfer their sole owner without an extra copy.
- New bindings/parameters use the active Memory; assignment to an existing List
  preserves its allocator, just like push/set.
- Replacement prepares the new payload before releasing the old one. OOM leaves
  the old value unchanged; recovery uses a placement/danger boundary.
- Owning resources cannot be implicitly copied into List/struct. Nested List
  fields currently use SC-CG-301 because recursive container lowering is not implemented.

Large copies cost time and memory proportional to their payload. Use view/edit
when reading or modifying the original is sufficient.

For List(Text)/List(Path), direct `words[i] = words[j]` and
`words.push(words[j])` reuse the same list's immutable snapshot without searching
history, copying text or allocating another snapshot. Push may still allocate
when backing storage grows. Values from another list, binding or function are
independently snapshotted. Construction/value-copy cost O(n + b), where n is
the element count and b is total text size. Heap snapshots release after their
last slot; active function/iteration reads protect them until cleanup. The list
no longer retains replacement history. Memory retains its bump lifetime: new
strings consume region capacity until clear/destroy, without individual freeing.

Factory results retain dependencies on the regions that may own their payload,
including forwarding through functions and methods. Clear invalidates the original;
view/edit do not bypass this rule, and reuse does not revalidate old values.
If a result may come from several regions, check conservatively tracks every option.
An independent copy in another live allocator does not depend on its source region.
An unused Memory argument does not by itself make the result region-owned.

KR-042 is fixed: a Text argument preserves the original text when another edit
argument replaces its source owner. A preliminary independent binding is no
longer required as a workaround. COST-04 removes heap snapshot history; region
block reuse remains separate work. See the
[audit registry](../../internal/behavior-audit.md). This is not a proof of complete
memory safety: region checks remain bounded and nested List fields are unsupported.

## Struct Values and Expression Temporaries

Copyable structs own independent Text/Path snapshots, including finite nested
structs. Ordinary declarations, assignments and value parameters copy their
payload; view/edit access the original. Replacement prepares the new value
before releasing the old one, preserves the destination allocator, and is atomic
on OOM. Return transfers owned results; borrowed structs/fields are snapshotted
into the active allocator. Pop and iteration also produce independent values.

```skadi
struct Item { Text name }
new Item first = {name = concat("hel", "lo")}
new Item second = first
first.name = "changed"
output(second.name) // hello
```

Owned expression results live through the statement; while-condition temporaries
are released after each evaluation. Nested calls and short-circuit evaluation
retain their normal behavior. Return, break/continue and allocation recovery
release initialized temporaries. Bookkeeping lives on the stack: no GC or
reference counting is introduced.

## Message Ownership

Channel snapshots Text/Path and struct text fields into its own heap storage
before enqueue. Sender mutation and scope exit cannot change a message. Failed,
closed, full or timed-out sends release prepared snapshots. Receive transfers
the owner; destruction releases unread messages. Copy cost is proportional to
the payload size.

Task snapshots value arguments before starting the worker. Text/struct captures
are independent of later caller mutation; unused wait results are freed. Existing
region restrictions remain conservative: create an independent heap copy outside
placement before crossing a restricted Task/Channel boundary. Allocating payload
is forbidden in interrupt handlers and static ESP-IDF channels; use fixed-size
scalar/struct messages without Text/Path there.

## Text and Path assignment

Binding metadata caches the byte length and updates it on replacement. Text/Path
binding and struct-field indexing/len are O(1), without repeated strlen scans.
Value/view parameters compute the length on entry; edit uses the owner's current
metadata. Unbound temporaries and container elements may use a scanning fallback.

Slice also uses cached length for bindings/fields. It owns a new Text and copies
the selected k bytes in O(k), without rescanning the entire n-byte source.
Negative, reversed and out-of-range bounds keep their normalization rules;
an unbound source may still use an O(n + k) fallback.

Assignment to an existing binding retains an independent value:

```skadi
new Text saved = ""
if true {
    new Text source = concat("hel", "lo")
    saved = source
}
output(saved) // hello: source has left its scope
saved = concat(saved, "!")
saved = "done"
```

Replacement prepares the new value before releasing the previous heap allocation.
Literals need no owned allocation. OOM leaves the old value valid; recovery uses
a placement/danger boundary. A self-referencing RHS reads the old text before
release, so `saved = concat(saved, "!")` is safe.

New bindings snapshot into the active Memory. Existing bindings preserve the
allocator chosen at declaration (the result allocator for a fresh owned result).
Assigning from a scratch region into a heap binding does not attach the target
to that region. Region allocations are not freed individually: repeated replacement
uses its budget until clear or scope exit.

Under the accepted contract, ordinary Text/Path parameters retain independent
values even when the caller binding is subsequently replaced. Edit updates the
original binding/metadata, never other Text values' bytes; view reads the original
for one call. Independent values need not have separate heap allocations if
immutable storage is safely shared. KR-042 is fixed: scoped read records protect
the original heap payload during replacement without eager argument copying.
The [Text contract](../internal/text-contract-v1.en.md)
separates value guarantees from storage. Constant prevents rebinding; Text contents
are immutable even without it. Returning borrowed/literal text creates a snapshot; an owned binding
transfers its owner. Pop snapshots its result and leaves the element in the List
if snapshot allocation fails. File.read_all and Task results
replace the target only after successful retrieval.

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

## Region policies

```skadi
Memory cache_memory = memory(64kb, allow grow, allow drop)

place in cache_memory {
    Memory scratch_memory = memory.child(8kb)
}

Memory device_memory = memory.static(4kb)
```

- `allow grow` appends stable-address chunks and never reallocates existing
  region storage.
- `allow drop` records explicit owner permission, but the current runtime never
  deletes live values implicitly.
- `memory.child` reserves fixed storage from the active parent region.
- `memory.static` requires a positive `ByteSize` literal, does not grow, and is
  allowed only at program root.
- clearing a parent also invalidates its child regions.

## Ownership transfer

`Canvas`, `Window`, `Interrupt`, and owning `Channel` handles have one owner.
They can be borrowed through `view`/`edit` or transferred explicitly:

```skadi
fn consume(move Canvas frame) {
    output(frame.checksum())
}

Canvas frame = canvas(32, 24)
consume(move frame)
```

Factories return a resource through `return move resource`. The old name is
statically unavailable after transfer, partial branch moves are diagnosed, and
moves from repeating loop bodies are rejected.

See [Ownership and Resource Transfer](ownership.en.md) for the complete user
contract.

An embedded allocator contract, automatic `allow drop` reclamation, and a
general lifetime calculus remain future work.
