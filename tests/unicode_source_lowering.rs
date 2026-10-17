mod support;

fn generate(source: &str) -> String {
    let program = support::frontend(source).unwrap();
    v01::codegen::transpile_unicode_carrier_slice(&program, Default::default()).unwrap()
}

fn run(source: &str, lines: &[&str]) {
    let c = support::check_heap_allocations_at_exit(&generate(source));
    let Some(cc) = support::compiler() else {
        return;
    };
    for opt in ["-O0", "-O2"] {
        let workspace = support::Workspace::new();
        let exe = support::build(&cc, &c, &workspace.0, &[opt]).unwrap();
        support::assert_lines(&support::execute(&exe, &workspace.0, &[], ""), lines);
    }
}

#[test]
fn source_text_bindings_value_view_edit_and_returns_use_owned_carriers() {
    run(
        r#"
fn keep(Text snapshot, edit Text original) returns Text {
    original = concat("new", " value")
    return snapshot
}
fn size(view Text value) returns Int { return len(value) }
new Text original = concat("old", " value")
new Text saved = keep(original, edit original)
output(saved, "|", original, "|", size(view saved))
saved = concat(saved, "!")
output(saved, "|", original)
"#,
        &["old value|new value|9", "old value!|new value"],
    );
}

#[test]
fn default_unicode_source_has_no_legacy_byte_text_runtime() {
    let c = generate("new Text text = concat(\"Я\", \"🙂\")\noutput(text, len(text))");
    for legacy in [
        "SkTextOwner",
        "SkTextArgument",
        "sk_text_dup(",
        "sk_text_dup_heap(",
        "sk_text_equal(",
        "sk_text_assign(",
        "sk_text_argument_raw(",
    ] {
        assert!(
            !c.contains(legacy),
            "legacy runtime leaked into Unicode source: {legacy}"
        );
    }
    assert!(c.contains("SkUnicodeTextBinding") && c.contains("SkUnicodeTextArgument"));
    assert!(
        !c.contains("strlen("),
        "{}",
        c.lines()
            .filter(|line| line.contains("strlen("))
            .collect::<Vec<_>>()
            .join("\n")
    );
    let reference = v01::codegen::transpile_program_to_c(
        &support::frontend("new Text text = \"reference\"\noutput(text)").unwrap(),
    );
    assert!(reference.contains("SkTextOwner") && reference.contains("SkTextArgument"));
    run(
        "new Text text = concat(\"Я\", \"🙂\")\noutput(text, len(text))",
        &["Я🙂2"],
    );
}

#[test]
fn source_literals_have_static_metadata_and_readonly_calls_do_not_allocate() {
    let source = r#"
fn size(Text value) returns Int { return len(value) }
new Text word = "Я中"
new Int sum = 0
new Int count = 0
while count < 100 {
    sum = sum + size(word)
    count = count + 1
}
output(sum)
"#;
    let c = generate(source);
    assert!(c.contains("static const struct { SkUnicodeTextBlock block;"));
    assert!(c.contains("SkUnicodeTextArgument"));
    assert!(!c.contains("sk_unicode_binding_assign_utf8(&__sku_"));
    let no_alloc = c.replace(
        "void *allocation = sk_alloc_bytes_in(region, bytes);",
        "void *allocation = NULL;",
    );
    if let Some(cc) = support::compiler() {
        let workspace = support::Workspace::new();
        let exe = support::build(&cc, &no_alloc, &workspace.0, &["-O2"]).unwrap();
        support::assert_lines(&support::execute(&exe, &workspace.0, &[], ""), &["200"]);
    }
    run(source, &["200"]);
}

#[test]
fn source_nul_literals_and_function_results_keep_full_lengths_and_output_bytes() {
    let source = r#"
fn make() returns Text { return "A\0Я" }
new Text value = make()
output(len(value), "|", value)
"#;
    let c = support::check_heap_allocations_at_exit(&generate(source));
    let Some(cc) = support::compiler() else {
        return;
    };
    for opt in ["-O0", "-O2"] {
        let workspace = support::Workspace::new();
        let exe = support::build(&cc, &c, &workspace.0, &[opt]).unwrap();
        let output = support::execute(&exe, &workspace.0, &[], "");
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let expected = if cfg!(windows) {
            b"3|A\0\xd0\xaf\r\n".as_slice()
        } else {
            b"3|A\0\xd0\xaf\n".as_slice()
        };
        assert_eq!(output.stdout, expected);
    }
}

#[test]
fn source_return_cleanup_restores_placement_and_survives_region_clear() {
    run(
        r#"
fn inside(Memory arena) returns Int {
    place in arena {
        new Text value = concat("Я", "中")
        if len(value) == 2 { return len(value) }
    }
    return 0
}
Memory arena = memory(4kb)
output(inside(arena))
arena.reset()
new Text after = concat("after", " return")
output(after)
"#,
        &["2", "after return"],
    );
}

#[test]
fn restored_pod_lists_use_unicode_storage_and_legacy_reference_stays_distinct() {
    for source in ["new Int List values = [1]", "new Float List values = [1.0]"] {
        let program = support::frontend(source).unwrap();
        let c =
            v01::codegen::transpile_unicode_carrier_slice(&program, Default::default()).unwrap();
        assert!(c.contains("SkUnicodePodList_"));
        run(&format!("{source}\noutput(len(values))"), &["1"]);
        v01::codegen::ensure_codegen_supported(&program).unwrap();
    }
    let program = support::frontend("new Text value = \"Я\"\noutput(len(value))").unwrap();
    let old = v01::codegen::transpile_program_to_c(&program);
    assert!(old.contains("const char* value"));
}

#[test]
fn source_oom_propagates_through_calls_and_cleans_caller_allocations() {
    let source = r#"
fn inner() returns Text { return concat("failed", " allocation") }
fn outer(Text value) returns Text {
    new Text copied = value
    return inner()
}

new Text original = concat("original", " value")
new Text result = outer(original)
output(result)
"#;
    let c = generate(source).replace(
        "void *allocation = sk_alloc_bytes_in(region, bytes);",
        "if (!__sku_test_budget) { if (region) region->failed = true; return NULL; }\n--__sku_test_budget;\nvoid *allocation = sk_alloc_bytes_in(region, bytes);",
    ).replace(
        "static void *sk_unicode_memory_allocate(void *context, size_t bytes) {",
        "static size_t __sku_test_budget = 2;\nstatic void *sk_unicode_memory_allocate(void *context, size_t bytes) {",
    );
    let c = support::check_heap_allocations_at_exit(&c);
    let Some(cc) = support::compiler() else {
        return;
    };
    for opt in ["-O0", "-O2"] {
        let workspace = support::Workspace::new();
        let exe = support::build(&cc, &c, &workspace.0, &[opt]).unwrap();
        let output = support::execute(&exe, &workspace.0, &[], "");
        assert_eq!(output.status.code(), Some(1));
        let error = String::from_utf8_lossy(&output.stderr);
        assert!(
            error.contains("Unicode carrier operation failed") && !error.contains("unreleased"),
            "{error}"
        );
        assert!(output.stdout.is_empty());
    }
}

#[test]
fn source_operands_and_arguments_capture_snapshots_before_later_edits() {
    run(
        r#"
fn change(edit Text value) returns Text {
    value = concat(value, "!")
    return "suffix"
}
fn combine(Text left, Text right) returns Text { return concat(left, right) }
new Text value = concat("old", " value")
new Text first = concat(value, change(edit value))
output(first, "|", value)
new Text second = combine(value, change(edit value))
output(second, "|", value)
"#,
        &["old valuesuffix|old value!", "old value!suffix|old value!!"],
    );
}

#[test]
fn source_nested_scopes_and_early_returns_clean_their_own_bindings() {
    run(
        r#"
fn choose(Text value, Bool flag) returns Text {
    if flag {
        new Text prepared = concat(value, " inner")
        return prepared
    }
    return value
}
new Text value = concat("outer", " value")
output(choose(value, true), "|", choose(value, false), "|", value)
"#,
        &["outer value inner|outer value|outer value"],
    );
}

#[test]
fn source_main_and_default_integer_parameters_use_the_status_out_abi() {
    run(
        r#"
fn echo(value) returns Int { return value }
fn main() {
    new Text word = "hello"
    output(word, "|", echo(7))
}
"#,
        &["hello|7"],
    );
}

#[test]
fn source_long_literal_layout_keeps_native_checkpoint_offsets_and_profile_bounds() {
    let word = "Я".repeat(129);
    let source = format!(
        "fn size(Text value) returns Int {{ return len(value) }}\nnew Text value = \"{word}\"\noutput(size(value))"
    );
    let c = generate(&source);
    assert!(c.contains("size_t offsets[2]"));
    run(&source, &["129"]);
    let program = support::frontend(&source).unwrap();
    let error = v01::codegen::transpile_unicode_carrier_slice(
        &program,
        v01::codegen::CodegenOptions {
            int_width: v01::codegen::IntWidth::I8,
            ..Default::default()
        },
    )
    .unwrap_err();
    assert!(error.contains("configured Int profile"), "{error}");
    let invalid = support::frontend("new Text value = \"\\x80\"").unwrap();
    let error =
        v01::codegen::transpile_unicode_carrier_slice(&invalid, Default::default()).unwrap_err();
    assert!(error.contains("invalid UTF-8 Text literal"), "{error}");
}
