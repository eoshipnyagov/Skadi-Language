mod support;
use v01::codegen::{
    CodegenOptions, IntWidth, ensure_codegen_supported_with_options,
    transpile_program_to_c_with_options,
};

fn run(source: &str, expected: &[&str], width: IntWidth) {
    let Some(cc) = support::compiler() else {
        return;
    };
    for formatted in [false, true] {
        let source = if formatted {
            v01::formatter::format_source(source).unwrap()
        } else {
            source.to_string()
        };
        let program = support::frontend(&source).unwrap();
        let options = CodegenOptions {
            int_width: width,
            ..CodegenOptions::default()
        };
        ensure_codegen_supported_with_options(&program, options).unwrap();
        let c = transpile_program_to_c_with_options(&program, options).c_code;
        for flags in [vec!["-Werror=overflow"], vec!["-O2", "-Werror=overflow"]] {
            let workspace = support::Workspace::new();
            let exe = support::build(&cc, &c, &workspace.0, &flags).unwrap();
            support::assert_lines(&support::execute(&exe, &workspace.0, &[], ""), expected);
        }
    }
}

#[test]
fn canvas_checksum_matches_configured_int_and_independent_hash() {
    let hash = [0_u8; 4]
        .iter()
        .fold(1_469_598_103_934_665_603_u64, |hash, byte| {
            (hash ^ u64::from(*byte)).wrapping_mul(1_099_511_628_211)
        });
    for (width, bits) in [
        (IntWidth::I8, 8),
        (IntWidth::I16, 16),
        (IntWidth::I32, 32),
        (IntWidth::I64, 64),
    ] {
        let expected = (hash & ((1_u64 << (bits - 1)) - 1)).to_string();
        run(
            r#"
fn fingerprint(view Canvas frame) returns Int { return frame.checksum() }
fn worker() returns Int { Canvas frame = canvas(1, 1)
    return frame.checksum() }
Canvas frame = canvas(1, 1)
new Int stored = frame.checksum()
output(stored)
output(stored == frame.checksum())
output(stored == fingerprint(view frame))
Task(Int) job = run worker()
new Int threaded = wait job
output(stored == threaded)
"#,
            &[&expected, "true", "true", "true"],
            width,
        );
    }
}

#[test]
fn full_width_literals_roundtrip_in_every_radix() {
    for (minimum, maximum) in [
        (
            "-9223372036854775808".to_string(),
            "18446744073709551615".to_string(),
        ),
        (
            "-9_223_372_036_854_775_808".to_string(),
            "18_446_744_073_709_551_615".to_string(),
        ),
        (
            "-0x8000000000000000".to_string(),
            "0xFFFFFFFFFFFFFFFF".to_string(),
        ),
        (
            format!("-0b1{}", "0".repeat(63)),
            format!("0b{}", "1".repeat(64)),
        ),
        (format!("-0o{:o}", 1_u64 << 63), format!("0o{:o}", u64::MAX)),
    ] {
        run(
            &format!(
                r#"
fn lowest() returns i64 {{ return {minimum} }}
fn highest() returns u64 {{ return {maximum} }}
new i64 low = {minimum}
new u64 high = {maximum}
new i64 List lows = [{minimum}, -1, 0]
new u64 List highs = [{maximum}, 0, 1]
output(low)
output(high)
output(low == lowest())
output(high == highest())
output(lows[0] == low)
output(highs[0] == high)
highs[1] = {maximum}
output(highs[1] == high)
"#
            ),
            &[
                "-9223372036854775808",
                "18446744073709551615",
                "true",
                "true",
                "true",
                "true",
                "true",
            ],
            IntWidth::I32,
        );
    }
}

#[test]
fn full_width_literals_work_in_fields_parameters_channels_and_tasks() {
    run(
        r#"
struct Limits { i64 low
    u64 high }
fn identity(u64 value) returns u64 { return value }
fn worker() returns u64 { return 18446744073709551615 }
new Limits limits = { low = -9223372036854775808, high = 18446744073709551615 }
output(limits.low)
output(identity(18446744073709551615))
Channel(u64) messages = channel(1)
messages.send(18446744073709551615)
new u64 received = messages.receive()
output(received == limits.high)
Task(u64) job = run worker()
new u64 result = wait job
output(result == limits.high)
"#,
        &[
            "-9223372036854775808",
            "18446744073709551615",
            "true",
            "true",
        ],
        IntWidth::I32,
    );
}

#[test]
fn out_of_range_literals_are_rejected_in_the_correct_stage() {
    for source in [
        "new u64 value = 18446744073709551616",
        "new u64 value = 0x10000000000000000",
    ] {
        let error = support::frontend(source).unwrap_err();
        assert!(error.contains("SC-PARSE-225"), "{error}");
    }
    for source in [
        "new i64 value = 9223372036854775808",
        "new i64 value = -9223372036854775809",
        "new u64 value = -1",
        "new u32 value = 18446744073709551615",
        "fn take(i64 value) {}\ntake(18446744073709551615)",
        "new i64 List values = [0, 18446744073709551615]",
        "output(-18446744073709551615)",
    ] {
        let error = support::frontend(source).unwrap_err();
        assert!(error.contains("SC-SEM-020"), "{error}");
    }
    let error = support::frontend(
        "new u64 value = 18446744073709551615\nfn take(i64 value) {}\ntake(value)",
    )
    .unwrap_err();
    assert!(error.contains("SC-SEM-032"), "{error}");
}

#[test]
fn configured_i64_minimum_is_not_an_unsigned_negation() {
    run(
        "new Int value = -9223372036854775808\noutput(value)",
        &["-9223372036854775808"],
        IntWidth::I64,
    );
    for width in [IntWidth::I8, IntWidth::I16, IntWidth::I32, IntWidth::I64] {
        let program = support::frontend("new Int value = 18446744073709551615").unwrap();
        let error = ensure_codegen_supported_with_options(
            &program,
            CodegenOptions {
                int_width: width,
                ..CodegenOptions::default()
            },
        )
        .unwrap_err();
        assert!(error.contains("SC-CG-302"), "{error}");
    }
}

#[test]
fn user_functions_do_not_share_native_or_runtime_names() {
    run(
        r#"
fn malloc() returns Int { return 1 }
fn index() returns Int { return 2 }
fn sk_output_int() returns Int { return 3 }
fn sk_user_fn_malloc() returns Int { return 4 }
fn send(Channel(Int) messages) { messages.send(5) }
Channel(Int) messages = channel(1)
Task job = run send(messages)
new Int received = messages.receive()
wait job
output(malloc())
output(index())
output(sk_output_int())
output(sk_user_fn_malloc())
output(received)
"#,
        &["1", "2", "3", "4", "5"],
        IntWidth::I32,
    );
}

#[test]
fn escaped_bindings_fields_types_and_methods_preserve_source_behavior() {
    run(
        r#"
struct union { Int unsigned
    fn enum() returns Int { return my.unsigned } }
fn update(edit Int out, view Int argc) { out = out + argc }
new union item = { unsigned = 3 }
new Int unsigned = item.enum()
new Int argc = 4
update(edit unsigned, view argc)
new Int sk_user_fn_update = 9
new Int _Alignas = 11
new Int NULL = 13
output(unsigned)
output(sk_user_fn_update)
output(_Alignas)
output(NULL)
item.unsigned = 17
output(item.enum())
new util.union qualified = { unsigned = 19 }
output(qualified.enum())
new Int List values = [1, 2]
iterate values as enum { output(enum) }
"#,
        &["7", "9", "11", "13", "17", "19", "1", "2"],
        IntWidth::I32,
    );
}

#[test]
fn external_abi_spelling_and_debug_source_names_are_preserved() {
    let program = support::frontend("external fn native_sum(i32 unsigned) returns i32\nfn wrap() returns i32 { return native_sum(1) }\nstruct union { fn enum() {} }\nnew Int unsigned = 7\noutput(unsigned)").unwrap();
    let code = transpile_program_to_c_with_options(
        &program,
        CodegenOptions {
            debug_probes: true,
            ..CodegenOptions::default()
        },
    )
    .c_code;
    assert!(
        code.contains("int32_t native_sum(int32_t sk_user_id_756e7369676e6564)"),
        "{code}"
    );
    assert!(code.contains("return"));
    assert!(code.contains("native_sum(1)"), "{code}");
    assert!(!code.contains("sk_user_fn_native_sum"), "{code}");
    assert!(code.contains("sk_debug_enter(\"wrap\")"), "{code}");
    assert!(code.contains("sk_debug_enter(\"union.enum\")"), "{code}");
    assert!(
        code.contains("sk_debug_local_i64(\"unsigned\", \"Int\", sk_user_id_756e7369676e6564)"),
        "{code}"
    );
    assert!(program.statements.iter().any(
        |stmt| matches!(stmt, v01::ast_nodes::Statement::VarDecl { name, .. } if name == "unsigned")
    ));
}

#[test]
fn qualified_calls_share_the_same_namespace_as_bare_calls() {
    run(
        "fn unsigned(Int value) returns Int { return value }\noutput(util.unsigned(7))\noutput(unsigned(9))",
        &["7", "9"],
        IntWidth::I32,
    );
}

#[test]
fn direct_output_of_extrema_preserves_sign_and_width() {
    run(
        "output(18446744073709551615)\noutput(-9223372036854775808)\noutput(\"max=\", 18446744073709551615)",
        &[
            "18446744073709551615",
            "-9223372036854775808",
            "max=18446744073709551615",
        ],
        IntWidth::I32,
    );
}
