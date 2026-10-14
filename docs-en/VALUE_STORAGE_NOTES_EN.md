# Value Storage and Expression Temporaries

Moved from the user Memory page during the editorial restructuring on 2026-10-09.
This material covers storage, allocators, costs, and implementation checkpoints.
For normal usage, read [data](../user/data-model.en.md) and [Memory](../user/memory.en.md).
Technical wording is preserved from the working tree. Check the
[behavior registry](behavior-audit.en.md) and contracts for current fix status;
runtime work is continuing in parallel.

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

## Text and Path assignment

The Unicode Text carrier caches byte/scalar lengths and sparse checkpoints.
Len and byte_len are O(1); indexing returns Symbol using the nearest checkpoint
and bounded UTF-8 traversal, not another scan of the entire string. Bindings,
fields, parameters, container elements and temporaries carry this metadata;
there is no strlen fallback. Path separately retains its OS representation
length, not Text's scalar length.

Slice uses scalar bounds and checkpoints. It owns a new Text and copies the
selected k UTF-8 bytes in O(k), without rescanning the entire n-byte source.
Negative/out-of-range bounds are clamped; reversed ranges become empty.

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
The [Text contract](text-contract-v1.en.md)
separates value guarantees from storage. Constant prevents rebinding; Text contents
are immutable even without it. Returning borrowed/literal text creates a snapshot; an owned binding
transfers its owner. Pop snapshots its result and leaves the element in the List
if snapshot allocation fails. File.read_all and Task results
replace the target only after successful retrieval.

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
- Owning resources cannot be implicitly copied into List/struct. Nested Lists
  and List fields in copyable structs are supported; recursive copies produce
  independent values. Direct `matrix[0][1] = value` updates the original element
  without copying the entire row; extracting `row = matrix[0]` still creates an
  independent value copy.

Large copies cost time and memory proportional to their payload. Use view/edit
when reading or modifying the original is sufficient.

For List(Text)/List(Path), direct `words[i] = words[j]` and
`words.push(words[j])` reuse the same list's immutable snapshot without searching
history, copying text or allocating another snapshot. Push may still allocate
when backing storage grows. Values from another list, binding or function are
independently snapshotted. Construction/value-copy cost O(n + b), where n is
the element count and b is total text size, in the worst case. A heap List copy
can retain immutable payloads and copy only its slot array in O(n); each List
still has independent mutable backing. Cross-region and region/heap transfers
copy payloads independently. Heap snapshots release after their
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
[audit registry](behavior-audit.en.md). This is not a proof of complete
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

## Names at the C backend boundary

Internal function names have a separate C namespace, so Skadi functions may
be named `send`, `index`, or `malloc`. Valid Skadi names colliding with C
keywords or runtime implementation names are escaped during C generation,
without reserving additional Skadi words or editing the source. `external fn`
names retain their C ABI spelling for linking to the native library.
