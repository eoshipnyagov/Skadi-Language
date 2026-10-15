mod support;

fn generate(source: &str) -> Result<String, String> {
    let program = v01::parser::parse_program(&v01::lexer::lex(source).unwrap()).unwrap();
    v01::codegen::transpile_unicode_program_to_c_with_options(&program, Default::default())
        .map(|output| output.c_code)
}

fn run_c(c: &str, expected: &[&str]) {
    let Some(cc) = support::compiler() else {
        return;
    };
    for opt in ["-O0", "-O2"] {
        let workspace = support::Workspace::new();
        let c = support::check_heap_allocations_at_exit(c).replace(
            "static size_t sk_test_allocations = 0;",
            "#include <stdatomic.h>\nstatic _Atomic size_t sk_test_allocations = 0;",
        );
        let exe = support::build(
            &cc,
            &c,
            &workspace.0,
            &[
                opt,
                "-Werror=implicit-function-declaration",
                "-Werror=incompatible-pointer-types",
            ],
        )
        .unwrap();
        support::assert_lines(&support::execute(&exe, &workspace.0, &[], ""), expected);
    }
}

fn run(source: &str, expected: &[&str]) {
    for source in [
        source.to_string(),
        v01::formatter::format_source(source).unwrap(),
    ] {
        run_c(
            &generate(&source).unwrap_or_else(|error| panic!("{error}\n{source}")),
            expected,
        );
    }
}

#[test]
fn compact_units_and_vectors_match_explicit_text_conversion() {
    run(
        r#"
new Vec2 two = {x = 1.0, y = 2.5}
new Vec3 three = {x = -1.0, y = 0.0, z = 3.0}
new Vec4 four = {x = 1.0, y = 2.0, z = 3.0, w = 4.0}
output(90deg, "|", 16ms, "|", 1536b, "|", two)
output(to_text(90deg), "|", to_text(16ms), "|", to_text(1536b), "|", to_text(two))
output(three, "|", four)
output(to_text(three), "|", to_text(four))
output(1ns, "|", 1us, "|", 1ms, "|", 1s, "|", 1min, "|", 1h)
output(1b, "|", 1kb, "|", 1mb, "|", 1gb, "|", 1tb)
output(0ns, "|", 0b, "|", -1500us, "|", -1536b)
output(1500ns, "|", 90000ms, "|", 5400s)
"#,
        &[
            "90deg|16ms|1.5kb|(1, 2.5)",
            "90deg|16ms|1.5kb|(1, 2.5)",
            "(-1, 0, 3)|(1, 2, 3, 4)",
            "(-1, 0, 3)|(1, 2, 3, 4)",
            "1ns|1us|1ms|1s|1min|1h",
            "1b|1kb|1mb|1gb|1tb",
            "0ns|0b|-1.5ms|-1.5kb",
            "1.5us|1.5min|1.5h",
        ],
    );
}

#[test]
fn scalar_text_is_compact_and_preserves_unicode_and_integer_width() {
    run(
        r#"
new i64 smallest = as_i64(-9223372036854775808) on error { return 1 }
new u64 largest = as_u64(18446744073709551615) on error { return 2 }
new Symbol symbol = "Я"
new Symbol zero = "\0"
output(to_text(smallest), "|", to_text(largest))
output(to_text(true), "|", to_text(false), "|", to_text(1.25), "|", to_text(-0.0))
output(to_text(symbol), "|", len(to_text(zero)), "|", byte_len(to_text(zero)))
new Text original = concat("Я\0", "🙂")
new Text copy = to_text(original)
original = "changed"
output(copy == "Я\0🙂", "|", len(copy), "|", byte_len(copy))
output(to_text(sqrt(-1.0)), "|", to_text(1.0 / 0.0), "|", to_text(-1.0 / 0.0))
"#,
        &[
            "-9223372036854775808|18446744073709551615",
            "true|false|1.25|0",
            "Я|1|1",
            "true|3|7",
            "nan|inf|-inf",
        ],
    );
}

#[test]
fn unit_rounding_handles_extremes_without_float_or_signed_overflow() {
    run(
        r#"
new i64 largest = as_i64(9223372036854775807) on error { return 1 }
new i64 smallest = as_i64(-9223372036854775808) on error { return 2 }
output(largest * 1ns, "|", smallest * 1ns)
output(largest * 1b, "|", smallest * 1b)
output(59999999999ns, "|", 3599999999999ns, "|", 1048575b)
output(as_nanoseconds(largest * 1ns), "|", as_bytes(largest * 1b))
"#,
        &[
            "2562047.788015h|-2562047.788015h",
            "8388608tb|-8388608tb",
            "1min|1h|1023.999023kb",
            "9223372036854775807|9223372036854775807",
        ],
    );
}

#[test]
fn text_conversion_obeys_placement_recovery_and_keeps_old_destination() {
    run(
        r#"
Memory tiny = memory(1b)
new Text saved = "old"
place in tiny {
    saved = to_text(90deg)
    output("unreachable")
} on error { output("out of memory") }
output(saved)
Memory arena = memory(4kb)
place in arena {
    new Vec2 position = {x = 1.0, y = 2.0}
    saved = to_text(position)
}
arena.clear()
output(saved)
"#,
        &["out of memory", "old", "(1, 2)"],
    );
}

#[test]
fn formatted_values_compose_with_file_list_task_and_channel() {
    run(
        r#"
fn report(Angle angle) returns Text { return concat("heading: ", to_text(angle)) }
Task(Text) worker = run report(45deg)
new Text message = wait worker
Channel(Text) messages = channel(1)
messages.send(message)
new Text received = messages.receive()
messages.close()
new Text List lines = [received, to_text(16ms), to_text(2kb)]
write("report.txt", join(lines, "|")) on error { return 1 }
new Text loaded = read("report.txt") on error { return 2 }
output(loaded)
"#,
        &["heading: 45deg|16ms|2kb"],
    );
}

#[test]
fn unsupported_conversions_have_coded_frontend_diagnostics() {
    for source in [
        "to_text()",
        "to_text(1, 2)",
        "to_text([1, 2])",
        "to_text(now())",
        "new Path path = \"file\"\nto_text(path)",
        "to_text('x')",
        "output(now())",
    ] {
        let error = generate(source).unwrap_err();
        assert!(
            error.contains("Semantic error") && error.contains("SC-SEM-"),
            "{source}: {error}"
        );
    }
}

#[test]
fn conversion_evaluates_once_and_can_render_canvas_text() {
    run(
        r#"
fn next(edit Int count) returns Vec2 {
    count++
    return {x = 1.0, y = 2.5}
}
new Int count = 0
new Text label_text = to_text(next(edit count))
output(label_text, "|", count)
Canvas actual = canvas(160, 24)
Canvas expected = canvas(160, 24)
actual.clear(Color.black)
expected.clear(Color.black)
actual.text({x = 0.0, y = 0.0}, label_text, Color.white)
expected.text({x = 0.0, y = 0.0}, "(1, 2.5)", Color.white)
output(actual.checksum() == expected.checksum())
"#,
        &["(1, 2.5)|1", "true"],
    );
}

#[test]
fn unary_unit_negation_is_checked_and_time_is_not_a_signed_interval() {
    run("output(-16ms, \"|\", -2kb)", &["-16ms|-2kb"]);
    assert!(
        generate("new Time point = now()\nnew Time invalid = -point")
            .unwrap_err()
            .contains("SC-SEM-020")
    );
    let Some(cc) = support::compiler() else {
        return;
    };
    for unit in ["1ns", "1b"] {
        let c = generate(&format!("new i64 smallest = as_i64(-9223372036854775808) on error {{ return 1 }}\nnew {} value = smallest * {unit}\noutput(-value)", if unit == "1ns" { "Duration" } else { "ByteSize" })).unwrap();
        let workspace = support::Workspace::new();
        let exe = support::build(&cc, &c, &workspace.0, &["-O2"]).unwrap();
        let output = support::execute(&exe, &workspace.0, &[], "");
        assert!(!output.status.success());
        assert!(
            String::from_utf8_lossy(&output.stderr).contains("SC-RT-350"),
            "{output:?}"
        );
    }
}

#[test]
fn conversion_allocates_one_text_per_value_without_hidden_growth() {
    for count in [1, 4096] {
        let c = generate(&format!("new Int i = 0\nwhile i < {count} {{\nnew Text text = to_text(90deg)\ni++\n}}\noutput(\"complete\")")).unwrap();
        let allocation = "static void *sk_unicode_memory_allocate(void *context, size_t bytes) {";
        assert!(c.contains(allocation));
        let c = c.replace(allocation, &format!("static size_t sk_test_display_allocations;\n{allocation}\n++sk_test_display_allocations;"));
        let main = "int main(void) {";
        assert!(c.contains(main));
        let c = c.replace(main, &format!("static void sk_test_display_cost(void) {{ if (sk_test_display_allocations != {count}) abort(); }}\n{main}\natexit(sk_test_display_cost);"));
        run_c(&c, &["complete"]);
    }
}

#[test]
fn decimal_normalization_is_locale_independent_and_preserves_exponents() {
    let c = generate("output(to_text(1.25))").unwrap();
    let main = "int main(void) {";
    assert!(c.contains(main));
    let injected = r#"
SkValueDisplay check = {.length=0, .valid=true};
sk_display_decimal(&check, "-1,25e+06", 9);
if (!check.valid || check.length != 9 || memcmp(check.bytes, "-1.25e+06", 9)) abort();
check = (SkValueDisplay){.length=0, .valid=true};
sk_display_decimal(&check, "1\xc2\xb7" "25", 5);
if (!check.valid || check.length != 4 || memcmp(check.bytes, "1.25", 4)) abort();
"#;
    run_c(&c.replace(main, &format!("{main}\n{injected}")), &["1.25"]);
}

#[test]
fn direct_output_does_not_allocate_even_in_a_full_region() {
    let c = generate(
        r#"
Memory tiny = memory(1b)
place in tiny {
    new Vec2 value = {x = 1.0, y = 2.0}
    output(value, "|", 90deg, "|", 16ms, "|", 2kb)
} on error { output("unexpected allocation") }
"#,
    )
    .unwrap();
    let allocation = "static void *sk_unicode_memory_allocate(void *context, size_t bytes) {";
    assert!(c.contains(allocation));
    run_c(
        &c.replace(allocation, &format!("{allocation}\nabort();")),
        &["(1, 2)|90deg|16ms|2kb"],
    );
}
