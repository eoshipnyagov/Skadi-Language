#!/usr/bin/env bash
set -uo pipefail

repo=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)
cd -- "$repo" || exit 1
mode=${1:-both}
if [[ "$mode" != asan && "$mode" != tsan && "$mode" != both ]]; then
    printf 'Usage: bash scripts/run_sanitizer_audit.sh [asan|tsan|both]\n' >&2
    exit 2
fi
if [[ $(uname -s) != Linux ]]; then
    printf 'Run this audit on Linux or inside WSL.\n' >&2
    exit 2
fi
if ! command -v cargo >/dev/null 2>&1 && [[ -f "$HOME/.cargo/env" ]]; then
    source "$HOME/.cargo/env"
fi
if ! command -v cargo >/dev/null 2>&1; then
    printf 'Cargo is required inside the Linux/WSL environment.\n' >&2
    exit 2
fi

export CC=${CC:-gcc}
export CARGO_TARGET_DIR=${CARGO_TARGET_DIR:-"$HOME/.cache/skadi-sanitizer-target"}
export SKADI_REQUIRE_NATIVE_TESTS=1
logs="$repo/target/sanitizer-audit"
mkdir -p -- "$logs"
failed=0

run_suite() {
    local name=$1
    shift
    local status=0
    printf 'Running %s; log: %s/%s.log\n' "$name" "$logs" "$name"
    cargo test "$@" > "$logs/$name.log" 2>&1 || status=$?
    tail -n 25 -- "$logs/$name.log"
    if (( status != 0 )); then
        failed=1
        return "$status"
    fi
}

run_asan() {
    export SKADI_AUDIT_SANITIZERS=address,undefined
    export SKADI_REQUIRE_ASAN=1
    export ASAN_OPTIONS=detect_leaks=1:halt_on_error=1
    export UBSAN_OPTIONS=halt_on_error=1:print_stacktrace=1
    unset SKADI_REQUIRE_TSAN TSAN_OPTIONS
    # A working compiler is not proof that sanitizer reports actually work.
    run_suite asan-controls --test sanitizer_audit -- --nocapture || return
    run_suite asan-runtime --test runtime_sanitizer_contracts -- --nocapture || true
    run_suite asan-legacy --test codegen_e2e e2e_sanitized_runtime_stress_list_text_path -- --nocapture || true
    run_suite asan-contracts --no-fail-fast \
        --test builtin_contracts --test composition_contracts \
        --test method_contracts --test numeric_contracts \
        --test audit_contracts --test configured_numeric_audit \
        --test fault_contracts --test workflow_audit \
        --test arithmetic_audit --test scalar_composition_audit \
        --test startup_fault_audit --test release_fix_contracts \
        --test known_regressions --test runtime_dependency_contracts \
        --test scalar_fix_contracts --test loop_cleanup_contracts \
        --test indexed_text_failure_contracts --test scalar_namespace_contracts \
        --test list_lifetime_contracts --test list_copy_contracts \
        --test factory_provenance_contracts --test text_assignment_contracts \
        --test payload_ownership_contracts --test text_index_conversion_contracts \
        --test slice_length_contracts --test type_cost_contracts \
        --test list_text_cost_contracts --test list_snapshot_lifetime_contracts \
        --test text_argument_lifetime_contracts \
        --test list_reclamation_contracts \
        --test temporary_frame_contracts \
        --test canvas_geometry_contracts --test canvas_image_raster \
        --test canvas_batch_probe --test contextual_literal_contracts \
        --test io_snapshot_cost_contracts \
        --test borrowed_method_contracts --test channel_reject_cost_contracts \
        --test struct_cost_contracts \
        --test text_metadata_contracts --test lifecycle_stress_audit \
        -- --nocapture || true
}

run_tsan() {
    export SKADI_AUDIT_SANITIZERS=thread
    export SKADI_REQUIRE_TSAN=1
    export TSAN_OPTIONS=halt_on_error=1:exitcode=66
    unset SKADI_REQUIRE_ASAN ASAN_OPTIONS UBSAN_OPTIONS
    run_suite tsan-controls --test sanitizer_audit -- --nocapture || return
    run_suite tsan-runtime --test task_model_sanitizer --test workflow_audit --test lifecycle_stress_audit -- --nocapture || true
    run_suite tsan-stress --test audit_contracts e2e_concurrency_stress_schedules -- --nocapture || true
    run_suite tsan-args --test runtime_dependency_contracts args_are_process_wide -- --nocapture || true
    run_suite tsan-scalars --test scalar_fix_contracts -- --nocapture || true
    run_suite tsan-loop-cleanup --test loop_cleanup_contracts worker_loop -- --nocapture || true
    run_suite tsan-indexed-task-boundary --test indexed_text_failure_contracts implicit_failure_recovery -- --nocapture || true
    run_suite tsan-names --test scalar_namespace_contracts user_functions_do_not_share -- --nocapture || true
    run_suite tsan-checksum --test scalar_namespace_contracts canvas_checksum_matches -- --nocapture || true
    run_suite tsan-canvas-batch --test canvas_batch_probe -- --nocapture || true
    run_suite tsan-list-lifetime --test list_lifetime_contracts worker_local_lists -- --nocapture || true
    run_suite tsan-text-return --test list_lifetime_contracts text_result_through_task -- --nocapture || true
    run_suite tsan-list-copy --test list_copy_contracts concurrent_workers -- --nocapture || true
    run_suite tsan-text-assignment --test text_assignment_contracts task_wait_and_timed_wait -- --nocapture || true
    run_suite tsan-text-readers --test text_argument_lifetime_contracts worker_local_guards -- --nocapture || true
    run_suite tsan-payload-ownership --test payload_ownership_contracts -- --nocapture || true
}

if [[ "$mode" == asan || "$mode" == both ]]; then run_asan || failed=1; fi
if [[ "$mode" == tsan || "$mode" == both ]]; then run_tsan || failed=1; fi
printf 'Sanitizer audit exit status: %s (nonzero reports failed tests, not fixes).\n' "$failed"
exit "$failed"
