# ESP8266 RTOS compatibility experiment

This example was built, flashed, and run on a NodeMCU v3 / ESP8266EX. Its Skadi
program creates a bounded `Channel(i32)` and a `Task(i32)`, binds a 250 ms hardware
timer through `on interrupt`, sends events with `try_send` in the ISR, and waits
for the task to receive three events. The observed serial result was:

```text
skadi task/channel total=3
```

The ISR is the only producer. This validates the generated handler, ISR queue
send, normal task receive, result transfer through `wait`, and normal cleanup
for this finite scenario. A separate initial task/channel run summed 1, 2, 3
and produced `total=6`. The interrupt scenario passed on two resets.

## Reproduce on Windows

Requirements: this Skadi checkout, Cargo, PlatformIO, a NodeMCU with 4 MB flash,
and its current COM port. From this directory:

```powershell
.\build.ps1
.\flash.ps1 -Port COM3
python .\monitor_raw.py --port COM3
```

PlatformIO installs `espressif8266@4.1.0` and its legacy RTOS SDK package
`framework-esp8266-rtos-sdk` 1.5.0-beta.5 (FreeRTOS 7.5.2). The UART console is
74880 baud. The flash script writes the executable, flash code, SDK init data,
and SDK parameters at the normal PlatformIO offsets for a 4 MB board.

The tested CH340 driver reported Windows error 31 when tools changed serial
timeouts after opening COM. `flash.ps1` uses a temporary copy of esptool 3.0
with a fixed initial one-second read timeout. It checks the patch anchors and
does not change the installed tool. `monitor_raw.py` uses Windows COM APIs to
capture output after a reset without repeating the failing configuration calls.

## Support boundary

This is an experimental compatibility layer around C emitted by Skadi's
ESP32-IDF generator. `embedded prepare` supplies generated C; its staged CMake
project is not built. PlatformIO builds the C with the ESP8266 SDK and the
headers under `include`. Skadi does not yet have an official `esp8266-rtos`
target or a general ESP8266 runtime.

The example deliberately exercises one worker, one channel, and one periodic
timer. The compatibility layer has material limits:

- Thread-local runtime variables are made global; multiple Skadi workers and
  overlapping Memory contexts are unsafe in this experiment.
- Static allocation, GPIO interrupts, cancellation/stop, and core affinity are
  unsupported. Static queues and GPIO configuration fail; the old SDK has no
  `xTaskAbortDelay` equivalent used here.
- The old `xTaskCreate` interprets the stack argument in words, so the manifest's
  2048-byte setting currently allocates a larger stack. Stack semantics need
  fixing in a real backend.
- The timer adapter supports one auto-reloading timer. ISR sends defer task
  switching until the normal scheduler tick. There is no latency guarantee.
- The monotonic clock shim wraps with the SDK's 32-bit microsecond counter.
- Runtime panic calls are replaced by terminal loops to avoid unavailable
  libc process APIs. Panic recovery is untested.
- This SDK's printf did not handle the generator's `%lld` integer output;
  `board_result(i32)` uses a fixed 32-bit C ABI and `%d` for observable results.

These restrictions must be removed or diagnosed explicitly before enabling
this path for general Skadi programs. The compiler and normal ESP32 backend
are unchanged by this example.
