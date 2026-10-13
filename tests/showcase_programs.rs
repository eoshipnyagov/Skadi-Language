use v01::semantic_analysis::semantic_style_warnings;
use v01::{
    codegen::transpile_unicode_program_to_c_with_options, lexer::lex, parser::parse_program,
};

fn compile_pipeline(source: &str) -> String {
    let program = parse_program(&lex(source).expect("lex showcase")).expect("parse showcase");
    let warnings = semantic_style_warnings(&program);
    assert!(warnings.is_empty(), "showcase style warnings: {warnings:?}");
    let c = transpile_unicode_program_to_c_with_options(&program, Default::default())
        .expect("showcase must use the current frontend and Unicode ABI")
        .c_code;
    assert!(!c.contains("SkTextOwner") && !c.contains("SkTextArgument"));
    assert!(c.contains("/* SK-STMT@"));
    c
}

macro_rules! showcase {
    ($test:ident, $file:literal, [$($feature:literal),+ $(,)?]) => {
        #[test]
        fn $test() {
            let source = include_str!(concat!("../benchmarks/", $file, ".skd"));
            let c = compile_pipeline(source);
            $(assert!(c.contains($feature), "{}: missing {}", $file, $feature);)+
        }
    };
}

// Native and CLI suites pin observable behavior; these checks pin runtime/ABI
// selection without snapshotting compiler-generated temporary identifiers.
showcase!(
    showcase_tree_compiles,
    "bench_01_tree",
    [
        "SkUnicodePathList",
        "sk_unicode_fs_list(",
        "sk_unicode_path_join(",
        "sk_unicode_fs_is_dir(",
        "int main(int argc, char **argv)"
    ]
);
showcase!(
    showcase_read_stats_compiles,
    "bench_02_read_stats",
    [
        "sk_unicode_read_path(",
        "sk_unicode_binding_slice(",
        "sk_unicode_find("
    ]
);
showcase!(
    showcase_find_count_compiles,
    "bench_03_find_count",
    [
        "sk_unicode_find(",
        "sk_unicode_binding_slice(",
        "sk_unicode_arguments("
    ]
);
showcase!(
    showcase_sum_ints_compiles,
    "bench_04_sum_ints",
    [
        "SkUnicodePodList_int",
        "sk_unicode_pod_list_int_push(",
        "sk_num_add_int("
    ]
);
showcase!(
    showcase_push_pop_compiles,
    "bench_05_push_pop",
    [
        "SkUnicodePodList_int",
        "sk_unicode_pod_list_int_pop(",
        "sk_num_mod_int("
    ]
);
showcase!(
    showcase_struct_account_compiles,
    "bench_06_struct_account",
    [
        "SkUnicodeRecord_",
        "sk_unicode_binding_take(",
        "sk_num_sub_int("
    ]
);
showcase!(
    showcase_struct_list_compiles,
    "bench_07_struct_list",
    [
        "SkUnicodeAggregateList_",
        "sk_unicode_record_",
        "sk_unicode_aggregate_list_"
    ]
);
showcase!(
    showcase_path_list_helpers_compiles,
    "bench_08_path_list_helpers",
    [
        "SkUnicodePathList",
        "sk_unicode_fs_list(",
        "sk_unicode_path_join(",
        "sk_unicode_fs_is_dir("
    ]
);
showcase!(
    showcase_math_navigation_compiles,
    "bench_09_math_navigation",
    ["cosf(", "sinf(", "atan2f(", "sk_math_clamp_float("]
);
showcase!(
    showcase_v1_1_toolbox_compiles,
    "bench_10_v1_1_toolbox",
    [
        "SkUnicodeAggregateList_",
        "SK_UNICODE_FAILURE_USER",
        "sk_unicode_binding_drop(&",
        "sk_math_clamp_float("
    ]
);
showcase!(
    showcase_task_channel_pipeline_compiles,
    "bench_11_task_channel_pipeline",
    [
        "sk_unicode_task_allocate(",
        "sk_task_start(",
        "sk_channel_receive_raw(",
        "sk_unicode_message_record_"
    ]
);
showcase!(
    showcase_systems_pipeline_compiles,
    "bench_12_systems_pipeline",
    [
        "sk_mem_region_init(",
        "sk_mem_set_active(",
        "sk_current_task",
        "sk_unicode_message_record_"
    ]
);
showcase!(
    showcase_time_budget_compiles,
    "bench_13_time_budget",
    [
        "sk_time_sleep(",
        "sk_time_elapsed(",
        "sk_unicode_task_allocate("
    ]
);
showcase!(
    showcase_byte_size_budget_compiles,
    "bench_14_byte_size_budget",
    [
        "SkUnicodePodList_bytesize",
        "sk_mem_region_init(",
        "sk_unicode_binding_drop(&"
    ]
);
showcase!(
    showcase_angle_navigation_compiles,
    "bench_15_angle_navigation",
    ["SkUnicodePodList_angle", "atan2f(", "cosf(", "sinf("]
);
showcase!(
    showcase_vector_navigation_compiles,
    "bench_16_vector_navigation",
    ["sk_vec2_normalize(", "sk_vec3_cross(", "sk_vec4_normalize("]
);
showcase!(
    showcase_canvas_palette_compiles,
    "bench_17_canvas_palette",
    [
        "sk_canvas_fill_rect(",
        "sk_canvas_circle(",
        "sk_canvas_checksum("
    ]
);
showcase!(
    showcase_bit_registers_compiles,
    "bench_18_bit_registers",
    [
        "sk_bit_set_u8(",
        "sk_bit_or_u16(",
        "sk_bit_shift_right_i8(",
        "SC-RT-340"
    ]
);
showcase!(
    showcase_file_resource_compiles,
    "bench_19_file_resource",
    [
        "SkUnicodeFile",
        "sk_unicode_file_open(",
        "sk_unicode_file_read_all(",
        "sk_unicode_file_close(",
        "sk_unicode_file_drop(&"
    ]
);
