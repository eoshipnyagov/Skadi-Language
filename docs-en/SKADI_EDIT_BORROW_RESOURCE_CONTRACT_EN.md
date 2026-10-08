# `view` / `edit` Borrow and Resource Contract

Status: **Accepted design, bounded borrow and ownership-transfer slice implemented**.

Readability and ownership-transfer scenarios are evaluated in the
[Ownership UX Lab](ownership-ux-lab.en.md).

- `edit T` is an explicit mutable call-scoped borrow;
- a `constant` binding or `view` parameter cannot be passed through `edit`;
- `view T` is an explicit read-only call-scoped borrow;
- the caller writes `edit value` or `view value`, so access is visible at
  both ends;
- an owning resource crosses a function boundary only through `move T` and
  `move value`;
- a factory returns ownership through `return move value`;
- borrows cannot be stored, returned, or moved across a task boundary;
- at the C boundary, `view Buffer(T)` / `edit Buffer(T)` expose a typed List as
  pointer + length for one synchronous `external fn` call; `Buffer(T)` itself
  is not a storable type;
- an opaque C handle declared with `external resource Name` uses the same
  `view`/`edit`/`move` rules but has no inferred cleanup; every owning path must
  end in a consuming external call;
- operations on `maybe closed` or `closed` resources require `on error`;
- a handled operation on a definitely closed resource is accepted with a
  warning;
- ownership lost through `move` and borrow violations are static errors and
  cannot be recovered through `on error`;
- `constant` remains the immutable binding keyword and is not part of borrow
  syntax;
- `view` restricts access through that parameter; it does not make the owned
  resource globally immutable;
- `view`, `edit`, and `move` remain fully reserved words rather than
  contextual keywords;
- `fixed` and `const` are ordinary identifiers, not declaration modifiers;
  `constant` cannot be combined with a borrow marker.

Ordinary Text parameters receive independent values, not hidden borrows. View/edit
of the same Text binding conflict; a value plus edit of its original binding is
valid because replacing the binding must preserve the supplied value. Copying
Text from a view produces a value, not an escaping reference. Shared immutable
storage does not make independent values into one mutable binding.
The [Text contract](text-contract-v1.en.md) is accepted; scoped read protection
fixes KR-042 within existing cleanup. No new syntax or mandatory blanket payload-copy
is introduced. Full borrow alias analysis remains separate from this bounded runtime fix.

User struct methods have a shared receiver-effect summary. Writes to `my`,
mutable forwarding, and calls to mutating `my.method` methods propagate mutation,
including recursive cycles and conditional branches. Pure recursive methods stay
read-only. Legacy raw for clauses are conservatively treated as mutable.
`view` and `constant` receivers may call only read-only methods, including
fallible ones. Generated C uses const-correct receiver signatures and passes the
borrowed pointer directly, without a const-removing cast or hidden struct copy.

`.close()` is not a universal resource interface. It is currently meaningful
for `Window`, `Channel`, and built-in `File`; future `Port` and `Socket` handles may use
the same lifecycle engine. `Task`, `Interrupt`, `Memory`, and `Canvas` retain
their domain operations or automatic cleanup.
