# Internal Documentation Audit

Initial review: 2026-09-30. Desktop status reviewed: 2026-11-10.

Baseline: `v1.2.0-rc.4`, post-audit snapshot `b1875a0`.
See the [integration log](unicode-final-integration.md) for evidence and scope.

## Source-of-truth order

When documents disagree, use this order:

1. tests and actual `lexer -> parser -> semantic -> codegen -> native` behavior;
2. syntax status and language quick reference;
3. current MVP contracts;
4. accepted `v1` contracts;
5. historical release plans;
6. drafts and unaccepted RFCs.

A draft is design intent, not a syntax promise. A lexer token is not a language
feature by itself.

## Architecture understanding synchronized on 2026-07-30

- Skadi is an integrated official environment, not only parser grammar plus
  unrelated libraries.
- Its official layers are Language Core, Systems Core, Domain Core, and
  Platform Backends.
- Canvas remains a Domain Core teaching and prototyping surface, but it must not
  grow into a complete GUI, media framework, or game engine.
- The language should teach resource management. Scope, copy, `view`, `edit`,
  `move`, cleanup, Memory, and Task/Channel behavior must be visible through
  diagnostics and tooling.
- `when / is` is the strict Skadi `switch / case`: evaluate once, never fall
  through, and reject duplicates. The analyzer can warn about missing variants;
  exhaustive arms are not mandatory.
- TUI is a first-class client of a shared analysis/debug engine, not a second
  implementation of compiler rules.
- The first debugger is Skadi-level: source mapping, probes, breakpoints,
  locals, and runtime views over the C pipeline. A custom machine debugger is
  not planned.
- Experimental ideas may end as `Rejected`; compatibility begins only after a
  surface is promoted to stable/canonical.

## Current classification

| Area | Current state |
|---|---|
| Compiler/CLI/backend references | Living and aligned to `v1.2.0-rc.4` |
| `v1` Text/List/error/style contracts | Accepted historical baseline |
| `v1.1` plans | Historical and completed |
| `v1.2` plan | Living release ledger |
| Memory and Task/Channel MVP contracts | Executable experimental runtime MVP |
| Time, ByteSize, Angle, Vector contracts | Executable experimental runtime MVP |
| Systems Additions | Time/units and owning File implemented; Port, Socket, and device APIs remain future |
| Visual Core / Canvas | Experimental Canvas v0 with headless rendering and bitmap text, Win32 presenter, and frame input |
| CLI RFC v0.1 | Historical and superseded by the current reference |

## Main design/implementation gaps

### Memory and ownership

The implemented region slice supports fixed capacity by default, segmented
`allow grow`, child regions, root-only static
regions, `place in`, `reset()`, dynamic-payload escape checks, and thread-local
active regions. `Canvas`, `Window`, `Interrupt`, and owning `Channel` handles
share explicit `move` transfer with branch/loop checks and deterministic
cleanup.

An embedded allocator backend, first-class
references, and a general lifetime calculus are not implemented. `Memory`
remains a non-movable region capability and `Task` retains consume-through-
`wait`.

### Task and Channel

The runtime uses Win32/pthread native threads, linear owning handles, mandatory
`wait`, cooperative stop, and bounded FIFO channels with
`send/receive/try_send/close`, drain-after-close, cancellation-aware blocking
operations, Duration-bounded `send_for/receive_for`, and path-sensitive timed
Task wait. The experimental ESP-IDF backend uses FreeRTOS Task/Queue; scheduler
abstraction, async/await, task groups, and select remain future work.

### Specialized types

Time/Duration, ByteSize, Angle, and Vec2/Vec3/Vec4 execute end-to-end but remain
experimental because their APIs are not frozen. Wall clock/calendar, general
unit algebra, generic/SIMD vectors, and matrices are absent; basic angle
normalization is implemented.

### Labels and tags

The gap is closed with two nominal forms. `label` requires an explicit numeric
discriminant for every variant, while `tag` defines symbolic variants without a
user-visible number. Both forms pass parser, semantic, formatter, module, and C
lowering; `ErrorCode` remains the special label that starts with `Ok = 0`.

### Modules and I/O

Relative path imports, direct-import-only visibility, and
`import "./x.skd" as alias` work. Local path dependencies in `[dependencies]`
also support `import "package/path/file.skd"` with root confinement. Git/registry
resolution, transitive dependency graphs, lock files, and re-exports do not.
The current I/O model is deliberately small and
synchronous; an old stream idea is not an accepted roadmap commitment.
Named `on error failure` handlers expose a scoped, immutable `ErrorInfo`
with a typed `ErrorReason`; this is not a general exception system.

The bounded C ABI now also includes by-value `external struct` declarations
with fixed scalar fields and ordinary C layout, and opaque owning
`external resource` handles. Packed/custom layout, callbacks, and header
verification remain future FFI work.

### Embedded and Canvas

The host MVP implements typed periodic `Interrupt` and a strict interrupt-safe
handler subset. The experimental `esp32-idf` backend adds FreeRTOS
Task/Channel, static allocation, hardware GPTimer/GPIO, ISR-safe `try_send`,
and project/build/flash tooling. It still needs real-device or HIL validation.
Canvas v0 provides `Color`, `Rect`, a software `Canvas`, deterministic
drawing/checksum, bitmap text/measure_text, a Win32 `Window` presenter, and frame
snapshots for keyboard and mouse input. Ordered events, text input, images,
transforms, and other presenters remain future. The Image API, sprite scale
and rotation are deferred until a separate design review.

### Desktop cost audit

The [type cost audit](type-cost-audit.md) distinguishes mandatory value
copies from measured avoidable work. The log analyzer adds an application
check on top of the Text/Path, Memory, aggregate, concurrency and Win32
presenter probes. It uses heap storage and does not measure regional I/O.
Local Linux filesystem and Clang checks, macOS/ARM64 cost measurements,
and future window backends remain separate. Embedded is out of scope for
this checkpoint.

`constant` prevents rebinding; it does not guarantee compile-time evaluation
or the absence of a RAM object. No textual `#define` equivalent is planned
as part of this checkpoint.

## Priority after the 2026-07-30 checkpoint

1. Extend the first lifecycle explain-chain with path reasons and scope cleanup.
2. Consider `select` only after the ordinary and timed blocking boundaries are
   stable.
3. Add long-lived File/Port/device handles only together with concrete APIs.
4. Validate the ESP32/FreeRTOS vertical slice on hardware and add CI/HIL,
   static storage policy, and manifest stack/priority/core controls.
5. Keep `Ring`/bounded `Pool` as research candidates until real use cases
   justify them.
6. Grow Canvas with ordered events, text input/images, and additional presenters;
   bitmap text/measure_text are already implemented.
7. The bounded C ABI slice includes `external fn`, fixed scalar values,
   call-scoped `view`/`edit Buffer(T)`, and manifest native sources/libraries.
   Continue remote package/module ergonomics, lockfiles, custom struct layout, opaque
   handles, and visible ownership of long-lived C resources. Resource declaration
   syntax must be tested against real C libraries before it is frozen.

In parallel, the tooling track now has its first structured analysis facts and a
source-order ownership/resource/Task/Memory lifecycle chain in the TUI. Next are
dedicated Task/Channel/Memory views, path-sensitive explanations, and source
mapping plus debug probes for the first breakpoint/step/locals workflow. The
same engine must serve CLI, TUI, future LSP, and CI.

Every new form must update parser, semantic, codegen/runtime, formatter,
highlighting, quick reference, syntax status, and positive/negative/e2e tests.
Forms that create lifecycle, blocking, or ownership facts must also update the
structured analysis consumers.
