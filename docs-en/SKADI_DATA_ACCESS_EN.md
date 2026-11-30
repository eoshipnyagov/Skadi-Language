# Data Access: constant, view, edit, and Fields

Continue here after [argument passing](argument-passing.en.md). Distinguish an
independent copy, reading an original, and modifying an original.

## What constant forbids

```skadi
struct Settings { Int retries }
constant Settings original = {retries = 1}
new Settings copy = original
copy.retries = 9
output(original.retries, "|", copy.retries) // 1|9
```

Through `original`, you cannot replace the struct, write its field, or call a
mutating method. Its ordinary copy is a separate mutable value. Text contents
are already immutable; `constant` additionally prevents replacing the binding.

`constant` is not a universal freeze for any type. The current compiler rejects
a direct `constant Int List ...` declaration because List is a mutable capability.
Use `view` to read the original List in a function. Canvas, File, Memory,
Task/Channel, and other owning capabilities do not become ordinary constant
values either. Permitted constant structs retain field access restrictions.

| Access | Read | Modify through this access | Forward as edit |
|---|---|---|---|
| Mutable ordinary value | Yes | Yes | If no conflicting access exists |
| `constant` | Yes | No | No |
| `view` | Yes | No | No |
| `edit` | Yes | Yes | Account for other access to the original |

Resources also obey ownership rules. For example, a borrowed File cannot be
closed even through `edit`; see [I/O](io-files.en.md).

## Fields and nested lists

```skadi
struct Stock { Int List counts }
struct Store { Stock stock Text title }
fn set_first(edit Int List counts, Int value) returns Int {
    counts[0] = value
    return counts[0]
}
new Store store = {stock = {counts = [1, 2]}, title = "old"}
store.stock.counts[0] = 5
new Int updated = set_first(edit store.stock.counts, 8)
store.title = text_from_utf8([65]) on error { return 1 }
output(store.stock.counts[0], "|", store.title) // 8|A
```

`store.stock.counts` accesses the real field. Pass it through `view`/`edit`, call
supported receiver methods, or modify an element. In contrast,
`new Int List counts = store.stock.counts` creates a copy. See
[lists](lists.en.md) for nested indexed writes.

## Field of a call result

A non-owning field of a value result can be read directly, without a temporary
variable:

```skadi
if controls.key(Key.Escape).pressed {
    ...
}
```

This is read-only. `make().x = 1` is impossible because a call result is not a
place. The form is limited to value types without ownership (`Bool`, numbers,
`ButtonState`, `Vec2/3/4`, `Color`, `Rect`, and structs made only of such
fields). If the struct contains `Text`, `List`, or another owning type, bind the
result to a name first: a temporary value must not hide ownership and cleanup.
Otherwise an owning field would require either a hidden copy or an unclear
cleanup owner. Hidden fields (`hide`) stay hidden in this form too.

## Access is checked along the whole path

- A `view Store` cannot mutate `store.stock.counts[0]`, call `push`, or forward
  that field as `edit`.
- A `constant Store` cannot bypass restrictions through a nested field.
- `hide` applies at every step. `my` exposes the current struct's own hidden
  fields, not another type's hidden child fields.
- Read-only methods work through `view`/`constant`; mutating methods require
  mutable access. This also applies to `danger` methods.

## Failure and lifetime

Checked field assignment, such as `store.title = read(path) on error { ... }`,
preserves the previous value on failure. Its handler may explicitly replace it.
Indexed assignment is different: invalid indexes terminate rather than enter
`on error`. Arbitrary expressions do not gain a handler by adding that suffix.

Clearing Memory invalidates an old regional object and its fields. Updating a
field does not restore the cleared object. See [Memory](memory.en.md).
These forms do not provide moves from individual fields or stored references
to relocatable List elements.

See [lists](lists.en.md) for index evaluation and [ownership](ownership.en.md)
for resources. Implementation and checked scenarios:
[internal qualified places](../internal/qualified-places.en.md).
