//! Open defects, deliberately not fixes. Run with `-- --ignored --nocapture`.
//! Assertions describe intended behavior; each ignore reason names the audit entry.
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
#[ignore = "KR-001: filesystem helpers missed in nested expressions"]
fn kr001_nested_filesystem_calls_compile_and_run() {
    native(
        "output(fs.is_dir(\"missing\"))\noutput(fs.join(\"\", \"x\"))\n",
        &["false", "x"],
        false,
    );
}

#[test]
#[ignore = "KR-002: args in functions lowers to out-of-scope argc/argv"]
fn kr002_args_inside_user_function() {
    native(
        "fn count_args() returns Int {\nnew Text List values = args()\nreturn len(values)\n}\noutput(count_args())\n",
        &["1"],
        false,
    );
}

#[test]
#[ignore = "KR-003: text list indexes compare pointers rather than text"]
fn kr003_text_index_equality_uses_contents() {
    native(
        "new Text List words = [\"cat\", \"cat\"]\noutput(words[0] == words[1])\noutput(words[0] == \"cat\")\n",
        &["true", "true"],
        false,
    );
}

#[test]
#[ignore = "KR-004: float classification literals emitted as integer C operands"]
fn kr004_float_literal_classification() {
    native(
        "output(is_nan(0.0))\noutput(is_finite(1.0))\noutput(is_infinite(1.0))\n",
        &["false", "true", "false"],
        false,
    );
}

#[test]
#[ignore = "KR-005: unary negative literal routed through platform Int"]
fn kr005_negative_i64_literal_preserves_width() {
    native(
        "new i64 positive = 5000000000\nnew i64 correct = -positive\nnew i64 literal = -5000000000\noutput(literal == correct)\n",
        &["true"],
        false,
    );
}

#[test]
#[ignore = "KR-006: parser rejects representable i64 MIN and u64 MAX literals"]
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
#[ignore = "KR-007: returning locally allocated Text frees returned allocation"]
fn kr007_returned_text_survives_function_exit() {
    native(
        "fn greeting() returns Text {\nnew Text text = concat(\"hel\", \"lo\")\nreturn text\n}\nnew Text value = greeting()\noutput(value)\n",
        &["hello"],
        true,
    );
}

#[test]
#[ignore = "KR-008: reassignment loses original owned Text allocation"]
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
#[ignore = "KR-009: negative literals fail contextual fixed-width list typing"]
fn kr009_negative_fixed_width_list_literal() {
    support::frontend("new i8 List values = [-128, 127]\n").unwrap();
}

#[test]
#[ignore = "KR-010: list push/pop on edit parameter uses pointer-to-pointer"]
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
#[ignore = "KR-011: struct list keeps freed Text field from inner scope"]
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
#[ignore = "KR-012: sequential nonterminating on-error paths grow exponentially"]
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
#[ignore = "KR-013: bare top-level return lowers to invalid non-void C return"]
fn kr013_top_level_bare_return_compiles() {
    native("output(\"done\")\nreturn\n", &["done"], false);
}

#[test]
#[ignore = "KR-014: Text/Path pop passes const char** to char**"]
fn kr014_text_list_pop_compiles_and_preserves_text() {
    native(
        "new Text List values = [\"hello\"]\nnew Text value = \"\"\nvalue = values.pop() on error { output(\"empty\") }\noutput(value)\n",
        &["hello"],
        false,
    );
}

#[test]
#[ignore = "KR-015: zero-byte literal conflicts with binary prefix"]
fn kr015_zero_byte_size_literal() {
    native(
        "new ByteSize size = 0b\noutput(as_bytes(size))\n",
        &["0"],
        false,
    );
}

#[test]
#[ignore = "KR-016: boolean method results and timeout flags print as integers"]
fn kr016_boolean_methods_and_timeout_flags_preserve_output_type() {
    native(
        "Channel(Int) values = channel(1)\noutput(values.try_send(1))\nnew Int value = 0\nvalue = values.receive_for(0ms) on error { return 1 }\nvalue = values.receive_for(0ms) on error { output(timed_out) }\n",
        &["true", "true"],
        false,
    );
}

#[test]
#[ignore = "KR-017: Canvas checksum narrows through platform Int binding"]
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
#[ignore = "KR-018: allocated Text temporaries in expressions are not freed"]
fn kr018_temporary_text_expression_cleanup() {
    no_leaks(
        "new Text seed = concat(\"\", \"\")\noutput(concat(\"a\", \"b\"))\n",
        &["ab"],
    );
}

#[test]
#[ignore = "KR-019: function-local list backing storage is not freed"]
fn kr019_function_local_list_cleanup() {
    no_leaks(
        "fn process() returns Int {\nnew Int List values = [1, 2]\nreturn len(values)\n}\noutput(process())\n",
        &["2"],
    );
}

#[test]
#[ignore = "KR-020: standalone nested concat misses text runtime helper"]
fn kr020_standalone_nested_text_builtin_compiles() {
    native("output(concat(\"a\", \"b\"))\n", &["ab"], false);
}

#[test]
#[ignore = "KR-021: integral f64 literal emitted as oversized C integer literal"]
fn kr021_large_integral_float_literal_preserves_value() {
    native(
        "new f64 literal = 100000000000000000000.0\nnew f64 base = 10.0\nnew f64 computed = base ^ 20.0\noutput(literal == computed)\n",
        &["true"],
        false,
    );
}

#[test]
#[ignore = "KR-022: legal Skadi identifier collides with C reserved word"]
fn kr022_c_reserved_name_is_valid_skadi_identifier() {
    native("new Int unsigned = 7\noutput(unsigned)\n", &["7"], false);
}

#[cfg(windows)]
#[test]
#[ignore = "KR-022: legal send function name collides with Windows native headers"]
fn kr022_native_library_function_name_collision() {
    native(
        "fn send(Channel(Int) messages) { messages.send(42) }\nChannel(Int) messages = channel(1)\nTask worker = run send(messages)\nnew Int value = messages.receive()\nwait worker\noutput(value)",
        &["42"],
        false,
    );
}

#[test]
#[ignore = "KR-031: outer Text assignment retains freed inner-scope allocation"]
fn kr031_outer_text_binding_assignment_lifetime() {
    native(
        "new Text saved = \"\"\nnew Int i = 0\nwhile i < 1 {\nnew Text text = concat(\"hel\", \"lo\")\nsaved = text\ni = i + 1\n}\noutput(saved)",
        &["hello"],
        true,
    );
}

#[test]
#[ignore = "KR-007: allocated Text also dangles in struct and Task return values"]
fn kr007_struct_and_task_allocated_text_return_variants() {
    extended_runner::run_defect("KR-007");
}

#[test]
#[ignore = "KR-011: struct field assignment keeps inner-scope freed Text"]
fn kr011_struct_field_assignment_lifetime_variant() {
    extended_runner::run_defect("KR-011");
}

#[test]
#[ignore = "KR-005: representable i32 MIN literal falsely raises negation overflow"]
fn kr005_i32_minimum_literal_variant() {
    extended_runner::run_defect("KR-005");
}

#[test]
#[ignore = "KR-016: direct wait of a Bool Task prints an integer"]
fn kr016_task_boolean_output_variant() {
    extended_runner::run_defect("KR-016");
}

#[test]
#[ignore = "KR-019: loop-local list backing storage leaks on ordinary and break exits"]
fn kr019_loop_local_list_cleanup_variants() {
    extended_runner::run_defect("KR-019");
}

#[test]
#[ignore = "KR-020: isolated find and slice also miss text runtime helpers"]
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
#[ignore = "KR-023: copied List bindings share and double-free backing storage"]
fn kr023_copied_list_bindings_have_safe_cleanup() {
    extended_runner::run_defect("KR-023");
}

#[test]
#[ignore = "KR-024: struct sent through Channel retains freed Text field"]
fn kr024_channel_struct_text_lifetime() {
    extended_runner::run_defect("KR-024");
}

#[test]
#[ignore = "KR-025: label/tag List runtime types and methods are not emitted"]
fn kr025_nominal_lists_compile_and_run() {
    extended_runner::run_defect("KR-025");
}

#[test]
#[ignore = "KR-026: label/tag Channel helper specializations are not emitted"]
fn kr026_nominal_channels_compile_and_run() {
    extended_runner::run_defect("KR-026");
}

#[test]
#[ignore = "KR-027: negative zero literal loses its IEEE sign"]
fn kr027_negative_zero_literal_preserves_sign() {
    extended_runner::run_defect("KR-027");
}

#[test]
#[ignore = "KR-029: break and continue bypass local Text cleanup"]
fn kr029_loop_control_flow_cleans_up_allocated_text() {
    extended_runner::run_defect("KR-029");
}

#[test]
#[ignore = "KR-032: builtin write ignores fclose failure and returns success"]
fn kr032_builtin_write_reports_close_failure() {
    fault_cases::run_defect("KR-032");
}

#[test]
#[ignore = "KR-033: Text index allocation failure bypasses place-in handler"]
fn kr033_indexed_text_oom_uses_region_error_boundary() {
    fault_cases::run_defect("KR-033");
}

#[test]
#[ignore = "KR-033: natural fixed-region Text assignment overflow also bypasses handler"]
fn kr033_fixed_region_indexed_text_overflow_without_injection() {
    native(
        "Memory space = memory.static(256b)\nplace in space {\nnew Text List words = [\"cat\"]\nwords[0] = \"abcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyz\"\n} on error { output(\"oom\") }\nspace.clear()\n",
        &["oom"],
        false,
    );
}

#[test]
#[ignore = "KR-034: independent place-in scopes redeclare local names in C"]
fn kr034_independent_region_blocks_keep_separate_scopes() {
    native(
        "Memory space = memory(1kb)\nplace in space {\nnew Int value = 1\noutput(value)\n}\nspace.clear()\nplace in space {\nnew Int value = 2\noutput(value)\n}\n",
        &["1", "2"],
        false,
    );
}

#[test]
#[ignore = "KR-012: sequential ordinary if paths also exceed frontend time budget"]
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
