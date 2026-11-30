# T11. Iteration with iterate as

**Draft for educational review.**

[Previous: T10](T10_LISTS_EN.md) · [Next: T12](T12_FUNCTIONS_EN.md)

Task: print every number and calculate their sum. T10 needed an explicit index. When you need the elements themselves, remove that bookkeeping.

Commands are the same on Windows, macOS and Ubuntu.
[How to run examples](RUNNING_EN.md).

<details markdown="1">
<summary>Lesson concepts and forms</summary>

**Introduced:** Element iteration; `iterate ... as ...`, the current element's name.

**Deepened:** Lists, assignment, and accumulating a result.

**Tags:** `#iteration #lists`.

</details>

## Run the Example

```skadi
new Int List values = [2, 4, 6]

new Int total = 0

iterate values as value {
    output(value)
    total = total + value
}

output("Total: ", total)
```

Save as `t11-iterate.skd` and run:

```sh
skadi quick-run t11-iterate.skd
```

Program output (excluding CLI status messages):

```text
2
4
6
Total: 12
```

## Read the Iteration

`iterate values as value` means “iterate values, naming the current element
value.” Inside the block, `value` is 2, then 4, then 6.
There is no index to increment.

| Element | `total` after addition |
|---|---:|
| 2 | 2 |
| 4 | 6 |
| 6 | 12 |

## Counterexample: Only the Last Value

Replace `total = total + value` with `total = value`. The result becomes 6,
not 12: every step replaces the previous result instead of accumulating it.

<details markdown="1">
<summary>When to keep while</summary>

Replacing a specific element needs an index, for example `values[1] = 10`.
Indices also help compare neighbors during sorting. `iterate` does not
replace every loop. Do not change the size of the list being iterated
in this lesson.

</details>

## Try It

1. Add 8 to the list; predict the sum before running.
2. Use an empty list. Why is the result 0?
3. Rewrite T10's name printing using `iterate`.

**Self-check:** explain when you need an index and when an element is enough.

[Complete file](../../examples/tutorial/t11-iterate.skd).

