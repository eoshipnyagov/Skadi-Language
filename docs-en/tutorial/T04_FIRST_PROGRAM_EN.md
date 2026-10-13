# T04. First Program and Conversation

**Draft for educational review.**

[Course outline](OUTLINE_EN.md#t04-first-program-and-conversation) ·
[Concept map](CONCEPTS_EN.md) ·
[Next: T05, variables and types](T05_VARIABLES_TYPES_EN.md)

Before this lesson, Skadi is installed, `skadi-cli doctor` confirms
the environment is ready, and your editor can save `.skd` files.
Today we will write a program that prints a message, then asks for
a name and replies to the user.

**Introduced:** operations and a few operators, variables and types as an
orientation, calls, arguments, text literals, statement order;
`output`, `input`, `new Text`, CLI `quick-run`.
**Deepened:** files and launching from a terminal.
**Tags:** `#first-program #console #text #variables #expressions`.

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

A function performs a particular job. To call it, write its name and
parentheses. Values inside the parentheses are called arguments. For example:

- `output("Hello!")` prints text to the console.
- `input("Your name: ")` displays a question, waits for input, and returns the entered text.

A function can provide a value for further work: that is how we use the
result of `input`. We will write our own functions in T12.
For now, we use builtins.

## The First Message

Create `hello.skd` in your working folder and enter:

```skadi
output("Hello, Skadi!")
```

Quotes mark a text literal: the text `Hello, Skadi!` appears directly
in the program. The printed message does not include the quotes.
Parentheses contain the argument to `output`.

Save the file. In a terminal opened in the same working folder, run:

```powershell
skadi-cli quick-run hello.skd
```

The same command works in Linux/macOS terminals. `skadi-cli` names the
application, `quick-run` is its command, and `hello.skd` is the file argument.

The program prints:

```text
Hello, Skadi!
```

The CLI also prints status lines about starting and finishing.
The output blocks in this lesson show the output of our program.

Replace the message, save the file, and run the same command again.
Run the program again to see an edit take effect.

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
