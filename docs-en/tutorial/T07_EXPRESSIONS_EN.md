# T07. Expressions and Operations

**Review draft.**
[Previous: T06](T06_TEXT_EN.md) · [Next: T08](T08_CONDITIONS_EN.md)

**Task:** calculate a purchase total and compare it with a known number.
[Running on Windows, macOS, and Ubuntu](RUNNING_EN.md) uses the same command.

<details markdown="1">
<summary>Concepts and Tags</summary>

**First detailed explanation:** expressions, precedence, parentheses, arithmetic, comparisons.
**Deepened:** assignment and numeric types.
**Tags:** `#expressions #arithmetic #comparison`.

</details>

## A Calculation Produces a Value

Save as `t07-expressions.skd`:

```skadi
new Int quantity = 3

new Int price = 20

new Int total = quantity * price + 5

output(total)

output(total == 65)
```

Run `skadi quick-run t07-expressions.skd`:

```text
65
true
```

`quantity * price + 5` is an expression. Its value is assigned to `total`.
`total == 65` is another expression; its comparison produces `Bool`.

Arithmetic includes `+`, `-`, `*`, and `/`.
Operand types matter when calculating.

## Parentheses Change the Order

Separate program `t07-precedence.skd`:

```skadi
output(2 + 3 * 4)

output((2 + 3) * 4)
```

It prints `14` and `20`. Multiplication precedes addition in the first line.
The second calculates the parenthesized sum first.

**Counterexample:** intending to add before multiplying but writing the first
form. The program runs and produces an unintended result.

## Comparisons

| Form | Check |
|---|---|
| `==`, `!=` | Equal, unequal |
| `<`, `>` | Less, greater |
| `<=`, `>=` | Less or equal, greater or equal |

`total = 65` assigns a value. `total == 65` tests it.
The next chapter uses a test result to select an action.

<details markdown="1">
<summary>Whole Quotient and Remainder: div and mod</summary>

Separate program `t07-division.skd`:

```skadi
output(17 div 5)

output(17 mod 5)
```

It prints `3` and `2`: three complete groups of five, with two remaining.
Both operations here use integers. Division by zero is a runtime error,
not an acceptable result.

</details>

## Try It Yourself

Change the quantity or price. Calculate the expected result before running.
Write a comparison for "total at most 100". Explain why assigning with
`=` cannot be replaced by `==`.

Complete examples:
[purchase](../../examples/tutorial/t07-expressions.skd),
[parentheses](../../examples/tutorial/t07-precedence.skd),
[integer division](../../examples/tutorial/t07-division.skd).
