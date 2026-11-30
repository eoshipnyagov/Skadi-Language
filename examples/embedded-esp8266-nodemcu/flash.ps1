param([string]$Port = 'COM3')

$ErrorActionPreference = 'Stop'
$project = Split-Path -Parent $MyInvocation.MyCommand.Path
$esptool = Join-Path $env:USERPROFILE '.platformio\packages\tool-esptoolpy\esptool.py'
$python = Join-Path $env:USERPROFILE '.platformio\penv\Scripts\python.exe'
$firmware = Join-Path $project '.pio\build\nodemcuv2\firmware.bin'
$patched = Join-Path $env:TEMP 'skadi-esptool-no-reconfigure.py'

if (-not (Test-Path -LiteralPath $firmware)) { throw 'Build the firmware with .\build.ps1 first.' }
$source = Get-Content -LiteralPath $esptool -Raw
$replacements = @(
    @('serial.serial_for_url(port)', 'serial.serial_for_url(port, timeout=1)'),
    @('self._port.write_timeout = DEFAULT_SERIAL_WRITE_TIMEOUT', 'pass  # CH340 rejects live port reconfiguration'),
    @('self._port.timeout = new_timeout', 'pass  # retain the initial timeout'),
    @('self._port.timeout = saved_timeout', 'pass  # retain the initial timeout')
)
foreach ($pair in $replacements) {
    if (-not $source.Contains($pair[0])) { throw "Expected esptool line not found: $($pair[0])" }
    $source = $source.Replace($pair[0], $pair[1])
}
[System.IO.File]::WriteAllText($patched, $source)

& $python $patched --before default_reset --after hard_reset --chip esp8266 --port $Port --baud 115200 --connect-attempts 2 write_flash 0x0 $firmware
if ($LASTEXITCODE -ne 0) { throw "Flash failed on $Port" }
