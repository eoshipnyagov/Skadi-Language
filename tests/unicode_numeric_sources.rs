#[path = "support/builtin_cases.rs"]
mod builtin_cases;
mod support;

fn generate(source: &str) -> Result<String, String> {
    let program = v01::parser::parse_program(&v01::lexer::lex(source).unwrap()).unwrap();
    v01::codegen::transpile_unicode_program_to_c_with_options(&program, Default::default())
        .map(|output| output.c_code)
}
fn checked(c: &str) -> String {
    support::check_heap_allocations_at_exit(c)
        .replace(
            "static size_t sk_test_allocations = 0;",
            "#include <stdatomic.h>\nstatic _Atomic size_t sk_test_allocations = 0;",
        )
        .replace(
            "if (sk_test_allocations)",
            "if (sk_test_allocations || sk_temp_current || sk_text_readers || sk_mem_current())",
        )
}
fn run(source: &str, expected: &[&str]) {
    let c = checked(&generate(source).unwrap_or_else(|error| panic!("{error}\n{source}")));
    run_c(&c, expected);
}
fn run_c(c: &str, expected: &[&str]) {
    let Some(cc) = support::compiler() else {
        return;
    };
    for opt in ["-O0", "-O2"] {
        let workspace = support::Workspace::new();
        let exe = support::build(
            &cc,
            c,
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

#[test]
fn all_scalar_math_angle_and_classification_contracts_use_the_unicode_path() {
    let cases = builtin_cases::cases();
    let mut source = String::new();
    let mut expected = Vec::new();
    for case in &cases {
        if matches!(
            case.name,
            "abs"
                | "min"
                | "max"
                | "clamp"
                | "floor"
                | "ceil"
                | "round"
                | "sign"
                | "trunc"
                | "fract"
                | "lerp"
                | "inverse_lerp"
                | "remap"
                | "smoothstep"
                | "sin"
                | "cos"
                | "tan"
                | "asin"
                | "acos"
                | "atan"
                | "atan2"
                | "normalize_angle"
                | "sqrt"
                | "root"
                | "is_nan"
                | "is_finite"
                | "is_infinite"
                | "deg_to_rad"
                | "rad_to_deg"
                | "as_radians"
        ) {
            if let Some(invalid) = &case.invalid {
                let error = generate(invalid).unwrap_err();
                assert!(error.contains("SC-SEM-"), "{error}");
            }
            source.push_str(&format!(
                "fn contract_{}() returns Int {{\n{}\nreturn 0\n}}\ncontract_{}()\n",
                case.name, case.body, case.name
            ));
            expected.extend(case.expected.iter().copied());
        }
    }
    assert!(expected.len() >= 60);
    run(&source, &expected);
}

#[test]
fn fixed_literals_arithmetic_contexts_boundaries_and_bits_are_preserved() {
    run(
        r#"
new i8 small = -128
new u64 maximum = 18446744073709551615
new i64 minimum = -9223372036854775808
output(small, "|", minimum, "|", maximum)
new u32 value = 4
value++
output(value + 2, "|", 2 + value, "|", value ^ 2, "|", value div 2, "|", value mod 2)
new i8 negative = -1
output(bit_shift_right(negative, 1), "|", bit_is_set(negative, 7))
new u8 byte = 1
output(bit_and(3, byte), "|", bit_or(byte, 2), "|", bit_write(byte, 7, true))
output(wrapping_add(byte, 255), "|", wrapping_neg(negative))
output(max(maximum, maximum), "|", min(maximum, maximum), "|", sign(maximum))
new i64 signed = -1
output(signed < maximum, "|", maximum > signed, "|", signed != maximum)
"#,
        &[
            "-128|-9223372036854775808|18446744073709551615",
            "7|7|25|2|1",
            "127|true",
            "1|3|129",
            "0|1",
            "18446744073709551615|18446744073709551615|1",
            "true|true|true",
        ],
    );
}

#[test]
fn checked_casts_preserve_destinations_for_fractional_nan_infinite_and_range_errors() {
    run(
        r#"
new f64 precise = 1.0000000000000002
new f64 copy = as_f64(precise)
output(copy == precise)
new u8 value = as_u8(255) on error { return 1 }
value = as_u8(256) on error { output("range") }
value = as_u8(-1) on error { output("negative") }
value = as_u8(1.5) on error { output("fractional") }
value = as_u8(sqrt(-1.0)) on error { output("nan") }
value = as_u8(root(0.0, -1.0)) on error { output("infinite") }
output(value)
new f32 compact = as_f32(precise) on error { return 1 }
new f64 large = as_f64(10.0) ^ 100
compact = as_f32(large) on error { output("float range") }
output(compact == 1.0)
new u64 unsigned = 18446744073709551615
new i64 saved = 7
saved = as_i64(unsigned) on error { output("signed range") }
output(saved)
"#,
        &[
            "true",
            "range",
            "negative",
            "fractional",
            "nan",
            "infinite",
            "255",
            "float range",
            "true",
            "signed range",
            "7",
        ],
    );
}

#[test]
fn numeric_function_abi_records_borrows_and_task_values_keep_their_types() {
    run(
        r#"
struct Reading { f64 value u32 flags Angle angle
    fn increment() { my.flags = my.flags + 1 }
}
fn echo(f64 value) returns f64 { return value }
fn observe(view Reading value) returns Bool { return value.flags == 2 }
fn task_value(u64 value) returns u64 { return value }
new Reading reading = {value = 1.0000000000000002, flags = 1, angle = 90deg}
reading.increment()
output(observe(view reading), "|", echo(reading.value) == reading.value, "|", sin(reading.angle) == 1.0)
Task(u64) task = run task_value(18446744073709551615)
new u64 returned = wait task
output(returned)
"#,
        &["true|true|true", "18446744073709551615"],
    );
}

#[test]
fn angle_algebra_has_nominal_results_and_numeric_only_scaling() {
    run(
        r#"
new Angle a = 90deg
new Angle b = a * 2
new Angle c = 2 * a
new Float ratio = b / a
output(abs(rad_to_deg(b) - 180.0) < 0.0001, "|", c == b, "|", ratio == 2.0)
output(abs(as_radians(normalize_angle(450deg)) - as_radians(a)) < 0.0001)
"#,
        &["true|true|true", "true"],
    );
}

#[test]
fn fixed_bit_wrapping_and_conversion_inventory_replays_existing_contracts() {
    let cases = builtin_cases::cases();
    let mut source = String::new();
    let mut expected = Vec::new();
    for case in &cases {
        if case.name.starts_with("bit_")
            || case.name.starts_with("wrapping_")
            || matches!(
                case.name,
                "as_i8"
                    | "as_i16"
                    | "as_i32"
                    | "as_i64"
                    | "as_u8"
                    | "as_u16"
                    | "as_u32"
                    | "as_u64"
                    | "as_int"
                    | "as_f32"
                    | "as_f64"
            )
        {
            if let Some(invalid) = &case.invalid {
                assert!(
                    generate(&format!(
                        "fn invalid() returns Int {{\n{invalid}\nreturn 0\n}}"
                    ))
                    .unwrap_err()
                    .contains("SC-SEM-")
                );
            }
            source.push_str(&format!(
                "fn contract_{}() returns Int {{\n{}\nreturn 0\n}}\ncontract_{}()\n",
                case.name, case.body, case.name
            ));
            expected.extend(case.expected.iter().copied());
        }
    }
    run(&source, &expected);
}

#[test]
fn all_integer_conversion_targets_reject_ieee_edges_without_committing() {
    let mut source = String::new();
    let mut expected = Vec::new();
    for (i, ty) in ["i8", "i16", "i32", "i64", "u8", "u16", "u32", "u64"]
        .iter()
        .enumerate()
    {
        source.push_str(&format!("fn convert_{i}() returns Int {{\nnew {ty} target = as_{ty}(7) on error {{ return 1 }}\ntarget = as_{ty}(1.5) on error {{ output(\"fractional\") }}\noutput(target == 7)\ntarget = as_{ty}(sqrt(-1.0)) on error {{ output(\"nan\") }}\noutput(target == 7)\ntarget = as_{ty}(root(0.0,-1.0)) on error {{ output(\"infinite\") }}\noutput(target == 7)\nreturn 0\n}}\nconvert_{i}()\n"));
        expected.extend(["fractional", "true", "nan", "true", "infinite", "true"]);
    }
    run(&source, &expected);
}

#[test]
fn as_int_accepts_integral_values_and_rejects_ieee_edges_and_wide_sources() {
    run(
        r#"
fn as_int_edges() returns Int {
new Int target = 7
target = as_int(1.5) on error { output("fractional") }
output(target == 7)
target = as_int(sqrt(-1.0)) on error { output("nan") }
output(target == 7)
target = as_int(root(0.0, -1.0)) on error { output("infinite") }
output(target == 7)
target = as_int(2147483648.0) on error { output("range") }
output(target == 7)
target = as_int(42.0) on error { return 1 }
output(target == 42)
new i64 wide = 12
target = as_int(wide) on error { return 2 }
output(target == 12)
new u64 huge = 18446744073709551615
target = as_int(huge) on error { output("unsigned-range") }
output(target == 12)
return 0
}
as_int_edges()
"#,
        &[
            "fractional",
            "true",
            "nan",
            "true",
            "infinite",
            "true",
            "range",
            "true",
            "true",
            "true",
            "unsigned-range",
            "true",
        ],
    );
}

#[test]
fn fixed_index_and_unsigned_slice_bounds_use_scalar_metadata_without_wrap() {
    run(
        r#"
new Text text = "Я中🙂"
new u64 index = 1
new u64 end = 18446744073709551615
output(text[index], "|", slice(text,index,end))
new Text List words = ["a", "b"]
new i16 position = 1
words[position] = "changed"
output(words[position])
"#,
        &["中|中🙂", "changed"],
    );
}

#[test]
fn checked_conversion_handlers_unwind_text_and_restore_outer_error_context() {
    run(
        r#"
fn narrow(Float value) returns Text {
    new Text saved = concat("Я", "中🙂")
    new u8 result = as_u8(value) on error { return saved }
    return "valid"
}
output(narrow(1.5), "|", narrow(2.0))
new u8 value = 9
value = as_u8(1.5) on error {
    new i8 inner = as_i8(7) on error { return 1 }
    output(inner)
}
output(value)
"#,
        &["Я中🙂|valid", "7", "9"],
    );
}

#[test]
fn inherited_numeric_runtime_errors_keep_their_codes() {
    let Some(cc) = support::compiler() else {
        return;
    };
    for (source, code) in [
        ("new u8 value = 255\noutput(value+1)", "SC-RT-350"),
        (
            "new i64 value = -9223372036854775808\noutput(abs(value))",
            "SC-RT-350",
        ),
        ("new Int value = 0\noutput(1 div value)", "SC-RT-350"),
        (
            "new u16 value = 1\nnew Int index = 16\noutput(bit_shift_left(value,index))",
            "SC-RT-340",
        ),
        (
            "new u64 maximum = 18446744073709551615\nnew Int seven = 7\noutput(max(maximum, seven))",
            "SC-RT-350",
        ),
        (
            "new u64 capacity = 18446744073709551615\nChannel(Text) messages = channel(capacity)",
            "SC-RT-312",
        ),
    ] {
        let c = generate(source).unwrap();
        for opt in ["-O0", "-O2"] {
            let workspace = support::Workspace::new();
            let exe = support::build(&cc, &c, &workspace.0, &[opt]).unwrap();
            let result = support::execute(&exe, &workspace.0, &[], "");
            assert_eq!(result.status.code(), Some(1));
            assert!(
                String::from_utf8_lossy(&result.stderr).contains(code),
                "{result:?}"
            );
        }
    }
}

#[test]
fn f64_math_uses_double_helpers_and_numeric_reads_do_not_allocate() {
    let source = r#"
fn calculate(view f64 value) returns f64 { return sqrt(value) }
new f64 value = 2.0
new f64 root = calculate(view value)
output(abs(root*root - value) < as_f64(0.000000000001))
new f64 x = -1.25
output(fract(x) == as_f64(0.75), "|", floor(x) == as_f64(-2.0))
"#;
    let c = generate(source).unwrap();
    let c = checked(&c).replace(
        "void *allocation = sk_alloc_bytes_in(region, bytes);",
        "abort(); void *allocation = NULL;",
    );
    assert!(c.contains("sqrt("));
    assert!(c.contains("sk_math_fract_f64("));
    run_c(&c, &["true", "true|true"]);
}

#[test]
fn f64_context_does_not_round_literals_through_float_before_promotion() {
    run(
        r#"
new f64 value = 1.0000000000000002
new f64 negative = -1.0000000000000002
output(negative == -value, "|", value - 1.0000000000000002 == as_f64(0.0))
output(1.0000000000000002 == value, "|", min(value, 1.0000000000000002) == value)
output(negative == min(value, -1.0000000000000002), "|", -1.0000000000000002 == negative)
output(min(-value, -1.0000000000000002) == negative)
output(1.0000000000000002 + -value == as_f64(0))
new Int smaller = 7
new u64 bigger = 18446744073709551615
output(min(bigger, smaller))
"#,
        &["true|true", "true|true", "true|true", "true", "true", "7"],
    );
}

#[test]
fn unused_math_bit_and_wrapping_helpers_are_not_emitted_for_text_only_programs() {
    let c = generate("output(\"Я中🙂\")").unwrap();
    assert!(!c.contains("static float sk_math_min_float("));
    assert!(!c.contains("static void sk_bit_panic("));
    assert!(!c.contains("static uint8_t sk_wrap_add_u8("));
}

#[test]
fn mixed_width_comparisons_truthiness_and_nested_math_keep_their_types() {
    run(
        r#"
new i8 narrow = -1
new i64 wide = -129
new u8 small = 255
new u64 large = 256
output(narrow > wide, "|", small < large)
output(narrow > -129, "|", large > -1, "|", -1 < large)
output(true xor false, "|", narrow xor false, "|", not large)
fn forbidden() returns Bool {
    new Int zero = 0
    return 1 div zero == 0
}
output(large or forbidden(), "|", 0 and forbidden())
new f64 number = 1.5
number++
number--
output(number == as_f64(1.5))
new Int seven = 7
new u64 maximum = 18446744073709551615
output(1 + min(maximum, seven), "|", min(maximum, seven) + 1)
"#,
        &[
            "true|true",
            "true|true|true",
            "true|true|false",
            "true|false",
            "true",
            "8|8",
        ],
    );
}

#[test]
fn full_width_float_cast_boundaries_are_checked_before_the_c_cast() {
    run(
        r#"
new f64 signed_limit = 9223372036854775808.0
new f64 unsigned_limit = 18446744073709551616.0
new i64 signed = 4
new u64 unsigned = 5
signed = as_i64(signed_limit) on error { output("signed upper rejected") }
unsigned = as_u64(unsigned_limit) on error { output("unsigned upper rejected") }
signed = as_i64(-signed_limit) on error { return 1 }
unsigned = as_u64(unsigned_limit - 2048.0) on error { return 2 }
output(signed, "|", unsigned)
"#,
        &[
            "signed upper rejected",
            "unsigned upper rejected",
            "-9223372036854775808|18446744073709549568",
        ],
    );
}

#[test]
fn oversized_unsigned_indices_keep_the_actual_value_in_diagnostics() {
    let Some(cc) = support::compiler() else {
        return;
    };
    for source in [
        "new Text text = \"Я\"\nnew u64 index = 18446744073709551615\noutput(text[index])",
        "new Text List list = [\"Я\"]\nnew u64 index = 18446744073709551615\noutput(list[index])",
    ] {
        let c = generate(source).unwrap();
        let workspace = support::Workspace::new();
        let exe = support::build(&cc, &c, &workspace.0, &["-O2"]).unwrap();
        let result = support::execute(&exe, &workspace.0, &[], "");
        assert_eq!(result.status.code(), Some(1));
        assert!(
            String::from_utf8_lossy(&result.stderr)
                .contains("index 18446744073709551615 is outside"),
            "{result:?}"
        );
    }
}

#[test]
fn numeric_arguments_execute_once_in_source_order() {
    run(
        r#"
fn observe(f64 value) returns f64 {
    output(value)
    return value
}

fn byte(u8 value) returns u8 {
    output(value)
    return value
}
output(min(observe(3.0), observe(2.0)))
output(clamp(observe(4.0), observe(1.0), observe(3.0)))
output(bit_or(byte(1), byte(2)))
new u8 one = 1
output(bit_and(3, one+1), "|", wrapping_add(3, one+1))
"#,
        &[
            "3.000000", "2.000000", "2.000000", "4.000000", "1.000000", "3.000000", "3.000000",
            "1", "2", "3", "2|5",
        ],
    );
}

#[test]
fn fixed_channel_capacity_combines_with_unicode_payloads() {
    run(
        r#"
new u8 capacity = 2
Channel(Text) messages = channel(capacity)
messages.send("Я中🙂") on error { return 1 }
new Text message = ""
message = messages.receive() on error { return 2 }
output(message, "|", len(message))
messages.close()
"#,
        &["Я中🙂|3"],
    );
}

#[test]
fn configured_int_profiles_keep_minimum_literals_and_checked_arithmetic() {
    for (width, minimum, maximum) in [
        (v01::codegen::IntWidth::I8, "-128", "127"),
        (v01::codegen::IntWidth::I16, "-32768", "32767"),
        (v01::codegen::IntWidth::I32, "-2147483648", "2147483647"),
        (
            v01::codegen::IntWidth::I64,
            "-9223372036854775808",
            "9223372036854775807",
        ),
    ] {
        let source = format!(
            "new Int minimum = {minimum}\nnew Int maximum = {maximum}\noutput(minimum, \"|\", maximum, \"|\", minimum+1)"
        );
        let program = v01::parser::parse_program(&v01::lexer::lex(&source).unwrap()).unwrap();
        let output = v01::codegen::transpile_unicode_program_to_c_with_options(
            &program,
            v01::codegen::CodegenOptions {
                int_width: width,
                ..Default::default()
            },
        )
        .unwrap();
        let line = format!(
            "{minimum}|{maximum}|{}",
            minimum.parse::<i64>().unwrap() + 1
        );
        run_c(&checked(&output.c_code), &[&line]);
    }
}
