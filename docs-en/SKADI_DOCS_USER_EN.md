# Skadi User Documentation

This section contains instructions for using `skadi` and a reference for writing
programs. Start with installation and a first run, then read by task.

The documentation describes the new build from current sources (`v1.2.0-rc.4`).
Skadi is not production-ready. The new build uses `skadi` as its main command and
`skadi tui` as its interactive interface; `skadi-cli` remains for older scripts.
The published release has not been updated yet. See [installation](installation.en.md)
for obtaining the new build and [syntax status](syntax-status.en.md) for feature limits.

## Start here

1. [Installation](installation.en.md) — prepare the toolchain and check the environment.
2. [First run](getting-started.en.md) — run a file or create your first project.
3. [Everyday commands](cli-quick-start.en.md) — check, format, and run code.

After the first run, read [basics](language-basics.en.md), then
[Text/Path](text-path.en.md), [lists](lists.en.md), [control flow](control-flow.en.md),
[functions](functions-errors.en.md), and [structs](structs.en.md).
Read Memory, Task/Channel, and platform integration when your task needs them.
The [glossary](glossary.en.md) explains unfamiliar terms.

## Find an answer by task

| Task | Page |
|---|---|
| Find a command, flag, diagnostic, or TUI mode | [CLI/TUI reference](cli-reference.en.md) |
| Look up syntax or a builtin | [Quick reference](language-quick-reference.en.md) |
| Understand language rules | [Reference topics](language-quick-reference.en.md) |
| Choose script mode or main | [Entrypoint](functions-errors.en.md#entrypoint) |
| Organize project files and imports | [Modules and visibility](modules.en.md) |
| Choose a copy, read access, or mutation of the original | [Argument passing](argument-passing.en.md), [data access](data-access.en.md) |
| Understand scalars and encoding | [Symbol](symbols.en.md), [UTF-8 bytes](text-path.en.md) |
| Work with text, structs, and lists | [Struct, Text, and List](data-model.en.md) |
| Handle a failure, choose a fallback, or return an error | [on error](error-handling.en.md) |
| Read and write files | [I/O and files](io-files.en.md) |
| Manage resources and data placement | [Ownership](ownership.en.md), [Memory](memory.en.md) |
| Run tasks and pass messages | [Task and Channel](concurrency.en.md) |
| Integrate C code | [C ABI and native C](c-abi.en.md) |
| Draw and present frames | [Canvas and Visual Core](canvas.en.md) |
| Choose an embedded target and check its limits | [Embedded](embedded.en.md) |

## Reference structure

- **Language basics:** [types and expressions](language-basics.en.md),
  [control flow](control-flow.en.md), [functions and errors](functions-errors.en.md),
  [data](data-model.en.md), [modules](modules.en.md).
- **Numbers and units:** [math](math.en.md), [integers and bits](bits.en.md),
  [time and duration](time-duration.en.md), [byte sizes](byte-size.en.md),
  [angles](angle.en.md), [vectors](vectors.en.md).
- **Resources and execution:** [ownership](ownership.en.md), [Memory](memory.en.md),
  [I/O](io-files.en.md), [concurrency](concurrency.en.md).
- **Platforms and integration:** [C ABI](c-abi.en.md), [Canvas](canvas.en.md),
  [Embedded](embedded.en.md).
- **Practice and examples:** [practices and anti-patterns](practices.en.md),
  [short examples](language-examples.en.md), [showcase programs](showcases.en.md),
  [working with AI](ai-guide.en.md).

An `Experimental` API may still change. Check explicit status notes for future
forms: an idea in a draft does not promise compiler support. Implementation
contracts, audit reports, and plans belong to the
[internal documentation](../internal/index.en.md).
