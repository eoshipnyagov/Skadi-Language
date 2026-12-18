# Tutorial: T01–T14 Outline

**Draft for educational review.** This is the short lesson outline;
[full T01–T14 drafts](README_EN.md) are available separately, except T03.
T03 is temporarily deferred pending installer work.

[Learning plan](../SKADI_TUTORIAL_EN.md) ·
[Concept map](CONCEPTS_EN.md) ·
[Full T04](T04_FIRST_PROGRAM_EN.md) ·
[Full T05](T05_VARIABLES_TYPES_EN.md)

Every lesson centers on a task. A counterexample shows an observable
consequence: an error, a different result, or more complicated working code.
"Forms" may refer to syntax, types, builtins, or CLI commands;
the lesson explains their roles.

## T01. Where Skadi Fits

- **Before:** no programming experience required.
- **Goal:** understand why we write code, the role of a language, and the role of AI.
- **Introduced:** program, source code, language, compilation, execution. No language forms yet.
- **Deepened:** no prerequisites. Tags: `#orientation #language #ai`.
- **Example:** one task, such as processing sensor readings, with different implementation paths; show "Skadi text → C → executable" without compiler internals.
- **Counterexample:** treating a convincing AI answer as a verified program; distinguish an explanation from an observed result.
- **Exercise and outcome:** explain what the person writes, what the compiler checks, and what remains to check after running.
- **Boundary:** language families help orientation; avoid an extensive history or claims that one language is best.

## T02. Commands, Flags, Arguments, and Directories

- **Before:** T01; the reader can open regular applications.
- **Goal:** launch a program from a terminal and understand where it looks for files.
- **Introduced:** terminal, working directory, path, command, flag, argument. Forms: shell `cd`, directory listing; `ipconfig` as an optional Windows example.
- **Deepened:** launching programs. Tags: `#terminal #commands #paths`.
- **Example:** inspect a folder and enter the learning directory; identify the command name, option, and argument in a short safe example.
- **Counterexample:** looking for a file in the wrong folder or splitting a path containing spaces into two arguments; explain and correct the failure.
- **Exercise and outcome:** enter another folder and return; identify command parts and distinguish program text from its launch command.
- **Boundary:** separate PowerShell and Linux/macOS examples; defer exit codes, redirection, and scripts.

## T03. Installation and Editor

- **Before:** T02.
- **Goal:** prepare a working place to write and run Skadi.
- **Introduced:** code editor, file extension, installation. Forms: CLI `doctor`.
- **Deepened:** working directory and commands. Tags: `#setup #editor #cli`.
- **Example:** install Skadi, open an editor, run `skadi doctor`; optionally launch a bundled teaching file.
- **Counterexample:** `hello.skd.txt` or a CLI unavailable in a new terminal; show a specific fix.
- **Exercise and outcome:** confirm the CLI is available and the editor saves a real `.skd` file.
- **Boundary:** beginners need not learn C toolchain setup. Compiler installation and bundling the teaching file still need to be resolved before publication.

<a id="t04"></a>

## T04. First Program and Conversation

- **Before:** T03, working CLI, successful environment check.
- **Goal:** edit a file, run it, and get a response to your own input.
- **Introduced:** brief orientation to operators (`+ - = ==`), variables, and `Int/Float/Bool/Text`; call, argument, text literal, statement order; `output/input`, CLI `quick-run`, and `new Text`.
- **Deepened:** files and launching. Tags: `#first-program #console #text #variables #expressions`.
- **Example:** start with `output("Hello, Skadi!")`, then ask for a name and greet the person.
- **Counterexample:** `output("Hello, name!")` prints the word `name` rather than the entered value.
- **Exercise and outcome:** change the question and response; run with two inputs and observe corresponding results.
- **Boundary:** explain the declaration in T05. Full draft: [T04](T04_FIRST_PROGRAM_EN.md).

<a id="t05"></a>

## T05. Variables and Four Basic Types

- **Before:** T04.
- **Goal:** deliberately store and change different values.
- **First detailed explanation:** declaration, assignment, numeric and boolean literals; `true/false`.
- **Deepened:** name, value, type, `new`, `Int/Float/Bool/Text`, `=`, and output. Tags: `#variables #types #literals`.
- **Example:** describe a person with four values, then update their age using assignment.
- **Counterexample:** `new Int age = "13"` confuses a number with text; another `new` does not replace assignment.
- **Exercise and outcome:** choose types for new data, update an existing variable, and explain `13` versus `"13"`.
- **Boundary:** defer inference, `constant`, scope, and numeric conversions. Full draft: [T05](T05_VARIABLES_TYPES_EN.md).

## T06. Working with Text

- **Before:** T05.
- **Goal:** receive and construct a text result.
- **Introduced:** text length and search; `len`, `concat`, `contains`, `byte_len`. Briefly explain `len` (Unicode scalars) vs `byte_len` (bytes).
- **Deepened:** `Text`, literals, console I/O. Tags: `#text #console #encoding`.
- **Example:** read a name, store a complete greeting with `concat`, and print it, its length, and a search result.
- **Counterexample:** taking `len` as a visible-character count; contrast scalars (`len`), bytes (`byte_len`), and visible characters.
- **Exercise and outcome:** join two strings and explain constructing text versus printing several arguments.
- **Boundary:** defer Unicode algorithms, numeric parsing, and memory management.

## T07. Expressions and Operations

- **Before:** T05–T06.
- **Goal:** compute and compare values, understanding evaluation order.
- **Introduced:** expression and precedence; `* /`, `div/mod`, `!= < > <= >=`, parentheses.
- **Deepened:** arithmetic and comparison orientation (`+ - ==`), assignment, and numeric types. Tags: `#expressions #arithmetic #comparison`.
- **Example:** calculate a purchase total and print a `Bool` showing whether it fits the budget.
- **Counterexample:** misplaced parentheses change the result; `=` does not test equality.
- **Exercise and outcome:** predict two expression results, then run to check them; write the intended comparison.
- **Boundary:** no bit operations. Division by zero is a runtime error, not an `on error` lesson.

## T08. Conditions and if

- **Before:** T07.
- **Goal:** select an action from a condition.
- **Introduced:** condition, branch, block; `if/else`, `and/or/not`.
- **Deepened:** comparisons and `Bool`. Tags: `#conditions #branching #logic`.
- **Example:** check whether a purchase fits the budget and print the appropriate response.
- **Counterexample:** the wrong comparison changes the answer at equality; independent `if` blocks may execute several actions.
- **Exercise and outcome:** test below, at, and above a boundary; combine two checks.
- **Boundary:** defer `when/is`, `label`, `tag`, and complex nesting.

## T09. Repetition with while

- **Before:** T08.
- **Goal:** repeat an action the intended number of times and terminate.
- **Introduced:** loop, counter, termination condition; `while`.
- **Deepened:** updating a variable, conditions and blocks. Tags: `#loops #termination`.
- **Example:** print numbers from 1 to a configured limit.
- **Counterexample:** an unchanged counter prevents termination; explain Ctrl+C and provide a way to interrupt this example.
- **Exercise and outcome:** change the range; explain zero repetitions.
- **Boundary:** defer `loop`, `break`, `continue`, and collection traversal.

## T10. Lists and Indices

- **Before:** T09.
- **Goal:** store several values of the same type and access an element.
- **Introduced:** collection, element, zero-based index; `ElementType List`, `[]`, `push`.
- **Deepened:** `len`, `while`, types and assignment. Tags: `#lists #indexing #loops`.
- **Example:** collect responses in a `Text List`, print by index, and change one element.
- **Counterexample:** `name1/name2/name3` scales poorly; `index <= len(values)` accesses beyond the end.
- **Exercise and outcome:** append, update, and traverse exactly the existing elements.
- **Boundary:** an out-of-range index currently does not guarantee a diagnostic; do not teach readers to expect one. Defer fallible `pop`.

## T11. Traversal with iterate as

- **Before:** T10.
- **Goal:** simplify traversal when the element, rather than the index, is needed.
- **Introduced:** `iterate ... as ...` and the current element name.
- **Deepened:** collection, element versus index. Tags: `#iteration #lists`.
- **Example:** rewrite T10 printing with `iterate values as value`.
- **Counterexample:** a missing counter increment breaks termination; assigning a scalar iteration name is not an indexed list update.
- **Exercise and outcome:** print each element once and explain why sorting still needs indices.
- **Boundary:** do not promise that `iterate` replaces every loop.

## T12. Functions

- **Before:** T11.
- **Goal:** name a repeated action and obtain a calculated result.
- **Introduced:** user-defined function, parameter, result; `fn`, `returns`, `return`.
- **Deepened:** calls, arguments and types. Tags: `#functions #parameters #results`.
- **Example:** move a repeated cost calculation into a function with numeric parameters.
- **Counterexample:** copied calculations diverge after an edit; printing inside a function does not replace returning the required value.
- **Exercise and outcome:** write a function, call it with two inputs, and use both results.
- **Boundary:** defer recursion, methods, `danger`, and borrowing.

## T13. Decomposition and Scope

- **Before:** T12.
- **Goal:** divide a program by responsibility and pass required data explicitly.
- **Introduced:** function responsibility, local variable, basic scope.
- **Deepened:** parameters and results. Tags: `#decomposition #scope #functions`.
- **Example:** separate questions, calculation, and output; provide required values as parameters.
- **Counterexample:** a single function mixes everything; using its local variable outside it fails validation.
- **Exercise and outcome:** change output without changing calculation; explain the chosen function boundaries.
- **Boundary:** avoid making a separate function for every line. Modules and export visibility come later.

## T14. Foundations Capstone: Input, Sorting, Output

- **Before:** T04–T13.
- **Goal:** independently combine the learned tools.
- **Introduced:** sorting criterion, neighboring comparisons and element swaps.
- **Deepened:** input, `Text List`, `len`, indexed updates, loops and functions. Tags: `#practice #sorting #console`.
- **Example:** use a fixed-in-code response count, read ASCII words, sort by length, and print. The comparison helper accepts two `Text` values; indexed swaps stay in the main code because list ownership has not been taught.
- **Counterexample:** printing the original list is mistaken for sorting; updating only one side of a swap loses data; compare with a monolithic solution.
- **Exercise and outcome:** test different lengths, equal lengths, an empty response, and zero responses; then reverse sorting order.
- **Boundary:** record parsing, numeric input, a standard `sort`, structs, modules, and passing a list for editing are not assumed available tools in this block.

The next part starts with [structs and methods](../SKADI_TUTORIAL_EN.md#t15).
