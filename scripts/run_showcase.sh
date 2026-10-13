#!/usr/bin/env bash

set -euo pipefail

MODE="${1:-all}"
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"
case "$MODE" in build|smoke|all) ;; *) echo "Usage: $0 [build|smoke|all] [skadi-path]" >&2; exit 2 ;; esac
CLI="$(command -v "${2:-${SKADI_CLI:-skadi}}")"
CLI="$(cd "$(dirname "$CLI")" && pwd)/$(basename "$CLI")"
ARTIFACT_ROOT="$ROOT/target/showcase-cli"

BENCHES=(
  "bench_01_tree|benchmarks/bench_01_tree.skd|benchmarks/showcase-data/tree_fixture|--dirs-only --depth-1"
  "bench_02_read_stats|benchmarks/bench_02_read_stats.skd|.|--input benchmarks/showcase-data/sample_weather.txt"
  "bench_03_find_count|benchmarks/bench_03_find_count.skd|.|--input benchmarks/showcase-data/sample_weather.txt --needle temperature"
  "bench_04_sum_ints|benchmarks/bench_04_sum_ints.skd|.|--small"
  "bench_05_push_pop|benchmarks/bench_05_push_pop.skd|.|--small"
  "bench_06_struct_account|benchmarks/bench_06_struct_account.skd|.|"
  "bench_07_struct_list|benchmarks/bench_07_struct_list.skd|.|"
  "bench_08_path_list_helpers|benchmarks/bench_08_path_list_helpers.skd|benchmarks/showcase-data/tree_fixture|"
  "bench_09_math_navigation|benchmarks/bench_09_math_navigation.skd|.|"
  "bench_10_v1_1_toolbox|benchmarks/bench_10_v1_1_toolbox.skd|.|"
  "bench_11_task_channel_pipeline|benchmarks/bench_11_task_channel_pipeline.skd|.|"
  "bench_12_systems_pipeline|benchmarks/bench_12_systems_pipeline.skd|.|"
  "bench_13_time_budget|benchmarks/bench_13_time_budget.skd|.|"
  "bench_14_byte_size_budget|benchmarks/bench_14_byte_size_budget.skd|.|"
  "bench_15_angle_navigation|benchmarks/bench_15_angle_navigation.skd|.|"
  "bench_16_vector_navigation|benchmarks/bench_16_vector_navigation.skd|.|"
  "bench_17_canvas_palette|benchmarks/bench_17_canvas_palette.skd|.|"
  "bench_18_bit_registers|benchmarks/bench_18_bit_registers.skd|.|"
  "bench_19_file_resource|benchmarks/bench_19_file_resource.skd|.|"
)

build_bench() {
  local name="$1"
  local file="$2"
  local project="$ARTIFACT_ROOT/$name"
  echo "==> Build $name"
  mkdir -p "$project"
  printf '[package]\nname = "%s"\nversion = "0.1.0"\n[build]\nentry = "../../../%s"\n' "$name" "$file" > "$project/Skadi.toml"
  (cd "$project"; "$CLI" check; "$CLI" build)
}

smoke_bench() {
  local name="$1"
  local file="$2"
  local cwd="$3"
  shift 3
  build_bench "$name" "$file"
  local exe="$ARTIFACT_ROOT/$name/build/$name"
  echo "==> Run $name"
  (
    cd "$ROOT/$cwd"
    "$exe" "$@"
  )
}

for bench in "${BENCHES[@]}"; do
  IFS='|' read -r name file cwd args <<<"$bench"
  if [[ "$MODE" == "build" ]]; then
    build_bench "$name" "$file"
  fi
  if [[ "$MODE" == "smoke" || "$MODE" == "all" ]]; then
    if [[ -n "$args" ]]; then
      # shellcheck disable=SC2206
      run_args=($args)
    else
      run_args=()
    fi
    smoke_bench "$name" "$file" "$cwd" "${run_args[@]}"
  fi
done

rm -f "$ROOT/benchmarks/showcase-data/file_resource_output.txt"
echo
echo "Showcase run completed successfully."
