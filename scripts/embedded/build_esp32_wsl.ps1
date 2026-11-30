param(
    [Parameter(Mandatory)][string]$ProjectPath,
    [string]$IdfPath = '/home/eos/.cache/skadi-idf-release/esp-idf-v5.4.3',
    [string]$Distribution = 'Ubuntu'
)

$ErrorActionPreference = 'Stop'
$project = (Resolve-Path -LiteralPath $ProjectPath).Path
$repo = (Resolve-Path (Join-Path $PSScriptRoot '..\..')).Path
Push-Location $project
try {
    cargo run --manifest-path (Join-Path $repo 'Cargo.toml') -p skadi-cli -- embedded prepare
    if ($LASTEXITCODE -ne 0) { throw 'Skadi prepare failed' }
    $linuxProject = & wsl -d $Distribution --exec wslpath -a -u $project
    if ($LASTEXITCODE -ne 0) { throw 'WSL project path conversion failed' }
    $linuxProject = $linuxProject.Trim()
    $linuxBuilder = & wsl -d $Distribution --exec wslpath -a -u (Join-Path $PSScriptRoot 'build_esp32_wsl.sh')
    if ($LASTEXITCODE -ne 0) { throw 'WSL builder path conversion failed' }
    $linuxBuilder = $linuxBuilder.Trim()
    & wsl -d $Distribution --exec bash $linuxBuilder $linuxProject $IdfPath
    if ($LASTEXITCODE -ne 0) { throw 'ESP-IDF build failed' }
} finally {
    Pop-Location
}
