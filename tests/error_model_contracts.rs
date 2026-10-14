mod support;

fn generate(source: &str) -> String {
    let program = v01::parser::parse_program(&v01::lexer::lex(source).unwrap()).unwrap();
    v01::codegen::transpile_unicode_program_to_c_with_options(&program, Default::default())
        .unwrap()
        .c_code
}

fn run(source: &str, input: &str, expected: &[&str]) {
    let Some(cc) = support::compiler() else {
        return;
    };
    for opt in ["-O0", "-O2"] {
        let workspace = support::Workspace::new();
        std::fs::write(workspace.0.join("empty.txt"), []).unwrap();
        std::fs::write(workspace.0.join("bad.bin"), [0x80]).unwrap();
        let exe = support::build(
            &cc,
            &support::check_heap_allocations_at_exit(&generate(source)),
            &workspace.0,
            &[opt],
        )
        .unwrap();
        support::assert_lines(&support::execute(&exe, &workspace.0, &[], input), expected);
    }
}

#[test]
fn source_failure_empty_success_and_empty_pop_are_distinct() {
    run(
        r#"
new Text value = "saved"
value = read("missing.txt") on error { output("missing") }
output(value)
value = read("bad.bin") on error { output("invalid utf8") }
output(value)
value = read("empty.txt") on error { return 1 }
output(len(value))
new Int List numbers = []
new Int result = 42
result = numbers.pop() on error { output("empty pop") }
output(result, "|", len(numbers))
"#,
        "",
        &[
            "missing",
            "saved",
            "invalid utf8",
            "saved",
            "0",
            "empty pop",
            "42|0",
        ],
    );
}

#[test]
fn eof_is_not_an_empty_line_and_preserves_existing_target() {
    run(
        "new Text value = \"saved\"\nvalue = input(\"\") on error { output(\"eof\") }\noutput(value)",
        "",
        &["eof", "saved"],
    );
    run(
        "new Text value = \"saved\"\nvalue = input(\"\") on error { return 1 }\noutput(len(value))\nvalue = input(\"\") on error { output(\"eof\") }\noutput(len(value))",
        "\n",
        &["0", "eof", "0"],
    );
}

#[test]
fn whole_file_write_requires_handler_and_has_no_result() {
    run(
        "write(\"copy.txt\", \"ok\") on error { return 1 }\nwrite(\"missing-parent/copy.txt\", \"fail\") on error { output(\"write failed\") }\noutput(fs.is_dir(\"missing-parent\"), \"|\", fs.is_dir(\"empty.txt\"), \"|\", fs.is_dir(\".\"))",
        "",
        &["write failed", "false|false|true"],
    );
    for (source, wording) in [
        ("write(\"copy.txt\", \"ok\")", "on error"),
        (
            "new Int status = write(\"copy.txt\", \"ok\") on error { return 1 }",
            "does not return a value",
        ),
        (
            "new Int status = 0\nstatus = write(\"copy.txt\", \"ok\") on error { pass }",
            "does not return a value",
        ),
        ("write(\"copy.txt\", true) on error { pass }", "expects"),
        ("write(3, \"ok\") on error { pass }", "expects"),
        ("write(\"copy.txt\") on error { pass }", "expects"),
        ("if write(\"copy.txt\", \"ok\") == 1 { pass }", "on error"),
    ] {
        let tokens = v01::lexer::lex(source).unwrap();
        let program = v01::parser::parse_program(&tokens).unwrap();
        let error =
            v01::codegen::transpile_unicode_program_to_c_with_options(&program, Default::default())
                .unwrap_err();
        assert!(
            error.contains("SC-SEM-") && error.contains(wording),
            "{error}\n{source}"
        );
    }
}

#[test]
fn programmer_bounds_failure_bypasses_danger_handler() {
    let Some(cc) = support::compiler() else {
        return;
    };
    let source = "label ErrorCode { Ok = 0 Failed = 1 }\ndanger fn bad() returns Int { new Int List xs = [1]\nreturn xs[1] }\nnew Int value = 0\nvalue = bad() on error { output(\"caught\") }\noutput(\"continued\")";
    for opt in ["-O0", "-O2"] {
        let workspace = support::Workspace::new();
        let exe = support::build(
            &cc,
            &support::check_heap_allocations_at_exit(&generate(source)),
            &workspace.0,
            &[opt],
        )
        .unwrap();
        let output = support::execute(&exe, &workspace.0, &[], "");
        assert!(!output.status.success());
        assert!(output.stdout.is_empty(), "{output:?}");
        assert!(
            String::from_utf8_lossy(&output.stderr).contains("SC-RT-351"),
            "{output:?}"
        );
    }
}

#[cfg(target_os = "linux")]
#[test]
fn delayed_file_write_failure_is_not_reported_as_success() {
    // /dev/full accepts open but fails the buffered write/close path.
    run(
        "write(\"/dev/full\", \"payload\") on error { output(\"write failed\") }",
        "",
        &["write failed"],
    );
}
