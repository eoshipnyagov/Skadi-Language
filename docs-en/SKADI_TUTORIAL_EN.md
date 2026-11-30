# Skadi Tutorial: Learning Path

The tutorial is a guided path from a first encounter with a command line to
a multi-module program. This page is a **chapter plan**, not a completed
tutorial: the lessons, exercises, and final project will be added in stages.
**Status: draft for discussion. Chapter contents, order, and numbers are not
yet approved.**
The technical baseline is the Skadi 1.2 line; the currently published release
candidate is `v1.2.0-rc.4`.

The reference answers "what forms exist?" The tutorial should answer "how do
I build a working program and understand its behavior?" No prior programming
experience is required.

## Materials for Review

- [Learning path and full T01–T14 drafts, except T03](tutorial/README_EN.md).
- [Technical notes before publication](tutorial/REVIEW_NOTES_EN.md).
- [Concepts, language forms, and tags for all topics](tutorial/CONCEPTS_EN.md).
- [T01–T14 outline](tutorial/OUTLINE_EN.md).
- [Full T04: first program and conversation](tutorial/T04_FIRST_PROGRAM_EN.md).
- [Full T05: variables and types](tutorial/T05_VARIABLES_TYPES_EN.md).

T01–T14 have discussion drafts, except T03: installation is being prepared
separately. Later topics remain a plan. The main route targets readers aged
16–24: short steps, quick results and checks after changes. Additional details
use expandable blocks. Foundation examples are the same on Windows, macOS
and Ubuntu; terminal differences are in the [running guide](tutorial/RUNNING_EN.md).

## How each lesson will work

- One concrete objective and a small working example.
- Concepts, forms, and tags: what is introduced and what is substantially
  deepened. Identify keywords, types, builtins, and CLI commands by their
  roles instead of treating them all as keywords.
- `skadi` commands, expected output, and an explanation of what happened.
- An exercise, a typical mistake, and a way to read the resulting diagnostic.
- An example and a counterexample: what becomes harder or fails without the
  new technique. A counterexample need not be invalid syntax; if it is
  intentionally wrong, show the actual diagnostic rather than an invented one.
- A short self-check: what can the reader now do without instructions?
- An explicit note if an exercise requires Windows, a C toolchain, or a
feature that has not yet been implemented.

Where useful, a lesson first presents a practical problem and a simple
solution using familiar tools. It introduces a new language form only after
the reader understands what that form makes easier. New ideas should arrive
in small steps; systems topics should not obstruct the first working programs.

An AI assistant can help throughout the path, but generated code is not
considered correct until it passes `check`, `build`, and a behavior
check. The tutorial will teach readers to constrain AI to the real language,
inspect its mistakes, and explain their own code rather than copy an answer.

## Experimental Visual Learning Path

<details markdown="1">
<summary>Canvas throughout the tutorial: another way to see the result</summary>

Try Canvas as a recurring tutorial feature, not only as a late topic.
This is an **experimental teaching approach**, not a mandatory second course.

The main path stays self-contained. Hide visual variants in expandable blocks:
they must not interrupt lessons or require early knowledge of structs,
borrowing or a window loop.

Start with a ready-made black box: “save everything, change this line,
observe the result.” Separate the editable part from setup explained later.
Setup code is not part of the self-check or the list of learned concepts.

| Topics | Possible demonstration | Status |
|---|---|---|
| T04 | A greeting on a background with lines on either side; edit the text | [Implemented pilot](tutorial/T04_FIRST_PROGRAM_EN.md#canvas-experiment) |
| T05–T07 | A variable changes a caption, coordinate or shape size | Idea, not written yet |
| T08 | A condition selects a color or message | Idea, not written yet |
| T09 | A loop repeats shapes; later, simple motion | Idea, not written yet |
| T10–T14 | List elements become bars; sorting changes their order | Idea, not written yet |
| Later parts | Gradually explain drawing functions, resources, frames and input | Planned, not finished lessons |

Each demonstration explains its current topic, not several new mechanisms.
An image does not replace checking the result. Do not add Canvas where
it does not help explain the task.

The windowed pilot is currently Windows only. macOS and Ubuntu keep the complete
console path: headless drawing is not window support. Windowed variants for
these systems require their presenters to be implemented and tested first.

Review the teaching effect before extending beyond T04:
does the black box help students reach a result or distract them?
Other visual variants are not considered implemented yet.

</details>


## Navigation and Numbering

The proposed scheme has six parts and provisional chapter codes
`T01`–`T38`. For now, the codes are only discussion handles: topics can
move, merge, be added or removed, and be renumbered. Once the plan is
approved, we can freeze identifiers, name lesson files like
`t01-<topic>.md`, and validate links automatically. Link text should
include both code and title, for example "T15 — Structs and Methods", not
just "link 12". Until then, links point to entries in
this draft, not placeholder pages.

## Part 1. Orientation and Setup

| # | Topic | Practical outcome |
|---:|---|---|
| <a id="t01"></a>[T01](#t01) | Language families; Skadi among compiled, interpreted, application, and systems languages; what AI-assisted coding changes | Understand Skadi → C → native program, its strengths, and its current boundaries |
| <a id="t02"></a>[T02](#t02) | The terminal from scratch: command, flag, argument; files and directories | Open a terminal, run a simple command (such as `ipconfig` on Windows), move to a working directory, and launch a program. Leave exit codes and shell internals for later |
| <a id="t03"></a>[T03](#t03) | Editor and Skadi installation | Install Skadi, run `skadi doctor`, and optionally run a prepared teaching `.skd` file that still needs to be included in the distribution. Do not ask a beginner to set up a C toolchain manually |

## Part 2. Foundations

| # | Topic | Practical outcome |
|---:|---|---|
| <a id="t04"></a>[T04](#t04) | Code orientation: operators, variables, types, and calls; first program, console I/O, and `quick-run` | Briefly recognize the parts of code, edit a teaching example, and obtain a result from one `.skd` file |
| <a id="t05"></a>[T05](#t05) | Variables, `new`, and four initial types: `Int`, `Float`, `Bool`, `Text` | Store a whole number, a decimal, a boolean, and text; update a variable and see a simple type error. Defer `constant` and scope |
| <a id="t06"></a>[T06](#t06) | Working with text | Read a line, store it, and print a meaningful reply; inspect literals and simple `Text` operations without relying on implicit concatenation |
| <a id="t07"></a>[T07](#t07) | Arithmetic, comparison, assignment, and precedence | Calculate a result, compare values, and understand operation order; leave bit operations and fixed-width types for later |
| <a id="t08"></a>[T08](#t08) | Conditions and `if` | Build an expression that yields `Bool` and choose an action; defer `when/is`, `label`, and `tag` |
| <a id="t09"></a>[T09](#t09) | Repetition with `while` | Solve a task that needs repeated steps and learn to terminate the loop; show `iterate ... as ...` later, with a collection |
| <a id="t10"></a>[T10](#t10) | Lists and their elements | Store several values, access an element, and process the list with an index and `while` |
| <a id="t11"></a>[T11](#t11) | `iterate ... as ...` | Rewrite a list traversal without a manual counter; compare it with the indexed loop and see when an index is still useful |
| <a id="t12"></a>[T12](#t12) | Functions, parameters, and `returns` | Remove repeated calculations with a small function |
| <a id="t13"></a>[T13](#t13) | Decomposition and basic scope | Split input, processing, and output into functions; understand which variables are visible inside and outside a function and why one long function is hard to change |
| <a id="t14"></a>[T14](#t14) | Foundations capstone: a small console program | Read a fixed-in-code number of text responses, store them in a list, order them by length, and print them. Use familiar `while`, `iterate`, and functions; compare with a monolithic version |

Do not yet promise a beginner exercise that splits a line such as "Petya 13"
into a name and numeric age: `input()` returns `Text`, and the current
builtins do not provide a ready-made parser for that record and conversion
of the age to `Int`. The initial task can use text responses and `Text`
length. Length is byte-based, so a sorting example must account for UTF-8
or use ASCII input.

## Part 3. Intermediate Language

| # | Topic | Practical outcome |
|---:|---|---|
| <a id="t15"></a>[T15](#t15) | `struct` and methods | Group related data and behavior; compare with passing several separate values between functions |
| <a id="t16"></a>[T16](#t16) | `constant` and immutable values | Fix a setting that should not change by accident; distinguish a constant from a variable |
| <a id="t17"></a>[T17](#t17) | Additional types: `Char`, `Path`, fixed-width numbers | Choose types by meaning and width, explain explicit conversion, and avoid treating a path as arbitrary text |
| <a id="t18"></a>[T18](#t18) | `when/is` for choosing among cases | Replace a long chain of checks with a readable handling of a known state |
| <a id="t19"></a>[T19](#t19) | `label` and `tag` | Describe named states and understand when an explicit numeric discriminant matters |
| <a id="t20"></a>[T20](#t20) | Errors as part of an interface: `danger fn`, `ErrorCode`, `on error` | Handle a failure explicitly rather than hiding it behind a magic value |

## Part 4. Projects, Modules, and Tools

| # | Topic | Practical outcome |
|---:|---|---|
| <a id="t21"></a>[T21](#t21) | Projects and `Skadi.toml` | Move from one file to a project with `new`, `check`, `build`, and `run`; understand why a manifest helps |
| <a id="t22"></a>[T22](#t22) | CLI arguments, paths, and `fs.*` | Build a utility that accepts a path and finds files; compare with a hard-coded path |
| <a id="t23"></a>[T23](#t23) | Files and resource ownership: `view`, `edit`, `move` | Read and write a file, pass a `File` to read, modify, or transfer ownership, and show what happens when a resource is misused |
| <a id="t24"></a>[T24](#t24) | Modules: `import`, `local`, `hide`, direct dependencies, local packages | Split a utility into files without hidden transitive dependencies |
| <a id="t25"></a>[T25](#t25) | Workflow: `format`, `analyze`, `debug`, TUI, diagnostics | Locate a failure, follow execution, and verify behavior after a change |
| <a id="t26"></a>[T26](#t26) | Applied math and units: `Time`, `Duration`, `ByteSize`, `Angle`, vectors | Calculate sampling intervals, memory sizes, and graph coordinates without mixing quantities |
| <a id="t27"></a>[T27](#t27) | Bit operations on fixed-width numbers | Read and set a bit flag when it is genuinely needed; compare with the more readable state model from T19 |

## Part 5. Systems and Visual Programming

| # | Topic | Practical outcome |
|---:|---|---|
| <a id="t28"></a>[T28](#t28) | `Memory` regions | Allocate temporary data and understand `place in`, `clear`, and `allow grow/drop` boundaries |
| <a id="t29"></a>[T29](#t29) | `Task`, `Channel`, cancellation, and timed waits | Send readings between tasks and shut them down without lost handles or an endless wait |
| <a id="t30"></a>[T30](#t30) | Headless Canvas: colors, shapes, lines, coordinates | Draw bars and a history graph to a framebuffer and check its `checksum()` |
| <a id="t31"></a>[T31](#t31) | Windows window and input: `Window`, `Input`, frames and responsiveness | Present Canvas without blocking the message loop; read keyboard and mouse input |
| <a id="t32"></a>[T32](#t32) | An OS bridge: `external fn`, `external struct`, `external danger fn`, `[native]` | Connect a small C adapter through the existing bounded ABI rather than inventing a built-in metrics API |

## Part 6. Capstone: Computer Metrics Monitor

The program collects readings over time and visualizes their history. It
grows from a deterministic demo data source into a multi-module application;
it does not appear fully formed in the last lesson.

| # | Topic | Practical outcome |
|---:|---|---|
| <a id="t33"></a>[T33](#t33) | Requirements and boundaries: sampling rate, sources, failures, modules | Define a data contract and dependencies among `main`, `metrics`, `history`, and `render` |
| <a id="t34"></a>[T34](#t34) | Demo mode and a testable reading model | Run the complete pipeline without OS metrics and test calculations/history with predictable values |
| <a id="t35"></a>[T35](#t35) | Native source: a small C adapter for CPU and memory | Obtain real readings through an explicit C ABI and handle unavailable sensors; Windows first, then Linux |
| <a id="t36"></a>[T36](#t36) | Sampling, time intervals, history, and shutdown | Keep bounded history without freezing the UI; optionally move sampling to `Task/Channel` |
| <a id="t37"></a>[T37](#t37) | Graphs and user-facing mode | Show bars and lines in `Canvas/Window` on Windows, print numeric values to the console, and keep a headless mode on other hosts |
| <a id="t38"></a>[T38](#t38) | Build, verify, and explain the architecture | Check `format --check`, `check`, `build`, `run`, negative cases, and every module boundary |

## Optional Routes

| Draft code | Practicum | Outcome and boundary |
|---|---|---|
| G01 | Small "Catch the Square" game after Canvas and Input | Draw a moving square, control a catcher with the keyboard, count catches, and end the game. A score can use bitmap `Canvas.text`. Window/Input snapshots are implemented; the window presenter currently requires Windows |
| E01 | Embedded introduction after the language foundations | Compare a host program with firmware, inspect `target list` and `doctor`, and prepare an example for the experimental `esp32-idf` target without requiring hardware |
| E02 | ESP32 hardware, entirely optional | With ESP-IDF configured, build, flash, and monitor a GPIO/interrupt example. The hardware route requires a compatible board; ATmega/STM32 remain future directions, not existing targets |

## Implemented Versus Planned

- **Available in the current language:** the listed Skadi forms, CLI/TUI, the
  bounded C ABI, Canvas framebuffer, and Win32 Window/Input. Consult the
  [language reference](SKADI_LANGUAGE_REFERENCE_EN.md) and
  [CLI reference](SKADI_CLI_REFERENCE_EN.md) for precise contracts.
- **Still to be written for this tutorial:** step-by-step lessons, executable
  examples, the multi-module project, and the OS metrics C adapters. A topic
  in this plan **does not mean** its teaching files already exist.
- **Not yet implemented in the language:** built-in CPU/RAM metrics, Canvas
  font loading and shaping, and Linux/macOS Canvas window backends. These are valid
  future goals, not current APIs. The first project version prints numbers
  to the console and draws graphs with shapes.
- **Platform path:** foundation lessons work on Windows, Linux, and macOS
  with a C toolchain. The capstone window is currently Windows-only; its
  headless mode can be checked on other host platforms. A macOS adapter for
  real metrics is a separate future extension.
- **Beginner installation:** the desired path is to install Skadi and check it
  with `doctor`, without learning C toolchain setup. Current installers do
  not install the host C compiler automatically. Before publishing T03, we
  must either close that installation gap or provide a very short
  platform-specific hint based on `doctor` output, and include the
  teaching example in the distribution.

After the initial project, we can plan labeled graphs using the available
bitmap `Canvas.text`/`measure_text`. Font loading, shaping, and Linux/macOS window
backends remain future language features. We will decide on extra lessons and their
numbers after the plan is approved.

## Chapter Acceptance Criteria

Each published example must pass `skadi check` and
`format --check`; runnable examples must also pass `build/run`
on the stated platform. An intentionally broken example must name its
expected diagnostic. RU and EN chapters should stay aligned. Unverified
code and invented builtins do not belong in the tutorial. Each chapter needs
an example and a counterexample with an explanation of the observed result.
