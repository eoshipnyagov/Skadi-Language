//! Historical defect reproducers. Fixed cases run by default; open cases stay ignored.
//! Assertions describe intended behavior; each ignore reason names an open audit entry.
#[path = "support/builtin_cases.rs"]
#[allow(dead_code)]
mod builtin_cases;
#[path = "support/extended_cases.rs"]
mod extended_cases;
#[path = "support/extended_runner.rs"]
#[allow(dead_code)]
mod extended_runner;
#[path = "support/fault_cases.rs"]
mod fault_cases;
mod support;

#[test]
fn kr040_memory_factory_result_cannot_be_used_after_region_clear() {
    let source = r#"
fn make(Memory arena) returns Text List {
    place in arena {
        new Text List values = ["hello"]
        return values
    }
}
Memory arena = memory(32b, allow grow)
new Text List values = make(arena)
arena.clear()
output(values[0])
"#;
    let result = support::frontend(source);
    assert!(
        result.is_err(),
        "KR-040: frontend accepted use of the factory result after its Memory.clear()"
    );
    let error = result.unwrap_err();
    assert!(
        error.contains("SC-SEM-") && error.contains("clear"),
        "{error}"
    );
}

fn native(source: &str, expected: &[&str], poison: bool) {
    let Some(cc) = support::compiler() else {
        return;
    };
    let workspace = support::Workspace::new();
    let c = support::generate(source);
    let c = if poison {
        support::poison_freed_text(&c)
    } else {
        c
    };
    let exe = support::build(&cc, &c, &workspace.0, &[]).unwrap_or_else(|error| panic!("{error}"));
    support::assert_lines(
        &support::execute(&exe, &workspace.0, &["alpha"], ""),
        expected,
    );
}

#[test]
#[ignore = "KR-042: raw Text argument can outlive whole-list storage during edit"]
fn kr042_text_argument_survives_whole_list_replacement_during_the_call() {
    native(
        r#"
fn inspect(Text observed, edit Text List words) {
    words = ["dog"]
    output(observed)
    output(words[0])
}
new Text List words = ["cat"]
inspect(words[0], edit words)
"#,
        &["cat", "dog"],
        false,
    );
}

#[test]
#[ignore = "KR-042: raw Text argument can outlive its heap binding during edit"]
fn kr042_text_argument_survives_edit_of_its_heap_binding_during_the_call() {
    native(
        r#"
fn inspect(Text observed, edit Text current) {
    current = "dog"
    output(observed)
    output(current)
}
new Text text = concat("ca", "t")
inspect(text, edit text)
"#,
        &["cat", "dog"],
        false,
    );
}

#[test]
fn kr001_nested_filesystem_calls_compile_and_run() {
    native(
        "output(fs.is_dir(\"missing\"))\noutput(fs.join(\"\", \"x\"))\n",
        &["false", "x"],
        false,
    );
}

#[test]
fn kr002_args_inside_user_function() {
    native(
        "fn count_args() returns Int {\nnew Text List values = args()\nreturn len(values)\n}\noutput(count_args())\n",
        &["1"],
        false,
    );
}

#[test]
fn kr003_text_index_equality_uses_contents() {
    native(
        "new Text List words = [\"cat\", \"cat\"]\noutput(words[0] == words[1])\noutput(words[0] == \"cat\")\n",
        &["true", "true"],
        false,
    );
}

#[test]
fn kr004_float_literal_classification() {
    native(
        "output(is_nan(0.0))\noutput(is_finite(1.0))\noutput(is_infinite(1.0))\n",
        &["false", "true", "false"],
        false,
    );
}

#[test]
fn kr005_negative_i64_literal_preserves_width() {
    native(
        "new i64 positive = 5000000000\nnew i64 correct = -positive\nnew i64 literal = -5000000000\noutput(literal == correct)\n",
        &["true"],
        false,
    );
}

#[test]
fn kr006_full_width_integer_literals_are_representable() {
    let mut failures = Vec::new();
    for source in [
        "new i64 minimum = -9223372036854775808\n",
        "new u64 maximum = 18446744073709551615\n",
    ] {
        if let Err(error) = support::frontend(source) {
            failures.push(format!("{error}\n{source}"));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn kr007_returned_text_survives_function_exit() {
    native(
        "fn greeting() returns Text {\nnew Text text = concat(\"hel\", \"lo\")\nreturn text\n}\nnew Text value = greeting()\noutput(value)\n",
        &["hello"],
        true,
    );
}

#[test]
fn kr008_owned_text_reassignment_releases_original_allocation() {
    let Some(cc) = support::compiler() else {
        return;
    };
    let c = support::generate(
        "new Text value = concat(\"first\", \" text\")\nvalue = \"second\"\noutput(value)\n",
    );
    let mut failures = Vec::new();
    for observer in [false, true] {
        let c = if observer {
            support::check_heap_allocations_at_exit(&c)
        } else {
            c.clone()
        };
        for flags in [vec![], vec!["-O2"]] {
            if std::panic::catch_unwind(|| {
                let workspace = support::Workspace::new();
                let exe = support::build(&cc, &c, &workspace.0, &flags)
                    .unwrap_or_else(|error| panic!("{error}"));
                support::assert_lines(&support::execute(&exe, &workspace.0, &[], ""), &["second"]);
            })
            .is_err()
            {
                failures.push(format!("observer={observer} flags={flags:?}"));
            }
        }
    }
    assert!(failures.is_empty(), "{failures:?}");
}

#[test]
fn kr009_negative_fixed_width_list_literal() {
    support::frontend("new i8 List values = [-128, 127]\n").unwrap();
}

#[test]
fn kr010_list_methods_through_edit_borrow() {
    native(
        r#"
fn append(edit Int List values) {
    values.push(42)
}
new Int List values = []
append(edit values)
output(len(values))
output(values[0])
"#,
        &["1", "42"],
        false,
    );
}

#[test]
fn kr011_struct_list_text_field_lifetime() {
    native(
        r#"
struct Item {
    Text name
}

new Item List items = []
new Int index = 0
while index < 1 {
    new Text name = concat("hel", "lo")
    new Item item = {name = name}
    items.push(item)
    index = index + 1
}
new Item saved = items[0]
output(saved.name)
"#,
        &["hello"],
        true,
    );
}

#[test]
fn kr012_frontend_sequential_error_handlers_complete_in_bounded_time() {
    let workspace = support::Workspace::new();
    let mut source = String::from("new Int List values = [1]\nnew Int value = 0\n");
    for _ in 0..32 {
        source.push_str("value = values.pop() on error {\nvalue = 0\n}\n");
    }
    let path = workspace.0.join("case.skd");
    std::fs::write(&path, source).unwrap();
    let compiler = std::path::Path::new(env!("CARGO_BIN_EXE_skadi-compiler"));
    let output = support::execute(
        compiler,
        &workspace.0,
        &["--input", path.to_str().unwrap()],
        "",
    );
    assert!(output.status.success(), "{output:?}");
}

#[test]
fn kr013_top_level_bare_return_compiles() {
    native("output(\"done\")\nreturn\n", &["done"], false);
}

#[test]
fn kr014_text_list_pop_compiles_and_preserves_text() {
    native(
        "new Text List values = [\"hello\"]\nnew Text value = \"\"\nvalue = values.pop() on error { output(\"empty\") }\noutput(value)\n",
        &["hello"],
        false,
    );
}

#[test]
fn kr015_zero_byte_size_literal() {
    native(
        "new ByteSize size = 0b\noutput(as_bytes(size))\n",
        &["0"],
        false,
    );
}

#[test]
fn kr016_boolean_methods_and_timeout_flags_preserve_output_type() {
    native(
        "Channel(Int) values = channel(1)\noutput(values.try_send(1))\nnew Int value = 0\nvalue = values.receive_for(0ms) on error { return 1 }\nvalue = values.receive_for(0ms) on error { output(timed_out) }\n",
        &["true", "true"],
        false,
    );
}

#[test]
fn kr017_canvas_checksum_roundtrips_through_declared_int() {
    native(
        "new Canvas frame = canvas(1, 1)\nnew Int checksum = frame.checksum()\noutput(checksum == frame.checksum())\n",
        &["true"],
        false,
    );
}

fn no_leaks(source: &str, expected: &[&str]) {
    let Some(cc) = support::compiler() else {
        return;
    };
    let workspace = support::Workspace::new();
    let c = support::check_heap_allocations_at_exit(&support::generate(source));
    let exe = support::build(&cc, &c, &workspace.0, &[]).unwrap_or_else(|error| panic!("{error}"));
    support::assert_lines(&support::execute(&exe, &workspace.0, &[], ""), expected);
}

#[test]
fn kr018_temporary_text_expression_cleanup() {
    no_leaks(
        "new Text seed = concat(\"\", \"\")\noutput(concat(\"a\", \"b\"))\n",
        &["ab"],
    );
}

#[test]
fn kr019_function_local_list_cleanup() {
    no_leaks(
        "fn process() returns Int {\nnew Int List values = [1, 2]\nreturn len(values)\n}\noutput(process())\n",
        &["2"],
    );
}

#[test]
fn kr020_standalone_nested_text_builtin_compiles() {
    native("output(concat(\"a\", \"b\"))\n", &["ab"], false);
}

#[test]
fn kr021_large_integral_float_literal_preserves_value() {
    native(
        "new f64 literal = 100000000000000000000.0\nnew f64 base = 10.0\nnew f64 computed = base ^ 20.0\noutput(literal == computed)\n",
        &["true"],
        false,
    );
}

#[test]
fn kr022_c_reserved_name_is_valid_skadi_identifier() {
    native("new Int unsigned = 7\noutput(unsigned)\n", &["7"], false);
}

#[cfg(windows)]
#[test]
fn kr022_native_library_function_name_collision() {
    native(
        "fn send(Channel(Int) messages) { messages.send(42) }\nChannel(Int) messages = channel(1)\nTask worker = run send(messages)\nnew Int value = messages.receive()\nwait worker\noutput(value)",
        &["42"],
        false,
    );
}

#[test]
fn kr031_outer_text_binding_assignment_lifetime() {
    native(
        "new Text saved = \"\"\nnew Int i = 0\nwhile i < 1 {\nnew Text text = concat(\"hel\", \"lo\")\nsaved = text\ni = i + 1\n}\noutput(saved)",
        &["hello"],
        true,
    );
}

#[cfg(target_os = "linux")]
#[test]
fn kr022_posix_library_function_name_collision() {
    native(
        "fn index() returns Int { return 42 }\nnew Text List words = [\"x\"]\noutput(index())\noutput(words[0])",
        &["42", "x"],
        false,
    );
}

#[test]
fn kr007_struct_and_task_allocated_text_return_variants() {
    extended_runner::run_defect("KR-007");
}

#[test]
fn kr011_struct_field_assignment_lifetime_variant() {
    extended_runner::run_defect("KR-011");
}

#[test]
fn kr005_i32_minimum_literal_variant() {
    native(
        "new i32 minimum = -2147483648\nnew i32 maximum = 2147483647\noutput(minimum == -maximum - 1)",
        &["true"],
        false,
    );
}

#[test]
fn kr016_task_boolean_output_variant() {
    native(
        "fn ready() returns Bool { return true }\nTask(Bool) task = run ready()\noutput(wait task)",
        &["true"],
        false,
    );
}

#[test]
fn kr019_loop_local_list_cleanup_variants() {
    for case in extended_cases::ownership().into_iter().filter(|case| {
        matches!(
            case.name,
            "loop_list_break_cleanup" | "loop_list_normal_cleanup"
        )
    }) {
        extended_runner::run_case(&case, false);
        extended_runner::run_case(&case, true);
    }
}

#[test]
fn kr020_isolated_text_builtin_variants() {
    let mut failures = Vec::new();
    for case in builtin_cases::cases()
        .into_iter()
        .filter(|case| matches!(case.name, "find" | "slice" | "concat"))
    {
        for wrapped in [false, true] {
            if std::panic::catch_unwind(|| extended_runner::isolated_builtin(&case, wrapped))
                .is_err()
            {
                failures.push(format!("{} wrapped={wrapped}", case.name));
            }
        }
    }
    assert!(
        failures.is_empty(),
        "missing runtime variants: {failures:?}"
    );
}

#[test]
fn kr023_copied_list_bindings_have_safe_cleanup() {
    let case = extended_cases::ownership()
        .into_iter()
        .find(|case| case.name == "list_copy_mutation")
        .unwrap();
    extended_runner::run_case(&case, false);
    extended_runner::run_case(&case, true);
}

#[test]
fn kr024_channel_struct_text_lifetime() {
    extended_runner::run_defect("KR-024");
}

#[test]
fn kr025_nominal_lists_compile_and_run() {
    for case in extended_cases::data()
        .into_iter()
        .filter(|case| matches!(case.name, "label_list_mutation" | "tag_list_mutation"))
    {
        extended_runner::run_case(&case, false);
    }
}

#[test]
fn kr026_nominal_channels_compile_and_run() {
    for case in extended_cases::data()
        .into_iter()
        .filter(|case| matches!(case.name, "label_channel_task" | "tag_channel_task"))
    {
        extended_runner::run_case(&case, false);
    }
}

#[test]
fn kr027_negative_zero_literal_preserves_sign() {
    let case = extended_cases::numbers()
        .into_iter()
        .find(|case| case.name == "negative_zero_ieee_sign")
        .unwrap();
    for formatted in [false, true] {
        extended_runner::run_case(&case, formatted);
    }
}

#[test]
fn kr029_loop_control_flow_cleans_up_allocated_text() {
    let cases: Vec<_> = extended_cases::ownership()
        .into_iter()
        .filter(|case| {
            matches!(
                case.name,
                "loop_text_break_cleanup" | "loop_text_continue_cleanup"
            )
        })
        .collect();
    assert_eq!(cases.len(), 2, "both KR-029 reproducers must run");
    for case in cases {
        for formatted in [false, true] {
            extended_runner::run_case(&case, formatted);
        }
    }
}

#[test]
fn kr032_builtin_write_reports_close_failure() {
    let case = fault_cases::cases()
        .into_iter()
        .find(|case| case.name == "builtin_write_close_error_status")
        .unwrap();
    fault_cases::run(&case);
}

#[test]
fn kr033_indexed_text_oom_uses_region_error_boundary() {
    let case = fault_cases::cases()
        .into_iter()
        .find(|case| case.name == "region_indexed_text_oom_handler")
        .unwrap();
    fault_cases::run(&case);
}

#[test]
fn kr033_fixed_region_indexed_text_overflow_without_injection() {
    native(
        "Memory space = memory.static(256b)\nplace in space {\nnew Text List words = [\"cat\"]\nwords[0] = \"abcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyz\"\n} on error { output(\"oom\") }\nspace.clear()\n",
        &["oom"],
        false,
    );
}

#[test]
fn kr034_independent_region_blocks_keep_separate_scopes() {
    native(
        "Memory space = memory(1kb)\nplace in space {\nnew Int value = 1\noutput(value)\n}\nspace.clear()\nplace in space {\nnew Int value = 2\noutput(value)\n}\n",
        &["1", "2"],
        false,
    );
}

#[test]
fn kr012_frontend_sequential_if_statements_complete_in_bounded_time() {
    let workspace = support::Workspace::new();
    let mut source = String::from("new Int selected = 0\n");
    for index in 0..32 {
        source.push_str(&format!("if selected == {index} {{ output({index}) }}\n"));
    }
    let path = workspace.0.join("case.skd");
    std::fs::write(&path, source).unwrap();
    let compiler = std::path::Path::new(env!("CARGO_BIN_EXE_skadi-compiler"));
    let output = support::execute(
        compiler,
        &workspace.0,
        &["--input", path.to_str().unwrap()],
        "",
    );
    assert!(output.status.success(), "{output:?}");
}
