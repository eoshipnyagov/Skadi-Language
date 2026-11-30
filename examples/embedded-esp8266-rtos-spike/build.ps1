$ErrorActionPreference = 'Stop'
$project = Split-Path -Parent $MyInvocation.MyCommand.Path
$repo = (Resolve-Path (Join-Path $project '..\..')).Path
$pio = Join-Path $env:USERPROFILE '.platformio\penv\Scripts\platformio.exe'

Push-Location $project
try {
    cargo run --manifest-path (Join-Path $repo 'Cargo.toml') -p skadi-cli -- embedded prepare
    if ($LASTEXITCODE -ne 0) { throw 'Skadi prepare failed' }

    $source = Get-Content -LiteralPath 'build\esp32-idf\main\skadi_program.c' -Raw
    $changes = @(
        @('#define SK_THREAD_LOCAL _Thread_local', '#define SK_THREAD_LOCAL'),
        @('abort();', 'for (;;) {}'),
        @('exit(1);', 'for (;;) {}')
    )
    foreach ($pair in $changes) {
        if (-not $source.Contains($pair[0])) { throw "Generated C anchor missing: $($pair[0])" }
        $source = $source.Replace($pair[0], $pair[1])
    }
    $source = '#include "skadi_compat.h"' + "`n" + $source
    Set-Content -LiteralPath 'firmware\skadi_program.c' -Value $source -NoNewline

    & $pio run -e nodemcuv2
    if ($LASTEXITCODE -ne 0) { throw 'ESP8266 RTOS build failed' }
} finally {
    Pop-Location
}
