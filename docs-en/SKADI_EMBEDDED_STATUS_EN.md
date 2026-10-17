# Embedded Platform Status

Skadi `v1.2` includes its first experimental ESP32/ESP-IDF target. This is a
working compiler and CLI slice, but not yet a hardware release-tested MCU
toolchain.

## Direction

The goal is not to expose FreeRTOS as a separate user feature. FreeRTOS,
ESP-IDF, or another RTOS remains a target backend detail. Skadi source keeps
using `Task`, `Channel`, `Duration`, `Memory`, and `on interrupt` instead of
RTOS-specific task, queue, or tick APIs.

## Implemented slice

- experimental `esp32-idf` target with a 32-bit default `Int`;
- ESP-IDF `app_main` generation;
- Duration, sleep, and monotonic time over FreeRTOS and ESP Timer;
- Task and bounded Channel backends using FreeRTOS tasks and queues;
- cooperative stop, wait, timed wait, and Channel-close checks every RTOS tick;
- `interrupts.periodic(Duration)` over hardware GPTimer;
- `interrupts.gpio(pin, InterruptEdge.*, GpioPull.*)` over the GPIO ISR service;
- a real ISR handler for `on interrupt` and ISR-safe `Channel.try_send`;
- manifest chip, allocation, task stack size, priority, and core selection;
- static Task context/TCB/stack/completion and Channel queue storage;
- reproducible ESP-IDF project staging with declared native board adapters;
- CLI prepare, build, flash, and monitor commands;
- the `examples/embedded-esp32-blink` and `examples/embedded-esp32-gpio` examples.

Generated C uses FreeRTOS and ESP-IDF directly, but the Skadi source contains no
RTOS types or handles.

## Running the example

Install ESP-IDF 5.4+ and activate an environment that provides `idf.py` and
`IDF_PATH`.

```powershell
cd examples/embedded-esp32-blink
skadi embedded prepare
skadi embedded build
skadi embedded flash --port COM7 --monitor
```

`prepare` does not require the SDK: it checks the Skadi source and stages a
normal ESP-IDF project under `build/esp32-idf`. The other commands invoke
`idf.py`. Set `SKADI_IDF_PY` to use a different launcher.

The generic build path is also available:

```powershell
skadi build --target esp32-idf
```

`--cc` does not apply to this target because ESP-IDF selects the C compiler,
linker, and chip configuration. `run --target esp32-idf` is intentionally
rejected because firmware is not a host process.

## Vertical scenario

The example validates one useful path rather than presenting a collection of
RTOS wrappers:

1. a hardware GPTimer enters through `on interrupt`;
2. the handler performs only interrupt-safe `try_send` into a bounded Channel;
3. a normal Task receives the event, toggles GPIO, and writes serial output;
4. board-specific GPIO stays in a small declared C adapter;
5. the CLI stages, builds, flashes, and monitors one ESP-IDF project.

## Project Settings

```toml
[embedded]
chip = "esp32"
allocation = "static"
task_stack_bytes = 4096
task_priority = 2
task_core = "any"
```

`dynamic` is the default allocation policy. `static` requires a positive integer
literal in `channel(N)`; runtime capacities are rejected with `SC-CG-304`.
`task_core` accepts `"any"`, `"0"`, or `"1"`; ESP-IDF validates chip capabilities.
GPIO edges are `Rising`, `Falling`, `Change`, `Low`, and `High`; pulls are
`None`, `Up`, and `Down`. Normal work and I/O stay outside the ISR.

Static allocation covers control storage, not the entire program: owned
Text/List snapshots, interrupt contexts, and SDK services may still allocate.
Static Text/Path channels are rejected with `SC-CG-303`.

Each source creation site has one static slot. Creating another object while
the previous owner or lease is live fails with `SC-RT-301` for Task or
`SC-RT-311` for Channel without overwriting it. After wait/full cleanup, the
slot is reusable. `close()` alone does not release Channel storage. Use
`allocation = "dynamic"` for multiple live objects from the same creation site.

## Platform matrix

| Platform | Status |
|---|---|
| Windows x64 | Release-tested desktop |
| Linux x64 | Release-tested desktop |
| macOS x64/arm64 | Release-tested desktop |
| ESP32 / ESP-IDF | Experimental; SDK build in CI; local ESP32 ETH01 hardware runs completed, full HIL matrix pending |
| Bare metal MCU | Future research |

## Current limitations

- SDK builds are in CI; local build/flash/monitor runs on ESP32 ETH01 passed
  using embedded-esp32-pi-interrupt, embedded-esp32-modules and
  embedded-esp32-uart-io. This is not hardware coverage of every feature;
- static control storage does not remove allocations from every language value,
  interrupt context, or SDK service;
- `Memory.static` is not a complete embedded allocator contract;
- GPTimer and GPIO interrupts are available; general ADC/PWM/UART/SPI/I2C device
  APIs are not;
- `[native].sources` works, while ESP-IDF `libraries` and `library_paths` are
  rejected in favor of component dependencies;
- args, input/file/directory I/O, Canvas, and Window are rejected before the C
  toolchain with `SC-CG-303`; serial `output` and native adapters are available;
- there are no hard real-time guarantees, emulator/HIL matrix, or embedded
  Canvas backend.

Stack/priority/core/allocation are configured in `Skadi.toml`.
`SKADI_CHANNEL_POLL_TICKS` remains a generated-C integration knob.

The target becomes release-tested only after a real-device build/flash/monitor
smoke, CI or hardware-in-the-loop coverage, and a documented board and pinout.
