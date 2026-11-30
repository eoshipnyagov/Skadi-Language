# T13. Decomposition and Scope

**Draft for educational review.**

[Previous: T12](T12_FUNCTIONS_EN.md) · [Next: T14](T14_SORT_EN.md)

Task: separate creating a greeting from talking to the user. Test the function with a known name without typing it every time.

Commands are the same on Windows, macOS and Ubuntu.
[How to run examples](RUNNING_EN.md).

<details markdown="1">
<summary>Lesson concepts and forms</summary>

**Introduced:** Decomposition, function responsibility, local variable, scope.

**Deepened:** Parameters, return values, functions and blocks.

**Tags:** `#decomposition #scope #functions`.

</details>

## Run the Example

```skadi
fn greeting(Text name) returns Text {
    new Text result = concat("Hello, ", name)
    return result
}

new Text name = input("Your name: ") on error { return 1 }

output(greeting(name))
```

Save as `t13-decomposition.skd` and run:

```sh
skadi quick-run t13-decomposition.skd
```

Program output (excluding CLI status messages):

```text
Hello, Petya!
```

Enter `Petya` when the program asks for a name.

## Divide by Responsibility

The main code handles input and output. `greeting` only builds text:
you can call `greeting("Anna")` without asking the user. This is decomposition:
breaking a task into meaningful parts.

The parameter `name` inside the function and the outer variable `name`
belong to different scopes. The function receives the argument's value.
The local `result` is available inside the function; the returned value leaves
it, not the variable itself.

## Counterexample: Use a Local Name Outside

Append `output(result)` to the program. The compiler rejects it:
that name does not exist outside `greeting`. Store the call's result in your
own variable or pass it directly to `output`, as this example does.

<details markdown="1">
<summary>How to choose function boundaries</summary>

Describe a good function with one job: “builds a greeting” or “calculates cost.”
Do not split every line into its own function. If a function asks for a name,
calculates cost and prints a report, changing one part becomes harder.
Split where a separate task or repetition appears. A block's local variable
is also unavailable beyond its boundary.

</details>

## Try It

1. Change the greeting inside the function without changing input and output.
2. Temporarily replace `input` with a text literal for a quick test.
3. Explain what the function receives and returns.

**Self-check:** name the function's responsibility and explain why its
local name is unavailable outside.

[Complete file](../../examples/tutorial/t13-decomposition.skd).

