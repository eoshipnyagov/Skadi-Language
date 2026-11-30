# NodeMCU ESP8266 smoke experiment

For the hardware `Interrupt -> Channel -> Task` experiment, see
[ESP8266 RTOS compatibility experiment](../embedded-esp8266-rtos-spike/README.md).

This exercises Skadi language code and the C ABI on a NodeMCU v3 / ESP8266.
The Skadi program runs six LED pulses and reports a cumulative square checksum
over serial. The final line should be `step=0 checksum=91`.

This is a bridge through Skadi's **host C generator** and an Arduino board
adapter. It is not an ESP8266 implementation of Skadi's ESP32-IDF target.
`Task`, `Channel`, `Interrupt`, and ESP-IDF runtime services are not tested.

Requirements: Rust/Cargo, PlatformIO with the `espressif8266` Arduino platform,
and a NodeMCU compatible board. Run from PowerShell:

```powershell
.\build.ps1
.\flash.ps1 -Port COM3
& "$env:USERPROFILE\.platformio\penv\Scripts\platformio.exe" device monitor --baud 115200 --port COM3
```

COM3 is the port observed during the hardware test; check the current port
after reconnecting the board. `flash.ps1` uses a temporary copy of PlatformIO's
esptool with serial timeouts set when opening COM, because this computer's CH340
driver sometimes rejects later timeout changes. It does not edit PlatformIO.
On systems without this driver issue, `platformio run --target upload` also
works. The monitor command may hit the same CH340 error on this computer.
The onboard LED is active low; the board adapter handles this. The host build
also runs without hardware:

```powershell
& .\build\esp8266_nodemcu_smoke.exe
```

Hardware test: Skadi compilation, host run, PlatformIO ESP8266 build, flash,
and serial output all succeeded. The flashed chip identified as ESP8266EX and
the flash hash verified. Serial output showed steps 1 through 6 with checksums
1, 5, 14, 30, 55, 91, then `step=0 checksum=91`.
