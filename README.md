# Skadi

![CI](https://github.com/eoshipnyagov/Skadi-Language/actions/workflows/ci.yml/badge.svg)
![Docs](https://github.com/eoshipnyagov/Skadi-Language/actions/workflows/docs-site.yml/badge.svg?branch=master)
![License: MIT](https://img.shields.io/badge/license-MIT-green.svg)

Documentation: [GitHub Pages](https://eoshipnyagov.github.io/Skadi-Language/)

**Skadi is an experimental systems language and toolchain focused on calm readability, explicit behavior, and practical native workflows.**

The current implementation is a working prototype: lexer, parser, semantic analysis, formatter, CLI/TUI, documentation tooling, and a practical `Skadi -> C` backend.

The source tree version is reported by `skadi --version`. Skadi is not
production-ready; this is a preview release.
The canonical source for that value is `[workspace.package] version` in
`Cargo.toml`; release tooling reads the same field.
The current implementation includes experimental Memory and ownership,
Task/Channel/Interrupt, Time/Duration, ByteSize, Angle, vector, and Canvas MVPs.

The long-term design direction is broader:

```text
Memory        explicit lifetime and region-oriented memory
Task/Channel  simple message-based concurrency
Canvas        a core visual output abstraction
Time/Units    readable time, sizes, angles, and physical values
```

These pillars describe where Skadi is going. Not all of them are implemented today.

## What Exists Today

Current Skadi is already useful as a language and toolchain experiment.

The repository includes:

- lexer,
- parser,
- semantic analysis,
- C code generation,
- `skadi` as the main user interface,
- full-screen `skadi tui`,
- formatter,
- checked Unicode Text backend by default; the legacy byte backend remains a
  test seam,
- semantic diagnostics with source `file:line:col` and hints,
- checked list operations, including fallible `List.pop()` in assignment and
  declaration forms,
- math/core support,
- relative path imports, `local`/`hide`, and qualified `module.symbol` access,
- local package dependencies through `[dependencies]` and confined
  `import "package/path/file.skd"`,
- a bounded C ABI through bodyless `external fn`, by-value fixed-field
  `external struct`, typed buffers, fallible typed declarations, opaque owning
  `external resource` handles,
  and project-level `[native]` C inputs,
- experimental fixed/growing/child/root-static Memory runtime,
- explicit `view`/`edit` borrows and `move` ownership transfer for current
  linear resources,
- an owning synchronous `File` resource with nominal modes, explicit fallible
  open/read/write/close, early close, and automatic scope cleanup,
- experimental native Task/Channel runtime and periodic host Interrupts,
  including cancellation-aware Channel operations and Duration-bounded
  Channel/Task waits,
- an experimental `esp32-idf` backend with direct FreeRTOS Task/Channel,
  hardware GPTimer interrupts, ISR-safe `try_send`, project staging, and
  build/flash/monitor commands,
- structured analysis facts with stable IDs/source anchors for blocking/timed
  operations, incomplete `when`, and resource lifecycle chains displayed in a
  dedicated TUI workspace and exported by `analyze --json`,
- statement-level Skadi-to-C debug maps with multi-file source origins, plus an
  opt-in probe debugger with source breakpoints, continue/step, call stacks,
  scalar locals, thread-aware cooperative stops, and a TUI debug workspace,
- experimental Time/Duration, ByteSize, Angle, and Vec2/Vec3/Vec4 types,
- target-configurable `Int`, checked integer arithmetic and conversions,
  explicit fixed-width wrapping/bit builtins, and a real double-precision `f64`
  math path,
- experimental software Canvas and Win32 window presenter,
- deterministic release archives and user-local installers,
- showcase programs,
- regression tests,
- RU/EN documentation scaffolding,
- HTML docs site structure.

The current focus is to make Skadi real enough to test syntax, diagnostics, examples, workflows, and the general feel of the language.

The current C interoperability slice is intentionally bounded: fixed-width
scalar arguments/results, by-value fixed-field `external struct`, call-scoped
`view`/`edit Buffer(T)`, opaque owning `external resource` handles, and
manifest-managed native C inputs. Raw pointers, callbacks, custom layouts, and
implicit ownership conversions remain outside the language surface.

The first package slice is intentionally local and deterministic. A project may
map a dependency name to a relative directory containing `Skadi.toml`; Git and
registry sources, version solving, transitive resolution, and lock files remain
future work.

## Why Skadi Exists

Modern systems languages are powerful, but their surface often inherits a lot of syntactic noise from older traditions.

Skadi explores a different tradeoff:

- semantic clarity over symbolic compression,
- explicit behavior over hidden runtime magic,
- readable systems code over clever syntax,
- practical tooling over language-theory spectacle,
- deterministic structure over "it probably works".

Skadi is not trying to become "natural language programming".
It is trying to reduce the distance between the idea and the code.

> Less syntactic entropy. More signal.

## Current Philosophy

Skadi starts from a simple belief:

> systems programming should stay explicit, but it should not feel cluttered.

Compared with Rust, Skadi is less about deep ownership machinery and more about a calmer source-language surface and direct tooling.
Compared with Go, Skadi keeps more expression in the language itself and does not try to hide control flow behind a minimal syntax.
Compared with Zig, Skadi is less centered on comptime and low-level metaprogramming, and more focused on readable everyday systems programs.
Compared with C++, Skadi trades ecosystem scale and maximum raw flexibility for a more opinionated and less noisy workflow.

Skadi is trying to keep the useful parts of systems-level programming while making the default experience easier to read, easier to run, and easier to maintain.

## Current Language Taste

Skadi prefers words when they carry meaning better than symbols.

```skadi
danger fn safe_div(Int a, Int b) returns Int {
    if b == 0 {
        return error ZeroDivision
    }

    return a / b
}
```

The point is not to make code verbose.
The point is to avoid meaningless compression when a short word carries the meaning better.

For current numeric semantics, `/` on `Int`/fixed-width operands truncates toward
zero, as does `div`; `div` is the explicit integer-division spelling and pairs
with `mod`. On `Float`/`f64`, `/` is full floating division. `%` is not part of
the language.

Examples of the current intended style:

```skadi
label ErrorCode {
    Ok = 0
    ZeroDivision = 1
    InvalidInput = 2
}
```

```skadi
new Int divisor = 2
new Int value = 0
value = safe_div(10, divisor) on error {
    output("division failed")
    value = 0
}
```

```skadi
fn sum_positive(Int List xs) returns Int {
    new Int total = 0

    iterate xs as x {
        if x > 0 {
            total = total + x
        }
    }

    return total
}
```

Experimental systems syntax is still evolving, but examples in this README use
the current canonical compiler surface.

## Tiny Syntax Contrast

<details>
<summary>Skadi</summary>

```skadi
fn sum_positive(Int List xs) returns Int {
    new Int total = 0

    iterate xs as x {
        if x > 0 {
            total = total + x
        }
    }

    return total
}
```

</details>

<details>
<summary>Rust</summary>

```rust
fn sum_positive(xs: &[i32]) -> i32 {
    let mut total = 0;
    for &x in xs {
        if x > 0 {
            total += x;
        }
    }
    total
}
```

</details>

<details>
<summary>Go</summary>

```go
func sumPositive(xs []int) int {
    total := 0
    for _, x := range xs {
        if x > 0 {
            total += x
        }
    }
    return total
}
```

</details>

<details>
<summary>Zig</summary>

```zig
fn sumPositive(xs: []const i32) i32 {
    var total: i32 = 0;
    for (xs) |x| {
        if (x > 0) {
            total += x;
        }
    }
    return total;
}
```

</details>

<details>
<summary>C++</summary>

```cpp
int sum_positive(const std::vector<int>& xs) {
    int total = 0;
    for (int x : xs) {
        if (x > 0) {
            total += x;
        }
    }
    return total;
}
```

</details>

## Design Direction

The following sections describe the intended direction of Skadi.
They are not a claim that every feature below is implemented today.

### 1. Memory

**Status: experimental Memory frontend and native runtime MVP.**

Skadi makes memory an explicit architectural resource in the current experimental track.

The intended model is not "manual `malloc/free` everywhere" and not "hide everything behind a garbage collector".

The long-term goal:

```text
temporary data should die predictably
long-lived data should have a visible owner
groups of data should be clearable together
```

Current MVP syntax:

```skadi
Memory frame_memory = memory(16mb)

loop {
    frame_memory.reset()

    place in frame_memory {
        update_world(world)
        draw_world(canvas, world)
    } on error {
        output("frame memory overflow")
        continue
    }

    window.present(edit canvas)
}
```

Why this matters:

- games often have frame memory,
- embedded systems often need fixed buffers,
- tools often need temporary work memory,
- deterministic systems should not hide allocation behavior.

### 2. Task / Channel

**Status: experimental Task/Channel runtime MVP.**

Skadi uses tasks for independent work and bounded channels for message passing.

Current syntax:

```skadi
fn collect(Channel(Int) readings) {
    while not stopping {
        readings.send(1) on error {
            return
        }
    }
}

Channel(Int) readings = channel(1)
Task sensor_task = run collect(readings)
new Int sample = readings.receive()
stop sensor_task
wait sensor_task
output("sample: ", sample)
```

The intended model:

```text
Task runs work.
Channel carries messages.
stop requests shutdown.
wait joins and returns result.
shared mutable memory is not the default.
```

The current C backend maps each task to a Win32 or pthread native thread. It
supports multiple tasks, task restart after `wait`, bounded blocking channels,
non-blocking `try_send`, explicit channel close, and typed periodic host
Interrupts. `stop` also wakes a task blocked in Channel `send/receive` without
closing or draining the channel. `send_for`/`receive_for` bound waits with a
`Duration`; their `on error` handlers distinguish cancellation with `stopping`
and deadlines with `timed_out`. Timed Task wait consumes the handle on success
and preserves it in the timeout handler. The experimental `esp32-idf` target
maps the same surface to FreeRTOS tasks/queues and hardware GPTimer interrupts;
its hardware release gate and static-allocation policy are still open.
Cancellation of file I/O and advanced scheduling remain future work. See the
[Concurrency Guide](https://eoshipnyagov.github.io/Skadi-Language/en/user/concurrency/).

### 3. Canvas

Canvas also supports built-in bitmap text with printable ASCII and Russian
Cyrillic: `frame.text(position, caption, color[, scale])` and
`frame.measure_text(caption[, scale])`. The font uses a 6x8 cell with integer
scaling and works headless. See the [text example](examples/canvas-text/README.md).

**Status: experimental software Canvas and Win32 presenter MVP.**

Skadi treats visual output as a core systems capability in the current
experimental track.

`Canvas` is not intended to be a full UI framework or a game engine. The
current MVP is a small deterministic software drawing surface with colors,
rectangles, pixels, lines, circles, alpha blending, and a frame checksum.
Sprites can be loaded from PNG with `images.load_png("path.png")`; dimensions
are inferred from the file. The raw `images.load_rgba8("path.rgba", width,
height)` form remains available for pre-decoded pixel buffers.

Current syntax:

```skadi
Canvas frame = canvas(320, 200)
Window window = windows.open("Skadi Canvas", 320, 200)

new Color background = color_hex("#1d1f21", 255)
new Rect panel = rect(24.0, 24.0, 272.0, 152.0)
new Vec2 center = {x = 160.0, y = 100.0}

frame.clear(background)
frame.fill_rect(panel, Color.terminal_blue)
frame.circle(center, 48.0, Color.terminal_bright_yellow)

while window.is_open() {
    window.present(edit frame)
    sleep(16ms)
}
```

The software Canvas and headless checksum path are portable. The interactive
window presenter currently targets Win32. This source checkout also includes
keyboard/mouse frame snapshots; see the
[Canvas input example](examples/canvas-input/README.md). Future presenters are
intended for:

- a small OLED display,
- additional desktop systems,
- direct framebuffers,
- a game debug overlay,
- an operator panel.

### 4. Time and Units

**Status: experimental `Time/Duration`, `ByteSize`, and `Angle` runtime MVPs; broader units remain future work.**

The implemented time slice avoids hiding meaning inside bare numbers.

Current and future unit syntax:

```skadi
delay(500ms)
new Duration hardware_tick = 1ns
sleep(10min)

new ByteSize log_capacity = 32kb
new ByteSize archive_capacity = 1tb
Memory log_memory = memory(log_capacity)

new Angle heading = 30deg
new Float direction_x = cos(heading)
```

`Time`, `Duration`, `ns`, `us`, `ms`, `s`, `min`, `h`, `now`, `elapsed`, `sleep`, and `delay` are
implemented. `ByteSize` is implemented as a nominal byte-count type with
`b/kb/mb/gb/tb` literals and `memory(ByteSize)` integration. `Angle` adds
`deg/rad` literals, nominal arithmetic, complete basic trigonometry, and explicit
degree/radian conversion. Broader
physical units remain design direction.

The goal is to reduce mistakes like:

```skadi
delay(1000) // 1000 what?
```

Time, memory sizes, angles, rates, and eventually selected physical units should be readable at the call site.

## Where Skadi Should Be Strong

Skadi is meant for software shaped like this:

```text
devices / input
      |
tasks and channels
      |
state
      |
canvas / display / output
      |
predictable lifecycle
```

Strong target areas:

- embedded application logic,
- firmware with visible state,
- operator panels,
- small visual tools,
- simulations,
- game systems,
- asset and debug tools,
- small-to-medium native applications,
- educational systems programming examples.

The short version:

> Skadi is for systems with form.

## Where Skadi Is Not Trying to Win

Skadi is intentionally not focused on:

- enterprise CRUD applications,
- large web backends,
- throwaway scripting,
- data science notebooks,
- highly dynamic object graphs,
- massive distributed systems,
- reflection-heavy runtime applications,
- lock-free shared-memory techniques as the default style.

This is not a weakness to hide.
It is part of the design boundary.

A focused language has to know what it is not.

## Toolchain

**The main command in the new build is `skadi`:**

- `skadi check`, `skadi build`, `skadi run` — the regular CLI.
- `skadi tui` — the primary interactive interface.
- `skadi-cli` — a compatibility entry point for older scripts.
- a VS Code syntax extension in `tools/vscode-skadi-syntax` (syntax only;
  LSP diagnostics and completion are still future work).

This applies to the current sources and the published preview release.

Skadi currently uses a practical `Skadi -> C` backend for portability.

The goal is not to build a perfect compiler backend first.
The goal is to make the language real enough to test syntax, semantics, diagnostics, examples, and workflows.

## Quick Start

For the new `skadi` command, build from the current source tree first:

```bash
cargo build --release -p skadi-cli --bins
cargo run -p skadi-cli --bin skadi -- --version
```

Add `target/release/` to PATH or run its `skadi` binary directly (`skadi.exe`
on Windows). The Rust package name remains `skadi-cli`.

The installer assets are published with the current preview release. The
archive is portable; use the setup executable for a normal Windows installation.

Windows (recommended):

Download and run `SkadiSetup-v<version>-x64.exe` from the release assets. It
installs `skadi.exe` and the compatibility `skadi-cli.exe` under
`%LOCALAPPDATA%\Programs\Skadi\bin`, adds that directory to your user `PATH`,
and registers an uninstaller. No PowerShell execution-policy change is needed.
When upgrading from an older 1.2 installation, the setup removes the legacy
`%LOCALAPPDATA%\Skadi\bin` entry from the user `PATH`. If that legacy path is
defined in the system `PATH`, remove it manually.

Script fallback: download both `install.bat` and `install.ps1` into the same
directory and run:

```bat
install.bat
```

The launcher invokes PowerShell with `-ExecutionPolicy Bypass` for that process
only. Direct PowerShell invocation is also supported:

```powershell
$installer = Join-Path $env:TEMP "skadi-install.ps1"
Invoke-WebRequest `
  https://raw.githubusercontent.com/eoshipnyagov/Skadi-Language/master/install/install.ps1 `
  -OutFile $installer
& $installer
```

The platform zip is the portable distribution: it contains the binaries but
not an installer. The standalone `install.bat`/`install.ps1` and the Windows
setup executable are separate release assets.

Linux or macOS:

```bash
curl -fsSL \
  https://raw.githubusercontent.com/eoshipnyagov/Skadi-Language/master/install/install.sh \
  | sh
```

The installer verifies the release SHA-256 and installs the published CLI without
requiring Rust. A host C compiler is still required for `build` and `run`;
`skadi doctor` reports the available toolchains.

With the new build available, create `hello.skd` in a working directory:

```skadi
output("Hello from Skadi")
```

Run it:

```bash
skadi quick-run hello.skd
```

Expected program output: `Hello from Skadi`.

`quick-run` builds and executes one `.skd` file without `Skadi.toml`, Cargo, or
persistent build artifacts. A host C compiler is still required. Use `--` to
forward program arguments: `skadi quick-run hello.skd -- first second`.

For a regular project:

```bash
skadi new hello_skadi
cd hello_skadi
skadi check
skadi format
skadi build
skadi run
skadi debug --break src/main.skd:1
```

For interactive work:

```bash
skadi tui
```

If you want to run directly from the source tree, use Cargo as a fallback:

```bash
cargo run -p skadi-cli --bin skadi -- check
```

## Program Entry

A source program either runs top-level statements without `main`, or defines
`main` as its single automatic entrypoint. With `main`, keep executable code and
variable declarations inside functions; the two modes cannot be mixed. Do not
call `main()` explicitly or start it as a task. See [entrypoint rules](docs/SKADI_FUNCTIONS_ERRORS_RU.md#entrypoint).

The current source build also supports readable nested List output through
`output(values)` without an implicit List copy; `to_text(List)` is not yet
supported. Memory regions reset through `region.reset()`; the former
`Memory.clear()` spelling is rejected. These are source-build changes, not a
claim that the published release was updated.

## CLI Commands

```bash
skadi doctor
skadi new <name>
skadi init
skadi check
skadi analyze --json
skadi build
skadi run
skadi debug [-b file.skd:line]
skadi quick-run <file.skd> [-- <args>]
skadi embedded prepare|build|flash|monitor
skadi format
skadi tui
skadi target list
```

ESP32 projects use the same `Task`, `Channel`, `Duration`, and `on interrupt`
surface as host programs. The experimental ESP-IDF backend supports GPTimer and
GPIO interrupt sources, configurable task stack/priority/core, and static
Task/Channel allocation through the `[embedded]` manifest section. See the
[embedded status and guide](docs/SKADI_EMBEDDED_STATUS_RU.md) for the exact
capability boundary and hardware-validation status.

## Documentation

User-facing docs:

- [User docs](docs/SKADI_DOCS_USER_RU.md)
- [Installation](docs/SKADI_INSTALLATION_RU.md)
- [First Run](docs/SKADI_GETTING_STARTED_RU.md)
- [Everyday Commands](docs/SKADI_CLI_QUICK_START_RU.md)
- [CLI Reference](docs/SKADI_CLI_REFERENCE_RU.md)
- [Reference Topics](docs/SKADI_LANGUAGE_REFERENCE_RU.md)
- [Error handling: on error](docs/SKADI_ERROR_HANDLING_RU.md)
- [Argument passing and data access](docs/SKADI_ARGUMENT_PASSING_RU.md)
- [Unicode scalars and symbols](docs/SKADI_SYMBOLS_RU.md)
- [UTF-8 bytes](docs/SKADI_TEXT_BYTES_RU.md)
- [Filesystem paths](docs/SKADI_PATHS_RU.md)
- [Short language examples](docs/SKADI_LANGUAGE_EXAMPLES_RU.md)
- [Time and Duration](docs/SKADI_TIME_DURATION_RU.md)
- [Byte Sizes](docs/SKADI_BYTE_SIZE_RU.md)
- [Angles](docs/SKADI_ANGLE_RU.md)
- [Integer model and bit operations](docs/SKADI_BITS_RU.md)
- [Embedded / ESP-IDF status](docs/SKADI_EMBEDDED_STATUS_RU.md)
- [Ownership and borrowing](docs/SKADI_OWNERSHIP_RU.md)
- [Concurrency](docs/SKADI_CONCURRENCY_GUIDE_RU.md)
- [Canvas and Visual Core](docs/SKADI_CANVAS_RU.md)
- [Showcase programs](docs/SHOWCASE_PROGRAMS.md)

Internal docs:

- [Internal docs](docs/SKADI_DOCS_INTERNAL_RU.md)
- [Project technical overview](docs/SKADI_PROJECT_OVERVIEW_RU.md)
- [Syntax status](docs/SKADI_SYNTAX_STATUS.md)
- [Diagnostics style](docs/DIAGNOSTICS_STYLE.md)
- [Implementation plan](docs/SKADI_IMPLEMENTATION_PLAN_RU.md)

Local HTML docs:

```text
scripts\open_docs.bat
scripts\open_docs.ps1
```

## Repository Layout

```text
src/              compiler core: lexer, parser, semantic analysis, codegen
tools/skadi-cli/  CLI and TUI frontend
docs/             user docs, internal docs, contracts, and plans
docs-en/          English docs layer for the HTML site
examples/         sample source files
benchmarks/       showcase and regression programs
tests/            unit, integration, and smoke tests
```

## Current Status

The current source version is reported by `skadi --version`. Skadi is still
experimental.
The implemented surface is listed once under [What Exists Today](#what-exists-today);
the design documents and the long-term vision are not the same thing yet.
The README intentionally separates:

```text
current implementation
design direction
future language goals
```

## Design Principles

Skadi should stay small enough to understand.

Core features should earn their place by serving deterministic systems with visible state and predictable behavior.

Where a mature technical standard exists, Skadi follows it and makes deliberate
differences explicit. Where no useful UX is standardized, the language favors
practical completeness and readable behavior without hiding cost or ownership.

A feature belongs close to the core only if it helps express one of these things clearly:

```text
where data lives
who performs work
how messages move
what gets drawn
how time passes
which device is involved
what can fail
what is dangerous
```

Everything else should probably be a library.

## License

This project is licensed under the [MIT License](LICENSE).
