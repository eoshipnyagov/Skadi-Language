# T08. Conditions and if

**Review draft.**
[Previous: T07](T07_EXPRESSIONS_EN.md) · [Next: T09](T09_WHILE_EN.md)

**Task:** print different answers when a budget is sufficient and insufficient.
[Running on Windows, macOS, and Ubuntu](RUNNING_EN.md).

<details markdown="1">
<summary>Concepts and Tags</summary>

**Introduced:** condition, branch, block; `if/else`, `and/or/not`.
**Deepened:** `Bool` and comparison.
**Tags:** `#conditions #branching #logic`.

</details>

## Select an Action

Save as `t08-conditions.skd`:

```skadi
new Int budget = 50

new Int price = 50

if budget >= price {
    output("Enough")
} else {
    output("Not enough")
}
```

Run `skadi quick-run t08-conditions.skd`.
It prints `Enough`.

The expression after `if` must produce `Bool`.
`true` executes the first brace-delimited block;
`false` executes `else`. Price equals budget here,
so `>=` produces `true`.

Change the price to `51` and run again. Expect `Not enough`.

## Counterexample: A Boundary Mistake

Replace `>=` with `>` and restore price `50`.
The program reports insufficient money: strict "greater" excludes equality.
A test exactly at the boundary reveals this mistake.

## Combine Checks

- `and`: both conditions must hold.
- `or`: at least one must hold.
- `not`: reverses `true` and `false`.

`budget >= price and price > 0` checks sufficient money and positive price.
`not (budget >= price)` checks the opposite case.
Parentheses make the negated condition clear.

<details markdown="1">
<summary>One Choice Versus Independent Checks</summary>

`if/else` selects one of two branches.
Two separate `if` blocks check conditions independently;
both can execute. Choose according to the task.

</details>

## Try It Yourself

Test prices `49`, `50`, `51` with budget `50`.
Then require a positive price. Write the expected answer before each run.

Continue when you can explain a condition, choose the intended boundary,
and test both branches.
[Complete example](../../examples/tutorial/t08-conditions.skd).
