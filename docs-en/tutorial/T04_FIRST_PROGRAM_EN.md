# T04. First Program and Conversation

**Draft for educational review.**

[Course outline](OUTLINE_EN.md#t04) ·
[Concept map](CONCEPTS_EN.md) ·
[Next: T05, variables and types](T05_VARIABLES_TYPES_EN.md)

Before this lesson, Skadi is installed, `skadi doctor` confirms
the environment is ready, and your editor can save `.skd` files.
Today we will write a program that prints a message, then asks for
a name and replies to the user.

Lesson commands are the same on Windows, macOS and Ubuntu:
[running examples](RUNNING_EN.md).

<details markdown="1">
<summary>Lesson concepts and forms</summary>

**Introduced:** operations and a few operators, variables and types as an
orientation, calls, arguments, text literals, statement order;
`output`, `input`, `new Text`, CLI `quick-run`.
**Deepened:** files and launching from a terminal.
**Tags:** `#first-program #console #text #variables #expressions`.

</details>

## What Code Contains

We will encounter operations, variables, and function calls.
First, a short introduction to help us read the first program.

Operators specify actions on values:

| Form | Action | Example |
|---|---|---|
| `+` | Add numbers | `2 + 3` gives `5` |
| `-` | Subtract a number | `5 - 2` gives `3` |
| `==` | Test equality | `2 == 3` gives `false` |
| `=` | Assign a value to a variable | `age = 13` updates an already declared `age` |

T07 explains calculations in detail. For now, recognize these forms:
`=` and `==` perform different actions.

A variable stores a value under a name. Its type determines which values
fit. An age can use the whole-number type `Int`, height the fractional
type `Float`, a yes/no answer `Bool`, and a name `Text`.
`new Text name = "Petya"` creates a variable named `name` with a text value.
The next lesson explains each part of that declaration.

A function performs a particular job. Its implementation contains code,
but we can use it by name without reading that code. To call it, write its name and
parentheses. Values inside the parentheses are called arguments. For example:

- `output("Hello!")` prints text to the console.
- `input("Your name: ")` displays a question, waits for input, and returns the entered text.

A function can provide a value for further work: that is how we use the
result of `input`. Returning a value makes it available at the call's place
in the expression. We will write our own functions in T12.
For now, we use builtins.

## The First Message

Create `hello.skd` in your working folder and enter:

```skadi
output("Hello, Skadi!")
```

Quotes mark a text literal: the text `Hello, Skadi!` appears directly
in the program. The printed message does not include the quotes.
Parentheses contain the argument to `output`.

A value written directly in code is called a **literal**.
`"Hello, Skadi!"` is a text literal; T05 introduces numeric literals.

Save the file. In a terminal opened in the same working folder, run:

```sh
skadi quick-run hello.skd
```

The same command works in Linux/macOS terminals. `skadi` names the
application, `quick-run` is its command for a quick launch, and `hello.skd` is the file argument.

The program prints:

```text
Hello, Skadi!
```

The CLI also prints status lines about starting and finishing.
The output blocks in this lesson show the output of our program.

Replace the message, save the file, and run the same command again.
Run the program again to see an edit take effect.

<a id="canvas-experiment"></a>

## Experiment: A Greeting in a Window

<details markdown="1">
<summary>Try Canvas: text on a background with two lines</summary>

**Optional experiment.** Skip it entirely if you prefer:
the console program above is enough to continue.

**Currently Windows only.** Windowed Canvas implementations for macOS and
Linux (including Ubuntu) are in development but not available yet.
Continue with the console version there:
a missing window is a platform limitation, not a mistake in your program.

Create a separate file, `t04-canvas-hello.skd`. Keep the console
`hello.skd` too, so you can compare the results.

Copy the whole template. For now, treat it as a **black box**:
you do not need to explain the unfamiliar lines, `while`, `edit` or `16ms`.
We will return to them in their own topics. They are not part of T04's self-check.

Lines starting with `//` are comments for the reader:
they explain actions and are not executed as commands.

```skadi
// Prepare a 480-by-200-pixel image.
Canvas frame = canvas(480, 200)

// Create a graphics window of the same size.
Window window = windows.open("Skadi tutorial", 480, 200)

// Fill the image with a dark background.
frame.clear(Color.terminal_black)

// Draw a line to the left of the caption.
frame.line({x = 32.0, y = 100.0}, {x = 96.0, y = 100.0}, Color.terminal_cyan)

// Draw the text: for now, change only the phrase in quotes.
frame.text({x = 123.0, y = 88.0}, "Hello, Skadi!", Color.white, 3)

// Draw a line to the right of the caption.
frame.line({x = 384.0, y = 100.0}, {x = 448.0, y = 100.0}, Color.terminal_cyan)

// Keep displaying the image while the window is open.
while window.is_open() {
    window.present(edit frame)
    // Pause briefly between frames to avoid a busy loop.
    sleep(16ms)
}
```

Save and run from the file's folder:

```sh
skadi quick-run t04-canvas-hello.skd
```

A window opens with white “Hello, Skadi!” text on a dark background and
two cyan horizontal lines, one on each side. The terminal stays busy while
the window is open. Use its normal close button to finish the program.

**One change:** find the `frame.text` line and replace only
`"Hello, Skadi!"` with a short phrase such as `"Hello, world!"`.
Save, close the old window and run the command again.

This is the same kind of text literal used with `output`, but the result
is drawn in a window. Positions are fixed: a long phrase can reach the lines
or the window edge. There is no automatic layout here.

**Check:** the text changed while the background and lines stayed the same.
The experiment connects a code change to a visible image; it does not ask
you to learn the graphics API ahead of time.

[Complete file](../../examples/tutorial/t04-canvas-hello.skd).
After the experiment, return to “A Question and an Answer” below.
`input` reads from the terminal, not from inside the Canvas window.

</details>


## A Question and an Answer

Now replace `hello.skd` with:

```skadi
new Text name = input("Your name: ") on error { return 1 }

output("Hello, ", name, "!")
```

Run the file again. When `Your name: ` appears, type `Petya` and press Enter.
In an ordinary interactive terminal you will see:

```text
Your name: Petya
Hello, Petya!
```

You type the name after the question; the program prints the next line.

`on error { return 1 }` ends the program if input is unavailable or ends before
an answer. For now, use this ready-made check; a later topic explains error
handling in detail.

The statements execute in order:

1. `input` displays the question and waits for text.
2. `new Text name` stores the response under the name `name`.
3. `output` prints the greeting, stored name, and exclamation mark.

On the first line, the expression to the right of `=` runs first:
`input` returns text, then the new `Text` variable `name` receives it.

`output("Hello, ", name, "!")` has three comma-separated arguments.
They print one after another. The space after the greeting's comma is
inside `"Hello, "`: no spaces are added between arguments automatically.
After the entire message, `output` adds a newline.

## Counterexample: A Name Inside Quotes

This program runs but answers differently:

```skadi
new Text name = input("Your name: ") on error { return 1 }

output("Hello, name!")
```

With `Petya` as input, its answer is:

```text
Hello, name!
```

Inside quotes, `name` is literal text. To print the stored value,
pass the variable name as a separate argument without quotes.
A successful launch alone does not prove that a program does what you intended.

## If the Result Did Not Appear

- Save before running and check that you launched the intended file.
- If the CLI cannot find it, check the working folder and complete filename.
  `hello.skd.txt` differs from `hello.skd`.
- If the cursor stays after the question, the program is waiting for input.
  Type your answer and press Enter.
- If a code error appears, start with the reported line: check quotes,
  parentheses, and the spelling of `input`, `output`, `Text`, and `name`.

A diagnostic line number helps locate the problem. We will learn to read
diagnostics as new constructs appear.

## Try It Yourself

1. Change the question and greeting while keeping the entered name in the answer.
2. Run with two different names.
3. Rename `name` to `user_name` in both its declaration and output.
4. Predict what happens if you remove the space from `"Hello, "`, then check.

You are ready to continue when you can launch your file, receive an answer
to your input, explain quotes, and distinguish a variable name from text.

Files to compare with:
[first message](../../examples/tutorial/t04-hello.skd) and
[conversation](../../examples/tutorial/t04-greeting.skd).
Continue to [T05: variables and types](T05_VARIABLES_TYPES_EN.md).
