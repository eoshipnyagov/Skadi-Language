# T14. Foundations Project: Input, Sorting and Output

**Draft for educational review.**

[Previous: T13](T13_DECOMPOSITION_EN.md) · [Next part's plan](../SKADI_TUTORIAL_EN.md#t15)

Task: read four words, order them from shortest to longest, and print them.
Set the number of answers in code for now: converting text input to a number
comes later.

Commands are the same on Windows, macOS and Ubuntu.
[How to run examples](RUNNING_EN.md).

<details markdown="1">
<summary>Lesson concepts and forms</summary>

**Introduced:** sorting criterion, neighboring elements, swaps and repeated passes.

**Deepened:** `input`, `Text List`, `len`, indexed reads and writes,
`while`, `iterate`, functions and local variables.

**Tags:** `#practice #sorting #console`.

</details>

## Step 1. Read and Print

First keep the function, input block and final iteration in the complete file.
Skip the block starting at `new Int sweep = 0` and ending before the final
`iterate`. Enter pear, a, banana, ox, one word at a time. The program prints
them in that order. This is not sorting yet: first check that the data arrived.

## Step 2. Choose a Rule

Our criterion is word length. `is_shorter(left, right)` returns `true`
when the left word is shorter. Use words written in ASCII here:
their scalar and byte counts are equal.

The pair pear, a is out of order: a is shorter than pear. Swapping them produces
a, pear. A swap needs a temporary variable, `saved`, to preserve the first value
before overwriting it.

## Step 3. Repeat the Pass

One pass compares neighbors and swaps them when the right word is shorter.
The longest word gradually moves to the right. One pass may not be enough,
so repeat it as many times as there are elements.

| Stage | List |
|---|---|
| Before sorting | pear, a, banana, ox |
| After the first pass | a, pear, ox, banana |
| After the second | a, ox, pear, banana |

This is a simple exchange sort. It is useful for understanding the mechanism,
not for processing large datasets.

## Complete Program

Try building the solution in steps first; use this file to compare.

<details markdown="1">
<summary>Show the complete code</summary>

```skadi
fn is_shorter(Text left, Text right) returns Bool {
    return len(left) < len(right)
}

new Int count = 4

new Text List words = []

new Int entered = 0

while entered < count {
    new Text word = input("Word: ") on error { return 1 }
    words.push(word)
    entered = entered + 1
}

new Int sweep = 0

while sweep < len(words) {
    new Int index = 0
    while index + 1 < len(words) {
        if is_shorter(words[index + 1], words[index]) {
            new Text saved = words[index]
            words[index] = words[index + 1]
            words[index + 1] = saved
        }
        index = index + 1
    }
    sweep = sweep + 1
}

iterate words as word {
    output(word)
}
```

</details>

Save as `t14-sort.skd` and run:

```sh
skadi quick-run t14-sort.skd
```

After four `Word: ` prompts, the result for pear, a, banana, ox is:

```text
a
ox
pear
banana
```

## Counterexample: Lose a Value During a Swap

Remove `saved` and first overwrite the left position with the right word.
The old left word is lost. The next assignment receives the already modified
value: two identical words replace the original pair. Try pear and a,
then restore the working swap.

Do not replace `index + 1 < len(words)` with `index < len(words)` either:
we read the right neighbor, and the last element has no such neighbor.

## Test the Solution

| Input | Expected order |
|---|---|
| a, ox, pear, banana | Already sorted: unchanged |
| banana, pear, ox, a | a, ox, pear, banana |
| cat, dog, a, ox | a, ox, cat, dog |
| Empty line, a, ox, pear | Empty line stays first |

Set `count = 0`: there should be no prompts or result lines.

<details markdown="1">
<summary>Why equal lengths do not swap</summary>

The comparison uses strict `<`. Equal-length words do not swap, so their
original relative order is preserved. This is called sort stability.
`len` counts Unicode scalars and `byte_len` counts UTF-8 bytes; visible
characters (combining marks, emoji) can span several scalars, so we do not
present this as sorting by visible-character count.

</details>

## Try It

1. Change the word count and check that no words are lost.
2. Sort longest first by changing the comparison rule.
3. Explain each loop and the temporary variable.
4. Choose two more datasets that would expose a mistake.

**Self-check:** combine input, processing and output, explain a swap,
check boundaries and distinguish running successfully from working correctly.

[Complete file](../../examples/tutorial/t14-sort.skd).
The next part covers structures, methods and more expressive types.
