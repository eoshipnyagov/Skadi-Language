# T10. Lists and Indices

**Draft for educational review.**

[Previous: T09](T09_WHILE_EN.md) · [Next: T11](T11_ITERATE_EN.md)

Task: keep names together, add new ones, and change an individual name. Use one list instead of `name1`, `name2`, `name3`.

Commands are the same on Windows, macOS and Ubuntu.
[How to run examples](RUNNING_EN.md).

<details markdown="1">
<summary>Lesson concepts and forms</summary>

**Introduced:** Collection, element, zero-based index; `Text List`, `[]`, `push`, indexed reads and assignment.

**Deepened:** Types, assignment, `len`, `while`.

**Tags:** `#lists #indexing #loops`.

</details>

## Run the Example

```skadi
new Text List names = ["Petya", "Anna"]

names.push("Max")

names[1] = "Maria"

new Int index = 0

while index < len(names) {
    output(names[index])
    index = index + 1
}
```

Save as `t10-lists.skd` and run:

```sh
skadi quick-run t10-lists.skd
```

Program output (excluding CLI status messages):

```text
Petya
Maria
Max
```

## What an Index Means

| Form | Meaning |
|---|---|
| `names[0]` | First name |
| `names[1]` | Second name |
| `len(names)` | Element count: 3 here |
| `names.push("Max")` | Append an element |
| `names[1] = "Maria"` | Replace the second element without growing the list |

An index is a position, not the name itself. The last valid index is
`len(names) - 1`. The loop checks `index < len(names)`.

## Counterexample: Start at One

Change the initial `index` to `1`. The program skips Petya: Skadi starts
counting at zero. Using `index <= len(names)` is also wrong: it allows an
access past the end. Do not rely on such accesses producing a safe result;
check the boundary before reading or writing.

<details markdown="1">
<summary>Empty lists and limitations</summary>

`new Text List names = []` creates an empty list. Its length is zero,
so this loop does not run. Its element type is still `Text`: a number cannot
be added as a name. Removal with `pop` comes later, with error handling.

</details>

## Try It

1. Append another name with `push`.
2. Change the first name by index.
3. Try an empty list.

**Self-check:** distinguish appending from replacement and name the indices
of a three-element list.

[Complete file](../../examples/tutorial/t10-lists.skd).

