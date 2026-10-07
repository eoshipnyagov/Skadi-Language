# Skadi Text Contract

Byte baseline: 2026-05-25. Ownership clarification: 2026-10-07.
Status: the v1 byte contract remains unchanged; the value/borrow contract is
accepted. KR-042 and heap List reclamation are fixed; region reuse and full
borrow alias analysis remain separate work.

## Byte Operations

- Text uses byte-oriented UTF-8 behavior, not grapheme-aware operations.
- `len(text)` returns Int byte length. Indexing returns Char; out-of-range yields '\0'.
- `slice(text, start, end)` produces a new Text. Negative start clamps to zero,
  end below start clamps to start, and both bounds clamp to source length.
- `find(text, needle)` returns the first byte offset or -1; contains returns Bool.
- Binding/field length and indexing use cached metadata in O(1). Current value/view
  parameters measure length on entry; edit uses the owner's metadata. Unbound
  temporaries/container elements may still scan their source.
- Binding/field slice costs O(k) for k result bytes; an unbound source may cost
  O(n + k). Slicing at arbitrary byte offsets does not preserve Unicode boundaries.
- Normalization, locale transforms and grapheme-aware operations need a separate layer.

## Accepted Value And Ownership Contract

Text is an ordinary value with immutable contents, not a linear resource or a
user-visible pointer. A binding may be replaced with another Text without changing
existing value copies. Constant prevents rebinding; it does not select a different
byte-storage mode. `text[i] = ch` is not a Text operation: changes produce new text.

| Form | Language Guarantee |
|---|---|
| `new Text b = a`, `b = a` | The receiver retains an independent value; changing/destroying the source does not invalidate it within Memory rules |
| `fn f(Text value)` | An independent value; local assignment does not change the caller. The supplied text survives replacement of its source owner through another edit argument |
| `fn f(view Text value)`, `f(view text)` | Read-only access to the original for one synchronous call; the same borrowed binding cannot be replaced/destroyed during the borrow |
| `fn f(edit Text value)`, `f(edit text)` | Exclusive access to the original binding; assignment updates caller metadata but never changes other Text values' bytes |
| Text inside List/struct | The container retains a value, without hidden source-lifetime dependence outside explicit placement rules |
| Return, successful pop | The caller receives an independent value; a fresh/local sole owner may transfer without copying |

A borrowed reference cannot escape. Copying a view into an independent value is
allowed: the result is a value, not an escaping borrow. View and edit of the same
binding conflict. Independent Text values do not conflict merely because their
immutable storage is shared. A plain value plus edit of its original binding is
valid: replacing the binding must preserve the supplied value.

```skadi
fn rename(Text value) returns Text {
    value = concat(value, "!")
    return value
}

new Text original = "cat"
new Text renamed = rename(original)
output(original) // cat
output(renamed)  // cat!
```

Reading functions need not always use view. View explicitly requests access to
the original and permits avoiding payload copies; it is not a mandatory optimization
annotation on ordinary Text parameters. Path follows the same value/lifetime rules,
without implying path normalization.

## Backend Freedom And Limits

Independent values do not necessarily require separate heap allocations. Physical
copies, fresh-owner adoption and safe sharing of immutable storage are backend
choices. Each must preserve values and their valid lifetimes. An unprotected raw
pointer does not satisfy that guarantee; storage survives all permitted uses.
This does not permit aliasing the mutable backing storage of ordinary List copies:
the lists must still change independently. Sharing immutable Text payload does
not share the container's mutable state.

Reuse must honor allocator/placement rules, never hide shorter-lived region
dependencies or revalidate values after Memory.clear. Cross-region copies retain
destination allocator rules. Sharing alone does not permit escaping a local region.
Failed assignment/set/pop retains the previous target; release cannot precede
successful preparation of a replacement.

No user-visible retain/release, new keywords, tracing GC, periodic collection or
threshold configuration is introduced. Local ownership bookkeeping is permitted;
the general storage representation remains undecided. KR-042 uses scoped stack
read records in existing cleanup, without heap allocation per guard. Reads/get/set must
not search snapshot history or require a payload allocation/copy on every read.
Universal O(1) ordinary Text argument passing is not yet a cost guarantee.

## Implementation Status And Acceptance

- Binding snapshots, allocator-preserving assignment, immutable same-list reuse,
  independent extraction/pop/return and cached binding lengths are implemented.
- KR-042 is fixed: ordinary Text/Path arguments survive source heap release during
  replacement. Nested calls, methods, finite struct fields and expression operands
  use scoped read records; iteration protects its value until the iteration ends.
- COST-04 is closed for heap: slots own snapshots and the last slot releases
  storage through KR-042 guards. There is no heap history chain. Same-list reuse,
  OOM atomicity and linear construction/copy budgets remain intact.
  Region layout/bump lifetime is unchanged; Memory gains no individual freeing.

Acceptance: both KR-042 reproducers run by default and pass; independent value +
edit preserves the original text; view/edit conflicts, nested forwarding, shared
slots, return/pop and error unwinding remain safe; repeated replacement does not
retain unbounded heap history; Memory guards remain intact. Accepting this document
does not change the current backend representation or C ABI.

Heap release has a fast path without readers; with readers, lookup depends on
active temporary records, not text length. This bounded fix does not implement
interprocedural Memory.clear analysis or the full view/edit alias checker.
