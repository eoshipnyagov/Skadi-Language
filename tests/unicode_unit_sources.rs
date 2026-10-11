#[path = "support/builtin_cases.rs"]
mod builtin_cases;
mod support;

fn generate(source: &str, options: v01::codegen::CodegenOptions) -> Result<String, String> {
    let tokens = v01::lexer::lex(source).map_err(|error| error.to_string())?;
    let program = v01::parser::parse_program(&tokens)?;
    v01::codegen::transpile_unicode_program_to_c_with_options(&program, options)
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
    run_c(
        &checked(
            &generate(source, Default::default())
                .unwrap_or_else(|error| panic!("{error}\n{source}")),
        ),
        expected,
    );
}
fn run_c(c: &str, expected: &[&str]) {
    let Some(cc) = support::compiler() else {
        return;
    };
    for optimization in ["-O0", "-O2"] {
        let workspace = support::Workspace::new();
        let executable = support::build(
            &cc,
            c,
            &workspace.0,
            &[
                optimization,
                "-Werror=implicit-function-declaration",
                "-Werror=incompatible-pointer-types",
            ],
        )
        .unwrap();
        support::assert_lines(
            &support::execute(&executable, &workspace.0, &[], ""),
            expected,
        );
    }
}

#[test]
fn existing_time_and_size_builtin_inventory_uses_unicode_backend() {
    let mut source = String::new();
    let mut expected = Vec::new();
    for case in builtin_cases::cases() {
        if !matches!(
            case.name,
            "now" | "elapsed" | "sleep" | "delay" | "as_nanoseconds" | "as_bytes"
        ) {
            continue;
        }
        if let Some(invalid) = &case.invalid {
            assert!(
                generate(invalid, Default::default())
                    .unwrap_err()
                    .contains("SC-SEM-")
            );
        }
        source.push_str(&format!(
            "fn contract_{}() returns Int {{\n{}\nreturn 0\n}}\ncontract_{}()\n",
            case.name, case.body, case.name
        ));
        expected.extend(case.expected);
    }
    assert_eq!(expected.len(), 12);
    run(&source, &expected);
}

#[test]
fn literal_units_and_i64_limits_are_exact_with_explicit_output_conversions() {
    run(
        r#"
output(as_nanoseconds(1ns), "|", as_nanoseconds(10us), "|", as_nanoseconds(5ms))
output(as_nanoseconds(2s), "|", as_nanoseconds(3min), "|", as_nanoseconds(1h))
output(as_bytes(64b), "|", as_bytes(4kb), "|", as_bytes(8mb), "|", as_bytes(1gb), "|", as_bytes(1tb))
new Duration longest = 9223372036854775807ns
new ByteSize largest = 9223372036854775807b
output(as_nanoseconds(longest), "|", as_bytes(largest))
output(as_nanoseconds(1ms), "|", as_bytes(1kb))
"#,
        &[
            "1|10000|5000000",
            "2000000000|180000000000|3600000000000",
            "64|4096|8388608|1073741824|1099511627776",
            "9223372036854775807|9223372036854775807",
            "1000000|1024",
        ],
    );
}

#[test]
fn nominal_arithmetic_comparisons_signed_division_and_ieee_ratios() {
    run(
        r#"
new Duration frame = 1s + 250ms
new Duration remaining = frame - 50ms
new Duration doubled = 2 * remaining
new Duration half = doubled / 2
output(as_nanoseconds(half), "|", doubled / frame)
new Duration negative = 0ns - 17ns
output(as_nanoseconds(negative / 2), "|", negative < 0ns)
new Time start = now()
new Time deadline = start + half
new Time same = half + start
output(deadline == same, "|", deadline - start == half, "|", deadline - half == start)
new ByteSize capacity = 4kb + 512b
new ByteSize headroom = capacity - 1kb
output(as_bytes(headroom * 2 / 2), "|", capacity > headroom, "|", 1kb / 512b)
output(is_infinite(1b / 0b), "|", is_nan(0ns / 0ns))
"#,
        &[
            "1200000000|1.920000",
            "-8|true",
            "true|true|true",
            "3584|true|2.000000",
            "true|true",
        ],
    );
}

#[test]
fn full_unsigned_scalars_do_not_wrap_when_scaling_signed_units() {
    run(
        r#"
new u64 largest = 18446744073709551615
new u64 high_bit = 9223372036854775808
new Duration minimum = 0ns - 9223372036854775807ns - 1ns
new Duration minus_one = 0ns - 1ns
output(as_nanoseconds(0ns * largest), "|", as_bytes(largest * 0b))
output(as_nanoseconds(minimum / high_bit), "|", as_nanoseconds(minimum / largest), "|", as_nanoseconds(minus_one * high_bit))
new u8 two = 2
output(as_nanoseconds(5ns * two), "|", as_bytes(two * 5b), "|", as_nanoseconds(5ns / two))
"#,
        &["0|0", "-1|0|-9223372036854775808", "10|10|2"],
    );
}

#[test]
fn units_keep_nominal_abi_in_records_borrows_and_task_values() {
    run(
        r#"
struct Sample {
    Text name
    Time start
    Duration budget
    ByteSize capacity
    fn expand() { my.capacity = my.capacity + 1kb }
}
fn extend(edit Duration budget) { budget = budget + 1ms }
fn describe(view Sample sample) { output(sample.name, "|", as_bytes(sample.capacity), "|", as_nanoseconds(sample.budget)) }
fn stamp(Time start) returns Time { return start }
fn duration(Duration budget) returns Duration { return budget * 2 }
fn size(ByteSize capacity) returns ByteSize { return capacity + 1kb }
new Time start = now()
new Sample sample = {name = "Я中🙂", start = start, budget = 2ms, capacity = 4kb}
sample.expand()
new Duration budget = sample.budget
extend(edit budget)
describe(view sample)
Task(Time) timestamp = run stamp(start)
Task(Duration) duration_task = run duration(budget)
Task(ByteSize) size_task = run size(sample.capacity)
new Time restored = wait timestamp
new Duration measured = wait duration_task
new ByteSize bytes = wait size_task
output(restored == start, "|", as_nanoseconds(measured), "|", as_bytes(bytes))
"#,
        &["Я中🙂|5120|2000000", "true|6000000|6144"],
    );
}

#[test]
fn configured_int_profiles_do_not_narrow_units_or_explicit_extractions() {
    for width in [
        v01::codegen::IntWidth::I8,
        v01::codegen::IntWidth::I16,
        v01::codegen::IntWidth::I32,
        v01::codegen::IntWidth::I64,
    ] {
        let c = generate(
            r#"
new Duration span = 1h
new ByteSize capacity = 1tb
new i64 nanoseconds = as_nanoseconds(span)
new i64 bytes = as_bytes(capacity)
output(nanoseconds, "|", bytes)
"#,
            v01::codegen::CodegenOptions {
                int_width: width,
                ..Default::default()
            },
        )
        .unwrap();
        run_c(&checked(&c), &["3600000000000|1099511627776"]);
    }
}

#[test]
fn computed_memory_capacity_is_evaluated_once_and_handles_invalid_values() {
    run(
        r#"
fn capacity() returns ByteSize { output("capacity evaluated")
    return 4kb + 512b
}
Memory arena = memory(capacity()) on error { return 1 }
new Text saved = ""
place in arena { saved = concat("Я", "中🙂") }
arena.clear()
output(saved)
new ByteSize zero = 0b
Memory empty = memory(zero) on error { output("zero rejected") }
new ByteSize negative = 1b - 2b
Memory invalid = memory(negative) on error { output("negative rejected") }
output("after recovery")
"#,
        &[
            "capacity evaluated",
            "Я中🙂",
            "zero rejected",
            "negative rejected",
            "after recovery",
        ],
    );
}

#[test]
fn unit_reads_do_not_allocate_or_scan_text() {
    let c = generate(
        r#"
fn nanos(view Duration value) returns i64 { return as_nanoseconds(value) }
new Duration value = 2ms
new ByteSize size = 2kb
output(nanos(view value), "|", as_bytes(size), "|", value / 1ms)
"#,
        Default::default(),
    )
    .unwrap();
    let c = checked(&c).replace(
        "void *allocation = sk_alloc_bytes_in(region, bytes);",
        "abort(); void *allocation = NULL;",
    );
    assert!(!c.contains("static int64_t sk_time_now(void)"));
    assert!(!c.contains("static int64_t sk_unit_mul_u64("));
    run_c(&c, &["2000000|2048|2.000000"]);
}

#[test]
fn monotonic_deadlines_future_elapsed_and_nonpositive_sleep_are_safe() {
    run(
        r#"
new Time start = now()
new Time future = start + 1h
output(elapsed(future) == 0ns)
output(sleep(0ns), "|", delay(0ns - 1ns))
sleep(1ms)
new Time later = now()
output(later >= start, "|", elapsed(start) >= 0ns)
"#,
        &["true", "0|0", "true|true"],
    );
}

#[test]
fn invalid_nominal_mixes_and_still_unsupported_containers_have_coded_gates() {
    for source in [
        "new Duration x = 1",
        "new ByteSize x = 1kb + 1",
        "new Duration x = 1s * 0.5",
        "new Time x = now() + now()",
        "output(as_bytes(1ns))",
        "output(as_nanoseconds(1b))",
        "Memory arena = memory(4096)",
        "sleep(1)",
        "output(1ns)",
        "output(1b)",
    ] {
        assert!(
            generate(source, Default::default())
                .unwrap_err()
                .contains("SC-SEM-"),
            "{source}"
        );
    }
    for source in [
        "new Duration List values = [1ns]",
        "Channel(ByteSize) messages = channel(1)",
        "Memory arena = memory.static(1kb)",
    ] {
        assert!(
            generate(source, Default::default())
                .unwrap_err()
                .contains("SC-CG-301"),
            "{source}"
        );
    }
}

#[test]
fn unit_overflows_and_integer_zero_division_keep_fatal_numeric_codes() {
    let Some(cc) = support::compiler() else {
        return;
    };
    for source in [
        "new Duration invalid = 9223372036854775807ns + 1ns",
        "new ByteSize invalid = 9223372036854775807b * 2",
        "new Int zero = 0\nnew Duration invalid = 1ns / zero",
        "new Duration minimum = 0ns - 9223372036854775807ns - 1ns\nnew Int negative = -1\nnew Duration invalid = minimum / negative",
        "new u64 largest = 18446744073709551615\nnew Duration invalid = 1ns * largest",
        "new u64 zero = 0\nnew ByteSize invalid = 1b / zero",
    ] {
        let c = generate(source, Default::default()).unwrap();
        for opt in ["-O0", "-O2"] {
            let workspace = support::Workspace::new();
            let exe = support::build(&cc, &c, &workspace.0, &[opt]).unwrap();
            let result = support::execute(&exe, &workspace.0, &[], "");
            assert!(!result.status.success(), "{source}");
            assert!(
                String::from_utf8_lossy(&result.stderr).contains("SC-RT-350"),
                "{result:?}"
            );
        }
    }
}

#[test]
fn elapsed_checks_full_range_difference_before_signed_subtraction() {
    let Some(cc) = support::compiler() else {
        return;
    };
    let c = generate(
        "new Time start = now() - 9223372036854775807ns\nnew Duration span = elapsed(start)",
        Default::default(),
    )
    .unwrap()
    .replace(
        "int64_t finished_at = sk_time_now();",
        "int64_t finished_at = INT64_MAX;",
    );
    for optimization in ["-O0", "-O2"] {
        let workspace = support::Workspace::new();
        let executable = support::build(&cc, &c, &workspace.0, &[optimization]).unwrap();
        let result = support::execute(&executable, &workspace.0, &[], "");
        assert!(!result.status.success());
        assert!(
            String::from_utf8_lossy(&result.stderr).contains("SC-RT-320"),
            "{result:?}"
        );
    }
}

#[test]
fn computed_duration_timeouts_share_task_and_channel_recovery() {
    run(
        r#"
fn wait_message(Channel(Text) messages) returns Text {
    new Text message = ""
    message = messages.receive() on error { return "stopped" }
    return message
}
Channel(Text) messages = channel(1)
Task(Text) work = run wait_message(messages)
new Duration timeout = 1ms - 1ms
new Text result = ""
result = wait work for timeout on error {
    output(timed_out)
    stop work
    result = wait work
}
output(result)
result = messages.receive_for(timeout) on error { output(timed_out) }
messages.close()
"#,
        &["true", "stopped", "true"],
    );
}

#[test]
fn failed_memory_initialization_recovers_without_losing_previous_text_owners() {
    let c = generate(
        r#"
new Text saved = concat("Я", "中🙂")
new ByteSize capacity = 2kb * 2
Memory arena = memory(capacity) on error {
    new Text detail = concat("initialization", " rejected")
    output(detail)
}
output(saved)
"#,
        Default::default(),
    )
    .unwrap();
    // Inject failure only into the region backing allocator, not unrelated Text allocations.
    assert!(c.contains("unsigned char *buffer = (unsigned char*)malloc(capacity);"));
    let c = c.replace(
        "unsigned char *buffer = (unsigned char*)malloc(capacity);",
        "unsigned char *buffer = NULL;",
    );
    run_c(&checked(&c), &["initialization rejected", "Я中🙂"]);
}
