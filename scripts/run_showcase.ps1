param(
    [ValidateSet("build", "smoke", "all")]
    [string]$Mode = "all",
    [switch]$StopOnError,
    [string]$CliPath = "skadi"
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

$root = Split-Path -Parent $PSScriptRoot
Set-Location $root
$cli = (Get-Command $CliPath -CommandType Application -ErrorAction Stop | Select-Object -First 1).Source
$artifactRoot = Join-Path $root "target/showcase-cli"

$benches = @(
    @{ name = "bench_01_tree"; file = "benchmarks/bench_01_tree.skd"; args = @("--dirs-only", "--depth-1"); cwd = "benchmarks/showcase-data/tree_fixture" },
    @{ name = "bench_02_read_stats"; file = "benchmarks/bench_02_read_stats.skd"; args = @("--input", "benchmarks/showcase-data/sample_weather.txt") },
    @{ name = "bench_03_find_count"; file = "benchmarks/bench_03_find_count.skd"; args = @("--input", "benchmarks/showcase-data/sample_weather.txt", "--needle", "temperature") },
    @{ name = "bench_04_sum_ints"; file = "benchmarks/bench_04_sum_ints.skd"; args = @("--small") },
    @{ name = "bench_05_push_pop"; file = "benchmarks/bench_05_push_pop.skd"; args = @("--small") },
    @{ name = "bench_06_struct_account"; file = "benchmarks/bench_06_struct_account.skd"; args = @() },
    @{ name = "bench_07_struct_list"; file = "benchmarks/bench_07_struct_list.skd"; args = @() },
    @{ name = "bench_08_path_list_helpers"; file = "benchmarks/bench_08_path_list_helpers.skd"; args = @(); cwd = "benchmarks/showcase-data/tree_fixture" },
    @{ name = "bench_09_math_navigation"; file = "benchmarks/bench_09_math_navigation.skd"; args = @() },
    @{ name = "bench_10_v1_1_toolbox"; file = "benchmarks/bench_10_v1_1_toolbox.skd"; args = @() },
    @{ name = "bench_11_task_channel_pipeline"; file = "benchmarks/bench_11_task_channel_pipeline.skd"; args = @() },
    @{ name = "bench_12_systems_pipeline"; file = "benchmarks/bench_12_systems_pipeline.skd"; args = @() },
    @{ name = "bench_13_time_budget"; file = "benchmarks/bench_13_time_budget.skd"; args = @() },
    @{ name = "bench_14_byte_size_budget"; file = "benchmarks/bench_14_byte_size_budget.skd"; args = @() },
    @{ name = "bench_15_angle_navigation"; file = "benchmarks/bench_15_angle_navigation.skd"; args = @() },
    @{ name = "bench_16_vector_navigation"; file = "benchmarks/bench_16_vector_navigation.skd"; args = @() },
    @{ name = "bench_17_canvas_palette"; file = "benchmarks/bench_17_canvas_palette.skd"; args = @() },
    @{ name = "bench_18_bit_registers"; file = "benchmarks/bench_18_bit_registers.skd"; args = @() },
    @{ name = "bench_19_file_resource"; file = "benchmarks/bench_19_file_resource.skd"; args = @() }
)

function Invoke-Step {
    param(
        [string]$Label,
        [scriptblock]$Action
    )
    Write-Host "==> $Label"
    & $Action
}

function Build-Bench {
    param($bench)
    $project = Join-Path $artifactRoot $bench.name
    Invoke-Step "Build $($bench.name)" {
        New-Item -ItemType Directory -Path $project -Force | Out-Null
        $entry = "../../../$($bench.file)" | ConvertTo-Json -Compress
        $manifest = "[package]`nname = `"$($bench.name)`"`nversion = `"0.1.0`"`n[build]`nentry = $entry`n"
        [System.IO.File]::WriteAllText((Join-Path $project "Skadi.toml"), $manifest, [System.Text.UTF8Encoding]::new($false))
        Push-Location $project
        try {
            & $cli check
            if ($LASTEXITCODE -ne 0) { throw "CLI check failed for $($bench.name)" }
            & $cli build
            if ($LASTEXITCODE -ne 0) { throw "CLI build failed for $($bench.name)" }
        } finally {
            Pop-Location
        }
    }
}

function Smoke-Bench {
    param($bench)
    # Always rebuild: a stale executable must not hide a frontend/toolchain failure.
    Build-Bench $bench
    $exePath = Join-Path $artifactRoot "$($bench.name)/build/$($bench.name).exe"
    Invoke-Step "Run $($bench.name)" {
        $benchCwd = $root
        if ($bench.ContainsKey("cwd")) {
            $benchCwd = Join-Path $root $bench.cwd
        }
        Push-Location $benchCwd
        try {
            & $exePath @($bench.args)
            if ($LASTEXITCODE -ne 0) { throw "Runtime failed for $($bench.name) (exit $LASTEXITCODE)" }
        } finally {
            Pop-Location
        }
    }
}

$errors = @()
foreach ($bench in $benches) {
    try {
        if ($Mode -eq "build") {
            Build-Bench $bench
        }
        if ($Mode -in @("smoke", "all")) {
            Smoke-Bench $bench
        }
    } catch {
        $msg = "$($bench.name): $($_.Exception.Message)"
        Write-Host "ERROR: $msg" -ForegroundColor Red
        $errors += $msg
        if ($StopOnError) { break }
    }
}

if ($errors.Count -gt 0) {
    Write-Host ""
    Write-Host "Completed with errors:" -ForegroundColor Yellow
    $errors | ForEach-Object { Write-Host " - $_" -ForegroundColor Yellow }
    exit 1
}

Write-Host ""
Remove-Item -LiteralPath (Join-Path $root "benchmarks/showcase-data/file_resource_output.txt") -Force -ErrorAction SilentlyContinue
Write-Host "Showcase run completed successfully." -ForegroundColor Green
