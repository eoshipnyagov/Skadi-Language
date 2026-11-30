# Language Basics

Start with the [first run](getting-started.en.md) if you have not run a `.skd` file.
This page explains common rules; specialized types have their own pages.

## Source files and execution

Source files use `.skd`. Without `main`, top-level statements execute in order:
script mode. With `main`, it runs automatically once; top-level variables and
executable statements are forbidden. The two modes cannot be mixed.
Function bodies run when called, but the `main` entrypoint cannot be called
explicitly. See [entrypoint](functions-errors.en.md#entrypoint) for an example
and the permitted signature. Newlines terminate most statements; semicolons are not required.

```skadi
// Line comment
new Text title = "Skadi"
/* Block comment */
output(title)
```

## Variables and constants

```skadi
new Int count = 10
new Text name = "Ada"
new ready = true
count = count + 1
constant Int limit = 100
```

`new Type name = value` creates a variable; `name = value` updates one.
Scalar types can be inferred, as for `ready`. Lists, structs, vectors, tasks, and
channels need explicit types. `constant` prevents reassignment and mutation through that name, including fields
of permitted value structs. Direct constant Lists are not supported; use view
for read-only function access to a List. An ordinary copy may be mutable. See [data access](data-access.en.md).

## Basic types and literals

| Type | Example | Purpose |
|---|---|---|
| `Int` | `42` | Ordinary integers |
| `Float` | `0.75` | Floating-point numbers |
| `Bool` | `true`, `false` | Conditions |
| `Char` | `'x'`, `'\n'` | ASCII character |
| `Symbol` | `"🙂"` in Symbol context | One Unicode scalar |
| `Text` | `"hello"` | Text |
| `Path` | `"notes.txt"` | File path |

Start with `Int` and `Float` for ordinary calculations. See
[numeric types](numeric-types.en.md) for widths, conversions, and exact bounds.
Prefer `Bool` and `Char`; `bool` and `char` are supported aliases.
`fixed` and `const` are not alternatives to `constant`.

## Expressions and operators

```skadi
new Int total = (2 + 3) * 4
new Int quotient = 17 div 2
new Int remainder = 17 mod 2
new Float squared = 3.0 ^ 2.0
new Bool valid = total > 0 and total < 100
output(total, ": ", valid)
```

`div` and `mod` perform division and remainder; for integers they are checked,
for Float they follow IEEE (`div` like `/`, `mod` like `fmod`). `^` is
exponentiation; there is no `%` operator.
Comparisons return `Bool`. Prefer `and`, `or`, `xor`, and `not`; symbolic
`&&`, `||`, and `!` also work. Ordinary integer arithmetic checks overflow and
zero divisors.

Precedence from highest to lowest:

| Group | Forms |
|---|---|
| Grouping and access | `(expr)`, call, field, index |
| Unary operations | `-`, `not`, `!` |
| Exponentiation | `^` |
| Multiplication and division | `*`, `/`, `div`, `mod` |
| Addition and subtraction | `+`, `-` |
| Comparison | `==`, `!=`, `<`, `>`, `<=`, `>=` |
| Logical AND | `and`, `&&` |
| Logical OR and XOR | `or`, `xor`, `||` |

Exponentiation groups right: `2 ^ 3 ^ 2` means `2 ^ (3 ^ 2)`.
`-2 ^ 2` means `(-2) ^ 2`; negate the result with `-(2 ^ 2)`.
Use parentheses explicitly for multiple comparisons.

## Short-circuit evaluation

`and` skips its right operand when the left is false. `or` skips it when the left
is true. This matters for calls with side effects:

```skadi
fn probe() returns Bool {
    output("probe")
    return true
}
output(false and probe())
output(true or probe())
output(true and probe())
```

Output is `false`, `true`, then `probe` and `true`. The first two probe calls do
not run. `xor` needs both operands and is not such a guard. Do not apply this
rule to arbitrary function arguments. See [lists](lists.en.md) and
[loops](control-flow.en.md) for index and range evaluation guarantees.

## Blocks and scope

Braces group statements. A variable created inside a block is visible inside it.
Declare a variable before the block to keep its result afterward:

```skadi
new Int total = 0
if true {
    new Int step = 2
    total = total + step
}
output(total) // 2
```

`step` is unavailable afterward. Declaring a nested variable with an already
visible outer name is forbidden: Skadi does not allow shadowing.
See [modules](modules.en.md) for visibility between files.

## Data and next steps

[Text/Path](text-path.en.md), [lists](lists.en.md), and [structs](structs.en.md)
explain data creation, access, and copying. Continue with
[control flow](control-flow.en.md), then [functions and errors](functions-errors.en.md).
Read [ownership](ownership.en.md) for `view`, `edit`, and `move`.

See the [quick reference](language-quick-reference.en.md) for tables and the
[glossary](glossary.en.md) for unfamiliar terms.
