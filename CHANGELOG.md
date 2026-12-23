# Changelog

All notable user-facing changes to Skadi are recorded here.

The project follows Semantic Versioning for compiler and CLI releases. Language
surfaces explicitly marked experimental can still evolve between minor
versions.

## Unreleased

- Release identity now has one source: the `Cargo.toml` workspace version.
  `--version`, help, release workflows, archives, and documentation-visible
  version references derive from it instead of repeating the current number.
- Windows setup and the PowerShell installer remove the legacy
  `%LOCALAPPDATA%\Skadi\bin` user PATH entry when upgrading from an older
  installation, so it cannot shadow the current `Programs\Skadi\bin` binary.

## [1.3.0] - 2026-12-18

Preview release. Skadi remains experimental; this release publishes the checked
Unicode Text backend as the default and makes the 1.3.0 source and release
tooling available for preview testing.

### Highlights

- The checked Unicode Text carrier is the default backend; the legacy byte
  backend remains a test seam.
- Semantic diagnostics include source positions (`file:line:col`) and hints.
- `List.pop() on error` works in both assignment and fallible-declaration
  forms (`new Type value = list.pop() on error`); the handler must terminate
  and the declared type must match the element type.
- Numeric model is documented explicitly: `/` is type-directed, `div` is the
  explicit integer-division spelling, `mod` is the remainder, and `%` is not
  part of the language.
- Fallible handling improvements: named `on error` handlers with typed failure
  details, checked Channel receive declarations, and loop control in fallible
  declaration handlers.
- Readable `List` output, exclusive top-level entry modes, `Memory.reset()`,
  checked whole-file writes, signed range iteration, and applied-unit math are
  available in the current build.
- CLI/TUI work includes the `skadi` command, `quick-run`, `analyze --json`,
  debug probes with source maps, TUI workspaces, and release archive tooling.
- `images.load_png(path)` decodes PNG files with alpha support and infers the
  image dimensions from the file header. The raw
  `images.load_rgba8(path, width, height)` loader remains available for
  pre-decoded RGBA8 buffers.
- Documentation is updated to `1.3.0`, including the `Skadi.toml` manifest
  reference and the standalone tutorial build.

### Distribution

- Added the per-user `SkadiSetup-v1.3.0-x64.exe` installer for Windows. It
  installs into `%LOCALAPPDATA%\Programs\Skadi\bin`, adds
  that directory to the user `PATH`, and registers an uninstaller. The zip
  remains the portable distribution.
- Added Windows `install.bat`/`uninstall.bat` launchers that invoke the
  PowerShell installers with a process-scoped execution-policy bypass.
  The prerelease-aware latest-release fallback makes the launchers work for
  preview-only repositories.
- CLI help and diagnostics no longer contain stale `v1.2` labels.

### Preview scope

Memory, Task/Channel, File, Time/Duration, ByteSize, Angle/Vector, Canvas,
external ABI, local packages, and ESP-IDF remain experimental surfaces. The
accepted numeric model is unchanged; mixed numeric rules, constant zero-divisor
handling, negative exponents, and fixed-width literal arithmetic remain open
audit items. LSP diagnostics/completion are not included; the VS Code syntax
extension is syntax highlighting only.

[1.3.0]: https://github.com/eoshipnyagov/Skadi-Language/releases/tag/v1.3.0

## [1.2.0-rc.4] - 2026-09-30

The `v1.2.0-rc.3` tag passed the complete release matrix but remained a draft
while editor/tooling parity was checked. This candidate updates VS Code syntax
highlighting for imports, characters, and operators; removes stale highlighting
from the documentation lexer; and aligns CLI help with supported flags.

The `v1.2.0-rc.2` tag did not pass the Windows distribution smoke and was not
published. This candidate fixes explicit Win32 `user32` linkage for Canvas on
MSVC and MinGW.

- Added `skadi-cli quick-run <file.skd> [-- <args>]` for manifest-free scripts
  and examples, with temporary native artifacts, inherited standard streams,
  and no Cargo requirement after installation.
- Added path-sensitive `wait task for Duration on error { ... }`: success joins
  and consumes the Task handle, while timeout preserves it for explicit cleanup.
- Added portable timed Task waiting on Win32/POSIX, `SC-AN-314` lifecycle facts,
  TUI explain-chain coverage, and a focused concurrency example.

### Added

- Explicit `move` ownership transfer for Canvas, Window, Interrupt, and owning
  Channel handles, including resource-returning factories and branch/loop
  checks.
- Segmented `allow grow`, declarative `allow drop`, child regions, and
  root-only static Memory regions.
- Cooperative cancellation of blocking Channel `send` and `receive` on
  Windows and POSIX, without closing the Channel or discarding buffered data.
- Duration-bounded Channel `send_for` and `receive_for`, with contextual
  `timed_out` handling and stable close/cancel/timeout precedence.
- Structured `SC-AN-*` analysis facts for potentially blocking Channel
  operations, incomplete `when` branches, and ownership/resource lifecycle
  chains surfaced in the TUI diagnostics workspace.
- Focused native examples and RU/EN ownership documentation.
- Win32 Canvas keyboard/mouse frame snapshots through the `Input`,
  `MouseInput`, `ButtonState`, `Key`, and `MouseButton` domain types, with an
  interactive project example and CLI/Win32 smoke coverage.
- Owning `File` handles, a bounded native C ABI, local-path package imports,
  and a probe-based Skadi-level debugger slice.
- An experimental ESP-IDF backend with static Task/Channel storage, GPTimer
  and GPIO interrupts, and SDK build coverage; physical-board validation is
  still outstanding.

### Safety

- Moved-from bindings are statically unavailable and generated C transfers the
  handle without double cleanup.
- Growing regions never reallocate existing chunks.
- `memory.static` is restricted to program root to avoid recursive/concurrent
  aliasing of one static buffer.
- `allow drop` never deletes live values implicitly.
- Cancelled Channel operations preserve the buffer and report a distinct
  runtime status; unhandled cancellation uses `SC-RT-315`.

## [1.2.0-rc.1] - 2026-07-29

### Added

- Executable Memory MVP with fixed-capacity regions, `place in`, recovery, and
  deterministic `clear`.
- Native Task runtime on Windows and POSIX platforms, including result-bearing
  tasks, cooperative stop, repeated task creation, and required lifecycle
  checks.
- Typed bounded Channels with FIFO ordering and backpressure.
- Nominal `Time`, `Duration`, `ByteSize`, and `Angle` values.
- Built-in `Vec2`, `Vec3`, and `Vec4` value types with bounded vector math.
- ASCII `Char` literals and escapes.
- Full-screen project-oriented TUI.
- Cross-platform release archives, checksum verification, and user-local
  installers.

### Changed

- Compound assignments are accepted and formatted to their explicit canonical
  form.
- Legacy typed returns are accepted with a warning and formatted with
  `returns`.
- Untyped scalar declarations now receive the correct generated C type.
- Composite declarations require an explicit type.
- Compiler and CLI package identity is unified at `1.2.0-rc.1`.

### Safety and diagnostics

- `on interrupt` and legacy C-style `for` are rejected before code generation
  instead of disappearing from generated C.
- Memory, Task, and Channel ownership boundaries have explicit semantic
  diagnostics and native regression coverage.
- ThreadSanitizer is a required concurrency gate on Linux.

### Compatibility

- The stable `v1.1` CLI, formatter, diagnostics, math core, and project workflow
  remain available.
- Memory, Task/Channel, Time/Duration, ByteSize, Angle, and Vector surfaces are
  released as experimental `v1.2` tracks.

[1.2.0-rc.4]: https://github.com/eoshipnyagov/Skadi-Language/releases/tag/v1.2.0-rc.4
[1.2.0-rc.1]: https://github.com/eoshipnyagov/Skadi-Language/releases/tag/v1.2.0-rc.1
