$ErrorActionPreference = 'Stop'
$project = Split-Path -Parent $MyInvocation.MyCommand.Path
$repo = (Resolve-Path (Join-Path $project '..\..')).Path
$pio = Join-Path $env:USERPROFILE '.platformio\penv\Scripts\platformio.exe'

Push-Location $project
try {
    cargo run --manifest-path (Join-Path $repo 'Cargo.toml') -p skadi-cli -- build
    if ($LASTEXITCODE -ne 0) { throw 'Skadi build failed' }

    $generated = Join-Path $project 'build\esp8266_nodemcu_smoke.c'
    $firmware = Join-Path $project 'firmware\skadi_program.c'
    $source = Get-Content -LiteralPath $generated -Raw
    Set-Content -LiteralPath $firmware -Value ("#define main skadi_program_main`n" + $source) -NoNewline

    & $pio run
    if ($LASTEXITCODE -ne 0) { throw 'PlatformIO build failed' }
} finally {
    Pop-Location
}
