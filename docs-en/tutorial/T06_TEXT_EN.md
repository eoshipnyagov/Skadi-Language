# T06. Working with Text

**Review draft.**
[Previous: T05](T05_VARIABLES_TYPES_EN.md) · [Next: T07](T07_EXPRESSIONS_EN.md)

**Task:** build and store a message from an entered name.
The example is shared by Windows, macOS, and Ubuntu:
[running reminder](RUNNING_EN.md).

<details markdown="1">
<summary>Concepts and Tags</summary>

**Introduced:** length, joining, search; `len`, `concat`, `contains`.
**Deepened:** `Text`, literals, input, returned values.
**Tags:** `#text #console #encoding`.

</details>

## Obtain a Result First

Save as `t06-text.skd`:

```skadi
new Text name = input("Your name: ") on error { return 1 }

new Text greeting = concat("Hello, ", name)

output(greeting)

output(len(name))

output(contains(greeting, "Petya"))
```

Run `skadi quick-run t06-text.skd` and enter `Petya`.
After the question, the program prints:

```text
Hello, Petya
5
true
```

## What the Three Functions Do

| Call | Result |
|---|---|
| `concat("Hello, ", name)` | New `Text` stored in `greeting` |
| `len(name)` | Text length as `Int` |
| `contains(greeting, "Petya")` | `Bool`: whether the fragment exists |

T04 used `output("Hello, ", name)` to print two parts immediately.
`concat` creates a text value you can store and reuse.
Neither function adds spaces; the required space is inside `"Hello, "`.

## Counterexample: Length Is Not Always Letter Count

A separate small program:

```skadi
output(len("Петя"), " | ", byte_len("Петя"))
```

It prints `4 | 8`. `len(Text)` counts Unicode scalars — four for `Петя`.
`byte_len(Text)` counts UTF-8 bytes — two per Cyrillic letter.
For `Petya` both are `5`. Do not use `len` as a universal visible-character
count: some characters span several scalars.

<details markdown="1">
<summary>A Little More About Text</summary>

Search is case-sensitive: `"Petya"` and `"petya"` differ.
`find` locates a fragment and `slice` extracts part of text.
Their indices count scalars; text-processing tasks will need these details.

</details>

## Try It Yourself

1. Enter another name and predict the length and search result.
2. Store another message with `concat` and print it twice.
3. Remove the space in the first part and explain the result.

Continue when you can distinguish creating text from printing it
and explain all three output lines.
[Complete example](../../examples/tutorial/t06-text.skd).
