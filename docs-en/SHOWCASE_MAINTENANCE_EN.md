# Showcase Suite Maintenance

Repository fixtures, whole-suite builds, and release smoke checks.
The user [example catalog](../user/showcases.en.md) is separate.


This page collects 19 small showcase programs and several focused project
examples for the current Skadi toolchain.

They serve three roles:

- validate that real programs still pass through the current `Skadi -> C -> executable` path;
- act as a readable product-facing language showcase;
- provide a fast smoke set after compiler and runtime changes.

## Included programs

1. `bench_01_tree.skd`
   Recursive directory walk with `fs.list`, `fs.join`, `fs.is_dir`, and `when`.
2. `bench_02_read_stats.skd`
   Reads a file and prints basic text statistics.
3. `bench_03_find_count.skd`
   Counts substring matches in file content.
4. `bench_04_sum_ints.skd`
   Fills an integer list and computes a sum.
5. `bench_05_push_pop.skd`
   Uses a list as a stack with `pop() on error`.
6. `bench_06_struct_account.skd`
   Minimal struct-and-method example with `my.field` and dot-call syntax.
7. `bench_07_struct_list.skd`
   Iterates over a `Struct List` and calls methods on list elements.
8. `bench_08_path_list_helpers.skd`
   Small path-list utility with `fs.list`, `fs.join`, and `fs.is_dir`.
9. `bench_09_math_navigation.skd`
   Compact math/navigation showcase including an explicit `f64` computation.
10. `bench_10_v1_1_toolbox.skd`
    Combined `v1.1` showcase for danger calls, lists, structs, `when`, and math.
11. `bench_11_task_channel_pipeline.skd`
    Executable `v1.3` concurrency showcase with `Task`, `Task(Float)`, a bounded
    capacity-one `Channel(Reading)`, backpressure, and blocking send/receive.
12. `bench_12_systems_pipeline.skd`
    Combined `v1.3` systems showcase for fixed-capacity `Memory`, `place in`,
    Task/Channel, thread-local runtime contexts, and safe region boundaries.
13. `bench_13_time_budget.skd`
    Monotonic time-budget showcase with `Time`, `Duration`, `now`, `elapsed`,
    `us/ms/s`, scalar arithmetic, exact conversion, `sleep`, and `Task(Duration)`.
14. `bench_14_byte_size_budget.skd`
    Nominal `ByteSize` calculation through `tb`, scalar arithmetic, ratios,
    exact conversion, a `ByteSize List`, and dynamic Memory integration.
15. `bench_15_angle_navigation.skd`
    Nominal `Angle` navigation with `deg/rad` literals, scalar arithmetic,
    complete basic trigonometry, normalization, explicit conversion, and an
    `Angle List`.
16. `bench_16_vector_navigation.skd`
    `Vec2/Vec3/Vec4` navigation with component access, vector/scalar arithmetic,
    normalization, distance, length, and `Vec3` cross product.
17. `bench_17_canvas_palette.skd`
    Headless Canvas v0 scene with color helpers, shape primitives, alpha
    blending, clipping, and a deterministic framebuffer checksum.
18. `bench_18_bit_registers.skd`
    Fixed-width control-register operations with radix literals, checked bit
    indexes, a logical right shift of a signed bit pattern, explicit wrapping,
    checked float/integer conversion through `on error`, and safe `f64`
    widening.
19. `bench_19_file_resource.skd`
    Explicit owning `File` lifecycle with nominal modes, fallible open/read/
    write/close, early close, and automatic scope cleanup.

Focused native examples also cover:

- `examples/canvas-input/` for Win32 frame input, keyboard and mouse button
  transitions, and a small interactive Canvas scene;
- `examples/memory/positive/06_extended_regions.skd` for grow/drop policies,
  child regions, and static storage;
- `examples/ownership/01_move_canvas_factory.skd` for resource factories and
  explicit Canvas ownership transfer;
- `examples/concurrency/03_cancel_blocked_channel.skd` for stopping a task that
  is blocked on an empty channel;
- `examples/concurrency/04_timed_channel.skd` for Duration-bounded
  `send_for`/`receive_for` and `timed_out` handling;
- `examples/concurrency/05_timed_task_wait.skd` for conditional Task-handle
  consumption across success and timeout paths.
- `examples/embedded-esp32-blink/` for the ESP-IDF vertical path: hardware
  GPTimer, `on interrupt`, ISR-safe `try_send`, Task, GPIO, and serial output.
  Structural and staging smoke does not require the SDK; hardware smoke does.
- `examples/c-abi/` for a manifest project using `external fn`, a native C
  source, fixed-width values, a by-value `external struct`, an opaque owning
  `external resource`, and `view`/`edit Buffer(u8)` at the ABI boundary.
- `examples/packages/` contains two minimal manifest projects: the application
  declares a sibling dependency and imports `math_kit/src/answer.skd` through
  the local package resolver.

## Stable showcase fixtures

The repository includes reproducible fixture data in `benchmarks/showcase-data/`:

- `sample_weather.txt` is used by `bench_02_read_stats.skd` and `bench_03_find_count.skd`;
- `tree_fixture/` is used by `bench_01_tree.skd` and `bench_08_path_list_helpers.skd`.

These fixtures are shared by smoke scripts and e2e showcase tests.

## Build and smoke scripts

Windows / PowerShell:

```powershell
.\scripts\run_showcase.ps1 -Mode build
.\scripts\run_showcase.ps1 -Mode smoke
.\scripts\run_showcase.ps1 -Mode all
```

POSIX shell:

```bash
./scripts/run_showcase.sh build
./scripts/run_showcase.sh smoke
./scripts/run_showcase.sh all
```

## Coverage notes

The scripts use installed `skadi` through the current Unicode backend, not the
raw compiler driver. Select another executable with PowerShell `-CliPath`, the
shell script's second argument, or `SKADI_CLI`. Manifests and binaries live in
`target/showcase-cli/<name>`. Smoke always rebuilds and checks exit status so
stale artifacts cannot hide frontend/toolchain failures.

`cargo test -p skadi-cli --test showcases` checks all 19 maintained programs
through format/check/build, project execution and quick-run, with observable
output assertions. Program arguments use quick-run or the built executable;
project `run` currently accepts build options only.

- compile-pipeline showcase tests cover `bench_01..19`;
- native build tests cover `bench_01..19`;
- runtime e2e coverage is split into:
  - CLI-driven showcase subset `bench_01..05`,
  - stable showcase subset `bench_06..09`,
  - dedicated `bench_10` showcase e2e,
  - native Task/Channel and combined systems coverage through `bench_11..12`,
  - time, byte-size, angle, vector, Canvas, bit, and File coverage through `bench_13..19`.

See the [Concurrency Guide](../user/concurrency.md) for Task/Channel lifecycle,
multi-worker, cancellation, timed-wait patterns, and the experimental ESP-IDF
backend.

Russian remains the primary source of truth for the full showcase documentation.
