mod support;

#[test]
fn symbol_literals_functions_and_output_lower_to_scalars() {
    let source = r#"
fn identity(Symbol value) returns Symbol { return value }
fn make_letter() returns Symbol { return "\u041f" }
fn change(edit Symbol value) { value = "\U00010348" }
fn is_a(view Symbol value) returns Bool { return value == "A" }
new Symbol first = "\u042f"
new Symbol second = identity("A")
new Symbol third = make_letter()
output(first, ":", second, ":", third)
output(is_a(view second))
output(first == "\u042f", ":", "A" < first)
change(edit second)
output(second)
new Symbol nul = "\0"
output("before", nul, "after")
"#;
    let c = support::generate(source);
    assert!(c.contains("uint32_t first = UINT32_C(1071)"));
    assert!(c.contains("sk_output_symbol_part"));
    assert!(!support::generate("output(1)").contains("sk_output_symbol"));
    let Some(cc) = support::compiler() else {
        return;
    };
    for opt in ["-O0", "-O2"] {
        let workspace = support::Workspace::new();
        let exe = support::build(&cc, &c, &workspace.0, &[opt]).unwrap();
        support::assert_lines(
            &support::execute(&exe, &workspace.0, &[], ""),
            &[
                "\u{42f}:A:\u{41f}",
                "true",
                "true:true",
                "\u{10348}",
                "before\0after",
            ],
        );
    }
}

#[test]
fn symbol_rejects_dynamic_text_numbers_and_invalid_literals() {
    for source in [
        "new Symbol value = \"\"",
        "new Symbol value = \"ab\"",
        r#"new Symbol value = "e\u0301""#,
        r#"new Symbol value = "\uD800""#,
        r#"new Symbol value = "\x80""#,
        "new Text text = \"A\"\nnew Symbol value = text",
        "new Symbol value = 65",
        "new Symbol value = 'A'",
        "new Symbol value = \"A\"\nnew u32 code = value",
        "new Symbol value = \"A\"\noutput(value + value)",
        "new Symbol value = \"A\"\noutput(value == 65)",
        "new Symbol value = \"A\"\nnew Text text = \"A\"\noutput(value == text)",
        "external fn native(Symbol value)",
        "new Symbol value = {unused = 1}",
        "fn wrong(Symbol value) {}\nwrong(\"ab\")",
        "struct Glyph { Symbol value }\nnew Glyph glyph = {value = \"ab\"}",
        "struct Glyph { Symbol value }\nnew Glyph glyph = {value = 65}",
        "new Symbol List values = [\"A\", \"ab\"]",
        "new Symbol value = \"A\"\nvalue++",
        "new Symbol value = \"A\"\noutput(not value)",
        "new Symbol value = \"A\"\noutput(abs(value))",
        "new Symbol value = \"A\"\noutput(bit_not(value))",
        "struct Symbol { Int value }",
        "label Symbol { Zero = 0 }",
        "tag Symbol { Value }",
    ] {
        let error = support::frontend(source).unwrap_err();
        assert!(
            error.contains("Semantic error") && error.contains("SC-SEM-"),
            "{source}: {error}"
        );
    }
}

#[test]
fn symbol_list_values_copy_and_mutate_independently() {
    let source = r#"
fn first(Symbol List items) returns Symbol { return items[0] }
new Symbol List letters = ["A", "\u042f"]
new Symbol List copied = letters
copied[0] = "B"
letters.push("\u4e2d")
output(letters[0], copied[0], first(["\U00010348"]))
new Symbol last = "X"
last = letters.pop() on error { output("empty") }
output(last)
iterate letters as letter { output(letter) }
"#;
    let c = support::generate(source);
    let Some(cc) = support::compiler() else {
        return;
    };
    let workspace = support::Workspace::new();
    let exe = support::build(&cc, &c, &workspace.0, &["-O2"]).unwrap();
    support::assert_lines(
        &support::execute(&exe, &workspace.0, &[], ""),
        &["AB\u{10348}", "\u{4e2d}", "A", "\u{42f}"],
    );
}

#[test]
fn symbol_task_and_channel_transfer_scalar_values() {
    let source = r#"
fn worker(Symbol value) returns Symbol { return value }
Task(Symbol) task = run worker("\u042f")
new Symbol result = wait task
output(result)
Channel(Symbol) messages = channel(2)
output(messages.try_send("\u4e2d"))
messages.send("A") on error { output("send failed") }
new Symbol value = messages.receive()
output(value)
value = messages.receive()
output(value)
messages.send_for("\U00010348", 1ms) on error { output("timeout") }
value = messages.receive()
output(value)
messages.close() on error { output("close failed") }
"#;
    let c = support::generate(source);
    let Some(cc) = support::compiler() else {
        return;
    };
    let workspace = support::Workspace::new();
    let exe = support::build(&cc, &c, &workspace.0, &["-O2"]).unwrap();
    support::assert_lines(
        &support::execute(&exe, &workspace.0, &[], ""),
        &["\u{42f}", "true", "\u{4e2d}", "A", "\u{10348}"],
    );
}

#[test]
fn mixed_symbol_list_literals_keep_a_single_element_type() {
    let source = r#"
new Symbol a = "A"
new Symbol List first = [a, "B"]
new Symbol List second = ["C", a]
output(first[1], second[0])
"#;
    let c = support::generate(source);
    let Some(cc) = support::compiler() else {
        return;
    };
    let workspace = support::Workspace::new();
    let exe = support::build(&cc, &c, &workspace.0, &["-O2"]).unwrap();
    support::assert_lines(&support::execute(&exe, &workspace.0, &[], ""), &["BC"]);
}

#[test]
fn symbol_struct_fields_methods_and_when_use_scalar_literals() {
    let source = r#"
struct Glyph {
    Symbol value
    fn get() returns Symbol { return my.value }
    fn set(Symbol next) { my.value = next }
}
new Glyph glyph = {value = "\u042f"}
output(glyph.value)
glyph.value = "\u4e2d"
glyph.set("\U00010348")
output(glyph.get())
when glyph.value {
    is "\U00010348" { output("matched") }
    else { output("wrong") }
}
"#;
    let c = support::generate(source);
    let Some(cc) = support::compiler() else {
        return;
    };
    let workspace = support::Workspace::new();
    let exe = support::build(&cc, &c, &workspace.0, &["-O2"]).unwrap();
    support::assert_lines(
        &support::execute(&exe, &workspace.0, &[], ""),
        &["\u{42f}", "\u{10348}", "matched"],
    );
}

#[test]
fn symbol_literals_preserve_utf8_bytes_and_nul() {
    let cases = [
        ("\"\u{42f}\"", "\u{42f}"),
        (r#""\xD0\xAF""#, "\u{42f}"),
        (r#""\303\251""#, "\u{e9}"),
        (r#""\U00010348""#, "\u{10348}"),
        (r#""\0""#, "\0"),
        (r#""\\""#, "\\"),
    ];
    let Some(cc) = support::compiler() else {
        return;
    };
    for (literal, expected) in cases {
        let source =
            format!("constant Symbol value = {literal}\noutput(value)\noutput(value == {literal})");
        let c = support::generate(&source);
        let workspace = support::Workspace::new();
        let exe = support::build(&cc, &c, &workspace.0, &["-O2"]).unwrap();
        support::assert_lines(
            &support::execute(&exe, &workspace.0, &[], ""),
            &[expected, "true"],
        );
    }
}

#[test]
fn symbol_nested_struct_construction_retains_field_context() {
    let source = r#"
struct Inner { Symbol value }
struct Outer { Inner inner }
new Outer outer = {inner = {value = "\u042f"}}
new Inner leaf = outer.inner
output(leaf.value)
"#;
    let c = support::generate(source);
    let Some(cc) = support::compiler() else {
        return;
    };
    let workspace = support::Workspace::new();
    let exe = support::build(&cc, &c, &workspace.0, &["-O2"]).unwrap();
    support::assert_lines(&support::execute(&exe, &workspace.0, &[], ""), &["\u{42f}"]);
}

#[test]
fn symbol_list_bounds_errors_never_return_a_nul_sentinel() {
    let Some(cc) = support::compiler() else {
        return;
    };
    for source in [
        "new Symbol List items = []\noutput(items[0])",
        "new Symbol List items = [\"A\"]\noutput(items[-1])",
        "new Symbol List items = [\"A\"]\noutput(items[1])",
        "new Symbol List items = [\"A\"]\nnew u64 index = 18446744073709551615\noutput(items[index])",
    ] {
        let c = support::generate(source);
        let workspace = support::Workspace::new();
        let exe = support::build(&cc, &c, &workspace.0, &["-O2"]).unwrap();
        let output = support::execute(&exe, &workspace.0, &[], "");
        assert!(!output.status.success());
        assert!(output.stdout.is_empty());
        let error = String::from_utf8_lossy(&output.stderr);
        assert!(
            error.contains("SC-RT-353") && error.contains("outside list length"),
            "{error}"
        );
        if source.contains("u64") {
            assert!(error.contains("18446744073709551615"));
        }
    }
}

#[test]
fn fallible_symbol_calls_commit_only_successful_results() {
    let source = r#"
label ErrorCode { Ok = 0 Fail = 1 }
danger fn checked(Symbol value) returns Symbol {
    if value == "!" { return error Fail }
    return value
}
new Symbol value = "A"
value = checked("!") on error { output("failed") }
output(value)
value = checked("\u042f") on error { output("unexpected") }
output(value)
"#;
    let c = support::generate(source);
    let Some(cc) = support::compiler() else {
        return;
    };
    let workspace = support::Workspace::new();
    let exe = support::build(&cc, &c, &workspace.0, &["-O2"]).unwrap();
    support::assert_lines(
        &support::execute(&exe, &workspace.0, &[], ""),
        &["failed", "A", "\u{42f}"],
    );
}

#[test]
fn symbol_literal_diagnostics_keep_stage_code_and_scalar_count() {
    let error = support::frontend("new Symbol value = \"ab\"").unwrap_err();
    assert_eq!(
        error,
        "Semantic error at line 1, col 1: [SC-SEM-020] Symbol literal must contain exactly one Unicode scalar value, got 2."
    );
    let program = support::frontend("new Symbol value = \"A\"").unwrap();
    assert!(v01::semantic_analysis::semantic_style_warnings(&program).is_empty());
}

#[test]
fn symbol_formatter_roundtrip_retains_contextual_literals() {
    let source = "fn same(Symbol s) returns Symbol { return s }\nnew Symbol s = same(\"A\")\noutput(s == \"A\")";
    let formatted = v01::formatter::format_source(source).unwrap();
    support::frontend(&formatted).unwrap();
    assert_eq!(
        v01::formatter::format_source(&formatted).unwrap(),
        formatted
    );
    assert!(support::generate(&formatted).contains("same(UINT32_C(65))"));
}

#[test]
fn invalid_native_symbol_is_diagnosed_without_output() {
    let c = support::generate("new Symbol value = \"A\"\noutput(value)");
    let original = "uint32_t value = UINT32_C(65)";
    assert!(c.contains(original));
    let c = c.replace(original, "uint32_t value = UINT32_C(55296)");
    let Some(cc) = support::compiler() else {
        return;
    };
    let workspace = support::Workspace::new();
    let exe = support::build(&cc, &c, &workspace.0, &["-O2"]).unwrap();
    let output = support::execute(&exe, &workspace.0, &[], "");
    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
    assert!(String::from_utf8_lossy(&output.stderr).contains("SC-RT-352"));
}
