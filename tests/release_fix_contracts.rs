mod support;

use v01::codegen::{CTarget, CodegenOptions, IntWidth, transpile_program_to_c_with_options};

fn native(source: &str, expected: &[&str]) {
    let Some(cc) = support::compiler() else {
        return;
    };
    for formatted in [false, true] {
        let source = if formatted {
            v01::formatter::format_source(source).unwrap()
        } else {
            source.to_string()
        };
        let c = support::generate(&source);
        for flags in [
            vec!["-Werror=incompatible-pointer-types", "-Werror=return-type"],
            vec![
                "-O2",
                "-Werror=incompatible-pointer-types",
                "-Werror=return-type",
            ],
        ] {
            let workspace = support::Workspace::new();
            let exe = support::build(&cc, &c, &workspace.0, &flags).unwrap();
            support::assert_lines(&support::execute(&exe, &workspace.0, &[], ""), expected);
        }
    }
}

#[test]
fn indexed_text_equality_uses_contents_and_evaluates_indices_once() {
    for ty in ["Text", "Path"] {
        native(
            &format!(
                "fn equal(view {ty} List values) returns Bool {{ return values[0] == values[1] }}\nfn next(edit Int count) returns Int {{ count = count + 1\nreturn 0 }}\nnew {ty} List values = [\"cat\", \"cat\", \"dog\", \"\"]\noutput(equal(view values))\noutput(values[0] == \"cat\")\noutput(\"cat\" == values[1])\noutput(values[0] != values[2])\noutput(values[0] != values[1])\noutput(values[3] == \"\")\nnew Int count = 0\noutput(values[next(edit count)] == \"cat\")\noutput(count)\noutput(values[99] == values[98])\noutput(values[99] != \"cat\")\nnew Text text = \"cat\"\noutput(text[0] == 'c')\nnew Int List numbers = [3, 3]\noutput(numbers[0] == numbers[1])\n"
            ),
            &[
                "true", "true", "true", "true", "false", "true", "true", "1", "true", "true",
                "true", "true",
            ],
        );
    }
}

#[test]
fn floating_literals_are_c_floating_operands_with_ieee_sign_and_precision() {
    let c = support::generate(
        "new f64 large = 100000000000000000000.0\nnew f64 zero = -0.0\noutput(is_finite(1.0))\n",
    );
    assert!(c.contains("100000000000000000000.0"));
    assert!(c.contains("(-0.0)"));
    assert!(c.contains("isfinite(1.0)"));
    native(
        "new f64 value = 1.0000000001\noutput(value > 1.0)\nnew f64 large = 100000000000000000000.0\nnew f64 base = 10.0\noutput(large == base ^ 20.0)\nnew f64 negative = -0.0\noutput(1.0 / negative < 0.0)\noutput(is_nan(0.0))\noutput(is_finite(1.0))\noutput(is_infinite(1.0))\n",
        &["true", "true", "true", "false", "true", "false"],
    );
    native(
        "fn next(edit Int count) returns Int { count = count + 1\nreturn count }\nnew Int count = 0\noutput(is_nan(next(edit count)))\noutput(is_finite(next(edit count)))\noutput(is_infinite(next(edit count)))\noutput(count)\nnew u64 zero = 0\nnew u64 high = bit_not(zero)\noutput(is_finite(high))\noutput(is_nan(0))\noutput(is_infinite(1))\n",
        &["false", "true", "false", "3", "true", "false", "false"],
    );
}

#[test]
fn bare_return_matches_desktop_and_embedded_entrypoint_types() {
    native(
        "fn finish() returns Int { output(\"function\")\nreturn 0 }\nfinish()\noutput(\"main\")\nif true { return }\noutput(\"unreachable\")\n",
        &["function", "main"],
    );
    let program = support::frontend("return\n").unwrap();
    let c = transpile_program_to_c_with_options(
        &program,
        CodegenOptions {
            target: CTarget::EspIdf,
            ..CodegenOptions::default()
        },
    )
    .c_code;
    let entry = c.split("void app_main(void)").nth(1).unwrap();
    assert!(entry.contains("return;"));
    assert!(!entry.contains("return 0;"));
}

#[test]
fn text_and_path_pop_preserve_values_and_empty_targets() {
    for ty in ["Text", "Path"] {
        native(
            &format!(
                "new {ty} List values = [\"first\", \"second\"]\nnew {ty} saved = \"unchanged\"\nsaved = values.pop() on error {{ return 1 }}\noutput(saved)\nsaved = values.pop() on error {{ return 1 }}\noutput(saved)\nsaved = values.pop() on error {{ output(\"empty\") }}\noutput(saved)\noutput(len(values))\n"
            ),
            &["second", "first", "empty", "first", "0"],
        );
    }
}

#[test]
fn place_scopes_separate_body_handler_and_nested_declarations() {
    native(
        "Memory space = memory(1kb)\nMemory other = memory(1kb)\nplace in space { new Int value = 1\noutput(value) }\nplace in space { new Int value = 2\noutput(value)\nplace in other { new Int inside = 3\noutput(inside) } }\nMemory tiny = memory(1b)\nplace in tiny { new Int value = 9\nnew Int List values = []\nvalues.push(value) } on error { new Int value = 4\noutput(value) }\noutput(\"done\")\n",
        &["1", "2", "3", "4", "done"],
    );
}

#[test]
fn abs_preserves_fixed_unsigned_width_and_evaluates_arguments_once() {
    native("new Int value = 42\noutput(abs(value))\n", &["42"]);
    let mut source = String::from(
        "fn next(edit Int count) returns Int { count = count + 1\nreturn -count }\nnew Int count = 0\noutput(abs(next(edit count)))\noutput(count)\n",
    );
    for ty in ["u8", "u16", "u32", "u64"] {
        source.push_str(&format!("new {ty} zero_{ty} = 0\nnew {ty} high_{ty} = bit_not(zero_{ty})\noutput(abs(abs(high_{ty})) == high_{ty})\nnew inferred_{ty} = abs(high_{ty})\noutput(inferred_{ty} == high_{ty})\n"));
    }
    source.push_str(
        "new i64 wide = 5000000000\nnew magnitude = abs(wide)\noutput(magnitude == wide)\n",
    );
    native(
        &source,
        &[
            "1", "1", "true", "true", "true", "true", "true", "true", "true", "true", "true",
        ],
    );
}

#[test]
fn edit_list_push_pop_and_forwarding_use_the_borrowed_storage() {
    for (ty, value, zero) in [
        ("Int", "42", "0"),
        ("Text", "\"hello\"", "\"\""),
        ("Path", "\"hello\"", "\"\""),
    ] {
        native(
            &format!(
                "fn append(edit {ty} List values) {{ values.push({value}) }}\nfn forward(edit {ty} List values) {{ append(edit values) }}\nfn take(edit {ty} List values, edit {ty} saved) {{ saved = values.pop() on error {{ output(\"empty\") }} }}\nnew {ty} List values = []\nnew {ty} saved = {zero}\nforward(edit values)\noutput(len(values))\ntake(edit values, edit saved)\noutput(saved)\ntake(edit values, edit saved)\noutput(saved)\noutput(len(values))\n"
            ),
            &[
                "1",
                if ty == "Int" { "42" } else { "hello" },
                "empty",
                if ty == "Int" { "42" } else { "hello" },
                "0",
            ],
        );
    }
}

#[test]
fn abs_rejects_signed_minima_for_all_fixed_and_configured_widths() {
    let Some(cc) = support::compiler() else {
        return;
    };
    for (ty, high, width) in [
        ("i8", "127", IntWidth::I32),
        ("i16", "32767", IntWidth::I32),
        ("i32", "2147483647", IntWidth::I32),
        ("i64", "9223372036854775807", IntWidth::I32),
        ("Int", "127", IntWidth::I8),
        ("Int", "32767", IntWidth::I16),
        ("Int", "2147483647", IntWidth::I32),
        ("Int", "9223372036854775807", IntWidth::I64),
    ] {
        let program = support::frontend(&format!(
            "new {ty} high = {high}\nnew {ty} low = -high - 1\noutput(abs(low))\n"
        ))
        .unwrap();
        let c = transpile_program_to_c_with_options(
            &program,
            CodegenOptions {
                int_width: width,
                ..CodegenOptions::default()
            },
        )
        .c_code;
        for flags in [vec![], vec!["-O2"]] {
            let workspace = support::Workspace::new();
            let exe = support::build(&cc, &c, &workspace.0, &flags).unwrap();
            let output = support::execute(&exe, &workspace.0, &[], "");
            assert_eq!(output.status.code(), Some(1), "{ty}/{width:?}: {output:?}");
            let stderr = String::from_utf8_lossy(&output.stderr);
            assert!(
                stderr.contains("SC-RT-350") && stderr.contains("integer absolute value overflow"),
                "{stderr}"
            );
        }
    }
}
