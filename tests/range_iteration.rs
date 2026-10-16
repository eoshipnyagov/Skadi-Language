mod support;

fn generate(source: &str, unicode: bool, width: v01::codegen::IntWidth) -> Result<String, String> {
    let program = v01::parser::parse_program(&v01::lexer::lex(source).unwrap())?;
    let options = v01::codegen::CodegenOptions {
        int_width: width,
        ..Default::default()
    };
    if unicode {
        v01::codegen::transpile_unicode_program_to_c_with_options(&program, options)
            .map(|out| out.c_code)
    } else {
        v01::semantic_analysis::semantic_analyze(&program)?;
        v01::codegen::ensure_codegen_supported_with_options(&program, options)?;
        Ok(v01::codegen::transpile_program_to_c_with_options(&program, options).c_code)
    }
}

fn run_width(source: &str, expected: &[&str], width: v01::codegen::IntWidth) {
    let Some(cc) = support::compiler() else {
        return;
    };
    for unicode in [true, false] {
        for source in [
            source.to_string(),
            v01::formatter::format_source(source).unwrap(),
        ] {
            let c = support::check_heap_allocations_at_exit(
                &generate(&source, unicode, width)
                    .unwrap_or_else(|error| panic!("{error}\n{source}")),
            );
            for opt in ["-O0", "-O2"] {
                let workspace = support::Workspace::new();
                let exe = support::build(
                    &cc,
                    &c,
                    &workspace.0,
                    &[opt, "-Werror=implicit-function-declaration"],
                )
                .unwrap();
                support::assert_lines(&support::execute(&exe, &workspace.0, &[], ""), expected);
            }
        }
    }
}
fn run(source: &str, expected: &[&str]) {
    run_width(source, expected, v01::codegen::IntWidth::I32);
}

#[test]
fn one_two_three_arguments_and_for_alias_keep_half_open_bounds() {
    run(
        r#"
iterate range(3) as i { output(i) }
iterate range(2, 5) as i { output(i) }
iterate range(10, 0, -2) as i { output(i) }
for i in range(-2, 1) { output(i) }
"#,
        &[
            "0", "1", "2", "2", "3", "4", "10", "8", "6", "4", "2", "-2", "-1", "0",
        ],
    );
}

#[test]
fn empty_ranges_and_wrong_direction_do_not_run_the_body() {
    run(
        r#"
iterate range(0) as i { output("bad") }
iterate range(-3) as i { output("bad") }
iterate range(4, 4) as i { output("bad") }
iterate range(4, 1) as i { output("bad") }
iterate range(1, 4, -1) as i { output("bad") }
iterate range(4, 1, -2) as i { output(i) }
output("done")
"#,
        &["4", "2", "done"],
    );
}

#[test]
fn arguments_are_once_in_source_order_and_progress_is_not_the_item_binding() {
    run(
        r#"
fn bound(edit Int calls, Int value) returns Int {
    calls = calls * 10 + value
    return value
}
new Int calls = 0
new Int stop = 5
iterate range(bound(edit calls, 1), bound(edit calls, 5), bound(edit calls, 2)) as i {
    output(i)
    i = 99
    stop = 0
}
output(calls)
new Int outer = 3
iterate range(outer) as outer { output(outer) }
output(outer)
"#,
        &["1", "3", "152", "0", "1", "2", "3"],
    );
}

#[test]
fn break_continue_nested_loops_and_return_keep_progress_and_cleanup() {
    run(
        r#"
fn total() returns Int {
    new Int sum = 0
    iterate range(6) as i {
        new Text held = concat("iteration", " payload")
        if i == 1 { continue }
        if i == 5 { break }
        iterate range(3) as j {
            if j == 1 { continue }
            sum = sum + i
        }
    }
    return sum
}
fn early() returns Int { iterate range(3) as i { return i + 7 } return 0 }
output(total(), "|", early())
"#,
        &["18|7"],
    );
}

#[test]
fn signed_widths_and_near_full_i64_span_never_overflow_on_the_final_step() {
    run(
        r#"
new i8 low = -128
new i8 high = 127
iterate range(low, high, 127) as i {
    new i8 same = i
    output(same)
}
iterate range(high, low, -128) as i { output(i) }
new i64 minimum = as_i64(-9223372036854775808) on error { return 1 }
new i64 maximum = as_i64(9223372036854775807) on error { return 2 }
iterate range(minimum, maximum, maximum) as i {
    new i64 same = i
    output(same)
}
iterate range(maximum, minimum, minimum) as i { output(i) }
iterate range(maximum - 1, maximum, 2) as i { output(i) }
iterate range(minimum + 1, minimum, -2) as i { output(i) }
"#,
        &[
            "-128",
            "-1",
            "126",
            "127",
            "-1",
            "-9223372036854775808",
            "-1",
            "9223372036854775806",
            "9223372036854775807",
            "-1",
            "9223372036854775806",
            "-9223372036854775807",
        ],
    );
}

#[test]
fn configured_int_width_is_preserved() {
    for width in [
        v01::codegen::IntWidth::I8,
        v01::codegen::IntWidth::I16,
        v01::codegen::IntWidth::I32,
        v01::codegen::IntWidth::I64,
    ] {
        run_width(
            "new Int total = 0\niterate range(1, 6, 2) as i {\nnew Int same = i\ntotal = total + same\n}\noutput(total)",
            &["9"],
            width,
        );
    }
}

#[test]
fn invalid_arguments_values_and_zero_literal_step_are_coded() {
    for source in [
        "iterate range() as i { pass }",
        "iterate range(1,2,3,4) as i { pass }",
        "iterate range(true) as i { pass }",
        "iterate range(2.5) as i { pass }",
        "iterate range(1s) as i { pass }",
        "iterate range([1]) as i { pass }",
        "new u8 count = 3\niterate range(count) as i { pass }",
        "new i16 start = 1\nnew i32 stop = 3\niterate range(start, stop) as i { pass }",
        "new i8 stop = 3\niterate range(-129, stop) as i { pass }",
        "iterate range(0, 3, 0) as i { pass }",
        "new Int List values = range(3)",
        "output(range(3))",
        "iterate range(3) as i { pass }\noutput(i)",
    ] {
        let error = generate(source, true, v01::codegen::IntWidth::I32).unwrap_err();
        assert!(
            error.contains("Semantic error") && error.contains("SC-SEM-"),
            "{source}: {error}"
        );
    }
}

#[test]
fn typed_function_bounds_and_integer_widths_preserve_the_item_type() {
    run(
        r#"
fn finish() returns i64 { return 5 }
new i16 stop = 5
iterate range(1, stop, 2) as i {
    new i16 same = i
    output(same)
}
new i32 start = 2
iterate range(start, 5, 2) as i {
    new i32 same = i
    output(same)
}
iterate range(1, finish(), 2) as i {
    new i64 same = i
    output(same)
}
"#,
        &["1", "3", "2", "4", "1", "3"],
    );
}

#[test]
fn range_cursor_uses_no_allocator_at_small_and_large_counts() {
    let Some(cc) = support::compiler() else {
        return;
    };
    for count in [1, 4096] {
        let source =
            format!("new Int count = 0\niterate range({count}) as i {{ count++ }}\noutput(count)");
        let c = generate(&source, true, v01::codegen::IntWidth::I32).unwrap();
        let allocator = "static void *sk_unicode_memory_allocate(void *context, size_t bytes) {";
        assert!(c.contains(allocator));
        let c = c.replace(allocator, &format!("{allocator}\nabort();"));
        for opt in ["-O0", "-O2"] {
            let workspace = support::Workspace::new();
            let exe = support::build(
                &cc,
                &support::check_heap_allocations_at_exit(&c),
                &workspace.0,
                &[opt],
            )
            .unwrap();
            support::assert_lines(
                &support::execute(&exe, &workspace.0, &[], ""),
                &[&count.to_string()],
            );
        }
    }
}

#[test]
fn ranges_work_inside_a_task_and_placement_and_recovering_iteration() {
    run(
        r#"
fn sum(Int count) returns Int {
    new Int total = 0
    iterate range(count) as i { total = total + i }
    return total
}
Task(Int) worker = run sum(5)
new Int result = wait worker
output(result)
Memory region = memory(1b)
place in region {
    iterate range(4) as i { pass }
} on error { output("unexpected allocation") }
iterate range(2) as i {
    place in region { new Text value = concat("too", " large") } on error { output(i) }
}
"#,
        &["10", "0", "1"],
    );
}

#[test]
fn zero_runtime_step_is_a_program_error_even_for_an_empty_range() {
    let Some(cc) = support::compiler() else {
        return;
    };
    for unicode in [true, false] {
        for stop in [0, 3] {
            let source =
                format!("new Int step = 0\niterate range(0, {stop}, step) as i {{ output(i) }}");
            let c = generate(&source, unicode, v01::codegen::IntWidth::I32).unwrap();
            let workspace = support::Workspace::new();
            let exe = support::build(&cc, &c, &workspace.0, &["-O2"]).unwrap();
            let output = support::execute(&exe, &workspace.0, &[], "");
            let error = String::from_utf8_lossy(&output.stderr);
            assert!(!output.status.success());
            assert!(
                error.contains("SC-RT-350") && error.contains("range step must not be zero"),
                "{error}"
            );
        }
    }
}
