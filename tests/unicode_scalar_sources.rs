mod support;

fn generate(source: &str) -> Result<String, String> {
    let program = v01::parser::parse_program(&v01::lexer::lex(source).unwrap()).unwrap();
    v01::codegen::transpile_unicode_program_to_c_with_options(&program, Default::default())
        .map(|output| output.c_code)
}

fn checked(c: &str) -> String {
    support::check_heap_allocations_at_exit(c).replace(
        "if (sk_test_allocations)",
        "if (sk_test_allocations || sk_temp_current || sk_text_readers || sk_mem_current())",
    )
}

fn run(source: &str, lines: &[&str]) {
    let c = checked(&generate(source).unwrap_or_else(|error| panic!("{error}\n{source}")));
    let Some(cc) = support::compiler() else {
        return;
    };
    for opt in ["-O0", "-O2"] {
        let workspace = support::Workspace::new();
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
        support::assert_lines(&support::execute(&exe, &workspace.0, &[], ""), lines);
    }
}

#[test]
fn scalar_lengths_and_indices_preserve_nul_and_combining_marks() {
    run(
        r#"
new Text text = "A\0Я中🙂é"
output(len(text), "|", byte_len(text))
output(text[2], "|", text[3], "|", text[4], "|", text[6])
new Symbol nul = text[1]
output(nul, "|", nul == "\0", "|", "Я" == text[2])
output(len(""), "|", byte_len(""))
new Path file = "Я.bin"
output(len(file), "|", byte_len(file))
"#,
        &["7|14", "Я|中|🙂|́", "\0|true|true", "0|0", "6|6"],
    );
}

#[test]
fn symbol_parameters_results_and_record_fields_are_scalar_values() {
    run(
        r#"
struct Token { Symbol value }
fn echo(Symbol value) returns Symbol { return value }
fn change(edit Symbol value) { value = "🙂" }
fn same(view Symbol value) returns Bool { return value == "🙂" }
new Text text = "Я中"
new Token token = { value = text[0] }
new Symbol value = echo(token.value)
output(value, "|", value < text[1])
change(edit value)
output(value, "|", same(view value), "|", echo("中"))
"#,
        &["Я|true", "🙂|true|中"],
    );
}

#[test]
fn normalized_scalar_slices_are_owned_and_keep_empty_and_nul() {
    run(
        r#"
new Text text = concat("A\0", "Я中🙂")
new Text saved = slice(text, 1, 4)
text = "changed"
output(saved, "|", len(saved), "|", byte_len(saved))
output(slice(saved, -8, 50), "|", slice(saved, 2, 1), "|", slice(saved, 40, 50))
output(slice("", 0, 1), "|", slice("🙂", 0, 1))
saved = slice(saved, 1, 3)
output(saved, "|", len(saved))
"#,
        &["\0Я中|3|6", "\0Я中||", "|🙂", "Я中|2"],
    );
}

#[test]
fn text_iteration_uses_one_snapshot_across_rebinding_continue_and_return() {
    run(
        r#"
fn first(Text text) returns Symbol {
    iterate text as item { return item }
    return "?"
}
new Text text = concat("A", "\0Я中🙂")
new Int count = 0
iterate text as item {
    text = "changed"
    count++
    if item == "\0" { continue }
    output(item)
}
output(count, "|", text, "|", first("中🙂"))
iterate concat("owned", "🙂") as item { output(item)
    break }
iterate "" as unused { output("unreachable") }
"#,
        &["A", "Я", "中", "🙂", "5|changed|中", "o"],
    );
}

#[test]
fn side_effecting_index_and_slice_bounds_keep_the_original_text() {
    run(
        r#"
fn change(edit Text text) returns Int { text = "changed"
    return 1 }
new Text text = concat("Я", "中🙂")
output(text[change(edit text)], "|", text)
text = concat("Я", "中🙂")
output(slice(text, change(edit text), 3), "|", text)
"#,
        &["中|changed", "中🙂|changed"],
    );
}

#[test]
fn invalid_index_fails_after_cleanup_instead_of_returning_a_sentinel() {
    let Some(cc) = support::compiler() else {
        return;
    };
    for index in ["-1", "3", "999999"] {
        let c = checked(&generate(&format!("new Text text = concat(\"Я\", \"中🙂\")\noutput(text[{index}])\noutput(\"unreachable\")")).unwrap());
        for opt in ["-O0", "-O2"] {
            let workspace = support::Workspace::new();
            let exe = support::build(&cc, &c, &workspace.0, &[opt]).unwrap();
            let result = support::execute(&exe, &workspace.0, &[], "");
            assert_eq!(result.status.code(), Some(1));
            assert!(result.stdout.is_empty());
            let error = String::from_utf8_lossy(&result.stderr);
            assert!(error.contains("[SC-RT-355]"), "{error}");
            assert!(error.contains("scalar length 3"), "{error}");
            assert!(!error.contains("unreleased"), "{error}");
        }
    }
}

#[test]
fn scalar_api_rejects_implicit_bytes_and_mutation() {
    for source in [
        "new Text text = \"Я\"\nnew Char byte = text[0]",
        "new Text text = \"Я\"\ntext[0] = \"a\"",
        "new Symbol bad = \"ab\"",
        "new Symbol bad = 65",
        "output(byte_len([\"a\"]))",
        "new Path path = \"a\"\noutput(slice(path, 0, 1))",
        "output(slice(\"a\", 0.5, 1))",
        "new Symbol value = \"a\"\noutput(value + 1)",
    ] {
        let error = generate(source).unwrap_err();
        assert!(error.starts_with("Semantic error"), "{error}\n{source}");
        assert!(error.contains("SC-SEM-"), "{error}");
    }
}

#[test]
fn iteration_guards_list_slots_and_nested_owned_producers() {
    run(
        r#"
new Text List words = [concat("Я", "中🙂")]
new Int count = 0
iterate words[0] as item {
    words = ["changed"]
    iterate concat("x", "y") as nested {
        if nested == "x" { continue }
        count++
        break
    }
    output(item)
}
output(count, "|", words[0])
"#,
        &["Я", "中", "🙂", "3|changed"],
    );
}

#[test]
fn region_slice_return_and_iteration_return_restore_guards_and_placement() {
    run(
        r#"
fn first(Text text, Memory arena) returns Symbol {
    place in arena {
        iterate text as item { return item }
    }
    return "?"
}
fn piece(Text text, Memory arena) returns Text {
    place in arena { return slice(text, 1, 3) }
}
Memory arena = memory(4kb)
new Text text = concat("Я", "中🙂")
new Text part = ""
part = piece(text, arena)
output(first(text, arena), "|", part, "|", len(part))
arena.clear()
output(part[1])
"#,
        &["Я|中🙂|2", "🙂"],
    );
}

#[test]
fn empty_text_index_is_a_coded_bounds_error() {
    let Some(cc) = support::compiler() else {
        return;
    };
    let c = checked(&generate("new Text empty = \"\"\noutput(empty[0])").unwrap());
    let workspace = support::Workspace::new();
    let exe = support::build(&cc, &c, &workspace.0, &["-O0"]).unwrap();
    let result = support::execute(&exe, &workspace.0, &[], "");
    assert_eq!(result.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&result.stderr).contains("scalar length 0"));
    assert!(!String::from_utf8_lossy(&result.stderr).contains("unreleased"));
}

#[test]
fn index_reads_decode_no_more_than_one_checkpoint_block() {
    for count in [1, 64, 65, 1024] {
        let source = format!(
            "new Text text = \"{}\"\nnew Int count = 0\nwhile count < 100 {{ if text[{}] == \"🙂\" {{ count++ }} }}\noutput(count)",
            "🙂".repeat(count),
            count - 1
        );
        let c = checked(&generate(&source).unwrap())
            .replace(
                "size_t start = *cursor, at = start;",
                "if (++__sku_decodes > 6400) abort(); size_t start = *cursor, at = start;",
            )
            .replace(
                "void *allocation = sk_alloc_bytes_in(region, bytes);",
                "abort();\nvoid *allocation = NULL;",
            );
        let c = format!("#include <stddef.h>\nstatic size_t __sku_decodes;\n{c}");
        let Some(cc) = support::compiler() else {
            return;
        };
        for opt in ["-O0", "-O2"] {
            let workspace = support::Workspace::new();
            let exe = support::build(&cc, &c, &workspace.0, &[opt]).unwrap();
            support::assert_lines(&support::execute(&exe, &workspace.0, &[], ""), &["100"]);
        }
    }
}

#[test]
fn small_slice_cost_does_not_grow_with_source_length_or_revalidate_utf8() {
    for count in [64, 65, 1024, 8192] {
        let source = format!(
            "new Text text = \"{}\"\nnew Text part = slice(text, {}, {})\noutput(part, \"|\", len(part), \"|\", byte_len(part))",
            "🙂".repeat(count),
            count - 2,
            count
        );
        let c = checked(&generate(&source).unwrap())
            .replace("size_t start = *cursor, at = start;", "if (++__sku_decodes > 66) abort(); size_t start = *cursor, at = start;")
            .replace("void *allocation = sk_alloc_bytes_in(region, bytes);", "if (++__sku_allocations > 1) abort();\nvoid *allocation = sk_alloc_bytes_in(region, bytes);")
            .replace("if (length > max_bytes) return sk_utf8_error(error, SK_UTF8_LENGTH_LIMIT, 0);", "abort();\nif (length > max_bytes) return sk_utf8_error(error, SK_UTF8_LENGTH_LIMIT, 0);");
        let c =
            format!("#include <stddef.h>\nstatic size_t __sku_decodes, __sku_allocations;\n{c}");
        let Some(cc) = support::compiler() else {
            return;
        };
        for opt in ["-O0", "-O2"] {
            let workspace = support::Workspace::new();
            let exe = support::build(&cc, &c, &workspace.0, &[opt]).unwrap();
            support::assert_lines(
                &support::execute(&exe, &workspace.0, &[], ""),
                &["🙂🙂|2|8"],
            );
        }
    }
}

#[test]
fn local_parameter_field_and_list_element_indices_share_the_scalar_contract() {
    run(
        r#"
struct Row { Text text }
fn at(Text text, Int index) returns Symbol { return text[index] }
new Row row = {text = "Я中🙂"}
new Text List words = [row.text]
new Text saved = words[0]
output(saved[1], "|", at(row.text, 1), "|", words[0][1])
"#,
        &["中|中|中"],
    );
}

#[test]
fn metadata_lengths_have_no_reader_registration_or_decode() {
    let c = generate(
        r#"
new Text text = "Я中🙂"
new Int i = 0
new Int total = 0
while i < 1000 { total = total + len(text) + byte_len(text)
    i++ }
output(total)
"#,
    )
    .unwrap();
    let body = &c[c.find("int main(void)").unwrap()..];
    assert!(!body.contains("sk_unicode_argument_guard("));
    assert!(!body.contains("sk_utf8_decode("));
    assert!(!body.contains("sk_utf8_measure("));
    let c = checked(&c)
        .replace(
            "size_t start = *cursor, at = start;",
            "abort(); size_t start = *cursor, at = start;",
        )
        .replace(
            "void *allocation = sk_alloc_bytes_in(region, bytes);",
            "abort(); void *allocation = NULL;",
        );
    let Some(cc) = support::compiler() else {
        return;
    };
    for opt in ["-O0", "-O2"] {
        let workspace = support::Workspace::new();
        let exe = support::build(&cc, &c, &workspace.0, &[opt]).unwrap();
        support::assert_lines(&support::execute(&exe, &workspace.0, &[], ""), &["12000"]);
    }
}

#[test]
fn lengths_use_metadata_and_iteration_is_linear_without_allocating_per_scalar() {
    for count in [1, 64, 65, 1024] {
        let source = format!(
            "new Text text = \"{}\"\nnew Int total = 0\niterate text as item {{ total++ }}\noutput(total, \"|\", len(text), \"|\", byte_len(text))",
            "Я".repeat(count)
        );
        let c = generate(&source).unwrap();
        let body = &c[c.find("int main(void)").unwrap()..];
        assert!(!body.contains("strlen("));
        assert!(!body.contains("sk_utf8_measure("));
        assert!(!body.contains("sk_utf8_at"));
        assert!(body.contains("sk_unicode_next("));
        assert!(body.contains("->info.scalars"));
        let c = format!(
            "#include <stddef.h>\nstatic size_t __sku_decodes;\n{}",
            checked(&c)
                .replace(
                    "size_t start = *cursor, at = start;",
                    "++__sku_decodes; size_t start = *cursor, at = start;"
                )
                .replace(
                    "void *allocation = sk_alloc_bytes_in(region, bytes);",
                    "abort();\nvoid *allocation = NULL;"
                )
        );
        let c = c.replace(
            "if (sk_test_allocations ||",
            &format!("if (__sku_decodes != {count} || sk_test_allocations ||"),
        );
        let Some(cc) = support::compiler() else {
            return;
        };
        for opt in ["-O0", "-O2"] {
            let workspace = support::Workspace::new();
            let exe = support::build(&cc, &c, &workspace.0, &[opt]).unwrap();
            support::assert_lines(
                &support::execute(&exe, &workspace.0, &[], ""),
                &[&format!("{count}|{count}|{}", count * 2)],
            );
        }
    }
}
