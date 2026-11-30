# T12. Functions

**Draft for educational review.**

[Previous: T11](T11_ITERATE_EN.md) · [Next: T13](T13_DECOMPOSITION_EN.md)

Task: calculate several purchase costs with one rule. Copies of an expression can drift apart when edited. Name the calculation and call it.

Commands are the same on Windows, macOS and Ubuntu.
[How to run examples](RUNNING_EN.md).

<details markdown="1">
<summary>Lesson concepts and forms</summary>

**Introduced:** User-defined function, parameter, result; `fn`, `returns`, `return`.

**Deepened:** Calls, arguments, numeric types.

**Tags:** `#functions #parameters #results`.

</details>

## Run the Example

```skadi
fn cost(Int quantity, Int price) returns Int {
    return quantity * price
}

new Int first = cost(3, 20)

new Int second = cost(2, 15)

output(first)

output(second)
```

Save as `t12-functions.skd` and run:

```sh
skadi quick-run t12-functions.skd
```

Program output (excluding CLI status messages):

```text
60
30
```

## Definition and Call

| Form | Role |
|---|---|
| `fn cost` | Define a function named cost |
| `Int quantity, Int price` | Parameters: names and types of input data |
| `returns Int` | Promise an integer result |
| `return quantity * price` | Calculate the result and finish this call |
| `cost(3, 20)` | Call with arguments 3 and 20 |

Parameters describe the inputs in a definition; arguments supply actual
values in a call. Defining the function does not print anything.

## Counterexample: Print Instead of Return

Replacing `return quantity * price` with `output(quantity * price)`
prints the number but does not return the calculated result to the caller.
In the current implementation, an ordinary function can finish this way
without a compilation error: this example stores 0, not the cost.
A successful build does not replace checking the result. Restore `return`
to store the calculated cost or use it in further calculations.

<details markdown="1">
<summary>Why return when you can print?</summary>

You can add delivery to `cost(3, 20)` or compare it with a budget.
The program cannot use a printed line that way. A calculation function
returns a number; its caller decides whether to print it.

</details>

## Try It

1. Add a third call with different arguments.
2. Add delivery: add 5 to the call's result without changing the function.
3. Write a function returning the sum of two numbers.

**Self-check:** distinguish definition from call, parameter from argument,
and returning from printing.

[Complete file](../../examples/tutorial/t12-functions.skd).
