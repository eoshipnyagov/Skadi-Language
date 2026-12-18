# Runnable Example Catalog

Examples live in the Skadi source repository under `benchmarks/` and `examples/`.
An installed CLI does not by itself provide that checkout. Obtain the repository
and run the following commands from its root, containing `benchmarks` and `tools`.
See the [first run](getting-started.en.md) for getting started with the CLI itself.

## First example: a struct with methods

Desktop examples need `skadi` and a C compiler. From the repository root:

```text
skadi quick-run benchmarks/bench_06_struct_account.skd
```

Expected program output:

```text
100
125
85
Alice:
```

Open the source: Account stores a balance and owner; methods update the balance
and `output` prints the results. This example needs no external input data.

## Choose a topic

| Task | Example | Prerequisites |
|---|---|---|
| Structs and methods | `benchmarks/bench_06_struct_account.skd` | Basics |
| Lists of structs | `benchmarks/bench_07_struct_list.skd` | Lists and structs |
| List output, main, and Memory reuse | `examples/list-output/` | `output(List)`, `Memory.reset()`, and ordinary `clear()` |
| Failure reasons and preserved values | `examples/error-details/` | Named handlers, ErrorInfo, and ErrorCode |
| Math | `benchmarks/bench_09_math_navigation.skd` | Numbers and angles |
| Vectors | `benchmarks/bench_16_vector_navigation.skd` | Vectors |
| Drawing without a window | `benchmarks/bench_17_canvas_palette.skd` | Canvas; inspect its checksum |
| Transfer a Canvas | `examples/ownership/01_move_canvas_factory.skd` | Ownership |
| Several workers | `examples/concurrency/01_five_workers.skd` | Tasks and channels |
| Stop and timeouts | `examples/concurrency/03_cancel_blocked_channel.skd`, `04_timed_channel.skd`, `05_timed_task_wait.skd` in that folder | Stop and timeouts |
| Window and keyboard/mouse input | `examples/canvas-input/` | Windows, Canvas |
| 3D raycasting on Canvas | `examples/canvas-minecraft/` | Canvas, window, input |
| Bitmap text and Cyrillic | `examples/canvas-text/` | Windows for the window; drawing also works headless |
| Integrate C | `examples/c-abi/` | C ABI and native toolchain |
| Local packages | `examples/packages/` | Modules; select the app according to its README |
| ESP32 | `examples/embedded-esp32-blink/`, `examples/embedded-esp32-gpio/` | ESP-IDF; flashing requires hardware |

## File or project

Use `skadi quick-run path/to/file.skd` for a standalone file.
For an example with its own `Skadi.toml`, change to its folder:

```text
cd examples/c-abi
skadi check
skadi run
```

ESP32 uses [embedded commands](embedded.en.md), rather than desktop `run`.
File and directory examples need fixtures and arguments. See
[suite maintenance](../internal/showcase-maintenance.en.md) for exact commands
and the full list of 19 showcases.

## Continue

[Short examples](language-examples.en.md) demonstrate individual constructs.
Use [reference topics](language-quick-reference.en.md) for detailed rules.
