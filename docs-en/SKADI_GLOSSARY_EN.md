# Glossary

Use this page when a reference term is unfamiliar. You do not need to study the
whole glossary before your first run.

| Term | Meaning |
|---|---|
| Toolchain | Tools for checking, formatting, building, and running |
| Manifest | Project configuration in `Skadi.toml` |
| Target | Destination platform and build profile |
| TUI | Interactive terminal interface |
| Builtin | A function available without imports |
| Binding | An association between a variable name and its current value |
| Scope | Visibility and lifetime of local names, usually a braced block |
| Value semantics | Independent ordinary values: changing a copy does not change the source |
| Nominal type | A type with its own identity, even if another type uses the same representation |
| Ownership / owner | Responsibility for a resource's lifecycle and the binding holding it |
| Borrow | Temporary access to an original through `view` or `edit` |
| Region | A Memory area whose allocated data can be released together |
| Allocator | The mechanism that allocates and releases memory |
| Payload | Value or message data, including text and container elements |
| Snapshot | A retained independent value of source data |
| Lowering | Translating Skadi constructs to a backend, currently usually C |
| ABI / FFI | Binary interaction rules and calls across languages |
| FIFO | Queue order: first in, first out |
| Backpressure | Slowing a sender when the receiver cannot keep up and the buffer is full |
| OOM | Out of memory: allocation failure |
| ISR | Hardware interrupt handler |
| Experimental | A feature available with limits whose API may still change |

See [ownership](ownership.en.md), [Memory](memory.en.md), [tasks](concurrency.en.md),
[channels](channels.en.md), and [C ABI](c-abi.en.md) for the actual rules.
