# T05. Variables and Four Basic Types

**Draft for educational review.**

[Previous: T04](T04_FIRST_PROGRAM_EN.md) ·
[Course outline](OUTLINE_EN.md#t05) ·
[Concept map](CONCEPTS_EN.md)

In T04 we stored an entered name in the variable `name`. Now we will
create variables for different data and update their values.
After this lesson, you can select one of four basic types and explain
declaration versus assignment.

Commands are the same on Windows, macOS and Ubuntu:
[running examples](RUNNING_EN.md).

<details markdown="1">
<summary>Lesson concepts and forms</summary>

**First detailed explanation:** name, value, type, literal, declaration,
assignment; `new`, `Int`, `Float`, `Bool`, `Text`, `true/false`, `=`.
**Deepened:** T04's brief introduction to variables, types, and printing values.
**Tags:** `#variables #types #literals`.

</details>

## Name, Type, and Value

Consider the declaration:

`new Int age = 13`

| Part | Meaning |
|---|---|
| `new` | Declare a new variable |
| `Int` | Its type is a whole number |
| `age` | Its name |
| `= 13` | Its initial value is the number `13` |

`age` stores `13`. To use that value in another statement, write
`age` without quotes: `output(age)` prints `13`.
`output("age")` prints the text `age`.

A value written directly in code is called a literal:
`13` is a numeric literal and `"Petya"` is a text literal.

## Four Types for Your First Programs

| Type | Data it holds | Literal |
|---|---|---|
| `Int` | A whole number, such as an age or count | `13` |
| `Float` | A fractional number, such as height in meters | `1.65` |
| `Bool` | A boolean: yes or no | `true` or `false` |
| `Text` | Text, such as a name or message | `"Petya"` |

Fractional numbers use a decimal point. `true` and `false` are lowercase;
type names use the spelling in the table. `Bool` will later support conditions.
For now, we can store and print it.

Create `values.skd`:

```skadi
new Int age = 13

new Float height = 1.65

new Bool likes_games = true

new Text name = "Petya"

output("Name: ", name)

output("Age: ", age)

output("Height: ", height)

output("Likes games: ", likes_games)
```

Run from the folder containing the file:

```sh
skadi quick-run values.skd
```

The program prints:

```text
Name: Petya
Age: 13
Height: 1.650000
Likes games: true
```

Current `Float` output prints six digits after the decimal point.
That is the output format; `1.65` remains a valid spelling in code.

Each value has a role. Using `Text` for `name` expresses that it is text.
Using `Int` for `age` expects a whole number.
Types help detect mistakes before execution.

## Updating a Value

The initial declaration needs `new`. To update an existing variable,
use its name and `=`:

```skadi
new Int age = 13

output("Before: ", age)

age = 14

output("After: ", age)
```

Save this example as `update.skd` and run:

```sh
skadi quick-run update.skd
```

Result:

```text
Before: 13
After: 14
```

There is one variable named `age`. It holds `13`, then `14`.
Assignment changes neither its name nor its type.

## Counterexample: Text Instead of a Number

This example deliberately contains an error:

```skadi
new Int age = "13"

output(age)
```

`"13"` is quoted, so it has type `Text`. We are trying to store text
where `Int` was declared. Validation reports a semantic type mismatch;
the program does not start. Here the numeric age requires `13` without quotes.

The key part of the actual diagnostic:

```text
[SC-SEM-020] type mismatch in declaration 'age': cannot assign Text to Int.
```

It names the variable `age` and both incompatible types.

`"13"` is valid text when a text representation is what you need.
Choose a type according to how the data will be used, not just the
characters that appear on screen.

## Counterexample: Declaring Again Instead of Updating

This is another intentional error:

```skadi
new Int age = 13

new Int age = 14

output(age)
```

The second declaration introduces `age` again where it already exists.
The compiler reports a redeclaration. The intended second statement is
`age = 14`: update the variable that was created earlier.

The key part of the diagnostic:

```text
[SC-SEM-010] redeclaration in same scope: 'age' is already defined.
```

It says that `age` already exists. T13 explains scope in detail; here,
both declarations are in the same part of the program.

## Names Help Readers

Choose names such as `age`, `name`, `height`, and `likes_games`.
They explain what each value represents. Use an underscore in a name
where a space would otherwise be needed.

Names are case-sensitive: `name` and `Name` differ.
When renaming a variable, update its uses too.
`a`, `b`, and `c` are legal names, but in a description of a person
they force the reader to work out what every value means.

## Input Is Still Text

T04 used `new Text name = input("Your name: ") on error { return 1 }`.
`input` returns `Text`. Even if a user types `13`, the response is text.

Replacing `Text` with `Int` does not turn text input into a number.
Parsing requires a separate solution. In our first exercises, numeric
values are written in code and text is read with `input`.

## Try It Yourself

1. Change the name, age, height, and preference in `values.skd`.
2. Add and print a variable for the number of favorite games.
3. Print a variable's value before and after assignment.
4. Explain which data you would store as `Text`, `Int`, `Float`, and `Bool`.
5. Run both invalid examples separately. Locate the name, type, or line
   in the diagnostic that explains the cause.

You are ready to continue when you can declare a variable, choose a basic type,
update without redeclaring, and explain why `13` differs from `"13"`.

Files to compare with:
[four types](../../examples/tutorial/t05-values.skd) and
[assignment](../../examples/tutorial/t05-update.skd).
Next: [T06 — working with text](T06_TEXT_EN.md).
