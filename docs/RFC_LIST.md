# RFC: `List` v1 Baseline

Status: Accepted (v1 baseline)
Date: 2026-05-22
Owner: Skadi core

## 1. Final syntax (v1)

- Typed declaration uses type-before-name style:

  - `new i32 List xs = [1, 2, 3]`
  - `new Float List values = []`
- `List(T)` is not user-facing syntax in v1.
- Indexing:

  - read: `x = xs[i]`
  - write: `xs[i] = 42`

## 2. Final API surface (v1)

- `len(xs)` -> returns list length (`Int`)
- `xs.push(v)` -> append one value of list element type
- `xs.pop()` -> returns element, must be used with `on error` when empty:

  - `v = xs.pop() on error { ... }`

## 3. Type rules (v1)

- Element type is mandatory in declaration (`new <Type> List <name> = ...`).
- Literal elements must be assignable to declared element type.
- `xs[i]` requires integer index type.
- Assigned value for `xs[i] = v` must be assignable to element type.
- Indexed assignment accepts `=`, an integer index expression, and a named
  List receiver. It cannot modify Text or a List borrowed through `view`.
- The index and value expressions are evaluated once, in that order. Assignment
  replaces an existing element and never grows the list.
- `push(v)` requires `v` assignable to element type.
- `Text List` stores list-owned text snapshots on `push` and indexed assignment;
  it does not borrow the source variable's allocation. A source created with
  `input` or `concat` may leave scope without invalidating the stored text.
- Text snapshots already held by the same list are reused during swaps. Replaced
  snapshots remain valid until list storage is released (or its region is cleared),
  so a saved `Text` value is not invalidated by replacing a slot. This retains
  historical text storage; repeated writes of fresh strings can increase memory
  use even when list length stays constant.

## 4. Error behavior (v1)

- Empty `pop()` is a recoverable runtime error (danger flow).
- Out-of-bounds reads follow the frozen fail-soft `v1` contract and return
  the element type's default value; it does not enter `on error`.
- Out-of-bounds writes (including negative indexes and writes to an empty list)
  terminate execution with `SC-RT-351`. They do not silently discard data
  or enter `on error`.
- Indexed stores follow the same region lifetime checks as `push`: a
  region-owned element cannot escape into a longer-lived list.
- Runtime allocation/growth failure is a runtime failure, not a recoverable
  `danger` result in the current API.

Exact `ErrorCode` naming is finalized in runtime/codegen phase.

## 5. Explicit non-goals (v1)

- `map/filter/reduce`
- list comprehensions
- immutable/persistent list variants
- advanced allocator tuning surface
- mutation-safety policy for modifying a list during active iteration (e.g., `pop` in loop body)
  - candidate v2 decisions:

  - `A)` forbid structural mutation of iterated list
  - `B)` allow with defined dynamic-length semantics

## 6. Canonical examples

```skadi
new i32 List xs = [1, 2, 3]
new i32 first = xs[0]
xs[1] = 10
new Int n = len(xs)
xs.push(99)
new i32 last = 0
last = xs.pop() on error {
    last = 0
}
```

