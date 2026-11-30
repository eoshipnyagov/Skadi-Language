# T01. Why Learn Programming, and Where Does Skadi Fit?

**Draft for educational review. The topic's number and position can change.**

[Tutorial path](README_EN.md) · [Next: T02 — the terminal](T02_TERMINAL_EN.md)

**Lesson task:** understand what we will learn to do and why a language
designed for people matters. Nothing needs to be installed yet.

<details markdown="1">
<summary>Lesson concepts and tags</summary>

**Introduced:** program, source code, programming language,
compilation and execution; the roles of Skadi and AI.

**Deepened:** no prior knowledge required.

**Tags:** `#orientation #language #ai`.

</details>

## 1. Start with the Task, Not the Code

Suppose a sensor measures temperature three times: 18, 23 and 20 degrees.
We need to display the highest reading: 23.

We can describe the task without a programming language:

| Part of the task | Our example |
|---|---|
| Input data | Three readings: 18, 23, 20 |
| Action | Find the highest reading |
| Result | Display 23 |

A **program** specifies the actions a computer should perform.
**Source code** is the program's text in a programming language.
The computer performs the specified actions; it does not correct them
when we intend one thing but write another.

“Display the first reading” is also a clear action. But it produces 18,
not 23, for our data. The problem is not that the program fails to run:
it performs the wrong task.

**Try this now:** change the readings to 25, 19 and 21.
What should the answer be? Would “always display the first number”
still reveal its mistake on this input?

## 2. Why Are There Many Languages?

Programs process text, control devices, display graphics and use networks.
Languages offer different ways to express actions and check for mistakes.

Two distinctions are enough for a first introduction:

| Distinction | Meaning |
|---|---|
| Application and systems tasks | One focuses on a user's result; the other on interacting with operating systems, devices and resources |
| Compilation and execution through a language environment | Code can be converted into an executable ahead of time or executed through a dedicated environment |

These are not rigid categories. A language can serve several areas,
and execution methods can be combined.

C and Rust, for example, are used for systems programs; Python for scripts
and data processing. These are examples of use, not a ranking.
We do not need to choose “the best language for everything.”

## 3. What We Will Learn with Skadi

Skadi is designed to make important actions readable and explainable
from the code itself. The goal is not to hide how programs work,
but to introduce it gradually.

We will start by storing values, calculating, asking the user questions
and choosing actions. Later, we will divide programs into parts and work
with resources, tasks and graphics.

One of Skadi's distinctive features is built-in graphics output, designed
to work across most platforms. You do not need to choose a separate graphics
library for the first drawings and text: we use Canvas.
Windowed output already works on Windows; macOS and Linux implementations
are in development and not available yet. Graphics exercises are therefore
optional for now and do not replace the shared console path.

Skadi has several design directions:

- **Readable actions.** Names and code forms should help express intent.
- **Explicit data and resource operations.** Understand what changes,
  who owns a resource and who may use it.
- **Support beyond the first examples.** Move from console tasks to applied
  mathematics and graphics while keeping familiar language principles.

This is a design direction, not a promise that every difficult task becomes easy.
New mechanisms will appear when an exercise needs them.

## 4. Why Design for People in the Age of Vibe Coding?

If AI can write a program from a description, why care whether its code
is understandable to a person?

Because **obtaining code and understanding a program are different outcomes**.
You might ask an assistant to visualize sensor data and get a window.
Later, you may need to change a processing rule, understand an unexpected value
or find out why the program stopped responding.

Vibe coding generally means describing a desired result and refining a program
with AI, sometimes without reading much of the code. It can help explore ideas
quickly. But the code does not disappear: it still determines the behavior.

Skadi does not set people against AI. Either can write the code.
The language aims to let a person enter that code and understand it:

| Situation | What understanding provides |
|---|---|
| A rule needs changing | Locate the calculation instead of rewriting everything |
| A result looks strange | Trace the data and actions that produced it |
| A program uses a resource | Understand who uses it and when that work ends |

This matters particularly in a tutorial. The outcome is not just a collection
of files, but the ability to explain, modify and test a program independently.
AI can be an assistant; readable code remains important.

**Counterexample:** the window opened, so the task is complete.
If it displays the first reading instead of the maximum, there is a visible
result but not the required behavior. We need both a clear rule and data tests.

## 5. Code, Building and Running Are Different Steps

Skadi is a compiled language. Before execution, its code must be converted
into an executable program. This work is called **compilation**.

For now, remember this short sequence:

```text
write source code → build the program → run it → check the result
```

Building can detect code errors. A successful build does not prove
we chose the correct data-processing rule.

<details markdown="1">
<summary>How current Skadi and different operating systems handle this</summary>

The current Skadi compiler produces C code, then a C compiler builds the
executable. Skadi CLI handles this in the early lessons: you do not need
to learn C or perform the steps manually.

Windows executables commonly have the `.exe` extension.
macOS and Ubuntu usually do not need that extension.
The lesson code is shared; environment differences come with setup.

</details>

## A Small Exercise

Choose a task: find the longest word, total some purchases
or identify the highest temperature.

1. Write down the input data.
2. Describe the action in one sentence.
3. State the expected result for your data.
4. Invent another dataset that would expose an incorrect solution.

**Self-check:** distinguish code from its execution result and explain
why readable code matters even when AI is available.

You can stop here. Next: [T02 — using the terminal](T02_TERMINAL_EN.md).
