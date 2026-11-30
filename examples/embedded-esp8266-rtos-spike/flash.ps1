param([string]$Port = 'COM3')

$ErrorActionPreference = 'Stop'
$project = Split-Path -Parent $MyInvocation.MyCommand.Path
$packages = Join-Path $env:USERPROFILE '.platformio\packages'
$esptool = Join-Path $packages 'tool-esptoolpy\esptool.py'
$python = Join-Path $env:USERPROFILE '.platformio\penv\Scripts\python.exe'
$sdk = Join-Path $packages 'framework-esp8266-rtos-sdk'
$out = Join-Path $project '.pio\build\nodemcuv2'
$patched = Join-Path $env:TEMP 'skadi-esptool-no-reconfigure.py'
$images = @(
    @('0x20000', (Join-Path $out 'firmware.bin.irom0text.bin')),
    @('0x3fc000', (Join-Path $sdk 'bin\esp_init_data_default.bin')),
    @('0x3fe000', (Join-Path $sdk 'bin\blank.bin')),
    @('0x0', (Join-Path $out 'firmware.bin'))
)
foreach ($image in $images) {
    if (-not (Test-Path -LiteralPath $image[1])) { throw "Flash image missing: $($image[1]); run .\build.ps1 first." }
}

# A temporary copy avoids CH340 error 31 on changes to serial timeouts.
$source = Get-Content -LiteralPath $esptool -Raw
$changes = @(
    @('serial.serial_for_url(port)', 'serial.serial_for_url(port, timeout=1)'),
    @('self._port.write_timeout = DEFAULT_SERIAL_WRITE_TIMEOUT', 'pass  # retain the initial port settings'),
    @('self._port.timeout = new_timeout', 'pass  # retain the initial timeout'),
    @('self._port.timeout = saved_timeout', 'pass  # retain the initial timeout')
)
foreach ($pair in $changes) {
    if (-not $source.Contains($pair[0])) { throw "Expected esptool line not found: $($pair[0])" }
    $source = $source.Replace($pair[0], $pair[1])
}
[System.IO.File]::WriteAllText($patched, $source)
$flashArgs = @('--before', 'default_reset', '--after', 'hard_reset', '--chip', 'esp8266', '--port', $Port, '--baud', '115200', '--connect-attempts', '2', 'write_flash')
foreach ($image in $images) { $flashArgs += $image }
& $python $patched @flashArgs
if ($LASTEXITCODE -ne 0) { throw "Flash failed on $Port" }
